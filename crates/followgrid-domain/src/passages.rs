//! A transcript cut into passages of a size an embedding model can take, so a search can land
//! on the few sentences that matter instead of a whole meeting.

use crate::meeting::TranscriptSegment;

/// Longest passage, in characters; about 200 tokens, well inside a 512-token model window.
pub const MAX_PASSAGE_CHARS: usize = 800;

/// Silence longer than this between two segments starts a new passage.
pub const MAX_GAP_MS: i64 = 30_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

/// Pieces of `text` of at most `max` characters, cut between words; a word longer than `max`
/// stays whole in a piece of its own.
fn pieces(text: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut len = 0;
    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        match out.last_mut() {
            Some(piece) if len + 1 + word_len <= max => {
                piece.push(' ');
                piece.push_str(word);
                len += 1 + word_len;
            }
            _ => {
                out.push(word.to_owned());
                len = word_len;
            }
        }
    }
    out
}

/// Consecutive segments of both channels, in time order, grouped into passages of at most
/// [`MAX_PASSAGE_CHARS`] characters and without a gap of more than [`MAX_GAP_MS`]. A segment
/// longer than the limit becomes several passages that share its time range. Segments without
/// text are dropped.
#[must_use]
pub fn passages(segments: &[TranscriptSegment]) -> Vec<Passage> {
    let mut ordered: Vec<&TranscriptSegment> = segments.iter().collect();
    ordered.sort_by_key(|s| (s.start_ms, s.end_ms));
    let mut out: Vec<Passage> = Vec::new();
    let mut open_len = 0;
    for segment in ordered {
        for piece in pieces(&segment.text, MAX_PASSAGE_CHARS) {
            let piece_len = piece.chars().count();
            match out.last_mut() {
                Some(open)
                    if segment.start_ms - open.end_ms <= MAX_GAP_MS
                        && open_len + 1 + piece_len <= MAX_PASSAGE_CHARS =>
                {
                    open.text.push(' ');
                    open.text.push_str(&piece);
                    open.end_ms = open.end_ms.max(segment.end_ms);
                    open_len += 1 + piece_len;
                }
                _ => {
                    out.push(Passage {
                        start_ms: segment.start_ms,
                        end_ms: segment.end_ms,
                        text: piece,
                    });
                    open_len = piece_len;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::MeetingId;
    use crate::meeting::AudioSource;

    fn seg(source: AudioSource, start_ms: i64, end_ms: i64, text: &str) -> TranscriptSegment {
        TranscriptSegment::new(
            MeetingId::new("m").unwrap(),
            source,
            start_ms,
            end_ms,
            text,
            None,
        )
        .unwrap()
    }

    fn p(start_ms: i64, end_ms: i64, text: &str) -> Passage {
        Passage {
            start_ms,
            end_ms,
            text: text.to_owned(),
        }
    }

    #[test]
    fn close_segments_of_both_channels_form_one_passage_in_time_order() {
        let found = passages(&[
            seg(AudioSource::System, 4_000, 6_000, "sounds good"),
            seg(AudioSource::Mic, 1_000, 3_000, "we ship friday"),
        ]);
        assert_eq!(found, [p(1_000, 6_000, "we ship friday sounds good")]);
    }

    #[test]
    fn a_long_silence_starts_a_new_passage() {
        // The gap runs from the end of one segment to the start of the next: exactly 30 s joins,
        // one millisecond more does not.
        let found = passages(&[
            seg(AudioSource::Mic, 0, 1_000, "first"),
            seg(AudioSource::Mic, 31_000, 32_000, "second"),
            seg(AudioSource::Mic, 62_001, 63_000, "third"),
        ]);
        assert_eq!(
            found,
            [p(0, 32_000, "first second"), p(62_001, 63_000, "third")]
        );
    }

    #[test]
    fn the_character_limit_starts_a_new_passage() {
        let words = |n: usize| vec!["word"; n].join(" ");
        // 5 chars per word with its space: 100 words are 499 characters, 160 are 799.
        let found = passages(&[
            seg(AudioSource::Mic, 0, 1_000, &words(100)),
            seg(AudioSource::Mic, 1_000, 2_000, &words(100)),
            seg(AudioSource::Mic, 2_000, 3_000, "tail"),
        ]);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], p(0, 1_000, &words(100)));
        assert!(found[1].text.ends_with("tail"));
        assert!(
            found
                .iter()
                .all(|f| f.text.chars().count() <= MAX_PASSAGE_CHARS)
        );
    }

    #[test]
    fn a_long_segment_is_cut_between_words_and_keeps_its_time_range() {
        let long = vec!["wörd"; 500].join(" ");
        let found = passages(&[seg(AudioSource::Mic, 10, 90, &long)]);
        assert!(found.len() >= 3);
        for passage in &found {
            assert!(passage.text.chars().count() <= MAX_PASSAGE_CHARS);
            assert!(passage.text.split(' ').all(|w| w == "wörd"));
            assert_eq!((passage.start_ms, passage.end_ms), (10, 90));
        }
        let words: usize = found.iter().map(|f| f.text.split(' ').count()).sum();
        assert_eq!(words, 500);
    }

    #[test]
    fn a_word_longer_than_the_limit_is_kept_whole() {
        let giant = "x".repeat(MAX_PASSAGE_CHARS + 50);
        let found = passages(&[seg(AudioSource::Mic, 0, 1, &format!("a {giant} b"))]);
        assert_eq!(found.len(), 3);
        assert_eq!(found[1].text, giant);
    }

    #[test]
    fn empty_text_is_dropped_and_nothing_gives_nothing() {
        assert!(passages(&[]).is_empty());
        assert!(passages(&[seg(AudioSource::Mic, 0, 1, "   \t ")]).is_empty());
        let found = passages(&[
            seg(AudioSource::Mic, 0, 1_000, "kept"),
            seg(AudioSource::Mic, 1_000, 2_000, " "),
        ]);
        assert_eq!(found, [p(0, 1_000, "kept")]);
    }
}
