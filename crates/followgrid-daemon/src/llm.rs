//! The daemon's remote models: the saved BYOK profile applied to every request.

use followgrid_ai::{
    AiError, GuardedTransport, OpenAiCompatProvider, SecretProvider, byok_stt_provider,
    is_loopback_url, list_models,
};
use followgrid_domain::{
    LlmProvider, Result, SttProvider, SttRequest, TranscriptSegment, validate_base_url,
    validate_model,
};
use followgrid_os::{BYOK_LLM_KEY_ACCOUNT, Secret, SecretError, SecretStore};
use followgrid_store::StoreHandle;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Remembers each secret the keychain returned or accepted until the process ends, so the
/// keychain is read once per key and not once per request (an unsigned macOS build asks the user
/// to unlock it at every read). Values stay in zeroizing [`Secret`]s and a removal drops them.
/// Each account has its own lock, held across the inner call and the marker write: two first
/// requests for one account cause one read, a save cannot be overwritten by a read that started
/// before it, and the "key stored" marker always matches the last keychain outcome. A prompt
/// on one account never blocks another.
pub(crate) struct CachedSecrets {
    inner: Arc<dyn SecretStore>,
    store: StoreHandle,
    slots: Mutex<HashMap<String, Arc<Mutex<Option<Secret>>>>>,
}

impl CachedSecrets {
    pub(crate) fn new(inner: Arc<dyn SecretStore>, store: StoreHandle) -> Self {
        Self {
            inner,
            store,
            slots: Mutex::new(HashMap::new()),
        }
    }

    fn slot(&self, key: &str) -> Arc<Mutex<Option<Secret>>> {
        let mut slots = self.slots.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(slots.entry(key.to_owned()).or_default())
    }

    /// Records for the settings panel whether this account holds a key. The account of the key
    /// kept before per-provider accounts has no marker.
    fn record(&self, key: &str, stored: bool) -> std::result::Result<(), SecretError> {
        let backend = |e: followgrid_store::StoreError| SecretError::Backend(e.to_string());
        if key != BYOK_LLM_KEY_ACCOUNT
            && self.store.key_stored(key).map_err(backend)? != Some(stored)
        {
            self.store.set_key_stored(key, stored).map_err(backend)?;
        }
        Ok(())
    }
}

impl SecretStore for CachedSecrets {
    fn get(&self, key: &str) -> std::result::Result<Option<Secret>, SecretError> {
        let slot = self.slot(key);
        let mut cached = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(secret) = cached.as_ref() {
            return Ok(Some(secret.clone()));
        }
        let found = self.inner.get(key)?;
        self.record(key, found.is_some())?;
        cached.clone_from(&found);
        Ok(found)
    }

    fn set(&self, key: &str, value: &str) -> std::result::Result<(), SecretError> {
        let slot = self.slot(key);
        let mut cached = slot.lock().unwrap_or_else(PoisonError::into_inner);
        self.inner.set(key, value)?;
        *cached = Some(Secret::new(value));
        self.record(key, true)
    }

    fn delete(&self, key: &str) -> std::result::Result<(), SecretError> {
        let slot = self.slot(key);
        let mut cached = slot.lock().unwrap_or_else(PoisonError::into_inner);
        self.inner.delete(key)?;
        *cached = None;
        self.record(key, false)
    }
}

/// Base URLs of the desktop presets. Each gets its own keychain account, so switching between
/// presets never sends one preset's key to another, and both cloud steps at one preset use one
/// key. Any other URL uses a custom account, so editing a custom URL keeps its key. A test ties
/// this table to `presets` in `providers.ts`.
pub(crate) const PRESET_URLS: [(&str, &str); 7] = [
    ("mistral", "https://api.eu.mistral.ai/v1"),
    ("scaleway", "https://api.scaleway.ai/v1"),
    (
        "ovhcloud",
        "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1",
    ),
    ("openai", "https://api.openai.com/v1"),
    (
        "google",
        "https://generativelanguage.googleapis.com/v1beta/openai",
    ),
    ("anthropic", "https://api.anthropic.com/v1"),
    ("groq", "https://api.groq.com/openai/v1"),
];

/// The keychain account of the summary's key at this endpoint: one per preset, and `custom` for
/// any other URL (or none saved).
pub(crate) fn key_account(url: Option<&str>) -> String {
    let url = url.map(|u| u.trim_end_matches('/'));
    let id = PRESET_URLS
        .iter()
        .find(|(_, preset)| Some(*preset) == url)
        .map_or("custom", |(id, _)| id);
    format!("{BYOK_LLM_KEY_ACCOUNT}.{id}")
}

