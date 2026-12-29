//! Bring-your-own-key speech-to-text: OpenAI-compatible `/audio/transcriptions` endpoints here,
//! and the choice of adapter for an endpoint.
//!
//! Like the LLM client, every request goes through a [`GuardedTransport`] and the API key is
//! fetched per request from a [`SecretProvider`].

use crate::byok::{SecretProvider, status_error};
use crate::error::AiError;
use crate::gemini_stt::GeminiSttProvider;
use crate::router::GuardedTransport;
use crate::stt::STT_SAMPLE_RATE_HZ;
use followgrid_domain::{
    NetworkTransport, Result, SttProvider, SttRequest, TranscriptSegment, hex_lower,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fmt;
use std::sync::Arc;

#[derive(Deserialize)]
struct Transcription {
    #[serde(default)]
    text: String,
    #[serde(default)]
    segments: Vec<Segment>,
}

#[derive(Deserialize)]
struct Segment {
    start: f64,
    end: f64,
    #[serde(default)]
    text: String,
}

pub struct OpenAiCompatSttProvider {
    base_url: String,
    model: String,
    secrets: Arc<dyn SecretProvider>,
    transport: Arc<GuardedTransport>,
}

impl OpenAiCompatSttProvider {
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
            secrets,
            transport,
        }
    }
}

// Hand-written so neither the key source nor the key can reach logs.
impl fmt::Debug for OpenAiCompatSttProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiCompatSttProvider")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key", &"<redacted>")
            .finish_non_exhaustive()
    }
}

/// The adapter for this endpoint: Gemini has a protocol of its own, every other provider the
/// OpenAI one.
#[must_use]
pub fn byok_stt_provider(
    base_url: String,
    model: String,
    secrets: Arc<dyn SecretProvider>,
    transport: Arc<GuardedTransport>,
) -> Box<dyn SttProvider> {
    if base_url.starts_with("https://generativelanguage.googleapis.com/") {
        Box::new(GeminiSttProvider::new(base_url, model, secrets, transport))
    } else {
        Box::new(OpenAiCompatSttProvider::new(
            base_url, model, secrets, transport,
        ))
    }
}

/// What the request carries besides the model and the audio, which differs by provider.
fn request_fields(base_url: &str, model: &str) -> &'static [(&'static str, &'static str)] {
    let rest = base_url
        .split_once("://")
        .map_or(base_url, |(_, rest)| rest);
    match rest.split('/').next().unwrap_or_default() {
        // Segments are timed only when asked for; `response_format` is not documented.
        "api.mistral.ai" | "api.eu.mistral.ai" => &[("timestamp_granularities", "segment")],
        "api.scaleway.ai" => &[("response_format", "json")],
        // At OpenAI only the Whisper models return timed segments; the others take `json` alone.
        "api.openai.com" | "eu.api.openai.com" if !model.starts_with("whisper") => {
            &[("response_format", "json")]
        }
        _ => &[("response_format", "verbose_json")],
    }
}

/// 16 kHz mono 16-bit PCM WAV of `samples`.
pub(crate) fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let data_len = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX);
    let mut wav = Vec::with_capacity(44 + samples.len() * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&data_len.saturating_add(36).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&STT_SAMPLE_RATE_HZ.to_le_bytes());
    wav.extend_from_slice(&(STT_SAMPLE_RATE_HZ * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        let pcm = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }
    wav
}

