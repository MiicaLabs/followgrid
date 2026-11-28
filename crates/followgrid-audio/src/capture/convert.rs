//! Turns what a device delivers (interleaved `f32` at the device's own rate and channel
//! count) into the mono [`AudioFrame`]s the [`AudioCapture`](super::AudioCapture) trait
//! promises. Platform independent, so every backend and every OS can share and test it.

use super::{AudioFrame, CaptureConfig, CaptureError, FrameData, SampleFormat};
use followgrid_domain::AudioSource;
use std::collections::VecDeque;

/// Per-source conversion stage: downmix by averaging, linear-interpolation resampling to
/// [`CaptureConfig::sample_rate_hz`], fixed-size framing and numbering.
///
/// Feed it with [`push`](Self::push), report overruns with
/// [`note_dropped`](Self::note_dropped), and pull frames with
/// [`next_frame`](Self::next_frame).
#[derive(Debug)]
pub struct FrameConverter {
    source: AudioSource,
    out_rate: u32,
    src_rate: u32,
    channels: usize,
    format: SampleFormat,
    frame_samples: usize,
    /// Trailing interleaved samples that do not yet make a whole device frame.
    leftover: Vec<f32>,
    /// Mono input not yet fully consumed by the resampler.
    pending: Vec<f32>,
    /// Position of the next output sample in `pending`, in units of `1 / out_rate`
    /// input samples. Integer arithmetic keeps the position drift-free.
    pos: u64,
    /// Mono output at the config rate waiting to be cut into frames.
    out: VecDeque<f32>,
    next_seq: u64,
    /// Index since start of the first sample in `out`.
    out_start: u64,
}

impl FrameConverter {
    /// `source_rate_hz` and `channels` describe the device stream; the rest of the output
    /// shape comes from `config`.
    pub fn new(
        source: AudioSource,
        config: CaptureConfig,
        source_rate_hz: u32,
        channels: usize,
    ) -> Result<Self, CaptureError> {
        config.validate()?;
        if source_rate_hz == 0 {
            return Err(CaptureError::InvalidConfig(
                "source sample rate must be non-zero",
            ));
        }
        if channels == 0 {
            return Err(CaptureError::InvalidConfig(
                "source channel count must be non-zero",
            ));
        }
        Ok(Self {
            source,
            out_rate: config.sample_rate_hz,
            src_rate: source_rate_hz,
            channels,
            format: config.format,
            frame_samples: config.frame_samples,
            leftover: Vec::new(),
            pending: Vec::new(),
            pos: 0,
            out: VecDeque::new(),
            next_seq: 0,
            out_start: 0,
        })
    }

    /// Adds interleaved device samples. The slice may end in the middle of a device frame.
    pub fn push(&mut self, interleaved: &[f32]) {
        let mut rest = interleaved;
        if !self.leftover.is_empty() {
            let take = (self.channels - self.leftover.len()).min(rest.len());
            self.leftover.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
            if self.leftover.len() < self.channels {
                return;
            }
            let mono = mean(&self.leftover);
            self.leftover.clear();
            self.accept(mono);
        }
        let mut chunks = rest.chunks_exact(self.channels);
        for chunk in &mut chunks {
            self.accept(mean(chunk));
        }
        self.leftover.extend_from_slice(chunks.remainder());
        self.resample();
    }

    /// Reports interleaved device samples lost before the next ones (the ring's overrun
    /// counter delta). Any partial frame is discarded and `start_sample` jumps over the
    /// lost duration, converted to the config rate, so the gap is visible downstream.
    pub fn note_dropped(&mut self, dropped_samples: u64) {
        let device_frames = dropped_samples / self.channels as u64;
        let lost = device_frames * u64::from(self.out_rate) / u64::from(self.src_rate);
        self.out_start += self.out.len() as u64 + lost;
        self.out.clear();
    }

    /// Next whole frame, or `None` when fewer than `frame_samples` are ready.
    pub fn next_frame(&mut self) -> Option<AudioFrame> {
        if self.out.len() < self.frame_samples {
            return None;
        }
        let samples = self.out.drain(..self.frame_samples);
        let data = match self.format {
            SampleFormat::F32 => FrameData::F32(samples.collect()),
            SampleFormat::I16 => FrameData::I16(
                samples
                    .map(|s| (s.clamp(-1.0, 1.0) * 32_767.0).round() as i16)
                    .collect(),
            ),
        };
        let frame = AudioFrame {
            source: self.source,
            seq: self.next_seq,
            start_sample: self.out_start,
            data,
        };
        self.next_seq += 1;
        self.out_start += self.frame_samples as u64;
        Some(frame)
    }

