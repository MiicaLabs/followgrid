//! Windows system-audio and microphone capture over WASAPI.
//!
//! System audio ([`AudioSource::System`]) is a shared-mode loopback of the default render
//! endpoint, so nothing is muted. The microphone ([`AudioSource::Mic`]) is a shared-mode
//! capture of the default capture endpoint. Each source has its own pump thread that polls
//! WASAPI and copies the samples into its own ring; [`FrameConverter`] turns them into mono
//! frames on the caller's thread.
//!
//! COM interfaces are not `Send`, so the pump thread creates and drops every one of them
//! itself and reports how the setup went back to `start`.
//!
//! This module and `macos.rs` are the only places in the crate that opt out of the
//! workspace `unsafe_code` lint, because they call into the operating system.
#![allow(unsafe_code)]

use super::convert::FrameConverter;
use super::session::{Alive, DeviceStream, Os, SessionCapture, Stream, device_ring};
use super::wasapi_rules::{GapTracker, check_mix_format, map_hresult};
use super::{CaptureConfig, CaptureError, CaptureMode};
use crate::ring::{RingConsumer, RingProducer};
use followgrid_domain::AudioSource;
use std::ptr;
use std::slice;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eCapture,
    eConsole, eRender,
};
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

/// How often a pump asks WASAPI for packets.
const POLL: Duration = Duration::from_millis(10);
/// Size of the buffer requested from WASAPI (100 ns units, 1 s), so a late wake-up does
/// not overrun it.
const BUFFER_100NS: i64 = 10_000_000;
/// Error status for a failure that has no `HRESULT` of its own.
const NO_STATUS: i32 = -1;

/// Capture session for one [`CaptureMode`]: the shared session driving the WASAPI calls.
pub type WasapiLoopbackCapture = SessionCapture;

impl WasapiLoopbackCapture {
    #[must_use]
    pub fn new(config: CaptureConfig, mode: CaptureMode) -> Self {
        Self::with_os(config, mode, Box::new(Wasapi))
    }
}

/// The real OS calls.
struct Wasapi;

impl Os for Wasapi {
    fn open(
        &self,
        source: AudioSource,
        config: CaptureConfig,
    ) -> Result<Box<dyn Stream>, CaptureError> {
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let pump_stop = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name(format!("followgrid-wasapi-{source:?}"))
            .spawn(move || pump(source, &pump_stop, &ready_tx))
            .map_err(|_| CaptureError::Os {
                call: "spawn capture thread",
                status: NO_STATUS,
            })?;
        // From here the guard stops and joins the thread on every path, including errors.
        let guard = PumpGuard {
            stop,
            handle: Some(handle),
        };
        let Ready {
            rate,
            channels,
            ring,
            device,
        } = ready_rx.recv().map_err(|_| CaptureError::Os {
            call: "capture thread",
            status: NO_STATUS,
        })??;
        let converter = FrameConverter::new(source, config, rate, channels)?;
        Ok(Box::new(DeviceStream::new(guard, device, ring, converter)))
    }

    fn default_device(&self, source: AudioSource) -> Result<String, CaptureError> {
        // The caller's thread has not necessarily initialized COM.
        // SAFETY: balanced by the `CoUninitialize` below when this call succeeded.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let id = default_endpoint(source).and_then(|device| endpoint_id(&device, source));
        if hr.is_ok() {
            // SAFETY: matches the successful `CoInitializeEx` above, on this same thread.
            unsafe { CoUninitialize() };
        }
        id
    }
}

/// What a pump thread reports once its stream is running.
struct Ready {
    rate: u32,
    channels: usize,
    ring: RingConsumer,
    device: String,
}

/// Stops a pump thread and waits for it, which also releases its WASAPI objects.
struct PumpGuard {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Alive for PumpGuard {
    /// The pump ends by itself when the device is unplugged or invalidated.
    fn is_alive(&self) -> bool {
        self.handle.as_ref().is_some_and(|h| !h.is_finished())
    }
}

impl Drop for PumpGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            // A panicked pump has nothing left to release.
            let _ = handle.join();
        }
    }
}

/// The WASAPI objects for one running source, with the stream format they deliver.
struct Endpoint {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    rate: u32,
    channels: usize,
    device: String,
}

type ReadyTx = mpsc::SyncSender<Result<Ready, CaptureError>>;

/// Pump thread body: sets up COM and the endpoint, reports the outcome, then copies
/// packets into the ring until told to stop or the device goes away.
fn pump(source: AudioSource, stop: &AtomicBool, ready: &ReadyTx) {
    // SAFETY: balanced by the `CoUninitialize` below, on this same thread.
    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if hr.is_err() {
        let _ = ready.send(Err(map_hresult(hr.0, "CoInitializeEx", source)));
        return;
    }
    // Every COM object lives inside `run`, so they are all released before this call.
    run(source, stop, ready);
    // SAFETY: matches the successful `CoInitializeEx` above.
    unsafe { CoUninitialize() };
}

