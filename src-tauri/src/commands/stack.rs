//! Updates the VM stack in `~/.krun-lab` from the bundle that ships inside the app.
//!
//! `install.sh` runs detached and reports through files in `~/.colima-ui/stack`,
//! so an update survives closing the app and any later start can follow it:
//! `lock` is held as long as it runs, `exit` holds its exit code afterwards.

use serde::Serialize;
use std::fs::{self, File};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use tauri::Manager;

const PROFILE: &str = "krun";
const LOG_TAIL: usize = 64 * 1024;

/// stdin is the lock: only this shell holds it. The VM processes that `install.sh`
/// leaves behind get /dev/null and cannot keep the lock.
const RUNNER: &str = r#"cd "$0" || exit
/bin/bash work/*/install.sh "$@" </dev/null >log 2>&1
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
    installed: Option<String>,
    bundled: Option<String>,
    offered: bool,
    run: Run,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct AffectedContainer {
    name: String,
    returns: bool,
}

/// `krun-lab-YYYYMMDD[-N]` as numbers.
fn parse_version(name: &str) -> Option<(u32, u32)> {
    let version = name.strip_prefix("krun-lab-")?;
    let (date, n) = version.split_once('-').unwrap_or((version, "0"));
    if date.len() != 8 {
        return None;
    }
    Some((date.parse().ok()?, n.parse().ok()?))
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

struct Stack {
    home: PathBuf,
    dir: PathBuf,
}

impl Stack {
    fn new(home: PathBuf) -> Self {
        let dir = home.join(".colima-ui/stack");
        Self { home, dir }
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

    fn start(&self, tarball: &Path, args: &[&str]) -> Result<(), String> {
        let _access = LOCK_ACCESS.lock().unwrap_or_else(PoisonError::into_inner);
        let bundle = bundle_name(tarball).ok_or("not a VM package")?.to_owned();
        crate::path_util::ensure_private_dir(&self.dir).map_err(|e| e.to_string())?;
        let lock = self.lock_file().map_err(|e| e.to_string())?;
        if lock.try_lock().is_err() || installer_process_exists() {
            return Err("The VM package is already being installed.".to_owned());
        }
        self.clear()?;
        let prepared = self.unpack(tarball).and_then(|()| {
            self.drop_old_bundles(&bundle);
            fs::write(self.dir.join("bundle"), &bundle).map_err(|e| e.to_string())?;
            let prefix = self.prefix();
            let path = path_outside_stack(&std::env::var("PATH").unwrap_or_default(), &prefix);
            Command::new("/bin/bash")
                .arg("-c")
                .arg(RUNNER)
                .arg(&self.dir)
                .args(args)
                .env("HOME", &self.home)
                .env("PATH", path)
                .env_remove("COLIMA_HOME")
                .stdin(lock)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                // launchd ends the process group of an app together with the app.
                .process_group(0)
                .spawn()
                .map_err(|e| e.to_string())
        });
        match prepared {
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

    fn unpack(&self, tarball: &Path) -> Result<(), String> {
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
            return Ok(());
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
            offered: is_offered(installed.as_deref(), bundled_name.as_deref(), self.unfinished()),
            installed,
            bundled: bundled_name,
            run: self.run(),
        }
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
pub async fn stack_dismiss() -> Result<(), String> {
    blocking(|stack| stack.dismiss()).await
}

#[tauri::command]
pub fn app_restart(app: tauri::AppHandle) {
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
        for bad in ["krun-lab-20261227-round28", "krun-lab-2026", "krun-lab-", "other-20261229"] {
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
}
