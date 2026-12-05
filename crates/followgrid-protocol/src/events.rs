use crate::dto::{AudioSourceDto, ModelStateDto, Warning};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Niveau audio (VU-mètre), émis à environ 20 Hz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct AudioLevelEvent {
    pub source: AudioSourceDto,
    pub rms: f32,
    pub peak: f32,
}

/// Fragment de transcription en streaming.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct TranscriptDeltaEvent {
    pub meeting_id: String,
    pub source: AudioSourceDto,
    #[ts(type = "number")]
    pub start_ms: i64,
    #[ts(type = "number")]
    pub end_ms: i64,
    pub text: String,
    pub is_final: bool,
}

/// Événements poussés par le daemon vers les interfaces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    AudioLevel(AudioLevelEvent),
    TranscriptDelta(TranscriptDeltaEvent),
    MeetingStarted {
        meeting_id: String,
        title: String,
    },
    MeetingStopped {
        meeting_id: String,
    },
    /// A meeting's status, states, transcript, summary or progress changed after its call.
    MeetingUpdated {
        meeting_id: String,
    },
    /// L'utilisateur a mis l'enregistrement en pause (`paused`) ou l'a repris.
    MeetingPaused {
        meeting_id: String,
        paused: bool,
    },
    ActionStateChanged {
        action_id: String,
    },
    /// Avancement de l'installation d'un modèle. Aucune adresse ni aucun chemin local n'y figure.
    ModelProgress {
        id: String,
        #[ts(type = "number")]
        done: u64,
        #[ts(type = "number")]
        total: u64,
        state: ModelStateDto,
        /// Présent pour `failed`.
        error: Option<String>,
    },
    /// Le daemon fonctionne en mode dégradé ; voir [`Warning`].
    Warning(Warning),
}
