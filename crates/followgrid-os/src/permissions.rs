//! OS permission status and deep links to the matching system settings pane.
//!
//! The native queries (macOS TCC, Windows capability access) are not implemented
//! yet; the platform checker is a stub. Deep links are plain strings the UI can
//! hand to the system opener.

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

/// Checker for the current target. It cannot query the OS yet: macOS and Windows
/// report `NotDetermined` so the UI still walks the user to the settings pane,
/// other targets report `Unsupported`.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlatformPermissionChecker;

impl PermissionChecker for PlatformPermissionChecker {
    fn status(&self, _kind: PermissionKind) -> PermissionStatus {
        if cfg!(any(target_os = "macos", target_os = "windows")) {
            PermissionStatus::NotDetermined
        } else {
            PermissionStatus::Unsupported
        }
    }

    // Real prompts need AVFoundation / TCC on macOS and capability APIs on Windows.
    fn request(&self, _kind: PermissionKind) -> Result<PermissionStatus, Unsupported> {
        Err(Unsupported::new("permission prompts", NATIVE_HOOK_PENDING))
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
    fn platform_stub_never_claims_a_grant() {
        let checker = PlatformPermissionChecker;
        assert!(matches!(
            checker.status(PermissionKind::Microphone),
            PermissionStatus::NotDetermined | PermissionStatus::Unsupported
        ));
        assert!(checker.request(PermissionKind::Microphone).is_err());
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
