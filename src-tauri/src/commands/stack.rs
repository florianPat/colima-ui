//! Installs and updates the VM stack in `~/.krun-lab` from the bundle that ships inside the app,
//! and copies the data of another Docker engine into it.
//!
//! `install.sh` and `krun-migrate` run detached and report through files in `~/.colima-ui/stack`
//! and `~/.colima-ui/migrate`, so they survive closing the app and any later start can follow them:
//! `lock` is held as long as one runs, `exit` holds its exit code afterwards.

use serde::Serialize;
use std::fs::{self, File};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use tauri::Manager;

const PROFILE: &str = "krun";
const BUSY: &str = "The VM package is being installed or data is being copied.";
const LOG_TAIL: usize = 64 * 1024;

/// stdin is the lock: only this shell holds it. The VM processes that a script
/// leaves behind get /dev/null and cannot keep the lock.
const RUNNER: &str = r#"cd "$0" || exit
/bin/bash "$@" </dev/null >log 2>&1
rc=$?
rm -rf work
echo "$rc" >exit.new && mv exit.new exit"#;

/// Looking at the lock takes it for a moment, which would make a start at the same time fail.
static LOCK_ACCESS: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RunState {
    Idle,
    Running,
    /// Neither running nor finished, for example after a shutdown.
    Interrupted,
    Finished,
}

