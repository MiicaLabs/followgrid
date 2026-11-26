use followgrid_domain::{ActionCard, ActionState, AudioSource, Meeting, MeetingStatus};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MeetingStatusDto {
    Recording,
    Processing,
    Ready,
    Failed,
}

impl From<MeetingStatus> for MeetingStatusDto {
    fn from(value: MeetingStatus) -> Self {
        match value {
            MeetingStatus::Recording => Self::Recording,
            MeetingStatus::Processing => Self::Processing,
            MeetingStatus::Ready => Self::Ready,
            MeetingStatus::Failed => Self::Failed,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct MeetingDto {
    pub id: String,
    pub title: String,
    pub status: MeetingStatusDto,
    #[ts(type = "number")]
    pub started_at_ms: i64,
    #[ts(type = "number | null")]
    pub ended_at_ms: Option<i64>,
}

impl From<&Meeting> for MeetingDto {
    fn from(m: &Meeting) -> Self {
        Self {
            id: m.id.to_string(),
            title: m.title.clone(),
            status: m.status.into(),
            started_at_ms: m.started_at_ms,
            ended_at_ms: m.ended_at_ms,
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
            source_quote: c.source_quote.clone(),
            last_error: c.last_error.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct SearchHitDto {
    pub meeting_id: String,
    pub source_type: String,
    #[ts(type = "number")]
    pub timestamp_ms: i64,
    pub snippet: String,
}
