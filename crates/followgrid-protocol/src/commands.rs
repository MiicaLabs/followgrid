use crate::dto::AudioSourceDto;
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
    NoteUpsert {
        meeting_id: String,
        #[ts(type = "number")]
        timestamp_ms: i64,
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
    AudioTestStart {
        source: AudioSourceDto,
    },
    AudioTestStop,
}
