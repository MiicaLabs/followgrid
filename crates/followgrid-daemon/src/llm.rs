//! The daemon's remote models: the saved BYOK profile applied to every request.

use followgrid_ai::{
    AiError, GuardedTransport, OpenAiCompatProvider, OpenAiCompatSttProvider, SecretProvider,
    is_loopback_url, list_models,
};
use followgrid_domain::{
    AiProfile, LlmProvider, Result, SttProvider, SttRequest, TranscriptSegment, validate_base_url,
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
/// presets never sends one preset's key to another. Every other URL shares the `custom` account,
/// so editing a custom URL keeps its key. A test ties this table to `presets` in `AiSettings.tsx`.
pub(crate) const PRESET_URLS: [(&str, &str); 6] = [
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
];

/// The keychain account of the key for this endpoint: one per preset, and `custom` for any
/// other URL (or none saved).
pub(crate) fn key_account(url: Option<&str>) -> String {
    let url = url.map(|u| u.trim_end_matches('/'));
    let id = PRESET_URLS
        .iter()
        .find(|(_, preset)| Some(*preset) == url)
        .map_or("custom", |(id, _)| id);
    format!("{BYOK_LLM_KEY_ACCOUNT}.{id}")
}

/// Settles a key left in `BYOK_LLM_KEY_ACCOUNT`, where the one key lived before per-provider
/// accounts: it is moved to the account of this endpoint when that holds none (write, then
/// delete), and dropped when it already holds one, so no other endpoint can ever adopt it.
/// Key saves, key removals, endpoint changes and the first request call this first, under the
/// endpoint saved at that time. Once it succeeded it is recorded and the keychain is not asked
/// again.
pub(crate) fn settle_legacy_key(
    store: &StoreHandle,
    secrets: &dyn SecretStore,
    url: Option<&str>,
) -> Result<()> {
    // Workers settle on a request and the command thread on a key save: one at a time, so a late
    // move cannot overwrite a key stored in between.
    static SETTLING: Mutex<()> = Mutex::new(());
    let _one_at_a_time = SETTLING.lock().unwrap_or_else(PoisonError::into_inner);
    if store.legacy_key_settled()? {
        return Ok(());
    }
    if let Some(old) = secrets.get(BYOK_LLM_KEY_ACCOUNT)? {
        let account = key_account(url);
        if secrets.get(&account)?.is_none() {
            secrets.set(&account, old.expose())?;
        }
        secrets.delete(BYOK_LLM_KEY_ACCOUNT)?;
    }
    Ok(store.set_legacy_key_settled()?)
}

/// The stored key for this endpoint, read from the keychain at most once per process. A miss
/// settles an old key first, so a request made before the settings were opened still finds it.
/// `CachedSecrets` records the outcome for the settings panel, and an account recorded as empty
/// is not looked up again until a key is saved.
pub(crate) fn read_key(
    store: &StoreHandle,
    secrets: &dyn SecretStore,
    url: Option<&str>,
) -> Result<Option<Secret>> {
    let account = key_account(url);
    // A record of "empty" counts only once the old key was settled: before that, an interrupted
    // settle may have left a key this account was about to receive.
    if store.key_stored(&account)? == Some(false) && store.legacy_key_settled()? {
        return Ok(None);
    }
    let mut key = secrets.get(&account)?;
    if key.is_none() {
        settle_legacy_key(store, secrets, url)?;
        key = secrets.get(&account)?;
    }
    Ok(key)
}

/// The saved endpoint, checked again because stored rows are not trusted: they are validated
/// like the settings command does.
struct Endpoint {
    url: String,
    model: String,
    stt_model: Option<String>,
}

/// Both models read the profile, the endpoint and the key on each call, so a settings change
/// applies to the next request and no key outlives it. Requests go through the Local Strict guard.
struct Profile {
    store: StoreHandle,
    secrets: Arc<dyn SecretStore>,
    transport: Arc<GuardedTransport>,
}

impl Profile {
    fn endpoint(&self) -> Result<Endpoint> {
        let settings = self.store.ai_settings()?;
        let (AiProfile::Byok, Some(url), Some(model)) =
            (settings.profile, settings.base_url, settings.model)
        else {
            return Err(AiError::NoProvider.into());
        };
        Ok(Endpoint {
            url: validate_base_url(&url)?,
            model: validate_model(&model)?,
            stt_model: settings.stt_model.map(|m| validate_model(&m)).transpose()?,
        })
    }

    /// A server on this machine usually runs without a key, so it gets a placeholder and no
    /// keychain read unless a key was saved for it; any other endpoint needs the stored key.
    fn key(&self, url: &str) -> Arc<dyn SecretProvider> {
        let (store, secrets) = (self.store.clone(), Arc::clone(&self.secrets));
        let local = is_loopback_url(url);
        let url = url.to_owned();
        Arc::new(move || {
            let missing =
                |err: followgrid_domain::DomainError| AiError::MissingSecret(err.to_string());
            if local
                && store
                    .key_stored(&key_account(Some(&url)))
                    .map_err(|e| missing(e.into()))?
                    != Some(true)
            {
                return Ok("local".to_owned());
            }
            match read_key(&store, secrets.as_ref(), Some(&url)) {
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

    fn complete(&self, prompt: &str) -> Result<String> {
        let endpoint = self.0.endpoint()?;
        let key = self.0.key(&endpoint.url);
        OpenAiCompatProvider::new(
            endpoint.url,
            endpoint.model,
            key,
            Arc::clone(&self.0.transport),
        )
        .complete(prompt)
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

    /// The models the saved endpoint offers, for the settings panel.
    pub(crate) fn list_models(&self) -> Result<Vec<String>> {
        let endpoint = self.0.endpoint()?;
        let key = self.0.key(&endpoint.url);
        list_models(&endpoint.url, key.as_ref(), &self.0.transport)
    }

    /// Whether a transcription started now could be sent: a BYOK profile with a speech model
    /// and a stored key (not needed for a server on this machine). Local Strict is left to the
    /// guard, which reads it per request. The recorded marker answers, and the keychain is asked
    /// only for a key that was never recorded.
    pub(crate) fn available(&self) -> bool {
        self.0.endpoint().is_ok_and(|e| {
            e.stt_model.is_some()
                && (is_loopback_url(&e.url) || {
                    let url = Some(e.url.as_str());
                    match self.0.store.key_stored(&key_account(url)) {
                        Ok(Some(stored)) => stored,
                        _ => matches!(
                            read_key(&self.0.store, self.0.secrets.as_ref(), url),
                            Ok(Some(_))
                        ),
                    }
                })
        })
    }
}

impl SttProvider for ProfileStt {
    fn name(&self) -> &'static str {
        "byok-profile-stt"
    }

    fn transcribe(&self, request: &SttRequest<'_>) -> Result<Vec<TranscriptSegment>> {
        let endpoint = self.0.endpoint()?;
        let model = endpoint.stt_model.ok_or(AiError::NoProvider)?;
        let key = self.0.key(&endpoint.url);
        OpenAiCompatSttProvider::new(endpoint.url, model, key, Arc::clone(&self.0.transport))
            .transcribe(request)
    }
}
