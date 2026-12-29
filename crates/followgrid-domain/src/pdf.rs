//! A document as a PDF, written with the two standard fonts every PDF reader has (Helvetica and
//! Helvetica-Bold), so no font file or library is needed.
//!
//! shortcut: only the WinAnsi characters are written (Western European letters and punctuation);
//! any other character becomes `?`. Upgrade by embedding a TrueType font when a language outside
//! that set must be exported.

use crate::markdown::{Block, LineKind, lines_of};
use std::fmt::Write as _;

const PAGE_WIDTH: f32 = 595.0;
const PAGE_HEIGHT: f32 = 842.0;
const MARGIN: f32 = 56.0;
const TEXT_WIDTH: f32 = PAGE_WIDTH - 2.0 * MARGIN;
/// The width the bullet and its gap take at the left of a list item.
const HANGING: f32 = 14.0;

/// Widths of Helvetica for the bytes 0x20 to 0x7E, in thousandths of the font size.
const ASCII_WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278,
    278, // space to /
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // 0 to 9
    278, 278, 584, 584, 584, 556, 1015, // : to @
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, // A to M
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, // N to Z
    278, 278, 278, 469, 556, 333, // [ to `
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, // a to m
    556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, // n to z
    334, 260, 334, 584, // { to ~
];

/// Widths for 0xA0 to 0xFF.
const LATIN1_WIDTHS: [u16; 96] = [
    278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333, // A0
    400, 584, 333, 333, 333, 556, 537, 278, 333, 333, 365, 556, 834, 834, 834, 611, // B0
    667, 667, 667, 667, 667, 667, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278, // C0
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611, // D0
    556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278, // E0
    556, 556, 556, 556, 556, 556, 556, 584, 611, 556, 556, 556, 556, 500, 556, 500, // F0
];

/// The WinAnsi bytes 0x80 to 0x9F and the characters they stand for, with their widths.
const WINANSI_HIGH: [(char, u8, u16); 27] = [
    ('€', 0x80, 556),
    ('‚', 0x82, 222),
    ('ƒ', 0x83, 556),
    ('„', 0x84, 333),
    ('…', 0x85, 1000),
    ('†', 0x86, 556),
    ('‡', 0x87, 556),
    ('ˆ', 0x88, 333),
    ('‰', 0x89, 1000),
    ('Š', 0x8A, 667),
    ('‹', 0x8B, 333),
    ('Œ', 0x8C, 1000),
    ('Ž', 0x8E, 611),
    ('‘', 0x91, 222),
    ('’', 0x92, 222),
    ('“', 0x93, 333),
    ('”', 0x94, 333),
    ('•', 0x95, 350),
    ('–', 0x96, 556),
    ('—', 0x97, 1000),
    ('˜', 0x98, 333),
    ('™', 0x99, 1000),
    ('š', 0x9A, 500),
    ('›', 0x9B, 333),
    ('œ', 0x9C, 944),
    ('ž', 0x9E, 500),
    ('Ÿ', 0x9F, 667),
];

/// The WinAnsi byte for a character: itself for ASCII and Latin-1, `?` outside the set.
fn winansi(c: char) -> u8 {
    match c {
        '\t' | '\u{202F}' => b' ',
        ' '..='~' | '\u{A0}'..='\u{FF}' => c as u8,
        _ => WINANSI_HIGH
            .iter()
            .find(|(known, _, _)| *known == c)
            .map_or(b'?', |(_, byte, _)| *byte),
    }
}

/// The width of a byte in Helvetica, in thousandths of the font size.
fn width(byte: u8) -> u16 {
    match byte {
        0x20..=0x7E => ASCII_WIDTHS[usize::from(byte - 0x20)],
        0xA0..=0xFF => LATIN1_WIDTHS[usize::from(byte - 0xA0)],
        _ => WINANSI_HIGH
            .iter()
            .find(|(_, known, _)| *known == byte)
            .map_or(556, |(_, _, w)| *w),
    }
}

/// Text width in points. Bold is estimated as 7 % wider than regular, which keeps wrapped lines inside
/// the margin without a second table.
fn measure(text: &[u8], size: f32, bold: bool) -> f32 {
    let units: u32 = text.iter().map(|b| u32::from(width(*b))).sum();
    let regular = units as f32 * size / 1000.0;
    if bold { regular * 1.07 } else { regular }
}

