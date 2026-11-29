//! Native microphone permission queries. This module opts out of the workspace
//! `unsafe_code` lint because it calls into AVFoundation and the Windows registry;
//! the answers are mapped to a [`PermissionStatus`] by safe functions in `permissions`.
#![allow(unsafe_code)]

use crate::permissions::PermissionStatus;

#[cfg(target_os = "macos")]
pub(crate) fn microphone() -> PermissionStatus {
    use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeAudio};

    // SAFETY: `AVMediaTypeAudio` is a constant exported by AVFoundation, valid for the process lifetime.
    let Some(media) = (unsafe { AVMediaTypeAudio }) else {
        return PermissionStatus::NotDetermined;
    };
    // SAFETY: a class method that only reads the authorization state and has no preconditions.
    let raw = unsafe { AVCaptureDevice::authorizationStatusForMediaType(media) };
    crate::permissions::from_av_status(raw.0 as i64)
}

/// Reads the global "microphone access" switch. Per-app overrides under `NonPackaged` are not
/// consulted, so an app denied individually still reads as granted here; the audio test catches it.
#[cfg(target_os = "windows")]
pub(crate) fn microphone() -> PermissionStatus {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::w;

    let mut buf = [0u16; 16];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` is valid for `bytes` bytes and both outlive the call.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(
                r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone"
            ),
            w!("Value"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status.is_err() {
        return PermissionStatus::NotDetermined;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    crate::permissions::from_consent_value(&String::from_utf16_lossy(&buf[..len]))
}
