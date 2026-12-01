//! Typed errors and non-fatal warnings of the daemon.

use crate::lifecycle::LifecycleState;
use followgrid_audio::CaptureError;
use followgrid_audio::DeviceEvent;
use followgrid_domain::AudioSource;
use followgrid_domain::DomainError;
use followgrid_os::{LockError, PathsError, Unsupported};
use followgrid_protocol::Warning;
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
    #[error("this platform has no settings pane for that permission")]
    NoSettingsPane,
    #[error("could not open the system settings: {0}")]
    SettingsOpen(std::io::Error),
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
    #[error("another Followgrid instance is already running on this data directory")]
    AlreadyRunning,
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

impl From<LockError> for DaemonError {
    fn from(err: LockError) -> Self {
        match err {
            LockError::AlreadyRunning => Self::AlreadyRunning,
            LockError::Io(source) => Self::Io(source),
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
    #[error("audio capture is simulated; this recording contains no real sound")]
    CaptureSimulated,
    #[error("no speech-to-text model is installed; meetings are recorded without a transcript")]
    NoSttProvider,
    #[error("the summary could not be written: {0}")]
    Summary(String),
    #[error("the meeting could not be indexed for search: {0}")]
    Indexing(String),
    #[error("the audio could not be saved: {0}; the meeting continues without a recording")]
    AudioNotSaved(String),
    #[error("the {} was lost; recording continues without it", source_label(*.0))]
    CaptureSourceLost(AudioSource),
    #[error("the {} is recording again", source_label(*.0))]
    CaptureSourceRestored(AudioSource),
}

fn source_label(source: AudioSource) -> &'static str {
    match source {
        AudioSource::Mic => "microphone",
        AudioSource::System => "system audio",
    }
}

impl From<DeviceEvent> for DaemonWarning {
    fn from(event: DeviceEvent) -> Self {
        match event {
            DeviceEvent::Lost(source) => Self::CaptureSourceLost(source),
            DeviceEvent::Restored(source) => Self::CaptureSourceRestored(source),
        }
    }
}

impl DaemonWarning {
    /// Stable identifier for UIs; the text from `Display` is for humans.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::CaptureFallback { .. } => "capture_fallback",
            Self::PowerEvents(_) => "power_events_unavailable",
            Self::NetworkEvents(_) => "network_events_unavailable",
            Self::Transcription(_) => "transcription_failed",
            Self::CaptureResume(_) => "capture_resume_failed",
            Self::Maintenance(_) => "maintenance_failed",
            Self::CaptureSimulated => "capture_simulated",
            Self::NoSttProvider => "no_stt_provider",
            Self::Summary(_) => "summary_failed",
            Self::Indexing(_) => "indexing_failed",
            Self::AudioNotSaved(_) => "audio_not_saved",
            Self::CaptureSourceLost(_) => "capture_source_lost",
            Self::CaptureSourceRestored(_) => "capture_source_restored",
        }
    }
}

impl From<&DaemonWarning> for Warning {
    fn from(warning: &DaemonWarning) -> Self {
        Self {
            code: warning.code().to_owned(),
            message: warning.to_string(),
        }
    }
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
    fn warnings_carry_a_stable_code() {
        let warning = Warning::from(&DaemonWarning::CaptureSimulated);
        assert_eq!(warning.code, "capture_simulated");
        assert!(warning.message.contains("simulated"));
    }

    #[test]
    fn an_unsaved_recording_is_a_named_warning() {
        let warning = Warning::from(&DaemonWarning::AudioNotSaved("disk full".into()));
        assert_eq!(warning.code, "audio_not_saved");
        assert!(warning.message.contains("disk full"));
    }

    #[test]
    fn device_events_become_named_warnings() {
        let lost = Warning::from(&DaemonWarning::from(DeviceEvent::Lost(AudioSource::Mic)));
        assert_eq!(lost.code, "capture_source_lost");
        assert!(lost.message.contains("microphone"));
        let back = Warning::from(&DaemonWarning::from(DeviceEvent::Restored(
            AudioSource::System,
        )));
        assert_eq!(back.code, "capture_source_restored");
        assert!(back.message.contains("system audio"));
    }

    #[test]
    fn lock_errors_map_to_daemon_errors() {
        assert!(matches!(
            DaemonError::from(LockError::AlreadyRunning),
            DaemonError::AlreadyRunning
        ));
    }

    #[test]
    fn converts_to_string() {
        let text: String = DaemonError::NoActiveMeeting.into();
        assert_eq!(text, "no meeting is being recorded");
    }
}
