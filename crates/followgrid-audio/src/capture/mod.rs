//! Capture abstraction: one trait, per-source frames, platform backends and a mock.

use followgrid_domain::AudioSource;
use std::borrow::Cow;
use std::time::Instant;
use thiserror::Error;

pub mod convert;
pub mod mock;
#[cfg(any(target_os = "macos", target_os = "windows", test))]
mod session;
#[cfg(any(target_os = "windows", test))]
mod wasapi_rules;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

/// Errors raised by capture backends.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CaptureError {
    #[error("capture backend `{backend}` is not supported on this platform")]
    Unsupported { backend: &'static str },
    #[error("capture backend `{backend}` is not implemented yet")]
    NotImplemented { backend: &'static str },
    #[error("invalid capture configuration: {0}")]
    InvalidConfig(&'static str),
    #[error("capture is already running")]
    AlreadyRunning,
    #[error("capture is not running")]
    NotRunning,
    #[error("audio source {0:?} is not part of this capture session")]
    SourceUnavailable(AudioSource),
    #[error("audio permission denied")]
    PermissionDenied,
    /// An operating-system audio call failed; `status` is the platform's own code.
    #[error("audio system call `{call}` failed with status {status}")]
    Os { call: &'static str, status: i32 },
    /// There is no device to record `0` from, for example no default input device.
    #[error("no audio device available for source {0:?}")]
    NoDevice(AudioSource),
    /// The app chosen for recording has no audio process, so there is nothing to tap.
    #[error(
        "the app chosen for recording is not running; start it, or record the whole system in Settings"
    )]
    AppNotRunning,
}

/// Whether a capture delivers real audio or generated stand-in audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureKind {
    /// Audio from the platform backend.
    Real,
    /// Generated audio (mock backend): recordings contain no real sound, so
    /// callers should surface a warning.
    Simulated,
}

/// Which sources a session records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    /// Microphone only ([`AudioSource::Mic`]).
    Mic,
    /// System output only ([`AudioSource::System`]).
    System,
    /// Both sources as two independent streams, never mixed, so each speaker
    /// channel can be transcribed on its own.
    DualStream,
}

impl CaptureMode {
    #[must_use]
    pub fn sources(self) -> &'static [AudioSource] {
        match self {
            Self::Mic => &[AudioSource::Mic],
            Self::System => &[AudioSource::System],
            Self::DualStream => &[AudioSource::Mic, AudioSource::System],
        }
    }
}

/// Sample representation delivered by a backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormat {
    F32,
    I16,
}

/// Capture parameters shared by all backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureConfig {
    pub sample_rate_hz: u32,
    pub format: SampleFormat,
    /// Samples per frame (mono).
    pub frame_samples: usize,
}

impl Default for CaptureConfig {
    /// 48 kHz mono `f32`, 20 ms frames.
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            format: SampleFormat::F32,
            frame_samples: 960,
        }
    }
}

impl CaptureConfig {
    pub fn validate(&self) -> Result<(), CaptureError> {
        if self.sample_rate_hz == 0 {
            return Err(CaptureError::InvalidConfig("sample rate must be non-zero"));
        }
        if self.frame_samples == 0 {
            return Err(CaptureError::InvalidConfig("frame size must be non-zero"));
        }
        Ok(())
    }
}

/// Sample payload of a frame.
#[derive(Debug, Clone, PartialEq)]
pub enum FrameData {
    F32(Vec<f32>),
    I16(Vec<i16>),
}

impl FrameData {
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::F32(v) => v.len(),
            Self::I16(v) => v.len(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Samples as `f32` in `[-1, 1]`, converting only when needed.
    #[must_use]
    pub fn to_f32(&self) -> Cow<'_, [f32]> {
        match self {
            Self::F32(v) => Cow::Borrowed(v),
            Self::I16(v) => Cow::Owned(v.iter().map(|&s| f32::from(s) / 32_768.0).collect()),
        }
    }
}

/// One chunk of mono audio from a single source.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioFrame {
    pub source: AudioSource,
    /// Per-source monotonically increasing frame counter.
    pub seq: u64,
    /// Index of the first sample since capture start; gaps reveal dropped audio.
    pub start_sample: u64,
    pub data: FrameData,
}

/// A change to a running session's devices that the user should hear about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceEvent {
    /// The source has no usable device; the rest of the session keeps running.
    Lost(AudioSource),
    /// A source that was lost is recording again.
    Restored(AudioSource),
}

/// An application whose sound can be recorded on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioApp {
    /// What identifies the app across runs: the bundle id on macOS, the executable name on
    /// Windows. This is the value [`default_capture_for`] takes.
    pub id: String,
    pub name: String,
}

