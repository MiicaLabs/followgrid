//! A meeting as Markdown for an outside editor. Everything that comes from the meeting or a
//! model is escaped as text, and every link is built from the meeting id and a number only.

use crate::action::{ActionCard, ActionKind, ActionState};
use crate::meeting::{AudioSource, HybridNote, Meeting, TranscriptSegment};
use crate::summary::{MeetingSummary, SummaryItem};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// The language of the headings and speaker names in the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportLanguage {
    #[default]
    En,
    Fr,
}

/// What the file holds. The default is the plain export: summary, notes, transcript and play
/// links, English headings, no validated actions and no AI mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportOptions {
    pub summary: bool,
    pub notes: bool,
    /// The meeting's approved and executed action cards.
    pub actions: bool,
    /// Play links and clock times; without them the text stands alone.
    pub timestamps: bool,
    pub transcript: bool,
    /// Says in the summary heading that the text was written by a model.
    pub mark_ai: bool,
    pub language: ExportLanguage,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            summary: true,
            notes: true,
            actions: false,
            timestamps: true,
            transcript: true,
            mark_ai: false,
            language: ExportLanguage::En,
        }
    }
}

/// The fixed words of the file in one language.
struct Words {
    summary: &'static str,
    summary_ai: &'static str,
    decisions: &'static str,
    action_items: &'static str,
    open_questions: &'static str,
    notes: &'static str,
    actions: &'static str,
    transcript: &'static str,
    marker: &'static str,
    you: &'static str,
    others: &'static str,
}

const fn words(language: ExportLanguage) -> Words {
    match language {
        ExportLanguage::En => Words {
            summary: "Summary",
            summary_ai: "Summary (AI generated)",
            decisions: "Decisions",
            action_items: "Action items",
            open_questions: "Open questions",
            notes: "Notes",
            actions: "Validated actions",
            transcript: "Transcript",
            marker: "Marker",
            you: "You",
            others: "Call participants",
        },
        ExportLanguage::Fr => Words {
            summary: "Compte rendu",
            summary_ai: "Compte rendu (généré par IA)",
            decisions: "Décisions",
            action_items: "Actions à suivre",
            open_questions: "Questions ouvertes",
            notes: "Vos notes",
            actions: "Actions validées",
            transcript: "Transcription",
            marker: "Repère",
            you: "Vous",
            others: "Participants à l'appel",
        },
    }
}

fn kind_label(kind: ActionKind, language: ExportLanguage) -> &'static str {
    match (kind, language) {
        (ActionKind::GmailDraft, ExportLanguage::En) => "Gmail draft",
        (ActionKind::GmailDraft, ExportLanguage::Fr) => "Brouillon Gmail",
        (ActionKind::HubspotNote, ExportLanguage::En) => "HubSpot note",
        (ActionKind::HubspotNote, ExportLanguage::Fr) => "Note HubSpot",
        (ActionKind::LinearIssue, ExportLanguage::En) => "Linear task",
        (ActionKind::LinearIssue, ExportLanguage::Fr) => "Tâche Linear",
        (ActionKind::Webhook, _) => "Webhook",
    }
}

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
    export_file_name_as(meeting, "md")
}

/// The same name with another extension (`pdf`, `docx`).
#[must_use]
pub fn export_file_name_as(meeting: &Meeting, extension: &str) -> String {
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
    format!("{date} {title}.{extension}")
}

/// One piece of the exported document. The Markdown, PDF and DOCX writers each turn a list of
/// blocks into a file, so the three hold the same content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Title(String),
    /// The date and length line under the title.
    Meta(String),
    Heading {
        level: u8,
        text: String,
    },
    /// Text from the meeting or a model, as plain text.
    Paragraph(String),
    /// The user's own Markdown, as written. The Markdown file keeps its markup; the others style the
    /// headings and bullets and drop the other signs.
    Note(String),
    List(Vec<Item>),
}

/// What a line of the paged formats is, which gives it its style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LineKind {
    Title,
    Meta,
    Heading,
    Subheading,
    Text,
    Item,
}

/// One line of the paged formats, without its bullet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    pub kind: LineKind,
    pub text: String,
}

