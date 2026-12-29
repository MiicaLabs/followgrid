//! AI profile and BYOK key commands.

use crate::llm::{PRESET_URLS, key_account, stt_key_account};
use crate::testutil::{Harness, harness};
use crate::{CommandReply, DaemonError};
use followgrid_domain::SummaryEngine;
use followgrid_os::{BYOK_LLM_KEY_ACCOUNT, InMemorySecretStore, Secret, SecretError, SecretStore};
use followgrid_protocol::{AiSettingsDto, ApiKey, Command};
use followgrid_store::AiSettings;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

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

/// A credential store that reads but cannot write (a keychain that refuses the new entry).
struct NoWrites(InMemorySecretStore);

impl SecretStore for NoWrites {
    fn get(&self, key: &str) -> Result<Option<Secret>, SecretError> {
        self.0.get(key)
    }

    fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable("locked".to_owned()))
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.0.delete(key)
    }
}

/// A credential store whose first delete fails (the move wrote the new entry, then lost the old).
struct FailsDeleteOnce(InMemorySecretStore, AtomicBool);

impl SecretStore for FailsDeleteOnce {
    fn get(&self, key: &str) -> Result<Option<Secret>, SecretError> {
        self.0.get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.0.set(key, value)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        if self.1.swap(false, Ordering::SeqCst) {
            return Err(SecretError::Unavailable("locked".to_owned()));
        }
        self.0.delete(key)
    }
}

/// A credential store that counts the calls that reach it, to show when the keychain is asked.
#[derive(Default)]
struct Counting {
    inner: InMemorySecretStore,
    reads: AtomicUsize,
}

impl Counting {
    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl SecretStore for Counting {
    fn get(&self, key: &str) -> Result<Option<Secret>, SecretError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.inner.get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.inner.set(key, value)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.inner.delete(key)
    }
}

/// A credential store whose first read fails, like a keychain prompt that was refused.
struct FailsGetOnce(InMemorySecretStore, AtomicBool);

impl SecretStore for FailsGetOnce {
    fn get(&self, key: &str) -> Result<Option<Secret>, SecretError> {
        if self.1.swap(false, Ordering::SeqCst) {
            return Err(SecretError::Unavailable("locked".to_owned()));
        }
        self.0.get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.0.set(key, value)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.0.delete(key)
    }
}

/// A credential store whose second read fails, like a refused prompt after the first one.
struct FailsSecondGet(InMemorySecretStore, AtomicUsize);

impl SecretStore for FailsSecondGet {
    fn get(&self, key: &str) -> Result<Option<Secret>, SecretError> {
        if self.1.fetch_add(1, Ordering::SeqCst) == 1 {
            return Err(SecretError::Unavailable("locked".to_owned()));
        }
        self.0.get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), SecretError> {
        self.0.set(key, value)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.0.delete(key)
    }
}

/// Saves a BYOK endpoint the way an older build did, without settling any old key.
fn save_endpoint(h: &Harness, url: &str) {
    h.handle
        .shared
        .store
        .set_ai_settings(AiSettings {
            summary: SummaryEngine::Cloud,
            base_url: Some(url.into()),
            model: Some("model-a".into()),
            ..AiSettings::default()
        })
        .unwrap();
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

/// Summarizes with this endpoint and transcribes on this machine.
fn byok(url: &str, model: &str) -> Command {
    endpoint("local", url, model, None)
}

fn endpoint(speech: &str, url: &str, model: &str, stt_model: Option<&str>) -> Command {
    Command::AiSettingsSet {
        speech_engine: speech.into(),
        summary_engine: "cloud".into(),
        summary_language: "auto".into(),
        base_url: Some(url.into()),
        model: Some(model.into()),
        stt_base_url: stt_model.map(|_| url.into()),
        stt_model: stt_model.map(Into::into),
    }
}

/// Picks the transcription provider and leaves the summary's as it is.
fn transcription(url: &str, stt_model: &str) -> Command {
    Command::AiSettingsSet {
        speech_engine: "cloud".into(),
        summary_engine: "cloud".into(),
        summary_language: "auto".into(),
        base_url: None,
        model: None,
        stt_base_url: Some(url.into()),
        stt_model: Some(stt_model.into()),
    }
}

/// Changes the engines and keeps the stored endpoint.
fn engines(speech: &str, summary: &str) -> Command {
    Command::AiSettingsSet {
        speech_engine: speech.into(),
        summary_engine: summary.into(),
        summary_language: "auto".into(),
        base_url: None,
        model: None,
        stt_base_url: None,
        stt_model: None,
    }
}

fn set_key(value: &str) -> Command {
    Command::AiKeySet {
        api_key: ApiKey::new(value),
        transcription: false,
    }
}

fn set_stt_key(value: &str) -> Command {
    Command::AiKeySet {
        api_key: ApiKey::new(value),
        transcription: true,
    }
}

#[test]
fn defaults_to_local_with_no_key() {
    let (h, _) = with_store();
    let dto = settings(&h, Command::AiSettingsGet).unwrap();
    assert_eq!(
        (
            dto.speech_engine.as_str(),
            dto.summary_engine.as_str(),
            dto.summary_language.as_str(),
            dto.local_strict
        ),
        ("local", "off", "auto", false)
    );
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
        store.get(&key_account(None)).unwrap().unwrap().expose(),
        KEY
    );
    assert!(settings(&h, Command::AiSettingsGet).unwrap().key_stored);

    assert!(
        !settings(
            &h,
            Command::AiKeyClear {
                transcription: false,
            }
        )
        .unwrap()
        .key_stored
    );
    assert_eq!(store.get(&key_account(None)).unwrap(), None);
    // Clearing again is a no-op, not an error.
    assert!(
        !settings(
            &h,
            Command::AiKeyClear {
                transcription: false,
            }
        )
        .unwrap()
        .key_stored
    );
}

