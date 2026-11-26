//! Typed errors and non-fatal warnings of the daemon.

use crate::lifecycle::LifecycleState;
use followgrid_audio::CaptureError;
use followgrid_domain::DomainError;
use followgrid_os::{PathsError, Unsupported};
use followgrid_store::StoreError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DaemonError {
    #[error("data directory error: {0}")]
    Paths(#[from] PathsError),
    #[error("storage error: {0}")]
    Store(StoreError),
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("audio capture error: {0}")]
    Capture(#[from] CaptureError),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid {field}: {reason}")]
    InvalidArgument { field: &'static str, reason: String },
    #[error("no meeting is being recorded")]
    NoActiveMeeting,
    #[error("meeting {0} is already being recorded")]
    MeetingInProgress(String),
    #[error("the audio input is in use by a meeting")]
    CaptureBusy,
    #[error("{entity} not found: {id}")]
    NotFound { entity: &'static str, id: String },
    #[error("could not encode a payload: {0}")]
    Encode(#[from] serde_json::Error),
    #[error("a daemon worker thread panicked")]
    WorkerPanicked,
    #[error("the daemon is not running (state: {0:?})")]
    NotRunning(LifecycleState),
    #[error("illegal lifecycle transition {from:?} -> {to:?}")]
    IllegalTransition {
        from: LifecycleState,
        to: LifecycleState,
    },
}

impl From<StoreError> for DaemonError {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::Domain(inner) => Self::Domain(inner),
            StoreError::NotFound { entity, id } => Self::NotFound { entity, id },
            other => Self::Store(other),
        }
    }
}

impl From<DaemonError> for String {
    fn from(err: DaemonError) -> Self {
        err.to_string()
    }
}

/// Degraded-mode facts the daemon survives but the UI may want to show.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DaemonWarning {
    #[error("platform audio capture unavailable ({reason}); recording silence from a mock backend")]
    CaptureFallback { reason: String },
    #[error("power events unavailable: {0}")]
    PowerEvents(Unsupported),
    #[error("network events unavailable: {0}")]
    NetworkEvents(Unsupported),
    #[error("speech-to-text unavailable: {0}")]
    Transcription(String),
    #[error("could not resume audio capture: {0}")]
    CaptureResume(String),
    #[error("maintenance failed: {0}")]
    Maintenance(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_thread_safe<T: Send + Sync + 'static>() {}

    #[test]
    fn errors_are_thread_safe() {
        assert_thread_safe::<DaemonError>();
        assert_thread_safe::<DaemonWarning>();
    }

    #[test]
    fn converts_to_string() {
        let text: String = DaemonError::NoActiveMeeting.into();
        assert_eq!(text, "no meeting is being recorded");
    }
}
