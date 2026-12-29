//! Bring-your-own-key speech-to-text through Gemini's `generateContent`, which its
//! OpenAI-compatible layer does not offer. The audio goes inline and the reply gives one time
//! per word, grouped here into segments.

use crate::byok::{SecretProvider, status_error};
use crate::byok_stt::{seconds_to_ms, wav_bytes};
use crate::error::AiError;
use crate::router::GuardedTransport;
use crate::stt::STT_SAMPLE_RATE_HZ;
use base64::Engine as _;
use followgrid_domain::{NetworkTransport, Result, SttProvider, SttRequest, TranscriptSegment};
use serde::Deserialize;
use std::fmt;
use std::sync::Arc;

/// A silence this long between two words starts a new segment.
const PAUSE_MS: i64 = 1_000;
/// A segment this long ends at the next word, punctuated or not.
const LONGEST_MS: i64 = 15_000;

#[derive(Deserialize)]
struct Reply {
    #[serde(default)]
    candidates: Vec<Candidate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    content: Option<Content>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    parts: Vec<Part>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    audio_transcription: Option<Transcription>,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct Transcription {
    #[serde(default)]
    text: String,
    #[serde(default)]
    words: Vec<Word>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Word {
    #[serde(default)]
    word: String,
    /// Seconds with an `s` suffix, for example `0.100s`.
    start_offset: Option<String>,
    end_offset: Option<String>,
}

fn offset_ms(offset: Option<&str>) -> Option<i64> {
    offset?
        .strip_suffix('s')?
        .parse::<f64>()
        .ok()
        .map(seconds_to_ms)
}

/// `(start, end, text)` in milliseconds from the start of the chunk: one segment per sentence,
/// cut at a pause or when it grows long.
fn group(words: &[Word]) -> Vec<(i64, i64, String)> {
    let mut segments: Vec<(i64, i64, String)> = Vec::new();
    let mut open = false;
    for word in words {
        let text = word.word.trim();
        if text.is_empty() {
            continue;
        }
        let previous_end = segments.last().map_or(0, |s| s.1);
        let start = offset_ms(word.start_offset.as_deref()).unwrap_or(previous_end);
        let end = offset_ms(word.end_offset.as_deref())
            .unwrap_or(start)
            .max(start);
        match segments.last_mut() {
            Some(last) if open && start - last.1 < PAUSE_MS && start - last.0 < LONGEST_MS => {
                last.1 = end;
                last.2.push(' ');
                last.2.push_str(text);
            }
            _ => segments.push((start, end, text.to_owned())),
        }
        open = !text.ends_with(['.', '!', '?', '…']);
    }
    segments
}

pub struct GeminiSttProvider {
    base_url: String,
    model: String,
    secrets: Arc<dyn SecretProvider>,
    transport: Arc<GuardedTransport>,
}

impl GeminiSttProvider {
    /// `base_url` is the API root, with or without the OpenAI-compatible `/openai` suffix.
    #[must_use]
    pub fn new(
        base_url: impl Into<String>,
        model: impl Into<String>,
        secrets: Arc<dyn SecretProvider>,
        transport: Arc<GuardedTransport>,
    ) -> Self {
        let base_url: String = base_url.into();
        let root = base_url.trim_end_matches('/');
        Self {
            base_url: root.strip_suffix("/openai").unwrap_or(root).to_owned(),
            model: model.into(),
            secrets,
            transport,
        }
    }
}

// Hand-written so neither the key source nor the key can reach logs.
impl fmt::Debug for GeminiSttProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeminiSttProvider")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl SttProvider for GeminiSttProvider {
    fn name(&self) -> &'static str {
        "gemini-stt"
    }

