use thiserror::Error;

/// A platform capability whose native hook is not implemented on this target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("{feature} is unsupported: {reason}")]
pub struct Unsupported {
    pub feature: &'static str,
    pub reason: &'static str,
}

impl Unsupported {
    pub(crate) const fn new(feature: &'static str, reason: &'static str) -> Self {
        Self { feature, reason }
    }
}

/// Human readable reason shared by every stub, selected at compile time.
pub(crate) const NATIVE_HOOK_PENDING: &str = if cfg!(target_os = "macos") {
    "native macOS hook not implemented yet"
} else if cfg!(target_os = "windows") {
    "native Windows hook not implemented yet"
} else {
    "no native hook for this platform"
};
