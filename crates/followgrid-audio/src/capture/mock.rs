//! Deterministic capture backend for tests and for platforms without a real one.

use super::{
    AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureKind, CaptureMode, FrameData,
    SampleFormat,
};
use followgrid_domain::AudioSource;
use std::f32::consts::TAU;

/// Waveform produced for one source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Signal {
    Silence,
    Sine { freq_hz: f32, amplitude: f32 },
}

impl Signal {
    fn sample(self, index: u64, sample_rate_hz: u32) -> f32 {
        match self {
            Self::Silence => 0.0,
            Self::Sine { freq_hz, amplitude } => {
                // Wrap the phase in integer space so long runs keep their precision.
                let period = u64::from(sample_rate_hz);
                let cycles = (freq_hz.max(0.0) as u64).saturating_mul(index) % period.max(1);
                let phase = cycles as f32 / period as f32;
                amplitude * (TAU * phase).sin()
            }
        }
    }
}

#[derive(Debug)]
struct SourceState {
    source: AudioSource,
    signal: Signal,
    next_seq: u64,
}

/// Generates frames on demand; each `next_frame` call yields the next frame
/// until `max_frames` per source is reached (unbounded by default).
#[derive(Debug)]
pub struct MockCapture {
    config: CaptureConfig,
    mode: CaptureMode,
    states: Vec<SourceState>,
    max_frames: Option<u64>,
    running: bool,
}

impl MockCapture {
    /// `mic` and `system` apply to the sources present in `mode`.
    #[must_use]
    pub fn new(config: CaptureConfig, mode: CaptureMode, mic: Signal, system: Signal) -> Self {
        let states = mode
            .sources()
            .iter()
            .map(|&source| SourceState {
                source,
                signal: match source {
                    AudioSource::Mic => mic,
                    AudioSource::System => system,
                },
                next_seq: 0,
            })
            .collect();
        Self {
            config,
            mode,
            states,
            max_frames: None,
            running: false,
        }
    }

    /// Stop yielding frames after `n` per source.
    #[must_use]
    pub fn with_max_frames(mut self, n: u64) -> Self {
        self.max_frames = Some(n);
        self
    }
}

impl AudioCapture for MockCapture {
    fn start(&mut self) -> Result<(), CaptureError> {
        self.config.validate()?;
        if self.running {
            return Err(CaptureError::AlreadyRunning);
        }
        self.running = true;
        Ok(())
    }

    fn stop(&mut self) -> Result<(), CaptureError> {
        if !self.running {
            return Err(CaptureError::NotRunning);
        }
        self.running = false;
        Ok(())
    }

    fn is_running(&self) -> bool {
        self.running
    }

    fn kind(&self) -> CaptureKind {
        CaptureKind::Simulated
    }

    fn sources(&self) -> &[AudioSource] {
        self.mode.sources()
    }