/// Whether `bundle` is `app` itself or one of its helper processes (`app` followed by a dot).
#[cfg(any(target_os = "macos", test))]
pub(crate) fn belongs_to(bundle: &str, app: &str) -> bool {
    bundle == app
        || bundle
            .strip_prefix(app)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// Folds helper processes into their app: an id that another id extends with a dot
/// (`com.x.App.helper` after `com.x.App`) is not listed on its own. Sorted by name.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn group_apps(ids: impl IntoIterator<Item = String>) -> Vec<AudioApp> {
    let mut ids: Vec<String> = ids.into_iter().collect();
    ids.sort();
    ids.dedup();
    let mut apps: Vec<AudioApp> = ids
        .iter()
        .filter(|id| {
            !ids.iter()
                .any(|other| other != *id && belongs_to(id, other))
        })
        .map(|id| AudioApp {
            id: id.clone(),
            name: id.rsplit('.').next().unwrap_or(id).to_owned(),
        })
        .collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

/// Apps that are playing sound now, for the user to pick from. Empty where the platform
/// has no per-app capture.
#[must_use]
pub fn list_audio_apps() -> Vec<AudioApp> {
    #[cfg(target_os = "macos")]
    {
        macos::list_apps()
    }
    #[cfg(target_os = "windows")]
    {
        windows::list_apps()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Vec::new()
    }
}

/// A capture session. Backends fill per-source buffers from their realtime
/// callback; consumers pull whole frames without blocking.
pub trait AudioCapture: Send {
    fn start(&mut self) -> Result<(), CaptureError>;
    fn stop(&mut self) -> Result<(), CaptureError>;
    fn is_running(&self) -> bool;
    /// Whether frames come from the platform or are simulated.
    fn kind(&self) -> CaptureKind {
        CaptureKind::Real
    }
    /// Sources this session delivers.
    fn sources(&self) -> &[AudioSource];
    /// Next ready frame for `source`, or `None` when nothing is buffered.
    fn next_frame(&mut self, source: AudioSource) -> Result<Option<AudioFrame>, CaptureError>;
    /// Follows default-device switches and unplugged devices. Call it regularly while
    /// running; it does its work at most once a second. A source whose device went away
    /// stays silent (`next_frame` returns `None`) until a device is back.
    fn poll_devices(&mut self, _now: Instant) -> Vec<DeviceEvent> {
        Vec::new()
    }
}

/// Platform backend for the current OS, or the mock where none exists; check
/// [`AudioCapture::kind`] on the result to tell them apart.
///
/// On macOS this is the CoreAudio backend; where it cannot run (macOS before 14.2),
/// `start` fails with [`CaptureError::Unsupported`]. On Windows it is the WASAPI backend,
/// which fails with [`CaptureError::NoDevice`] or [`CaptureError::PermissionDenied`] rather
/// than falling back to the mock.
#[must_use]
pub fn default_capture(config: CaptureConfig, mode: CaptureMode) -> Box<dyn AudioCapture> {
    default_capture_for(config, mode, None)
}

/// Like [`default_capture`], but with `app` (an [`AudioApp::id`]) the system source carries
/// that app's sound only. `start` fails with [`CaptureError::AppNotRunning`] when the app has
/// no audio process, and never falls back to the whole system. Platforms without per-app
/// capture ignore `app`.
#[must_use]
pub fn default_capture_for(
    config: CaptureConfig,
    mode: CaptureMode,
    app: Option<&str>,
) -> Box<dyn AudioCapture> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::CoreAudioTapCapture::with_app(
            config,
            mode,
            app.map(str::to_owned),
        ))
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WasapiLoopbackCapture::with_app(
            config,
            mode,
            app.map(str::to_owned),
        ))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = app;
        Box::new(mock::MockCapture::new(
            config,
            mode,
            mock::Signal::Silence,
            mock::Signal::Silence,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_sources() {
        assert_eq!(CaptureMode::Mic.sources(), &[AudioSource::Mic]);
        assert_eq!(CaptureMode::System.sources(), &[AudioSource::System]);
        assert_eq!(
            CaptureMode::DualStream.sources(),
            &[AudioSource::Mic, AudioSource::System]
        );
    }

    #[test]
    fn config_validation() {
        assert!(CaptureConfig::default().validate().is_ok());
        let bad = CaptureConfig {
            frame_samples: 0,
            ..CaptureConfig::default()
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn helpers_fold_into_their_app() {
        let ids = [
            "com.google.Chrome.helper.Renderer",
            "us.zoom.xos",
            "com.google.Chrome",
            "com.google.Chrome.helper",
            "us.zoom.xos",
        ];
        let apps = group_apps(ids.map(String::from));
        let listed: Vec<_> = apps
            .iter()
            .map(|a| (a.id.as_str(), a.name.as_str()))
            .collect();
        assert_eq!(
            listed,
            [("com.google.Chrome", "Chrome"), ("us.zoom.xos", "xos")]
        );
    }

    #[test]
    fn an_id_alone_stays_listed_and_a_longer_name_is_not_a_helper() {
        let apps = group_apps([
            "com.google.ChromeBeta".to_owned(),
            "com.google.Chrome".to_owned(),
        ]);
        assert_eq!(apps.len(), 2);
        assert!(belongs_to("com.google.Chrome.helper", "com.google.Chrome"));
        assert!(belongs_to("com.google.Chrome", "com.google.Chrome"));
        assert!(!belongs_to("com.google.ChromeBeta", "com.google.Chrome"));
        assert!(group_apps(Vec::new()).is_empty());
    }

    #[test]
    fn i16_converts_to_unit_range() {
        let d = FrameData::I16(vec![0, i16::MIN, 16_384]);
        let f = d.to_f32();
        assert_eq!(f[0], 0.0);
        assert_eq!(f[1], -1.0);
        assert_eq!(f[2], 0.5);
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[test]
    fn default_capture_without_a_platform_backend_is_simulated() {
        let c = default_capture(CaptureConfig::default(), CaptureMode::Mic);
        assert_eq!(c.kind(), CaptureKind::Simulated);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn default_backend_is_real_and_idle_until_started() {
        let c = default_capture(CaptureConfig::default(), CaptureMode::DualStream);
        assert_eq!(c.kind(), CaptureKind::Real);
        assert!(!c.is_running());
    }
}