const GOOGLE: &str = "https://generativelanguage.googleapis.com/v1beta/openai";
const CLAUDE: &str = "https://api.anthropic.com/v1";

#[test]
fn each_preset_keeps_its_own_key() {
    let (h, store) = with_store();
    settings(&h, byok(GOOGLE, "gemini-a")).unwrap();
    assert!(settings(&h, set_key("google-key")).unwrap().key_stored);

    // Another provider sees no key, and saving one there leaves the first untouched.
    assert!(!settings(&h, byok(CLAUDE, "claude-a")).unwrap().key_stored);
    assert!(settings(&h, set_key("claude-key")).unwrap().key_stored);
    assert!(
        !settings(
            &h,
            Command::AiKeyClear {
                transcription: false,
            }
        )
        .unwrap()
        .key_stored
    );

    assert!(settings(&h, byok(GOOGLE, "gemini-a")).unwrap().key_stored);
    let key = |url| store.get(&key_account(Some(url))).unwrap();
    assert_eq!(key(GOOGLE).unwrap().expose(), "google-key");
    assert_eq!(key(CLAUDE), None);
}

#[test]
fn a_key_saved_before_presets_stays_with_its_provider() {
    let (h, store) = with_store();
    save_endpoint(&h, GOOGLE);
    store.set(BYOK_LLM_KEY_ACCOUNT, "old-key").unwrap();

    // Saving the settings settles the old key under the saved endpoint.
    assert!(settings(&h, byok(GOOGLE, "gemini-a")).unwrap().key_stored);
    assert!(settings(&h, Command::AiSettingsGet).unwrap().key_stored);
    assert_eq!(store.get(BYOK_LLM_KEY_ACCOUNT).unwrap(), None);
    assert_eq!(
        store
            .get(&key_account(Some(GOOGLE)))
            .unwrap()
            .unwrap()
            .expose(),
        "old-key"
    );
    assert!(!settings(&h, byok(CLAUDE, "claude-a")).unwrap().key_stored);
}

#[test]
fn an_old_key_of_a_custom_endpoint_is_not_adopted_by_a_preset() {
    let (h, store) = with_store();
    save_endpoint(&h, "https://llm.example.test/v1");
    store.set(BYOK_LLM_KEY_ACCOUNT, "old-key").unwrap();

    // The change of endpoint settles the old key under the custom account first.
    assert!(!settings(&h, byok(GOOGLE, "gemini-a")).unwrap().key_stored);
    assert_eq!(store.get(&key_account(Some(GOOGLE))).unwrap(), None);
    assert!(
        settings(&h, byok("https://llm.example.test/v1", "m"))
            .unwrap()
            .key_stored
    );
}

#[test]
fn storing_a_key_settles_an_old_key_first() {
    let (h, store) = with_store();
    save_endpoint(&h, GOOGLE);
    let account = key_account(Some(GOOGLE));

    store.set(BYOK_LLM_KEY_ACCOUNT, "old-key").unwrap();
    assert!(settings(&h, set_key("new-key")).unwrap().key_stored);
    assert_eq!(store.get(&account).unwrap().unwrap().expose(), "new-key");
    assert_eq!(store.get(BYOK_LLM_KEY_ACCOUNT).unwrap(), None);
}

#[test]
fn clearing_a_key_settles_an_old_key_first() {
    // A clear with an old key left behind must not leave it for the next provider to adopt.
    let (h, store) = with_store();
    save_endpoint(&h, GOOGLE);
    store.set(BYOK_LLM_KEY_ACCOUNT, "stale-key").unwrap();
    assert!(
        !settings(
            &h,
            Command::AiKeyClear {
                transcription: false,
            }
        )
        .unwrap()
        .key_stored
    );
    assert_eq!(store.get(&key_account(Some(GOOGLE))).unwrap(), None);
    assert_eq!(store.get(BYOK_LLM_KEY_ACCOUNT).unwrap(), None);
}

