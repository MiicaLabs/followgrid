use std::sync::PoisonError;

use followgrid_daemon::Line;
use followgrid_protocol::{Command, ExportFormatDto, ExportOptionsDto};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::export_folder;
use crate::general::ReadyText;
use crate::pending::{Destination, Pending};
use crate::play_link::is_id;
use crate::state::AppState;
use crate::windows::{MAIN, POPOVER};

/// Capabilities cannot tell commands apart (they all go through `dispatch`), so the
/// shell enforces which window may send what. Default-deny: an unknown window gets
/// nothing, and each window's rule names every command, so adding a variant to the
/// protocol does not compile until both windows have been decided.
pub fn is_allowed(window_label: &str, command: &Command) -> bool {
    match window_label {
        MAIN => main_may_send(command),
        POPOVER => popover_may_send(command),
        _ => false,
    }
}

/// The main window owns browsing, review and deletion.
fn main_may_send(command: &Command) -> bool {
    match command {
        Command::MeetingStart { .. }
        | Command::MeetingPause
        | Command::MeetingStop
        | Command::CaptureGet
        | Command::NoteUpsert { .. }
        | Command::ActionApprove { .. }
        | Command::ActionReject { .. }
        | Command::SearchMeetings { .. }
        | Command::DeleteMeeting { .. }
        | Command::ListMeetings { .. }
        | Command::ListActionCards { .. }
        | Command::ListNotes { .. }
        | Command::ListSegments { .. }
        | Command::ExportMarkdown { .. }
        | Command::MeetingSummaryGet { .. }
        | Command::AudioTestStart { .. }
        | Command::AudioTestStop
        | Command::AudioSettingsGet
        | Command::AudioSettingsSet { .. }
        | Command::AudioAppsGet
        | Command::AudioAppSet { .. }
        | Command::AiSettingsGet
        | Command::AiSettingsSet { .. }
        | Command::LocalStrictSet { .. }
        | Command::AiKeySet { .. }
        | Command::AiKeyClear { .. }
        | Command::AiModelsList { .. }
        | Command::ModelsList
        | Command::ModelInstall { .. }
        | Command::ModelCancel { .. }
        | Command::ModelDelete { .. }
        | Command::PermissionsGet
        | Command::PermissionSettingsOpen { .. }
        | Command::MeetingTranscribe { .. }
        | Command::MeetingSummarize { .. }
        | Command::MeetingRename { .. } => true,
    }
}

/// The popover only drives capture: it never writes notes, reads past meetings,
/// reviews actions or deletes anything.
fn popover_may_send(command: &Command) -> bool {
    match command {
        Command::MeetingStart { .. }
        | Command::MeetingPause
        | Command::MeetingStop
        | Command::CaptureGet => true,
        Command::NoteUpsert { .. }
        | Command::ActionApprove { .. }
        | Command::ActionReject { .. }
        | Command::SearchMeetings { .. }
        | Command::DeleteMeeting { .. }
        | Command::ListMeetings { .. }
        | Command::ListActionCards { .. }
        | Command::ListNotes { .. }
        | Command::ListSegments { .. }
        | Command::ExportMarkdown { .. }
        | Command::MeetingSummaryGet { .. }
        | Command::AudioTestStart { .. }
        | Command::AudioTestStop
        | Command::AudioSettingsGet
        | Command::AudioSettingsSet { .. }
        | Command::AudioAppsGet
        | Command::AudioAppSet { .. }
        | Command::AiSettingsGet
        | Command::AiSettingsSet { .. }
        | Command::LocalStrictSet { .. }
        | Command::AiKeySet { .. }
        | Command::AiKeyClear { .. }
        | Command::AiModelsList { .. }
        | Command::ModelsList
        | Command::ModelInstall { .. }
        | Command::ModelCancel { .. }
        | Command::ModelDelete { .. }
        | Command::PermissionsGet
        | Command::PermissionSettingsOpen { .. }
        | Command::MeetingTranscribe { .. }
        | Command::MeetingSummarize { .. }
        | Command::MeetingRename { .. } => false,
    }
}

