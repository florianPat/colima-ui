//! Starts and stops the Ollama of this Mac. Everything else goes over its HTTP API, see `src/lib/ollama.svelte.ts`.

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Installation {
    App,
    Brew,
}

fn find(apps: &[PathBuf], brew_prefixes: &[PathBuf]) -> Option<Installation> {
    if apps.iter().any(|dir| dir.join("Ollama.app").is_dir()) {
        return Some(Installation::App);
    }
    brew_prefixes.iter().any(|prefix| prefix.join("opt/ollama").exists()).then_some(Installation::Brew)
}

fn installation() -> Option<Installation> {
    let home = std::env::var("HOME").unwrap_or_default();
    find(
        &["/Applications".into(), Path::new(&home).join("Applications")],
        &["/opt/homebrew".into(), "/usr/local".into()],
    )
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let mut command = Command::new(crate::path_util::resolve_binary(program));
    crate::path_util::apply_path_to_cmd(&mut command);
    let out = command.args(args).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    Err(format!("{program} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()))
}

fn switch(on: bool) -> Result<(), String> {
    match (installation(), on) {
        (Some(Installation::App), true) => run("open", &["-g", "-a", "Ollama"]),
        (Some(Installation::App), false) => run("pkill", &["-x", "Ollama"]),
        (Some(Installation::Brew), true) => run("brew", &["services", "start", "ollama"]),
        (Some(Installation::Brew), false) => run("brew", &["services", "stop", "ollama"]),
        (None, _) => Err("Ollama is not installed.".to_owned()),
    }
}

#[tauri::command]
pub fn ollama_installation() -> Option<Installation> {
    installation()
}

#[tauri::command]
pub async fn ollama_switch(on: bool) -> Result<(), String> {
    tokio::task::spawn_blocking(move || switch(on)).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_comes_before_homebrew() {
        let root = std::env::temp_dir().join(format!("cui-ollama-{}", uuid::Uuid::now_v7()));
        let (apps, brew) = ([root.join("apps")], [root.join("brew")]);
        assert_eq!(find(&apps, &brew), None);
        std::fs::create_dir_all(root.join("brew/opt/ollama")).unwrap();
        assert_eq!(find(&apps, &brew), Some(Installation::Brew));
        std::fs::create_dir_all(root.join("apps/Ollama.app")).unwrap();
        assert_eq!(find(&apps, &brew), Some(Installation::App));
        std::fs::remove_dir_all(root).unwrap();
    }
}
