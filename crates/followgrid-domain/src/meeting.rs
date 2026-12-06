//! Réunions, transcription et notes hybrides.

use crate::error::{DomainError, Result};
use crate::ids::MeetingId;
use crate::retention::RetentionPolicy;

/// Canal audio d'origine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioSource {
    /// Microphone de l'utilisateur (canal `me`).
    Mic,
    /// Audio système (canal `others`).
    System,
}

impl AudioSource {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mic => "me",
            Self::System => "others",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "me" => Ok(Self::Mic),
            "others" => Ok(Self::System),
            other => Err(DomainError::InvalidValue {
                field: "audio_source",
                value: other.to_owned(),
            }),
        }
    }
}

/// État du cycle de vie d'une réunion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeetingStatus {
    Recording,
    /// Stopped; the call is being handed to the transcription.
    Processing,
    /// The transcript is being decoded, or waits to resume after a quit.
    Preparing,
    Ready,
    Failed,
}

impl MeetingStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recording => "recording",
            Self::Processing => "processing",
            Self::Preparing => "preparing",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "recording" => Ok(Self::Recording),
            "processing" => Ok(Self::Processing),
            "preparing" => Ok(Self::Preparing),
            "ready" => Ok(Self::Ready),
            "failed" => Ok(Self::Failed),
            other => Err(DomainError::InvalidValue {
                field: "meeting_status",
                value: other.to_owned(),
            }),
        }
    }
}

/// What happened to a meeting's transcript, kept so the app says why one is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptState {
    /// Recording, or waiting for its post-call run.
    Pending,
    Done,
    Failed,
    /// No speech provider was there to transcribe it.
    Unavailable,
}

impl TranscriptState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Unavailable => "unavailable",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "pending" => Ok(Self::Pending),
            "done" => Ok(Self::Done),
            "failed" => Ok(Self::Failed),
            "unavailable" => Ok(Self::Unavailable),
            other => Err(DomainError::InvalidValue {
                field: "transcript_state",
                value: other.to_owned(),
            }),
        }
    }
}

/// Why a summary run ended in failure; the provider's own message is never kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryFailure {
    /// The provider did not answer in time.
    Timeout,
    /// The provider refused the key.
    Credentials,
    /// The provider's rate limit was reached.
    RateLimit,
    Other,
}

impl SummaryFailure {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Timeout => "timeout",
            Self::Credentials => "credentials",
            Self::RateLimit => "rate_limit",
            Self::Other => "other",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "timeout" => Ok(Self::Timeout),
            "credentials" => Ok(Self::Credentials),
            "rate_limit" => Ok(Self::RateLimit),
            "other" => Ok(Self::Other),
            other => Err(DomainError::InvalidValue {
                field: "summary_failure",
                value: other.to_owned(),
            }),
        }
    }
}

/// What happened to a meeting's summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryState {
    /// Waits for the transcript, or is being written.
    Pending,
    Done,
    Failed,
    /// No summary engine was configured, or Local Strict forbade it.
    Unavailable,
    /// There was no transcript to summarize.
    Empty,
}