#[test]
fn an_old_key_left_beside_a_stored_one_is_dropped_not_adopted() {
    let (h, store) = with_store();
    save_endpoint(&h, GOOGLE);
    store.set(&key_account(Some(GOOGLE)), "google-key").unwrap();
    store.set(BYOK_LLM_KEY_ACCOUNT, "stale-key").unwrap();

    assert!(settings(&h, byok(GOOGLE, "gemini-a")).unwrap().key_stored);
    assert_eq!(store.get(BYOK_LLM_KEY_ACCOUNT).unwrap(), None);
    assert!(!settings(&h, byok(CLAUDE, "claude-a")).unwrap().key_stored);
    assert_eq!(store.get(&key_account(Some(CLAUDE))).unwrap(), None);
}

#[test]
fn opening_and_saving_the_settings_and_the_key_replies_never_read_the_keychain() {
    let store = Arc::new(Counting::default());
    let shared = Arc::clone(&store);
    let h = harness(false, move |a| a.secrets = shared);
    // The first save settles an old key once; nothing after it asks the keychain.
    settings(&h, byok(GOOGLE, "gemini-a")).unwrap();
    let before = store.reads();

    assert!(!settings(&h, Command::AiSettingsGet).unwrap().key_stored);
    assert!(settings(&h, set_key("google-key")).unwrap().key_stored);
    assert!(settings(&h, Command::AiSettingsGet).unwrap().key_stored);
    assert!(settings(&h, byok(GOOGLE, "gemini-b")).unwrap().key_stored);
    assert!(
        !settings(
            &h,
            Command::AiKeyClear {
                transcription: false,
            }
        )
        .unwrap()
        .key_stored
    );
    assert!(!settings(&h, Command::AiSettingsGet).unwrap().key_stored);
    assert_eq!(store.reads(), before);
}

#[test]
fn the_preset_table_matches_the_desktop_presets() {
    let panel = include_str!("../../../apps/desktop/src/main/providers.ts");
    for (id, url) in PRESET_URLS {
        // The first `url:` after a preset's `id:` is that preset's own.
        let from = panel
            .find(&format!("id: \"{id}\""))
            .unwrap_or_else(|| panic!("{id} is not in the panel"));
        let rest = &panel[from..];
        let own = rest.find("url: \"").unwrap();
        assert!(
            rest[own..].starts_with(&format!("url: \"{url}\"")),
            "{id} has another URL in the panel"
        );
    }
    assert_eq!(panel.matches("url: \"https://").count(), PRESET_URLS.len());
}

#[test]
fn local_strict_is_switched_by_its_command_and_applies_at_once() {
    let (h, _) = with_store();
    let strict = |on| {
        settings(&h, Command::LocalStrictSet { on })
            .unwrap()
            .local_strict
    };
    assert!(strict(true));
    assert!(h.handle.local_strict());
    assert!(settings(&h, Command::AiSettingsGet).unwrap().local_strict);
    // Saving the engines leaves it as it is.
    settings(&h, engines("local", "off")).unwrap();
    assert!(h.handle.local_strict());
    assert!(!strict(false));
    assert!(!h.handle.local_strict());
}

#[test]
fn byok_without_a_key_is_allowed() {
    let (h, _) = with_store();
    let dto = settings(&h, byok("https://api.example.com/v1/", " gpt-x ")).unwrap();
    assert_eq!(dto.summary_engine, "cloud");
    assert_eq!(dto.base_url.as_deref(), Some("https://api.example.com/v1"));
    assert_eq!(dto.model.as_deref(), Some("gpt-x"));
    assert!(!dto.key_stored);
    assert_eq!(settings(&h, Command::AiSettingsGet).unwrap(), dto);
}

#[test]
fn turning_the_summary_off_keeps_the_stored_endpoint() {
    let (h, _) = with_store();
    settings(&h, byok("https://api.example.com/v1", "gpt-x")).unwrap();
    let dto = settings(&h, engines("local", "off")).unwrap();
    assert_eq!(dto.summary_engine, "off");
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
        // A cloud summary needs an endpoint, and a transcription one is checked like it.
        engines("local", "cloud"),
        transcription("http://api.example.com/v1", "whisper-1"),
        transcription("https://api.example.com/v1", "  "),
        engines("elsewhere", "off"),
        engines("local", "local"),
    ] {
        let err = settings(&h, command).unwrap_err().to_string();
        assert!(!err.contains("hunter2"), "{err}");
    }
    let dto = settings(&h, Command::AiSettingsGet).unwrap();
    assert_eq!(dto.summary_engine, "off");
    assert_eq!((dto.base_url, dto.model), (None, None));
}

