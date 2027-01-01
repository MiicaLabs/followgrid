use followgrid_domain::{
    ActionCard, ActionState, AudioSource, ExportLanguage, ExportOptions, HybridNote, Meeting,
    MeetingStatus, SummaryFailure, SummaryState, TranscriptSegment, TranscriptState,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The language of the headings in an exported file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ExportLanguageDto {
    En,
    Fr,
}

/// The file formats an export can be saved as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormatDto {
    Md,
    Pdf,
    Docx,
}

/// What a Markdown export holds; a missing field keeps the plain export's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct ExportOptionsDto {
    pub summary: bool,
    pub notes: bool,
    /// The approved and executed action cards, by title.
    pub actions: bool,
    /// Play links and clock times.
    pub timestamps: bool,
    pub transcript: bool,
    /// Marks the summary heading as written by a model.
    pub mark_ai: bool,
    pub language: ExportLanguageDto,
}

impl Default for ExportOptionsDto {
    fn default() -> Self {
        ExportOptions::default().into()
    }
}

impl From<ExportOptions> for ExportOptionsDto {
    fn from(options: ExportOptions) -> Self {
        Self {
            summary: options.summary,
            notes: options.notes,
            actions: options.actions,
            timestamps: options.timestamps,
            transcript: options.transcript,
            mark_ai: options.mark_ai,
            language: match options.language {
                ExportLanguage::En => ExportLanguageDto::En,
                ExportLanguage::Fr => ExportLanguageDto::Fr,
            },
        }
    }
}

impl From<ExportOptionsDto> for ExportOptions {
    fn from(options: ExportOptionsDto) -> Self {
        Self {
            summary: options.summary,
            notes: options.notes,
            actions: options.actions,
            timestamps: options.timestamps,
            transcript: options.transcript,
            mark_ai: options.mark_ai,
            language: match options.language {
                ExportLanguageDto::En => ExportLanguage::En,
                ExportLanguageDto::Fr => ExportLanguage::Fr,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AudioSourceDto {
    Mic,
    System,
}

impl From<AudioSource> for AudioSourceDto {
    fn from(value: AudioSource) -> Self {
        match value {
            AudioSource::Mic => Self::Mic,
            AudioSource::System => Self::System,
        }
    }
}

impl From<AudioSourceDto> for AudioSource {
    fn from(value: AudioSourceDto) -> Self {
        match value {
            AudioSourceDto::Mic => Self::Mic,
            AudioSourceDto::System => Self::System,
        }
    }
}

/// Permission système dont l'app a besoin pour capter l'audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKindDto {
    Microphone,
    SystemAudio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PermissionStatusDto {
    Granted,
    Denied,
    NotDetermined,
    /// Permission inexistante ou impossible à lire sur cette plateforme.
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PermissionDto {
    pub kind: PermissionKindDto,
    pub status: PermissionStatusDto,
    /// Lien vers le volet des réglages système, absent quand la plateforme n'en a pas.
    pub settings_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AudioSettingsDto {
    /// `keep`, `days:<n>` ou `zero_audio`.
    pub retention: String,
    pub budget_gb: Option<u32>,
}

/// Une application dont le son peut être enregistré seul.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AudioAppDto {
    /// Identifiant stable : l'identifiant de bundle (macOS) ou le nom de l'exécutable (Windows).
    pub id: String,
    pub name: String,
}

/// Applications qui jouent du son et choix enregistré (absent : tout le système).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AudioAppsDto {
    pub apps: Vec<AudioAppDto>,
    pub selected: Option<String>,
}

/// Moteurs IA, Local Strict et point d'accès BYOK. La clé n'y figure jamais : seule sa présence
/// est indiquée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AiSettingsDto {
    /// `local`, `cloud` ou `off`.
    pub speech_engine: String,
    /// `off` ou `cloud`.
    pub summary_engine: String,
    /// `auto`, `fr` ou `en`.
    pub summary_language: String,
    /// Rien ne quitte le poste, sauf un téléchargement de modèle lancé par l'utilisateur.
    pub local_strict: bool,
    /// Point d'accès et modèle du compte rendu.
    pub base_url: Option<String>,
    pub model: Option<String>,
    /// Point d'accès et modèle de la transcription cloud.
    pub stt_base_url: Option<String>,
    pub stt_model: Option<String>,
    pub key_stored: bool,
    pub stt_key_stored: bool,
}

/// Un modèle du catalogue et son état sur ce poste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelDto {
    pub id: String,
    /// `stt`, `embeddings` ou `llm`.
    pub family: String,
    pub name: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub min_ram_gb: u32,
    pub license: String,
    /// Le plus grand modèle de sa famille que la mémoire de ce poste permet de faire tourner.
    pub recommended: bool,
    /// Installé et vérifié : sa signature et ses empreintes ont été contrôlées.
    pub installed: bool,
    /// Installé, mais aucun modèle de sa famille n'a pu être chargé : il ne sert à rien tant que
    /// la cause n'est pas corrigée (fichiers abîmés, runtime incompatible).
    pub load_failed: bool,
    /// Un téléchargement de ce modèle est en cours.
    pub installing: bool,
    /// Octets déjà reçus d'une installation interrompue, repris au prochain essai.
    #[ts(type = "number")]
    pub downloaded_bytes: u64,
}

/// Étape d'une installation de modèle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ModelStateDto {
    Downloading,
    Verifying,
    Installed,
    Failed,
    Cancelled,
}

/// Clé d'API envoyée par l'interface. `Command` dérive `Debug` : le masquage ici empêche
/// la clé d'atteindre un journal par un `{:?}`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Accès explicite, pour que chaque usage du texte en clair reste repérable.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MeetingStatusDto {
    Recording,
    Processing,
    Preparing,
    Ready,
    Failed,
}

