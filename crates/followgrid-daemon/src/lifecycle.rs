//! Daemon lifecycle and the sleep/wake gate that decides when capture may run.

use crate::error::DaemonError;
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleState {
    Starting,
    Running,
    Stopping,
    Stopped,
}

impl LifecycleState {
    #[must_use]
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Starting, Self::Running | Self::Stopping)
                | (Self::Running, Self::Stopping)
                | (Self::Stopping, Self::Stopped)
        )
    }
}

/// Shared, thread-safe holder of the current [`LifecycleState`].
#[derive(Debug)]
pub struct Lifecycle {
    state: Mutex<LifecycleState>,
}

impl Lifecycle {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Mutex::new(LifecycleState::Starting),
        }
    }

    #[must_use]
    pub fn state(&self) -> LifecycleState {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn transition(&self, next: LifecycleState) -> Result<(), DaemonError> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !state.can_transition_to(next) {
            return Err(DaemonError::IllegalTransition {
                from: *state,
                to: next,
            });
        }
        *state = next;
        Ok(())
    }
}

impl Default for Lifecycle {
    fn default() -> Self {
        Self::new()
    }
}

/// Capture may run only when neither the user nor the OS (sleep) has paused it.
/// The two reasons are tracked apart so a wake never overrides a user pause.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CaptureGate {
    user_paused: bool,
    asleep: bool,
}

impl CaptureGate {
    #[must_use]
    pub fn should_capture(self) -> bool {
        !self.user_paused && !self.asleep
    }

    #[must_use]
    pub fn user_paused(self) -> bool {
        self.user_paused
    }

    pub fn set_user_paused(&mut self, paused: bool) {
        self.user_paused = paused;
    }

    pub fn set_asleep(&mut self, asleep: bool) {
        self.asleep = asleep;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_happy_path() {
        let lc = Lifecycle::new();
        assert_eq!(lc.state(), LifecycleState::Starting);
        lc.transition(LifecycleState::Running).unwrap();
        lc.transition(LifecycleState::Stopping).unwrap();
        lc.transition(LifecycleState::Stopped).unwrap();
        assert_eq!(lc.state(), LifecycleState::Stopped);
    }

    #[test]
    fn rejects_illegal_transitions() {
        let lc = Lifecycle::new();
        assert!(matches!(
            lc.transition(LifecycleState::Stopped),
            Err(DaemonError::IllegalTransition { .. })
        ));
        lc.transition(LifecycleState::Running).unwrap();
        assert!(lc.transition(LifecycleState::Starting).is_err());
        lc.transition(LifecycleState::Stopping).unwrap();
        assert!(lc.transition(LifecycleState::Running).is_err());
    }

    #[test]
    fn wake_does_not_override_a_user_pause() {
        let mut gate = CaptureGate::default();
        assert!(gate.should_capture());
        gate.set_user_paused(true);
        gate.set_asleep(true);
        gate.set_asleep(false);
        assert!(!gate.should_capture());
        gate.set_user_paused(false);
        assert!(gate.should_capture());
    }
}