impl SummaryState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Unavailable => "unavailable",
            Self::Empty => "empty",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "pending" => Ok(Self::Pending),
            "done" => Ok(Self::Done),
            "failed" => Ok(Self::Failed),
            "unavailable" => Ok(Self::Unavailable),
            "empty" => Ok(Self::Empty),
            other => Err(DomainError::InvalidValue {
                field: "summary_state",
                value: other.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Meeting {
    pub id: MeetingId,
    pub title: String,
    pub status: MeetingStatus,
    /// Millisecondes epoch Unix (horloge murale), contrairement aux décalages des segments et notes.
    pub started_at_ms: i64,
    /// Millisecondes epoch Unix.
    pub ended_at_ms: Option<i64>,
    pub retention: RetentionPolicy,
    pub transcript_state: TranscriptState,
    pub summary_state: SummaryState,
    /// The transcript was made from the recorded track, so it cannot tell who spoke.
    pub voices_mixed: bool,
    /// Display name of the app whose sound was recorded; `None` for the whole system.
    pub capture_app: Option<String>,
    /// `local`, or `cloud:` and the host of the endpoint, once a transcript was made.
    pub transcript_engine: Option<String>,
    /// Why the summary failed; `None` unless `summary_state` is `Failed`.
    pub summary_failure: Option<SummaryFailure>,
}

impl Meeting {
    #[must_use]
    pub fn start(
        id: MeetingId,
        title: impl Into<String>,
        now_ms: i64,
        retention: RetentionPolicy,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            status: MeetingStatus::Recording,
            started_at_ms: now_ms,
            ended_at_ms: None,
            retention,
            transcript_state: TranscriptState::Pending,
            summary_state: SummaryState::Pending,
            voices_mixed: false,
            capture_app: None,
            transcript_engine: None,
            summary_failure: None,
        }
    }

    /// Termine l'enregistrement et passe en traitement.
    pub fn stop(&mut self, now_ms: i64) -> Result<()> {
        if self.status != MeetingStatus::Recording {
            return Err(DomainError::InvalidValue {
                field: "meeting_status",
                value: self.status.as_str().to_owned(),
            });
        }
        self.ended_at_ms = Some(now_ms);
        self.status = MeetingStatus::Processing;
        Ok(())
    }

    #[must_use]
    pub fn duration_ms(&self) -> i64 {
        self.ended_at_ms.unwrap_or(self.started_at_ms) - self.started_at_ms
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptSegment {
    pub meeting_id: MeetingId,
    pub source: AudioSource,
    /// Décalage en ms depuis le début de l'enregistrement audio.
    pub start_ms: i64,
    /// Décalage en ms depuis le début de l'enregistrement audio.
    pub end_ms: i64,
    pub text: String,
    pub confidence: Option<f32>,
}

impl TranscriptSegment {
    pub fn new(
        meeting_id: MeetingId,
        source: AudioSource,
        start_ms: i64,
        end_ms: i64,
        text: impl Into<String>,
        confidence: Option<f32>,
    ) -> Result<Self> {
        if end_ms < start_ms {
            return Err(DomainError::InvalidValue {
                field: "end_ms",
                value: end_ms.to_string(),
            });
        }
        Ok(Self {
            meeting_id,
            source,
            start_ms,
            end_ms,
            text: text.into(),
            confidence,
        })
    }
}

/// Note hybride : document structuré (JSON) et rendu Markdown.
/// Les notes humaines ne sont jamais écrasées par la synthèse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HybridNote {
    pub meeting_id: MeetingId,
    /// Décalage en ms depuis le début de l'enregistrement audio (et non un horodatage epoch) :
    /// il situe la note dans la lecture et identifie la note au sein de la réunion.
    pub timestamp_ms: i64,
    /// Document ProseMirror sérialisé en JSON.
    pub doc_json: String,
    pub content_md: String,
    /// `None` pour une note ordinaire ; sinon une des [`HybridNote::TAGS`] : un marqueur rapide
    /// (`marker`) ou le type d'une note prise en direct.
    pub tag: Option<String>,
}

impl HybridNote {
    pub fn new(
        meeting_id: MeetingId,
        timestamp_ms: i64,
        doc_json: impl Into<String>,
        content_md: impl Into<String>,
    ) -> Result<Self> {
        if timestamp_ms < 0 {
            return Err(DomainError::InvalidValue {
                field: "timestamp_ms",
                value: timestamp_ms.to_string(),
            });
        }
        let doc_json = doc_json.into();
        if !doc_json.trim_start().starts_with('{') {
            return Err(DomainError::InvalidValue {
                field: "doc_json",
                value: "objet JSON attendu".into(),
            });
        }
        Ok(Self {
            meeting_id,
            timestamp_ms,
            doc_json,
            content_md: content_md.into(),
            tag: None,
        })
    }

    /// Étiquettes connues : un marqueur rapide, ou le type d'une note prise en direct.
    pub const TAGS: [&'static str; 4] = ["marker", "decision", "action", "question"];

    /// Marque la note ; voir [`HybridNote::TAGS`].
    pub fn with_tag(mut self, tag: &str) -> Result<Self> {
        if !Self::TAGS.contains(&tag) {
            return Err(DomainError::InvalidValue {
                field: "tag",
                value: tag.to_owned(),
            });
        }
        self.tag = Some(tag.to_owned());
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id() -> MeetingId {
        MeetingId::new("m1").unwrap()
    }

    #[test]
    fn meeting_lifecycle() {
        let mut m = Meeting::start(id(), "Sync", 1_000, RetentionPolicy::Keep);
        m.stop(5_000).unwrap();
        assert_eq!(m.status, MeetingStatus::Processing);
        assert_eq!(m.duration_ms(), 4_000);
        assert!(m.stop(6_000).is_err());
    }

    #[test]
    fn segment_rejects_inverted_range() {
        assert!(TranscriptSegment::new(id(), AudioSource::Mic, 10, 5, "x", None).is_err());
    }

    #[test]
    fn note_requires_json_object() {
        assert!(HybridNote::new(id(), 0, "oops", "x").is_err());
        assert!(HybridNote::new(id(), 0, "{\"type\":\"doc\"}", "x").is_ok());
    }

    #[test]
    fn note_offset_cannot_be_negative() {
        assert!(HybridNote::new(id(), -1, "{}", "x").is_err());
    }

    #[test]
    fn note_tag_accepts_only_known_tags() {
        let note = || HybridNote::new(id(), 1, "{}", "x").unwrap();
        assert_eq!(note().tag, None);
        for tag in HybridNote::TAGS {
            assert_eq!(note().with_tag(tag).unwrap().tag.as_deref(), Some(tag));
        }
        assert!(note().with_tag("").is_err());
        assert!(note().with_tag("Marker ").is_err());
        assert!(note().with_tag("Decision").is_err());
        assert!(note().with_tag("important").is_err());
    }

    #[test]
    fn source_round_trip() {
        for s in [AudioSource::Mic, AudioSource::System] {
            assert_eq!(AudioSource::parse(s.as_str()).unwrap(), s);
        }
    }
}
