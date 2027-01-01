//! Where the main window should go next, asked by a play link or by the popover. The request
//! can arrive before that window exists, so the window asks for it instead of relying on an
//! event it might have missed.

use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::play_link::PlayLink;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "view", rename_all = "snake_case")]
pub enum Destination {
    /// Starts playback, so only a link may ask for it: the popover cannot send it.
    #[serde(skip_deserializing)]
    Play(PlayLink),
    Meeting {
        meeting_id: String,
    },
    Settings,
}

#[derive(Default)]
pub struct Pending(Mutex<Option<Destination>>);

impl Pending {
    /// Keeps the newest request; an older one that was never taken is replaced.
    pub fn set(&self, to: Destination) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(to);
    }

    pub fn take(&self) -> Option<Destination> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meeting(id: &str) -> Destination {
        Destination::Meeting {
            meeting_id: id.into(),
        }
    }

    #[test]
    fn the_latest_request_wins_and_taking_it_clears_it() {
        let pending = Pending::default();
        assert_eq!(pending.take(), None);
        pending.set(meeting("a"));
        pending.set(Destination::Settings);
        assert_eq!(pending.take(), Some(Destination::Settings));
        assert_eq!(pending.take(), None);
    }

    #[test]
    fn a_window_cannot_ask_for_playback() {
        let asked = r#"{"view":"play","meeting_id":"m1","seconds":3}"#;
        assert!(serde_json::from_str::<Destination>(asked).is_err());
        let link = Destination::Play(PlayLink {
            meeting_id: "m1".into(),
            seconds: 3,
        });
        assert_eq!(
            serde_json::to_value(link).unwrap(),
            serde_json::json!({"view": "play", "meeting_id": "m1", "seconds": 3})
        );
    }
}