#[test]
fn empty_or_oversized_keys_are_rejected() {
    let (h, store) = with_store();
    for bad in ["", "   \n", &"k".repeat(4097)] {
        assert!(settings(&h, set_key(bad)).is_err());
    }
    assert_eq!(store.get(&key_account(None)).unwrap(), None);
}

#[test]
fn an_unreachable_keychain_is_an_error_not_a_missing_key() {
    let h = harness(false, |a| a.secrets = Arc::new(UnavailableStore));
    // Opening the panel does not look for the key, so it works whatever the keychain does.
    assert!(!settings(&h, Command::AiSettingsGet).unwrap().key_stored);
    for command in [
        set_key(KEY),
        Command::AiKeyClear {
            transcription: false,
        },
    ] {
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

mod llm {
    use super::*;
    use followgrid_domain::{DomainError, HttpResponse, NetworkTransport, Result};
    use std::sync::Mutex;

    const REPLY: &str = r#"{"choices":[{"message":{"content":"summary"}}]}"#;

    /// URL, headers and body of one request.
    type Request = (String, Vec<(String, String)>, String);

    #[derive(Default)]
    struct Recorder(Mutex<Vec<Request>>);

    impl Recorder {
        fn urls(&self) -> Vec<String> {
            self.0.lock().unwrap().iter().map(|r| r.0.clone()).collect()
        }
    }

    impl NetworkTransport for Recorder {
        fn post_json(
            &self,
            url: &str,
            headers: &[(String, String)],
            body: &str,
        ) -> Result<HttpResponse> {
            self.0
                .lock()
                .unwrap()
                .push((url.into(), headers.to_vec(), body.into()));
            Ok(HttpResponse {
                status: 200,
                body: REPLY.into(),
            })
        }

        fn get(&self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse> {
            self.0
                .lock()
                .unwrap()
                .push((url.into(), headers.to_vec(), String::new()));
            Ok(HttpResponse {
                status: 200,
                body: r#"{"data":[{"id":"model-b"},{"id":"model-a"}]}"#.into(),
            })
        }
    }

    fn models(h: &Harness) -> std::result::Result<Vec<String>, DaemonError> {
        match h.handle.dispatch(Command::AiModelsList {
            transcription: false,
        })? {
            CommandReply::AiModels(ids) => Ok(ids),
            other => panic!("unexpected reply: {other:?}"),
        }
    }

    #[test]
    fn models_are_listed_from_the_saved_endpoint_only() {
        let (h, recorder) = llm_harness(false);
        assert!(models(&h).is_err());
        assert!(recorder.urls().is_empty());

        settings(&h, byok("https://api.example.test/v1", "model-a")).unwrap();
        settings(&h, set_key(KEY)).unwrap();
        assert_eq!(models(&h).unwrap(), ["model-a", "model-b"]);
        let seen = recorder.0.lock().unwrap();
        assert_eq!(seen[0].0, "https://api.example.test/v1/models");
        assert!(seen[0].1.iter().any(|(_, v)| v == &format!("Bearer {KEY}")));
    }

    #[test]
    fn local_strict_refuses_the_model_list() {
        let (h, recorder) = configured(true);
        assert!(models(&h).is_err());
        assert!(recorder.urls().is_empty());
    }

    fn llm_harness(strict: bool) -> (Harness, Arc<Recorder>) {
        let recorder = Arc::new(Recorder::default());
        let (transport, secrets) = (Arc::clone(&recorder), Arc::new(InMemorySecretStore::new()));
        let h = harness(strict, move |a| {
            a.transport = transport;
            a.secrets = secrets;
        });
        (h, recorder)
    }

    fn configured(strict: bool) -> (Harness, Arc<Recorder>) {
        let (h, recorder) = llm_harness(strict);
        settings(&h, byok("https://api.example.test/v1", "model-a")).unwrap();
        settings(&h, set_key(KEY)).unwrap();
        (h, recorder)
    }

    #[test]
    fn a_byok_profile_sends_the_prompt_with_the_saved_model_and_key() {
        let (h, recorder) = configured(false);
        assert_eq!(h.handle.llm().complete("s", "hello").unwrap(), "summary");

        let seen = recorder.0.lock().unwrap();
        assert_eq!(seen.len(), 1);
        let (url, headers, body) = &seen[0];
        assert_eq!(url, "https://api.example.test/v1/chat/completions");
        assert!(headers.iter().any(|(_, v)| v == &format!("Bearer {KEY}")));
        assert!(body.contains("\"model-a\"") && body.contains("hello"));
    }

    #[test]
    fn a_profile_change_applies_to_the_next_request() {
        let (h, recorder) = configured(false);
        h.handle.llm().complete("s", "one").unwrap();
        settings(&h, byok("https://other.example.test/v1", "model-b")).unwrap();
        h.handle.llm().complete("s", "two").unwrap();
        assert_eq!(
            recorder.urls(),
            [
                "https://api.example.test/v1/chat/completions",
                "https://other.example.test/v1/chat/completions"
            ]
        );
    }

    #[test]
    fn the_local_profile_and_an_incomplete_byok_row_make_no_request() {
        let (h, recorder) = llm_harness(false);
        settings(&h, set_key(KEY)).unwrap();
        assert!(matches!(
            h.handle.llm().complete("s", "hello"),
            Err(DomainError::Provider(m)) if m.contains("no provider")
        ));

        let row = |base_url: Option<&str>, model: Option<&str>| AiSettings {
            summary: SummaryEngine::Cloud,
            base_url: base_url.map(Into::into),
            model: model.map(Into::into),
            ..AiSettings::default()
        };
        let store = &h.handle.shared.store;
        // Rows written by something other than the settings command are checked before use.
        // A `None` field keeps the stored value, so the missing model comes first.
        for stored in [
            row(Some("https://api.example.test/v1"), None),
            row(Some("ftp://api.example.test"), Some("model-a")),
            row(Some("https://api.example.test/v1"), Some("")),
        ] {
            store.set_ai_settings(stored).unwrap();
            assert!(h.handle.llm().complete("s", "hello").is_err());
        }
        assert!(recorder.urls().is_empty());
    }

    #[test]
    fn a_missing_or_unreachable_key_makes_no_request() {
        let (h, recorder) = llm_harness(false);
        settings(&h, byok("https://api.example.test/v1", "model-a")).unwrap();
        assert!(h.handle.llm().complete("s", "hello").is_err());

        let recorder2 = Arc::new(Recorder::default());
        let transport = Arc::clone(&recorder2);
        let h2 = harness(false, move |a| {
            a.transport = transport;
            a.secrets = Arc::new(UnavailableStore);
        });
        h2.handle
            .shared
            .store
            .set_ai_settings(AiSettings {
                summary: SummaryEngine::Cloud,
                base_url: Some("https://api.example.test/v1".into()),
                model: Some("model-a".into()),
                ..AiSettings::default()
            })
            .unwrap();
        let err = h2.handle.llm().complete("s", "hello").unwrap_err();
        assert!(err.to_string().contains("locked"));
        assert!(recorder.urls().is_empty() && recorder2.urls().is_empty());
    }

    #[test]
    fn a_request_carries_only_the_key_of_the_saved_provider() {
        let (h, recorder) = llm_harness(false);
        settings(&h, byok(GOOGLE, "gemini-a")).unwrap();
        settings(&h, set_key("google-key")).unwrap();
        h.handle.llm().complete("s", "hello").unwrap();

        // Another provider has no key yet: nothing is sent, and certainly not the first key.
        settings(&h, byok(CLAUDE, "claude-a")).unwrap();
        assert!(h.handle.llm().complete("s", "hello").is_err());
        assert_eq!(recorder.urls().len(), 1);

        settings(&h, set_key("claude-key")).unwrap();
        h.handle.llm().complete("s", "hello").unwrap();
        let seen = recorder.0.lock().unwrap();
        let bearer = |i: usize| {
            seen[i]
                .1
                .iter()
                .find(|(k, _)| k == "Authorization")
                .unwrap()
                .1
                .clone()
        };
        assert!(seen[0].0.starts_with(GOOGLE) && bearer(0) == "Bearer google-key");
        assert!(seen[1].0.starts_with(CLAUDE) && bearer(1) == "Bearer claude-key");
    }

    #[test]
    fn a_failed_move_keeps_the_old_key_and_reports_an_error() {
        let inner = InMemorySecretStore::new();
        inner.set(BYOK_LLM_KEY_ACCOUNT, "old-key").unwrap();
        let store = Arc::new(NoWrites(inner));
        let shared = Arc::clone(&store);
        let h = harness(false, move |a| a.secrets = shared);
        h.handle
            .shared
            .store
            .set_ai_settings(AiSettings {
                summary: SummaryEngine::Cloud,
                base_url: Some(GOOGLE.into()),
                model: Some("gemini-a".into()),
                ..AiSettings::default()
            })
            .unwrap();

        let err = settings(&h, byok(GOOGLE, "gemini-a")).unwrap_err();
        assert!(!err.to_string().contains("old-key"));
        assert_eq!(
            store.get(BYOK_LLM_KEY_ACCOUNT).unwrap().unwrap().expose(),
            "old-key"
        );
    }

    /// A harness over the given store and a recorder, with a preset saved and no key stored.
    fn preset_harness(store: Arc<dyn SecretStore>) -> (Harness, Arc<Recorder>) {
        let recorder = Arc::new(Recorder::default());
        let transport = Arc::clone(&recorder);
        let h = harness(false, move |a| {
            a.transport = transport;
            a.secrets = store;
        });
        h.handle
            .shared
            .store
            .set_ai_settings(AiSettings {
                summary: SummaryEngine::Cloud,
                base_url: Some(GOOGLE.into()),
                model: Some("gemini-a".into()),
                ..AiSettings::default()
            })
            .unwrap();
        (h, recorder)
    }

    #[test]
    fn a_request_made_before_the_settings_were_opened_finds_the_old_key() {
        let store = Arc::new(InMemorySecretStore::new());
        store.set(BYOK_LLM_KEY_ACCOUNT, "old-key").unwrap();
        let (h, recorder) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);

        h.handle.llm().complete("s", "hello").unwrap();
        let seen = recorder.0.lock().unwrap();
        assert!(seen[0].1.iter().any(|(_, v)| v == "Bearer old-key"));
        assert_eq!(store.get(BYOK_LLM_KEY_ACCOUNT).unwrap(), None);
        assert_eq!(
            store
                .get(&key_account(Some(GOOGLE)))
                .unwrap()
                .unwrap()
                .expose(),
            "old-key"
        );
    }

    #[test]
    fn a_lost_delete_after_the_move_is_retried_by_the_next_settle() {
        let inner = InMemorySecretStore::new();
        inner.set(BYOK_LLM_KEY_ACCOUNT, "old-key").unwrap();
        let store = Arc::new(FailsDeleteOnce(inner, AtomicBool::new(true)));
        let (h, _) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);

        assert!(settings(&h, byok(GOOGLE, "gemini-a")).is_err());
        assert!(store.get(&key_account(Some(GOOGLE))).unwrap().is_some());
        assert!(store.get(BYOK_LLM_KEY_ACCOUNT).unwrap().is_some());

        assert!(settings(&h, byok(GOOGLE, "gemini-a")).unwrap().key_stored);
        assert_eq!(store.get(BYOK_LLM_KEY_ACCOUNT).unwrap(), None);
    }

    fn bearers(recorder: &Recorder) -> Vec<String> {
        let seen = recorder.0.lock().unwrap();
        let find = |r: &Request| {
            r.1.iter()
                .find(|(k, _)| k == "Authorization")
                .map(|(_, v)| v.clone())
                .unwrap()
        };
        seen.iter().map(find).collect()
    }

    #[test]
    fn many_requests_read_the_keychain_once() {
        let store = Arc::new(Counting::default());
        store.set(&key_account(Some(GOOGLE)), "google-key").unwrap();
        let (h, recorder) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);

        for _ in 0..3 {
            h.handle.llm().complete("s", "hello").unwrap();
        }
        models(&h).unwrap();
        assert_eq!(store.reads(), 1);
        assert_eq!(bearers(&recorder), ["Bearer google-key"; 4]);
        assert!(settings(&h, Command::AiSettingsGet).unwrap().key_stored);
        assert_eq!(store.reads(), 1);
    }

    #[test]
    fn a_replaced_or_removed_key_is_used_by_the_next_request() {
        let (h, recorder) = llm_harness(false);
        settings(&h, byok(GOOGLE, "gemini-a")).unwrap();
        settings(&h, set_key("first-key")).unwrap();
        h.handle.llm().complete("s", "hello").unwrap();
        settings(&h, set_key("second-key")).unwrap();
        h.handle.llm().complete("s", "hello").unwrap();
        assert_eq!(
            bearers(&recorder),
            ["Bearer first-key", "Bearer second-key"]
        );

        settings(
            &h,
            Command::AiKeyClear {
                transcription: false,
            },
        )
        .unwrap();
        assert!(h.handle.llm().complete("s", "hello").is_err());
        assert_eq!(recorder.urls().len(), 2);
    }

    #[test]
    fn a_keychain_failure_on_a_request_is_an_error_and_is_retried() {
        let store = Arc::new(FailsGetOnce(
            InMemorySecretStore::new(),
            AtomicBool::new(true),
        ));
        store.set(&key_account(Some(GOOGLE)), "google-key").unwrap();
        let (h, recorder) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);

        let err = h.handle.llm().complete("s", "hello").unwrap_err();
        assert!(err.to_string().contains("locked"), "{err}");
        assert!(recorder.urls().is_empty());
        // The failure said nothing about the key: the panel does not claim there is none.
        assert!(!settings(&h, Command::AiSettingsGet).unwrap().key_stored);

        h.handle.llm().complete("s", "hello").unwrap();
        assert!(settings(&h, Command::AiSettingsGet).unwrap().key_stored);
    }

    #[test]
    fn an_account_found_empty_is_not_asked_again() {
        let store = Arc::new(Counting::default());
        let (h, recorder) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);

        assert!(h.handle.llm().complete("s", "hello").is_err());
        let after_first = store.reads();
        assert!(h.handle.llm().complete("s", "hello").is_err());
        assert_eq!(store.reads(), after_first);
        assert!(recorder.urls().is_empty());

        // Saving a key lifts the record.
        settings(&h, set_key("google-key")).unwrap();
        h.handle.llm().complete("s", "hello").unwrap();
        assert_eq!(bearers(&recorder), ["Bearer google-key"]);
    }

    #[test]
    fn a_server_on_this_machine_is_not_asked_for_a_key_unless_one_was_saved() {
        let store = Arc::new(Counting::default());
        let (h, recorder) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);
        save_endpoint(&h, "http://localhost:11434/v1");

        h.handle.llm().complete("s", "hello").unwrap();
        assert_eq!(store.reads(), 0);
        assert_eq!(bearers(&recorder), ["Bearer local"]);

        settings(&h, set_key("local-key")).unwrap();
        h.handle.llm().complete("s", "hello").unwrap();
        assert_eq!(bearers(&recorder)[1], "Bearer local-key");
    }

    #[test]
    fn an_interrupted_settle_does_not_hide_the_old_key() {
        let inner = InMemorySecretStore::new();
        inner.set(BYOK_LLM_KEY_ACCOUNT, "old-key").unwrap();
        let store = Arc::new(FailsSecondGet(inner, AtomicUsize::new(0)));
        let (h, recorder) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);

        // The refused prompt comes after the account was found empty and recorded as such.
        let err = h.handle.llm().complete("s", "hello").unwrap_err();
        assert!(err.to_string().contains("locked"), "{err}");
        h.handle.llm().complete("s", "hello").unwrap();
        assert_eq!(bearers(&recorder), ["Bearer old-key"]);
    }

    #[test]
    fn each_preset_keeps_its_own_cached_key() {
        const OPENAI: &str = "https://api.openai.com/v1";
        let store = Arc::new(Counting::default());
        store.set(&key_account(Some(GOOGLE)), "google-key").unwrap();
        store.set(&key_account(Some(OPENAI)), "openai-key").unwrap();
        let (h, recorder) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);

        let ask = |url: &str| {
            settings(&h, byok(url, "model-a")).unwrap();
            h.handle.llm().complete("s", "hello").unwrap();
        };
        ask(GOOGLE);
        ask(OPENAI);
        let reads = store.reads();
        ask(GOOGLE);
        ask(OPENAI);
        assert_eq!(store.reads(), reads);
        assert_eq!(
            bearers(&recorder),
            [
                "Bearer google-key",
                "Bearer openai-key",
                "Bearer google-key",
                "Bearer openai-key"
            ]
        );
    }

    #[test]
    fn a_failed_key_removal_leaves_the_marker_and_the_key_in_place() {
        let store = Arc::new(FailsDeleteOnce(
            InMemorySecretStore::new(),
            AtomicBool::new(false),
        ));
        let (h, recorder) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);
        assert!(settings(&h, set_key("google-key")).unwrap().key_stored);

        store.1.store(true, Ordering::SeqCst);
        assert!(
            settings(
                &h,
                Command::AiKeyClear {
                    transcription: false,
                }
            )
            .is_err()
        );
        assert!(settings(&h, Command::AiSettingsGet).unwrap().key_stored);
        h.handle.llm().complete("s", "hello").unwrap();
        assert_eq!(bearers(&recorder), ["Bearer google-key"]);

        assert!(
            !settings(
                &h,
                Command::AiKeyClear {
                    transcription: false,
                }
            )
            .unwrap()
            .key_stored
        );
    }

    #[test]
    fn the_model_list_carries_the_key_of_the_saved_preset() {
        let store = Arc::new(InMemorySecretStore::new());
        let (h, recorder) = preset_harness(Arc::clone(&store) as Arc<dyn SecretStore>);
        store.set(&key_account(Some(GOOGLE)), "google-key").unwrap();

        models(&h).unwrap();
        let seen = recorder.0.lock().unwrap();
        assert_eq!(seen[0].0, format!("{GOOGLE}/models"));
        assert!(seen[0].1.iter().any(|(_, v)| v == "Bearer google-key"));
    }

    #[test]
    fn a_server_on_this_machine_needs_no_key_and_passes_local_strict() {
        let (h, recorder) = llm_harness(true);
        settings(&h, byok("http://localhost:11434/v1", "local-model")).unwrap();
        assert_eq!(h.handle.llm().complete("s", "hello").unwrap(), "summary");
        assert_eq!(
            recorder.urls(),
            ["http://localhost:11434/v1/chat/completions"]
        );

        // The same missing key stops a request that would leave the machine.
        settings(&h, byok("https://api.example.test/v1", "model-a")).unwrap();
        h.handle.set_local_strict(false).unwrap();
        assert!(h.handle.llm().complete("s", "hello").is_err());
        assert_eq!(recorder.urls().len(), 1);
    }

    #[test]
    fn local_strict_blocks_the_request_and_lifting_it_lets_it_through() {
        let (h, recorder) = configured(true);
        assert_eq!(
            h.handle.llm().complete("s", "hello").unwrap_err(),
            DomainError::LocalStrictViolation
        );
        assert!(recorder.urls().is_empty());
        h.handle.set_local_strict(false).unwrap();
        h.handle.llm().complete("s", "hello").unwrap();
        assert_eq!(recorder.urls().len(), 1);
    }
}

