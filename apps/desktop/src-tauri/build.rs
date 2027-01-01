use tauri_build::{AppManifest, Attributes};

/// App commands that get their own `allow-<name>` permission.
const COMMANDS: &[&str] = &[
    "dispatch",
    "take_play_link",
    "export_file",
    "export_preview",
    "export_destinations",
    "export_reveal",
    "popover_open",
    "popover_fit",
    "tray_menu",
    "general_get",
    "login_set",
    "notify_ready_set",
    "shortcut_get",
    "shortcut_set",
];

fn main() {
    // The frontend bundle is embedded at compile time; an empty directory is enough
    // for `cargo check`, `clippy` and `test` without building the UI first.
    if let Err(error) = std::fs::create_dir_all("../dist") {
        println!("cargo::error=cannot create ../dist: {error}");
        std::process::exit(1);
    }

    let attributes = Attributes::new().app_manifest(AppManifest::new().commands(COMMANDS));
    if let Err(error) = tauri_build::try_build(attributes) {
        println!("cargo::error=tauri build failed: {error:#}");
        std::process::exit(1);
    }
}
