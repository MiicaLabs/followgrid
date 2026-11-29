//! AI profile and BYOK key commands.

use crate::testutil::{Harness, harness};
use crate::{CommandReply, DaemonError};
use followgrid_os::{BYOK_LLM_KEY_ACCOUNT, InMemorySecretStore, Secret, SecretError, SecretStore};
use followgrid_protocol::{AiSettingsDto, ApiKey, Command};
use std::sync::Arc;

const KEY: &str = "sk-secret-123";

/// A credential store that cannot be reached (locked keychain, missing service).
struct UnavailableStore;

impl SecretStore for UnavailableStore {
    fn get(&self, _: &str) -> Result<Option<Secret>, SecretError> {
        Err(SecretError::Unavailable("locked".to_owned()))
    }

    fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable("locked".to_owned()))
    }

    fn delete(&self, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable("locked".to_owned()))
    }
}

fn with_store() -> (Harness, Arc<InMemorySecretStore>) {
    let store = Arc::new(InMemorySecretStore::new());
    let shared = Arc::clone(&store);
    (harness(false, move |a| a.secrets = shared), store)
}

fn settings(h: &Harness, command: Command) -> Result<AiSettingsDto, DaemonError> {
    match h.handle.dispatch(command)? {
        CommandReply::AiSettings(dto) => Ok(dto),
        other => panic!("unexpected reply: {other:?}"),
    }
}

fn byok(url: &str, model: &str) -> Command {
    Command::AiSettingsSet {
        profile: "byok".into(),
        base_url: Some(url.into()),
        model: Some(model.into()),
    }
}

fn set_key(value: &str) -> Command {
    Command::AiKeySet {
        api_key: ApiKey::new(value),
    }
}

#[test]
fn defaults_to_local_with_no_key() {
    let (h, _) = with_store();
    let dto = settings(&h, Command::AiSettingsGet).unwrap();
    assert_eq!(dto.profile, "local");
    assert_eq!(
        (dto.base_url, dto.model, dto.key_stored),
        (None, None, false)
    );
}

#[test]
fn key_is_stored_trimmed_reported_and_cleared() {
    let (h, store) = with_store();
    assert!(
        settings(&h, set_key(&format!("  {KEY}\n")))
            .unwrap()
            .key_stored
    );
    assert_eq!(
        store.get(BYOK_LLM_KEY_ACCOUNT).unwrap().unwrap().expose(),
        KEY
    );
    assert!(settings(&h, Command::AiSettingsGet).unwrap().key_stored);

    assert!(!settings(&h, Command::AiKeyClear).unwrap().key_stored);
    assert_eq!(store.get(BYOK_LLM_KEY_ACCOUNT).unwrap(), None);
    // Clearing again is a no-op, not an error.
    assert!(!settings(&h, Command::AiKeyClear).unwrap().key_stored);
}

#[test]
fn byok_without_a_key_is_allowed() {
    let (h, _) = with_store();
    let dto = settings(&h, byok("https://api.example.com/v1/", " gpt-x ")).unwrap();
    assert_eq!(dto.profile, "byok");
    assert_eq!(dto.base_url.as_deref(), Some("https://api.example.com/v1"));
    assert_eq!(dto.model.as_deref(), Some("gpt-x"));
    assert!(!dto.key_stored);
    assert_eq!(settings(&h, Command::AiSettingsGet).unwrap(), dto);
}

#[test]
fn local_keeps_the_stored_endpoint() {
    let (h, _) = with_store();
    settings(&h, byok("https://api.example.com/v1", "gpt-x")).unwrap();
    let dto = settings(
        &h,
        Command::AiSettingsSet {
            profile: "local".into(),
            base_url: Some("not a url".into()),
            model: None,
        },
    )
    .unwrap();
    assert_eq!(dto.profile, "local");
    assert_eq!(dto.base_url.as_deref(), Some("https://api.example.com/v1"));
    assert_eq!(dto.model.as_deref(), Some("gpt-x"));
}

#[test]
fn invalid_settings_are_rejected_and_nothing_is_persisted() {
    let (h, _) = with_store();
    for command in [
        byok("http://api.example.com/v1", "gpt-x"),
        byok("https://user:hunter2@api.example.com/v1", "gpt-x"),
        byok("https://api.example.com/v1", "  "),
        Command::AiSettingsSet {
            profile: "byok".into(),
            base_url: None,
            model: Some("gpt-x".into()),
        },
        Command::AiSettingsSet {
            profile: "cloud".into(),
            base_url: None,
            model: None,
        },
    ] {
        let err = settings(&h, command).unwrap_err().to_string();
        assert!(!err.contains("hunter2"), "{err}");
    }
    let dto = settings(&h, Command::AiSettingsGet).unwrap();
    assert_eq!(dto.profile, "local");
    assert_eq!((dto.base_url, dto.model), (None, None));
}

#[test]
fn empty_or_oversized_keys_are_rejected() {
    let (h, store) = with_store();
    for bad in ["", "   \n", &"k".repeat(4097)] {
        assert!(settings(&h, set_key(bad)).is_err());
    }
    assert_eq!(store.get(BYOK_LLM_KEY_ACCOUNT).unwrap(), None);
}

#[test]
fn an_unreachable_keychain_is_an_error_not_a_missing_key() {
    let h = harness(false, |a| a.secrets = Arc::new(UnavailableStore));
    for command in [Command::AiSettingsGet, set_key(KEY), Command::AiKeyClear] {
        let err = settings(&h, command).unwrap_err().to_string();
        assert!(err.contains("unavailable"), "{err}");
        assert!(!err.contains(KEY), "{err}");
    }
}

#[test]
fn replies_and_errors_never_carry_the_key() {
    let (h, _) = with_store();
    let set = settings(&h, set_key(KEY)).unwrap();
    let get = settings(&h, Command::AiSettingsGet).unwrap();
    assert!(!format!("{set:?}{get:?}").contains(KEY));
    assert!(
        !serde_json::to_string(&CommandReply::AiSettings(get))
            .unwrap()
            .contains(KEY)
    );
    let err = settings(&h, set_key(&"k".repeat(4097))).unwrap_err();
    assert!(!err.to_string().contains("kkkk"));
}