pub(crate) fn main_only(window_label: &str) -> Result<(), String> {
    if window_label == MAIN {
        Ok(())
    } else {
        Err("not allowed from this window".to_owned())
    }
}

fn popover_only(window_label: &str) -> Result<(), String> {
    if window_label == POPOVER {
        Ok(())
    } else {
        Err("not allowed from this window".to_owned())
    }
}

/// Opens the main window, on a place when one is named. The popover can only point at it: what
/// is there stays in the main window. `async`, so the window is not created inside the call.
#[tauri::command]
pub async fn popover_open(
    window: WebviewWindow,
    app: AppHandle,
    to: Option<Destination>,
) -> Result<(), String> {
    popover_only(window.label())?;
    if let Some(Destination::Meeting { meeting_id }) = &to
        && !is_id(meeting_id)
    {
        return Err("invalid meeting id".to_owned());
    }
    crate::open_main(&app, to).map_err(|error| error.to_string())
}

/// Fits the popover window to its content. Not `async`: it must run on the main thread.
#[tauri::command]
pub fn popover_fit(window: WebviewWindow, height: f64) -> Result<(), String> {
    popover_only(window.label())?;
    crate::windows::fit_popover(&window, height).map_err(|error| error.to_string())
}

/// The menu bar icon's menu and the notification's text, in the language the popover shows. Not `async`: menus are built on
/// the main thread.
#[tauri::command]
pub fn tray_menu(
    window: WebviewWindow,
    app: AppHandle,
    open: String,
    panel: String,
    quit: String,
    ready: String,
) -> Result<(), String> {
    popover_only(window.label())?;
    *app.state::<ReadyText>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = ready;
    crate::tray::relabel(&app, [&open, &panel, &quit]).map_err(|error| error.to_string())
}

/// The destination waiting for the main window, if any; no other window may ask.
fn take_for(window_label: &str, pending: &Pending) -> Result<Option<Destination>, String> {
    main_only(window_label)?;
    Ok(pending.take())
}

/// Where an export goes. The webview names a place, never a path.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportDestination {
    /// The system downloads folder.
    Downloads,
    /// The folder of the last successful export.
    Last,
    /// A folder picked in the system dialog.
    Choose,
}

/// The folder names the export dialog offers; `None` when the place does not exist.
#[derive(Debug, Serialize)]
pub struct ExportDestinations {
    pub downloads: Option<String>,
    pub last: Option<String>,
}