#[derive(Debug, Serialize)]
pub struct Run {
    state: RunState,
    bundle: String,
    code: Option<i32>,
    steps: Vec<String>,
    log: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    updater_configured: bool,
    /// macOS asks for an administrator's password to replace the app where it is.
    update_needs_admin: bool,
    installed: Option<String>,
    bundled: Option<String>,
    offered: bool,
    /// The app brings a VM package and none is installed completely.
    setup: bool,
    /// False until the first start after the setup, see `adopt_krun_stack`.
    adopted: bool,
    run: Run,
    migration: Run,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupInfo {
    cpus: u32,
    memory: u32,
    disk: u32,
    max_cpus: u32,
    max_memory: u32,
    free_gib: Option<u64>,
    docker_cli: bool,
    /// Values for `krun-migrate --from`.
    sources: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    ok: bool,
    lines: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct AffectedContainer {
    name: String,
    returns: bool,
}

/// `krun-lab-X.Y.Z` as numbers. The older `krun-lab-YYYYMMDD[-N]` come before all of them.
fn parse_version(name: &str) -> Option<[u32; 3]> {
    let version = name.strip_prefix("krun-lab-")?;
    if version.contains('.') {
        let numbers: Vec<u32> = version.split('.').map(str::parse).collect::<Result<_, _>>().ok()?;
        return numbers.try_into().ok().filter(|[major, ..]: &[u32; 3]| *major > 0);
    }
    let (date, n) = version.split_once('-').unwrap_or((version, "0"));
    if date.len() != 8 {
        return None;
    }
    Some([0, date.parse().ok()?, n.parse().ok()?])
}

fn is_offered(installed: Option<&str>, bundled: Option<&str>, unfinished: bool) -> bool {
    match (installed.and_then(parse_version), bundled.and_then(parse_version)) {
        (Some(installed), Some(bundled)) => bundled > installed || (unfinished && bundled == installed),
        _ => false,
    }
}

fn bundle_name(tarball: &Path) -> Option<&str> {
    tarball.file_name()?.to_str()?.strip_suffix(".tar.gz")
}

fn newest_bundle(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| bundle_name(path).and_then(parse_version).is_some())
        .max_by_key(|path| bundle_name(path).and_then(parse_version))
}

/// An `install.sh` that somebody started in a terminal does not know our lock.
fn installer_process_exists() -> bool {
    Command::new("/usr/bin/pgrep")
        .args(["-f", r"(^|/)bash (.*/)?install\.sh( |$)"])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// The PATH without the stack's own directories, which `adopt_krun_stack` puts first.
fn path_outside_stack(path: &str, prefix: &Path) -> String {
    path.split(':')
        .filter(|dir| !Path::new(dir).starts_with(prefix))
        .collect::<Vec<_>>()
        .join(":")
}

fn sysctl(name: &str) -> Option<u64> {
    let out = Command::new("/usr/sbin/sysctl").args(["-n", name]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

fn free_gib(dir: &Path) -> Option<u64> {
    let out = Command::new("/bin/df").arg("-Pk").arg(dir).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let kib: u64 = text.lines().nth(1)?.split_whitespace().nth(3)?.parse().ok()?;
    Some(kib / 1024 / 1024)
}

/// The engines on this Mac that `krun-migrate` can read, from `docker context ls`.
fn migration_sources(contexts: &str, prefix: &Path) -> Vec<String> {
    let own = format!("unix://{}/", prefix.display());
    contexts
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, endpoint)| endpoint.starts_with("unix://") && !endpoint.starts_with(&own))
        .filter_map(|(name, _)| match name {
            "desktop-linux" => Some("desktop".to_owned()),
            "orbstack" | "colima" => Some(name.to_owned()),
            _ => name.strip_prefix("colima-").map(|profile| format!("colima:{profile}")),
        })
        .collect()
}

struct Stack {
    home: PathBuf,
    dir: PathBuf,
}

impl Stack {
    fn new(home: PathBuf) -> Self {
        let dir = home.join(".colima-ui/stack");
        Self { home, dir }
    }

    fn migration(&self) -> Self {
        Self { home: self.home.clone(), dir: self.home.join(".colima-ui/migrate") }
    }

    fn from_env() -> Result<Self, String> {
        std::env::var("HOME")
            .map(|home| Self::new(home.into()))
            .map_err(|_| "HOME is not set".to_owned())
    }

    fn prefix(&self) -> PathBuf {
        self.home.join(".krun-lab")
    }

    fn installed(&self) -> Option<String> {
        let manifest = fs::read_to_string(self.prefix().join("MANIFEST")).ok()?;
        manifest.lines().next()?.strip_prefix("bundle ").map(str::to_owned)
    }

    fn unfinished(&self) -> bool {
        self.prefix().join(format!(".unfinished-{PROFILE}")).exists()
    }

    fn lock_file(&self) -> std::io::Result<File> {
        File::options().create(true).truncate(false).write(true).open(self.dir.join("lock"))
    }

    fn run(&self) -> Run {
        let _access = LOCK_ACCESS.lock().unwrap_or_else(PoisonError::into_inner);
        self.read_run()
    }

    fn read_run(&self) -> Run {
        let bundle = fs::read_to_string(self.dir.join("bundle")).unwrap_or_default();
        // Before `exit`: a run that ends in between must not look interrupted.
        let running = !bundle.is_empty()
            && self.lock_file().is_ok_and(|f| matches!(f.try_lock_shared(), Err(fs::TryLockError::WouldBlock)));
        let code = fs::read_to_string(self.dir.join("exit")).ok().and_then(|c| c.trim().parse().ok());
        let state = match (bundle.is_empty(), running, code) {
            (true, ..) => RunState::Idle,
            (_, true, _) => RunState::Running,
            (_, _, Some(_)) => RunState::Finished,
            _ => RunState::Interrupted,
        };
        let log = if state == RunState::Idle { Vec::new() } else { fs::read(self.dir.join("log")).unwrap_or_default() };
        let steps = String::from_utf8_lossy(&log)
            .lines()
            .filter_map(|line| line.strip_prefix("== ").map(str::to_owned))
            .collect();
        let tail = String::from_utf8_lossy(&log[log.len().saturating_sub(LOG_TAIL)..]).into_owned();
        Run { state, bundle, code, steps, log: tail }
    }

    /// Keeps a copy, because the next app update replaces the bundle inside the app.
    fn keep(&self, tarball: &Path) -> std::io::Result<PathBuf> {
        let kept = self.dir.join("bundles").join(tarball.file_name().unwrap_or_default());
        if tarball != kept && !kept.exists() {
            crate::path_util::ensure_private_dir(&self.dir.join("bundles"))?;
            let partial = kept.with_extension("partial");
            fs::copy(tarball, &partial)?;
            fs::rename(partial, &kept)?;
        }
        Ok(kept)
    }

    fn drop_old_bundles(&self, target: &str) {
        let Some(installed) = self.installed().filter(|name| name != target) else { return };
        for path in fs::read_dir(self.dir.join("bundles")).into_iter().flatten().flatten().map(|e| e.path()) {
            if bundle_name(&path).is_some_and(|name| name != target && name != installed) {
                let _ = fs::remove_file(path);
            }
        }
    }

    fn is_busy(&self) -> bool {
        let stack = Self::new(self.home.clone());
        stack.migration().read_run().state == RunState::Running
            || stack.read_run().state == RunState::Running
            || installer_process_exists()
    }

    fn start(&self, tarball: &Path, args: &[&str]) -> Result<(), String> {
        let bundle = bundle_name(tarball).ok_or("not a VM package")?.to_owned();
        self.launch(&bundle, args, || {
            let script = self.unpack(tarball)?;
            self.drop_old_bundles(&bundle);
            Ok(script)
        })
    }

    fn launch(
        &self,
        name: &str,
        args: &[&str],
        prepare: impl FnOnce() -> Result<PathBuf, String>,
    ) -> Result<(), String> {
        let _access = LOCK_ACCESS.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_busy() {
            return Err(BUSY.to_owned());
        }
        crate::path_util::ensure_private_dir(&self.dir).map_err(|e| e.to_string())?;
        let lock = self.lock_file().map_err(|e| e.to_string())?;
        if lock.try_lock().is_err() {
            return Err(BUSY.to_owned());
        }
        self.clear()?;
        let started = prepare().and_then(|script| {
            fs::write(self.dir.join("bundle"), name).map_err(|e| e.to_string())?;
            self.command("/bin/bash")
                .arg("-c")
                .arg(RUNNER)
                .arg(&self.dir)
                .arg(script)
                .args(args)
                .stdin(lock)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                // launchd ends the process group of an app together with the app.
                .process_group(0)
                .spawn()
                .map_err(|e| e.to_string())
        });
        match started {
            Ok(mut child) => {
                std::thread::spawn(move || child.wait());
                Ok(())
            }
            Err(e) => {
                let _ = self.clear();
                Err(e)
            }
        }
    }

    /// The scripts expect the environment of a terminal, not the one this app points at the stack.
    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let path = path_outside_stack(&std::env::var("PATH").unwrap_or_default(), &self.prefix());
        let mut command = Command::new(program);
        command.env("HOME", &self.home).env("PATH", path).env_remove("COLIMA_HOME");
        command
    }

    /// Returns the path of the unpacked `install.sh`.
    fn unpack(&self, tarball: &Path) -> Result<PathBuf, String> {
        let kept = self.keep(tarball).map_err(|e| e.to_string())?;
        let work = self.dir.join("work");
        fs::create_dir(&work).map_err(|e| e.to_string())?;
        let out = Command::new("/usr/bin/tar")
            .arg("-xzf")
            .arg(&kept)
            .arg("-C")
            .arg(&work)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            return fs::read_dir(&work)
                .map_err(|e| e.to_string())?
                .flatten()
                .map(|entry| entry.path().join("install.sh"))
                .find(|script| script.is_file())
                .ok_or_else(|| "The VM package contains no install.sh.".to_owned());
        }
        // A copy that cannot be unpacked would make every retry fail.
        let _ = fs::remove_file(kept);
        Err(format!("Could not unpack the VM package: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }

    fn clear(&self) -> Result<(), String> {
        for name in ["bundle", "exit", "exit.new", "log", "work"] {
            let path = self.dir.join(name);
            let removed = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
            if let Err(e) = removed {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(e.to_string());
                }
            }
        }
        Ok(())
    }

    fn dismiss(&self) -> Result<(), String> {
        let _access = LOCK_ACCESS.lock().unwrap_or_else(PoisonError::into_inner);
        if self.read_run().state != RunState::Running {
            let _ = fs::remove_file(self.dir.join("bundle"));
        }
        Ok(())
    }

    fn status(&self, bundled: Option<&Path>, updater_configured: bool) -> UpdateStatus {
        let installed = self.installed();
        let bundled_name = bundled.and_then(bundle_name).map(str::to_owned);
        if let (Some(tarball), true) = (bundled, installed.is_some() && installed == bundled_name) {
            let _ = self.keep(tarball);
        }
        UpdateStatus {
            updater_configured,
            update_needs_admin: std::env::current_exe().is_ok_and(|exe| needs_admin(&exe)),
            offered: is_offered(installed.as_deref(), bundled_name.as_deref(), self.unfinished()),
            setup: installed.is_none() && bundled_name.is_some(),
            adopted: crate::path_util::krun_prefix().is_some(),
            installed,
            bundled: bundled_name,
            run: self.run(),
            migration: self.migration().run(),
        }
    }

    fn migration_sources(&self) -> Vec<String> {
        self.command("docker")
            .args(["context", "ls", "--format", "{{.Name}}\t{{.DockerEndpoint}}"])
            .output()
            .map_or_default(|out| migration_sources(&String::from_utf8_lossy(&out.stdout), &self.prefix()))
    }

    fn setup_info(&self) -> SetupInfo {
        let max_cpus = sysctl("hw.ncpu").and_then(|n| u32::try_from(n).ok()).unwrap_or(4);
        let max_memory = sysctl("hw.memsize").and_then(|n| u32::try_from(n >> 30).ok()).unwrap_or(8);
        SetupInfo {
            cpus: max_cpus,
            memory: (max_memory / 2).clamp(4, 16),
            disk: 100,
            max_cpus,
            max_memory,
            free_gib: free_gib(&self.home),
            docker_cli: self.command("docker").arg("--version").output().is_ok_and(|out| out.status.success()),
            sources: self.migration_sources(),
        }
    }

    fn migrate_args<'a>(&self, source: &'a str, images: bool) -> Result<Vec<&'a str>, String> {
        if !self.migration_sources().iter().any(|known| known == source) {
            return Err(format!("There is no Docker engine {source} to copy from."));
        }
        let mut args = vec!["--from", source];
        if images {
            args.push("--images");
        }
        Ok(args)
    }