/// The document as the PDF and DOCX files hold it. Their writers and the export preview all read
/// this list, so the preview cannot say more or less than the file.
#[must_use]
pub fn lines_of(blocks: &[Block]) -> Vec<Line> {
    let mut lines = Vec::new();
    for block in blocks {
        let mut push = |kind, text: &str| {
            lines.push(Line {
                kind,
                text: text.to_owned(),
            });
        };
        match block {
            Block::Title(text) => push(LineKind::Title, text),
            Block::Meta(text) => push(LineKind::Meta, text),
            Block::Heading { level, text } if *level <= 2 => push(LineKind::Heading, text),
            Block::Heading { text, .. } => push(LineKind::Subheading, text),
            // A line break in the text starts a new line.
            Block::Paragraph(text) => text.lines().for_each(|line| push(LineKind::Text, line)),
            Block::Note(text) => text.lines().for_each(|line| {
                let (kind, words) = note_line(line);
                push(kind, &words);
            }),
            Block::List(items) => {
                items
                    .iter()
                    .for_each(|item| push(LineKind::Item, &item.plain()));
            }
        }
    }
    lines
}

/// One line of the editor's Markdown without its signs. The editor escapes the signs the user
/// typed, so an unescaped one is always markup.
fn note_line(line: &str) -> (LineKind, String) {
    let line = line.trim_start();
    let after_hashes = line.trim_start_matches('#');
    let (kind, rest) = match after_hashes.strip_prefix(' ') {
        Some(rest) if after_hashes.len() < line.len() => (LineKind::Subheading, rest),
        _ => match line.strip_prefix("- ") {
            Some(rest) => (LineKind::Item, rest),
            None => (LineKind::Text, line),
        },
    };
    let mut words = String::with_capacity(rest.len());
    let mut chars = rest.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => words.extend(chars.next()),
            '*' => {}
            // A play link keeps its time and loses its address.
            ']' if chars.peek() == Some(&'(') => {
                words.push(c);
                chars.by_ref().find(|&c| c == ')');
            }
            _ => words.push(c),
        }
    }
    (kind, words)
}

/// A list line. `at_ms` leads the line and `cites` follow it; both are empty without timestamps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub done: bool,
    pub at_ms: Option<i64>,
    /// A kind tag written ahead of the text as is (`#decision`).
    pub tag: Option<String>,
    pub who: Option<String>,
    pub text: String,
    pub cites: Vec<i64>,
}

impl Item {
    /// The line as plain text for the formats that have no Markdown: `[x] [1:05] #decision Ann: text [0:12]`.
    #[must_use]
    pub fn plain(&self) -> String {
        let mut out = String::new();
        if self.done {
            out.push_str("[x] ");
        }
        if let Some(at) = self.at_ms {
            let _ = write!(out, "[{}] ", clock(at));
        }
        if let Some(tag) = &self.tag {
            let _ = write!(out, "{tag} ");
        }
        if let Some(who) = &self.who {
            let _ = write!(out, "{who}: ");
        }
        out.push_str(&self.text);
        for at in &self.cites {
            let _ = write!(out, " [{}]", clock(*at));
        }
        out.trim_end().to_owned()
    }
}

fn items(list: &[SummaryItem], timestamps: bool) -> Vec<Item> {
    list.iter()
        .map(|item| Item {
            text: item.text.clone(),
            cites: if timestamps {
                item.citations.iter().map(|c| c.at_ms).collect()
            } else {
                Vec::new()
            },
            ..Item::default()
        })
        .collect()
}

fn heading(blocks: &mut Vec<Block>, level: u8, text: &str) {
    blocks.push(Block::Heading {
        level,
        text: text.to_owned(),
    });
}

fn section(blocks: &mut Vec<Block>, title: &str, list: &[SummaryItem], timestamps: bool) {
    if !list.is_empty() {
        heading(blocks, 3, title);
        blocks.push(Block::List(items(list, timestamps)));
    }
}

