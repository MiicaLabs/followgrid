//! Full-text search over transcript segments, notes and meeting titles (FTS5, BM25 ranking),
//! optionally merged with semantic hits from the passage vectors.
//!
//! The text sources live in separate FTS indexes, so their raw BM25 scores come from
//! different corpora (different document counts and term frequencies) and cannot be
//! compared. Each source is ranked on its own and the lists are merged with
//! reciprocal rank fusion, which uses positions only.

use crate::actor::StoreHandle;
use crate::error::Result;
use crate::read_only::ReadOnlyStore;
use crate::repo::passages;
use followgrid_domain::MeetingId;
use rusqlite::{Connection, params};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitSource {
    Transcript,
    Note,
    /// The meeting's title; its `timestamp_ms` is 0, the start of the meeting.
    Title,
    /// A transcript passage close in meaning to the query; its `timestamp_ms` is the passage's
    /// start and its `rank` is `1 - cosine similarity`.
    Semantic,
}

/// One search result, ready to deep-link at `timestamp_ms`.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub meeting_id: MeetingId,
    pub source: HitSource,
    /// Matching text with matches wrapped in `[` `]`.
    pub snippet: String,
    pub timestamp_ms: i64,
    /// BM25 score within the hit's own source; lower is more relevant. Not comparable
    /// across sources: the order of the returned hits comes from rank fusion.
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

/// Damping constant of reciprocal rank fusion; 60 is the value from the original paper.
const RRF_K: f64 = 60.0;

const TRANSCRIPT_SQL: &str = "SELECT s.meeting_id, snippet(transcript_fts, 0, '[', ']', '…', 12),
            s.start_ms, bm25(transcript_fts) AS score
     FROM transcript_fts JOIN transcript_segments s ON s.id = transcript_fts.rowid
     WHERE transcript_fts MATCH ?1 ORDER BY score, s.meeting_id, s.start_ms LIMIT ?2";

const NOTES_SQL: &str = "SELECT n.meeting_id, snippet(notes_fts, 0, '[', ']', '…', 12),
            n.timestamp_ms, bm25(notes_fts) AS score
     FROM notes_fts JOIN notes n ON n.id = notes_fts.rowid
     WHERE notes_fts MATCH ?1 ORDER BY score, n.meeting_id, n.timestamp_ms LIMIT ?2";

const TITLES_SQL: &str = "SELECT meeting_id, snippet(meetings_fts, 1, '[', ']', '…', 12),
            0, bm25(meetings_fts) AS score
     FROM meetings_fts WHERE meetings_fts MATCH ?1 ORDER BY score, meeting_id LIMIT ?2";

/// The best `limit` hits of one source, best first.
fn search_source(
    conn: &Connection,
    sql: &str,
    source: HitSource,
    expr: &str,
    limit: u32,
) -> Result<Vec<SearchHit>> {
    let rows = conn
        .prepare_cached(sql)?
        .query_map(params![expr, limit], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, f64>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(meeting_id, snippet, timestamp_ms, rank)| {
            Ok(SearchHit {
                meeting_id: MeetingId::new(meeting_id)?,
                source,
                snippet,
                timestamp_ms,
                rank,
            })
        })
        .collect()
}

/// The query vector of a hybrid search and what counts as close.
struct Semantic<'a> {
    vector: &'a [f32],
    model: &'a str,
    min_similarity: f32,
}

/// Longest snippet of a semantic hit, in characters.
const SEMANTIC_SNIPPET_CHARS: usize = 160;

fn semantic_hits(conn: &Connection, semantic: &Semantic<'_>, limit: u32) -> Result<Vec<SearchHit>> {
    let hits = passages::search(
        conn,
        semantic.vector,
        semantic.model,
        semantic.min_similarity,
        limit as usize,
    )?;
    Ok(hits
        .into_iter()
        .map(|hit| {
            let mut snippet: String = hit.text.chars().take(SEMANTIC_SNIPPET_CHARS).collect();
            if hit.text.chars().count() > SEMANTIC_SNIPPET_CHARS {
                snippet.push('…');
            }
            SearchHit {
                meeting_id: hit.meeting_id,
                source: HitSource::Semantic,
                snippet,
                timestamp_ms: hit.start_ms,
                rank: 1.0 - f64::from(hit.similarity),
            }
        })
        .collect())
}

