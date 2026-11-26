//! Secret storage backed by the OS credential store.
//!
//! Values are held in zeroizing buffers and their `Debug` output is redacted, so a
//! stray `{:?}` in a log line cannot leak them.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use followgrid_domain::DomainError;
use thiserror::Error;
use zeroize::Zeroizing;

use crate::KEYCHAIN_SERVICE;

/// A secret string, wiped from memory on drop.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(Zeroizing::new(value.into()))
    }

    /// Explicit access, to make every use of the plain text greppable.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SecretError {
    /// No credential store is reachable (locked, missing service, unsupported platform).
    #[error("secret store unavailable: {0}")]
    Unavailable(String),
    #[error("invalid secret key: {0}")]
    InvalidKey(String),
    #[error("stored secret is not valid UTF-8")]
    BadEncoding,
    #[error("secret store failure: {0}")]
    Backend(String),
}

impl From<SecretError> for DomainError {
    fn from(err: SecretError) -> Self {
        DomainError::Storage(err.to_string())
    }
}

/// Key/value secret storage. `get` returns `None` for a missing key and `delete`
/// is idempotent.
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<Secret>, SecretError>;
    fn set(&self, key: &str, value: &str) -> Result<(), SecretError>;
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}

fn validate_key(key: &str) -> Result<(), SecretError> {
    if key.trim().is_empty() {
        return Err(SecretError::InvalidKey("key must not be empty".to_owned()));
    }
    Ok(())
}

/// Keychain (macOS), Credential Manager (Windows) or Secret Service (Linux) store.
/// The account name is the key; the service is [`KEYCHAIN_SERVICE`].
///
/// keyring 4 default features (`v1`) enable the `keychain` store of
/// `apple-native-keyring-store`, which is the legacy macOS keychain, not the
/// Data Protection keychain (the `protected` feature). Items are stored and
/// access-controlled differently in the two, so switching later makes existing
/// secrets unreachable. Decide which store to use before the first signed
/// release.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyringSecretStore;

impl KeyringSecretStore {
    pub fn new() -> Self {
        Self
    }

    fn entry(key: &str) -> Result<keyring::Entry, SecretError> {
        validate_key(key)?;
        keyring::Entry::new(KEYCHAIN_SERVICE, key).map_err(map_keyring_error)
    }
}

/// Never forwards the error's payload: some variants carry the raw secret bytes.
fn map_keyring_error(err: keyring::Error) -> SecretError {
    use keyring::Error as E;
    match err {
        E::NoStorageAccess(_) | E::NoDefaultStore => {
            SecretError::Unavailable("credential store is not accessible".to_owned())
        }
        E::BadEncoding(_) => SecretError::BadEncoding,
        E::Invalid(attr, reason) => SecretError::InvalidKey(format!("{attr}: {reason}")),
        E::TooLong(attr, limit) => {
            SecretError::InvalidKey(format!("{attr} exceeds the limit of {limit}"))
        }
        E::PlatformFailure(platform) => SecretError::Backend(platform.to_string()),
        _ => SecretError::Backend("unexpected credential store error".to_owned()),
    }
}

impl SecretStore for KeyringSecretStore {
    fn get(&self, key: &str) -> Result<Option<Secret>, SecretError> {
        match Self::entry(key)?.get_password() {
            Ok(value) => Ok(Some(Secret::new(value))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(map_keyring_error(err)),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        Self::entry(key)?
            .set_password(value)
            .map_err(map_keyring_error)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        match Self::entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(map_keyring_error(err)),
        }
    }
}

/// Process-local store for tests and headless environments.
#[derive(Default)]
pub struct InMemorySecretStore {
    values: Mutex<HashMap<String, Secret>>,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Secret>> {
        self.values.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for InMemorySecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InMemorySecretStore")
            .field("entries", &self.lock().len())
            .finish()
    }
}

impl SecretStore for InMemorySecretStore {
    fn get(&self, key: &str) -> Result<Option<Secret>, SecretError> {
        validate_key(key)?;
        Ok(self.lock().get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        validate_key(key)?;
        self.lock().insert(key.to_owned(), Secret::new(value));
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        validate_key(key)?;
        self.lock().remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_roundtrip() {
        let store = InMemorySecretStore::new();
        assert_eq!(store.get("api").unwrap(), None);
        store.set("api", "s3cret").unwrap();
        assert_eq!(store.get("api").unwrap().unwrap().expose(), "s3cret");
        store.set("api", "rotated").unwrap();
        assert_eq!(store.get("api").unwrap().unwrap().expose(), "rotated");
        store.delete("api").unwrap();
        assert_eq!(store.get("api").unwrap(), None);
    }

    #[test]
    fn delete_is_idempotent() {
        let store = InMemorySecretStore::new();
        store.delete("missing").unwrap();
        store.delete("missing").unwrap();
    }

    #[test]
    fn empty_key_is_rejected() {
        let store = InMemorySecretStore::new();
        assert!(matches!(
            store.set(" ", "v"),
            Err(SecretError::InvalidKey(_))
        ));
        assert!(matches!(store.get(""), Err(SecretError::InvalidKey(_))));
        assert!(matches!(
            KeyringSecretStore::new().get(""),
            Err(SecretError::InvalidKey(_))
        ));
    }

    #[test]
    fn debug_never_prints_the_value() {
        let store = InMemorySecretStore::new();
        store.set("api", "hunter2").unwrap();
        let secret = store.get("api").unwrap().unwrap();
        assert!(!format!("{secret:?}").contains("hunter2"));
        assert!(!format!("{store:?}").contains("hunter2"));
        assert!(!format!("{:?}", Some(secret)).contains("hunter2"));
    }

    #[test]
    fn secret_error_maps_to_domain_storage_error() {
        let err: DomainError = SecretError::BadEncoding.into();
        assert!(matches!(err, DomainError::Storage(_)));
    }

    #[test]
    fn works_through_trait_object() {
        let store: Box<dyn SecretStore> = Box::new(InMemorySecretStore::new());
        store.set("k", "v").unwrap();
        assert_eq!(store.get("k").unwrap().unwrap().expose(), "v");
    }

    /// Needs an unlocked login keychain / credential manager; skipped on CI.
    #[test]
    #[ignore = "touches the real OS credential store"]
    fn real_keyring_roundtrip() {
        let store = KeyringSecretStore::new();
        let key = format!("test-roundtrip-{}", std::process::id());
        store.set(&key, "value-1").unwrap();
        assert_eq!(store.get(&key).unwrap().unwrap().expose(), "value-1");
        store.delete(&key).unwrap();
        assert_eq!(store.get(&key).unwrap(), None);
    }
}