/// The document a meeting makes under `options`. Notes and transcript are in the order the caller
/// holds them (by time). Only the cards that were approved or executed are listed, by title; their
/// payloads never reach the document.
#[must_use]
pub fn build_document(
    meeting: &Meeting,
    summary: Option<&MeetingSummary>,
    notes: &[HybridNote],
    segments: &[TranscriptSegment],
    cards: &[ActionCard],
    options: &ExportOptions,
) -> Vec<Block> {
    let words = words(options.language);
    let stamps = options.timestamps;
    let at = |ms: i64| stamps.then_some(ms);
    let mut blocks = vec![
        Block::Title(meeting.title.clone()),
        Block::Meta(format!(
            "{} UTC · {}",
            utc(meeting.started_at_ms),
            clock(meeting.duration_ms())
        )),
    ];

    if let Some(summary) = summary.filter(|_| options.summary) {
        heading(
            &mut blocks,
            2,
            if options.mark_ai {
                words.summary_ai
            } else {
                words.summary
            },
        );
        blocks.push(Block::Paragraph(summary.overview.clone()));
        section(&mut blocks, words.decisions, &summary.decisions, stamps);
        section(
            &mut blocks,
            words.action_items,
            &summary.action_items,
            stamps,
        );
        section(
            &mut blocks,
            words.open_questions,
            &summary.open_questions,
            stamps,
        );
    }

    let (own, moments): (Vec<_>, Vec<_>) = notes
        .iter()
        .filter(|_| options.notes)
        .filter(|n| !n.content_md.trim().is_empty() || n.tag.is_some())
        .partition(|n| n.timestamp_ms == MEETING_NOTE_MS && n.tag.is_none());
    if !own.is_empty() || !moments.is_empty() {
        heading(&mut blocks, 2, words.notes);
        blocks.extend(
            own.iter()
                .map(|n| Block::Note(n.content_md.trim().to_owned())),
        );
        let list: Vec<Item> = moments
            .iter()
            .map(|note| {
                let mut item = Item {
                    at_ms: at(note.timestamp_ms),
                    text: note.content_md.clone(),
                    ..Item::default()
                };
                match note.tag.as_deref() {
                    Some("marker") if note.content_md.trim().is_empty() => {
                        words.marker.clone_into(&mut item.text);
                    }
                    Some(kind @ ("decision" | "action" | "question")) => {
                        item.tag = Some(format!("#{kind}"));
                    }
                    _ => {}
                }
                item
            })
            .collect();
        if !list.is_empty() {
            blocks.push(Block::List(list));
        }
    }

    let validated: Vec<Item> = cards
        .iter()
        .filter(|card| {
            options.actions && matches!(card.state, ActionState::Approved | ActionState::Executed)
        })
        .map(|card| Item {
            done: true,
            text: format!(
                "{} · {}",
                kind_label(card.kind, options.language),
                card.title
            ),
            ..Item::default()
        })
        .collect();
    if !validated.is_empty() {
        heading(&mut blocks, 2, words.actions);
        blocks.push(Block::List(validated));
    }

    if options.transcript && !segments.is_empty() {
        heading(&mut blocks, 2, words.transcript);
        blocks.push(Block::List(
            segments
                .iter()
                .map(|s| Item {
                    at_ms: at(s.start_ms),
                    who: Some(
                        match s.source {
                            AudioSource::Mic => words.you,
                            AudioSource::System => words.others,
                        }
                        .to_owned(),
                    ),
                    text: s.text.clone(),
                    ..Item::default()
                })
                .collect(),
        ));
    }
    blocks
}

/// The Markdown file of a document: everything from the meeting or a model is escaped as text, and
/// every link is built from the meeting id and a number only.
#[must_use]
pub fn markdown_of(meeting: &Meeting, blocks: &[Block]) -> String {
    let mut out = String::new();
    for block in blocks {
        match block {
            Block::Title(text) => {
                let _ = write!(out, "# {}\n\n", escape(text));
            }
            Block::Meta(text) => {
                let _ = write!(out, "{text}\n\n");
            }
            Block::Heading { level, text } => {
                let _ = write!(out, "{} {text}\n\n", "#".repeat(usize::from(*level)));
            }
            Block::Paragraph(text) => {
                let _ = write!(out, "{}\n\n", escape(text));
            }
            Block::Note(text) => {
                // The user's own Markdown, as written.
                let _ = write!(out, "{text}\n\n");
            }
            Block::List(list) => {
                for item in list {
                    let mut line = String::from("- ");
                    if item.done {
                        line.push_str("[x] ");
                    }
                    if let Some(at) = item.at_ms {
                        let _ = write!(line, "{} ", link(meeting, at));
                    }
                    let text = escape(&item.text);
                    match (&item.tag, &item.who) {
                        // A kind becomes an Obsidian tag ahead of the text, alone when there is no text.
                        (Some(tag), _) => line.push_str(format!("{tag} {text}").trim_end()),
                        (None, Some(who)) => {
                            let _ = write!(line, "**{who}:** {text}");
                        }
                        (None, None) => line.push_str(&text),
                    }
                    for at in &item.cites {
                        let _ = write!(line, " {}", link(meeting, *at));
                    }
                    let _ = writeln!(out, "{line}");
                }
                out.push('\n');
            }
        }
    }
    out.trim_end().to_owned() + "\n"
}

