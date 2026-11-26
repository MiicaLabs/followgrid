use followgrid_protocol::Command;
use tauri::{State, WebviewWindow};

use crate::state::AppState;
use crate::windows::{MAIN, POPOVER};

/// Capabilities cannot tell commands apart (they all go through `dispatch`), so the
/// shell enforces which window may send what: only `main` can search or review actions.
pub fn is_allowed(window_label: &str, command: &Command) -> bool {
    match window_label {
        MAIN => true,
        POPOVER => matches!(
            command,
            Command::MeetingStart { .. }
                | Command::MeetingPause
                | Command::MeetingStop
                | Command::NoteUpsert { .. }
        ),
        _ => false,
    }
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
    let handle = state.handle();
    // The daemon call blocks; keep it off the thread that drives the webviews.
    let reply = tauri::async_runtime::spawn_blocking(move || handle.dispatch(command))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    serde_json::to_value(reply).map_err(|error| error.to_string())
}
