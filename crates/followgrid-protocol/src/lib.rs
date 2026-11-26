//! Contrats partagés entre Rust et TypeScript. Les types sont exportés via `ts-rs`
//! vers `packages/protocol-ts/src/generated/` par le test `export_bindings`.

pub mod commands;
pub mod dto;
pub mod events;
pub mod sync;

pub use commands::Command;
pub use dto::{
    ActionCardDto, ActionStateDto, AudioSourceDto, MeetingDto, MeetingStatusDto, SearchHitDto,
};
pub use events::{AudioLevelEvent, Event, TranscriptDeltaEvent};
pub use sync::{SCHEMA_VERSION, SyncEnvelope, SyncKind};
