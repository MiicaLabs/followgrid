//! Speech-to-text adapters: a sherpa-onnx recognizer (Silero VAD + Parakeet TDT) and a
//! scripted mock.

use crate::error::AiError;
use crate::models::VerifiedModel;
use followgrid_domain::{SttProvider, SttRequest, TranscriptSegment};
use sherpa_onnx::{
    OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig, SileroVadModelConfig,
    VadModelConfig, VoiceActivityDetector,
};
use std::fmt;
use std::path::PathBuf;

/// Sample rate the STT port expects (mono).
pub const STT_SAMPLE_RATE_HZ: u32 = 16_000;

/// Files a model directory must list for the Parakeet TDT transducer and the Silero VAD.
const ENCODER_FILE: &str = "encoder.int8.onnx";
const DECODER_FILE: &str = "decoder.int8.onnx";
const JOINER_FILE: &str = "joiner.int8.onnx";
const TOKENS_FILE: &str = "tokens.txt";
const VAD_FILE: &str = "silero_vad.onnx";

/// Longest speech run the VAD emits in one piece, in seconds.
const MAX_SPEECH_SECONDS: f32 = 30.0;
/// Seconds of audio the VAD can queue; a block is a few seconds, far below this.
const VAD_BUFFER_SECONDS: f32 = 60.0;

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
        if self.window_samples == 0 || i32::try_from(self.window_samples).is_err() {
            return Err(AiError::InvalidConfig("VAD window must be a positive i32"));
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
        if self.num_threads == 0 || i32::try_from(self.num_threads).is_err() {
            return Err(AiError::InvalidConfig(
                "thread count must be a positive i32",
            ));
        }
        self.vad.validate()
    }
}

/// Adapter for the sherpa-onnx runtime: Silero VAD finds the speech runs of a block and a
/// Parakeet TDT transducer transcribes each one. It can only be built from a
/// [`VerifiedModel`] that lists every file the runtime loads.
pub struct SherpaSttProvider {
    config: SherpaSttConfig,
    model: VerifiedModel,
    recognizer: OfflineRecognizer,
    vad: VadModelConfig,
}

impl fmt::Debug for SherpaSttProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SherpaSttProvider")
            .field("config", &self.config)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

/// Path of a manifest-listed model file, as the UTF-8 string the runtime takes.
fn model_file(model: &VerifiedModel, name: &'static str) -> Result<String, AiError> {
    model
        .file_path(name)
        .and_then(|p| p.to_str().map(str::to_owned))
        .ok_or(AiError::MissingModelFile(name))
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
        let threads = i32::try_from(config.num_threads).unwrap_or(1);
        let vad_model = model_file(&model, VAD_FILE)?;

        let mut recognizer_config = OfflineRecognizerConfig::default();
        recognizer_config.model_config.transducer = OfflineTransducerModelConfig {
            encoder: Some(model_file(&model, ENCODER_FILE)?),
            decoder: Some(model_file(&model, DECODER_FILE)?),
            joiner: Some(model_file(&model, JOINER_FILE)?),
        };
        recognizer_config.model_config.tokens = Some(model_file(&model, TOKENS_FILE)?);
        recognizer_config.model_config.model_type = Some("nemo_transducer".into());
        recognizer_config.model_config.num_threads = threads;
        let recognizer = OfflineRecognizer::create(&recognizer_config)
            .ok_or(AiError::Runtime("the recognizer rejected the model files"))?;

        let vad = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(vad_model),
                threshold: config.vad.threshold,
                min_silence_duration: config.vad.min_silence_ms as f32 / 1_000.0,
                min_speech_duration: config.vad.min_speech_ms as f32 / 1_000.0,
                window_size: i32::try_from(config.vad.window_samples).unwrap_or(512),
                max_speech_duration: MAX_SPEECH_SECONDS,
            },
            sample_rate: STT_SAMPLE_RATE_HZ as i32,
            num_threads: 1,
            ..VadModelConfig::default()
        };
        Ok(Self {
            config,
            model,
            recognizer,
            vad,
        })
    }

    #[must_use]
    pub fn model(&self) -> &VerifiedModel {
        &self.model
    }

    #[must_use]
    pub fn config(&self) -> &SherpaSttConfig {
        &self.config
    }

    fn recognize(&self, samples: &[f32]) -> String {
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(STT_SAMPLE_RATE_HZ as i32, samples);
        self.recognizer.decode(&stream);
        stream.get_result().map(|r| r.text).unwrap_or_default()
    }
}

impl SttProvider for SherpaSttProvider {
    fn name(&self) -> &'static str {
        Self::BACKEND
    }

    fn transcribe(
        &self,
        request: &SttRequest<'_>,
    ) -> followgrid_domain::Result<Vec<TranscriptSegment>> {
        if request.samples.is_empty() {
            return Ok(Vec::new());
        }
        // A fresh detector per block: its state never carries speech across lanes or blocks.
        let vad = VoiceActivityDetector::create(&self.vad, VAD_BUFFER_SECONDS)
            .ok_or(AiError::Runtime("the VAD rejected its model file"))?;
        vad.accept_waveform(request.samples);
        vad.flush();
        let mut segments = Vec::new();
        while let Some(run) = vad.front() {
            let text = self.recognize(run.samples());
            let (start, len) = (run.start(), run.samples().len());
            drop(run);
            vad.pop();
            segments.extend(speech_segment(request, start, len, &text)?);
        }
        Ok(segments)
    }
}

