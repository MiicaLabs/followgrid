//! macOS system-audio and microphone capture (CoreAudio process tap).
//!
//! Stub: `start` reports [`CaptureError::NotImplemented`]. The real backend
//! needs FFI, so this module will have to opt out of the workspace
//! `unsafe_code` lint with a narrowly scoped `#![allow(unsafe_code)]`.

use super::{AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureMode};
use followgrid_domain::AudioSource;

const BACKEND: &str = "coreaudio-tap";

#[derive(Debug)]
pub struct CoreAudioTapCapture {
    config: CaptureConfig,
    mode: CaptureMode,
}

impl CoreAudioTapCapture {
    #[must_use]
    pub fn new(config: CaptureConfig, mode: CaptureMode) -> Self {
        Self { config, mode }
    }
}

impl AudioCapture for CoreAudioTapCapture {
    fn start(&mut self) -> Result<(), CaptureError> {
        self.config.validate()?;
        Err(CaptureError::NotImplemented { backend: BACKEND })
    }

    fn stop(&mut self) -> Result<(), CaptureError> {
        Err(CaptureError::NotRunning)
    }

    fn is_running(&self) -> bool {
        false
    }

    fn sources(&self) -> &[AudioSource] {
        self.mode.sources()
    }

    fn next_frame(&mut self, _source: AudioSource) -> Result<Option<AudioFrame>, CaptureError> {
        Err(CaptureError::NotRunning)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_is_not_implemented() {
        let mut c = CoreAudioTapCapture::new(CaptureConfig::default(), CaptureMode::System);
        assert_eq!(
            c.start(),
            Err(CaptureError::NotImplemented { backend: BACKEND })
        );
        assert_eq!(c.sources(), &[AudioSource::System]);
    }
}