fn run(source: AudioSource, stop: &AtomicBool, ready: &ReadyTx) {
    let endpoint = match open_endpoint(source) {
        Ok(endpoint) => endpoint,
        Err(err) => {
            let _ = ready.send(Err(err));
            return;
        }
    };
    let (producer, ring) = device_ring(endpoint.rate, endpoint.channels);
    // SAFETY: the client was initialized by `open_endpoint`.
    if let Err(err) = unsafe { endpoint.client.Start() } {
        let _ = ready.send(Err(map_hresult(
            err.code().0,
            "IAudioClient::Start",
            source,
        )));
        return;
    }
    let origin = now_100ns();
    let ready_ok = Ready {
        rate: endpoint.rate,
        channels: endpoint.channels,
        ring,
        device: endpoint.device.clone(),
    };
    if ready.send(Ok(ready_ok)).is_err() {
        // SAFETY: the client is running.
        let _ = unsafe { endpoint.client.Stop() };
        return;
    }
    copy_packets(&endpoint, producer, origin, stop);
    // SAFETY: the client is running; a failure to stop leaves nothing to do.
    let _ = unsafe { endpoint.client.Stop() };
}

/// Default endpoint for `source`, initialized for shared-mode capture.
fn open_endpoint(source: AudioSource) -> Result<Endpoint, CaptureError> {
    let fail = |call: &'static str| {
        move |err: windows::core::Error| map_hresult(err.code().0, call, source)
    };

    // System audio is the render endpoint read back as loopback; the microphone is the
    // capture endpoint.
    let stream_flags = match source {
        AudioSource::System => AUDCLNT_STREAMFLAGS_LOOPBACK,
        AudioSource::Mic => 0,
    };
    let device = default_endpoint(source)?;
    let device_id = endpoint_id(&device, source)?;
    // SAFETY: the device is a live COM object and `IAudioClient` is a valid interface for it.
    let client: IAudioClient =
        unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(fail("IMMDevice::Activate"))?;

    // SAFETY: the client is a live COM object. The returned format is freed on every path
    // below, after its last use.
    let format = unsafe { client.GetMixFormat() }.map_err(fail("IAudioClient::GetMixFormat"))?;
    let result = mix_params(format).and_then(|(rate, channels)| {
        // SAFETY: `format` is the client's own mix format and stays valid until freed below.
        unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                stream_flags,
                BUFFER_100NS,
                0,
                format,
                None,
            )
        }
        .map_err(fail("IAudioClient::Initialize"))?;
        Ok((rate, channels))
    });
    // SAFETY: `GetMixFormat` allocates with the COM task allocator and nothing uses the
    // format past this point.
    unsafe { CoTaskMemFree(Some(format.cast_const().cast())) };
    let (rate, channels) = result?;

    // SAFETY: the client is initialized, so the capture service is available.
    let capture: IAudioCaptureClient =
        unsafe { client.GetService() }.map_err(fail("IAudioClient::GetService"))?;
    Ok(Endpoint {
        client,
        capture,
        rate,
        channels,
        device: device_id,
    })
}

/// The default endpoint for `source`: the render endpoint for system audio (read back as
/// loopback), the capture endpoint for the microphone.
fn default_endpoint(source: AudioSource) -> Result<IMMDevice, CaptureError> {
    let fail = |call: &'static str| {
        move |err: windows::core::Error| map_hresult(err.code().0, call, source)
    };
    // SAFETY: plain COM activation; the class id and context are valid.
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(fail("CoCreateInstance(MMDeviceEnumerator)"))?;
    let flow = match source {
        AudioSource::System => eRender,
        AudioSource::Mic => eCapture,
    };
    // SAFETY: the enumerator is a live COM object.
    unsafe { enumerator.GetDefaultAudioEndpoint(flow, eConsole) }
        .map_err(fail("GetDefaultAudioEndpoint"))
}

/// The endpoint's stable id string.
fn endpoint_id(device: &IMMDevice, source: AudioSource) -> Result<String, CaptureError> {
    // SAFETY: the device is a live COM object.
    let id = unsafe { device.GetId() }
        .map_err(|err| map_hresult(err.code().0, "IMMDevice::GetId", source))?;
    // SAFETY: `GetId` returns a NUL-terminated string.
    let text = unsafe { id.to_string() };
    // SAFETY: the string came from the COM task allocator and is freed once, after the copy.
    unsafe { CoTaskMemFree(Some(id.0.cast_const().cast())) };
    text.map_err(|_| CaptureError::Os {
        call: "IMMDevice::GetId",
        status: NO_STATUS,
    })
}

