//! The daemon's remote models: the saved BYOK profile applied to every request.

use followgrid_ai::{
    AiError, GuardedTransport, OpenAiCompatProvider, OpenAiCompatSttProvider, SecretProvider,
};
use followgrid_domain::{
    AiProfile, LlmProvider, Result, SttProvider, SttRequest, TranscriptSegment, validate_base_url,
    validate_model,
};
use followgrid_os::{BYOK_LLM_KEY_ACCOUNT, SecretStore};
use followgrid_store::StoreHandle;
use std::sync::Arc;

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

    fn key(&self) -> Arc<dyn SecretProvider> {
        let secrets = Arc::clone(&self.secrets);
        Arc::new(move || match secrets.get(BYOK_LLM_KEY_ACCOUNT) {
            Ok(Some(secret)) => Ok(secret.expose().to_owned()),
            Ok(None) => Err(AiError::MissingSecret("no API key is stored".to_owned())),
            Err(err) => Err(AiError::MissingSecret(err.to_string())),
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
        OpenAiCompatProvider::new(
            endpoint.url,
            endpoint.model,
            self.0.key(),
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

    /// Whether a transcription started now could be sent: a BYOK profile with a speech model
    /// and a stored key. Local Strict is left to the guard, which reads it per request.
    pub(crate) fn available(&self) -> bool {
        self.0.endpoint().is_ok_and(|e| e.stt_model.is_some())
            && matches!(self.0.secrets.get(BYOK_LLM_KEY_ACCOUNT), Ok(Some(_)))
    }
}

impl SttProvider for ProfileStt {
    fn name(&self) -> &'static str {
        "byok-profile-stt"
    }

    fn transcribe(&self, request: &SttRequest<'_>) -> Result<Vec<TranscriptSegment>> {
        let endpoint = self.0.endpoint()?;
        let model = endpoint.stt_model.ok_or(AiError::NoProvider)?;
        OpenAiCompatSttProvider::new(
            endpoint.url,
            model,
            self.0.key(),
            Arc::clone(&self.0.transport),
        )
        .transcribe(request)
    }
}
