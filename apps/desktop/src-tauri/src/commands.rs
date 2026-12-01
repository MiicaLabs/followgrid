use followgrid_protocol::Command;
use tauri::{State, WebviewWindow};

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
        | Command::NoteUpsert { .. }
        | Command::ActionApprove { .. }
        | Command::ActionReject { .. }
        | Command::SearchMeetings { .. }
        | Command::DeleteMeeting { .. }
        | Command::ListMeetings { .. }
        | Command::ListActionCards { .. }
        | Command::ListNotes { .. }
        | Command::ListSegments { .. }
        | Command::MeetingSummaryGet { .. }
        | Command::AudioTestStart { .. }
        | Command::AudioTestStop
        | Command::AudioSettingsGet
        | Command::AudioSettingsSet { .. }
        | Command::AiSettingsGet
        | Command::AiSettingsSet { .. }
        | Command::AiKeySet { .. }
        | Command::AiKeyClear
        | Command::PermissionsGet
        | Command::PermissionSettingsOpen { .. } => true,
    }
}

/// The popover only drives capture and quick notes: it never reads past meetings,
/// reviews actions or deletes anything.
fn popover_may_send(command: &Command) -> bool {
    match command {
        Command::MeetingStart { .. }
        | Command::MeetingPause
        | Command::MeetingStop
        | Command::NoteUpsert { .. } => true,
        Command::ActionApprove { .. }
        | Command::ActionReject { .. }
        | Command::SearchMeetings { .. }
        | Command::DeleteMeeting { .. }
        | Command::ListMeetings { .. }
        | Command::ListActionCards { .. }
        | Command::ListNotes { .. }
        | Command::ListSegments { .. }
        | Command::MeetingSummaryGet { .. }
        | Command::AudioTestStart { .. }
        | Command::AudioTestStop
        | Command::AudioSettingsGet
        | Command::AudioSettingsSet { .. }
        | Command::AiSettingsGet
        | Command::AiSettingsSet { .. }
        | Command::AiKeySet { .. }
        | Command::AiKeyClear
        | Command::PermissionsGet
        | Command::PermissionSettingsOpen { .. } => false,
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
    // `DaemonHandle::dispatch` runs as the desktop UI, the only origin that may approve actions.
    let handle = state.handle();
    // The daemon call blocks; keep it off the thread that drives the webviews.
    let reply = tauri::async_runtime::spawn_blocking(move || handle.dispatch(command))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    serde_json::to_value(reply).map_err(|error| error.to_string())
}
