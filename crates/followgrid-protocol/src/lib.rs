//! Contrats partagés entre Rust et TypeScript. Les types sont exportés via `ts-rs`
//! vers `packages/protocol-ts/src/generated/` par le test `export_bindings`.

pub mod commands;
pub mod dto;
pub mod events;
pub mod reply;
pub mod sync;

pub use commands::Command;
pub use dto::{
    ActionCardDto, ActionStateDto, AiSettingsDto, ApiKey, AudioAppDto, AudioAppsDto,
    AudioSettingsDto, AudioSourceDto, CaptureDto, CitationDto, DeletionSummaryDto, ExportFormatDto,
    ExportLanguageDto, ExportOptionsDto, MeetingDto, MeetingStatusDto, MeetingSummaryDto, ModelDto,
    ModelStateDto, NoteDto, PermissionDto, PermissionKindDto, PermissionStatusDto, PreparationDto,
    PreparationStageDto, SearchHitDto, SegmentDto, SummaryFailureDto, SummaryItemDto,
    SummaryStateDto, TranscriptStateDto, Warning,
};
pub use events::{AudioLevelEvent, Event, TranscriptDeltaEvent};
pub use reply::CommandReply;
pub use sync::{SCHEMA_VERSION, SyncEnvelope, SyncKind};