/// Rate and channel count of a mix format, if it is usable.
fn mix_params(format: *mut WAVEFORMATEX) -> Result<(u32, usize), CaptureError> {
    // SAFETY: WASAPI returns a valid, fully initialized `WAVEFORMATEX`. The struct is
    // packed, so it is copied out rather than referenced.
    let base = unsafe { format.read_unaligned() };
    let is_float = if u32::from(base.wFormatTag) == WAVE_FORMAT_IEEE_FLOAT {
        true
    } else if u32::from(base.wFormatTag) == WAVE_FORMAT_EXTENSIBLE
        && usize::from(base.cbSize) + size_of::<WAVEFORMATEX>() >= size_of::<WAVEFORMATEXTENSIBLE>()
    {
        // SAFETY: an extensible format is a `WAVEFORMATEXTENSIBLE` and `cbSize` says the
        // extra bytes are present.
        let extended = unsafe { format.cast::<WAVEFORMATEXTENSIBLE>().read_unaligned() };
        let sub_format = extended.SubFormat;
        sub_format == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
    } else {
        false
    };
    check_mix_format(
        is_float,
        base.wBitsPerSample,
        base.nChannels,
        base.nSamplesPerSec,
    )
}

/// Clock reading in 100 ns units, the clock WASAPI packet timestamps use, or `None` when it
/// cannot be read.
fn now_100ns() -> Option<u64> {
    let (mut counter, mut frequency) = (0_i64, 0_i64);
    // SAFETY: both out pointers are valid. These calls cannot fail on Windows XP or later.
    let ok = unsafe {
        QueryPerformanceCounter(&mut counter).is_ok()
            && QueryPerformanceFrequency(&mut frequency).is_ok()
    };
    if !ok || frequency <= 0 {
        return None;
    }
    let units = i128::from(counter) * 10_000_000 / i128::from(frequency);
    u64::try_from(units).ok()
}

