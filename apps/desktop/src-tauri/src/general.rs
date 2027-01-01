//! The General preferences kept outside the daemon: opening at login, which the system holds, and
//! the notification that a meeting is ready, kept in the shell's config folder.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use followgrid_daemon::CommandReply;
use followgrid_os::{LoginItem, login_item, set_login_item};
use followgrid_protocol::{Command, MeetingStatusDto, TranscriptStateDto};
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_notification::NotificationExt;

use crate::commands::main_only;
use crate::state::AppState;
use crate::windows::MAIN;

/// Present when the notification is on.
const FILE: &str = "notify-ready";
/// A meeting that just ended is among the latest ones.
const LATEST: u32 = 50;

/// What the notification says, in the language the app shows. Never a meeting title: a
/// notification can be read on a locked screen.
#[derive(Default)]
pub struct ReadyText(pub Mutex<String>);

fn read(config_dir: &Path) -> io::Result<bool> {
    config_dir.join(FILE).try_exists()
}

fn write(config_dir: &Path, on: bool) -> io::Result<()> {
    if on {
        fs::create_dir_all(config_dir)?;
        return fs::write(config_dir.join(FILE), "");
    }
    match fs::remove_file(config_dir.join(FILE)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[derive(Debug, Serialize)]
pub struct General {
    /// `on`, `off`, or `blocked` when the system settings refuse it; `None` where unsupported.
    login: Option<&'static str>,
    notify_ready: bool,
}

fn general(app: &AppHandle) -> Result<General, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?;
    Ok(General {
        login: login_item().map(|item| match item {
            LoginItem::On => "on",
            LoginItem::Off => "off",
            LoginItem::Blocked => "blocked",
        }),
        notify_ready: read(&dir).map_err(|error| error.to_string())?,
    })
}

#[tauri::command]
pub async fn general_get(window: WebviewWindow, app: AppHandle) -> Result<General, String> {
    main_only(window.label())?;
    general(&app)
}

#[tauri::command]
pub async fn login_set(window: WebviewWindow, app: AppHandle, on: bool) -> Result<General, String> {
    main_only(window.label())?;
    set_login_item(on)?;
    general(&app)
}

#[tauri::command]
pub async fn notify_ready_set(
    window: WebviewWindow,
    app: AppHandle,
    on: bool,
) -> Result<General, String> {
    main_only(window.label())?;
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?;
    write(&dir, on).map_err(|error| error.to_string())?;
    general(&app)
}

/// Whether the work after the call is over for this meeting, and if so whether it was
/// transcribed; `None` while it goes on.
fn outcome(status: MeetingStatusDto, transcript: TranscriptStateDto) -> Option<bool> {
    (status == MeetingStatusDto::Ready).then_some(transcript == TranscriptStateDto::Done)
}

/// Tells the user their meeting is transcribed, when they asked for it and are not looking at the
/// app. `true` once there is nothing left to wait for.
pub fn announce_when_ready(app: &AppHandle, meeting_id: &str) -> bool {
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };
    let Ok(CommandReply::Meetings(meetings)) = state.handle().dispatch(Command::ListMeetings {
        limit: LATEST,
        offset: 0,
    }) else {
        return false;
    };
    let Some(meeting) = meetings.iter().find(|meeting| meeting.id == meeting_id) else {
        return true;
    };
    let Some(transcribed) = outcome(meeting.status, meeting.transcript_state) else {
        return false;
    };
    let on = app
        .path()
        .app_config_dir()
        .is_ok_and(|dir| read(&dir).unwrap_or(false));
    let looking = app
        .get_webview_window(MAIN)
        .is_some_and(|window| window.is_focused().unwrap_or(false));
    if transcribed && on && !looking {
        let text = app
            .state::<ReadyText>()
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let sent = app
            .notification()
            .builder()
            .title("Followgrid")
            .body(text)
            .show();
        if let Err(error) = sent {
            eprintln!("cannot notify that a meeting is ready: {error}");
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notification_is_off_until_turned_on_and_can_be_turned_off_twice() {
        let config = tempfile::tempdir().unwrap();
        let dir = config.path().join("not-created-yet");
        assert!(!read(&dir).unwrap());
        write(&dir, false).unwrap();
        write(&dir, true).unwrap();
        assert!(read(&dir).unwrap());
        write(&dir, false).unwrap();
        write(&dir, false).unwrap();
        assert!(!read(&dir).unwrap());
    }

    #[test]
    fn only_a_finished_and_transcribed_meeting_is_announced() {
        use MeetingStatusDto::{Preparing, Ready};
        use TranscriptStateDto::{Done, Failed, Pending};
        assert_eq!(outcome(Preparing, Pending), None);
        assert_eq!(outcome(Preparing, Done), None);
        assert_eq!(outcome(Ready, Done), Some(true));
        assert_eq!(outcome(Ready, Failed), Some(false));
    }
}
