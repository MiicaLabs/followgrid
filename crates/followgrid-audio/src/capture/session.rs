//! The part of a capture session that does not depend on the operating system: which
//! sources a mode starts and in what order, tearing a half-started mode down, restarting
//! after a stop, following default-device changes, and turning each source's ring into mono
//! frames.
//!
//! A backend supplies the OS calls through [`Os`] and one [`Stream`] per source, and gets a
//! tested [`AudioCapture`] from [`SessionCapture`].

use super::convert::FrameConverter;
use super::{AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureMode, DeviceEvent};
use crate::ring::{RingConsumer, RingProducer, ring_buffer};
use followgrid_domain::AudioSource;
use std::fmt;
use std::time::{Duration, Instant};

/// How much interleaved device audio each ring holds before it starts dropping.
const RING_SECONDS: usize = 2;
/// Samples moved from a ring to its converter per step.
const SCRATCH_SAMPLES: usize = 4096;
/// System output is started first, so a backend that cannot capture it fails before the
/// microphone is touched.
const START_ORDER: [AudioSource; 2] = [AudioSource::System, AudioSource::Mic];
/// How often a running session checks its devices.
const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// One running source: pulls ready frames and, when dropped, releases its OS objects.
pub trait Stream: Send {
    fn next_frame(&mut self) -> Option<AudioFrame>;
    /// Opaque id of the device this stream reads from.
    fn device(&self) -> &str;
    /// False once the device is gone and the stream will deliver nothing more.
    fn is_alive(&self) -> bool;
}

/// Opens one source. The seam between the capture logic and the OS calls.
pub trait Os: Send {
    fn open(
        &self,
        source: AudioSource,
        config: CaptureConfig,
    ) -> Result<Box<dyn Stream>, CaptureError>;
    /// Id of the device `open` would read `source` from right now.
    fn default_device(&self, source: AudioSource) -> Result<String, CaptureError>;
}

/// One source of a running session. Its stream is `None` while no device is available.
struct Slot {
    source: AudioSource,
    stream: Option<Box<dyn Stream>>,
    lost: bool,
    /// Added to the numbers of the current stream's frames, so a reopened source carries on
    /// where the previous stream stopped.
    seq_base: u64,
    sample_base: u64,
    next_seq: u64,
    end_sample: u64,
    /// When the source last delivered a frame, or started; downtime is counted from here.
    last_frame_at: Instant,
}

impl Slot {
    fn new(source: AudioSource, stream: Option<Box<dyn Stream>>) -> Self {
        Self {
            source,
            stream,
            lost: false,
            seq_base: 0,
            sample_base: 0,
            next_seq: 0,
            end_sample: 0,
            last_frame_at: Instant::now(),
        }
    }
}