/// The main window's view of the two folders it may ask for by name.
#[tauri::command]
pub fn export_destinations(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<ExportDestinations, String> {
    main_only(window.label())?;
    let path = app.path();
    Ok(ExportDestinations {
        downloads: path
            .download_dir()
            .ok()
            .and_then(|dir| export_folder::display_name(&dir)),
        last: path
            .app_config_dir()
            .ok()
            .and_then(|dir| export_folder::read(&dir))
            .and_then(|dir| export_folder::display_name(&dir)),
    })
}

/// The lines of the PDF or DOCX file a meeting would be saved as, for the dialog's preview.
#[tauri::command]
pub async fn export_preview(
    window: WebviewWindow,
    state: State<'_, AppState>,
    meeting_id: String,
    options: ExportOptionsDto,
    format: ExportFormatDto,
) -> Result<Vec<Line>, String> {
    main_only(window.label())?;
    let handle = state.handle();
    tauri::async_runtime::spawn_blocking(move || {
        handle
            .export_preview(&meeting_id, options, format)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Saves a meeting as a Markdown, PDF or DOCX file in the chosen place, and returns the file's name; `None`
/// when the user cancels the folder picker. The folder is resolved here and never crosses the
/// webview boundary.
#[tauri::command]
pub async fn export_file(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    meeting_id: String,
    options: ExportOptionsDto,
    format: ExportFormatDto,
    destination: ExportDestination,
) -> Result<Option<String>, String> {
    main_only(window.label())?;
    let handle = state.handle();
    // The picker and the write both block; keep them off the thread that drives the webviews.
    tauri::async_runtime::spawn_blocking(move || {
        let config = app.path().app_config_dir().ok();
        let folder = match destination {
            ExportDestination::Downloads => app
                .path()
                .download_dir()
                .map_err(|error| error.to_string())?,
            ExportDestination::Last => config
                .as_deref()
                .and_then(export_folder::read)
                .ok_or_else(|| "no previous export folder".to_owned())?,
            ExportDestination::Choose => {
                let picked = app
                    .dialog()
                    .file()
                    .set_parent(&window)
                    .blocking_pick_folder();
                let Some(folder) = picked else {
                    return Ok(None);
                };
                folder.into_path().map_err(|error| error.to_string())?
            }
        };
        let path = handle
            .export_to(&meeting_id, &folder, options, format)
            .map_err(|error| error.to_string())?;
        // Remembering the folder is a convenience: a failure to write it must not fail the export.
        if let Some(config) = config {
            let _ = export_folder::write(&config, &folder);
        }
        Ok(path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// `name` when it is a plain file name, never a path that could leave the folder.
fn plain_name(name: &str) -> Option<&str> {
    (std::path::Path::new(name).file_name()? == name).then_some(name)
}

/// Shows a file of the last export folder in Finder or Explorer; on Linux, opens the folder.
#[tauri::command]
pub fn export_reveal(window: WebviewWindow, app: AppHandle, name: String) -> Result<(), String> {
    main_only(window.label())?;
    let name = plain_name(&name).ok_or_else(|| "not a file name".to_owned())?;
    let folder = app
        .path()
        .app_config_dir()
        .ok()
        .and_then(|dir| export_folder::read(&dir))
        .ok_or_else(|| "no export folder".to_owned())?;
    let path = folder.join(name);
    if !path.is_file() {
        return Err("the file is no longer there".to_owned());
    }
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg("-R").arg(&path);
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut command = std::process::Command::new("explorer");
        // Explorer parses `/select,"path"` itself: an argument quoted as a whole is not understood
        // when the path has spaces. A Windows path cannot contain `"`, so it cannot close the quote.
        command.raw_arg(format!("/select,\"{}\"", path.display()));
        command
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(&folder);
        command
    };
    command.spawn().map(drop).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn take_play_link(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<Destination>, String> {
    take_for(window.label(), &state.pending)
}

#[tauri::command]
pub async fn dispatch(
    window: WebviewWindow,
    state: State<'_, AppState>,
    command: Command,
) -> Result<serde_json::Value, String> {
    if !is_allowed(window.label(), &command) {
        return Err(format!(
            "window \"{}\" may not send this command",
            window.label()
        ));
    }
    // `DaemonHandle::dispatch` runs as the desktop UI, the only origin that may approve actions.
    let handle = state.handle();
    // The daemon call blocks; keep it off the thread that drives the webviews.
    let reply = tauri::async_runtime::spawn_blocking(move || handle.dispatch(command))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    serde_json::to_value(reply).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_file_name_can_be_revealed() {
        assert_eq!(plain_name("notes.md"), Some("notes.md"));
        assert_eq!(plain_name("../notes.md"), None);
        assert_eq!(plain_name("/etc/passwd"), None);
        assert_eq!(plain_name("a/b.md"), None);
        assert_eq!(plain_name(".."), None);
        assert_eq!(plain_name(""), None);
    }

    #[test]
    fn a_play_link_is_handed_to_the_main_window_once_and_to_no_other() {
        let pending = Pending::default();
        let link = Destination::Play(crate::play_link::PlayLink {
            meeting_id: "m1".into(),
            seconds: 5,
        });
        pending.set(link.clone());
        assert!(take_for(POPOVER, &pending).is_err());
        assert!(take_for("other", &pending).is_err());
        // The refusals did not consume it.
        assert_eq!(take_for(MAIN, &pending).unwrap(), Some(link));
        assert_eq!(take_for(MAIN, &pending).unwrap(), None);
    }

    #[test]
    fn only_the_main_window_passes_the_main_only_check() {
        assert!(main_only(MAIN).is_ok());
        assert!(main_only(POPOVER).is_err());
        assert!(main_only("other").is_err());
    }
}
