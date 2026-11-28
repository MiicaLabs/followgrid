//! The part of a capture session that does not depend on the operating system: which
//! sources a mode starts and in what order, tearing a half-started mode down, restarting
//! after a stop, and turning each source's ring into mono frames.
//!
//! A backend supplies the OS calls through [`Os`] and one [`Stream`] per source, and gets a
//! tested [`AudioCapture`] from [`SessionCapture`].

use super::convert::FrameConverter;
use super::{AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureMode};
use crate::ring::{RingConsumer, RingProducer, ring_buffer};
use followgrid_domain::AudioSource;
use std::fmt;

/// How much interleaved device audio each ring holds before it starts dropping.
const RING_SECONDS: usize = 2;
/// Samples moved from a ring to its converter per step.
const SCRATCH_SAMPLES: usize = 4096;
/// System output is started first, so a backend that cannot capture it fails before the
/// microphone is touched.
const START_ORDER: [AudioSource; 2] = [AudioSource::System, AudioSource::Mic];

/// One running source: pulls ready frames and, when dropped, releases its OS objects.
pub trait Stream: Send {
    fn next_frame(&mut self) -> Option<AudioFrame>;
}

/// Opens one source. The seam between the capture logic and the OS calls.
pub trait Os: Send {
    fn open(
        &self,
        source: AudioSource,
        config: CaptureConfig,
    ) -> Result<Box<dyn Stream>, CaptureError>;
}

/// Capture session for one [`CaptureMode`].
pub struct SessionCapture {
    config: CaptureConfig,
    mode: CaptureMode,
    os: Box<dyn Os>,
    /// Running sources in start order; either complete for the mode or empty.
    streams: Vec<(AudioSource, Box<dyn Stream>)>,
}

impl fmt::Debug for SessionCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionCapture")
            .field("config", &self.config)
            .field("mode", &self.mode)
            .field("running", &self.is_running())
            .finish_non_exhaustive()
    }
}

impl SessionCapture {
    pub(super) fn with_os(config: CaptureConfig, mode: CaptureMode, os: Box<dyn Os>) -> Self {
        Self {
            config,
            mode,
            os,
            streams: Vec::new(),
        }
    }

    /// Releases every source, last started first.
    fn release(&mut self) {
        while let Some(stream) = self.streams.pop() {
            drop(stream);
        }
    }
}

impl Drop for SessionCapture {
    fn drop(&mut self) {
        self.release();
    }
}

impl AudioCapture for SessionCapture {
    fn start(&mut self) -> Result<(), CaptureError> {
        self.config.validate()?;
        if !self.streams.is_empty() {
            return Err(CaptureError::AlreadyRunning);
        }
        let sources = self.mode.sources();
        for source in START_ORDER.into_iter().filter(|s| sources.contains(s)) {
            match self.os.open(source, self.config) {
                Ok(stream) => self.streams.push((source, stream)),
                Err(err) => {
                    // A half-started mode must not leave the first source running.
                    self.release();
                    return Err(err);
                }
            }
        }
        Ok(())
    }

    fn stop(&mut self) -> Result<(), CaptureError> {
        if self.streams.is_empty() {
            return Err(CaptureError::NotRunning);
        }
        self.release();
        Ok(())
    }

    fn is_running(&self) -> bool {
        !self.streams.is_empty() && self.streams.len() == self.mode.sources().len()
    }

    fn sources(&self) -> &[AudioSource] {
        self.mode.sources()
    }

    fn next_frame(&mut self, source: AudioSource) -> Result<Option<AudioFrame>, CaptureError> {
        if self.streams.is_empty() {
            return Err(CaptureError::NotRunning);
        }
        let (_, stream) = self
            .streams
            .iter_mut()
            .find(|(s, _)| *s == source)
            .ok_or(CaptureError::SourceUnavailable(source))?;
        Ok(stream.next_frame())
    }
}

/// A ring sized for [`RING_SECONDS`] of interleaved device audio.
pub(super) fn device_ring(rate: u32, channels: usize) -> (RingProducer, RingConsumer) {
    ring_buffer(rate as usize * channels * RING_SECONDS)
}

/// A running device source: the OS guard that feeds the ring, the ring and the converter.
pub(super) struct DeviceStream<G> {
    // Declared first so the feed stops before the ring is dropped.
    _guard: G,
    ring: RingConsumer,
    converter: FrameConverter,
    scratch: Vec<f32>,
    dropped_seen: u64,
}

impl<G> DeviceStream<G> {
    pub(super) fn new(guard: G, ring: RingConsumer, converter: FrameConverter) -> Self {
        Self {
            _guard: guard,
            ring,
            converter,
            scratch: vec![0.0; SCRATCH_SAMPLES],
            dropped_seen: 0,
        }
    }
}

