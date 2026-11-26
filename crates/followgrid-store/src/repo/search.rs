//! Full-text search over transcript segments and notes (FTS5, BM25 ranking).

use crate::actor::StoreHandle;
use crate::error::Result;
use followgrid_domain::MeetingId;
use rusqlite::{Connection, params};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitSource {
    Transcript,
    Note,
}

/// One search result, ready to deep-link at `timestamp_ms`.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub meeting_id: MeetingId,
    pub source: HitSource,
    /// Matching text with matches wrapped in `[` `]`.
    pub snippet: String,
    pub timestamp_ms: i64,
    /// BM25 score; lower is more relevant.
    pub rank: f64,
}

/// Turns free text into an FTS5 query: every word becomes a quoted literal, so user
/// input can never be parsed as FTS syntax. Returns `None` when nothing searchable remains.
fn to_match_expression(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split_whitespace()
        .map(|w| w.replace('"', ""))
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .map(|w| format!("\"{w}\""))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

fn search(conn: &Connection, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
    let Some(expr) = to_match_expression(query) else {
        return Ok(Vec::new());
    };
    let rows = conn
        .prepare_cached(
            "SELECT meeting_id, snippet, ts, source, rank FROM (
                SELECT s.meeting_id AS meeting_id,
                       snippet(transcript_fts, 0, '[', ']', '…', 12) AS snippet,
                       s.start_ms AS ts, 0 AS source, bm25(transcript_fts) AS rank
                FROM transcript_fts JOIN transcript_segments s ON s.id = transcript_fts.rowid
                WHERE transcript_fts MATCH ?1
                UNION ALL
                SELECT n.meeting_id, snippet(notes_fts, 0, '[', ']', '…', 12),
                       n.timestamp_ms, 1, bm25(notes_fts)
                FROM notes_fts JOIN notes n ON n.id = notes_fts.rowid
                WHERE notes_fts MATCH ?1)
             ORDER BY rank, meeting_id, ts LIMIT ?2",
        )?
        .query_map(params![expr, limit], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, f64>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(meeting_id, snippet, timestamp_ms, source, rank)| {
            Ok(SearchHit {
                meeting_id: MeetingId::new(meeting_id)?,
                source: if source == 0 {
                    HitSource::Transcript
                } else {
                    HitSource::Note
                },
                snippet,
                timestamp_ms,
                rank,
            })
        })
        .collect()
}

impl StoreHandle {
    /// Searches transcripts and notes; all words must match. Best hits first.
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
        self.read(|c| search(c, query, limit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{meeting, store};
    use followgrid_domain::{AudioSource, HybridNote, RetentionPolicy, TranscriptSegment};

    #[test]
    fn match_expression_neutralizes_syntax() {
        assert_eq!(to_match_expression("  "), None);
        assert_eq!(to_match_expression("\" * -"), None);
        assert_eq!(
            to_match_expression("budget OR \"q3\"").as_deref(),
            Some("\"budget\" \"OR\" \"q3\"")
        );
    }

    #[test]
    fn finds_transcript_and_notes_with_timestamps() {
        let (_dir, store, _clock) = store();
        let m1 = meeting("m1", 0, RetentionPolicy::Keep);
        let m2 = meeting("m2", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m1).unwrap();
        store.upsert_meeting(&m2).unwrap();
        store
            .insert_segments(vec![
                TranscriptSegment::new(
                    m1.id.clone(),
                    AudioSource::Mic,
                    12_000,
                    15_000,
                    "We should review the budget tomorrow",
                    None,
                )
                .unwrap(),
                TranscriptSegment::new(
                    m1.id.clone(),
                    AudioSource::System,
                    20_000,
                    22_000,
                    "Unrelated chatter",
                    None,
                )
                .unwrap(),
            ])
            .unwrap();
        store
            .upsert_note(
                &HybridNote::new(m2.id.clone(), 7_000, "{}", "Budget approved by finance").unwrap(),
            )
            .unwrap();

        let hits = store.search("budget", 10).unwrap();
        assert_eq!(hits.len(), 2);
        let transcript = hits
            .iter()
            .find(|h| h.source == HitSource::Transcript)
            .unwrap();
        assert_eq!(transcript.meeting_id, m1.id);
        assert_eq!(transcript.timestamp_ms, 12_000);
        assert!(transcript.snippet.contains("[budget]"));
        let note = hits.iter().find(|h| h.source == HitSource::Note).unwrap();
        assert_eq!(
            (note.meeting_id.clone(), note.timestamp_ms),
            (m2.id.clone(), 7_000)
        );

        // Case-insensitive, all words must match, hostile input is harmless.
        assert_eq!(store.search("BUDGET tomorrow", 10).unwrap().len(), 1);
        assert!(store.search("budget chatter", 10).unwrap().is_empty());
        assert!(store.search("\"unbalanced AND (", 10).unwrap().is_empty());
        assert!(store.search("", 10).unwrap().is_empty());
        assert_eq!(store.search("budget", 1).unwrap().len(), 1);
    }

    #[test]
    fn index_follows_updates_and_deletes() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let note = |md: &str| HybridNote::new(m.id.clone(), 1, "{}", md).unwrap();
        store.upsert_note(&note("alpha plan")).unwrap();
        assert_eq!(store.search("alpha", 5).unwrap().len(), 1);
        store.upsert_note(&note("beta plan")).unwrap();
        assert!(store.search("alpha", 5).unwrap().is_empty());
        assert_eq!(store.search("beta", 5).unwrap().len(), 1);

        store
            .write(|c| {
                c.execute("DELETE FROM meetings WHERE id = 'm1'", [])?;
                Ok(())
            })
            .unwrap();
        assert!(store.search("beta", 5).unwrap().is_empty());
    }

    #[test]
    fn accent_insensitive() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        store
            .insert_segments(vec![
                TranscriptSegment::new(
                    m.id.clone(),
                    AudioSource::Mic,
                    0,
                    1,
                    "réunion équipe",
                    None,
                )
                .unwrap(),
            ])
            .unwrap();
        assert_eq!(store.search("reunion", 5).unwrap().len(), 1);
    }
}