/// Reciprocal rank fusion: a hit scores `1 / (K + position)` in its source list, so the
/// best hit of each source competes on equal terms; ties go to transcripts, then notes, then
/// titles, then semantic hits.
fn fuse(
    transcript: Vec<SearchHit>,
    notes: Vec<SearchHit>,
    titles: Vec<SearchHit>,
    semantic: Vec<SearchHit>,
    limit: usize,
) -> Vec<SearchHit> {
    let scored = |hits: Vec<SearchHit>| {
        hits.into_iter()
            .enumerate()
            .map(|(i, hit)| (1.0 / (RRF_K + (i + 1) as f64), hit))
            .collect::<Vec<_>>()
    };
    let mut all = scored(transcript);
    all.extend(scored(notes));
    all.extend(scored(titles));
    all.extend(scored(semantic));
    // Stable sort: equal scores keep the transcript, notes, titles, semantic order.
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().map(|(_, hit)| hit).take(limit).collect()
}

fn search(
    conn: &Connection,
    query: &str,
    semantic: Option<&Semantic<'_>>,
    limit: u32,
) -> Result<Vec<SearchHit>> {
    let (mut transcript, mut notes, mut titles) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(expr) = to_match_expression(query) {
        transcript = search_source(conn, TRANSCRIPT_SQL, HitSource::Transcript, &expr, limit)?;
        notes = search_source(conn, NOTES_SQL, HitSource::Note, &expr, limit)?;
        titles = search_source(conn, TITLES_SQL, HitSource::Title, &expr, limit)?;
    }
    let semantic = match semantic {
        Some(semantic) => semantic_hits(conn, semantic, limit)?,
        None => Vec::new(),
    };
    Ok(fuse(transcript, notes, titles, semantic, limit as usize))
}

/// The best `limit` note hits only, for callers that must not see transcript positions or titles.
fn search_notes(conn: &Connection, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
    let Some(expr) = to_match_expression(query) else {
        return Ok(Vec::new());
    };
    search_source(conn, NOTES_SQL, HitSource::Note, &expr, limit)
}

impl StoreHandle {
    /// Searches transcripts, notes and titles; all words must match. Best hits first, with the
    /// sources merged by rank (see the module docs).
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
        self.read(|c| search(c, query, None, limit))
    }

    /// [`StoreHandle::search`] plus the passages of `model` nearest to `vector`, the embedding
    /// of the same query, with a cosine similarity of at least `min_similarity`; all lists are
    /// merged by rank. A query with no searchable word still returns the semantic hits.
    pub fn search_hybrid(
        &self,
        query: &str,
        vector: &[f32],
        model: &str,
        min_similarity: f32,
        limit: u32,
    ) -> Result<Vec<SearchHit>> {
        let semantic = Semantic {
            vector,
            model,
            min_similarity,
        };
        self.read(|c| search(c, query, Some(&semantic), limit))
    }
}