    /// Runs one of the installed scripts to its end, also when the app quits meanwhile.
    fn script(&self, script: &str, args: &[&str]) -> Result<Report, String> {
        let out = self
            .command("/bin/bash")
            .arg(self.prefix().join(script))
            .args(args)
            .stdin(Stdio::null())
            .process_group(0)
            .output()
            .map_err(|e| e.to_string())?;
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        Ok(Report { ok: out.status.success(), lines: text.lines().map(str::to_owned).collect() })
    }

    fn plan_migration(&self, source: &str, images: bool) -> Result<Report, String> {
        let mut args = self.migrate_args(source, images)?;
        args.push("--dry-run");
        self.script("bin/krun-migrate", &args)
    }

    fn is_active(&self) -> bool {
        self.command("docker")
            .args(["context", "show"])
            .output()
            .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).trim() == format!("colima-{PROFILE}"))
    }

    fn switch(&self, on: bool) -> Result<Report, String> {
        self.refuse_while_busy()?;
        self.script(if on { "bin/krun-configure" } else { "bin/krun-unconfigure" }, &["-p", PROFILE])
    }

    fn uninstall(&self, keep_tools: bool) -> Result<Report, String> {
        self.refuse_while_busy()?;
        let mut args = vec!["--profile", PROFILE, "--yes"];
        if keep_tools {
            args.push("--keep-tools");
        }
        let report = self.script("uninstall.sh", &args)?;
        if report.ok {
            for dir in [&self.dir, &self.migration().dir] {
                let _ = fs::remove_dir_all(dir);
            }
        }
        Ok(report)
    }

    fn copy_back_args(&self, target: &str, images: bool, replace: bool) -> Result<Vec<String>, String> {
        if !self.migration_sources().iter().any(|known| known == target) {
            return Err(format!("There is no Docker engine {target} to copy to."));
        }
        let mut args = vec!["--from".to_owned(), format!("colima-{PROFILE}"), "--to".to_owned(), target.replace(':', "-")];
        args.extend(images.then(|| "--images".to_owned()));
        args.extend(replace.then(|| "--force".to_owned()));
        Ok(args)
    }

    fn plan_copy_back(&self, target: &str, images: bool, replace: bool) -> Result<Report, String> {
        let mut args = self.copy_back_args(target, images, replace)?;
        args.push("--dry-run".to_owned());
        self.script("bin/krun-migrate", &args.iter().map(String::as_str).collect::<Vec<_>>())
    }

    fn copy_back(&self, target: &str, images: bool, replace: bool) -> Result<(), String> {
        let args = self.copy_back_args(target, images, replace)?;
        self.migration().launch(
            &format!("back:{target}"),
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
            || Ok(self.prefix().join("bin/krun-migrate")),
        )
    }

    fn refuse_while_busy(&self) -> Result<(), String> {
        let _access = LOCK_ACCESS.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_busy() { Err(BUSY.to_owned()) } else { Ok(()) }
    }

    fn migrate(&self, source: &str, images: bool) -> Result<(), String> {
        let args = self.migrate_args(source, images)?;
        self.migration().launch(source, &args, || Ok(self.prefix().join("bin/krun-migrate")))
    }

    /// Whether `docker` keeps working without Docker Desktop; `fix` installs what is missing with Homebrew.
    fn docker_tools(&self, fix: bool) -> Result<Report, String> {
        if !self.prefix().join("bin/krun-docker-tools").exists() {
            return Err("The installed VM package is too old for this check.".to_owned());
        }
        self.script("bin/krun-docker-tools", if fix { &["--fix"] } else { &[] })
    }

    /// Whether every container gets the SSH agent of the Mac: `off`, `on`, or `mac-hosts`, which is `on` with the
    /// known_hosts of the Mac. `mode` changes it first.
    fn ssh_agent(&self, mode: Option<&str>) -> Result<String, String> {
        let script = "bin/krun-ssh-agent";
        if !self.prefix().join(script).exists() {
            return Err("The installed VM package is too old for this setting.".to_owned());
        }
        if let Some(mode) = mode {
            let args: &[&str] = match mode {
                "off" => &["off", "-p", PROFILE],
                "on" => &["on", "-p", PROFILE],
                "mac-hosts" => &["on", "--mac-hosts", "-p", PROFILE],
                _ => return Err(format!("unknown mode {mode}")),
            };
            self.refuse_while_busy()?;
            let report = self.script(script, args)?;
            if !report.ok {
                return Err(report.lines.join("\n"));
            }
        }
        Ok(self.script(script, &["status", "-p", PROFILE])?.lines.concat())
    }

    fn activate(&self) -> Result<(), String> {
        let out = self
            .command("docker")
            .args(["context", "use", &format!("colima-{PROFILE}")])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            return Ok(());
        }
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }

    fn running_containers(&self) -> Result<Vec<AffectedContainer>, String> {
        let socket = self.prefix().join("home").join(PROFILE).join("docker.sock");
        if !socket.exists() {
            return Ok(Vec::new());
        }
        let docker = |args: &[&str]| {
            let out = Command::new("docker")
                .arg("-H")
                .arg(format!("unix://{}", socket.display()))
                .args(args)
                .output()
                .map_err(|e| e.to_string())?;
            if out.status.success() {
                Ok(String::from_utf8_lossy(&out.stdout).into_owned())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
            }
        };
        let ids = docker(&["ps", "-q"])?;
        if ids.trim().is_empty() {
            return Ok(Vec::new());
        }
        let mut args = vec!["inspect", "--format", "{{.Name}} {{.HostConfig.RestartPolicy.Name}}"];
        args.extend(ids.split_whitespace());
        Ok(parse_containers(&docker(&args)?))
    }
}

