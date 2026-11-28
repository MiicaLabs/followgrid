//! macOS system-audio and microphone capture over CoreAudio.
//!
//! System audio ([`AudioSource::System`]) comes from a private, unmuted, global stereo
//! process tap (macOS 14.2+) that excludes this process, read through a private aggregate
//! device. The microphone ([`AudioSource::Mic`]) comes from the default input device.
//! Each source has its own IOProc that copies samples into its own ring and does nothing
//! else; [`FrameConverter`] turns them into mono frames on the caller's thread.
//!
//! The tap entry points exist only on macOS 14.2 and later, so they are resolved at
//! runtime and never linked: on an older system the app still launches and `start`
//! reports [`CaptureError::Unsupported`].
//!
//! This module is the only place in the crate that opts out of the workspace
//! `unsafe_code` lint, because it calls into CoreAudio.
#![allow(unsafe_code)]

use super::convert::FrameConverter;
use super::{AudioCapture, AudioFrame, CaptureConfig, CaptureError, CaptureMode};
use crate::ring::{RingConsumer, RingProducer, ring_buffer};
use followgrid_domain::AudioSource;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObject};
use objc2::{AnyThread, Message};
use objc2_core_audio::{
    AudioDeviceCreateIOProcID, AudioDeviceDestroyIOProcID, AudioDeviceIOProcID, AudioDeviceStart,
    AudioDeviceStop, AudioHardwareCreateAggregateDevice, AudioHardwareDestroyAggregateDevice,
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress, CATapDescription,
    CATapMuteBehavior, kAudioAggregateDeviceIsPrivateKey, kAudioAggregateDeviceNameKey,
    kAudioAggregateDeviceTapAutoStartKey, kAudioAggregateDeviceTapListKey,
    kAudioAggregateDeviceUIDKey, kAudioHardwarePropertyDefaultInputDevice,
    kAudioHardwarePropertyTranslatePIDToProcessObject, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeInput, kAudioObjectSystemObject,
    kAudioObjectUnknown, kAudioSubTapDriftCompensationKey, kAudioSubTapUIDKey,
    kAudioTapPropertyFormat,
};
use objc2_core_audio_types::{
    AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp, kAudioFormatFlagIsFloat,
    kAudioFormatFlagIsNonInterleaved, kAudioFormatLinearPCM,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSUUID};
use std::ffi::{CStr, c_char, c_void};
use std::fmt;
use std::mem::{MaybeUninit, size_of};
use std::ptr::{self, NonNull};

const BACKEND: &str = "coreaudio-tap";
/// How much interleaved device audio each ring holds before it starts dropping.
const RING_SECONDS: usize = 2;
/// Samples moved from a ring to its converter per step.
const SCRATCH_SAMPLES: usize = 4096;
/// CoreAudio's `kAudioHardwareUnsupportedOperationError` ('unop'), for a stream format
/// this backend cannot read.
const UNSUPPORTED_FORMAT: i32 = 0x756e_6f70;
/// `kAudioDevicePropertyStreamFormat` ('sfmt'): the format a device delivers in a scope.
const DEVICE_STREAM_FORMAT: u32 = 0x7366_6d74;
/// The tap is started first, so a missing tap API fails before the microphone is touched.
const START_ORDER: [AudioSource; 2] = [AudioSource::System, AudioSource::Mic];

/// One running source: pulls ready frames and, when dropped, releases its OS objects.
trait Stream: Send {
    fn next_frame(&mut self) -> Option<AudioFrame>;
}

/// Opens one source. The seam between the capture logic and the OS calls.
trait Os: Send {
    fn open(
        &self,
        source: AudioSource,
        config: CaptureConfig,
    ) -> Result<Box<dyn Stream>, CaptureError>;
}

/// Capture session for one [`CaptureMode`].
pub struct CoreAudioTapCapture {
    config: CaptureConfig,
    mode: CaptureMode,
    os: Box<dyn Os>,
    /// Running sources in start order; either complete for the mode or empty.
    streams: Vec<(AudioSource, Box<dyn Stream>)>,
}

impl fmt::Debug for CoreAudioTapCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CoreAudioTapCapture")
            .field("config", &self.config)
            .field("mode", &self.mode)
            .field("running", &self.is_running())
            .finish_non_exhaustive()
    }
}

