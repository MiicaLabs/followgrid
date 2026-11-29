//! OS permission status and deep links to the matching system settings pane.
//!
//! The microphone is queried natively (AVFoundation, Windows consent store). macOS
//! has no public query for system audio recording, so that status is never claimed.
//! Deep links are plain strings the UI can hand to the system opener.

use std::collections::HashMap;

use crate::error::{NATIVE_HOOK_PENDING, Unsupported};
use crate::paths::Platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PermissionKind {
    Microphone,
    /// Capturing the audio played by other applications.
    SystemAudio,
    ScreenRecording,
    Notifications,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionStatus {
    Granted,
    Denied,
    NotDetermined,
    /// The permission does not exist, or cannot be queried, on this platform.
    Unsupported,
}

pub trait PermissionChecker: Send + Sync {
    fn status(&self, kind: PermissionKind) -> PermissionStatus;
    /// Triggers the OS consent prompt where one exists.
    fn request(&self, kind: PermissionKind) -> Result<PermissionStatus, Unsupported>;
}

/// Checker for the current target. The microphone is read from the OS. System audio is
/// `Granted` on Windows (loopback needs no consent) and `NotDetermined` on macOS, which
/// has no public query for it. Other permissions report `NotDetermined` on macOS and
/// Windows, `Unsupported` elsewhere.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlatformPermissionChecker;

impl PermissionChecker for PlatformPermissionChecker {
    fn status(&self, kind: PermissionKind) -> PermissionStatus {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            match kind {
                PermissionKind::Microphone => crate::native_permissions::microphone(),
                PermissionKind::SystemAudio if cfg!(target_os = "windows") => {
                    PermissionStatus::Granted
                }
                _ => PermissionStatus::NotDetermined,
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = kind;
            PermissionStatus::Unsupported
        }
    }

    // Starting the audio test triggers the OS consent prompt, so no explicit request exists yet.
    fn request(&self, _kind: PermissionKind) -> Result<PermissionStatus, Unsupported> {
        Err(Unsupported::new("permission prompts", NATIVE_HOOK_PENDING))
    }
}

/// Maps `AVAuthorizationStatus` (0 not determined, 1 restricted, 2 denied, 3 authorized).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn from_av_status(raw: i64) -> PermissionStatus {
    match raw {
        1 | 2 => PermissionStatus::Denied,
        3 => PermissionStatus::Granted,
        _ => PermissionStatus::NotDetermined,
    }
}

/// Maps the Windows consent store `Value` string.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn from_consent_value(value: &str) -> PermissionStatus {
    match value {
        "Allow" => PermissionStatus::Granted,
        "Deny" => PermissionStatus::Denied,
        _ => PermissionStatus::NotDetermined,
    }
}

/// Fixed answers, for tests of code that reacts to permission state.
#[derive(Debug, Default, Clone)]
pub struct FixedPermissionChecker {
    statuses: HashMap<PermissionKind, PermissionStatus>,
}

impl FixedPermissionChecker {
    pub fn with(mut self, kind: PermissionKind, status: PermissionStatus) -> Self {
        self.statuses.insert(kind, status);
        self
    }
}

impl PermissionChecker for FixedPermissionChecker {
    fn status(&self, kind: PermissionKind) -> PermissionStatus {
        self.statuses
            .get(&kind)
            .copied()
            .unwrap_or(PermissionStatus::NotDetermined)
    }

    fn request(&self, kind: PermissionKind) -> Result<PermissionStatus, Unsupported> {
        Ok(self.status(kind))
    }
}

/// Opens `url` (a settings deep link) with the system opener. Only call it with a URL from
/// [`settings_url`].
pub fn open_settings_url(url: &str) -> std::io::Result<()> {
    use std::process::Command;
    if cfg!(target_os = "macos") {
        let status = Command::new("open").arg(url).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(format!("open exited with {status}")))
        }
    } else if cfg!(target_os = "windows") {
        // explorer.exe reports exit code 1 even when it opened the pane, so only a spawn failure counts.
        Command::new("explorer.exe").arg(url).spawn().map(|_| ())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "no system settings on this platform",
        ))
    }
}