impl<G: Send> Stream for DeviceStream<G> {
    fn next_frame(&mut self) -> Option<AudioFrame> {
        loop {
            if let Some(frame) = self.converter.next_frame() {
                return Some(frame);
            }
            let n = self.ring.available().min(self.scratch.len());
            if n == 0 {
                // Everything buffered has been consumed, so a reported overrun happened
                // after it: record the gap now.
                let dropped = self.ring.dropped_samples();
                if dropped > self.dropped_seen {
                    self.converter.note_dropped(dropped - self.dropped_seen);
                    self.dropped_seen = dropped;
                }
                return None;
            }
            if self.ring.pop_exact(&mut self.scratch[..n]) {
                self.converter.push(&self.scratch[..n]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    type Log = Arc<Mutex<Vec<String>>>;

    struct FakeStream {
        source: AudioSource,
        log: Log,
    }

    impl Stream for FakeStream {
        fn next_frame(&mut self) -> Option<AudioFrame> {
            None
        }
    }

    impl Drop for FakeStream {
        fn drop(&mut self) {
            self.log
                .lock()
                .unwrap()
                .push(format!("close {:?}", self.source));
        }
    }

    type Failure = Arc<Mutex<Option<(AudioSource, CaptureError)>>>;

    /// Opens sources unless told to fail one, and records what happened.
    struct FakeOs {
        log: Log,
        fail: Failure,
    }

    impl Os for FakeOs {
        fn open(
            &self,
            source: AudioSource,
            _: CaptureConfig,
        ) -> Result<Box<dyn Stream>, CaptureError> {
            self.log.lock().unwrap().push(format!("open {source:?}"));
            let mut fail = self.fail.lock().unwrap();
            if let Some((_, err)) = fail.take_if(|(s, _)| *s == source) {
                return Err(err);
            }
            Ok(Box::new(FakeStream {
                source,
                log: self.log.clone(),
            }))
        }
    }

    fn fake(mode: CaptureMode) -> (SessionCapture, Log, Failure) {
        let log = Log::default();
        let fail = Failure::default();
        let os = FakeOs {
            log: log.clone(),
            fail: fail.clone(),
        };
        let capture = SessionCapture::with_os(CaptureConfig::default(), mode, Box::new(os));
        (capture, log, fail)
    }

    fn entries(log: &Log) -> Vec<String> {
        std::mem::take(&mut *log.lock().unwrap())
    }

    #[test]
    fn dual_stream_starts_system_first_and_stops_in_reverse() {
        let (mut c, log, _) = fake(CaptureMode::DualStream);
        c.start().unwrap();
        assert!(c.is_running());
        assert_eq!(entries(&log), ["open System", "open Mic"]);
        assert_eq!(c.start(), Err(CaptureError::AlreadyRunning));
        c.stop().unwrap();
        assert!(!c.is_running());
        assert_eq!(entries(&log), ["close Mic", "close System"]);
        assert_eq!(c.stop(), Err(CaptureError::NotRunning));
    }

    #[test]
    fn a_failed_second_start_tears_the_first_source_down() {
        let (mut c, log, fail) = fake(CaptureMode::DualStream);
        *fail.lock().unwrap() = Some((AudioSource::Mic, CaptureError::NoDevice(AudioSource::Mic)));
        assert_eq!(c.start(), Err(CaptureError::NoDevice(AudioSource::Mic)));
        assert!(!c.is_running());
        assert_eq!(entries(&log), ["open System", "open Mic", "close System"]);
        assert_eq!(c.stop(), Err(CaptureError::NotRunning));
    }

    #[test]
    fn stop_leaves_the_capture_restartable() {
        let (mut c, log, _) = fake(CaptureMode::DualStream);
        c.start().unwrap();
        c.stop().unwrap();
        entries(&log);
        c.start().unwrap();
        assert!(c.is_running());
        assert_eq!(entries(&log), ["open System", "open Mic"]);
    }

    #[test]
    fn dropping_a_running_capture_releases_its_sources() {
        let (mut c, log, _) = fake(CaptureMode::DualStream);
        c.start().unwrap();
        entries(&log);
        drop(c);
        assert_eq!(entries(&log), ["close Mic", "close System"]);
    }

    #[test]
    fn single_source_modes_open_only_their_source() {
        let (mut c, log, _) = fake(CaptureMode::Mic);
        c.start().unwrap();
        assert_eq!(entries(&log), ["open Mic"]);
        assert_eq!(
            c.next_frame(AudioSource::System),
            Err(CaptureError::SourceUnavailable(AudioSource::System))
        );
        assert_eq!(c.next_frame(AudioSource::Mic), Ok(None));
    }

    #[test]
    fn invalid_config_is_rejected_before_any_os_call() {
        let (mut c, log, _) = fake(CaptureMode::System);
        c.config.frame_samples = 0;
        assert!(matches!(c.start(), Err(CaptureError::InvalidConfig(_))));
        assert!(entries(&log).is_empty());
    }

    #[test]
    fn a_device_stream_turns_its_ring_into_numbered_frames() {
        let config = CaptureConfig::default();
        let (mut producer, ring) = device_ring(config.sample_rate_hz, 1);
        let converter =
            FrameConverter::new(AudioSource::Mic, config, config.sample_rate_hz, 1).unwrap();
        let mut stream = DeviceStream::new((), ring, converter);

        assert!(stream.next_frame().is_none());
        assert!(producer.push_slice(&vec![0.25; config.frame_samples * 2 + 10]));
        let first = stream.next_frame().unwrap();
        let second = stream.next_frame().unwrap();
        assert_eq!((first.seq, first.start_sample), (0, 0));
        assert_eq!(
            (second.seq, second.start_sample),
            (1, config.frame_samples as u64)
        );
        assert_eq!(first.data.len(), config.frame_samples);
        assert!(stream.next_frame().is_none());
    }

    #[test]
    fn a_device_stream_reports_a_ring_overrun_as_a_gap() {
        let config = CaptureConfig::default();
        let (mut producer, ring) = device_ring(config.sample_rate_hz, 1);
        let converter =
            FrameConverter::new(AudioSource::Mic, config, config.sample_rate_hz, 1).unwrap();
        let mut stream = DeviceStream::new((), ring, converter);

        // A write larger than the ring is refused whole and counted.
        let too_big = vec![0.0; config.sample_rate_hz as usize * RING_SECONDS + 1];
        assert!(!producer.push_slice(&too_big));
        assert!(stream.next_frame().is_none());
        assert!(producer.push_slice(&vec![0.1; config.frame_samples]));
        let frame = stream.next_frame().unwrap();
        assert_eq!(frame.seq, 0);
        assert_eq!(frame.start_sample, too_big.len() as u64);
    }
}