/// Copies packets into the ring, reporting any stretch with no packets as lost, until
/// `stop` is set or the device fails (unplugged, format changed). A lost device ends the
/// pump, which the session sees through [`PumpGuard`]'s `is_alive` and reopens.
fn copy_packets(
    endpoint: &Endpoint,
    mut producer: RingProducer,
    origin: Option<u64>,
    stop: &AtomicBool,
) {
    let channels = endpoint.channels;
    let mut gaps = GapTracker::new(endpoint.rate, channels, origin);
    // Grown on demand and reused, for packets WASAPI flags as silent.
    let mut silence: Vec<f32> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        loop {
            // SAFETY: the capture client belongs to a running, initialized client.
            let Ok(pending) = (unsafe { endpoint.capture.GetNextPacketSize() }) else {
                return;
            };
            if pending == 0 {
                break;
            }
            let mut data: *mut u8 = ptr::null_mut();
            let (mut frames, mut flags, mut timestamp) = (0_u32, 0_u32, 0_u64);
            // SAFETY: all out pointers are valid for the call.
            let got = unsafe {
                endpoint.capture.GetBuffer(
                    &mut data,
                    &mut frames,
                    &mut flags,
                    None,
                    Some(&mut timestamp),
                )
            };
            if got.is_err() {
                return;
            }
            // The device says when its timestamp is not to be trusted; a gap measured from
            // it could be of any size.
            let reliable = flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0.cast_unsigned() == 0;
            let lost = gaps.packet(reliable.then_some(timestamp), frames);
            if lost > 0 {
                producer.note_lost(lost);
            }
            let len = frames as usize * channels;
            let is_silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0.cast_unsigned() != 0;
            if is_silent || data.is_null() {
                if silence.len() < len {
                    silence.resize(len, 0.0);
                }
                producer.push_slice(&silence[..len]);
            } else if data.cast::<f32>().is_aligned() {
                // SAFETY: WASAPI guarantees the buffer holds `frames` frames of `channels`
                // 32-bit floats (checked by `check_mix_format`) until `ReleaseBuffer`.
                let samples = unsafe { slice::from_raw_parts(data.cast::<f32>(), len) };
                // A full ring drops the whole write and counts it; the consumer reports it.
                producer.push_slice(samples);
            } else {
                producer.note_lost(len as u64);
            }
            // SAFETY: releases exactly the buffer obtained above.
            if unsafe { endpoint.capture.ReleaseBuffer(frames) }.is_err() {
                return;
            }
        }
        thread::sleep(POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::AudioCapture;

    #[test]
    fn sources_follow_the_mode() {
        for mode in [
            CaptureMode::Mic,
            CaptureMode::System,
            CaptureMode::DualStream,
        ] {
            let c = WasapiLoopbackCapture::new(CaptureConfig::default(), mode);
            assert_eq!(c.sources(), mode.sources());
        }
    }

    #[test]
    fn stop_before_start_is_not_running() {
        let mut c = WasapiLoopbackCapture::new(CaptureConfig::default(), CaptureMode::System);
        assert_eq!(c.stop(), Err(CaptureError::NotRunning));
        assert!(!c.is_running());
        assert_eq!(
            c.next_frame(AudioSource::System),
            Err(CaptureError::NotRunning)
        );
    }

    #[test]
    fn invalid_config_is_rejected_before_any_audio_call() {
        let config = CaptureConfig {
            frame_samples: 0,
            ..CaptureConfig::default()
        };
        let mut c = WasapiLoopbackCapture::new(config, CaptureMode::DualStream);
        assert!(matches!(c.start(), Err(CaptureError::InvalidConfig(_))));
    }

    fn base_format(tag: u32, bits: u16, cb_size: u16) -> WAVEFORMATEX {
        WAVEFORMATEX {
            wFormatTag: tag as u16,
            nChannels: 2,
            nSamplesPerSec: 48_000,
            nAvgBytesPerSec: 48_000 * 2 * u32::from(bits / 8),
            nBlockAlign: 2 * (bits / 8),
            wBitsPerSample: bits,
            cbSize: cb_size,
        }
    }

    fn extensible(sub_format: windows::core::GUID) -> WAVEFORMATEXTENSIBLE {
        WAVEFORMATEXTENSIBLE {
            Format: base_format(WAVE_FORMAT_EXTENSIBLE, 32, 22),
            SubFormat: sub_format,
            ..WAVEFORMATEXTENSIBLE::default()
        }
    }

    #[test]
    fn a_plain_float_mix_format_is_usable() {
        let mut format = base_format(WAVE_FORMAT_IEEE_FLOAT, 32, 0);
        assert_eq!(mix_params(&mut format), Ok((48_000, 2)));
    }

    #[test]
    fn an_extensible_float_mix_format_is_usable() {
        let mut format = extensible(KSDATAFORMAT_SUBTYPE_IEEE_FLOAT);
        assert_eq!(
            mix_params(ptr::from_mut(&mut format).cast()),
            Ok((48_000, 2))
        );
    }

    #[test]
    fn other_mix_formats_are_not_usable() {
        // An extensible format carrying integer PCM.
        let pcm = windows::core::GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
        let mut format = extensible(pcm);
        assert!(mix_params(ptr::from_mut(&mut format).cast()).is_err());
        // Plain 16-bit PCM.
        let mut format = base_format(1, 16, 0);
        assert!(mix_params(&mut format).is_err());
        // An extensible tag whose `cbSize` is too small for the extensible layout is not
        // read past its own header.
        let mut format = base_format(WAVE_FORMAT_EXTENSIBLE, 32, 0);
        assert!(mix_params(&mut format).is_err());
    }

    /// Hardware smoke test: needs an output device with audio playing.
    /// Run by hand on Windows with `cargo test -p followgrid-audio -- --ignored`.
    #[test]
    #[ignore = "needs audio hardware"]
    fn smoke_system_audio_delivers_frames() {
        let frames = capture_for_a_second(CaptureMode::System, &[AudioSource::System]);
        assert!(frames[0] > 0, "no System frames arrived");
    }

    /// Hardware smoke test: needs a microphone and the desktop-app microphone privacy
    /// setting turned on.
    #[test]
    #[ignore = "needs audio hardware"]
    fn smoke_microphone_delivers_frames() {
        let frames = capture_for_a_second(CaptureMode::Mic, &[AudioSource::Mic]);
        assert!(frames[0] > 0, "no Mic frames arrived");
    }

    /// Hardware smoke test: needs both of the above.
    #[test]
    #[ignore = "needs audio hardware"]
    fn smoke_dual_stream_delivers_frames_from_both_sources() {
        let frames = capture_for_a_second(
            CaptureMode::DualStream,
            &[AudioSource::Mic, AudioSource::System],
        );
        assert!(frames[0] > 0, "no Mic frames arrived");
        assert!(frames[1] > 0, "no System frames arrived");
    }

    fn capture_for_a_second(mode: CaptureMode, sources: &[AudioSource]) -> Vec<usize> {
        use std::time::Instant;
        let mut c = WasapiLoopbackCapture::new(CaptureConfig::default(), mode);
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
            thread::sleep(Duration::from_millis(10));
        }
        c.stop().unwrap();
        counts
    }
}