/// Capture session for one [`CaptureMode`].
pub struct SessionCapture {
    config: CaptureConfig,
    mode: CaptureMode,
    os: Box<dyn Os>,
    /// One slot per source of the mode, in start order; empty unless started.
    slots: Vec<Slot>,
    started: bool,
    /// Set by the first successful `start`: a restart then tolerates a missing device.
    ran: bool,
    last_poll: Option<Instant>,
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
            slots: Vec::new(),
            started: false,
            ran: false,
            last_poll: None,
        }
    }

    /// Releases every source, last started first.
    fn release(&mut self) {
        while let Some(slot) = self.slots.pop() {
            drop(slot);
        }
        self.started = false;
        self.last_poll = None;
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
        if self.started {
            return Err(CaptureError::AlreadyRunning);
        }
        let sources = self.mode.sources();
        for source in START_ORDER.into_iter().filter(|s| sources.contains(s)) {
            match self.os.open(source, self.config) {
                Ok(stream) => self.slots.push(Slot::new(source, Some(stream))),
                // A restart after a device was lost keeps recording what it can; the next poll
                // reports the missing source. A brand-new session still fails.
                Err(CaptureError::NoDevice(_)) if self.ran => {
                    self.slots.push(Slot::new(source, None));
                }
                Err(err) => {
                    // A half-started mode must not leave the first source running.
                    self.release();
                    return Err(err);
                }
            }
        }
        self.started = true;
        self.ran = true;
        Ok(())
    }

    fn stop(&mut self) -> Result<(), CaptureError> {
        if !self.started {
            return Err(CaptureError::NotRunning);
        }
        self.release();
        Ok(())
    }

    /// True from a successful `start` until `stop`, even while a source has no device.
    fn is_running(&self) -> bool {
        self.started
    }

    fn sources(&self) -> &[AudioSource] {
        self.mode.sources()
    }

    fn next_frame(&mut self, source: AudioSource) -> Result<Option<AudioFrame>, CaptureError> {
        if !self.started {
            return Err(CaptureError::NotRunning);
        }
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.source == source)
            .ok_or(CaptureError::SourceUnavailable(source))?;
        let Some(mut frame) = slot.stream.as_mut().and_then(|s| s.next_frame()) else {
            return Ok(None);
        };
        frame.seq += slot.seq_base;
        frame.start_sample += slot.sample_base;
        slot.next_seq = frame.seq + 1;
        slot.end_sample = frame.start_sample + frame.data.len() as u64;
        slot.last_frame_at = Instant::now();
        Ok(Some(frame))
    }

    fn poll_devices(&mut self, now: Instant) -> Vec<DeviceEvent> {
        let mut events = Vec::new();
        if !self.started
            || self
                .last_poll
                .is_some_and(|t| now.duration_since(t) < POLL_INTERVAL)
        {
            return events;
        }
        self.last_poll = Some(now);
        for slot in &mut self.slots {
            let current = self.os.default_device(slot.source);
            let stale = slot.stream.as_ref().is_some_and(|s| {
                !s.is_alive() || current.as_ref().ok().map(String::as_str) != Some(s.device())
            });
            if stale {
                slot.stream = None;
            }
            if slot.stream.is_none() {
                match self.os.open(slot.source, self.config) {
                    Ok(stream) => {
                        let down = (now - slot.last_frame_at).as_secs_f64();
                        slot.seq_base = slot.next_seq;
                        slot.sample_base =
                            slot.end_sample + (down * f64::from(self.config.sample_rate_hz)) as u64;
                        slot.stream = Some(stream);
                        if std::mem::take(&mut slot.lost) {
                            events.push(DeviceEvent::Restored(slot.source));
                        }
                    }
                    Err(_) => {
                        if !std::mem::replace(&mut slot.lost, true) {
                            events.push(DeviceEvent::Lost(slot.source));
                        }
                    }
                }
            }
        }
        events
    }
}

/// A ring sized for [`RING_SECONDS`] of interleaved device audio.
pub(super) fn device_ring(rate: u32, channels: usize) -> (RingProducer, RingConsumer) {
    ring_buffer(rate as usize * channels * RING_SECONDS)
}

/// A running device source: the OS guard that feeds the ring, the ring and the converter.
pub(super) struct DeviceStream<G> {
    // Declared first so the feed stops before the ring is dropped.
    guard: G,
    device: String,
    ring: RingConsumer,
    converter: FrameConverter,
    scratch: Vec<f32>,
    dropped_seen: u64,
}

/// The OS guard behind a [`DeviceStream`], which knows whether its device is still there.
pub(super) trait Alive {
    fn is_alive(&self) -> bool;
}

#[cfg(test)]
impl Alive for () {
    fn is_alive(&self) -> bool {
        true
    }
}

impl<G> DeviceStream<G> {
    pub(super) fn new(
        guard: G,
        device: String,
        ring: RingConsumer,
        converter: FrameConverter,
    ) -> Self {
        Self {
            guard,
            device,
            ring,
            converter,
            scratch: vec![0.0; SCRATCH_SAMPLES],
            dropped_seen: 0,
        }
    }
}

