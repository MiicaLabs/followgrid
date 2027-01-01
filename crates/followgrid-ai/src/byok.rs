//! Bring-your-own-key client for OpenAI-compatible chat-completions endpoints.
//!
//! All traffic goes through a [`GuardedTransport`], which the constructor
//! requires by type, so this provider is unreachable under Local Strict and
//! cannot be wired to a raw transport. The API key is fetched per request from a [`SecretProvider`] and is never kept
//! in the struct.

use crate::error::AiError;
use crate::router::GuardedTransport;
use followgrid_domain::{DomainError, LlmProvider, NetworkTransport, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::Arc;

/// Supplies the API key on demand (for example from the OS keychain).
pub trait SecretProvider: Send + Sync {
    fn api_key(&self) -> std::result::Result<String, AiError>;
}

impl<F> SecretProvider for F
where
    F: Fn() -> std::result::Result<String, AiError> + Send + Sync,
{
    fn api_key(&self) -> std::result::Result<String, AiError> {
        self()
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: [ChatMessage<'a>; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'static str,
    content: &'a str,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Deserialize)]
struct ResponseMessage {
    content: Option<String>,
}

#[derive(Deserialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Deserialize)]
struct ErrorBody {
    message: String,
}

pub struct OpenAiCompatProvider {
    base_url: String,
    model: String,
    temperature: Option<f32>,
    max_tokens: Option<u32>,
    secrets: Arc<dyn SecretProvider>,
    transport: Arc<GuardedTransport>,
}

impl OpenAiCompatProvider {
    /// `base_url` is the API root, for example `https://host/v1`.
    #[must_use]
    pub fn new(
        base_url: impl Into<String>,
        model: impl Into<String>,
        secrets: Arc<dyn SecretProvider>,
        transport: Arc<GuardedTransport>,
    ) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            model: model.into(),
            temperature: None,
            max_tokens: None,
            secrets,
            transport,
        }
    }

    #[must_use]
    pub fn with_temperature(mut self, temperature: f32) -> Self {
        self.temperature = Some(temperature);
        self
    }

    #[must_use]
    pub fn with_max_tokens(mut self, max_tokens: u32) -> Self {
        self.max_tokens = Some(max_tokens);
        self
    }

    fn request_body(&self, system: &str, user: &str) -> Result<String> {
        let body = ChatRequest {
            model: &self.model,
            messages: [
                ChatMessage {
                    role: "system",
                    content: system,
                },
                ChatMessage {
                    role: "user",
                    content: user,
                },
            ],
            temperature: self.temperature,
            max_tokens: self.max_tokens,
        };
        serde_json::to_string(&body)
            .map_err(|e| AiError::BadResponse(format!("request encoding failed: {e}")).into())
    }
}

// Hand-written so neither the key source nor the key can reach logs.
impl fmt::Debug for OpenAiCompatProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiCompatProvider")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key", &"<redacted>")
            .finish_non_exhaustive()
    }
}

pub(crate) fn status_error(status: u16, body: &str) -> AiError {
    match status {
        401 | 403 => AiError::Unauthorized { status },
        429 => AiError::RateLimited,
        _ => {
            let message = serde_json::from_str::<ErrorEnvelope>(body)
                .map(|e| e.error.message)
                .unwrap_or_default();
            AiError::HttpStatus {
                status,
                message: message.chars().take(200).collect(),
            }
        }
    }
}

#[derive(Deserialize)]
struct ModelList {
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    id: String,
    /// Set by OpenAI on a model it will retire.
    #[serde(default)]
    shutdown_date: serde_json::Value,
    /// Set by Mistral, among others, in shapes of their own.
    #[serde(default)]
    capabilities: serde_json::Value,
}

/// Whether a listed model can do the step: transcribe an uploaded file, or write the summary. What
/// the provider says decides, else its name; the panel judges the names of the summary's models,
/// since it also warns about a saved one. A model being retired is not offered.
fn suits(model: &ModelEntry, transcription: bool) -> bool {
    if !model.shutdown_date.is_null() {
        return false;
    }
    let flag = |name| model.capabilities.get(name).and_then(|v| v.as_bool());
    if !transcription {
        return flag("completion_chat") != Some(false);
    }
    if let Some(able) = flag("audio_transcription") {
        return able && flag("audio_transcription_realtime") != Some(true);
    }
    let id = model.id.to_ascii_lowercase();
    let named = |words: &[&str]| words.iter().any(|w| id.contains(w));
    named(&["whisper", "transcribe"]) && !named(&["realtime", "live", "diarize", "tts"])
}

