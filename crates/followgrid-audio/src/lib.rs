//! Audio pipeline building blocks: capture backends, a lock-free ring buffer,
//! the Opus encoder port, recording encoder and level metering.
//!
//! Platform capture backends are stubs until native bindings land; the mock
//! backend keeps the rest of the pipeline testable on every OS.

pub mod capture;
pub mod encoder;
pub mod level;
pub mod recording;
pub mod ring;

pub use capture::{
    AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureKind, CaptureMode, FrameData,
    SampleFormat, default_capture,
};
pub use encoder::{
    CODEC_OPUS, CODEC_PCM_S16LE, EncoderConfig, EncoderError, OpusApplication, OpusEncoder,
    PcmEncoder,
};
pub use level::{Level, LevelMeter};
pub use recording::{EncodedChunk, RecordingEncoder, RecordingInfo};
pub use ring::{RingConsumer, RingProducer, ring_buffer};