/// The keychain account of the transcription's key: the preset's, shared with the summary, but
/// never the summary's `custom` one, since two custom endpoints may be two servers.
pub(crate) fn stt_key_account(url: Option<&str>) -> String {
    let account = key_account(url);
    if account == key_account(None) {
        format!("{account}-stt")
    } else {
        account
    }
}

/// Accounts an endpoint saved by an earlier version did not use: its key was in `custom` then.
fn inherits_custom_key(account: &str) -> bool {
    account.ends_with(".custom-stt") || account.ends_with(".groq")
}

/// Whether the settings know of a key for this account, without asking the keychain.
pub(crate) fn key_marker(store: &StoreHandle, account: &str) -> Result<Option<bool>> {
    let own = store.key_stored(account)?;
    if own.is_none() && inherits_custom_key(account) && store.key_inherit_pending()? {
        return Ok(store.key_stored(&key_account(None))?);
    }
    Ok(own)
}

/// Settles the keys kept by earlier versions. The one key from before per-provider accounts is
/// moved to the account of the summary's endpoint when that holds none (write, then delete), and
/// dropped when it already holds one, so no other endpoint can ever adopt it. Then the key of an
/// endpoint saved before transcription had its own is copied to the account it uses now.
/// Key saves, key removals, endpoint changes and the first request call this first, while the
/// endpoints saved at that time are still in place. Once it succeeded it is recorded and the
/// keychain is not asked again.
pub(crate) fn settle_legacy_key(store: &StoreHandle, secrets: &dyn SecretStore) -> Result<()> {
    // Workers settle on a request and the command thread on a key save: one at a time, so a late
    // move cannot overwrite a key stored in between.
    static SETTLING: Mutex<()> = Mutex::new(());
    let _one_at_a_time = SETTLING.lock().unwrap_or_else(PoisonError::into_inner);
    let settings = store.ai_settings()?;
    if !store.legacy_key_settled()? {
        if let Some(old) = secrets.get(BYOK_LLM_KEY_ACCOUNT)? {
            let account = key_account(settings.base_url.as_deref());
            if secrets.get(&account)?.is_none() {
                secrets.set(&account, old.expose())?;
            }
            secrets.delete(BYOK_LLM_KEY_ACCOUNT)?;
        }
        store.set_legacy_key_settled()?;
    }
    if store.key_inherit_pending()? {
        let used = [
            settings
                .base_url
                .as_deref()
                .map(|u| key_account(Some(u))),
            settings
                .stt_base_url
                .as_deref()
                .map(|u| stt_key_account(Some(u))),
        ];
        for account in used.into_iter().flatten() {
            if inherits_custom_key(&account)
                && secrets.get(&account)?.is_none()
                && let Some(key) = secrets.get(&key_account(None))?
            {
                secrets.set(&account, key.expose())?;
            }
        }
        store.set_key_inherit_pending(false)?;
    }
    Ok(())
}

/// The stored key of this account, read from the keychain at most once per process. A miss
/// settles an old key first, so a request made before the settings were opened still finds it.
/// `CachedSecrets` records the outcome for the settings panel, and an account recorded as empty
/// is not looked up again until a key is saved.
pub(crate) fn read_key(
    store: &StoreHandle,
    secrets: &dyn SecretStore,
    account: &str,
) -> Result<Option<Secret>> {
    // Before the first read, which would record the account as empty.
    if store.key_inherit_pending()? {
        settle_legacy_key(store, secrets)?;
    }
    // A record of "empty" counts only once the old key was settled: before that, an interrupted
    // settle may have left a key this account was about to receive.
    if store.key_stored(account)? == Some(false) && store.legacy_key_settled()? {
        return Ok(None);
    }
    let mut key = secrets.get(account)?;
    if key.is_none() {
        settle_legacy_key(store, secrets)?;
        key = secrets.get(account)?;
    }
    Ok(key)
}

/// The two cloud steps, each with an endpoint of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Summary,
    Transcription,
}

impl Step {
    pub(crate) fn of(transcription: bool) -> Self {
        if transcription {
            Self::Transcription
        } else {
            Self::Summary
        }
    }

    pub(crate) fn account(self, url: Option<&str>) -> String {
        match self {
            Self::Summary => key_account(url),
            Self::Transcription => stt_key_account(url),
        }
    }
}

/// The saved endpoint, checked again because stored rows are not trusted: they are validated
/// like the settings command does.
struct Endpoint {
    url: String,
    model: String,
}

