//! The global shortcut that starts or stops the capture from any application. It is kept in
//! the shell's config folder; pressing it tells the popover, which owns start and stop.

use std::fs;
use std::io;
use std::path::Path;

use serde::Serialize;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::windows::{MAIN, POPOVER};

const FILE: &str = "shortcut.txt";
/// ⌥⌘R on macOS, Ctrl+Alt+R elsewhere.
const DEFAULT: &str = "CmdOrCtrl+Alt+R";
/// Event telling the popover to start or stop the capture.
pub const EVENT: &str = "followgrid-shortcut";

/// The saved shortcut, or the default when none was saved.
fn read(config_dir: &Path) -> String {
    fs::read_to_string(config_dir.join(FILE))
        .map(|text| text.trim().to_owned())
        .ok()
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| DEFAULT.to_owned())
}

fn write(config_dir: &Path, accelerator: &str) -> io::Result<()> {
    fs::create_dir_all(config_dir)?;
    fs::write(config_dir.join(FILE), accelerator)
}

fn config_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|error| error.to_string())
}

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _, event| {
            if event.state == ShortcutState::Pressed
                && let Err(error) = app.emit_to(POPOVER, EVENT, ())
            {
                eprintln!("cannot tell the popover about the shortcut: {error}");
            }
        })
        .build()
}

/// Registers the saved shortcut at start; another application holding it leaves it inactive.
pub fn register_saved(app: &AppHandle) {
    let Ok(dir) = config_dir(app) else { return };
    if let Err(error) = app.global_shortcut().register(read(&dir).as_str()) {
        eprintln!("cannot register the global shortcut: {error}");
    }
}

#[derive(Debug, Serialize)]
pub struct ShortcutInfo {
    pub accelerator: String,
    /// False when the system refused it, for instance because another application holds it.
    pub active: bool,
}

fn info(app: &AppHandle, accelerator: String) -> ShortcutInfo {
    let active = app.global_shortcut().is_registered(accelerator.as_str());
    ShortcutInfo {
        accelerator,
        active,
    }
}

// Async so the plugin's hop to the main thread never waits on the main thread itself.
#[tauri::command]
pub async fn shortcut_get(window: WebviewWindow, app: AppHandle) -> Result<ShortcutInfo, String> {
    if window.label() != MAIN {
        return Err("not allowed from this window".to_owned());
    }
    Ok(info(&app, read(&config_dir(&app)?)))
}

/// Registers `accelerator` in place of the saved one, then saves it. A shortcut the system
/// refuses keeps the old one.
#[tauri::command]
pub async fn shortcut_set(
    window: WebviewWindow,
    app: AppHandle,
    accelerator: String,
) -> Result<ShortcutInfo, String> {
    if window.label() != MAIN {
        return Err("not allowed from this window".to_owned());
    }
    let new: Shortcut = accelerator
        .parse()
        .map_err(|_| "invalid shortcut".to_owned())?;
    let dir = config_dir(&app)?;
    let old = read(&dir).parse::<Shortcut>().ok();
    let shortcuts = app.global_shortcut();
    if !shortcuts.is_registered(new) {
        shortcuts.register(new).map_err(|error| error.to_string())?;
    }
    if let Some(old) = old.filter(|old| old.id() != new.id()) {
        let _ = shortcuts.unregister(old);
    }
    write(&dir, &accelerator).map_err(|error| error.to_string())?;
    Ok(info(&app, accelerator))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_shortcut_reads_back_and_nothing_saved_reads_as_the_default() {
        let config = tempfile::tempdir().unwrap();
        assert_eq!(read(config.path()), DEFAULT);
        write(config.path(), "Alt+Super+K").unwrap();
        assert_eq!(read(config.path()), "Alt+Super+K");
        assert!(DEFAULT.parse::<Shortcut>().is_ok());
    }
}
