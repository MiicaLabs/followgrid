use std::collections::HashSet;
use std::sync::mpsc::Receiver;

use followgrid_protocol::Event;
use tauri::{AppHandle, Emitter};

use crate::general;
use crate::windows::{MAIN, POPOVER};

/// Channel the webviews listen on. A plain string, not a URL scheme.
pub const EVENT_CHANNEL: &str = "followgrid-event";

/// Routing table: the windows that receive each daemon event. Every event is named, so a
/// new variant does not compile until it has been routed. The popover only gets what its
/// capture controls display; levels, transcripts and action changes go to `main` alone.
///
/// This narrows what the shell sends. It is not a boundary against a compromised webview:
/// a page that registers a listener without a window target is not filtered by the shell.
pub fn recipients(event: &Event) -> &'static [&'static str] {
    match event {
        Event::MeetingStarted { .. }
        | Event::MeetingStopped { .. }
        | Event::MeetingPaused { .. }
        | Event::Warning(_) => &[MAIN, POPOVER],
        Event::AudioLevel(_)
        | Event::TranscriptDelta(_)
        | Event::MeetingUpdated { .. }
        | Event::ActionStateChanged { .. }
        | Event::ModelProgress { .. } => &[MAIN],
    }
}

/// Relays daemon events to their recipient windows until the daemon drops its sender, and
/// announces each recorded meeting once it is ready.
pub fn forward(app: AppHandle, events: Receiver<Event>) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("followgrid-events".into())
        .spawn(move || {
            let mut preparing = HashSet::new();
            for event in events {
                for label in recipients(&event) {
                    if let Err(error) = app.emit_to(*label, EVENT_CHANNEL, &event) {
                        eprintln!("event forwarding to {label} failed: {error}");
                    }
                }
                match event {
                    Event::MeetingStopped { meeting_id } => {
                        preparing.insert(meeting_id);
                    }
                    Event::MeetingUpdated { meeting_id }
                        if preparing.contains(&meeting_id)
                            && general::announce_when_ready(&app, &meeting_id) =>
                    {
                        preparing.remove(&meeting_id);
                    }
                    _ => {}
                }
            }
        })
        .map(drop)
}

#[cfg(test)]
mod tests {
    use followgrid_protocol::{AudioLevelEvent, AudioSourceDto, TranscriptDeltaEvent, Warning};

    use super::*;

    #[test]
    fn popover_never_receives_transcripts() {
        let delta = Event::TranscriptDelta(TranscriptDeltaEvent {
            meeting_id: "m1".into(),
            source: AudioSourceDto::Mic,
            start_ms: 0,
            end_ms: 500,
            text: "hello".into(),
            is_final: true,
        });
        assert_eq!(recipients(&delta), [MAIN]);
    }

    #[test]
    fn action_changes_go_to_main_only() {
        let changed = Event::ActionStateChanged {
            action_id: "a1".into(),
        };
        assert_eq!(recipients(&changed), [MAIN]);
    }

    #[test]
    fn model_progress_goes_to_main_only() {
        let progress = Event::ModelProgress {
            id: "m".into(),
            done: 1,
            total: 2,
            state: followgrid_protocol::ModelStateDto::Downloading,
            error: None,
        };
        assert_eq!(recipients(&progress), [MAIN]);
    }

    #[test]
    fn capture_status_reaches_both_windows() {
        let level = Event::AudioLevel(AudioLevelEvent {
            source: AudioSourceDto::System,
            rms: 0.1,
            peak: 0.2,
        });
        let started = Event::MeetingStarted {
            meeting_id: "m1".into(),
            title: "Weekly sync".into(),
        };
        let stopped = Event::MeetingStopped {
            meeting_id: "m1".into(),
        };
        let paused = Event::MeetingPaused {
            meeting_id: "m1".into(),
            paused: true,
        };
        let warning = Event::Warning(Warning {
            code: "capture_simulated".into(),
            message: "simulated".into(),
        });
        assert_eq!(recipients(&level), [MAIN]);
        for event in [started, stopped, paused, warning] {
            assert_eq!(recipients(&event), [MAIN, POPOVER], "{event:?}");
        }
    }
}
