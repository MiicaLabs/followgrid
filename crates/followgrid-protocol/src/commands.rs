use crate::dto::{ApiKey, AudioSourceDto, PermissionKindDto};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Commandes IPC envoyées par les interfaces vers le daemon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    MeetingStart {
        title: String,
    },
    MeetingPause,
    MeetingStop,
    /// La réunion en cours d'enregistrement et l'état de sa capture, ou rien.
    CaptureGet,
    NoteUpsert {
        meeting_id: String,
        /// Décalage en ms depuis le début de l'enregistrement audio (pas un horodatage epoch).
        /// Absent : position courante de la réunion en cours.
        #[serde(default)]
        #[ts(type = "number | null")]
        timestamp_ms: Option<i64>,
        /// `"marker"` pour un marqueur rapide, ou `"decision"`, `"action"`, `"question"` pour le type
        /// d'une note prise en direct (exige `timestamp_ms` absent) ; absent : note ordinaire.
        #[serde(default)]
        #[ts(type = "string | null")]
        tag: Option<String>,
        doc_json: String,
        content_md: String,
    },
    ActionApprove {
        action_id: String,
    },
    ActionReject {
        action_id: String,
    },
    SearchMeetings {
        query: String,
        limit: u32,
    },
    /// Transcrit à nouveau une réunion terminée dont la transcription a échoué ou était
    /// impossible : depuis son audio par canal, ou à défaut depuis l'enregistrement, aux voix
    /// non séparées. Réponse : la réunion, en préparation.
    MeetingTranscribe {
        meeting_id: String,
    },
    /// Génère à nouveau le compte rendu d'une réunion terminée, depuis sa transcription ou ses
    /// seules notes. Réponse : la réunion, en préparation.
    MeetingSummarize {
        meeting_id: String,
    },
    /// Efface définitivement la réunion et tout ce qui en dépend (audio compris).
    DeleteMeeting {
        meeting_id: String,
    },
    /// Réunions les plus récentes d'abord ; `limit` est plafonné côté daemon.
    ListMeetings {
        limit: u32,
        offset: u32,
    },
    /// Cartes d'action d'une réunion, les plus récentes d'abord.
    ListActionCards {
        meeting_id: String,
    },
    /// Notes d'une réunion, par décalage croissant.
    ListNotes {
        meeting_id: String,
    },
    /// Segments du transcript d'une réunion, par début croissant.
    ListSegments {
        meeting_id: String,
    },
    /// La réunion en Markdown (titre, résumé, notes, transcript), liens `followgrid://play` inclus.
    ExportMarkdown {
        meeting_id: String,
    },
    /// Dernière version du résumé d'une réunion, ou rien s'il n'y en a pas.
    MeetingSummaryGet {
        meeting_id: String,
    },
    /// Lance le test audio ; `source` absent : micro et son système en même temps.
    AudioTestStart {
        #[serde(default)]
        source: Option<AudioSourceDto>,
    },
    AudioTestStop,
    /// État des permissions micro et audio système.
    PermissionsGet,
    /// Ouvre le volet des réglages système de cette permission.
    PermissionSettingsOpen {
        kind: PermissionKindDto,
    },
    AudioSettingsGet,
    /// Rétention audio par défaut des prochaines réunions (`keep`, `days:<n>` ou `zero_audio`)
    /// et budget disque optionnel en Go.
    AudioSettingsSet {
        retention: String,
        budget_gb: Option<u32>,
    },
    /// Applications qui jouent du son maintenant, et celle dont le son est enregistré.
    AudioAppsGet,
    /// Choisit l'application dont le son est enregistré, par son identifiant de `AudioAppsGet` ;
    /// absent : tout le système. Prend effet à la prochaine réunion.
    AudioAppSet {
        app: Option<String>,
    },
    AiSettingsGet,
    /// Profil IA (`local` ou `byok`). `base_url` et `model` sont requis pour `byok` ;
    /// pour `local` ils sont ignorés et les valeurs enregistrées sont conservées.
    /// `stt_model` (transcription BYOK) est facultatif : absent, il est effacé.
    AiSettingsSet {
        profile: String,
        base_url: Option<String>,
        model: Option<String>,
        stt_model: Option<String>,
    },
    /// Range la clé BYOK dans le trousseau du système. Elle n'est jamais renvoyée.
    AiKeySet {
        #[ts(type = "string")]
        api_key: ApiKey,
    },
    AiKeyClear,
    /// Modèles proposés par l'adresse BYOK enregistrée (`GET /models`), avec la clé rangée.
    /// L'adresse saisie mais non enregistrée n'est jamais interrogée.
    AiModelsList,
    /// Catalogue des modèles installables, avec l'état de chacun sur ce poste.
    ModelsList,
    /// Télécharge et installe un modèle du catalogue, un seul à la fois. L'avancement arrive par
    /// l'événement `model_progress`. Seul un identifiant du catalogue est accepté, jamais une adresse.
    ModelInstall {
        id: String,
    },
    /// Arrête le téléchargement en cours de ce modèle ; les fichiers reçus sont gardés pour le reprendre.
    ModelCancel {
        id: String,
    },
    /// Supprime le modèle installé et ses fichiers à moitié reçus.
    ModelDelete {
        id: String,
    },
}
