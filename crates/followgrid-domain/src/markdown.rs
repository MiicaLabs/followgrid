//! A meeting as Markdown for an outside editor. Everything that comes from the meeting or a
//! model is escaped as text, and every link is built from the meeting id and a number only.

use crate::meeting::{AudioSource, HybridNote, Meeting, TranscriptSegment};
use crate::summary::{Citation, MeetingSummary, SummaryItem};
use std::fmt::Write;

/// The note that stands for the whole meeting: at the start of the recording, with no tag.
const MEETING_NOTE_MS: i64 = 0;

/// Backslash-escapes what could start Markdown structure or markup, and folds line breaks into
/// spaces so the text stays where it was put.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\r' | '\n' | '\t' => out.push(' '),
            '\\' | '`' | '*' | '_' | '[' | ']' | '(' | ')' | '<' | '>' | '#' | '|' | '~' | '!' => {
                out.push('\\');
                out.push(c);
            }
            other => out.push(other),
        }
    }
    let out = out.trim().to_owned();
    // A leading marker would start a list when the text opens a paragraph.
    let digits = out.bytes().take_while(u8::is_ascii_digit).count();
    let numbered = digits > 0 && matches!(out.as_bytes().get(digits), Some(b'.' | b')'));
    if out.starts_with(['-', '+']) || numbered {
        format!("\\{out}")
    } else {
        out
    }
}

fn clock(ms: i64) -> String {
    let total = ms.max(0) / 1000;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn link(meeting: &Meeting, at_ms: i64) -> String {
    format!(
        "[{}](followgrid://play/{}?t={})",
        clock(at_ms),
        meeting.id,
        at_ms.max(0) / 1000
    )
}

/// `YYYY-MM-DD HH:MM` in UTC for epoch milliseconds (proleptic Gregorian, days-from-civil).
fn utc(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        rest / 3600,
        rest / 60 % 60
    )
}

/// `YYYY-MM-DD <title>.md`, safe to create in any directory: the title cannot name another path
/// or a hidden file, and the date in front rules out reserved device names.
#[must_use]
pub fn export_file_name(meeting: &Meeting) -> String {
    let spaced: String = meeting
        .title
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let words = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = words.trim_matches(['.', ' ']).chars().take(80).collect();
    // The cut can leave a trailing space or dot, which some file systems drop.
    let title = match cut.trim_end_matches(['.', ' ']) {
        "" => "Meeting",
        title => title,
    };
    let stamp = utc(meeting.started_at_ms);
    let date = stamp.split(' ').next().unwrap_or_default();
    format!("{date} {title}.md")
}

fn citations(meeting: &Meeting, list: &[Citation]) -> String {
    list.iter().fold(String::new(), |mut out, c| {
        let _ = write!(out, " {}", link(meeting, c.at_ms));
        out
    })
}

fn section(out: &mut String, meeting: &Meeting, title: &str, items: &[SummaryItem]) {
    if items.is_empty() {
        return;
    }
    let _ = writeln!(out, "### {title}\n");
    for item in items {
        let _ = writeln!(
            out,
            "- {}{}",
            escape(&item.text),
            citations(meeting, &item.citations)
        );
    }
    out.push('\n');
}