/// Both models read the endpoint and the key on each call, so a settings change
/// applies to the next request and no key outlives it. Requests go through the Local Strict guard.
struct Profile {
    store: StoreHandle,
    secrets: Arc<dyn SecretStore>,
    transport: Arc<GuardedTransport>,
}

impl Profile {
    fn endpoint(&self, step: Step) -> Result<Endpoint> {
        let settings = self.store.ai_settings()?;
        let saved = match step {
            Step::Summary => (settings.base_url, settings.model),
            Step::Transcription => (settings.stt_base_url, settings.stt_model),
        };
        let (Some(url), Some(model)) = saved else {
            return Err(AiError::NoProvider.into());
        };
        Ok(Endpoint {
            url: validate_base_url(&url)?,
            model: validate_model(&model)?,
        })
    }

    /// A server on this machine usually runs without a key, so it gets a placeholder and no
    /// keychain read unless a key was saved for it; any other endpoint needs the stored key.
    fn key(&self, step: Step, url: &str) -> Arc<dyn SecretProvider> {
        let (store, secrets) = (self.store.clone(), Arc::clone(&self.secrets));
        let local = is_loopback_url(url);
        let account = step.account(Some(url));
        Arc::new(move || {
            let missing =
                |err: followgrid_domain::DomainError| AiError::MissingSecret(err.to_string());
            if local && key_marker(&store, &account).map_err(missing)? != Some(true) {
                return Ok("local".to_owned());
            }
            match read_key(&store, secrets.as_ref(), &account) {
                Ok(Some(secret)) => Ok(secret.expose().to_owned()),
                Ok(None) if local => Ok("local".to_owned()),
                Ok(None) => Err(AiError::MissingSecret("no API key is stored".to_owned())),
                Err(err) => Err(missing(err)),
            }
        })
    }
}

pub(crate) struct ProfileLlm(Profile);

impl ProfileLlm {
    pub(crate) fn new(
        store: StoreHandle,
        secrets: Arc<dyn SecretStore>,
        transport: Arc<GuardedTransport>,
    ) -> Self {
        Self(Profile {
            store,
            secrets,
            transport,
        })
    }
}

impl LlmProvider for ProfileLlm {
    fn name(&self) -> &'static str {
        "byok-profile"
    }

    fn complete(&self, system: &str, user: &str) -> Result<String> {
        let endpoint = self.0.endpoint(Step::Summary)?;
        let key = self.0.key(Step::Summary, &endpoint.url);
        OpenAiCompatProvider::new(
            endpoint.url,
            endpoint.model,
            key,
            Arc::clone(&self.0.transport),
        )
        .complete(system, user)
    }
}

pub(crate) struct ProfileStt(Profile);

impl ProfileStt {
    pub(crate) fn new(
        store: StoreHandle,
        secrets: Arc<dyn SecretStore>,
        transport: Arc<GuardedTransport>,
    ) -> Self {
        Self(Profile {
            store,
            secrets,
            transport,
        })
    }

    /// The models the saved endpoint of a step offers, for the settings panel.
    pub(crate) fn list_models(&self, step: Step) -> Result<Vec<String>> {
        let endpoint = self.0.endpoint(step)?;
        let key = self.0.key(step, &endpoint.url);
        list_models(
            &endpoint.url,
            key.as_ref(),
            &self.0.transport,
            step == Step::Transcription,
        )
    }

    /// Whether a transcription started now could be sent: an endpoint picked for transcription,
    /// with a stored key (not needed for a server on this machine). Local Strict is left to the
    /// guard, which reads it per request. The recorded marker answers, and the keychain is asked
    /// only for a key that was never recorded.
    pub(crate) fn available(&self) -> bool {
        self.0.endpoint(Step::Transcription).is_ok_and(|e| {
            is_loopback_url(&e.url) || {
                let account = stt_key_account(Some(&e.url));
                match key_marker(&self.0.store, &account) {
                    Ok(Some(stored)) => stored,
                    _ => matches!(
                        read_key(&self.0.store, self.0.secrets.as_ref(), &account),
                        Ok(Some(_))
                    ),
                }
            }
        })
    }
}

impl SttProvider for ProfileStt {
    fn name(&self) -> &'static str {
        "byok-profile-stt"
    }

    fn transcribe(&self, request: &SttRequest<'_>) -> Result<Vec<TranscriptSegment>> {
        let endpoint = self.0.endpoint(Step::Transcription)?;
        let key = self.0.key(Step::Transcription, &endpoint.url);
        byok_stt_provider(
            endpoint.url,
            endpoint.model,
            key,
            Arc::clone(&self.0.transport),
        )
        .transcribe(request)
    }
}
