//! Audio pipeline building blocks: capture backends, a lock-free ring buffer,
//! the Opus encoder port and level metering.
//!
//! Platform capture backends are stubs until native bindings land; the mock
//! backend keeps the rest of the pipeline testable on every OS.

pub mod capture;
pub mod encoder;
pub mod level;
pub mod ring;

pub use capture::{
    AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureMode, FrameData, SampleFormat,
    default_capture,
};
pub use encoder::{EncoderConfig, EncoderError, NullEncoder, OpusApplication, OpusEncoder};
pub use level::{Level, LevelMeter};
pub use ring::{RingConsumer, RingProducer, ring_buffer};