/// Most providers list well under this; the cap keeps a hostile reply from flooding the panel.
const MAX_LISTED_MODELS: usize = 500;

/// Lists the model ids of an OpenAI-compatible endpoint (`GET <base_url>/models`), sorted and
/// without duplicates; only those that suit the step, `transcription` or the summary. The key is
/// read only once the request is about to be sent.
pub fn list_models(
    base_url: &str,
    secrets: &dyn SecretProvider,
    transport: &GuardedTransport,
    transcription: bool,
) -> Result<Vec<String>> {
    let key = secrets.api_key()?;
    let headers = [("Authorization".to_owned(), format!("Bearer {key}"))];
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let response = transport.get(&url, &headers)?;
    if !(200..300).contains(&response.status) {
        return Err(status_error(response.status, &response.body).into());
    }
    let list: ModelList = serde_json::from_str(&response.body)
        .map_err(|e| DomainError::from(AiError::BadResponse(e.to_string())))?;
    // Google lists ids as `models/<id>`; the chat request and the saved model use the bare id.
    let mut ids: Vec<String> = list
        .data
        .into_iter()
        .filter(|m| suits(m, transcription))
        .map(|m| {
            m.id.strip_prefix("models/")
                .map_or(m.id.clone(), str::to_owned)
        })
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    ids.truncate(MAX_LISTED_MODELS);
    Ok(ids)
}