#[test]
fn each_step_keeps_its_own_endpoint_and_model() {
    let (h, _) = with_store();
    settings(&h, byok("https://api.example.com/v1", "gpt-x")).unwrap();
    let dto = settings(
        &h,
        transcription("https://stt.example.com/v1/", "  whisper-1 "),
    )
    .unwrap();
    assert_eq!(dto.base_url.as_deref(), Some("https://api.example.com/v1"));
    assert_eq!(dto.model.as_deref(), Some("gpt-x"));
    assert_eq!(
        dto.stt_base_url.as_deref(),
        Some("https://stt.example.com/v1")
    );
    assert_eq!(dto.stt_model.as_deref(), Some("whisper-1"));
    // Saving the engines or the summary's endpoint leaves the transcription's alone.
    for command in [
        engines("off", "cloud"),
        byok("https://other.example.com/v1", "m"),
    ] {
        let kept = settings(&h, command).unwrap();
        assert_eq!(kept.stt_base_url, dto.stt_base_url);
        assert_eq!(kept.stt_model, dto.stt_model);
    }
    let long = "m".repeat(201);
    assert!(settings(&h, transcription("https://stt.example.com/v1", &long)).is_err());
    assert_eq!(
        settings(&h, Command::AiSettingsGet)
            .unwrap()
            .stt_model
            .as_deref(),
        Some("whisper-1")
    );
}