impl CoreAudioTapCapture {
    #[must_use]
    pub fn new(config: CaptureConfig, mode: CaptureMode) -> Self {
        Self::with_os(
            config,
            mode,
            Box::new(CoreAudio {
                tap_api: TapApi::resolve,
            }),
        )
    }

    fn with_os(config: CaptureConfig, mode: CaptureMode, os: Box<dyn Os>) -> Self {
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

impl Drop for CoreAudioTapCapture {
    fn drop(&mut self) {
        self.release();
    }
}

impl AudioCapture for CoreAudioTapCapture {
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

/// The real OS calls.
struct CoreAudio {
    /// Looks up the tap entry points; replaced in tests to force "unavailable".
    tap_api: fn() -> Option<TapApi>,
}

impl Os for CoreAudio {
    fn open(
        &self,
        source: AudioSource,
        config: CaptureConfig,
    ) -> Result<Box<dyn Stream>, CaptureError> {
        match source {
            AudioSource::System => {
                let api = (self.tap_api)().ok_or(CaptureError::Unsupported { backend: BACKEND })?;
                open_system(api, config)
            }
            AudioSource::Mic => open_mic(config),
        }
    }
}

type CreateTapFn =
    unsafe extern "C-unwind" fn(Option<&CATapDescription>, *mut AudioObjectID) -> i32;
type DestroyTapFn = unsafe extern "C-unwind" fn(AudioObjectID) -> i32;

/// Process-tap entry points, present on macOS 14.2 and later only.
#[derive(Clone, Copy)]
struct TapApi {
    create: CreateTapFn,
    destroy: DestroyTapFn,
}

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// `RTLD_DEFAULT`: search every image already loaded in the process.
const RTLD_DEFAULT: *mut c_void = -2_isize as *mut c_void;

fn symbol(name: &CStr) -> Option<NonNull<c_void>> {
    // SAFETY: `name` is NUL-terminated and `dlsym` only reads it; a miss returns null.
    NonNull::new(unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) })
}

impl TapApi {
    fn resolve() -> Option<Self> {
        AnyClass::get(c"CATapDescription")?;
        let create = symbol(c"AudioHardwareCreateProcessTap")?;
        let destroy = symbol(c"AudioHardwareDestroyProcessTap")?;
        // SAFETY: these are the documented signatures of the two functions, resolved by
        // name from CoreAudio, and function pointers have the size of a data pointer.
        unsafe {
            Some(Self {
                create: std::mem::transmute::<*mut c_void, CreateTapFn>(create.as_ptr()),
                destroy: std::mem::transmute::<*mut c_void, DestroyTapFn>(destroy.as_ptr()),
            })
        }
    }
}

/// State shared with the realtime callback. Only the callback touches it while IO runs.
struct IoState {
    producer: RingProducer,
    /// Interleaved channels per frame in the buffer the callback copies.
    channels: u32,
}

/// IOProc: copies the first input buffer into the ring. Realtime rules: no allocation,
/// locks, logging, I/O or Objective-C.
unsafe extern "C-unwind" fn io_proc(
    _device: AudioObjectID,
    _now: NonNull<AudioTimeStamp>,
    input: NonNull<AudioBufferList>,
    _input_time: NonNull<AudioTimeStamp>,
    _output: NonNull<AudioBufferList>,
    _output_time: NonNull<AudioTimeStamp>,
    client: *mut c_void,
) -> i32 {
    // SAFETY: `client` is the `IoState` registered with this IOProc. It stays alive until
    // the IOProc is destroyed, and nothing else touches it while the device runs.
    let state = unsafe { &mut *client.cast::<IoState>() };
    // SAFETY: CoreAudio passes a valid buffer list for the duration of the call.
    let list = unsafe { input.as_ref() };
    if list.mNumberBuffers == 0 {
        return 0;
    }
    let buffer = &list.mBuffers[0];
    let data = buffer.mData.cast::<f32>();
    if data.is_null() || !data.is_aligned() || buffer.mNumberChannels != state.channels {
        return 0;
    }
    let len = buffer.mDataByteSize as usize / size_of::<f32>();
    // SAFETY: CoreAudio guarantees `mData` holds `mDataByteSize` readable bytes.
    let samples = unsafe { std::slice::from_raw_parts(data, len) };
    // A full ring drops the whole write and counts it; the consumer reports the gap.
    state.producer.push_slice(samples);
    0
}

/// The OS objects behind one running source. Dropping it releases whatever was created,
/// in reverse order, so a failed start leaves nothing behind.
struct Session {
    tap_api: Option<TapApi>,
    tap: AudioObjectID,
    aggregate: AudioObjectID,
    /// Device the IOProc is registered on.
    device: AudioObjectID,
    proc_id: AudioDeviceIOProcID,
    started: bool,
    state: *mut IoState,
}

// SAFETY: the raw `state` pointer is only dereferenced by the IOProc thread while IO runs
// and by `drop` after the IOProc is gone; the other fields are plain ids and fn pointers.
unsafe impl Send for Session {}

impl Session {
    fn new() -> Self {
        Self {
            tap_api: None,
            tap: kAudioObjectUnknown,
            aggregate: kAudioObjectUnknown,
            device: kAudioObjectUnknown,
            proc_id: None,
            started: false,
            state: ptr::null_mut(),
        }
    }

