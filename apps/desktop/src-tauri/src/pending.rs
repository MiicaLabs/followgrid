//! The play link waiting for the main window. A link can arrive before that window exists, so
//! the window asks for it instead of relying on an event it might have missed.

use std::sync::{Mutex, PoisonError};

use crate::play_link::PlayLink;

#[derive(Default)]
pub struct Pending(Mutex<Option<PlayLink>>);

impl Pending {
    /// Keeps the newest link; an older one that was never taken is replaced.
    pub fn set(&self, link: PlayLink) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(link);
    }

    pub fn take(&self) -> Option<PlayLink> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(id: &str, seconds: u32) -> PlayLink {
        PlayLink {
            meeting_id: id.into(),
            seconds,
        }
    }

    #[test]
    fn the_latest_link_wins_and_taking_it_clears_it() {
        let pending = Pending::default();
        assert_eq!(pending.take(), None);
        pending.set(link("a", 1));
        pending.set(link("b", 2));
        assert_eq!(pending.take(), Some(link("b", 2)));
        assert_eq!(pending.take(), None);
    }
}