/// The multipart body and its boundary. The boundary is derived from the audio's digest, so it
/// cannot be known to collide with the audio it delimits.
fn multipart(model: &str, fields: &[(&str, &str)], wav: &[u8]) -> (String, Vec<u8>) {
    let boundary = format!(
        "followgrid{}",
        &hex_lower(Sha256::digest(wav).as_slice())[..32]
    );
    let mut body = Vec::with_capacity(wav.len() + 512);
    for (name, value) in std::iter::once(&("model", model)).chain(fields) {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (boundary, body)
}

pub(crate) fn seconds_to_ms(seconds: f64) -> i64 {
    (seconds * 1_000.0).round().max(0.0) as i64
}

impl SttProvider for OpenAiCompatSttProvider {
    fn name(&self) -> &'static str {
        "openai-compatible-stt"
    }

    fn transcribe(&self, request: &SttRequest<'_>) -> Result<Vec<TranscriptSegment>> {
        if request.samples.is_empty() {
            return Ok(Vec::new());
        }
        // The model goes into a multipart field: a line break would add fields of its own.
        if self.model.contains(['\r', '\n']) {
            return Err(AiError::InvalidConfig("the STT model must be one line").into());
        }
        let key = self.secrets.api_key()?;
        let wav = wav_bytes(request.samples);
        let fields = request_fields(&self.base_url, &self.model);
        let (boundary, body) = multipart(&self.model, fields, &wav);
        let headers = [
            ("Authorization".to_owned(), format!("Bearer {key}")),
            (
                "Content-Type".to_owned(),
                format!("multipart/form-data; boundary={boundary}"),
            ),
        ];
        let url = format!("{}/audio/transcriptions", self.base_url);
        // Transport errors (including a Local Strict refusal) pass through untouched.
        let response = self.transport.post_bytes(&url, &headers, &body)?;
        if !(200..300).contains(&response.status) {
            return Err(status_error(response.status, &response.body).into());
        }
        let parsed: Transcription = serde_json::from_str(&response.body)
            .map_err(|e| AiError::BadResponse(format!("invalid transcription JSON: {e}")))?;

        let make = |start_ms: i64, end_ms: i64, text: &str| {
            TranscriptSegment::new(
                request.meeting_id.clone(),
                request.source,
                request.offset_ms + start_ms,
                request.offset_ms + end_ms.max(start_ms),
                text.trim().to_owned(),
                None,
            )
        };
        let mut segments = Vec::new();
        for s in parsed.segments.iter().filter(|s| !s.text.trim().is_empty()) {
            segments.push(make(seconds_to_ms(s.start), seconds_to_ms(s.end), &s.text)?);
        }
        if parsed.segments.is_empty() && !parsed.text.trim().is_empty() {
            let duration_ms = i64::try_from(request.samples.len() as u64 * 1_000)
                .unwrap_or(i64::MAX)
                / i64::from(STT_SAMPLE_RATE_HZ);
            segments.push(make(0, duration_ms, &parsed.text)?);
        }
        Ok(segments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use followgrid_domain::{
        AudioSource, DomainError, HttpResponse, MeetingId, PolicyProvider, RetentionPolicy,
    };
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

    type Sent = (String, Vec<(String, String)>, Vec<u8>);

    struct Fake {
        reply: HttpResponse,
        seen: Mutex<Vec<Sent>>,
    }

    impl Fake {
        fn replying(status: u16, body: &str) -> Arc<Self> {
            Arc::new(Self {
                reply: HttpResponse {
                    status,
                    body: body.into(),
                },
                seen: Mutex::default(),
            })
        }
    }

    impl NetworkTransport for Fake {
        fn post_json(&self, _: &str, _: &[(String, String)], _: &str) -> Result<HttpResponse> {
            unreachable!("speech uploads use post_bytes")
        }

        fn post_bytes(
            &self,
            url: &str,
            headers: &[(String, String)],
            body: &[u8],
        ) -> Result<HttpResponse> {
            self.seen
                .lock()
                .unwrap()
                .push((url.into(), headers.to_vec(), body.to_vec()));
            Ok(self.reply.clone())
        }
    }

    fn provider(
        fake: &Arc<Fake>,
        strict: bool,
        secrets: impl SecretProvider + 'static,
    ) -> OpenAiCompatSttProvider {
        let guarded = Arc::new(GuardedTransport::new(
            Arc::new(Strict(strict)),
            fake.clone(),
        ));
        OpenAiCompatSttProvider::new("https://host/v1/", "whisper-1", Arc::new(secrets), guarded)
    }

    fn key() -> impl SecretProvider + 'static {
        || Ok("sk-secret".to_owned())
    }

    fn run(p: &OpenAiCompatSttProvider, samples: &[f32]) -> Result<Vec<TranscriptSegment>> {
        let id = MeetingId::new("m1").unwrap();
        p.transcribe(&SttRequest {
            meeting_id: &id,
            source: AudioSource::System,
            offset_ms: 10_000,
            samples,
        })
    }

    #[test]
    fn wav_has_a_pcm_header_and_clamped_samples() {
        let wav = wav_bytes(&[0.0, 1.0, -1.0, 2.0]);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 36 + 8);
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 8);
        let pcm: Vec<i16> = wav[44..]
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        assert_eq!(pcm, [0, 32_767, -32_767, 32_767]);
    }

    #[test]
    fn the_request_is_a_multipart_upload_with_the_key() {
        let fake = Fake::replying(200, r#"{"text":"hi"}"#);
        run(&provider(&fake, false, key()), &[0.25; 160]).unwrap();

        let seen = fake.seen.lock().unwrap();
        let (url, headers, body) = &seen[0];
        assert_eq!(url, "https://host/v1/audio/transcriptions");
        assert!(headers.contains(&("Authorization".into(), "Bearer sk-secret".into())));
        let content_type = &headers.iter().find(|(n, _)| n == "Content-Type").unwrap().1;
        let boundary = content_type
            .strip_prefix("multipart/form-data; boundary=")
            .unwrap();
        let text = String::from_utf8_lossy(body);
        assert!(text.starts_with(&format!("--{boundary}\r\n")));
        assert!(text.ends_with(&format!("\r\n--{boundary}--\r\n")));
        assert!(text.contains("name=\"model\"\r\n\r\nwhisper-1\r\n"));
        assert!(text.contains("name=\"response_format\"\r\n\r\nverbose_json\r\n"));
        assert!(text.contains("name=\"file\"; filename=\"audio.wav\""));
        assert!(body.windows(4).any(|w| w == b"RIFF"));
    }

    #[test]
    fn each_provider_is_asked_in_its_own_way() {
        let fields = |url: &str, model: &str| {
            let fake = Fake::replying(200, r#"{"text":"hi"}"#);
            let guarded = Arc::new(GuardedTransport::new(Arc::new(Strict(false)), fake.clone()));
            let p = OpenAiCompatSttProvider::new(url, model, Arc::new(key()), guarded);
            run(&p, &[0.0; 160]).unwrap();
            let seen = fake.seen.lock().unwrap();
            let body = String::from_utf8_lossy(&seen[0].2).into_owned();
            ["response_format", "timestamp_granularities"].map(|name| {
                body.split_once(&format!("name=\"{name}\"\r\n\r\n"))
                    .and_then(|(_, rest)| rest.split_once("\r\n"))
                    .map(|(value, _)| value.to_owned())
            })
        };
        let format = |v: &str| [Some(v.to_owned()), None];
        let openai = "https://api.openai.com/v1";
        assert_eq!(fields(openai, "gpt-transcribe"), format("json"));
        assert_eq!(fields(openai, "gpt-4o-transcribe"), format("json"));
        assert_eq!(fields(openai, "whisper-1"), format("verbose_json"));
        assert_eq!(
            fields("https://api.scaleway.ai/v1", "whisper-large-v3"),
            format("json")
        );
        assert_eq!(
            fields(
                "https://api.eu.mistral.ai/v1",
                "voxtral-mini-transcribe-latest"
            ),
            [None, Some("segment".to_owned())]
        );
        for url in [
            "https://api.groq.com/openai/v1",
            "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1",
            "https://host/v1",
        ] {
            assert_eq!(fields(url, "whisper-large-v3"), format("verbose_json"));
        }
    }

    #[test]
    fn segments_are_placed_from_the_chunk_offset() {
        let reply = r#"{"text":"a b","segments":[
            {"start":0.5,"end":1.25,"text":" a"},
            {"start":2.0,"end":2.0,"text":"  "},
            {"start":3.0,"end":4.0,"text":"b"}]}"#;
        let fake = Fake::replying(200, reply);
        let segments = run(&provider(&fake, false, key()), &[0.0; 16_000]).unwrap();
        let got: Vec<_> = segments
            .iter()
            .map(|s| (s.start_ms, s.end_ms, s.text.as_str(), s.source))
            .collect();
        assert_eq!(
            got,
            [
                (10_500, 11_250, "a", AudioSource::System),
                (13_000, 14_000, "b", AudioSource::System)
            ]
        );
    }

    #[test]
    fn a_reply_with_only_text_spans_the_chunk() {
        let fake = Fake::replying(200, r#"{"text":" hello "}"#);
        let segments = run(&provider(&fake, false, key()), &[0.0; 32_000]).unwrap();
        assert_eq!(segments.len(), 1);
        assert_eq!(
            (
                segments[0].start_ms,
                segments[0].end_ms,
                segments[0].text.as_str()
            ),
            (10_000, 12_000, "hello")
        );
    }

    #[test]
    fn silence_and_empty_input_make_no_segments_or_requests() {
        let fake = Fake::replying(200, r#"{"text":"  ","segments":[]}"#);
        let p = provider(&fake, false, key());
        assert!(run(&p, &[0.0; 16_000]).unwrap().is_empty());
        assert!(run(&p, &[]).unwrap().is_empty());
        assert_eq!(fake.seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn failures_are_typed_and_never_carry_the_key() {
        let fake = Fake::replying(401, r#"{"error":{"message":"bad key sk-secret"}}"#);
        let err = run(&provider(&fake, false, key()), &[0.0; 160]).unwrap_err();
        assert!(matches!(&err, DomainError::Provider(m) if m.contains("401")));
        assert!(!err.to_string().contains("sk-secret"));

        let fake = Fake::replying(200, "not json");
        assert!(run(&provider(&fake, false, key()), &[0.0; 160]).is_err());
    }

    #[test]
    fn a_missing_key_a_strict_policy_and_a_bad_model_skip_the_network() {
        let fake = Fake::replying(200, "{}");
        let no_key = || Err(AiError::MissingSecret("none".to_owned()));
        assert!(run(&provider(&fake, false, no_key), &[0.0; 160]).is_err());

        let err = run(&provider(&fake, true, key()), &[0.0; 160]).unwrap_err();
        assert_eq!(err, DomainError::LocalStrictViolation);

        let guarded = Arc::new(GuardedTransport::new(Arc::new(Strict(false)), fake.clone()));
        let bad =
            OpenAiCompatSttProvider::new("https://host/v1", "m\r\nx", Arc::new(key()), guarded);
        assert!(run(&bad, &[0.0; 160]).is_err());
        assert!(fake.seen.lock().unwrap().is_empty());
    }

    #[test]
    fn debug_output_redacts_the_key() {
        let fake = Fake::replying(200, "{}");
        let shown = format!("{:?}", provider(&fake, false, key()));
        assert!(shown.contains("<redacted>") && !shown.contains("sk-secret"));
    }
}
