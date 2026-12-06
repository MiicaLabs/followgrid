//! Génère les types TypeScript dans `packages/protocol-ts/src/generated/`.

use followgrid_protocol::{
    ActionCardDto, ActionStateDto, AiSettingsDto, AudioAppDto, AudioAppsDto, AudioLevelEvent,
    AudioSettingsDto, AudioSourceDto, CaptureDto, CitationDto, Command, CommandReply,
    DeletionSummaryDto, Event, ExportFormatDto, ExportLanguageDto, ExportOptionsDto, MeetingDto,
    MeetingStatusDto, MeetingSummaryDto, ModelDto, ModelStateDto, NoteDto, PermissionDto,
    PermissionKindDto, PermissionStatusDto, PreparationDto, PreparationStageDto, SearchHitDto,
    SegmentDto, SummaryFailureDto, SummaryItemDto, SummaryStateDto, SyncEnvelope, SyncKind,
    TranscriptDeltaEvent, TranscriptStateDto, Warning,
};
use std::fmt::Write as _;
use std::path::PathBuf;
use ts_rs::{Config, TS};

fn out_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/protocol-ts/src/generated")
}

#[test]
fn export_bindings() {
    let dir = out_dir();
    std::fs::create_dir_all(&dir).expect("create generated dir");
    let cfg = Config::new().with_out_dir(&dir);

    macro_rules! export {
        ($($t:ty),+ $(,)?) => {{
            let mut names: Vec<String> = Vec::new();
            $(
                <$t as TS>::export_all(&cfg).expect("export type");
                names.push(<$t as TS>::name(&cfg));
            )+
            names.sort();
            names
        }};
    }

    let names = export!(
        ActionCardDto,
        ActionStateDto,
        AiSettingsDto,
        AudioAppDto,
        AudioAppsDto,
        AudioLevelEvent,
        AudioSettingsDto,
        AudioSourceDto,
        CaptureDto,
        CitationDto,
        Command,
        CommandReply,
        DeletionSummaryDto,
        Event,
        ExportFormatDto,
        ExportLanguageDto,
        ExportOptionsDto,
        MeetingDto,
        MeetingStatusDto,
        MeetingSummaryDto,
        ModelDto,
        ModelStateDto,
        NoteDto,
        PermissionDto,
        PermissionKindDto,
        PermissionStatusDto,
        PreparationDto,
        PreparationStageDto,
        SearchHitDto,
        SegmentDto,
        SummaryFailureDto,
        SummaryItemDto,
        SummaryStateDto,
        SyncEnvelope,
        SyncKind,
        TranscriptDeltaEvent,
        TranscriptStateDto,
        Warning,
    );

    let mut index = String::from(
        "// Fichier généré par `cargo test -p followgrid-protocol export_bindings`. Ne pas éditer.\n",
    );
    for name in &names {
        writeln!(index, "export type {{ {name} }} from \"./{name}\";").expect("write to string");
    }
    std::fs::write(dir.join("index.ts"), index).expect("write index.ts");
}
