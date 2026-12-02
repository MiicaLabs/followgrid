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
use super::wasapi_rules::{GapTracker, check_mix_format, map_hresult, root_process};
use super::{AudioApp, CaptureConfig, CaptureError, CaptureMode};
use crate::ring::{RingConsumer, RingProducer};
use followgrid_domain::AudioSource;
use std::mem::ManuallyDrop;
use std::ptr;
use std::slice;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eCapture,
    eConsole, eRender,
};
use windows::Win32::Media::Audio::{
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDIOCLIENT_ACTIVATION_PARAMS,
    AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, ActivateAudioInterfaceAsync, AudioSessionStateActive,
    IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
    IActivateAudioInterfaceCompletionHandler_Impl, IAudioSessionControl2, IAudioSessionManager2,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
};
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{BLOB, IAgileObject, IAgileObject_Impl};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{
    CreateEventW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW, SetEvent, WaitForSingleObject,
};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Interface, PWSTR, implement};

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
        Self::with_app(config, mode, None)
    }

    /// A session whose system source carries only `app`'s sound (an executable name from
    /// [`list_apps`]); `None` records the whole system.
    #[must_use]
    pub fn with_app(config: CaptureConfig, mode: CaptureMode, app: Option<String>) -> Self {
        Self::with_os(config, mode, Box::new(Wasapi { app }))
    }
}

/// The real OS calls.
struct Wasapi {
    /// Executable name of the one app to record, or `None` for the whole system.
    app: Option<String>,
}

