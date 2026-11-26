//! Windows system-audio (WASAPI loopback) and microphone capture.
//!
//! Stub: `start` reports [`CaptureError::NotImplemented`]. The real backend
//! needs FFI, so this module will have to opt out of the workspace
//! `unsafe_code` lint with a narrowly scoped `#![allow(unsafe_code)]`.

use super::{AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureMode};
use followgrid_domain::AudioSource;

const BACKEND: &str = "wasapi-loopback";

#[derive(Debug)]
pub struct WasapiLoopbackCapture {
    config: CaptureConfig,
    mode: CaptureMode,
}

impl WasapiLoopbackCapture {
    #[must_use]
    pub fn new(config: CaptureConfig, mode: CaptureMode) -> Self {
        Self { config, mode }
    }
}

impl AudioCapture for WasapiLoopbackCapture {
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
        let mut c = WasapiLoopbackCapture::new(CaptureConfig::default(), CaptureMode::System);
        assert_eq!(
            c.start(),
            Err(CaptureError::NotImplemented { backend: BACKEND })
        );
        assert_eq!(c.sources(), &[AudioSource::System]);
    }
}