    fn transcribe(&self, request: &SttRequest<'_>) -> Result<Vec<TranscriptSegment>> {
        if request.samples.is_empty() {
            return Ok(Vec::new());
        }
        // The model is part of the path: nothing in it may change which URL is called.
        if !self
            .model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
        {
            return Err(AiError::InvalidConfig("the STT model is not a model id").into());
        }
        let key = self.secrets.api_key()?;
        let data = base64::engine::general_purpose::STANDARD.encode(wav_bytes(request.samples));
        let body = serde_json::json!({
            "contents": [{"parts": [{"inlineData": {"mimeType": "audio/wav", "data": data}}]}],
            "generationConfig": {"audioTranscriptionConfig": {"wordTimestamp": true}},
        })
        .to_string();
        // The key travels in a header, never in the URL.
        let headers = [
            ("x-goog-api-key".to_owned(), key.clone()),
            ("Content-Type".to_owned(), "application/json".to_owned()),
        ];
        let url = format!("{}/models/{}:generateContent", self.base_url, self.model);
        // Transport errors (including a Local Strict refusal) pass through untouched.
        let response = self.transport.post_json(&url, &headers, &body)?;
        if !(200..300).contains(&response.status) {
            let reply = response.body.replace(&key, "<redacted>");
            return Err(status_error(response.status, &reply).into());
        }
        let reply: Reply = serde_json::from_str(&response.body)
            .map_err(|e| AiError::BadResponse(format!("invalid transcription JSON: {e}")))?;
        // A refused or cut-off reply fails the run, which keeps the audio: an empty or partial
        // transcript would lose speech without a word.
        let candidate = reply
            .candidates
            .into_iter()
            .next()
            .ok_or_else(|| AiError::BadResponse("no transcription in the reply".into()))?;
        if let Some(reason) = candidate.finish_reason.filter(|r| r != "STOP") {
            return Err(AiError::BadResponse(format!(
                "the transcription stopped early: {}",
                reason.chars().take(40).collect::<String>()
            ))
            .into());
        }
        let parts = candidate.content.map(|c| c.parts).unwrap_or_default();
        if parts.iter().all(|p| p.audio_transcription.is_none())
            && parts.iter().any(|p| !p.text.trim().is_empty())
        {
            return Err(AiError::BadResponse("this model does not transcribe".into()).into());
        }

        let duration_ms = i64::try_from(request.samples.len() as u64 * 1_000)
            .unwrap_or(i64::MAX)
            / i64::from(STT_SAMPLE_RATE_HZ);
        let mut segments = Vec::new();
        for transcription in parts.into_iter().filter_map(|p| p.audio_transcription) {
            let mut timed = group(&transcription.words);
            if timed.is_empty() && !transcription.text.trim().is_empty() {
                timed.push((0, duration_ms, transcription.text.trim().to_owned()));
            }
            for (start, end, text) in timed {
                segments.push(TranscriptSegment::new(
                    request.meeting_id.clone(),
                    request.source,
                    request.offset_ms + start,
                    request.offset_ms + end,
                    text,
                    None,
                )?);
            }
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

    const URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai";

    struct Strict(bool);

    impl PolicyProvider for Strict {
        fn retention_policy(&self) -> RetentionPolicy {
            RetentionPolicy::Keep
        }
        fn local_strict(&self) -> bool {
            self.0
        }
    }

    type Sent = (String, Vec<(String, String)>, String);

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
        fn post_json(
            &self,
            url: &str,
            headers: &[(String, String)],
            body: &str,
        ) -> Result<HttpResponse> {
            self.seen
                .lock()
                .unwrap()
                .push((url.into(), headers.to_vec(), body.into()));
            Ok(self.reply.clone())
        }
    }

    fn provider(fake: &Arc<Fake>, strict: bool, model: &str) -> GeminiSttProvider {
        let guarded = Arc::new(GuardedTransport::new(
            Arc::new(Strict(strict)),
            fake.clone(),
        ));
        let key = || Ok("AIza-secret".to_owned());
        GeminiSttProvider::new(URL, model, Arc::new(key), guarded)
    }

    fn run(p: &GeminiSttProvider, samples: &[f32]) -> Result<Vec<TranscriptSegment>> {
        let id = MeetingId::new("m1").unwrap();
        p.transcribe(&SttRequest {
            meeting_id: &id,
            source: AudioSource::System,
            offset_ms: 10_000,
            samples,
        })
    }

    /// The reply shape of the transcription guide.
    fn reply(transcription: &str) -> String {
        format!(
            r#"{{"candidates":[{{"content":{{"parts":[{{"audioTranscription":{transcription}}}],"role":"model"}},"finishReason":"STOP"}}]}}"#
        )
    }

    fn timed(segments: &[TranscriptSegment]) -> Vec<(i64, i64, &str)> {
        segments
            .iter()
            .map(|s| (s.start_ms, s.end_ms, s.text.as_str()))
            .collect()
    }

    #[test]
    fn the_key_is_a_header_and_the_audio_goes_inline() {
        let fake = Fake::replying(200, &reply(r#"{"text":"hi","languageCode":"en"}"#));
        // The longest chunk the chunker makes.
        run(
            &provider(&fake, false, "gemini-transcribe-1"),
            &vec![0.25; 40 * 16_000],
        )
        .unwrap();

        let seen = fake.seen.lock().unwrap();
        let (url, headers, body) = &seen[0];
        assert_eq!(
            url,
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-transcribe-1:generateContent"
        );
        assert!(headers.contains(&("x-goog-api-key".into(), "AIza-secret".into())));
        assert!(!body.contains("AIza-secret"));
        let sent: serde_json::Value = serde_json::from_str(body).unwrap();
        let inline = &sent["contents"][0]["parts"][0]["inlineData"];
        assert_eq!(inline["mimeType"], "audio/wav");
        assert!(inline["data"].as_str().unwrap().starts_with("UklGR"));
        assert_eq!(
            sent["generationConfig"]["audioTranscriptionConfig"]["wordTimestamp"],
            true
        );
        // Far under the 20 MB an inline request may weigh.
        assert!(body.len() < 2_000_000, "{}", body.len());
    }

    #[test]
    fn words_become_one_segment_per_sentence_or_pause() {
        let word = |w: &str, start: &str, end: &str| {
            format!(r#"{{"word":"{w}","startOffset":"{start}","endOffset":"{end}"}}"#)
        };
        let words = [
            word("Bonjour", "0.100s", "0.500s"),
            word("à", "0.600s", "0.700s"),
            word("tous.", "0.700s", "1.200s"),
            word("On", "1.300s", "1.500s"),
            word("commence", "1.500s", "2s"),
            word("ici", "4s", "4.400s"),
        ]
        .join(",");
        let fake = Fake::replying(
            200,
            &reply(&format!(r#"{{"text":"x","words":[{words}]}}"#)),
        );
        let segments = run(&provider(&fake, false, "gemini-transcribe-1"), &[0.0; 160]).unwrap();
        assert_eq!(
            timed(&segments),
            [
                (10_100, 11_200, "Bonjour à tous."),
                (11_300, 12_000, "On commence"),
                (14_000, 14_400, "ici"),
            ]
        );
    }

    #[test]
    fn text_without_words_spans_the_chunk_and_silence_makes_nothing() {
        let fake = Fake::replying(200, &reply(r#"{"text":" hello "}"#));
        let segments = run(&provider(&fake, false, "gemini-transcribe-1"), &[0.0; 32_000]).unwrap();
        assert_eq!(timed(&segments), [(10_000, 12_000, "hello")]);

        let fake = Fake::replying(200, r#"{"candidates":[{"finishReason":"STOP"}]}"#);
        let segments = run(&provider(&fake, false, "gemini-transcribe-1"), &[0.0; 160]).unwrap();
        assert!(segments.is_empty());
    }

    #[test]
    fn a_refused_cut_off_or_chat_reply_is_an_error_without_the_key() {
        for body in [
            r#"{"promptFeedback":{"blockReason":"OTHER"}}"#,
            r#"{"candidates":[{"finishReason":"MAX_TOKENS"}]}"#,
            r#"{"candidates":[{"content":{"parts":[{"text":"I hear..."}]},"finishReason":"STOP"}]}"#,
            "not json",
        ] {
            let fake = Fake::replying(200, body);
            let p = provider(&fake, false, "gemini-transcribe-1");
            assert!(run(&p, &[0.0; 160]).is_err(), "{body}");
        }
        let fake = Fake::replying(400, r#"{"error":{"message":"bad AIza-secret"}}"#);
        let err = run(&provider(&fake, false, "gemini-transcribe-1"), &[0.0; 160]).unwrap_err();
        assert!(!err.to_string().contains("AIza-secret"), "{err}");
    }

    #[test]
    fn local_strict_and_a_model_that_would_change_the_url_skip_the_network() {
        let fake = Fake::replying(200, "{}");
        let err = run(&provider(&fake, true, "gemini-transcribe-1"), &[0.0; 160]).unwrap_err();
        assert_eq!(err, DomainError::LocalStrictViolation);
        assert!(run(&provider(&fake, false, "../x?key=1"), &[0.0; 160]).is_err());
        assert!(fake.seen.lock().unwrap().is_empty());
    }
}