    fn accept(&mut self, mono: f32) {
        if self.src_rate == self.out_rate {
            self.out.push_back(mono);
        } else {
            self.pending.push(mono);
        }
    }

    /// Emits every output sample whose two neighbouring input samples are available.
    fn resample(&mut self) {
        if self.src_rate == self.out_rate {
            return;
        }
        let out_rate = u64::from(self.out_rate);
        loop {
            let i = (self.pos / out_rate) as usize;
            let frac_num = self.pos % out_rate;
            let Some(&a) = self.pending.get(i) else {
                break;
            };
            if frac_num == 0 {
                self.out.push_back(a);
            } else if let Some(&b) = self.pending.get(i + 1) {
                let frac = frac_num as f32 / self.out_rate as f32;
                self.out.push_back(a + (b - a) * frac);
            } else {
                break;
            }
            self.pos += u64::from(self.src_rate);
        }
        // Keep the sample the next output starts from.
        let consumed = (self.pos / out_rate) as usize;
        let consumed = consumed.min(self.pending.len());
        self.pending.drain(..consumed);
        self.pos -= consumed as u64 * out_rate;
    }
}

fn mean(frame: &[f32]) -> f32 {
    frame.iter().sum::<f32>() / frame.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(rate: u32, frame: usize, format: SampleFormat) -> CaptureConfig {
        CaptureConfig {
            sample_rate_hz: rate,
            format,
            frame_samples: frame,
        }
    }

    fn converter(src_rate: u32, channels: usize, config: CaptureConfig) -> FrameConverter {
        FrameConverter::new(AudioSource::System, config, src_rate, channels).unwrap()
    }

    fn drain_f32(c: &mut FrameConverter) -> Vec<f32> {
        let mut all = Vec::new();
        while let Some(frame) = c.next_frame() {
            all.extend_from_slice(&frame.data.to_f32());
        }
        all
    }

    #[test]
    fn stereo_is_averaged_to_mono() {
        let mut c = converter(48_000, 2, cfg(48_000, 3, SampleFormat::F32));
        c.push(&[1.0, 0.0, 0.0, 1.0, 0.5, 0.5, -1.0, 1.0]);
        let frame = c.next_frame().unwrap();
        assert_eq!(frame.data, FrameData::F32(vec![0.5, 0.5, 0.5]));
        assert_eq!(frame.source, AudioSource::System);
        // The fourth device frame is still buffered.
        assert!(c.next_frame().is_none());
    }

    #[test]
    fn identity_at_equal_rates_passes_samples_through() {
        let input: Vec<f32> = (0..960).map(|i| i as f32 * 0.001).collect();
        let mut c = converter(48_000, 1, cfg(48_000, 960, SampleFormat::F32));
        c.push(&input);
        let frame = c.next_frame().unwrap();
        assert_eq!(frame.data, FrameData::F32(input));
        assert_eq!((frame.seq, frame.start_sample), (0, 0));
    }

    #[test]
    fn resampling_44k_to_48k_has_the_right_length_and_shape() {
        // One frame per sample, so the frame count is the output length.
        let mut c = converter(44_100, 1, cfg(48_000, 1, SampleFormat::F32));
        let ramp: Vec<f32> = (0..44_100).map(|i| i as f32).collect();
        c.push(&ramp);
        let out = drain_f32(&mut c);
        // One second in is one second out, less the sample held back for interpolation.
        assert!((47_997..=48_000).contains(&out.len()), "len {}", out.len());
        // A ramp stays a ramp: output k sits at input position k * 44100 / 48000.
        for (k, v) in out.iter().enumerate() {
            let expected = k as f32 * 44_100.0 / 48_000.0;
            assert!((v - expected).abs() < 0.01, "k {k}: {v} vs {expected}");
        }
    }

    #[test]
    fn resampling_is_independent_of_how_input_is_split() {
        let input: Vec<f32> = (0..4_410).map(|i| (i as f32 * 0.05).sin()).collect();
        let config = cfg(48_000, 1, SampleFormat::F32);
        let mut whole = converter(44_100, 1, config);
        whole.push(&input);
        let mut split = converter(44_100, 1, config);
        for part in input.chunks(97) {
            split.push(part);
        }
        assert_eq!(drain_f32(&mut whole), drain_f32(&mut split));
    }

    #[test]
    fn downsampling_48k_to_16k_keeps_every_third_sample() {
        let mut c = converter(48_000, 1, cfg(16_000, 1, SampleFormat::F32));
        let ramp: Vec<f32> = (0..30).map(|i| i as f32).collect();
        c.push(&ramp);
        let out = drain_f32(&mut c);
        assert_eq!(&out[..4], &[0.0, 3.0, 6.0, 9.0]);
    }

    #[test]
    fn frames_carry_the_remainder_across_uneven_pushes() {
        let mut c = converter(48_000, 1, cfg(48_000, 4, SampleFormat::F32));
        c.push(&[1.0, 2.0, 3.0]);
        assert!(c.next_frame().is_none());
        c.push(&[4.0, 5.0, 6.0]);
        let first = c.next_frame().unwrap();
        assert_eq!(first.data, FrameData::F32(vec![1.0, 2.0, 3.0, 4.0]));
        assert!(c.next_frame().is_none());
        c.push(&[7.0, 8.0, 9.0]);
        let second = c.next_frame().unwrap();
        assert_eq!(second.data, FrameData::F32(vec![5.0, 6.0, 7.0, 8.0]));
        assert_eq!((second.seq, second.start_sample), (1, 4));
    }

    #[test]
    fn a_device_frame_split_across_pushes_is_not_misaligned() {
        let mut c = converter(48_000, 2, cfg(48_000, 3, SampleFormat::F32));
        c.push(&[1.0, 3.0, 5.0]);
        c.push(&[7.0, 9.0]);
        c.push(&[11.0]);
        let frame = c.next_frame().unwrap();
        assert_eq!(frame.data, FrameData::F32(vec![2.0, 6.0, 10.0]));
    }

    #[test]
    fn i16_output_is_scaled_and_clamped() {
        let mut c = converter(48_000, 1, cfg(48_000, 5, SampleFormat::I16));
        c.push(&[0.0, 0.5, -0.5, 2.0, -2.0]);
        let frame = c.next_frame().unwrap();
        assert_eq!(
            frame.data,
            FrameData::I16(vec![0, 16_384, -16_384, 32_767, -32_767])
        );
    }

    #[test]
    fn dropped_samples_show_as_a_start_sample_gap() {
        let mut c = converter(48_000, 1, cfg(48_000, 4, SampleFormat::F32));
        c.push(&[1.0; 4]);
        let first = c.next_frame().unwrap();
        assert_eq!((first.seq, first.start_sample), (0, 0));
        c.note_dropped(8);
        c.push(&[2.0; 4]);
        let second = c.next_frame().unwrap();
        // `seq` stays gap-free; only the sample index jumps over the lost 8 samples.
        assert_eq!((second.seq, second.start_sample), (1, 12));
    }

    #[test]
    fn the_gap_is_converted_to_the_config_rate() {
        // 441 stereo device frames at 44.1 kHz are 10 ms, i.e. 480 samples at 48 kHz.
        let mut c = converter(44_100, 2, cfg(48_000, 1, SampleFormat::F32));
        c.note_dropped(882);
        c.push(&[1.0, 1.0, 1.0, 1.0]);
        let frame = c.next_frame().unwrap();
        assert_eq!(frame.start_sample, 480);
    }

    #[test]
    fn a_gap_discards_the_partial_frame_but_keeps_the_numbering_exact() {
        let mut c = converter(48_000, 1, cfg(48_000, 4, SampleFormat::F32));
        c.push(&[1.0; 6]);
        assert_eq!(c.next_frame().unwrap().start_sample, 0);
        // Two samples are buffered; with two lost, the next frame starts at 8.
        c.note_dropped(2);
        c.push(&[3.0; 4]);
        let frame = c.next_frame().unwrap();
        assert_eq!((frame.seq, frame.start_sample), (1, 8));
    }

    #[test]
    fn invalid_shapes_are_rejected() {
        let config = CaptureConfig::default();
        assert!(FrameConverter::new(AudioSource::Mic, config, 0, 2).is_err());
        assert!(FrameConverter::new(AudioSource::Mic, config, 48_000, 0).is_err());
        let bad = CaptureConfig {
            frame_samples: 0,
            ..config
        };
        assert!(FrameConverter::new(AudioSource::Mic, bad, 48_000, 2).is_err());
    }
}
