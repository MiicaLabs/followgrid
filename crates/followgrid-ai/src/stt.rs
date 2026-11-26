//! Speech-to-text adapters: a sherpa-onnx skeleton and a scripted mock.

use crate::error::AiError;
use followgrid_domain::{SttProvider, SttRequest, TranscriptSegment};
use std::path::PathBuf;

/// Sample rate the STT port expects (mono).
pub const STT_SAMPLE_RATE_HZ: u32 = 16_000;

/// Silero VAD parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct VadConfig {
    /// Speech probability above which a window counts as speech.
    pub threshold: f32,
    pub min_silence_ms: u32,
    pub min_speech_ms: u32,
    /// Samples per VAD window (512 at 16 kHz for Silero).
    pub window_samples: usize,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            threshold: 0.5,
            min_silence_ms: 500,
            min_speech_ms: 250,
            window_samples: 512,
        }
    }
}

impl VadConfig {
    pub fn validate(&self) -> Result<(), AiError> {
        if !(0.0..=1.0).contains(&self.threshold) {
            return Err(AiError::InvalidConfig("VAD threshold must be in [0, 1]"));
        }
        if self.window_samples == 0 {
            return Err(AiError::InvalidConfig("VAD window must be non-zero"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SherpaSttConfig {
    /// Directory holding the recognizer and VAD model files.
    pub model_dir: PathBuf,
    pub vad: VadConfig,
    pub num_threads: usize,
}

impl SherpaSttConfig {
    #[must_use]
    pub fn new(model_dir: impl Into<PathBuf>) -> Self {
        Self {
            model_dir: model_dir.into(),
            vad: VadConfig::default(),
            num_threads: 2,
        }
    }

    pub fn validate(&self) -> Result<(), AiError> {
        if self.num_threads == 0 {
            return Err(AiError::InvalidConfig("thread count must be non-zero"));
        }
        self.vad.validate()
    }
}

/// Adapter for the sherpa-onnx runtime. The runtime is not linked in this
/// build, so `transcribe` always fails with [`AiError::BackendNotLinked`].
#[derive(Debug)]
pub struct SherpaSttProvider {
    config: SherpaSttConfig,
}

impl SherpaSttProvider {
    pub const BACKEND: &'static str = "sherpa-onnx";

    pub fn new(config: SherpaSttConfig) -> Result<Self, AiError> {
        config.validate()?;
        Ok(Self { config })
    }

    #[must_use]
    pub fn config(&self) -> &SherpaSttConfig {
        &self.config
    }
}

impl SttProvider for SherpaSttProvider {
    fn name(&self) -> &'static str {
        Self::BACKEND
    }

    fn transcribe(
        &self,
        _request: &SttRequest<'_>,
    ) -> followgrid_domain::Result<Vec<TranscriptSegment>> {
        Err(AiError::BackendNotLinked {
            backend: Self::BACKEND,
        }
        .into())
    }
}

/// Returns one fixed-text segment covering each non-empty block.
#[derive(Debug, Clone)]
pub struct MockSttProvider {
    text: String,
}

impl MockSttProvider {
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

impl SttProvider for MockSttProvider {
    fn name(&self) -> &'static str {
        "mock-stt"
    }

    fn transcribe(
        &self,
        request: &SttRequest<'_>,
    ) -> followgrid_domain::Result<Vec<TranscriptSegment>> {
        if request.samples.is_empty() {
            return Ok(Vec::new());
        }
        let duration_ms = i64::try_from(request.samples.len() as u64 * 1_000).unwrap_or(i64::MAX)
            / i64::from(STT_SAMPLE_RATE_HZ);
        let segment = TranscriptSegment::new(
            request.meeting_id.clone(),
            request.source,
            request.offset_ms,
            request.offset_ms + duration_ms,
            self.text.clone(),
            Some(1.0),
        )?;
        Ok(vec![segment])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use followgrid_domain::{AudioSource, DomainError, MeetingId};

    fn request<'a>(id: &'a MeetingId, samples: &'a [f32]) -> SttRequest<'a> {
        SttRequest {
            meeting_id: id,
            source: AudioSource::Mic,
            offset_ms: 2_000,
            samples,
        }
    }

    #[test]
    fn sherpa_reports_backend_not_linked() {
        let p = SherpaSttProvider::new(SherpaSttConfig::new("/models/stt")).unwrap();
        let id = MeetingId::new("m1").unwrap();
        let err = p.transcribe(&request(&id, &[0.0; 16])).unwrap_err();
        assert!(matches!(&err, DomainError::Provider(m) if m.contains("not linked")));
        assert_eq!(p.name(), "sherpa-onnx");
    }

    #[test]
    fn sherpa_rejects_bad_config() {
        let mut cfg = SherpaSttConfig::new("/models/stt");
        cfg.vad.threshold = 1.5;
        assert!(SherpaSttProvider::new(cfg).is_err());
        let mut cfg = SherpaSttConfig::new("/models/stt");
        cfg.num_threads = 0;
        assert!(SherpaSttProvider::new(cfg).is_err());
    }

    #[test]
    fn mock_segment_spans_block_duration() {
        let id = MeetingId::new("m1").unwrap();
        let p = MockSttProvider::new("hello");
        let segs = p.transcribe(&request(&id, &[0.0; 16_000])).unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!((segs[0].start_ms, segs[0].end_ms), (2_000, 3_000));
        assert_eq!(segs[0].text, "hello");
        assert!(p.transcribe(&request(&id, &[])).unwrap().is_empty());
    }
}