/// `krun-docker-tools --undo` removes the packages listed there when the VM is uninstalled.
pub fn note_added_package(name: &str) -> Result<(), String> {
    use std::io::Write;
    let prefix = Stack::from_env()?.prefix();
    fs::create_dir_all(&prefix).map_err(|e| e.to_string())?;
    let mut file =
        File::options().create(true).append(true).open(prefix.join("added-tools")).map_err(|e| e.to_string())?;
    writeln!(file, "package {name}").map_err(|e| e.to_string())
}

fn parse_containers(inspected: &str) -> Vec<AffectedContainer> {
    inspected
        .lines()
        .filter_map(|line| line.trim_start_matches('/').split_once(' '))
        .map(|(name, policy)| AffectedContainer {
            name: name.to_owned(),
            returns: matches!(policy, "always" | "unless-stopped"),
        })
        .collect()
}

fn bundled(app: &tauri::AppHandle) -> Option<PathBuf> {
    newest_bundle(&app.path().resource_dir().ok()?.join("resources/stack"))
}

/// The updater moves the bundle out of its folder, which takes write access to both.
fn needs_admin(exe: &Path) -> bool {
    let writable = |path: &Path| {
        std::ffi::CString::new(path.as_os_str().as_bytes())
            .is_ok_and(|path| unsafe { libc::access(path.as_ptr(), libc::W_OK) } == 0)
    };
    exe.ancestors()
        .find(|dir| dir.extension().is_some_and(|ext| ext == "app"))
        .is_some_and(|app| !writable(app) || !app.parent().is_some_and(writable))
}

