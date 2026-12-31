//! OS integration for Followgrid: secret storage, a TLS transport that trusts the
//! platform certificate store, power and network event fan-out, permission helpers,
//! data directory resolution and a single-instance lock.
//!
//! Native hooks that need FFI are not all implemented yet; the corresponding watchers
//! and checkers are typed stubs that report [`Unsupported`] instead of guessing.

mod error;
mod hub;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod native_permissions;

pub mod http;
pub mod lock;
pub mod login_item;
pub mod memory;
pub mod network;
pub mod paths;
pub mod permissions;
pub mod power;
pub mod secrets;

pub use error::Unsupported;
pub use http::{HttpConfig, SystemTlsTransport};
pub use lock::{InstanceLock, LockError};
pub use login_item::{LoginItem, login_item, set_login_item};
pub use memory::total_ram_bytes;
pub use network::{
    NetworkEvent, NetworkHub, NetworkObserver, NetworkWatcher, PlatformNetworkWatcher,
};
pub use paths::{AppPaths, PathsError, Platform, create_private_dir};
pub use permissions::{
    FixedPermissionChecker, PermissionChecker, PermissionKind, PermissionStatus,
    PlatformPermissionChecker, open_settings_url, settings_url,
};
pub use power::{PlatformPowerWatcher, PowerEvent, PowerHub, PowerObserver, PowerWatcher};
pub use secrets::{InMemorySecretStore, KeyringSecretStore, Secret, SecretError, SecretStore};

/// Keychain service name and bundle identifier. Changing it orphans stored secrets.
pub const KEYCHAIN_SERVICE: &str = "sh.followgrid.desktop";

/// Keychain account of the BYOK language-model API key. Changing it orphans the stored key.
pub const BYOK_LLM_KEY_ACCOUNT: &str = "byok.llm_api_key";
