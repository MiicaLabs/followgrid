use crate::dto::{ApiKey, AudioSourceDto, ExportOptionsDto, PermissionKindDto};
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
        /// d'une note prise en direct ; avec `timestamp_ms`, la note est posée à ce moment d'une
        /// réunion terminée (refusé pour la réunion en cours, qui prend sa position courante) ;
        /// absent : note ordinaire.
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
    /// Renomme une réunion ; ce titre n'est plus remplacé par celui que propose le compte rendu.
    /// Réponse : la réunion.
    MeetingRename {
        meeting_id: String,
        title: String,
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
    /// `options` choisit les parties du fichier ; absentes, l'export simple.
    ExportMarkdown {
        meeting_id: String,
        #[serde(default)]
        #[ts(optional)]
        options: Option<ExportOptionsDto>,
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
    /// Réglages IA. `speech_engine` : `local`, `cloud` ou `off` ; `summary_engine` : `off` ou
    /// `cloud` ; `summary_language` : `auto`, `fr` ou `en`. Le compte rendu (`base_url` et
    /// `model`) et la transcription cloud (`stt_base_url` et `stt_model`) ont chacun leur point
    /// d'accès : sans son URL, celui qui est enregistré est conservé ; avec, son modèle est
    /// requis. Un compte rendu `cloud` demande un point d'accès. Une transcription `cloud` sans
    /// point d'accès est permise : rien n'est envoyé ni transcrit tant qu'il n'est pas choisi.
    AiSettingsSet {
        speech_engine: String,
        summary_engine: String,
        summary_language: String,
        base_url: Option<String>,
        model: Option<String>,
        stt_base_url: Option<String>,
        stt_model: Option<String>,
    },
    /// Mode Local Strict : rien ne quitte le poste, sauf un téléchargement de modèle lancé par
    /// l'utilisateur. Persistant ; répond avec les réglages IA.
    LocalStrictSet {
        on: bool,
    },
    /// Range la clé BYOK dans le trousseau du système. Elle n'est jamais renvoyée.
    /// Avec `transcription`, la clé du fournisseur de transcription ; sinon, celle du compte
    /// rendu. Deux étapes chez le même fournisseur connu partagent la clé.
    AiKeySet {
        #[ts(type = "string")]
        api_key: ApiKey,
        transcription: bool,
    },
    AiKeyClear {
        transcription: bool,
    },
    /// Modèles proposés par l'adresse BYOK enregistrée (`GET /models`), avec la clé rangée.
    /// L'adresse saisie mais non enregistrée n'est jamais interrogée. Avec `transcription`, ceux
    /// du fournisseur de transcription qui savent transcrire.
    AiModelsList {
        transcription: bool,
    },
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
