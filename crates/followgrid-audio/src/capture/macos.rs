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
use super::session::{Alive, DeviceStream, Os, SessionCapture, Stream, device_ring};
use super::{AudioApp, CaptureConfig, CaptureError, CaptureMode, belongs_to, group_apps};
use crate::ring::RingProducer;
use followgrid_domain::AudioSource;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObject};
use objc2::{AnyThread, Message};
use objc2_core_audio::{
    AudioDeviceCreateIOProcID, AudioDeviceDestroyIOProcID, AudioDeviceIOProcID, AudioDeviceStart,
    AudioDeviceStop, AudioHardwareCreateAggregateDevice, AudioHardwareDestroyAggregateDevice,
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, CATapDescription, CATapMuteBehavior,
    kAudioAggregateDeviceIsPrivateKey, kAudioAggregateDeviceNameKey,
    kAudioAggregateDeviceTapAutoStartKey, kAudioAggregateDeviceTapListKey,
    kAudioAggregateDeviceUIDKey, kAudioDevicePropertyDeviceIsAlive,
    kAudioHardwarePropertyDefaultInputDevice, kAudioHardwarePropertyDefaultOutputDevice,
    kAudioHardwarePropertyProcessObjectList, kAudioHardwarePropertyTranslatePIDToProcessObject,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeInput, kAudioObjectSystemObject, kAudioObjectUnknown,
    kAudioProcessPropertyBundleID, kAudioProcessPropertyIsRunningOutput,
    kAudioSubTapDriftCompensationKey, kAudioSubTapUIDKey, kAudioTapPropertyFormat,
};
use objc2_core_audio_types::{
    AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp, kAudioFormatFlagIsFloat,
    kAudioFormatFlagIsNonInterleaved, kAudioFormatLinearPCM,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSUUID};
use std::ffi::{CStr, c_char, c_void};
use std::mem::{MaybeUninit, size_of};
use std::ptr::{self, NonNull};

const BACKEND: &str = "coreaudio-tap";
/// CoreAudio's `kAudioHardwareUnsupportedOperationError` ('unop'), for a stream format
/// this backend cannot read.
const UNSUPPORTED_FORMAT: i32 = 0x756e_6f70;
/// `kAudioDevicePropertyStreamFormat` ('sfmt'): the format a device delivers in a scope.
const DEVICE_STREAM_FORMAT: u32 = 0x7366_6d74;

/// Capture session for one [`CaptureMode`]: the shared session driving the CoreAudio calls.
pub type CoreAudioTapCapture = SessionCapture;

impl CoreAudioTapCapture {
    #[must_use]
    pub fn new(config: CaptureConfig, mode: CaptureMode) -> Self {
        Self::with_app(config, mode, None)
    }

    /// A session whose system source carries only `app`'s sound (a bundle id from
    /// [`list_apps`]); `None` records the whole system.
    #[must_use]
    pub fn with_app(config: CaptureConfig, mode: CaptureMode, app: Option<String>) -> Self {
        Self::with_os(
            config,
            mode,
            Box::new(CoreAudio {
                tap_api: TapApi::resolve,
                app,
            }),
        )
    }
}

