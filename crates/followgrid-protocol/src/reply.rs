use crate::dto::{
    ActionCardDto, AiSettingsDto, AudioAppsDto, AudioSettingsDto, CaptureDto, DeletionSummaryDto,
    MeetingDto, MeetingSummaryDto, ModelDto, NoteDto, PermissionDto, SearchHitDto, SegmentDto,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Réponse du daemon à une commande, sérialisée en `{ kind, data }`
/// (sans `data` pour un simple accusé de réception).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum CommandReply {
    Ack,
    Meeting(MeetingDto),
    Meetings(Vec<MeetingDto>),
    /// `None` when no meeting is recording.
    Capture(Option<CaptureDto>),
    ActionCard(ActionCardDto),
    ActionCards(Vec<ActionCardDto>),
    Notes(Vec<NoteDto>),
    Segments(Vec<SegmentDto>),
    Markdown(String),
    /// `None` when the meeting has no summary yet.
    MeetingSummary(Option<MeetingSummaryDto>),
    SearchHits(Vec<SearchHitDto>),
    MeetingDeleted(DeletionSummaryDto),
    AudioSettings(AudioSettingsDto),
    AudioApps(AudioAppsDto),
    AiSettings(AiSettingsDto),
    AiModels(Vec<String>),
    Models(Vec<ModelDto>),
    Permissions(Vec<PermissionDto>),
}