fn updater_configured(app: &tauri::AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("pubkey")?.as_str())
        .is_some_and(|key| !key.is_empty())
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce(Stack) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let stack = Stack::from_env()?;
    tokio::task::spawn_blocking(move || f(stack)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn update_status(app: tauri::AppHandle) -> Result<UpdateStatus, String> {
    let configured = updater_configured(&app);
    let tarball = bundled(&app);
    blocking(move |stack| Ok(stack.status(tarball.as_deref(), configured))).await
}

#[tauri::command]
pub async fn stack_containers() -> Result<Vec<AffectedContainer>, String> {
    blocking(|stack| stack.running_containers()).await
}

#[tauri::command]
pub async fn stack_install(app: tauri::AppHandle) -> Result<(), String> {
    let tarball = bundled(&app).ok_or("This build contains no VM package.")?;
    blocking(move |stack| stack.start(&tarball, &["--profile", PROFILE])).await
}

#[tauri::command]
pub async fn stack_setup_info() -> Result<SetupInfo, String> {
    blocking(|stack| Ok(stack.setup_info())).await
}

/// Without `activate` the user's current engine stays the one that `docker` talks to.
#[tauri::command]
pub async fn stack_setup(
    app: tauri::AppHandle,
    cpus: u32,
    memory: u32,
    disk: u32,
    autostart: bool,
    activate: bool,
) -> Result<(), String> {
    let tarball = bundled(&app).ok_or("This build contains no VM package.")?;
    let numbers = [cpus, memory, disk].map(|n| n.to_string());
    blocking(move |stack| {
        let mut args = vec![
            "--profile", PROFILE, "--cpus", &numbers[0], "--memory", &numbers[1], "--disk", &numbers[2],
        ];
        if !autostart {
            args.push("--no-autostart");
        }
        if !activate {
            args.push("--no-activate");
        }
        stack.start(&tarball, &args)
    })
    .await
}

#[tauri::command]
pub async fn stack_migration_plan(source: String, images: bool) -> Result<Report, String> {
    blocking(move |stack| stack.plan_migration(&source, images)).await
}

#[tauri::command]
pub async fn stack_migrate(source: String, images: bool) -> Result<(), String> {
    blocking(move |stack| stack.migrate(&source, images)).await
}

#[tauri::command]
pub async fn stack_migration_dismiss() -> Result<(), String> {
    blocking(|stack| stack.migration().dismiss()).await
}

#[tauri::command]
pub async fn stack_docker_tools(fix: bool) -> Result<Report, String> {
    blocking(move |stack| stack.docker_tools(fix)).await
}

#[tauri::command]
pub async fn stack_ssh_agent(mode: Option<String>) -> Result<String, String> {
    blocking(move |stack| stack.ssh_agent(mode.as_deref())).await
}

#[tauri::command]
pub async fn stack_active() -> Result<bool, String> {
    blocking(|stack| Ok(stack.is_active())).await
}

#[tauri::command]
pub async fn stack_switch(on: bool) -> Result<Report, String> {
    blocking(move |stack| stack.switch(on)).await
}

#[tauri::command]
pub async fn stack_uninstall_plan() -> Result<Report, String> {
    blocking(|stack| stack.script("uninstall.sh", &["--profile", PROFILE, "--dry-run"])).await
}

#[tauri::command]
pub async fn stack_uninstall(keep_tools: bool) -> Result<Report, String> {
    blocking(move |stack| stack.uninstall(keep_tools)).await
}

#[tauri::command]
pub async fn stack_copy_back_plan(target: String, images: bool, replace: bool) -> Result<Report, String> {
    blocking(move |stack| stack.plan_copy_back(&target, images, replace)).await
}

#[tauri::command]
pub async fn stack_copy_back(target: String, images: bool, replace: bool) -> Result<(), String> {
    blocking(move |stack| stack.copy_back(&target, images, replace)).await
}

#[tauri::command]
pub async fn stack_activate() -> Result<(), String> {
    blocking(|stack| stack.activate()).await
}

#[tauri::command]
pub async fn stack_dismiss() -> Result<(), String> {
    blocking(|stack| stack.dismiss()).await
}

/// Runs a program once the process `pid` is gone. Does not end with this app.
fn run_after_exit(pid: u32, program: &str, args: &[&std::ffi::OsStr]) -> std::io::Result<()> {
    Command::new("/bin/sh")
        .args(["-c", r#"while kill -0 "$0" 2>/dev/null; do sleep 0.1; done; exec "$@""#])
        .arg(pid.to_string())
        .arg(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
}

/// Tauri's own restart opens the new app in the background, where its window stays behind the others.
#[tauri::command]
pub fn app_restart(app: tauri::AppHandle) {
    let exe = std::env::current_exe().unwrap_or_default();
    let bundle = exe.ancestors().nth(3).filter(|dir| dir.extension().is_some_and(|e| e == "app"));
    if let Some(bundle) = bundle {
        if run_after_exit(std::process::id(), "/usr/bin/open", &["-n".as_ref(), bundle.as_os_str()]).is_ok() {
            app.exit(0);
            return;
        }
    }
    app.request_restart();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// The installers are found by process name, so two tests would see each other's.
    static SERIAL: Mutex<()> = Mutex::new(());

    struct TempHome(PathBuf);
    impl Drop for TempHome {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture(installed: &str) -> (TempHome, Stack) {
        let home = std::env::temp_dir().join(format!("cui-stack-{}", uuid::Uuid::now_v7()));
        fs::create_dir_all(home.join(".krun-lab")).unwrap();
        fs::write(home.join(".krun-lab/MANIFEST"), format!("bundle {installed}\nbuilt now\n")).unwrap();
        (TempHome(home.clone()), Stack::new(home))
    }

    fn tarball(home: &TempHome, name: &str, script: &str) -> PathBuf {
        let app = home.0.join("app");
        fs::create_dir_all(app.join(name)).unwrap();
        fs::write(app.join(name).join("install.sh"), script).unwrap();
        let path = app.join(format!("{name}.tar.gz"));
        let ok = Command::new("/usr/bin/tar").arg("-C").arg(&app).arg("-czf").arg(&path).arg(name).status().unwrap();
        assert!(ok.success());
        path
    }

    #[test]
    fn the_new_app_waits_for_the_old_one() {
        let done = std::env::temp_dir().join(format!("cui restart {}", uuid::Uuid::now_v7()));
        let mut old = Command::new("/bin/sleep").arg("60").spawn().unwrap();
        run_after_exit(old.id(), "/usr/bin/touch", &[done.as_os_str()]).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(!done.exists(), "started while the old app was still running");
        old.kill().unwrap();
        old.wait().unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        while !done.exists() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(done.exists(), "never started");
        fs::remove_file(done).unwrap();
    }

    fn wait_while_running(stack: &Stack) -> Run {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let run = stack.run();
            if run.state != RunState::Running || Instant::now() > end {
                return run;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Stays running until the test creates `go` in the temporary home.
    const WAITING: &str = "echo '== checks'\nwhile [[ ! -e $HOME/go ]]; do sleep 0.05; done\necho '== verification'\n";

    #[test]
    fn versions_compare_as_numbers() {
        let v = |s| parse_version(s).unwrap();
        assert!(v("krun-lab-20261229-10") > v("krun-lab-20261229-9"));
        assert!(v("krun-lab-20261229-2") > v("krun-lab-20261229"));
        assert!(v("krun-lab-20270101") > v("krun-lab-20261231-12"));
        assert!(v("krun-lab-1.0.0") > v("krun-lab-20270101-3"));
        assert!(v("krun-lab-1.10.0") > v("krun-lab-1.9.3"));
        for bad in ["krun-lab-20261227-round28", "krun-lab-2026", "krun-lab-", "krun-lab-1.2", "krun-lab-1.2.x", "other-20261229"] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn offers_only_a_newer_or_unfinished_stack() {
        let (old, new) = (Some("krun-lab-20261229-3"), Some("krun-lab-20261229-10"));
        assert!(is_offered(old, new, false));
        assert!(!is_offered(new, old, false));
        assert!(!is_offered(new, new, false));
        assert!(is_offered(new, new, true));
        assert!(!is_offered(new, old, true), "an unfinished run never leads to a downgrade");
        assert!(!is_offered(None, new, false), "nothing installed belongs to the first-run setup");
        assert!(!is_offered(None, new, true));
    }

    #[test]
    fn the_ssh_agent_is_switched_by_the_installed_script() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let (home, stack) = fixture("krun-lab-1.0.1");
        assert!(stack.ssh_agent(None).is_err(), "this package has no such script");
        fs::create_dir_all(home.0.join(".krun-lab/bin")).unwrap();
        let script = r#"f=$(dirname "$0")/state
case $1$2 in on--mac-hosts) echo mac-hosts >"$f" ;; on*) echo on >"$f" ;; off*) echo "no VM" >&2; exit 1 ;; esac
[ $1 != status ] || cat "$f" 2>/dev/null || echo off"#;
        fs::write(home.0.join(".krun-lab/bin/krun-ssh-agent"), script).unwrap();
        assert_eq!(stack.ssh_agent(None).unwrap(), "off");
        assert_eq!(stack.ssh_agent(Some("on")).unwrap(), "on");
        assert_eq!(stack.ssh_agent(Some("mac-hosts")).unwrap(), "mac-hosts");
        assert_eq!(stack.ssh_agent(Some("off")).unwrap_err(), "no VM");
        assert!(stack.ssh_agent(Some("--help")).is_err());
        assert_eq!(stack.ssh_agent(None).unwrap(), "mac-hosts");
    }

    #[test]
    fn restart_policies_decide_who_returns() {
        let names = |returns| {
            parse_containers("/a always\n/b unless-stopped\n/c no\n/d on-failure\n")
                .into_iter()
                .filter(|c| c.returns == returns)
                .map(|c| c.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(true), ["a", "b"]);
        assert_eq!(names(false), ["c", "d"]);
    }

    #[test]
    fn installs_and_reports_every_exit_code() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        for code in [0, 2, 3, 4, 5, 6] {
            let (home, stack) = fixture("krun-lab-20261229-3");
            let script = format!(
                "echo '== checks'\necho \"args $* home $HOME colima ${{COLIMA_HOME-unset}}\"\necho '== verification' >&2\nexit {code}\n"
            );
            let path = tarball(&home, "krun-lab-20261229-4", &script);
            stack.start(&path, &["--profile", PROFILE]).unwrap();
            let run = wait_while_running(&stack);
            assert_eq!((run.state, run.code), (RunState::Finished, Some(code)));
            assert_eq!(run.bundle, "krun-lab-20261229-4");
            assert_eq!(run.steps, ["checks", "verification"]);
            assert!(run.log.contains(&format!("args --profile krun home {} colima unset", home.0.display())), "{}", run.log);
            assert!(!stack.dir.join("work").exists());

            stack.dismiss().unwrap();
            assert_eq!(stack.run().state, RunState::Idle);
        }
    }

    #[test]
    fn a_second_start_is_refused_and_a_new_app_reconnects() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let (home, stack) = fixture("krun-lab-20261229-3");
        let path = tarball(&home, "krun-lab-20261229-4", WAITING);
        stack.start(&path, &[]).unwrap();
        assert!(stack.start(&path, &[]).is_err());

        let after_restart = Stack::new(home.0.clone());
        assert_eq!(after_restart.run().state, RunState::Running);
        after_restart.dismiss().unwrap();
        assert_eq!(after_restart.run().state, RunState::Running, "a running update cannot be dismissed");
        fs::write(home.0.join("go"), "").unwrap();
        assert_eq!(wait_while_running(&after_restart).code, Some(0));
    }

    /// Runs only as the child process of the next test.
    #[test]
    fn app_process() {
        let Ok(home) = std::env::var("STACK_TEST_APP_HOME") else { return };
        let stack = Stack::new(home.clone().into());
        stack.start(&PathBuf::from(home).join("app/krun-lab-20261229-4.tar.gz"), &[]).unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }

    #[test]
    fn a_run_survives_the_app() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let (home, stack) = fixture("krun-lab-20261229-3");
        tarball(&home, "krun-lab-20261229-4", WAITING);
        let mut app = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "commands::stack::tests::app_process"])
            .env("STACK_TEST_APP_HOME", &home.0)
            .process_group(0)
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        while stack.run().steps.is_empty() {
            assert!(Instant::now() < end, "the installer did not start");
            std::thread::sleep(Duration::from_millis(20));
        }
        // SAFETY: the process group of the child started above.
        assert_eq!(unsafe { libc::kill(-libc::pid_t::try_from(app.id()).unwrap(), libc::SIGKILL) }, 0);
        app.wait().unwrap();

        assert_eq!(stack.run().state, RunState::Running);
        fs::write(home.0.join("go"), "").unwrap();
        assert_eq!(wait_while_running(&stack).code, Some(0));
    }

    #[test]
    fn a_killed_run_is_interrupted_and_can_start_again() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let (home, stack) = fixture("krun-lab-20261229-3");
        let path = tarball(&home, "krun-lab-20261229-4", "echo $PPID >$HOME/pid\nwhile :; do sleep 0.05; done\n");
        stack.start(&path, &[]).unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        let group = loop {
            if let Ok(pid) = fs::read_to_string(home.0.join("pid")).unwrap_or_default().trim().parse::<i32>() {
                break pid;
            }
            assert!(Instant::now() < end, "the installer did not start");
            std::thread::sleep(Duration::from_millis(20));
        };
        // SAFETY: the runner is the leader of the process group this test started.
        assert_eq!(unsafe { libc::kill(-group, libc::SIGKILL) }, 0);
        assert_eq!(wait_while_running(&stack).state, RunState::Interrupted);

        let path = tarball(&home, "krun-lab-20261229-5", "exit 0\n");
        stack.start(&path, &[]).unwrap();
        assert_eq!(wait_while_running(&stack).code, Some(0));
    }

    #[test]
    fn finds_the_engines_that_can_be_copied() {
        let contexts = "default\tunix:///var/run/docker.sock\ndesktop-linux\tunix:///h/.docker/run/docker.sock\n\
            orbstack\tunix:///h/.orbstack/run/docker.sock\ncolima\tunix:///h/.colima/default/docker.sock\n\
            colima-work\tunix:///h/.colima/work/docker.sock\ncolima-krun\tunix:///h/.krun-lab/home/krun/docker.sock\n\
            colima-far\tssh://server\n";
        assert_eq!(
            migration_sources(contexts, Path::new("/h/.krun-lab")),
            ["desktop", "orbstack", "colima", "colima:work"]
        );
    }

    #[test]
    fn copying_and_installing_exclude_each_other() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let (home, stack) = fixture("krun-lab-20261229-3");
        let script = home.0.join("migrate");
        fs::write(&script, WAITING).unwrap();
        stack.migration().launch("desktop", &[], || Ok(script.clone())).unwrap();
        assert!(stack.start(&tarball(&home, "krun-lab-20261229-4", ""), &[]).is_err());
        assert_eq!(stack.run().state, RunState::Idle);

        fs::write(home.0.join("go"), "").unwrap();
        let run = wait_while_running(&stack.migration());
        assert_eq!((run.code, run.bundle.as_str()), (Some(0), "desktop"));
        assert!(script.exists());
    }

    #[test]
    fn a_broken_package_leaves_nothing_behind() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let (home, stack) = fixture("krun-lab-20261229-3");
        let path = home.0.join("krun-lab-20261229-4.tar.gz");
        fs::write(&path, "no archive").unwrap();
        assert!(stack.start(&path, &[]).unwrap_err().contains("unpack"));
        assert_eq!(stack.run().state, RunState::Idle);
        assert_eq!(fs::read_dir(stack.dir.join("bundles")).unwrap().count(), 0);
    }

    #[test]
    fn keeps_the_installed_and_the_new_bundle() {
        let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let (home, stack) = fixture("krun-lab-20261229-3");
        for name in ["krun-lab-20261228", "krun-lab-20261229-3"] {
            stack.keep(&tarball(&home, name, "")).unwrap();
        }
        stack.start(&tarball(&home, "krun-lab-20261229-4", ""), &[]).unwrap();
        wait_while_running(&stack);
        let mut kept: Vec<_> =
            fs::read_dir(stack.dir.join("bundles")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        kept.sort();
        assert_eq!(kept, ["krun-lab-20261229-3.tar.gz", "krun-lab-20261229-4.tar.gz"]);
    }

    #[test]
    fn the_installer_does_not_see_the_stack_on_its_path() {
        let path = "/h/.krun-lab/libexec:/h/.krun-lab/lima/bin:/opt/homebrew/bin:/usr/bin";
        assert_eq!(path_outside_stack(path, Path::new("/h/.krun-lab")), "/opt/homebrew/bin:/usr/bin");
    }

    #[test]
    fn replacing_the_app_needs_an_admin_only_in_a_protected_folder() {
        use std::os::unix::fs::PermissionsExt;
        let root = TempHome(std::env::temp_dir().join(format!("cui-admin-{}", uuid::Uuid::now_v7())));
        let exe = root.0.join("Applications/ColimaUI.app/Contents/MacOS/colima-ui");
        fs::create_dir_all(&exe).unwrap();
        let apps = root.0.join("Applications");
        assert!(!needs_admin(&exe));
        fs::set_permissions(&apps, fs::Permissions::from_mode(0o555)).unwrap();
        let protected = needs_admin(&exe);
        fs::set_permissions(&apps, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(protected);
        assert!(!needs_admin(Path::new("/usr/bin/true")), "a development build is no bundle");
    }
}