/// Breaks `text` into lines no wider than `max` points: at spaces, or inside a word that is too long.
fn wrap(text: &[u8], size: f32, bold: bool, max: f32) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let mut line: Vec<u8> = Vec::new();
    for word in text.split(|b| *b == b' ').filter(|w| !w.is_empty()) {
        let mut word = word;
        loop {
            let joined = if line.is_empty() {
                word.to_vec()
            } else {
                [line.as_slice(), b" ", word].concat()
            };
            if measure(&joined, size, bold) <= max {
                line = joined;
                break;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                continue;
            }
            // A single word wider than the line: cut it where it stops fitting.
            let mut cut = 1;
            while cut < word.len() && measure(&word[..=cut], size, bold) <= max {
                cut += 1;
            }
            lines.push(word[..cut].to_vec());
            word = &word[cut..];
            if word.is_empty() {
                break;
            }
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// A PDF string literal: printable ASCII as is, parentheses and backslash escaped, the rest in octal.
fn literal(bytes: &[u8]) -> String {
    let mut out = String::from("(");
    for &b in bytes {
        match b {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(char::from(b));
            }
            0x20..=0x7E => out.push(char::from(b)),
            _ => {
                let _ = write!(out, "\\{b:03o}");
            }
        }
    }
    out.push(')');
    out
}

/// `text` as the PDF shows it: a character its two fonts cannot write becomes `?`.
#[must_use]
pub fn pdf_text(text: &str) -> String {
    text.chars()
        .map(|c| match winansi(c) {
            b'?' => '?',
            b' ' => ' ',
            _ => c,
        })
        .collect()
}

fn encode(text: &str) -> Vec<u8> {
    text.chars().map(winansi).collect()
}

struct Style {
    bold: bool,
    size: f32,
    leading: f32,
    before: f32,
    after: f32,
    /// Grey level for the text, 0 being black.
    grey: f32,
}

const TITLE: Style = Style {
    bold: true,
    size: 20.0,
    leading: 26.0,
    before: 0.0,
    after: 4.0,
    grey: 0.0,
};
const META: Style = Style {
    bold: false,
    size: 10.0,
    leading: 14.0,
    before: 0.0,
    after: 12.0,
    grey: 0.44,
};
const BODY: Style = Style {
    bold: false,
    size: 10.5,
    leading: 15.0,
    before: 0.0,
    after: 8.0,
    grey: 0.0,
};
const ITEM: Style = Style {
    bold: false,
    size: 10.5,
    leading: 15.0,
    before: 0.0,
    after: 3.0,
    grey: 0.0,
};

const HEADING: Style = Style {
    bold: true,
    size: 14.0,
    leading: 20.0,
    before: 12.0,
    after: 4.0,
    grey: 0.0,
};
const SUBHEADING: Style = Style {
    bold: true,
    size: 11.5,
    leading: 16.0,
    before: 6.0,
    after: 3.0,
    grey: 0.0,
};

/// Pages being filled from the top down: the finished ones and the one in progress.
struct Layout {
    pages: Vec<String>,
    page: String,
    /// Distance from the bottom of the page to the next line's baseline.
    y: f32,
}

impl Layout {
    fn new() -> Self {
        Self {
            pages: Vec::new(),
            page: String::new(),
            y: PAGE_HEIGHT - MARGIN,
        }
    }

    fn skip(&mut self, points: f32) {
        self.y -= points;
    }

    /// Writes `text` (already encoded) wrapped inside `indent`, leaving `bullet` at the first line.
    fn paragraph(&mut self, text: &[u8], style: &Style, indent: f32, bullet: bool) {
        self.skip(style.before);
        let lines = wrap(text, style.size, style.bold, TEXT_WIDTH - indent);
        for (n, line) in lines.iter().enumerate() {
            if self.y - style.leading < MARGIN {
                self.pages.push(std::mem::take(&mut self.page));
                self.y = PAGE_HEIGHT - MARGIN;
            }
            self.y -= style.leading;
            let font = if style.bold { "F2" } else { "F1" };
            let page = &mut self.page;
            let _ = writeln!(page, "{} g", style.grey);
            if bullet && n == 0 {
                let _ = writeln!(
                    page,
                    "BT /F1 {} Tf {} {} Td (\\225) Tj ET",
                    style.size,
                    MARGIN + indent - HANGING,
                    self.y
                );
            }
            let _ = writeln!(
                page,
                "BT /{font} {} Tf {} {} Td {} Tj ET",
                style.size,
                MARGIN + indent,
                self.y,
                literal(line)
            );
        }
        self.skip(style.after);
    }
}

/// The PDF of `blocks`, titled `title` in the document properties.
#[must_use]
pub fn pdf_of(title: &str, blocks: &[Block]) -> Vec<u8> {
    let mut layout = Layout::new();
    let mut lines = lines_of(blocks).into_iter().peekable();
    while let Some(line) = lines.next() {
        let style = match line.kind {
            LineKind::Title => &TITLE,
            LineKind::Meta => &META,
            LineKind::Heading => &HEADING,
            LineKind::Subheading => &SUBHEADING,
            LineKind::Text => &BODY,
            LineKind::Item => &ITEM,
        };
        let item = line.kind == LineKind::Item;
        let indent = if item { HANGING } else { 0.0 };
        layout.paragraph(&encode(&line.text), style, indent, item);
        // A little room after a list.
        if item && lines.peek().is_none_or(|next| next.kind != LineKind::Item) {
            layout.skip(5.0);
        }
    }

    layout.pages.push(std::mem::take(&mut layout.page));
    // Objects: 1 catalog, 2 page tree, 3 and 4 fonts, 5 properties, then a page and its content each.
    let count = layout.pages.len();
    let kids: String = (0..count).map(|n| format!("{} 0 R ", 6 + 2 * n)).collect();
    let mut bodies: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>").into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
            .to_vec(),
        format!(
            "<< /Title {} /Producer (Followgrid) >>",
            literal(&encode(title))
        )
        .into_bytes(),
    ];
    for (n, content) in layout.pages.iter().enumerate() {
        bodies.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                7 + 2 * n
            )
            .into_bytes(),
        );
        let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        stream.extend_from_slice(content.as_bytes());
        stream.extend_from_slice(b"endstream");
        bodies.push(stream);
    }

    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::with_capacity(bodies.len());
    for (n, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", n + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", bodies.len() + 1);
    for offset in offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        bodies.len() + 1
    );
    out.extend_from_slice(table.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::Item;

    fn text(bytes: &[u8]) -> String {
        bytes.iter().map(|b| char::from(*b)).collect()
    }

    #[test]
    fn the_structure_is_a_valid_pdf_whose_offsets_point_at_their_objects() {
        let blocks = [
            Block::Title("Weekly".into()),
            Block::Paragraph("Hello (world) \\ done".into()),
        ];
        let pdf = text(&pdf_of("Weekly", &blocks));
        assert!(pdf.starts_with("%PDF-1.4\n") && pdf.ends_with("%%EOF\n"));
        let xref = pdf.rfind("startxref\n").unwrap();
        let start: usize = pdf[xref + 10..].lines().next().unwrap().parse().unwrap();
        assert!(pdf[start..].starts_with("xref\n0 8\n"));
        for (n, entry) in pdf[start..].lines().skip(3).take(7).enumerate() {
            let offset: usize = entry[..10].parse().unwrap();
            assert!(
                pdf[offset..].starts_with(&format!("{} 0 obj", n + 1)),
                "{entry}"
            );
        }
        assert!(pdf.contains("/Count 1") && pdf.contains("\\(world\\) \\\\ done"));
    }

    #[test]
    fn text_maps_to_winansi_and_anything_else_is_a_question_mark() {
        assert_eq!(encode("é…’日"), [0xE9, 0x85, 0x92, b'?']);
        assert_eq!(encode("a\tb\u{202F}c"), b"a b c");
        assert_eq!(literal(&encode("é")), "(\\351)");
        assert_eq!(pdf_text("é…’日?\u{202F}"), "é…’?? ");
    }

    #[test]
    fn lines_wrap_inside_the_width_and_a_huge_word_is_cut() {
        let words = "lorem ipsum dolor sit amet ".repeat(40);
        for line in wrap(words.as_bytes(), 10.5, false, 200.0) {
            assert!(measure(&line, 10.5, false) <= 200.0);
        }
        let long = "x".repeat(300);
        let lines = wrap(long.as_bytes(), 10.5, false, 200.0);
        assert!(lines.len() > 1 && lines.iter().all(|l| measure(l, 10.5, false) <= 200.0));
        assert_eq!(lines.concat(), long.as_bytes());
    }

    #[test]
    fn a_long_document_runs_on_to_more_pages_and_an_empty_one_has_one() {
        let long = Block::List(
            (0..200)
                .map(|n| Item {
                    text: format!("line {n}"),
                    ..Item::default()
                })
                .collect(),
        );
        let pdf = text(&pdf_of("Long", &[long]));
        let pages: usize = pdf
            .split("/Count ")
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(pages > 1);
        assert!(text(&pdf_of("", &[])).contains("/Count 1"));
    }
}