/// The real OS calls.
struct CoreAudio {
    /// Looks up the tap entry points; replaced in tests to force "unavailable".
    tap_api: fn() -> Option<TapApi>,
    /// Bundle id of the one app to record, or `None` for the whole system.
    app: Option<String>,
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
                open_system(api, config, self.app.as_deref())
            }
            AudioSource::Mic => open_mic(config),
        }
    }

    fn default_device(&self, source: AudioSource) -> Result<String, CaptureError> {
        default_device_name(source)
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
    let len = buffer.mDataByteSize as usize / size_of::<f32>();
    if data.is_null() || !data.is_aligned() || buffer.mNumberChannels != state.channels {
        // A buffer we cannot read is audio the device delivered: report it as a gap.
        state.producer.note_lost(len as u64);
        return 0;
    }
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

impl Alive for Session {
    fn is_alive(&self) -> bool {
        // SAFETY: the property is a single `u32` flag, valid for every bit pattern.
        let alive = unsafe {
            get_property::<u32>(
                self.device,
                kAudioDevicePropertyDeviceIsAlive,
                kAudioObjectPropertyScopeGlobal,
                None,
                "AudioObjectGetPropertyData(DeviceIsAlive)",
            )
        };
        alive.is_ok_and(|alive| alive != 0)
    }
}

/// Id of the default input (microphone) or output (system audio) device, as text.
fn default_device_name(source: AudioSource) -> Result<String, CaptureError> {
    match source {
        // A Mac with no output device (a headless mini) still has a working tap, so
        // "none" is a stable id rather than an error.
        AudioSource::System => Ok(default_device_id(source)
            .map(|id| id.to_string())
            .unwrap_or_default()),
        AudioSource::Mic => default_device_id(source).map(|id| id.to_string()),
    }
}

/// The default input (microphone) or output (system audio) device.
fn default_device_id(source: AudioSource) -> Result<AudioObjectID, CaptureError> {
    let selector = match source {
        AudioSource::Mic => kAudioHardwarePropertyDefaultInputDevice,
        AudioSource::System => kAudioHardwarePropertyDefaultOutputDevice,
    };
    // SAFETY: the property is a single `AudioObjectID`, valid for every bit pattern.
    let device = unsafe {
        get_property::<AudioObjectID>(
            kAudioObjectSystemObject as AudioObjectID,
            selector,
            kAudioObjectPropertyScopeGlobal,
            None,
            "AudioObjectGetPropertyData(DefaultDevice)",
        )
    }?;
    if device == kAudioObjectUnknown {
        return Err(CaptureError::NoDevice(source));
    }
    Ok(device)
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
    device_id: String,
    format: &AudioStreamBasicDescription,
) -> Result<Box<dyn Stream>, CaptureError> {
    let (rate, channels) = stream_params(format)?;
    let converter = FrameConverter::new(source, config, rate, channels)?;
    let (producer, ring) = device_ring(rate, channels);
    session.start_io(
        device,
        IoState {
            producer,
            channels: channels as u32,
        },
    )?;
    Ok(Box::new(DeviceStream::new(
        session, device_id, ring, converter,
    )))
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
fn open_system(
    api: TapApi,
    config: CaptureConfig,
    app: Option<&str>,
) -> Result<Box<dyn Stream>, CaptureError> {
    // Read first: a switch right after this is then seen by the next poll.
    let device_id = default_device_name(AudioSource::System)?;
    let mut session = Session::new();
    session.tap_api = Some(api);

    // Either a stereo mixdown of every process of the chosen app, or a global stereo tap
    // that leaves out this process (an empty list when the HAL does not know it). Private,
    // so nothing shows up in Audio MIDI Setup or outlives a crash, and unmuted, so the user
    // still hears the call.
    let description = match app {
        Some(app) => {
            let processes: Vec<_> = app_processes(app)
                .into_iter()
                .map(NSNumber::new_u32)
                .collect();
            if processes.is_empty() {
                return Err(CaptureError::AppNotRunning);
            }
            let processes = NSArray::from_retained_slice(&processes);
            // SAFETY: the class exists (checked when the API was resolved) and the argument
            // is an array of process object ids, valid Foundation objects.
            unsafe {
                CATapDescription::initStereoMixdownOfProcesses(
                    CATapDescription::alloc(),
                    &processes,
                )
            }
        }
        None => {
            let excluded: Vec<_> = own_process_object()
                .map(NSNumber::new_u32)
                .into_iter()
                .collect();
            let excluded = NSArray::from_retained_slice(&excluded);
            // SAFETY: as above.
            unsafe {
                CATapDescription::initStereoGlobalTapButExcludeProcesses(
                    CATapDescription::alloc(),
                    &excluded,
                )
            }
        }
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
    run_stream(
        session,
        AudioSource::System,
        config,
        aggregate,
        device_id,
        &format,
    )
}

/// The HAL's audio process objects with their bundle ids (processes without one are left out).
fn audio_processes() -> Vec<(AudioObjectID, String)> {
    let system = kAudioObjectSystemObject as AudioObjectID;
    let mut address = AudioObjectPropertyAddress {
        mSelector: kAudioHardwarePropertyProcessObjectList,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let mut size = 0_u32;
    // SAFETY: the address and the size pointer are valid for the call; no qualifier is used.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            system,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
        )
    };
    if status != 0 || size == 0 {
        return Vec::new();
    }
    let mut objects = vec![kAudioObjectUnknown; size as usize / size_of::<AudioObjectID>()];
    let Some(out) = NonNull::new(objects.as_mut_ptr().cast::<c_void>()) else {
        return Vec::new();
    };
    // SAFETY: `out` points at `size` writable bytes (the vector's length times the element
    // size), and `size` bounds how much CoreAudio writes.
    let status = unsafe {
        AudioObjectGetPropertyData(
            system,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            out,
        )
    };
    if status != 0 {
        return Vec::new();
    }
    objects.truncate(size as usize / size_of::<AudioObjectID>());
    objects
        .into_iter()
        .filter_map(|object| bundle_id(object).map(|bundle| (object, bundle)))
        .collect()
}

/// Bundle id of an audio process object, if it has one.
fn bundle_id(object: AudioObjectID) -> Option<String> {
    // SAFETY: the property is a single object pointer, valid for every bit pattern; null is
    // handled below.
    let raw = unsafe {
        get_property::<*mut NSString>(
            object,
            kAudioProcessPropertyBundleID,
            kAudioObjectPropertyScopeGlobal,
            None,
            "AudioObjectGetPropertyData(ProcessBundleID)",
        )
    }
    .ok()?;
    // SAFETY: CoreAudio hands over an owned (+1) CFString, toll-free bridged to `NSString`.
    let bundle = unsafe { Retained::from_raw(raw) }?;
    Some(bundle.to_string()).filter(|bundle| !bundle.is_empty())
}

/// Whether the process is playing sound right now.
fn is_playing(object: AudioObjectID) -> bool {
    // SAFETY: the property is a `u32` flag, valid for every bit pattern.
    unsafe {
        get_property::<u32>(
            object,
            kAudioProcessPropertyIsRunningOutput,
            kAudioObjectPropertyScopeGlobal,
            None,
            "AudioObjectGetPropertyData(ProcessIsRunningOutput)",
        )
    }
    .is_ok_and(|flag| flag != 0)
}

/// Every audio process of the app `id`: the app itself and its helper processes.
fn app_processes(id: &str) -> Vec<AudioObjectID> {
    audio_processes()
        .into_iter()
        .filter(|(_, bundle)| belongs_to(bundle, id))
        .map(|(object, _)| object)
        .collect()
}

/// Apps that have a process playing sound now. Roots come from every audio process, so a
/// helper that plays sound is listed under its app.
pub fn list_apps() -> Vec<AudioApp> {
    let processes = audio_processes();
    let playing: Vec<&str> = processes
        .iter()
        .filter(|(object, _)| is_playing(*object))
        .map(|(_, bundle)| bundle.as_str())
        .collect();
    group_apps(processes.iter().map(|(_, bundle)| bundle.clone()))
        .into_iter()
        .filter(|app| playing.iter().any(|bundle| belongs_to(bundle, &app.id)))
        .collect()
}

/// The default input device.
fn open_mic(config: CaptureConfig) -> Result<Box<dyn Stream>, CaptureError> {
    let device = default_device_id(AudioSource::Mic)?;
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
    run_stream(
        Session::new(),
        AudioSource::Mic,
        config,
        device,
        device.to_string(),
        &format,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::AudioCapture;
    use objc2_core_audio_types::AudioBuffer;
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

    /// Runs `io_proc` once on a single-buffer list and returns (lost samples, buffered samples).
    fn run_io_proc(channels: u32, data: *mut c_void, bytes: u32) -> (u64, usize) {
        let (producer, mut consumer) = crate::ring::ring_buffer(64);
        let mut state = IoState {
            producer,
            channels: 1,
        };
        let mut list = AudioBufferList {
            mNumberBuffers: 1,
            mBuffers: [AudioBuffer {
                mNumberChannels: channels,
                mDataByteSize: bytes,
                mData: data,
            }],
        };
        // SAFETY: an all-zero timestamp is a valid value and the callback ignores it.
        let mut stamp: AudioTimeStamp = unsafe { std::mem::zeroed() };
        // SAFETY: every pointer is valid for the call, and `state` outlives it.
        unsafe {
            io_proc(
                0,
                NonNull::from(&mut stamp),
                NonNull::from(&mut list),
                NonNull::from(&mut stamp),
                NonNull::from(&mut list),
                NonNull::from(&mut stamp),
                ptr::from_mut(&mut state).cast(),
            );
        }
        let lost = consumer.dropped_samples();
        let mut sink = [0.0_f32; 64];
        let buffered = consumer.available();
        assert!(consumer.pop_exact(&mut sink[..buffered]));
        (lost, buffered)
    }

    #[test]
    fn an_unreadable_buffer_is_counted_as_lost() {
        let mut samples = [0.5_f32; 8];
        let good = samples.as_mut_ptr().cast::<c_void>();
        assert_eq!(run_io_proc(1, good, 16), (0, 4));
        // A channel count the stream was not set up for.
        assert_eq!(run_io_proc(2, good, 16), (4, 0));
        assert_eq!(run_io_proc(1, ptr::null_mut(), 16), (4, 0));
        // One byte off a 4-byte boundary.
        let misaligned = good.cast::<u8>().wrapping_add(1).cast::<c_void>();
        assert_eq!(run_io_proc(1, misaligned, 16), (4, 0));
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
        let os = CoreAudio {
            tap_api: || None,
            app: None,
        };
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
        let os = CoreAudio {
            tap_api: || None,
            app: None,
        };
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
    fn listing_apps_does_not_crash_and_an_unknown_app_is_not_running() {
        // The list depends on what plays sound on this machine; it only has to come back.
        let _ = list_apps();
        assert!(app_processes("invalid.followgrid.no-such-app").is_empty());
    }

    #[test]
    fn tap_api_lookup_does_not_crash_on_any_macos() {
        // `Some` on 14.2+, `None` before; both are valid, neither may crash.
        let _ = TapApi::resolve();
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