impl Os for Wasapi {
    fn open(
        &self,
        source: AudioSource,
        config: CaptureConfig,
    ) -> Result<Box<dyn Stream>, CaptureError> {
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let pump_stop = Arc::clone(&stop);
        // Only the system source follows the chosen app; the microphone is never filtered.
        let app = self.app.clone().filter(|_| source == AudioSource::System);
        let handle = thread::Builder::new()
            .name(format!("followgrid-wasapi-{source:?}"))
            .spawn(move || pump(source, app.as_deref(), &pump_stop, &ready_tx))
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
    /// Signalled by a process loopback client for every packet; held so it outlives the client.
    _event: Option<OwnedEvent>,
}

/// A Win32 event handle, closed on drop.
struct OwnedEvent(HANDLE);

impl Drop for OwnedEvent {
    fn drop(&mut self) {
        // SAFETY: the handle came from `CreateEventW` and is closed once, here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

type ReadyTx = mpsc::SyncSender<Result<Ready, CaptureError>>;

/// Pump thread body: sets up COM and the endpoint, reports the outcome, then copies
/// packets into the ring until told to stop or the device goes away.
fn pump(source: AudioSource, app: Option<&str>, stop: &AtomicBool, ready: &ReadyTx) {
    // SAFETY: balanced by the `CoUninitialize` below, on this same thread.
    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if hr.is_err() {
        let _ = ready.send(Err(map_hresult(hr.0, "CoInitializeEx", source)));
        return;
    }
    // Every COM object lives inside `run`, so they are all released before this call.
    run(source, app, stop, ready);
    // SAFETY: matches the successful `CoInitializeEx` above.
    unsafe { CoUninitialize() };
}

fn run(source: AudioSource, app: Option<&str>, stop: &AtomicBool, ready: &ReadyTx) {
    let endpoint = match open_endpoint(source, app) {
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

/// The chosen app's process loopback for the system source when `app` is set, else the
/// default endpoint for `source`.
fn open_endpoint(source: AudioSource, app: Option<&str>) -> Result<Endpoint, CaptureError> {
    match app {
        Some(exe) if source == AudioSource::System => open_process_endpoint(exe),
        _ => open_device_endpoint(source),
    }
}

/// Default endpoint for `source`, initialized for shared-mode capture.
fn open_device_endpoint(source: AudioSource) -> Result<Endpoint, CaptureError> {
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
        _event: None,
    })
}

/// The format a process loopback client is initialized with: it cannot report a mix format.
const LOOPBACK_RATE: u32 = 48_000;
const LOOPBACK_CHANNELS: u16 = 2;
/// How long to wait for Windows to finish activating a process loopback client.
const ACTIVATION_TIMEOUT_MS: u32 = 5_000;

/// Wakes the thread waiting for an audio interface activation. It is agile (callable from
/// any thread), as `ActivateAudioInterfaceAsync` requires.
#[implement(IActivateAudioInterfaceCompletionHandler, IAgileObject)]
struct ActivationDone {
    event: HANDLE,
}

impl IActivateAudioInterfaceCompletionHandler_Impl for ActivationDone_Impl {
    fn ActivateCompleted(
        &self,
        _operation: windows::core::Ref<'_, IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        // SAFETY: the waiting thread owns the event and keeps it open until it is done.
        unsafe { SetEvent(self.event) }
    }
}

impl IAgileObject_Impl for ActivationDone_Impl {}

/// The process loopback client for `pid` and its child processes, not yet initialized.
fn activate_process_loopback(pid: u32) -> Result<IAudioClient, CaptureError> {
    let fail = |call: &'static str| {
        move |err: windows::core::Error| map_hresult(err.code().0, call, AudioSource::System)
    };
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // The parameters travel as a blob inside a variant. The variant is never cleared, so
    // Windows never frees the blob, which points at `params` on this stack.
    let mut variant = ManuallyDrop::new(PROPVARIANT::default());
    // SAFETY: plain writes into a variant this function owns; `params` outlives the call.
    unsafe {
        let inner = &mut *variant.Anonymous.Anonymous;
        inner.vt = VT_BLOB;
        inner.Anonymous.blob = BLOB {
            cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
            pBlobData: ptr::from_mut(&mut params).cast(),
        };
    }
    // SAFETY: an unnamed auto-reset event; closed by the guard on every path.
    let event = unsafe { CreateEventW(None, false, false, None) }.map_err(fail("CreateEventW"))?;
    let _event = OwnedEvent(event);
    let handler: IActivateAudioInterfaceCompletionHandler = ActivationDone { event }.into();
    // SAFETY: the path constant, the interface id and the variant are valid for the call, and
    // the handler stays alive until the wait below ends.
    let operation = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(ptr::from_ref(&*variant)),
            &handler,
        )
    }
    .map_err(fail("ActivateAudioInterfaceAsync"))?;
    // SAFETY: the event is open.
    if unsafe { WaitForSingleObject(event, ACTIVATION_TIMEOUT_MS) } != WAIT_OBJECT_0 {
        return Err(CaptureError::Os {
            call: "ActivateAudioInterfaceAsync (timed out)",
            status: NO_STATUS,
        });
    }
    let mut result = windows::core::HRESULT(0);
    let mut activated: Option<windows::core::IUnknown> = None;
    // SAFETY: the operation completed, and both out pointers are valid.
    unsafe { operation.GetActivateResult(&mut result, &mut activated) }
        .map_err(fail("GetActivateResult"))?;
    result.ok().map_err(fail("process loopback activation"))?;
    activated
        .and_then(|unknown| unknown.cast::<IAudioClient>().ok())
        .ok_or(CaptureError::Os {
            call: "process loopback activation",
            status: NO_STATUS,
        })
}