    fn next_frame(&mut self, source: AudioSource) -> Result<Option<AudioFrame>, CaptureError> {
        if !self.running {
            return Err(CaptureError::NotRunning);
        }
        let state = self
            .states
            .iter_mut()
            .find(|s| s.source == source)
            .ok_or(CaptureError::SourceUnavailable(source))?;
        if self.max_frames.is_some_and(|max| state.next_seq >= max) {
            return Ok(None);
        }
        let frame_len = self.config.frame_samples as u64;
        let start_sample = state.next_seq * frame_len;
        let rate = self.config.sample_rate_hz;
        let samples = (0..frame_len).map(|i| state.signal.sample(start_sample + i, rate));
        let data = match self.config.format {
            SampleFormat::F32 => FrameData::F32(samples.collect()),
            SampleFormat::I16 => {
                FrameData::I16(samples.map(|s| (s * 32_767.0).round() as i16).collect())
            }
        };
        let frame = AudioFrame {
            source,
            seq: state.next_seq,
            start_sample,
            data,
        };
        state.next_seq += 1;
        Ok(Some(frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine() -> Signal {
        Signal::Sine {
            freq_hz: 1_000.0,
            amplitude: 0.5,
        }
    }

    #[test]
    fn mock_reports_simulated_kind() {
        let c = MockCapture::new(CaptureConfig::default(), CaptureMode::Mic, sine(), sine());
        assert_eq!(c.kind(), CaptureKind::Simulated);
    }

    #[test]
    fn requires_start() {
        let mut c = MockCapture::new(
            CaptureConfig::default(),
            CaptureMode::Mic,
            sine(),
            Signal::Silence,
        );
        assert_eq!(
            c.next_frame(AudioSource::Mic),
            Err(CaptureError::NotRunning)
        );
        c.start().unwrap();
        assert_eq!(c.start(), Err(CaptureError::AlreadyRunning));
        assert!(c.next_frame(AudioSource::Mic).unwrap().is_some());
        c.stop().unwrap();
        assert_eq!(c.stop(), Err(CaptureError::NotRunning));
    }

    #[test]
    fn dual_stream_sources_are_independent() {
        let mut c = MockCapture::new(
            CaptureConfig::default(),
            CaptureMode::DualStream,
            sine(),
            Signal::Silence,
        );
        c.start().unwrap();
        let mic = c.next_frame(AudioSource::Mic).unwrap().unwrap();
        let sys = c.next_frame(AudioSource::System).unwrap().unwrap();
        assert_eq!(mic.source, AudioSource::Mic);
        assert_eq!(sys.source, AudioSource::System);
        assert!(mic.data.to_f32().iter().any(|&s| s != 0.0));
        assert!(sys.data.to_f32().iter().all(|&s| s == 0.0));
        // Pulling system again must not advance the mic counter.
        c.next_frame(AudioSource::System).unwrap();
        assert_eq!(c.next_frame(AudioSource::Mic).unwrap().unwrap().seq, 1);
    }

    #[test]
    fn unavailable_source_is_rejected() {
        let mut c = MockCapture::new(CaptureConfig::default(), CaptureMode::Mic, sine(), sine());
        c.start().unwrap();
        assert_eq!(
            c.next_frame(AudioSource::System),
            Err(CaptureError::SourceUnavailable(AudioSource::System))
        );
    }

    #[test]
    fn frames_are_deterministic_and_contiguous() {
        let make = || {
            let mut c = MockCapture::new(
                CaptureConfig::default(),
                CaptureMode::Mic,
                sine(),
                Signal::Silence,
            );
            c.start().unwrap();
            c
        };
        let (mut a, mut b) = (make(), make());
        let f0 = a.next_frame(AudioSource::Mic).unwrap().unwrap();
        let f1 = a.next_frame(AudioSource::Mic).unwrap().unwrap();
        assert_eq!(f1.start_sample, f0.data.len() as u64);
        assert_eq!(b.next_frame(AudioSource::Mic).unwrap().unwrap(), f0);
    }

    #[test]
    fn sine_hits_expected_values() {
        // 12 kHz at 48 kHz: period of 4 samples -> 0, +a, 0, -a.
        let sig = Signal::Sine {
            freq_hz: 12_000.0,
            amplitude: 1.0,
        };
        let s: Vec<f32> = (0..4).map(|i| sig.sample(i, 48_000)).collect();
        assert!(s[0].abs() < 1e-6 && s[2].abs() < 1e-5);
        assert!((s[1] - 1.0).abs() < 1e-6 && (s[3] + 1.0).abs() < 1e-6);
    }

    #[test]
    fn max_frames_ends_the_stream_and_i16_format_works() {
        let cfg = CaptureConfig {
            format: SampleFormat::I16,
            frame_samples: 8,
            ..CaptureConfig::default()
        };
        let mut c =
            MockCapture::new(cfg, CaptureMode::Mic, sine(), Signal::Silence).with_max_frames(2);
        c.start().unwrap();
        let f = c.next_frame(AudioSource::Mic).unwrap().unwrap();
        assert!(matches!(f.data, FrameData::I16(ref v) if v.len() == 8));
        assert!(c.next_frame(AudioSource::Mic).unwrap().is_some());
        assert_eq!(c.next_frame(AudioSource::Mic).unwrap(), None);
    }
}
