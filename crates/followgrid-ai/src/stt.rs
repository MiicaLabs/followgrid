//! Speech-to-text adapters: a sherpa-onnx skeleton and a scripted mock.

use crate::error::AiError;
use crate::models::VerifiedModel;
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
    /// Directory holding the recognizer and VAD model files; always the
    /// directory of a verified model.
    pub model_dir: PathBuf,
    pub vad: VadConfig,
    pub num_threads: usize,
}

impl SherpaSttConfig {
    #[must_use]
    pub fn new(model: &VerifiedModel) -> Self {
        Self {
            model_dir: model.dir().to_path_buf(),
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
/// It can only be built from a [`VerifiedModel`].
#[derive(Debug)]
pub struct SherpaSttProvider {
    config: SherpaSttConfig,
    model: VerifiedModel,
}

impl SherpaSttProvider {
    pub const BACKEND: &'static str = "sherpa-onnx";

    pub fn new(model: VerifiedModel, config: SherpaSttConfig) -> Result<Self, AiError> {
        config.validate()?;
        if config.model_dir != model.dir() {
            return Err(AiError::InvalidConfig(
                "model directory is not the verified model's directory",
            ));
        }
        Ok(Self { config, model })
    }

    #[must_use]
    pub fn model(&self) -> &VerifiedModel {
        &self.model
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
    use crate::models::test_support::verified;
    use followgrid_domain::{AudioSource, DomainError, MeetingId};

    fn request<'a>(id: &'a MeetingId, samples: &'a [f32]) -> SttRequest<'a> {
        SttRequest {
            meeting_id: id,
            source: AudioSource::Mic,
            offset_ms: 2_000,
            samples,
        }
    }

    fn sherpa(mutate: impl FnOnce(&mut SherpaSttConfig)) -> Result<SherpaSttProvider, AiError> {
        let (_dir, model) = verified(&[("model.onnx", b"abc")]);
        let mut cfg = SherpaSttConfig::new(&model);
        mutate(&mut cfg);
        SherpaSttProvider::new(model, cfg)
    }

    #[test]
    fn sherpa_reports_backend_not_linked() {
        let p = sherpa(|_| {}).unwrap();
        let id = MeetingId::new("m1").unwrap();
        let err = p.transcribe(&request(&id, &[0.0; 16])).unwrap_err();
        assert!(matches!(&err, DomainError::Provider(m) if m.contains("not linked")));
        assert_eq!(p.name(), "sherpa-onnx");
        assert_eq!(p.model().manifest().name, "test-model");
    }

    #[test]
    fn sherpa_rejects_bad_config() {
        assert!(sherpa(|c| c.vad.threshold = 1.5).is_err());
        assert!(sherpa(|c| c.num_threads = 0).is_err());
    }

    #[test]
    fn sherpa_rejects_a_directory_other_than_the_verified_one() {
        assert!(sherpa(|c| c.model_dir = PathBuf::from("/elsewhere")).is_err());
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
