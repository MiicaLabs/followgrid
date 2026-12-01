use super::*;
use followgrid_domain::{AudioSource, HybridNote, Meeting, RetentionPolicy, TranscriptSegment};
use followgrid_store::StoreHandle;
use tempfile::TempDir;

struct Fixture {
    dir: TempDir,
    store: StoreHandle,
    id: MeetingId,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let store = StoreHandle::open_default(dir.path().join("followgrid.db")).unwrap();
    let id = MeetingId::new("m-1").unwrap();
    store
        .upsert_meeting(&Meeting::start(
            id.clone(),
            "Weekly",
            0,
            RetentionPolicy::Keep,
        ))
        .unwrap();
    store
        .insert_segments(vec![
            TranscriptSegment::new(
                id.clone(),
                AudioSource::Mic,
                12_000,
                12_500,
                "we ship friday",
                None,
            )
            .unwrap(),
        ])
        .unwrap();
    store
        .upsert_note(&HybridNote {
            meeting_id: id.clone(),
            timestamp_ms: 65_000,
            doc_json: "{}".into(),
            content_md: "Pricing".into(),
            tag: None,
        })
        .unwrap();
    Fixture { dir, store, id }
}

impl Fixture {
    fn export(&self, meeting_id: &str) -> Result<String, String> {
        let ro = ReadOnlyStore::open_default(self.dir.path().join("followgrid.db")).unwrap();
        markdown(&ro, meeting_id)
    }
}

#[test]
fn a_meeting_prints_its_notes_and_transcript_with_play_links() {
    let f = fixture();
    let text = f.export("m-1").unwrap();
    assert!(text.starts_with("# Weekly\n"));
    assert!(text.contains("- [1:05](followgrid://play/m-1?t=65) Pricing"));
    assert!(text.contains("[0:12](followgrid://play/m-1?t=12) **You:** we ship friday"));
    assert!(!text.contains("## Summary"));
}

#[test]
fn the_latest_readable_summary_is_included_and_an_unreadable_one_only_costs_the_summary() {
    let f = fixture();
    let plain = f.export("m-1").unwrap();
    let body = r#"{"overview":"Ship Friday.","decisions":[{"text":"Ship","citations":[{"kind":"segment","at_ms":12000}]}],"action_items":[],"open_questions":[]}"#;
    f.store.insert_summary(&f.id, "model", false, body).unwrap();
    let with = f.export("m-1").unwrap();
    assert!(with.contains("## Summary\n\nShip Friday."));
    assert!(with.contains("- Ship [0:12](followgrid://play/m-1?t=12)"));

    f.store
        .insert_summary(&f.id, "model", false, "not json")
        .unwrap();
    assert_eq!(f.export("m-1").unwrap(), plain);
}

#[test]
fn an_unknown_or_invalid_meeting_id_is_an_error() {
    let f = fixture();
    assert_eq!(f.export("m-nobody").unwrap_err(), "no meeting m-nobody");
    assert!(f.export("bad id").is_err());
}