/// The segment for a speech run of `len` samples starting `start_sample` samples into the
/// block, or `None` when the recognizer heard no words in it.
fn speech_segment(
    request: &SttRequest<'_>,
    start_sample: i64,
    len: usize,
    text: &str,
) -> followgrid_domain::Result<Option<TranscriptSegment>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let to_ms = |samples: i64| samples.max(0) * 1_000 / i64::from(STT_SAMPLE_RATE_HZ);
    let end_sample = start_sample.saturating_add(i64::try_from(len).unwrap_or(i64::MAX));
    TranscriptSegment::new(
        request.meeting_id.clone(),
        request.source,
        request.offset_ms + to_ms(start_sample),
        request.offset_ms + to_ms(end_sample),
        text.to_owned(),
        None,
    )
    .map(Some)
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
    use followgrid_domain::{AudioSource, MeetingId};

    fn request<'a>(id: &'a MeetingId, samples: &'a [f32]) -> SttRequest<'a> {
        SttRequest {
            meeting_id: id,
            source: AudioSource::Mic,
            offset_ms: 2_000,
            samples,
        }
    }

    /// Files the provider loads, with bytes the runtime cannot parse.
    const MODEL_FILES: [&str; 5] = [
        ENCODER_FILE,
        DECODER_FILE,
        JOINER_FILE,
        TOKENS_FILE,
        VAD_FILE,
    ];

    fn sherpa(
        files: &[&str],
        mutate: impl FnOnce(&mut SherpaSttConfig),
    ) -> Result<SherpaSttProvider, AiError> {
        let files: Vec<(&str, &[u8])> = files.iter().map(|n| (*n, b"abc".as_slice())).collect();
        let (_dir, model) = verified(&files);
        let mut cfg = SherpaSttConfig::new(&model);
        mutate(&mut cfg);
        SherpaSttProvider::new(model, cfg)
    }

    #[test]
    fn sherpa_rejects_bad_config() {
        assert!(sherpa(&MODEL_FILES, |c| c.vad.threshold = 1.5).is_err());
        assert!(sherpa(&MODEL_FILES, |c| c.num_threads = 0).is_err());
    }

    #[test]
    fn sherpa_rejects_a_directory_other_than_the_verified_one() {
        let err = sherpa(&MODEL_FILES, |c| c.model_dir = PathBuf::from("/elsewhere"));
        assert!(matches!(err, Err(AiError::InvalidConfig(_))));
    }

    #[test]
    fn sherpa_refuses_a_model_that_lacks_a_required_file() {
        let err = sherpa(
            &[ENCODER_FILE, DECODER_FILE, JOINER_FILE, TOKENS_FILE],
            |_| {},
        );
        assert_eq!(err.unwrap_err(), AiError::MissingModelFile(VAD_FILE));
    }

    #[test]
    fn sherpa_refuses_model_files_the_runtime_cannot_load() {
        let err = sherpa(&MODEL_FILES, |_| {});
        assert!(matches!(err, Err(AiError::Runtime(_))));
    }

    #[test]
    fn a_speech_run_is_placed_from_the_block_offset() {
        let id = MeetingId::new("m1").unwrap();
        let req = request(&id, &[]);
        // 1.5 s into the block, 0.5 s long, in a block that starts at 2 s.
        let seg = speech_segment(&req, 24_000, 8_000, "  bonjour  ")
            .unwrap()
            .unwrap();
        assert_eq!((seg.start_ms, seg.end_ms), (3_500, 4_000));
        assert_eq!(seg.text, "bonjour");
        assert_eq!(seg.source, AudioSource::Mic);
        assert_eq!(seg.confidence, None);
    }

    #[test]
    fn a_run_without_words_makes_no_segment() {
        let id = MeetingId::new("m1").unwrap();
        let req = request(&id, &[]);
        assert!(speech_segment(&req, 0, 16_000, " \n").unwrap().is_none());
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

    /// Needs a Parakeet TDT int8 model directory and a 16 kHz mono WAV with speech:
    /// `FOLLOWGRID_TEST_STT_DIR=<dir> FOLLOWGRID_TEST_STT_WAV=<file> cargo test -p
    /// followgrid-ai -- --ignored real_model`.
    #[test]
    #[ignore = "needs model weights and a WAV on disk"]
    fn real_model_transcribes_a_recording() {
        let dir = std::env::var("FOLLOWGRID_TEST_STT_DIR").unwrap();
        let wav_path = std::env::var("FOLLOWGRID_TEST_STT_WAV").unwrap();
        let bytes: Vec<Vec<u8>> = MODEL_FILES
            .iter()
            .map(|n| std::fs::read(std::path::Path::new(&dir).join(n)).unwrap())
            .collect();
        let files: Vec<(&str, &[u8])> = MODEL_FILES
            .iter()
            .zip(&bytes)
            .map(|(n, b)| (*n, b.as_slice()))
            .collect();
        let (_dir, model) = verified(&files);
        let cfg = SherpaSttConfig::new(&model);
        let provider = SherpaSttProvider::new(model, cfg).unwrap();

        let wave = sherpa_onnx::Wave::read(&wav_path).unwrap();
        assert_eq!(wave.sample_rate(), STT_SAMPLE_RATE_HZ as i32);
        let id = MeetingId::new("m1").unwrap();
        let segments = provider.transcribe(&request(&id, wave.samples())).unwrap();
        assert!(!segments.is_empty());
        assert!(
            segments
                .iter()
                .all(|s| s.start_ms >= 2_000 && s.end_ms >= s.start_ms)
        );
        assert!(provider.transcribe(&request(&id, &[])).unwrap().is_empty());
    }
}
