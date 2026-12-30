// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The macOS bundle ships `cui` and `colimaui` as links to this binary, see scripts/package-macos.sh.
    let arg0 = std::env::args_os().next().unwrap_or_default();
    match std::path::Path::new(&arg0).file_name().and_then(|name| name.to_str()) {
        Some(name @ ("cui" | "colimaui")) => colima_ui_lib::cli_engine::main(name),
        _ => colima_ui_lib::run(),
    }
}