/// URL that opens the settings pane for `kind`, or `None` when the platform has
/// no such pane.
pub fn settings_url(platform: Platform, kind: PermissionKind) -> Option<&'static str> {
    match (platform, kind) {
        (Platform::MacOs, PermissionKind::Microphone) => {
            Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
        }
        (Platform::MacOs, PermissionKind::SystemAudio) => {
            Some("x-apple.systempreferences:com.apple.preference.security?Privacy_AudioCapture")
        }
        (Platform::MacOs, PermissionKind::ScreenRecording) => {
            Some("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
        }
        (Platform::MacOs, PermissionKind::Notifications) => {
            Some("x-apple.systempreferences:com.apple.preference.notifications")
        }
        (Platform::Windows, PermissionKind::Microphone) => Some("ms-settings:privacy-microphone"),
        // Loopback capture needs no consent on Windows; the sound pane is the useful landing spot.
        (Platform::Windows, PermissionKind::SystemAudio) => Some("ms-settings:sound"),
        (Platform::Windows, PermissionKind::Notifications) => Some("ms-settings:notifications"),
        (Platform::Windows, PermissionKind::ScreenRecording) | (Platform::Linux, _) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_links_match_platform_schemes() {
        assert_eq!(
            settings_url(Platform::MacOs, PermissionKind::Microphone),
            Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
        );
        assert_eq!(
            settings_url(Platform::Windows, PermissionKind::Microphone),
            Some("ms-settings:privacy-microphone")
        );
        assert_eq!(
            settings_url(Platform::Linux, PermissionKind::Microphone),
            None
        );
        assert_eq!(
            settings_url(Platform::Windows, PermissionKind::ScreenRecording),
            None
        );
    }

    #[test]
    fn every_macos_link_uses_the_system_preferences_scheme() {
        for kind in [
            PermissionKind::Microphone,
            PermissionKind::SystemAudio,
            PermissionKind::ScreenRecording,
            PermissionKind::Notifications,
        ] {
            let url = settings_url(Platform::MacOs, kind).unwrap();
            assert!(url.starts_with("x-apple.systempreferences:"), "{url}");
        }
    }

    #[test]
    fn av_status_maps_every_case() {
        assert_eq!(from_av_status(0), PermissionStatus::NotDetermined);
        assert_eq!(from_av_status(1), PermissionStatus::Denied);
        assert_eq!(from_av_status(2), PermissionStatus::Denied);
        assert_eq!(from_av_status(3), PermissionStatus::Granted);
        assert_eq!(from_av_status(42), PermissionStatus::NotDetermined);
    }

    #[test]
    fn consent_value_maps_every_case() {
        assert_eq!(from_consent_value("Allow"), PermissionStatus::Granted);
        assert_eq!(from_consent_value("Deny"), PermissionStatus::Denied);
        assert_eq!(from_consent_value(""), PermissionStatus::NotDetermined);
        assert_eq!(from_consent_value("allow"), PermissionStatus::NotDetermined);
    }

    #[test]
    fn macos_never_claims_system_audio() {
        if cfg!(target_os = "macos") {
            assert_eq!(
                PlatformPermissionChecker.status(PermissionKind::SystemAudio),
                PermissionStatus::NotDetermined
            );
        }
        assert!(
            PlatformPermissionChecker
                .request(PermissionKind::Microphone)
                .is_err()
        );
    }

    #[test]
    fn fixed_checker_returns_configured_status() {
        let checker = FixedPermissionChecker::default()
            .with(PermissionKind::Microphone, PermissionStatus::Denied);
        assert_eq!(
            checker.status(PermissionKind::Microphone),
            PermissionStatus::Denied
        );
        assert_eq!(
            checker.status(PermissionKind::SystemAudio),
            PermissionStatus::NotDetermined
        );
    }
}