/// Notes and transcript are in the order the caller holds them (by time).
#[must_use]
pub fn render_markdown(
    meeting: &Meeting,
    summary: Option<&MeetingSummary>,
    notes: &[HybridNote],
    segments: &[TranscriptSegment],
) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# {}\n", escape(&meeting.title));
    let _ = writeln!(
        out,
        "{} UTC · {}\n",
        utc(meeting.started_at_ms),
        clock(meeting.duration_ms())
    );

    if let Some(summary) = summary {
        let _ = writeln!(out, "## Summary\n\n{}\n", escape(&summary.overview));
        section(&mut out, meeting, "Decisions", &summary.decisions);
        section(&mut out, meeting, "Action items", &summary.action_items);
        section(&mut out, meeting, "Open questions", &summary.open_questions);
    }

    let (own, moments): (Vec<_>, Vec<_>) = notes
        .iter()
        .filter(|n| !n.content_md.trim().is_empty() || n.tag.is_some())
        .partition(|n| n.timestamp_ms == MEETING_NOTE_MS && n.tag.is_none());
    if !own.is_empty() || !moments.is_empty() {
        out.push_str("## Notes\n\n");
        for note in own {
            // The user's own Markdown, as written.
            let _ = writeln!(out, "{}\n", note.content_md.trim());
        }
        for note in moments {
            let text = match note.tag.as_deref() {
                Some("marker") if note.content_md.trim().is_empty() => "Marker".to_owned(),
                // A kind becomes an Obsidian tag ahead of the text, alone when there is no text.
                Some(kind @ ("decision" | "action" | "question")) => {
                    format!("#{kind} {}", escape(&note.content_md))
                        .trim_end()
                        .to_owned()
                }
                _ => escape(&note.content_md),
            };
            let _ = writeln!(out, "- {} {text}", link(meeting, note.timestamp_ms));
        }
        out.push('\n');
    }

    if !segments.is_empty() {
        out.push_str("## Transcript\n\n");
        for s in segments {
            let who = match s.source {
                AudioSource::Mic => "You",
                AudioSource::System => "Others",
            };
            let _ = writeln!(
                out,
                "- {} **{who}:** {}",
                link(meeting, s.start_ms),
                escape(&s.text)
            );
        }
    }
    out.trim_end().to_owned() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::MeetingId;
    use crate::retention::RetentionPolicy;
    use crate::summary::CitationKind;

    fn meeting(title: &str) -> Meeting {
        let mut m = Meeting::start(
            MeetingId::new("m-1").unwrap(),
            title,
            1_700_000_000_000,
            RetentionPolicy::Keep,
        );
        m.ended_at_ms = Some(1_700_000_000_000 + 3_725_000);
        m
    }

    fn segment(source: AudioSource, start_ms: i64, text: &str) -> TranscriptSegment {
        TranscriptSegment::new(
            MeetingId::new("m-1").unwrap(),
            source,
            start_ms,
            start_ms + 500,
            text,
            None,
        )
        .unwrap()
    }

    fn note(at_ms: i64, tag: Option<&str>, md: &str) -> HybridNote {
        HybridNote {
            meeting_id: MeetingId::new("m-1").unwrap(),
            timestamp_ms: at_ms,
            doc_json: String::new(),
            content_md: md.to_owned(),
            tag: tag.map(Into::into),
        }
    }

    fn cite(at_ms: i64) -> Citation {
        Citation {
            kind: CitationKind::Segment,
            at_ms,
        }
    }

    #[test]
    fn a_full_meeting_renders_every_section_with_play_links() {
        let summary = MeetingSummary {
            overview: "We ship Friday.".into(),
            decisions: vec![SummaryItem {
                text: "Ship".into(),
                citations: vec![cite(12_999), cite(3_725_000)],
                noted: false,
            }],
            action_items: vec![SummaryItem {
                text: "Docs".into(),
                citations: vec![cite(0)],
                noted: false,
            }],
            open_questions: vec![],
        };
        let notes = [
            note(0, None, "My own **note**"),
            note(65_000, None, "Pricing"),
            note(90_000, Some("marker"), ""),
            note(100_000, Some("decision"), "Ship Friday"),
            note(110_000, Some("question"), ""),
        ];
        let segments = [
            segment(AudioSource::Mic, 12_000, "hello"),
            segment(AudioSource::System, 13_000, "hi"),
        ];
        let md = render_markdown(&meeting("Weekly"), Some(&summary), &notes, &segments);
        let expected = "\
# Weekly

2023-11-14 22:13 UTC · 1:02:05

## Summary

We ship Friday.

### Decisions

- Ship [0:12](followgrid://play/m-1?t=12) [1:02:05](followgrid://play/m-1?t=3725)

### Action items

- Docs [0:00](followgrid://play/m-1?t=0)

## Notes

My own **note**

- [1:05](followgrid://play/m-1?t=65) Pricing
- [1:30](followgrid://play/m-1?t=90) Marker
- [1:40](followgrid://play/m-1?t=100) #decision Ship Friday
- [1:50](followgrid://play/m-1?t=110) #question

## Transcript

- [0:12](followgrid://play/m-1?t=12) **You:** hello
- [0:13](followgrid://play/m-1?t=13) **Others:** hi
";
        assert_eq!(md, expected);
    }

    #[test]
    fn empty_parts_leave_no_empty_headings() {
        let md = render_markdown(&meeting("Quiet"), None, &[note(0, None, "  ")], &[]);
        assert_eq!(md, "# Quiet\n\n2023-11-14 22:13 UTC · 1:02:05\n");
    }

    #[test]
    fn untrusted_text_cannot_start_markup_or_a_link() {
        let hostile =
            "# head\n- bullet [x](http://evil.test) <b>*bold*</b> `code` | cell ![img](a)";
        let summary = MeetingSummary {
            overview: hostile.into(),
            decisions: vec![SummaryItem {
                text: hostile.into(),
                citations: vec![cite(1_000)],
                noted: false,
            }],
            ..MeetingSummary::default()
        };
        let md = render_markdown(
            &meeting(hostile),
            Some(&summary),
            &[note(5_000, None, hostile)],
            &[segment(AudioSource::System, 1_000, hostile)],
        );
        // No line starts a heading or list item of its own, and no link but ours exists.
        for line in md.lines().filter(|l| l.contains("head")) {
            assert!(
                !line.starts_with("# head") && !line.starts_with("- bullet"),
                "{line}"
            );
        }
        assert!(!md.contains("](http"));
        assert!(!md.contains("<b>") && !md.contains("![img]"));
        assert!(md.contains("\\[x\\]\\(http://evil.test\\)"));
        assert_eq!(md.matches("](followgrid://play/m-1?t=").count(), 3);
    }

    #[test]
    fn a_paragraph_cannot_open_a_list() {
        for text in ["- item", "+ item", "12. item"] {
            assert!(escape(text).starts_with('\\'), "{text}");
        }
        // The parenthesis form is already escaped with the other markup.
        assert_eq!(escape("3) item"), "3\\) item");
        assert_eq!(escape("2024 plan"), "2024 plan");
    }

    #[test]
    fn a_link_parses_back_to_its_meeting_and_second() {
        let m = meeting("t");
        let link = link(&m, 754_999);
        let url = link.split_once("](").unwrap().1.trim_end_matches(')');
        assert_eq!(url, "followgrid://play/m-1?t=754");
    }

    #[test]
    fn dates_are_right_around_leap_days_and_the_epoch() {
        assert_eq!(utc(0), "1970-01-01 00:00");
        assert_eq!(utc(951_782_400_000), "2000-02-29 00:00");
        assert_eq!(utc(1_709_251_199_000), "2024-02-29 23:59");
        assert_eq!(utc(1_709_251_200_000), "2024-03-01 00:00");
    }

    #[test]
    fn the_file_name_is_the_date_and_a_title_that_cannot_leave_the_directory() {
        let name = |title: &str| export_file_name(&meeting(title));
        assert_eq!(name("Weekly sync"), "2023-11-14 Weekly sync.md");
        assert_eq!(
            name("Réunion équipe 日本語"),
            "2023-11-14 Réunion équipe 日本語.md"
        );
        assert_eq!(
            name("a/b\\c:d*e?f\"g<h>i|j"),
            "2023-11-14 a b c d e f g h i j.md"
        );
        assert_eq!(name("../../etc/passwd"), "2023-11-14 etc passwd.md");
        assert_eq!(name("..\\..\\x"), "2023-11-14 x.md");
        assert_eq!(
            name("one\ntwo\0three\t four"),
            "2023-11-14 one two three four.md"
        );
        assert_eq!(name(".hidden"), "2023-11-14 hidden.md");
        for empty in ["", "   ", "...", " . ", "/", "\n"] {
            assert_eq!(name(empty), "2023-11-14 Meeting.md", "{empty:?}");
        }
    }

    #[test]
    fn a_long_title_is_cut_on_a_character_and_never_ends_in_a_space_or_a_dot() {
        let name = export_file_name(&meeting(&"é".repeat(200)));
        assert_eq!(name, format!("2023-11-14 {}.md", "é".repeat(80)));
        let spaced = export_file_name(&meeting(&format!("{} tail", "a".repeat(79))));
        assert_eq!(spaced, format!("2023-11-14 {}.md", "a".repeat(79)));
    }
}