impl ReadOnlyStore {
    /// Same as [`StoreHandle::search`].
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
        self.read(|c| search(c, query, None, limit))
    }

    /// Searches notes only; the full `limit` of note hits, never transcript hits.
    pub fn search_notes(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>> {
        self.read(|c| search_notes(c, query, limit))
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
    fn sources_are_fused_by_rank_not_by_raw_score() {
        let (_dir, store, _clock) = store();
        let m = meeting("m1", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let segment = |start, text: &str| {
            TranscriptSegment::new(m.id.clone(), AudioSource::Mic, start, start + 1, text, None)
                .unwrap()
        };
        // The term is rare in the transcript index (strong BM25 score) but the only
        // document of the notes index (score near zero): raw scores would bury the note.
        let mut segments: Vec<_> = (0..12).map(|i| segment(i, "filler words")).collect();
        segments.extend((20..23).map(|i| segment(i, "quarterly budget")));
        store.insert_segments(segments).unwrap();
        store
            .upsert_note(&HybridNote::new(m.id.clone(), 5, "{}", "budget note").unwrap())
            .unwrap();

        let hits = store.search("budget", 2).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].source, HitSource::Transcript);
        assert_eq!(hits[1].source, HitSource::Note);
        assert!(hits[1].rank > hits[0].rank, "raw scores differ in scale");

        let all = store.search("budget", 10).unwrap();
        assert_eq!(all.len(), 4);
        let sources: Vec<_> = all.iter().map(|h| h.source).collect();
        assert_eq!(sources[..2], [HitSource::Transcript, HitSource::Note]);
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

    fn titled(store: &StoreHandle, id: &str, title: &str) {
        let mut m = meeting(id, 0, RetentionPolicy::Keep);
        m.title = title.to_owned();
        store.upsert_meeting(&m).unwrap();
    }

    fn ids(hits: &[SearchHit]) -> Vec<(&str, HitSource)> {
        hits.iter()
            .map(|h| (h.meeting_id.as_str(), h.source))
            .collect()
    }

    #[test]
    fn titles_match_whole_words_ignoring_case_and_accents() {
        let (_dir, store, _clock) = store();
        titled(&store, "a", "Réunion Budget Q3");
        titled(&store, "b", "Weekly sync");
        let hit = &store.search("REUNION budget", 10).unwrap()[0];
        assert_eq!(
            (hit.meeting_id.as_str(), hit.source, hit.timestamp_ms),
            ("a", HitSource::Title, 0)
        );
        assert_eq!(hit.snippet, "[Réunion] [Budget] Q3");
        // Every word must match, and a part of a word does not.
        assert!(store.search("budget sync", 10).unwrap().is_empty());
        assert!(store.search("budg", 10).unwrap().is_empty());
        assert!(store.search("\"unbalanced OR (", 10).unwrap().is_empty());
    }

    #[test]
    fn a_renamed_meeting_is_found_by_its_new_title_only() {
        let (_dir, store, _clock) = store();
        titled(&store, "a", "Kickoff");
        assert_eq!(
            ids(&store.search("kickoff", 5).unwrap()),
            [("a", HitSource::Title)]
        );
        let id = MeetingId::new("a").unwrap();
        assert!(store.rename_meeting(&id, "Retrospective").unwrap());
        assert!(store.search("kickoff", 5).unwrap().is_empty());
        assert_eq!(
            ids(&store.search("retrospective", 5).unwrap()),
            [("a", HitSource::Title)]
        );
    }

    #[test]
    fn titles_are_fused_with_transcripts_and_notes_and_ties_go_to_the_sources_first() {
        let (_dir, store, _clock) = store();
        titled(&store, "t", "Budget");
        let m = meeting("m", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        store
            .insert_segments(vec![
                TranscriptSegment::new(m.id.clone(), AudioSource::Mic, 1, 2, "budget talk", None)
                    .unwrap(),
            ])
            .unwrap();
        store
            .upsert_note(&HybridNote::new(m.id.clone(), 5, "{}", "budget note").unwrap())
            .unwrap();
        // Each source has one hit at position 1: equal scores, so transcript, note, title.
        assert_eq!(
            ids(&store.search("budget", 10).unwrap()),
            [
                ("m", HitSource::Transcript),
                ("m", HitSource::Note),
                ("t", HitSource::Title)
            ]
        );
        // The limit applies to the fused list, and a title can win a place.
        assert_eq!(store.search("budget", 2).unwrap().len(), 2);
    }

    #[test]
    fn a_second_title_hit_ranks_below_the_first_of_every_source() {
        let (_dir, store, _clock) = store();
        titled(&store, "t1", "Budget");
        titled(&store, "t2", "Budget budget budget review");
        let m = meeting("m", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        store
            .upsert_note(&HybridNote::new(m.id.clone(), 5, "{}", "budget note").unwrap())
            .unwrap();
        let hits = store.search("budget", 10).unwrap();
        // Note (position 1) and the best title (position 1) come before the second title.
        assert_eq!(hits.len(), 3);
        assert_eq!(hits[2].source, HitSource::Title);
        assert_eq!(hits[0].source, HitSource::Note);
    }

    #[test]
    fn a_read_only_store_finds_titles_but_the_notes_only_search_never_does() {
        let (dir, store, _clock) = store();
        titled(&store, "a", "Budget");
        let ro = ReadOnlyStore::open_default(dir.path().join("followgrid.db")).unwrap();
        assert_eq!(
            ids(&ro.search("budget", 5).unwrap()),
            [("a", HitSource::Title)]
        );
        assert!(ro.search_notes("budget", 5).unwrap().is_empty());
    }

    #[test]
    fn deleting_a_meeting_removes_its_title_from_the_index() {
        let (_dir, store, _clock) = store();
        titled(&store, "a", "Budget");
        titled(&store, "b", "Budget");
        store
            .delete_meeting_rows(&MeetingId::new("a").unwrap())
            .unwrap();
        assert_eq!(
            ids(&store.search("budget", 5).unwrap()),
            [("b", HitSource::Title)]
        );
        let left: i64 = store
            .read(|c| Ok(c.query_row("SELECT count(*) FROM meetings_fts", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(left, 1);
    }

    fn passage(
        meeting: &str,
        start_ms: i64,
        text: &str,
        v: &[f32],
    ) -> (MeetingId, crate::NewPassage) {
        (
            MeetingId::new(meeting).unwrap(),
            crate::NewPassage {
                start_ms,
                end_ms: start_ms + 1,
                text: text.to_owned(),
                embedding: v.to_vec(),
            },
        )
    }

    #[test]
    fn semantic_hits_join_the_rank_fusion_after_the_text_sources_on_ties() {
        let (_dir, store, _clock) = store();
        titled(&store, "t", "Budget");
        let m = meeting("m", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        store
            .insert_segments(vec![
                TranscriptSegment::new(m.id.clone(), AudioSource::Mic, 1, 2, "budget talk", None)
                    .unwrap(),
            ])
            .unwrap();
        store
            .upsert_note(&HybridNote::new(m.id.clone(), 5, "{}", "budget note").unwrap())
            .unwrap();
        let (id, near) = passage("m", 42_000, "money and forecasts", &[1.0, 0.0]);
        store.replace_passages(&id, "e5", vec![near]).unwrap();

        // Four lists, one hit each at position 1: equal scores, so the fixed source order.
        let hits = store
            .search_hybrid("budget", &[1.0, 0.0], "e5", 0.5, 10)
            .unwrap();
        assert_eq!(
            ids(&hits),
            [
                ("m", HitSource::Transcript),
                ("m", HitSource::Note),
                ("t", HitSource::Title),
                ("m", HitSource::Semantic)
            ]
        );
        let semantic = &hits[3];
        assert_eq!(
            (semantic.timestamp_ms, semantic.snippet.as_str()),
            (42_000, "money and forecasts")
        );
        assert!(semantic.rank.abs() < 1e-6);
        // The plain search is what it was.
        assert_eq!(store.search("budget", 10).unwrap().len(), 3);
        // The limit applies to the merged list.
        assert_eq!(
            store
                .search_hybrid("budget", &[1.0, 0.0], "e5", 0.5, 2)
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn a_semantic_match_needs_no_matching_word_and_respects_the_model_and_the_threshold() {
        let (_dir, store, _clock) = store();
        let m = meeting("m", 0, RetentionPolicy::Keep);
        store.upsert_meeting(&m).unwrap();
        let (id, p) = passage("m", 7_000, &"long ".repeat(100), &[0.0, 1.0]);
        store.replace_passages(&id, "e5", vec![p]).unwrap();
        let found = store
            .search_hybrid("???", &[0.0, 2.0], "e5", 0.9, 5)
            .unwrap();
        assert_eq!(ids(&found), [("m", HitSource::Semantic)]);
        assert!(found[0].snippet.ends_with('…'));
        assert_eq!(found[0].snippet.chars().count(), SEMANTIC_SNIPPET_CHARS + 1);
        assert!(
            store
                .search_hybrid("???", &[1.0, 0.0], "e5", 0.9, 5)
                .unwrap()
                .is_empty()
        );
        assert!(
            store
                .search_hybrid("???", &[0.0, 2.0], "other", 0.0, 5)
                .unwrap()
                .is_empty()
        );
        assert!(
            store
                .search_hybrid("???", &[0.0, 0.0], "e5", 0.0, 5)
                .is_err()
        );
    }
}