impl From<MeetingStatus> for MeetingStatusDto {
    fn from(value: MeetingStatus) -> Self {
        match value {
            MeetingStatus::Recording => Self::Recording,
            MeetingStatus::Processing => Self::Processing,
            MeetingStatus::Preparing => Self::Preparing,
            MeetingStatus::Ready => Self::Ready,
            MeetingStatus::Failed => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptStateDto {
    Pending,
    Done,
    Failed,
    Unavailable,
}

impl From<TranscriptState> for TranscriptStateDto {
    fn from(value: TranscriptState) -> Self {
        match value {
            TranscriptState::Pending => Self::Pending,
            TranscriptState::Done => Self::Done,
            TranscriptState::Failed => Self::Failed,
            TranscriptState::Unavailable => Self::Unavailable,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SummaryStateDto {
    Pending,
    Done,
    Failed,
    Unavailable,
    Empty,
}

impl From<SummaryState> for SummaryStateDto {
    fn from(value: SummaryState) -> Self {
        match value {
            SummaryState::Pending => Self::Pending,
            SummaryState::Done => Self::Done,
            SummaryState::Failed => Self::Failed,
            SummaryState::Unavailable => Self::Unavailable,
            SummaryState::Empty => Self::Empty,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SummaryFailureDto {
    Timeout,
    Credentials,
    RateLimit,
    Other,
}

impl From<SummaryFailure> for SummaryFailureDto {
    fn from(value: SummaryFailure) -> Self {
        match value {
            SummaryFailure::Timeout => Self::Timeout,
            SummaryFailure::Credentials => Self::Credentials,
            SummaryFailure::RateLimit => Self::RateLimit,
            SummaryFailure::Other => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ActionStateDto {
    Draft,
    PendingReview,
    Approved,
    Executed,
    Rejected,
    Failed,
}

impl From<ActionState> for ActionStateDto {
    fn from(value: ActionState) -> Self {
        match value {
            ActionState::Draft => Self::Draft,
            ActionState::PendingReview => Self::PendingReview,
            ActionState::Approved => Self::Approved,
            ActionState::Executed => Self::Executed,
            ActionState::Rejected => Self::Rejected,
            ActionState::Failed => Self::Failed,
        }
    }
}

/// La réunion en cours d'enregistrement, pour une fenêtre qui s'ouvre après son début.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct CaptureDto {
    pub meeting: MeetingDto,
    pub paused: bool,
    /// Durée enregistrée en ms, pauses exclues.
    #[ts(type = "number")]
    pub elapsed_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct MeetingDto {
    pub id: String,
    pub title: String,
    pub status: MeetingStatusDto,
    /// Millisecondes epoch Unix.
    #[ts(type = "number")]
    pub started_at_ms: i64,
    /// Millisecondes epoch Unix.
    #[ts(type = "number | null")]
    pub ended_at_ms: Option<i64>,
    pub transcript_state: TranscriptStateDto,
    pub summary_state: SummaryStateDto,
    /// The transcript was made from the recorded track: its lines are not told apart by speaker.
    pub voices_mixed: bool,
    /// The app whose sound was recorded; `None` when the whole system was.
    pub capture_app: Option<String>,
    /// `local`, or `cloud:` and the host of the endpoint, for a transcript already made.
    pub transcript_engine: Option<String>,
    /// Why the summary failed, while its state is `failed`; `None` otherwise.
    pub summary_failure: Option<SummaryFailureDto>,
    /// Where the post-call work stands, for a meeting being prepared; `None` otherwise.
    pub preparation: Option<PreparationDto>,
}

/// The step of the post-call work, in the order they run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PreparationStageDto {
    Transcribing,
    Summarizing,
    Indexing,
}

/// Progress of the post-call work. The counts are those of the transcription, over both channels,
/// in milliseconds of recorded audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PreparationDto {
    pub stage: PreparationStageDto,
    #[ts(type = "number")]
    pub done_ms: i64,
    #[ts(type = "number")]
    pub total_ms: i64,
    /// Estimated time left of the transcription, from the rate of the current run; `None` until
    /// its first chunk is decoded and after the transcription.
    #[ts(type = "number | null")]
    pub eta_ms: Option<i64>,
}

impl From<&Meeting> for MeetingDto {
    fn from(m: &Meeting) -> Self {
        Self {
            id: m.id.to_string(),
            title: m.title.clone(),
            status: m.status.into(),
            started_at_ms: m.started_at_ms,
            ended_at_ms: m.ended_at_ms,
            transcript_state: m.transcript_state.into(),
            summary_state: m.summary_state.into(),
            voices_mixed: m.voices_mixed,
            capture_app: m.capture_app.clone(),
            transcript_engine: m.transcript_engine.clone(),
            summary_failure: m.summary_failure.map(Into::into),
            preparation: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ActionCardDto {
    pub id: String,
    pub meeting_id: String,
    pub kind: String,
    pub state: ActionStateDto,
    pub title: String,
    pub payload_json: String,
    pub source_quote: Option<String>,
    pub last_error: Option<String>,
}

impl From<&ActionCard> for ActionCardDto {
    fn from(c: &ActionCard) -> Self {
        Self {
            id: c.id.to_string(),
            meeting_id: c.meeting_id.to_string(),
            kind: c.kind.as_str().to_owned(),
            state: c.state.into(),
            title: c.title.clone(),
            payload_json: c.payload_json.clone(),
            source_quote: c.source_quote.clone(),
            last_error: c.last_error.clone(),
        }
    }
}

/// Une note de réunion telle que stockée.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct NoteDto {
    /// Décalage en ms depuis le début de l'enregistrement audio (pas un horodatage epoch).
    #[ts(type = "number")]
    pub timestamp_ms: i64,
    /// `None` pour une note ordinaire, `"marker"` pour un marqueur rapide, `"decision"`,
    /// `"action"` ou `"question"` pour le type d'une note prise en direct.
    #[ts(type = "string | null")]
    pub tag: Option<String>,
    pub doc_json: String,
    pub content_md: String,
}

impl From<&HybridNote> for NoteDto {
    fn from(n: &HybridNote) -> Self {
        Self {
            timestamp_ms: n.timestamp_ms,
            tag: n.tag.clone(),
            doc_json: n.doc_json.clone(),
            content_md: n.content_md.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct SearchHitDto {
    pub meeting_id: String,
    pub title: String,
    pub source_type: String,
    /// Décalage en ms depuis le début de l'enregistrement audio (pas un horodatage epoch).
    #[ts(type = "number")]
    pub timestamp_ms: i64,
    pub snippet: String,
}

/// Ce qu'un effacement de réunion a supprimé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeletionSummaryDto {
    pub segments: u32,
    pub notes: u32,
    pub action_cards: u32,
    pub audio_refs: u32,
    pub outbox_entries: u32,
    pub vectors: u32,
    pub blobs_removed: u32,
    #[ts(type = "number")]
    pub bytes_freed: u64,
}

/// Condition dégradée que l'interface peut afficher (le daemon survit mais fonctionne
/// avec moins de capacités). `code` est stable et destiné au code ; `message` à l'humain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Warning {
    pub code: String,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use followgrid_domain::{ActionCardId, ActionKind, ActionOrigin, MeetingId};

    #[test]
    fn an_action_card_dto_carries_the_payload() {
        let card = ActionCard::new_draft(
            ActionCardId::new("a1").unwrap(),
            MeetingId::new("m1").unwrap(),
            ActionKind::Webhook,
            ActionOrigin::Mcp,
            "Ping",
            r#"{"url":"https://example.com"}"#,
        );
        assert_eq!(
            ActionCardDto::from(&card).payload_json,
            r#"{"url":"https://example.com"}"#
        );
    }
}

/// A place in the meeting a summary entry comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CitationDto {
    /// `"segment"` or `"note"`.
    pub kind: String,
    /// The segment's start or the note's timestamp, in ms from the start of the audio recording.
    #[ts(type = "number")]
    pub at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SummaryItemDto {
    pub text: String,
    pub citations: Vec<CitationDto>,
    /// Written by the user as a marker in their notes, not by the model.
    pub noted: bool,
}

/// The latest version of a meeting's post-call summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MeetingSummaryDto {
    pub version: u32,
    /// Epoch milliseconds.
    #[ts(type = "number")]
    pub created_at_ms: i64,
    pub model: String,
    /// The transcript was trimmed to fit the request.
    pub truncated: bool,
    pub overview: String,
    pub decisions: Vec<SummaryItemDto>,
    pub action_items: Vec<SummaryItemDto>,
    pub open_questions: Vec<SummaryItemDto>,
}

/// A transcript line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SegmentDto {
    pub source: AudioSourceDto,
    /// Offsets in ms from the start of the audio recording, like notes and citations.
    #[ts(type = "number")]
    pub start_ms: i64,
    #[ts(type = "number")]
    pub end_ms: i64,
    pub text: String,
}

impl From<&TranscriptSegment> for SegmentDto {
    fn from(s: &TranscriptSegment) -> Self {
        Self {
            source: s.source.into(),
            start_ms: s.start_ms,
            end_ms: s.end_ms,
            text: s.text.clone(),
        }
    }
}

#[cfg(test)]
mod export_options_tests {
    use super::*;

    #[test]
    fn missing_fields_keep_the_plain_export_and_an_unknown_language_is_refused() {
        let options: ExportOptionsDto =
            serde_json::from_str(r#"{"actions":true,"language":"fr"}"#).unwrap();
        let plain = ExportOptionsDto::default();
        assert!(options.actions && options.language == ExportLanguageDto::Fr);
        assert!(options.summary && options.notes && options.timestamps && options.transcript);
        assert!(!plain.actions && !plain.mark_ai && plain.language == ExportLanguageDto::En);
        assert!(serde_json::from_str::<ExportOptionsDto>(r#"{"language":"de"}"#).is_err());
        assert_eq!(ExportOptions::from(plain), ExportOptions::default());
    }

    #[test]
    fn a_command_without_options_still_parses() {
        let command: crate::Command =
            serde_json::from_str(r#"{"type":"export_markdown","meeting_id":"m1"}"#).unwrap();
        assert!(matches!(
            command,
            crate::Command::ExportMarkdown { options: None, .. }
        ));
    }
}
