//! Audio pipeline building blocks: capture backends, a lock-free ring buffer,
//! the Opus encoder port, recording encoder and level metering.
//!
//! macOS captures the microphone and system audio through CoreAudio (system audio needs
//! macOS 14.2 or later), and Windows through WASAPI (shared-mode loopback for system audio).
//! The mock backend keeps the rest of the pipeline testable on every OS.

pub mod capture;
pub mod echo;
pub mod encoder;
pub mod level;
pub mod mix;
pub mod recording;
pub mod ring;

pub use capture::{
    AudioApp, AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureKind, CaptureMode,
    DeviceEvent, FrameData, SampleFormat, default_capture, default_capture_for, list_audio_apps,
};
pub use echo::{EchoMask, Loudness};
pub use encoder::{
    CODEC_OPUS, CODEC_PCM_S16LE, EncoderConfig, EncoderError, OpusApplication, OpusEncoder,
    PcmEncoder,
};
pub use level::{Level, LevelMeter};
pub use mix::TimelineMixer;
pub use recording::{EncodedChunk, RecordingEncoder, RecordingInfo};
pub use ring::{RingConsumer, RingProducer, ring_buffer};