impl LlmProvider for OpenAiCompatProvider {
    fn name(&self) -> &'static str {
        "openai-compatible"
    }

    fn complete(&self, system: &str, user: &str) -> Result<String> {
        let body = self.request_body(system, user)?;
        let key = self.secrets.api_key()?;
        let headers = [
            ("Authorization".to_owned(), format!("Bearer {key}")),
            ("Content-Type".to_owned(), "application/json".to_owned()),
        ];
        let url = format!("{}/chat/completions", self.base_url);
        // Transport errors (including a Local Strict refusal) pass through untouched.
        let response = self.transport.post_json(&url, &headers, &body)?;
        if !(200..300).contains(&response.status) {
            return Err(status_error(response.status, &response.body).into());
        }
        let parsed: ChatResponse = serde_json::from_str(&response.body)
            .map_err(|e| DomainError::from(AiError::BadResponse(e.to_string())))?;
        parsed
            .choices
            .into_iter()
            .next()
            .and_then(|c| c.message.content)
            .ok_or_else(|| AiError::BadResponse("missing choices[0].message.content".into()).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use followgrid_domain::{HttpResponse, NetworkTransport, PolicyProvider, RetentionPolicy};
    use std::sync::Mutex;

    struct Strict(bool);

    impl PolicyProvider for Strict {
        fn retention_policy(&self) -> RetentionPolicy {
            RetentionPolicy::Keep
        }
        fn local_strict(&self) -> bool {
            self.0
        }
    }

    fn guarded(inner: Arc<FakeTransport>, strict: bool) -> Arc<GuardedTransport> {
        Arc::new(GuardedTransport::new(Arc::new(Strict(strict)), inner))
    }

    type Recorded = (String, Vec<(String, String)>, String);

    struct FakeTransport {
        reply: Result<HttpResponse>,
        seen: Mutex<Vec<Recorded>>,
    }

    impl FakeTransport {
        fn replying(status: u16, body: &str) -> Arc<Self> {
            Arc::new(Self {
                reply: Ok(HttpResponse {
                    status,
                    body: body.to_owned(),
                }),
                seen: Mutex::new(Vec::new()),
            })
        }
    }

    impl NetworkTransport for FakeTransport {
        fn post_json(
            &self,
            url: &str,
            headers: &[(String, String)],
            body: &str,
        ) -> Result<HttpResponse> {
            self.seen
                .lock()
                .unwrap()
                .push((url.to_owned(), headers.to_vec(), body.to_owned()));
            match &self.reply {
                Ok(r) => Ok(r.clone()),
                Err(e) => Err(match e {
                    DomainError::LocalStrictViolation => DomainError::LocalStrictViolation,
                    other => DomainError::Network(format!("{other}")),
                }),
            }
        }

        fn get(&self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse> {
            self.post_json(url, headers, "")
        }
    }

    fn provider(transport: Arc<FakeTransport>) -> OpenAiCompatProvider {
        OpenAiCompatProvider::new(
            "https://api.example.test/v1/",
            "test-model",
            Arc::new(|| Ok("sk-super-secret".to_owned())),
            guarded(transport, false),
        )
    }

    #[test]
    fn builds_request_and_parses_content() {
        let t = FakeTransport::replying(
            200,
            r#"{"choices":[{"message":{"role":"assistant","content":"hi there"}}]}"#,
        );
        let p = provider(t.clone())
            .with_temperature(0.2)
            .with_max_tokens(64);
        assert_eq!(p.complete("be brief", "hello").unwrap(), "hi there");

        let seen = t.seen.lock().unwrap();
        let (url, headers, body) = &seen[0];
        assert_eq!(url, "https://api.example.test/v1/chat/completions");
        assert!(headers.contains(&("Authorization".into(), "Bearer sk-super-secret".into())));
        let v: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(v["model"], "test-model");
        assert_eq!(v["messages"][0]["role"], "system");
        assert_eq!(v["messages"][0]["content"], "be brief");
        assert_eq!(v["messages"][1]["role"], "user");
        assert_eq!(v["messages"][1]["content"], "hello");
        assert_eq!(v["max_tokens"], 64);
        assert!(v["temperature"].is_number());
    }

    #[test]
    fn optional_fields_are_omitted_by_default() {
        let t = FakeTransport::replying(200, r#"{"choices":[{"message":{"content":"x"}}]}"#);
        provider(t.clone()).complete("s", "p").unwrap();
        let body = t.seen.lock().unwrap()[0].2.clone();
        assert!(!body.contains("temperature") && !body.contains("max_tokens"));
    }

    #[test]
    fn http_errors_are_typed() {
        let cases = [
            (401, "{}", "rejected the credentials"),
            (429, "{}", "rate limit"),
            (500, r#"{"error":{"message":"boom"}}"#, "HTTP 500: boom"),
            (502, "<html>", "HTTP 502"),
        ];
        for (status, body, expected) in cases {
            let err = provider(FakeTransport::replying(status, body))
                .complete("s", "p")
                .unwrap_err();
            let DomainError::Provider(msg) = err else {
                panic!("unexpected error kind");
            };
            assert!(msg.contains(expected), "{msg}");
            assert!(!msg.contains("sk-super-secret"));
        }
    }

    #[test]
    fn malformed_or_empty_responses_fail() {
        for body in [
            "not json",
            r#"{"choices":[]}"#,
            r#"{"choices":[{"message":{"content":null}}]}"#,
        ] {
            assert!(
                provider(FakeTransport::replying(200, body))
                    .complete("s", "p")
                    .is_err(),
                "{body}"
            );
        }
    }

    #[test]
    fn missing_secret_skips_the_network() {
        let t = FakeTransport::replying(200, "{}");
        let p = OpenAiCompatProvider::new(
            "https://x.test",
            "m",
            Arc::new(|| Err(AiError::MissingSecret("keychain locked".into()))),
            guarded(t.clone(), false),
        );
        assert!(p.complete("s", "p").is_err());
        assert!(t.seen.lock().unwrap().is_empty());
    }

    #[test]
    fn local_strict_blocks_the_provider_before_any_io() {
        let t = FakeTransport::replying(200, r#"{"choices":[{"message":{"content":"x"}}]}"#);
        let p = OpenAiCompatProvider::new(
            "https://api.example.test/v1",
            "m",
            Arc::new(|| Ok("sk-super-secret".to_owned())),
            guarded(t.clone(), true),
        );
        assert_eq!(p.complete("s", "p"), Err(DomainError::LocalStrictViolation));
        assert!(t.seen.lock().unwrap().is_empty());
    }

    fn key() -> impl Fn() -> std::result::Result<String, AiError> {
        || Ok("sk-super-secret".to_owned())
    }

    #[test]
    fn list_models_sends_a_bearer_get_and_sorts_the_ids() {
        let t = FakeTransport::replying(
            200,
            r#"{"object":"list","data":[{"id":"b-model"},{"id":"a-model"},{"id":"b-model"}]}"#,
        );
        let ids = list_models(
            "https://api.example.test/v1/",
            &key(),
            &guarded(t.clone(), false),
            false,
        );
        assert_eq!(ids.unwrap(), ["a-model", "b-model"]);
        let seen = t.seen.lock().unwrap();
        assert_eq!(seen[0].0, "https://api.example.test/v1/models");
        assert_eq!(
            seen[0].1,
            [(
                "Authorization".to_owned(),
                "Bearer sk-super-secret".to_owned()
            )]
        );
    }

    #[test]
    fn list_models_drops_the_models_prefix() {
        let t = FakeTransport::replying(
            200,
            r#"{"data":[{"id":"models/gemini-a"},{"id":"gemini-a"},{"id":"models/gemini-b"},{"id":"models/"}]}"#,
        );
        let ids = list_models(
            "https://api.example.test/v1",
            &key(),
            &guarded(t, false),
            false,
        );
        assert_eq!(ids.unwrap(), ["gemini-a", "gemini-b"]);
    }

    #[test]
    fn the_transcription_list_keeps_only_models_that_transcribe_a_file() {
        // OpenAI dates what it retires; Mistral says what each model can do.
        let t = FakeTransport::replying(
            200,
            r#"{"data":[{"id":"gpt-5-mini"},{"id":"gpt-transcribe","shutdown_date":null},
            {"id":"whisper-1","shutdown_date":"2027-02-26"},{"id":"gpt-live-transcribe"},
            {"id":"gpt-4o-transcribe-diarize"},{"id":"gpt-realtime-whisper"},
            {"id":"models/gemini-transcribe-1"},{"id":"whisper-large-v3-turbo"},
            {"id":"mistral-small","capabilities":{"audio_transcription":false}},
            {"id":"voxtral-mini-latest","capabilities":{"audio_transcription":true,"audio_transcription_realtime":false}},
            {"id":"voxtral-rt","capabilities":{"audio_transcription":true,"audio_transcription_realtime":true}},
            {"id":"other","capabilities":["x"]}]}"#,
        );
        let ids = list_models("https://x.test", &key(), &guarded(t, false), true);
        assert_eq!(
            ids.unwrap(),
            [
                "gemini-transcribe-1",
                "gpt-transcribe",
                "voxtral-mini-latest",
                "whisper-large-v3-turbo"
            ]
        );
    }

    #[test]
    fn the_summary_list_drops_models_that_do_not_chat_or_are_retired() {
        let t = FakeTransport::replying(
            200,
            r#"{"data":[{"id":"gpt-5-mini","shutdown_date":null},{"id":"gpt-4","shutdown_date":"2027-01-20"},
            {"id":"mistral-small","capabilities":{"completion_chat":true}},
            {"id":"mistral-ocr","capabilities":{"completion_chat":false,"ocr":true}},
            {"id":"other","capabilities":["x"]}]}"#,
        );
        let ids = list_models("https://x.test", &key(), &guarded(t, false), false);
        assert_eq!(ids.unwrap(), ["gpt-5-mini", "mistral-small", "other"]);
    }

    #[test]
    fn list_models_reports_errors_without_the_key() {
        let unauthorized = FakeTransport::replying(401, "{}");
        let err = list_models(
            "https://x.test",
            &key(),
            &guarded(unauthorized, false),
            false,
        )
        .unwrap_err();
        assert!(!err.to_string().contains("sk-super-secret"));
        let malformed = FakeTransport::replying(200, r#"{"models":[]}"#);
        assert!(list_models("https://x.test", &key(), &guarded(malformed, false), false).is_err());
    }

    #[test]
    fn list_models_sends_nothing_without_a_key_or_under_local_strict() {
        let t = FakeTransport::replying(200, r#"{"data":[]}"#);
        let locked = || Err(AiError::MissingSecret("keychain locked".into()));
        assert!(list_models("https://x.test", &locked, &guarded(t.clone(), false), false).is_err());
        assert_eq!(
            list_models("https://x.test", &key(), &guarded(t.clone(), true), false),
            Err(DomainError::LocalStrictViolation)
        );
        assert!(t.seen.lock().unwrap().is_empty());
    }

    #[test]
    fn debug_output_redacts_the_key() {
        let p = provider(FakeTransport::replying(200, "{}"));
        let dbg = format!("{p:?}");
        assert!(dbg.contains("<redacted>"));
        assert!(!dbg.contains("sk-super-secret"));
    }
}