    /// Registers the IOProc on `device` and starts it.
    fn start_io(&mut self, device: AudioObjectID, state: IoState) -> Result<(), CaptureError> {
        self.state = Box::into_raw(Box::new(state));
        let mut proc_id: AudioDeviceIOProcID = None;
        // SAFETY: `state` outlives the IOProc (freed in `drop` after it is destroyed) and
        // `proc_id` is a valid out pointer.
        let status = unsafe {
            AudioDeviceCreateIOProcID(
                device,
                Some(io_proc),
                self.state.cast(),
                NonNull::from(&mut proc_id),
            )
        };
        check(status, "AudioDeviceCreateIOProcID")?;
        self.device = device;
        self.proc_id = proc_id;
        // SAFETY: the device and IOProc id were just created by CoreAudio.
        let status = unsafe { AudioDeviceStart(device, proc_id) };
        check(status, "AudioDeviceStart")?;
        self.started = true;
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Teardown statuses are ignored: there is nothing left to do about a failure.
        // SAFETY: every id below was created by CoreAudio for this session and is released
        // once, newest first. The state is freed only after the IOProc can no longer run.
        unsafe {
            if self.started {
                AudioDeviceStop(self.device, self.proc_id);
            }
            if self.proc_id.is_some() {
                AudioDeviceDestroyIOProcID(self.device, self.proc_id);
            }
            if self.aggregate != kAudioObjectUnknown {
                AudioHardwareDestroyAggregateDevice(self.aggregate);
            }
            if let (Some(api), true) = (self.tap_api, self.tap != kAudioObjectUnknown) {
                (api.destroy)(self.tap);
            }
            if !self.state.is_null() {
                drop(Box::from_raw(self.state));
            }
        }
    }
}

/// A running device source: the OS session, its ring and its converter.
struct DeviceStream {
    // Declared first so IO stops before the ring is dropped.
    _session: Session,
    ring: RingConsumer,
    converter: FrameConverter,
    scratch: Vec<f32>,
    dropped_seen: u64,
}

impl Stream for DeviceStream {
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

fn check(status: i32, call: &'static str) -> Result<(), CaptureError> {
    if status == 0 {
        Ok(())
    } else {
        Err(CaptureError::Os { call, status })
    }
}

/// Reads one plain-data property.
///
/// # Safety
/// Every bit pattern must be a valid `T`.
unsafe fn get_property<T>(
    object: AudioObjectID,
    selector: u32,
    scope: u32,
    qualifier: Option<&i32>,
    call: &'static str,
) -> Result<T, CaptureError> {
    let mut address = AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    };
    let mut size = size_of::<T>() as u32;
    let mut value = MaybeUninit::<T>::uninit();
    let (qualifier_size, qualifier_ptr) = match qualifier {
        Some(q) => (size_of::<i32>() as u32, ptr::from_ref(q).cast::<c_void>()),
        None => (0, ptr::null()),
    };
    // SAFETY: the address, size and output pointers are valid for the call, and `size`
    // bounds how much CoreAudio writes into `value`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            qualifier_size,
            qualifier_ptr,
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    check(status, call)?;
    // SAFETY: CoreAudio reported success, so it filled the value; any bits are valid.
    Ok(unsafe { value.assume_init() })
}

/// Rate and interleaved channel count of the `f32` samples a stream delivers.
fn stream_params(format: &AudioStreamBasicDescription) -> Result<(u32, usize), CaptureError> {
    let rate = format.mSampleRate.round();
    let usable = format.mFormatID == kAudioFormatLinearPCM
        && format.mFormatFlags & kAudioFormatFlagIsFloat != 0
        && format.mBitsPerChannel == 32
        && format.mChannelsPerFrame > 0
        && (1.0..=f64::from(u32::MAX)).contains(&rate);
    if !usable {
        return Err(CaptureError::Os {
            call: "stream format (expected 32-bit float PCM)",
            status: UNSUPPORTED_FORMAT,
        });
    }
    // The callback reads one buffer. A non-interleaved format has one channel per buffer,
    // so only its first channel is captured.
    let channels = if format.mFormatFlags & kAudioFormatFlagIsNonInterleaved != 0 {
        1
    } else {
        format.mChannelsPerFrame as usize
    };
    Ok((rate as u32, channels))
}

/// Starts the IOProc on `device` and wraps it as a stream of mono frames.
fn run_stream(
    mut session: Session,
    source: AudioSource,
    config: CaptureConfig,
    device: AudioObjectID,
    format: &AudioStreamBasicDescription,
) -> Result<Box<dyn Stream>, CaptureError> {
    let (rate, channels) = stream_params(format)?;
    let converter = FrameConverter::new(source, config, rate, channels)?;
    let (producer, ring) = ring_buffer(rate as usize * channels * RING_SECONDS);
    session.start_io(
        device,
        IoState {
            producer,
            channels: channels as u32,
        },
    )?;
    Ok(Box::new(DeviceStream {
        _session: session,
        ring,
        converter,
        scratch: vec![0.0; SCRATCH_SAMPLES],
        dropped_seen: 0,
    }))
}

fn key(name: &CStr) -> Retained<NSString> {
    NSString::from_str(&name.to_string_lossy())
}

fn flag(value: bool) -> Retained<NSObject> {
    NSNumber::new_bool(value).into_super().into_super()
}

/// The HAL's object for this process, if it knows it, so the tap can leave it out.
fn own_process_object() -> Option<AudioObjectID> {
    let pid = std::process::id() as i32;
    // SAFETY: the property is a single `AudioObjectID`, valid for every bit pattern.
    let object = unsafe {
        get_property::<AudioObjectID>(
            kAudioObjectSystemObject as AudioObjectID,
            kAudioHardwarePropertyTranslatePIDToProcessObject,
            kAudioObjectPropertyScopeGlobal,
            Some(&pid),
            "AudioObjectGetPropertyData(TranslatePIDToProcessObject)",
        )
    };
    object.ok().filter(|&id| id != kAudioObjectUnknown)
}

/// Private aggregate device that holds only the tap identified by `tap_uid`.
fn aggregate_description(tap_uid: &NSString) -> Retained<NSDictionary<NSString, NSObject>> {
    let sub_tap = NSDictionary::from_retained_objects(
        &[
            &*key(kAudioSubTapUIDKey),
            &*key(kAudioSubTapDriftCompensationKey),
        ],
        &[tap_uid.retain().into_super(), flag(true)],
    );
    let taps = NSArray::from_retained_slice(&[sub_tap]);
    let uid = NSString::from_str(&format!("sh.followgrid.tap.{}", NSUUID::new().UUIDString()));
    NSDictionary::from_retained_objects(
        &[
            &*key(kAudioAggregateDeviceNameKey),
            &*key(kAudioAggregateDeviceUIDKey),
            &*key(kAudioAggregateDeviceIsPrivateKey),
            &*key(kAudioAggregateDeviceTapAutoStartKey),
            &*key(kAudioAggregateDeviceTapListKey),
        ],
        &[
            NSString::from_str("Followgrid system audio").into_super(),
            uid.into_super(),
            flag(true),
            flag(true),
            taps.into_super(),
        ],
    )
}

/// System output through a process tap on a private aggregate device.
fn open_system(api: TapApi, config: CaptureConfig) -> Result<Box<dyn Stream>, CaptureError> {
    let mut session = Session::new();
    session.tap_api = Some(api);

    // A global stereo tap that leaves out this process (an empty list when the HAL does
    // not know it). Private, so nothing shows up in Audio MIDI Setup or outlives a crash,
    // and unmuted, so the user still hears the call.
    let excluded: Vec<_> = own_process_object()
        .map(NSNumber::new_u32)
        .into_iter()
        .collect();
    let excluded = NSArray::from_retained_slice(&excluded);
    // SAFETY: the class exists (checked when the API was resolved) and the arguments are
    // valid Foundation objects.
    let description = unsafe {
        CATapDescription::initStereoGlobalTapButExcludeProcesses(
            CATapDescription::alloc(),
            &excluded,
        )
    };
    // SAFETY: plain property setters on an object we own.
    unsafe {
        description.setName(&NSString::from_str("Followgrid system audio"));
        description.setPrivate(true);
        description.setMuteBehavior(CATapMuteBehavior::Unmuted);
    }
    // SAFETY: as above.
    let tap_uid = unsafe { description.UUID().UUIDString() };

    let mut tap = kAudioObjectUnknown;
    // SAFETY: `description` and the out pointer are valid for the call.
    let status = unsafe { (api.create)(Some(&description), &mut tap) };
    check(status, "AudioHardwareCreateProcessTap")?;
    session.tap = tap;

    let aggregate_dict = aggregate_description(&tap_uid);
    let mut aggregate = kAudioObjectUnknown;
    // SAFETY: an `NSDictionary` is toll-free bridged to `CFDictionary`; both the
    // dictionary and the out pointer are valid for the call.
    let status = unsafe {
        AudioHardwareCreateAggregateDevice(
            &*Retained::as_ptr(&aggregate_dict).cast(),
            NonNull::from(&mut aggregate),
        )
    };
    check(status, "AudioHardwareCreateAggregateDevice")?;
    session.aggregate = aggregate;

    // SAFETY: the tap format is an `AudioStreamBasicDescription`, valid for any bits.
    let format = unsafe {
        get_property::<AudioStreamBasicDescription>(
            tap,
            kAudioTapPropertyFormat,
            kAudioObjectPropertyScopeGlobal,
            None,
            "AudioObjectGetPropertyData(TapFormat)",
        )
    }?;
    run_stream(session, AudioSource::System, config, aggregate, &format)
}

/// The default input device.
fn open_mic(config: CaptureConfig) -> Result<Box<dyn Stream>, CaptureError> {
    // SAFETY: the property is a single `AudioObjectID`, valid for every bit pattern.
    let device = unsafe {
        get_property::<AudioObjectID>(
            kAudioObjectSystemObject as AudioObjectID,
            kAudioHardwarePropertyDefaultInputDevice,
            kAudioObjectPropertyScopeGlobal,
            None,
            "AudioObjectGetPropertyData(DefaultInputDevice)",
        )
    }?;
    if device == kAudioObjectUnknown {
        return Err(CaptureError::NoDevice(AudioSource::Mic));
    }
    // SAFETY: the stream format is an `AudioStreamBasicDescription`, valid for any bits.
    let format = unsafe {
        get_property::<AudioStreamBasicDescription>(
            device,
            DEVICE_STREAM_FORMAT,
            kAudioObjectPropertyScopeInput,
            None,
            "AudioObjectGetPropertyData(StreamFormat)",
        )
    }?;
    run_stream(Session::new(), AudioSource::Mic, config, device, &format)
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

    fn fake(mode: CaptureMode) -> (CoreAudioTapCapture, Log, Failure) {
        let log = Log::default();
        let fail = Failure::default();
        let os = FakeOs {
            log: log.clone(),
            fail: fail.clone(),
        };
        let capture = CoreAudioTapCapture::with_os(CaptureConfig::default(), mode, Box::new(os));
        (capture, log, fail)
    }

    fn entries(log: &Log) -> Vec<String> {
        std::mem::take(&mut *log.lock().unwrap())
    }

    #[test]
    fn sources_follow_the_mode() {
        for mode in [
            CaptureMode::Mic,
            CaptureMode::System,
            CaptureMode::DualStream,
        ] {
            let c = CoreAudioTapCapture::new(CaptureConfig::default(), mode);
            assert_eq!(c.sources(), mode.sources());
        }
    }

    #[test]
    fn stop_before_start_is_not_running() {
        let mut c = CoreAudioTapCapture::new(CaptureConfig::default(), CaptureMode::System);
        assert_eq!(c.stop(), Err(CaptureError::NotRunning));
        assert!(!c.is_running());
        assert_eq!(
            c.next_frame(AudioSource::System),
            Err(CaptureError::NotRunning)
        );
    }

    #[test]
    fn a_forced_unavailable_tap_api_is_unsupported() {
        let os = CoreAudio { tap_api: || None };
        let mut c = CoreAudioTapCapture::with_os(
            CaptureConfig::default(),
            CaptureMode::System,
            Box::new(os),
        );
        assert_eq!(
            c.start(),
            Err(CaptureError::Unsupported { backend: BACKEND })
        );
        assert!(!c.is_running());
    }

    #[test]
    fn dual_stream_without_the_tap_api_never_touches_the_microphone() {
        // The tap is started first, so the unavailable API fails before any mic access.
        let os = CoreAudio { tap_api: || None };
        let mut c = CoreAudioTapCapture::with_os(
            CaptureConfig::default(),
            CaptureMode::DualStream,
            Box::new(os),
        );
        assert_eq!(
            c.start(),
            Err(CaptureError::Unsupported { backend: BACKEND })
        );
    }

    #[test]
    fn tap_api_lookup_does_not_crash_on_any_macos() {
        // `Some` on 14.2+, `None` before; both are valid, neither may crash.
        let _ = TapApi::resolve();
    }

    #[test]
    fn dual_stream_starts_the_tap_first_and_stops_in_reverse() {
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
    fn stream_params_accept_float32_and_reject_the_rest() {
        let base = AudioStreamBasicDescription {
            mSampleRate: 44_100.0,
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsFloat,
            mBytesPerPacket: 8,
            mFramesPerPacket: 1,
            mBytesPerFrame: 8,
            mChannelsPerFrame: 2,
            mBitsPerChannel: 32,
            mReserved: 0,
        };
        assert_eq!(stream_params(&base).unwrap(), (44_100, 2));
        let planar = AudioStreamBasicDescription {
            mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsNonInterleaved,
            ..base
        };
        assert_eq!(stream_params(&planar).unwrap(), (44_100, 1));
        let int16 = AudioStreamBasicDescription {
            mFormatFlags: 0,
            mBitsPerChannel: 16,
            ..base
        };
        assert!(stream_params(&int16).is_err());
        let silent = AudioStreamBasicDescription {
            mSampleRate: 0.0,
            ..base
        };
        assert!(stream_params(&silent).is_err());
    }

    /// Hardware smoke test: needs the "System Audio Recording" permission and audio playing.
    /// Run by hand with `cargo test -p followgrid-audio -- --ignored`.
    #[test]
    #[ignore = "needs audio hardware and macOS permissions"]
    fn smoke_system_audio_delivers_frames() {
        let frames = capture_for_a_second(CaptureMode::System, &[AudioSource::System]);
        assert!(frames[0] > 0, "no System frames arrived");
    }

    /// Hardware smoke test: needs the microphone permission.
    #[test]
    #[ignore = "needs audio hardware and macOS permissions"]
    fn smoke_microphone_delivers_frames() {
        let frames = capture_for_a_second(CaptureMode::Mic, &[AudioSource::Mic]);
        assert!(frames[0] > 0, "no Mic frames arrived");
    }

    /// Hardware smoke test: needs the microphone and "System Audio Recording" permissions.
    #[test]
    #[ignore = "needs audio hardware and macOS permissions"]
    fn smoke_dual_stream_delivers_frames_from_both_sources() {
        let frames = capture_for_a_second(
            CaptureMode::DualStream,
            &[AudioSource::Mic, AudioSource::System],
        );
        assert!(frames[0] > 0, "no Mic frames arrived");
        assert!(frames[1] > 0, "no System frames arrived");
    }

    fn capture_for_a_second(mode: CaptureMode, sources: &[AudioSource]) -> Vec<usize> {
        use std::time::{Duration, Instant};
        let mut c = CoreAudioTapCapture::new(CaptureConfig::default(), mode);
        c.start().unwrap();
        let mut counts = vec![0; sources.len()];
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
            for (count, &source) in counts.iter_mut().zip(sources) {
                while let Some(frame) = c.next_frame(source).unwrap() {
                    assert_eq!(frame.data.len(), CaptureConfig::default().frame_samples);
                    *count += 1;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        c.stop().unwrap();
        counts
    }
}
