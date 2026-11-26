//! Opus encoder port. The codec itself is supplied by a native binding later;
//! this crate only defines the contract and a lossless PCM fallback.
//!
//! The real Opus encoder plugs in by implementing [`OpusEncoder`] once the
//! native library is available; no cargo feature is declared for it yet because
//! that needs a native dependency. Every encoder reports its own codec label so
//! stored audio is never mislabelled.

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EncoderError {
    #[error("invalid encoder configuration: {0}")]
    InvalidConfig(&'static str),
    #[error("expected a frame of {expected} samples, got {actual}")]
    FrameSize { expected: usize, actual: usize },
    #[error("encoder backend failure: {0}")]
    Backend(String),
}

/// Codec label of [`PcmEncoder`] output: little-endian signed 16-bit PCM.
pub const CODEC_PCM_S16LE: &str = "pcm_s16le";
/// Codec label an Opus implementation of [`OpusEncoder`] returns.
pub const CODEC_OPUS: &str = "opus";

/// Opus application hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpusApplication {
    /// Speech, optimised for intelligibility.
    Voip,
    /// General audio, optimised for fidelity.
    Audio,
    /// Lowest algorithmic delay.
    LowDelay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderConfig {
    pub sample_rate_hz: u32,
    pub bitrate_bps: u32,
    pub application: OpusApplication,
    /// Samples per mono frame.
    pub frame_samples: usize,
}

impl Default for EncoderConfig {
    /// 48 kHz, 32 kbit/s speech, 20 ms frames.
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            bitrate_bps: 32_000,
            application: OpusApplication::Voip,
            frame_samples: 960,
        }
    }
}

impl EncoderConfig {
    /// Checks the limits Opus itself enforces.
    pub fn validate(&self) -> Result<(), EncoderError> {
        if !matches!(
            self.sample_rate_hz,
            8_000 | 12_000 | 16_000 | 24_000 | 48_000
        ) {
            return Err(EncoderError::InvalidConfig("unsupported sample rate"));
        }
        if !(6_000..=510_000).contains(&self.bitrate_bps) {
            return Err(EncoderError::InvalidConfig("bitrate out of range"));
        }
        // Valid frame durations are 2.5, 5, 10, 20, 40 and 60 ms (in 0.1 ms units).
        let tenth_ms = self.frame_samples as u64 * 10_000;
        let rate = u64::from(self.sample_rate_hz);
        let exact = tenth_ms.is_multiple_of(rate);
        if !exact || !matches!(tenth_ms / rate, 25 | 50 | 100 | 200 | 400 | 600) {
            return Err(EncoderError::InvalidConfig("unsupported frame duration"));
        }
        Ok(())
    }
}

/// Encodes fixed-size mono PCM frames into packets.
///
/// The concatenated output of successive `encode` calls must be decodable as one
/// stream, so a packet-based codec has to frame its own packets.
pub trait OpusEncoder: Send {
    /// Label of the bytes this encoder emits (see [`CODEC_PCM_S16LE`], [`CODEC_OPUS`]).
    fn codec(&self) -> &'static str;
    /// Encode exactly one frame of `frame_samples` samples.
    fn encode(&mut self, pcm: &[f32]) -> Result<Vec<u8>, EncoderError>;
    /// Drain anything the encoder still holds at end of stream.
    fn flush(&mut self) -> Result<Vec<u8>, EncoderError>;
}

/// Lossless fallback that emits little-endian `i16` PCM, labelled
/// [`CODEC_PCM_S16LE`]. Its output is not Opus and takes about 10x the space.
#[derive(Debug)]
pub struct PcmEncoder {
    config: EncoderConfig,
    frames_encoded: u64,
}

impl PcmEncoder {
    pub fn new(config: EncoderConfig) -> Result<Self, EncoderError> {
        config.validate()?;
        Ok(Self {
            config,
            frames_encoded: 0,
        })
    }

    #[must_use]
    pub fn frames_encoded(&self) -> u64 {
        self.frames_encoded
    }
}

impl OpusEncoder for PcmEncoder {
    fn codec(&self) -> &'static str {
        CODEC_PCM_S16LE
    }

    fn encode(&mut self, pcm: &[f32]) -> Result<Vec<u8>, EncoderError> {
        if pcm.len() != self.config.frame_samples {
            return Err(EncoderError::FrameSize {
                expected: self.config.frame_samples,
                actual: pcm.len(),
            });
        }
        let mut out = Vec::with_capacity(pcm.len() * 2);
        for &s in pcm {
            let v = (s.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
            out.extend_from_slice(&v.to_le_bytes());
        }
        self.frames_encoded += 1;
        Ok(out)
    }

    fn flush(&mut self) -> Result<Vec<u8>, EncoderError> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        assert!(EncoderConfig::default().validate().is_ok());
    }

    #[test]
    fn invalid_configs_are_rejected() {
        let base = EncoderConfig::default();
        for bad in [
            EncoderConfig {
                sample_rate_hz: 44_100,
                ..base
            },
            EncoderConfig {
                bitrate_bps: 1_000,
                ..base
            },
            EncoderConfig {
                frame_samples: 961,
                ..base
            },
            EncoderConfig {
                frame_samples: 1_000,
                ..base
            },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn pcm_encoder_emits_le_i16() {
        let cfg = EncoderConfig {
            sample_rate_hz: 16_000,
            frame_samples: 160,
            ..EncoderConfig::default()
        };
        let mut enc = PcmEncoder::new(cfg).unwrap();
        let mut pcm = vec![0.0; 160];
        pcm[0] = 1.0;
        pcm[1] = -2.0; // clamped
        let out = enc.encode(&pcm).unwrap();
        assert_eq!(out.len(), 320);
        assert_eq!(&out[..4], &[0xFF, 0x7F, 0x01, 0x80]);
        assert_eq!(enc.frames_encoded(), 1);
        assert!(enc.flush().unwrap().is_empty());
    }

    #[test]
    fn pcm_encoder_rejects_wrong_frame_size() {
        let mut enc = PcmEncoder::new(EncoderConfig::default()).unwrap();
        assert_eq!(
            enc.encode(&[0.0; 10]),
            Err(EncoderError::FrameSize {
                expected: 960,
                actual: 10
            })
        );
    }
}