/// The plain export: [`render_markdown_with`] with the default options and no actions.
#[must_use]
pub fn render_markdown(
    meeting: &Meeting,
    summary: Option<&MeetingSummary>,
    notes: &[HybridNote],
    segments: &[TranscriptSegment],
) -> String {
    render_markdown_with(
        meeting,
        summary,
        notes,
        segments,
        &[],
        &ExportOptions::default(),
    )
}

/// The Markdown of [`build_document`].
#[must_use]
pub fn render_markdown_with(
    meeting: &Meeting,
    summary: Option<&MeetingSummary>,
    notes: &[HybridNote],
    segments: &[TranscriptSegment],
    cards: &[ActionCard],
    options: &ExportOptions,
) -> String {
    markdown_of(
        meeting,
        &build_document(meeting, summary, notes, segments, cards, options),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::ActionOrigin;
    use crate::ids::{ActionCardId, MeetingId};
    use crate::retention::RetentionPolicy;
    use crate::summary::{Citation, CitationKind};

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
- [0:13](followgrid://play/m-1?t=13) **Call participants:** hi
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

    fn card(kind: ActionKind, state: ActionState, title: &str) -> ActionCard {
        let mut card = ActionCard::new_draft(
            ActionCardId::new("a-1").unwrap(),
            MeetingId::new("m-1").unwrap(),
            kind,
            ActionOrigin::Ai,
            title,
            r#"{"to":"secret@example.com"}"#,
        );
        card.state = state;
        card
    }

    fn full_meeting() -> (MeetingSummary, Vec<HybridNote>, Vec<TranscriptSegment>) {
        let summary = MeetingSummary {
            overview: "We ship Friday.".into(),
            decisions: vec![SummaryItem {
                text: "Ship".into(),
                citations: vec![cite(12_999)],
                noted: false,
            }],
            ..MeetingSummary::default()
        };
        let notes = vec![
            note(0, None, "My own note"),
            note(100_000, Some("decision"), "Ship Friday"),
            note(90_000, Some("marker"), ""),
        ];
        let segments = vec![segment(AudioSource::Mic, 12_000, "hello")];
        (summary, notes, segments)
    }

    #[test]
    fn the_default_options_give_the_plain_export() {
        let (summary, notes, segments) = full_meeting();
        let plain = render_markdown(&meeting("Weekly"), Some(&summary), &notes, &segments);
        let with = render_markdown_with(
            &meeting("Weekly"),
            Some(&summary),
            &notes,
            &segments,
            &[card(
                ActionKind::LinearIssue,
                ActionState::Executed,
                "Ticket",
            )],
            &ExportOptions::default(),
        );
        assert_eq!(plain, with);
        assert!(!with.contains("Validated actions") && !with.contains("AI generated"));
    }

    #[test]
    fn each_switch_removes_only_its_part() {
        let (summary, notes, segments) = full_meeting();
        let render = |options: ExportOptions| {
            render_markdown_with(
                &meeting("Weekly"),
                Some(&summary),
                &notes,
                &segments,
                &[],
                &options,
            )
        };
        let all = ExportOptions::default();
        let md = render(ExportOptions {
            summary: false,
            ..all
        });
        assert!(
            !md.contains("## Summary") && md.contains("## Notes") && md.contains("## Transcript")
        );
        let md = render(ExportOptions {
            notes: false,
            ..all
        });
        assert!(
            !md.contains("## Notes") && md.contains("## Summary") && md.contains("## Transcript")
        );
        let md = render(ExportOptions {
            transcript: false,
            ..all
        });
        assert!(
            !md.contains("## Transcript") && md.contains("## Summary") && md.contains("## Notes")
        );
        let md = render(ExportOptions {
            summary: false,
            notes: false,
            transcript: false,
            ..all
        });
        assert_eq!(md, "# Weekly\n\n2023-11-14 22:13 UTC · 1:02:05\n");
    }

    #[test]
    fn without_timestamps_no_link_or_clock_is_left() {
        let (summary, notes, segments) = full_meeting();
        let md = render_markdown_with(
            &meeting("Weekly"),
            Some(&summary),
            &notes,
            &segments,
            &[],
            &ExportOptions {
                timestamps: false,
                ..ExportOptions::default()
            },
        );
        assert!(!md.contains("followgrid://"), "{md}");
        assert!(md.contains("- Ship\n") && md.contains("- #decision Ship Friday\n"));
        assert!(md.contains("- **You:** hello\n"));
    }

    #[test]
    fn only_approved_and_executed_cards_are_listed_and_never_their_payload() {
        let (summary, notes, segments) = full_meeting();
        let cards = [
            card(
                ActionKind::LinearIssue,
                ActionState::Executed,
                "Prepare the *export*",
            ),
            card(
                ActionKind::GmailDraft,
                ActionState::Approved,
                "Write to Claire",
            ),
            card(
                ActionKind::HubspotNote,
                ActionState::PendingReview,
                "Pending",
            ),
            card(ActionKind::Webhook, ActionState::Rejected, "Rejected"),
            card(ActionKind::Webhook, ActionState::Failed, "Failed"),
        ];
        let md = render_markdown_with(
            &meeting("Weekly"),
            Some(&summary),
            &notes,
            &segments,
            &cards,
            &ExportOptions {
                actions: true,
                ..ExportOptions::default()
            },
        );
        assert!(md.contains(
            "## Validated actions\n\n- [x] Linear task · Prepare the \\*export\\*\n- [x] Gmail draft · Write to Claire\n"
        ), "{md}");
        for left_out in ["Pending", "Rejected", "Failed", "secret@example.com"] {
            assert!(!md.contains(left_out), "{left_out}");
        }
    }

    #[test]
    fn the_paged_lines_drop_the_editor_signs_and_keep_the_words() {
        let note = "## Revoir avec **Claire**\n\n- *vite* [1:05](followgrid://play/m1?t=65)\n  - 2\\*3 \\[sic\\]\n\n#tag";
        let lines: Vec<_> = lines_of(&[Block::Note(note.into())])
            .into_iter()
            .map(|line| (line.kind, line.text))
            .collect();
        let expected = [
            (LineKind::Subheading, "Revoir avec Claire"),
            (LineKind::Text, ""),
            (LineKind::Item, "vite [1:05]"),
            (LineKind::Item, "2*3 [sic]"),
            (LineKind::Text, ""),
            (LineKind::Text, "#tag"),
        ];
        assert_eq!(lines, expected.map(|(kind, text)| (kind, text.to_owned())));
    }

    #[test]
    fn the_paged_lines_keep_the_text_as_the_files_write_it() {
        let blocks = build_document(
            &meeting("Weekly"),
            None,
            &[note(0, None, "## Mine\n\n**kept**")],
            &[segment(AudioSource::System, 12_000, "hi")],
            &[],
            &ExportOptions {
                language: ExportLanguage::Fr,
                ..ExportOptions::default()
            },
        );
        let lines: Vec<_> = lines_of(&blocks)
            .into_iter()
            .map(|line| (line.kind, line.text))
            .collect();
        let expected = [
            (LineKind::Title, "Weekly"),
            (LineKind::Meta, "2023-11-14 22:13 UTC · 1:02:05"),
            (LineKind::Heading, "Vos notes"),
            (LineKind::Subheading, "Mine"),
            (LineKind::Text, ""),
            (LineKind::Text, "kept"),
            (LineKind::Heading, "Transcription"),
            (LineKind::Item, "[0:12] Participants à l'appel: hi"),
        ];
        assert_eq!(lines, expected.map(|(kind, text)| (kind, text.to_owned())));
    }

    #[test]
    fn french_headings_and_the_ai_mark_follow_the_options() {
        let (summary, notes, segments) = full_meeting();
        let md = render_markdown_with(
            &meeting("Weekly"),
            Some(&summary),
            &notes,
            &segments,
            &[card(
                ActionKind::LinearIssue,
                ActionState::Executed,
                "Ticket",
            )],
            &ExportOptions {
                actions: true,
                mark_ai: true,
                language: ExportLanguage::Fr,
                ..ExportOptions::default()
            },
        );
        for heading in [
            "## Compte rendu (généré par IA)",
            "### Décisions",
            "## Vos notes",
            "## Actions validées",
            "## Transcription",
        ] {
            assert!(md.contains(heading), "{heading}");
        }
        assert!(
            md.contains("Repère")
                && md.contains("**Vous:** hello")
                && md.contains("Tâche Linear · Ticket")
        );
    }
}