#[test]
fn cloud_transcription_with_no_provider_is_saved_and_has_nothing_to_send_to() {
    let (h, _) = with_store();
    let dto = settings(&h, engines("cloud", "off")).unwrap();
    assert_eq!(dto.speech_engine, "cloud");
    assert_eq!(dto.stt_base_url, None);
    assert!(!dto.stt_key_stored);
}

#[test]
fn a_preset_key_serves_both_steps_and_removing_it_removes_it_for_both() {
    let (h, _) = with_store();
    settings(&h, byok(GOOGLE, "gemini-a")).unwrap();
    settings(&h, set_key("google-key")).unwrap();
    let dto = settings(&h, transcription(GOOGLE, "gemini-transcribe-1")).unwrap();
    assert!(dto.key_stored && dto.stt_key_stored);

    let cleared = settings(
        &h,
        Command::AiKeyClear {
            transcription: true,
        },
    )
    .unwrap();
    assert!(!cleared.key_stored && !cleared.stt_key_stored);
}

#[test]
fn two_custom_endpoints_never_share_a_key() {
    let (h, store) = with_store();
    settings(&h, byok("https://chat.example.com/v1", "gpt-x")).unwrap();
    settings(&h, set_key("chat-key")).unwrap();
    let dto = settings(&h, transcription("https://stt.example.com/v1", "whisper-1")).unwrap();
    assert!(dto.key_stored && !dto.stt_key_stored);

    let dto = settings(&h, set_stt_key("stt-key")).unwrap();
    assert!(dto.key_stored && dto.stt_key_stored);
    let key = |account: String| store.get(&account).unwrap().unwrap().expose().to_owned();
    assert_eq!(key(key_account(None)), "chat-key");
    assert_eq!(key(stt_key_account(None)), "stt-key");

    let cleared = settings(
        &h,
        Command::AiKeyClear {
            transcription: true,
        },
    )
    .unwrap();
    assert!(cleared.key_stored && !cleared.stt_key_stored);
}