impl<G: Alive + Send> Stream for DeviceStream<G> {
    fn device(&self) -> &str {
        &self.device
    }

    fn is_alive(&self) -> bool {
        self.guard.is_alive()
    }

    fn next_frame(&mut self) -> Option<AudioFrame> {
        loop {
            if let Some(frame) = self.converter.next_frame() {
                return Some(frame);
            }
            // Report a gap before reading the ring: a stretch the device never delivered is
            // counted before the audio that follows it, which is still buffered here.
            let dropped = self.ring.dropped_samples();
            if dropped > self.dropped_seen {
                self.converter.note_dropped(dropped - self.dropped_seen);
                self.dropped_seen = dropped;
            }
            let n = self.ring.available().min(self.scratch.len());
            if n == 0 {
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
    use crate::capture::FrameData;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    type Log = Arc<Mutex<Vec<String>>>;

    struct FakeStream {
        source: AudioSource,
        device: String,
        alive: Arc<AtomicBool>,
        frames: u64,
        emitted: u64,
        log: Log,
    }

    impl Stream for FakeStream {
        fn next_frame(&mut self) -> Option<AudioFrame> {
            if self.emitted == self.frames {
                return None;
            }
            let n = self.emitted;
            self.emitted += 1;
            Some(AudioFrame {
                source: self.source,
                seq: n,
                start_sample: n * 960,
                data: FrameData::F32(vec![0.0; 960]),
            })
        }

        fn device(&self) -> &str {
            &self.device
        }

        fn is_alive(&self) -> bool {
            self.alive.load(Ordering::Relaxed)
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

    /// What the fake system looks like: each source's default device (`None` for no device),
    /// how many frames each new stream delivers, and a switch to kill the live streams.
    struct World {
        mic: Option<String>,
        system: Option<String>,
        frames: u64,
        streams: Vec<(AudioSource, Arc<AtomicBool>)>,
    }

    impl World {
        fn device(&self, source: AudioSource) -> &Option<String> {
            match source {
                AudioSource::Mic => &self.mic,
                AudioSource::System => &self.system,
            }
        }

        fn set(&mut self, source: AudioSource, device: Option<&str>) {
            let device = device.map(str::to_owned);
            match source {
                AudioSource::Mic => self.mic = device,
                AudioSource::System => self.system = device,
            }
        }

        fn kill(&self, source: AudioSource) {
            for (s, alive) in &self.streams {
                if *s == source {
                    alive.store(false, Ordering::Relaxed);
                }
            }
        }
    }

    type Shared = Arc<Mutex<World>>;

    /// Opens sources unless told to fail one, and records what happened.
    struct FakeOs {
        log: Log,
        fail: Failure,
        world: Shared,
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
            let mut world = self.world.lock().unwrap();
            let device = world
                .device(source)
                .clone()
                .ok_or(CaptureError::NoDevice(source))?;
            let alive = Arc::new(AtomicBool::new(true));
            world.streams.push((source, alive.clone()));
            Ok(Box::new(FakeStream {
                source,
                device,
                alive,
                frames: world.frames,
                emitted: 0,
                log: self.log.clone(),
            }))
        }

        fn default_device(&self, source: AudioSource) -> Result<String, CaptureError> {
            let world = self.world.lock().unwrap();
            world
                .device(source)
                .clone()
                .ok_or(CaptureError::NoDevice(source))
        }
    }

    fn fake_world(mode: CaptureMode, frames: u64) -> (SessionCapture, Log, Failure, Shared) {
        let log = Log::default();
        let fail = Failure::default();
        let world = Arc::new(Mutex::new(World {
            mic: Some("mic-a".into()),
            system: Some("out-a".into()),
            frames,
            streams: Vec::new(),
        }));
        let os = FakeOs {
            log: log.clone(),
            fail: fail.clone(),
            world: world.clone(),
        };
        let capture = SessionCapture::with_os(CaptureConfig::default(), mode, Box::new(os));
        (capture, log, fail, world)
    }

    fn fake(mode: CaptureMode) -> (SessionCapture, Log, Failure) {
        let (capture, log, fail, _) = fake_world(mode, 0);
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
        let mut stream = DeviceStream::new((), "dev".into(), ring, converter);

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
    fn a_lost_stretch_counted_before_the_next_audio_comes_first() {
        let config = CaptureConfig::default();
        let (mut producer, ring) = device_ring(config.sample_rate_hz, 1);
        let converter =
            FrameConverter::new(AudioSource::Mic, config, config.sample_rate_hz, 1).unwrap();
        let mut stream = DeviceStream::new((), "dev".into(), ring, converter);

        producer.note_lost(480);
        assert!(producer.push_slice(&vec![0.1; config.frame_samples]));
        let frame = stream.next_frame().unwrap();
        assert_eq!((frame.seq, frame.start_sample), (0, 480));
    }

    #[test]
    fn a_device_stream_reports_a_ring_overrun_as_a_gap() {
        let config = CaptureConfig::default();
        let (mut producer, ring) = device_ring(config.sample_rate_hz, 1);
        let converter =
            FrameConverter::new(AudioSource::Mic, config, config.sample_rate_hz, 1).unwrap();
        let mut stream = DeviceStream::new((), "dev".into(), ring, converter);

        // A write larger than the ring is refused whole and counted.
        let too_big = vec![0.0; config.sample_rate_hz as usize * RING_SECONDS + 1];
        assert!(!producer.push_slice(&too_big));
        assert!(stream.next_frame().is_none());
        assert!(producer.push_slice(&vec![0.1; config.frame_samples]));
        let frame = stream.next_frame().unwrap();
        assert_eq!(frame.seq, 0);
        assert_eq!(frame.start_sample, too_big.len() as u64);
    }
    #[test]
    fn a_default_device_switch_reopens_the_source_silently() {
        let (mut c, log, _, world) = fake_world(CaptureMode::DualStream, 0);
        c.start().unwrap();
        entries(&log);
        world.lock().unwrap().set(AudioSource::Mic, Some("mic-b"));
        assert!(c.poll_devices(Instant::now()).is_empty());
        assert_eq!(entries(&log), ["close Mic", "open Mic"]);
        assert!(c.is_running());
    }

    #[test]
    fn a_dead_stream_is_reopened_without_a_notice() {
        let (mut c, log, _, world) = fake_world(CaptureMode::DualStream, 0);
        c.start().unwrap();
        entries(&log);
        world.lock().unwrap().kill(AudioSource::Mic);
        assert!(c.poll_devices(Instant::now()).is_empty());
        assert_eq!(entries(&log), ["close Mic", "open Mic"]);
    }

    #[test]
    fn a_lost_device_is_reported_once_and_recovery_once() {
        let (mut c, log, _, world) = fake_world(CaptureMode::DualStream, 1);
        let start = Instant::now();
        c.start().unwrap();
        entries(&log);
        world.lock().unwrap().set(AudioSource::Mic, None);
        assert_eq!(c.poll_devices(start), [DeviceEvent::Lost(AudioSource::Mic)]);
        assert_eq!(entries(&log), ["close Mic", "open Mic"]);
        // Still gone: no second notice. The other source is untouched and still delivers.
        assert!(c.poll_devices(start + Duration::from_secs(1)).is_empty());
        assert!(c.is_running());
        assert_eq!(c.next_frame(AudioSource::Mic), Ok(None));
        assert!(c.next_frame(AudioSource::System).unwrap().is_some());

        world.lock().unwrap().set(AudioSource::Mic, Some("mic-b"));
        assert_eq!(
            c.poll_devices(start + Duration::from_secs(2)),
            [DeviceEvent::Restored(AudioSource::Mic)]
        );
        assert!(c.next_frame(AudioSource::Mic).unwrap().is_some());
        assert!(c.poll_devices(start + Duration::from_secs(3)).is_empty());
    }

    #[test]
    fn a_plain_switch_continues_the_numbering_with_no_gap() {
        let (mut c, _, _, world) = fake_world(CaptureMode::Mic, 2);
        c.start().unwrap();
        let first = c.next_frame(AudioSource::Mic).unwrap().unwrap();
        let second = c.next_frame(AudioSource::Mic).unwrap().unwrap();
        assert_eq!((first.seq, first.start_sample), (0, 0));
        assert_eq!((second.seq, second.start_sample), (1, 960));

        world.lock().unwrap().set(AudioSource::Mic, Some("mic-b"));
        assert!(c.poll_devices(Instant::now()).is_empty());
        let next = c.next_frame(AudioSource::Mic).unwrap().unwrap();
        // The old stream was delivering until now, so the new one follows on without a hole.
        assert_eq!(next.seq, 2);
        assert!(next.start_sample.abs_diff(1920) < 480);
    }

    #[test]
    fn a_source_that_was_silent_counts_that_time_when_it_is_reopened() {
        let (mut c, _, _, world) = fake_world(CaptureMode::Mic, 1);
        let start = Instant::now();
        c.start().unwrap();
        world.lock().unwrap().set(AudioSource::Mic, Some("mic-b"));
        assert!(c.poll_devices(start + Duration::from_secs(180)).is_empty());
        let next = c.next_frame(AudioSource::Mic).unwrap().unwrap();
        assert_eq!(next.seq, 0);
        // Counted from the clock, so allow 10 ms.
        assert!(next.start_sample.abs_diff(180 * 48_000) < 480);
    }

    #[test]
    fn devices_are_checked_at_most_once_per_interval() {
        let (mut c, log, _, world) = fake_world(CaptureMode::Mic, 0);
        let start = Instant::now();
        c.start().unwrap();
        assert!(c.poll_devices(start).is_empty());
        entries(&log);
        world.lock().unwrap().set(AudioSource::Mic, Some("mic-b"));
        c.poll_devices(start + Duration::from_millis(500));
        assert!(entries(&log).is_empty());
        c.poll_devices(start + Duration::from_secs(1));
        assert_eq!(entries(&log), ["close Mic", "open Mic"]);
    }

    #[test]
    fn stopping_with_a_lost_source_releases_the_rest_and_can_restart() {
        let (mut c, log, _, world) = fake_world(CaptureMode::DualStream, 0);
        c.start().unwrap();
        world.lock().unwrap().set(AudioSource::Mic, None);
        c.poll_devices(Instant::now());
        entries(&log);
        c.stop().unwrap();
        assert_eq!(entries(&log), ["close System"]);
        assert!(c.poll_devices(Instant::now()).is_empty());

        world.lock().unwrap().set(AudioSource::Mic, Some("mic-a"));
        c.start().unwrap();
        assert_eq!(entries(&log), ["open System", "open Mic"]);
    }

    #[test]
    fn a_restart_without_a_device_keeps_the_other_source_and_reports_the_loss() {
        let (mut c, _, _, world) = fake_world(CaptureMode::DualStream, 1);
        c.start().unwrap();
        c.stop().unwrap();
        world.lock().unwrap().set(AudioSource::Mic, None);
        c.start().unwrap();
        assert_eq!(
            c.poll_devices(Instant::now()),
            [DeviceEvent::Lost(AudioSource::Mic)]
        );
        assert!(c.next_frame(AudioSource::System).unwrap().is_some());
    }

    #[test]
    fn a_new_session_without_a_device_fails_to_start() {
        let (mut c, _, _, world) = fake_world(CaptureMode::DualStream, 0);
        world.lock().unwrap().set(AudioSource::Mic, None);
        assert_eq!(c.start(), Err(CaptureError::NoDevice(AudioSource::Mic)));
        assert!(!c.is_running());
    }
}