/// `(pid, parent pid)` of every running process whose executable is named `exe`.
fn processes_named(exe: &str) -> Vec<(u32, u32)> {
    // SAFETY: a snapshot handle, closed below.
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = Vec::new();
    // SAFETY: the snapshot is open and `entry` is a valid, sized out structure.
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while more {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        if String::from_utf16_lossy(&entry.szExeFile[..len]).eq_ignore_ascii_case(exe) {
            found.push((entry.th32ProcessID, entry.th32ParentProcessID));
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    // SAFETY: the snapshot is open and closed once.
    let _ = unsafe { CloseHandle(snapshot) };
    found
}

/// The process loopback of the app whose executable is `exe`, initialized for event-driven
/// shared-mode capture of 48 kHz stereo float.
fn open_process_endpoint(exe: &str) -> Result<Endpoint, CaptureError> {
    let fail = |call: &'static str| {
        move |err: windows::core::Error| map_hresult(err.code().0, call, AudioSource::System)
    };
    let pid = root_process(&processes_named(exe)).ok_or(CaptureError::AppNotRunning)?;
    let client = activate_process_loopback(pid)?;
    let block = LOOPBACK_CHANNELS * 4;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
        nChannels: LOOPBACK_CHANNELS,
        nSamplesPerSec: LOOPBACK_RATE,
        nAvgBytesPerSec: LOOPBACK_RATE * u32::from(block),
        nBlockAlign: block,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    // SAFETY: the client is a live COM object and `format` is valid for the call.
    unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            0,
            0,
            &format,
            None,
        )
    }
    .map_err(fail("IAudioClient::Initialize (process loopback)"))?;
    // Event-driven mode wants an event; the pump still polls, so it is only held, not waited on.
    // SAFETY: an unnamed auto-reset event, owned by the endpoint from here on.
    let event = OwnedEvent(
        unsafe { CreateEventW(None, false, false, None) }.map_err(fail("CreateEventW"))?,
    );
    // SAFETY: the client is initialized and the event stays open as long as the endpoint.
    unsafe { client.SetEventHandle(event.0) }.map_err(fail("IAudioClient::SetEventHandle"))?;
    // SAFETY: the client is initialized, so the capture service is available.
    let capture: IAudioCaptureClient =
        unsafe { client.GetService() }.map_err(fail("IAudioClient::GetService"))?;
    Ok(Endpoint {
        client,
        capture,
        rate: LOOPBACK_RATE,
        channels: usize::from(LOOPBACK_CHANNELS),
        device: format!("process:{exe}"),
        _event: Some(event),
    })
}

/// The file name of a running process's executable.
fn exe_name(pid: u32) -> Option<String> {
    // SAFETY: a query-only handle, closed below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0_u16; 520];
    let mut len = buffer.len() as u32;
    // SAFETY: the buffer and its length are valid for the call, which updates `len`.
    let queried = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    };
    // SAFETY: the handle is open and closed once.
    let _ = unsafe { CloseHandle(process) };
    queried.ok()?;
    let path = String::from_utf16_lossy(buffer.get(..len as usize)?);
    path.rsplit('\\').next().map(str::to_owned)
}

/// Apps with an audio session that is playing sound now, by executable name.
fn playing_apps() -> Option<Vec<AudioApp>> {
    let device = default_endpoint(AudioSource::System).ok()?;
    // SAFETY: the device is a live COM object and `IAudioSessionManager2` is a valid
    // interface for it.
    let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }.ok()?;
    // SAFETY: the manager is a live COM object.
    let sessions = unsafe { manager.GetSessionEnumerator() }.ok()?;
    // SAFETY: as above.
    let count = unsafe { sessions.GetCount() }.ok()?;
    let mut apps: Vec<AudioApp> = Vec::new();
    for index in 0..count {
        // SAFETY: `index` is below the count the enumerator reported.
        let Ok(control) = (unsafe { sessions.GetSession(index) }) else {
            continue;
        };
        let Ok(control) = control.cast::<IAudioSessionControl2>() else {
            continue;
        };
        // SAFETY: the control is a live COM object.
        let (state, pid) = unsafe { (control.GetState(), control.GetProcessId()) };
        let (Ok(state), Ok(pid)) = (state, pid) else {
            continue;
        };
        if state != AudioSessionStateActive || pid == 0 {
            continue;
        }
        let Some(id) = exe_name(pid) else {
            continue;
        };
        if apps.iter().any(|app| app.id.eq_ignore_ascii_case(&id)) {
            continue;
        }
        let name = id.strip_suffix(".exe").unwrap_or(&id).to_owned();
        apps.push(AudioApp { id, name });
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    Some(apps)
}

/// Apps that are playing sound now, for the user to pick from.
pub fn list_apps() -> Vec<AudioApp> {
    // SAFETY: balanced below. A thread that already has COM in another mode makes this fail
    // with a mode error, and the calls below then run in the mode it has.
    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let apps = playing_apps().unwrap_or_default();
    if hr.is_ok() {
        // SAFETY: matches the successful `CoInitializeEx` above.
        unsafe { CoUninitialize() };
    }
    apps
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
