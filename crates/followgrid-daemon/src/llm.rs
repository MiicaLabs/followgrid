//! The daemon's language model: the saved BYOK profile applied to every request.

use followgrid_ai::{AiError, GuardedTransport, OpenAiCompatProvider};
use followgrid_domain::{AiProfile, LlmProvider, Result, validate_base_url, validate_model};
use followgrid_os::{BYOK_LLM_KEY_ACCOUNT, SecretStore};
use followgrid_store::StoreHandle;
use std::sync::Arc;

/// Reads the profile, the endpoint and the key on each call, so a settings change applies to
/// the next request and no key outlives it. Requests go through the Local Strict guard.
pub(crate) struct ProfileLlm {
    store: StoreHandle,
    secrets: Arc<dyn SecretStore>,
    transport: Arc<GuardedTransport>,
}

impl ProfileLlm {
    pub(crate) fn new(
        store: StoreHandle,
        secrets: Arc<dyn SecretStore>,
        transport: Arc<GuardedTransport>,
    ) -> Self {
        Self {
            store,
            secrets,
            transport,
        }
    }
}

impl LlmProvider for ProfileLlm {
    fn name(&self) -> &'static str {
        "byok-profile"
    }

    fn complete(&self, prompt: &str) -> Result<String> {
        let settings = self.store.ai_settings()?;
        let (AiProfile::Byok, Some(url), Some(model)) =
            (settings.profile, settings.base_url, settings.model)
        else {
            return Err(AiError::NoProvider.into());
        };
        // Stored rows are not trusted: they are checked again like the settings command does.
        let url = validate_base_url(&url)?;
        let model = validate_model(&model)?;
        let secrets = Arc::clone(&self.secrets);
        let key = move || match secrets.get(BYOK_LLM_KEY_ACCOUNT) {
            Ok(Some(secret)) => Ok(secret.expose().to_owned()),
            Ok(None) => Err(AiError::MissingSecret("no API key is stored".to_owned())),
            Err(err) => Err(AiError::MissingSecret(err.to_string())),
        };
        OpenAiCompatProvider::new(url, model, Arc::new(key), Arc::clone(&self.transport))
            .complete(prompt)
    }
}
