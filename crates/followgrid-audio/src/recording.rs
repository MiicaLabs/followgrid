//! Recording persistence building block: pulls PCM frames from the ring buffer,
//! runs them through an [`OpusEncoder`] and hands out encoded chunks that carry
//! their codec label and duration, so a store can persist them without guessing
//! what the bytes are.

use crate::encoder::{EncoderConfig, EncoderError, OpusEncoder, PcmEncoder};
use crate::ring::RingConsumer;

/// A run of consecutive encoded frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedChunk {
    /// Codec label of `data`, taken from the encoder that produced it.
    pub codec: &'static str,
    pub data: Vec<u8>,
    /// Audio duration covered by `data`. Durations of all chunks of a recording
    /// add up to [`RecordingInfo::duration_ms`] exactly.
    pub duration_ms: u64,
}

/// Totals of a finished recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingInfo {
    pub codec: &'static str,
    pub duration_ms: u64,
}

/// Mono recording encoder. A trailing partial frame (fewer than
/// `frame_samples` samples left in the ring) is not recorded.
pub struct RecordingEncoder {
    encoder: Box<dyn OpusEncoder>,
    config: EncoderConfig,
    frames_per_chunk: usize,
    buf: Vec<u8>,
    buf_frames: usize,
    /// Samples covered by chunks already handed out / by all frames so far.
    emitted_samples: u64,
    total_samples: u64,
    scratch: Vec<f32>,
}

impl RecordingEncoder {
    /// `frames_per_chunk` frames are grouped into one [`EncodedChunk`].
    pub fn new(
        encoder: Box<dyn OpusEncoder>,
        config: EncoderConfig,
        frames_per_chunk: usize,
    ) -> Result<Self, EncoderError> {
        config.validate()?;
        if frames_per_chunk == 0 {
            return Err(EncoderError::InvalidConfig(
                "frames per chunk must be non-zero",
            ));
        }
        Ok(Self {
            encoder,
            config,
            frames_per_chunk,
            buf: Vec::new(),
            buf_frames: 0,
            emitted_samples: 0,
            total_samples: 0,
            scratch: vec![0.0; config.frame_samples],
        })
    }

    /// Lossless PCM recording, usable without a codec library.
    pub fn pcm(config: EncoderConfig, frames_per_chunk: usize) -> Result<Self, EncoderError> {
        Self::new(Box::new(PcmEncoder::new(config)?), config, frames_per_chunk)
    }

