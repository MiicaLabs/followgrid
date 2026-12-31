//! Opening the app at login. macOS keeps the choice itself, where the user can change it too, so
//! nothing is stored here. This module opts out of the workspace `unsafe_code` lint because it
//! calls into ServiceManagement.
#![cfg_attr(target_os = "macos", allow(unsafe_code))]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginItem {
    Off,
    On,
    /// Asked for, but turned off by the user in the system settings.
    Blocked,
}

/// Maps `SMAppServiceStatus` (0 not registered, 1 enabled, 2 requires approval, 3 not found).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn from_status(raw: isize) -> LoginItem {
    match raw {
        1 => LoginItem::On,
        2 => LoginItem::Blocked,
        _ => LoginItem::Off,
    }
}

#[cfg(target_os = "macos")]
mod native {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::NSError;

    #[link(name = "ServiceManagement", kind = "framework")]
    unsafe extern "C" {}

    fn service() -> Option<Retained<AnyObject>> {
        let class = AnyClass::get(c"SMAppService")?;
        // SAFETY: `mainAppService` is a class property without preconditions that returns an object.
        unsafe { msg_send![class, mainAppService] }
    }

    pub(super) fn status() -> Option<isize> {
        let service = service()?;
        // SAFETY: `status` is an `NSInteger` property that only reads.
        Some(unsafe { msg_send![&service, status] })
    }

    pub(super) fn set(on: bool) -> Result<(), String> {
        let service = service().ok_or("opening at login needs macOS 13")?;
        // SAFETY: both methods take only an error out-pointer, which `msg_send!` provides, and
        // return whether they succeeded.
        let done: Result<(), Retained<NSError>> = unsafe {
            if on {
                msg_send![&service, registerAndReturnError: _]
            } else {
                msg_send![&service, unregisterAndReturnError: _]
            }
        };
        done.map_err(|error| error.localizedDescription().to_string())
    }
}

/// Whether the app opens at login; `None` where this is not supported.
#[must_use]
pub fn login_item() -> Option<LoginItem> {
    #[cfg(target_os = "macos")]
    return native::status().map(from_status);
    #[cfg(not(target_os = "macos"))]
    None
}

/// Asks the system to open the app at login, or to stop.
pub fn set_login_item(on: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return native::set(on);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = on;
        Err("not supported on this system".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_enabled_item_counts_as_on() {
        assert_eq!(from_status(0), LoginItem::Off);
        assert_eq!(from_status(1), LoginItem::On);
        assert_eq!(from_status(2), LoginItem::Blocked);
        assert_eq!(from_status(3), LoginItem::Off);
    }

    /// Reads only: registering would change the login items of whoever runs the tests.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_system_answers_for_a_program_that_never_asked() {
        assert_eq!(login_item(), Some(LoginItem::Off));
    }
}