/// What the schema migration leaves behind for a custom endpoint that also transcribed.
#[test]
fn a_custom_endpoint_saved_by_an_earlier_version_keeps_its_key_for_transcription() {
    let (h, store) = with_store();
    let url = "https://api.example.com/v1";
    let saved = &h.handle.shared.store;
    saved
        .set_ai_settings(AiSettings {
            base_url: Some(url.into()),
            model: Some("gpt-x".into()),
            stt_base_url: Some(url.into()),
            stt_model: Some("whisper-1".into()),
            ..AiSettings::default()
        })
        .unwrap();
    saved.set_key_stored(&key_account(None), true).unwrap();
    saved.set_key_inherit_pending(true).unwrap();
    store.set(&key_account(None), "old-key").unwrap();

    // Said to be stored before anything is read from the keychain.
    assert!(settings(&h, Command::AiSettingsGet).unwrap().stt_key_stored);
    // A save that changes the summary's endpoint copies the key first.
    let dto = settings(&h, byok("https://other.example.com/v1", "m")).unwrap();
    assert!(dto.stt_key_stored);
    let copied = store.get(&stt_key_account(None)).unwrap().unwrap();
    assert_eq!(copied.expose(), "old-key");
    assert!(!saved.key_inherit_pending().unwrap());
}