    #[must_use]
    pub fn codec(&self) -> &'static str {
        self.encoder.codec()
    }

    /// Duration of everything encoded so far, including the unemitted tail.
    #[must_use]
    pub fn duration_ms(&self) -> u64 {
        self.ms(self.total_samples)
    }

    fn ms(&self, samples: u64) -> u64 {
        samples * 1_000 / u64::from(self.config.sample_rate_hz)
    }

    /// Encode one frame of exactly `frame_samples` samples.
    pub fn push_frame(&mut self, pcm: &[f32]) -> Result<Option<EncodedChunk>, EncoderError> {
        self.buf.extend(self.encoder.encode(pcm)?);
        self.buf_frames += 1;
        self.total_samples += self.config.frame_samples as u64;
        Ok((self.buf_frames >= self.frames_per_chunk).then(|| self.take_chunk()))
    }

    /// Encode every whole frame currently buffered in `ring`.
    pub fn drain(&mut self, ring: &mut RingConsumer) -> Result<Vec<EncodedChunk>, EncoderError> {
        let mut chunks = Vec::new();
        let mut frame = std::mem::take(&mut self.scratch);
        while ring.pop_exact(&mut frame) {
            match self.push_frame(&frame) {
                Ok(chunk) => chunks.extend(chunk),
                Err(err) => {
                    self.scratch = frame;
                    return Err(err);
                }
            }
        }
        self.scratch = frame;
        Ok(chunks)
    }

    /// Flush the encoder and return the last chunk, if any, with the totals.
    pub fn finish(mut self) -> Result<(Option<EncodedChunk>, RecordingInfo), EncoderError> {
        self.buf.extend(self.encoder.flush()?);
        let tail = (self.buf_frames > 0 || !self.buf.is_empty()).then(|| self.take_chunk());
        let info = RecordingInfo {
            codec: self.codec(),
            duration_ms: self.duration_ms(),
        };
        Ok((tail, info))
    }

    fn take_chunk(&mut self) -> EncodedChunk {
        let end = self.ms(self.total_samples);
        let start = self.ms(self.emitted_samples);
        self.emitted_samples = self.total_samples;
        self.buf_frames = 0;
        EncodedChunk {
            codec: self.codec(),
            data: std::mem::take(&mut self.buf),
            duration_ms: end - start,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::mock::{MockCapture, Signal};
    use crate::capture::{AudioCapture, CaptureConfig, CaptureMode};
    use crate::encoder::CODEC_PCM_S16LE;
    use crate::ring::ring_buffer;
    use followgrid_domain::AudioSource;

    fn cfg() -> EncoderConfig {
        // 20 ms frames at 16 kHz.
        EncoderConfig {
            sample_rate_hz: 16_000,
            frame_samples: 320,
            ..EncoderConfig::default()
        }
    }

    /// Mock capture -> ring buffer, the same path the daemon uses.
    fn fill_ring(frames: u64, extra_samples: usize) -> RingConsumer {
        let capture_cfg = CaptureConfig {
            sample_rate_hz: 16_000,
            frame_samples: 320,
            ..CaptureConfig::default()
        };
        let mut cap = MockCapture::new(
            capture_cfg,
            CaptureMode::Mic,
            Signal::Sine {
                freq_hz: 440.0,
                amplitude: 0.5,
            },
            Signal::Silence,
        )
        .with_max_frames(frames);
        cap.start().unwrap();
        let (mut tx, rx) = ring_buffer(320 * (frames as usize + 1) + extra_samples);
        while let Some(frame) = cap.next_frame(AudioSource::Mic).unwrap() {
            assert!(tx.push_slice(&frame.data.to_f32()));
        }
        assert!(tx.push_slice(&vec![0.1; extra_samples]));
        rx
    }

    #[test]
    fn pcm_round_trip_keeps_frames_and_duration() {
        let mut rx = fill_ring(10, 0);
        let mut rec = RecordingEncoder::pcm(cfg(), 4).unwrap();
        let mut chunks = rec.drain(&mut rx).unwrap();
        let (tail, info) = rec.finish().unwrap();
        chunks.extend(tail);

        assert_eq!(info.duration_ms, 200);
        assert_eq!(chunks.iter().map(|c| c.duration_ms).sum::<u64>(), 200);
        // 10 frames of 320 samples at 2 bytes each.
        assert_eq!(chunks.iter().map(|c| c.data.len()).sum::<usize>(), 6_400);
        assert_eq!(rx.available(), 0);
    }

    #[test]
    fn frames_are_grouped_into_chunks_with_a_tail() {
        let mut rx = fill_ring(10, 0);
        let mut rec = RecordingEncoder::pcm(cfg(), 4).unwrap();
        let chunks = rec.drain(&mut rx).unwrap();
        assert_eq!(chunks.len(), 2);
        assert!(
            chunks
                .iter()
                .all(|c| c.data.len() == 4 * 640 && c.duration_ms == 80)
        );
        assert_eq!(rec.duration_ms(), 200);

        let (tail, _) = rec.finish().unwrap();
        let tail = tail.unwrap();
        assert_eq!((tail.data.len(), tail.duration_ms), (2 * 640, 40));
    }

    #[test]
    fn chunk_durations_do_not_drift_on_fractional_milliseconds() {
        // 30 samples at 12 kHz is 2.5 ms, so single-frame chunks alternate 2/3 ms.
        let config = EncoderConfig {
            sample_rate_hz: 12_000,
            frame_samples: 30,
            ..EncoderConfig::default()
        };
        let mut rec = RecordingEncoder::pcm(config, 1).unwrap();
        let durations: Vec<u64> = (0..4)
            .map(|_| rec.push_frame(&[0.0; 30]).unwrap().unwrap().duration_ms)
            .collect();
        assert_eq!(durations, [2, 3, 2, 3]);
        assert_eq!(rec.finish().unwrap().1.duration_ms, 10);
    }

    #[test]
    fn partial_trailing_frame_is_left_in_the_ring() {
        let mut rx = fill_ring(2, 100);
        let mut rec = RecordingEncoder::pcm(cfg(), 1).unwrap();
        assert_eq!(rec.drain(&mut rx).unwrap().len(), 2);
        assert_eq!(rx.available(), 100);
        assert_eq!(rec.duration_ms(), 40);
    }

    #[test]
    fn codec_label_travels_with_the_data() {
        let mut rx = fill_ring(2, 0);
        let mut rec = RecordingEncoder::pcm(cfg(), 1).unwrap();
        assert_eq!(rec.codec(), CODEC_PCM_S16LE);
        let chunks = rec.drain(&mut rx).unwrap();
        assert!(chunks.iter().all(|c| c.codec == "pcm_s16le"));
        assert_eq!(rec.finish().unwrap().1.codec, "pcm_s16le");
    }

    #[test]
    fn rejects_bad_setup_and_wrong_frame_size() {
        assert!(RecordingEncoder::pcm(cfg(), 0).is_err());
        let bad = EncoderConfig {
            sample_rate_hz: 44_100,
            ..cfg()
        };
        assert!(RecordingEncoder::pcm(bad, 1).is_err());
        let mut rec = RecordingEncoder::pcm(cfg(), 1).unwrap();
        assert!(matches!(
            rec.push_frame(&[0.0; 5]),
            Err(EncoderError::FrameSize { .. })
        ));
    }

    #[test]
    fn empty_recording_has_no_tail() {
        let rec = RecordingEncoder::pcm(cfg(), 4).unwrap();
        let (tail, info) = rec.finish().unwrap();
        assert!(tail.is_none());
        assert_eq!(info.duration_ms, 0);
    }
}
