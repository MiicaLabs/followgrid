//! A document as a DOCX: a ZIP of three XML parts, stored without compression, so no archive
//! library is needed.

use followgrid_domain::Block;
use std::fmt::Write as _;

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

/// Text as XML character data: markup characters escaped, characters XML cannot hold dropped.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(' '),
            c if c.is_control() || matches!(c, '\u{FFFE}' | '\u{FFFF}') => {}
            c => out.push(c),
        }
    }
    out
}

/// A paragraph: `size` is in half points, `bold` and `grey` shape the single run, `indent` is the
/// hanging indent of a list line, in twentieths of a point.
fn paragraph(
    out: &mut String,
    text: &str,
    size: u32,
    bold: bool,
    grey: bool,
    outline: Option<u8>,
    hanging: bool,
) {
    let _ = write!(
        out,
        "<w:p><w:pPr><w:spacing w:before=\"{}\" w:after=\"{}\"/>",
        if outline.is_some() { 200 } else { 0 },
        if hanging { 60 } else { 140 }
    );
    if hanging {
        out.push_str("<w:ind w:left=\"360\" w:hanging=\"260\"/>");
    }
    if let Some(level) = outline {
        let _ = write!(out, "<w:outlineLvl w:val=\"{}\"/>", level.saturating_sub(1));
    }
    out.push_str("</w:pPr><w:r><w:rPr>");
    if bold {
        out.push_str("<w:b/>");
    }
    if grey {
        out.push_str("<w:color w:val=\"707070\"/>");
    }
    let _ = write!(
        out,
        "<w:sz w:val=\"{size}\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
        escape(text)
    );
}

fn document_xml(blocks: &[Block]) -> String {
    let mut body = String::new();
    for block in blocks {
        match block {
            Block::Title(text) => paragraph(&mut body, text, 40, true, false, None, false),
            Block::Meta(text) => paragraph(&mut body, text, 20, false, true, None, false),
            Block::Heading { level, text } => {
                let size = if *level <= 2 { 28 } else { 23 };
                paragraph(&mut body, text, size, true, false, Some(*level), false);
            }
            Block::Paragraph(text) | Block::Note(text) => {
                for line in text.lines() {
                    paragraph(&mut body, line, 21, false, false, None, false);
                }
            }
            Block::List(items) => {
                for item in items {
                    paragraph(
                        &mut body,
                        &format!("• {}", item.plain()),
                        21,
                        false,
                        false,
                        None,
                        true,
                    );
                }
            }
        }
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"709\" w:footer=\"709\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    )
}

/// CRC-32 (the ZIP and PNG polynomial), bit by bit: archives here are a few kilobytes.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// A ZIP archive of `files`, each stored as is. Names are UTF-8; the timestamp is the ZIP epoch.
fn zip_stored(files: &[(&str, &[u8])]) -> Vec<u8> {
    const DATE: u16 = 0x0021; // 1980-01-01
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let (size, name_len) = (data.len() as u32, name.len() as u16);
        let common = |out: &mut Vec<u8>| {
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
            out.extend_from_slice(&0u16.to_le_bytes()); // stored
            out.extend_from_slice(&0u16.to_le_bytes()); // time
            out.extend_from_slice(&DATE.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes()); // compressed
            out.extend_from_slice(&size.to_le_bytes()); // uncompressed
            out.extend_from_slice(&name_len.to_le_bytes());
        };
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        common(&mut out);
        out.extend_from_slice(&0u16.to_le_bytes()); // extra length
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        common(&mut central);
        central.extend_from_slice(&[0; 2 + 2 + 2 + 2 + 4]); // extra, comment, disk, internal, external
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let (start, size) = (out.len() as u32, central.len() as u32);
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]); // disk numbers
    let count = files.len() as u16;
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment length
    out
}

/// The DOCX of `blocks`.
pub(crate) fn docx_of(blocks: &[Block]) -> Vec<u8> {
    zip_stored(&[
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", ROOT_RELS.as_bytes()),
        ("word/document.xml", document_xml(blocks).as_bytes()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use followgrid_domain::Item;

    /// Reads the stored files back from the end-of-directory record.
    fn read_back(zip: &[u8]) -> Vec<(String, Vec<u8>, u32)> {
        let u16_at = |at: usize| usize::from(u16::from_le_bytes([zip[at], zip[at + 1]]));
        let u32_at = |at: usize| {
            u32::from_le_bytes([zip[at], zip[at + 1], zip[at + 2], zip[at + 3]]) as usize
        };
        let end = zip.len() - 22;
        assert_eq!(u32_at(end), 0x0605_4B50);
        let (count, mut at) = (u16_at(end + 10), u32_at(end + 16));
        let mut files = Vec::new();
        for _ in 0..count {
            assert_eq!(u32_at(at), 0x0201_4B50);
            let (crc, size, name_len, local) = (
                u32_at(at + 16),
                u32_at(at + 24),
                u16_at(at + 28),
                u32_at(at + 42),
            );
            let name = String::from_utf8(zip[at + 46..at + 46 + name_len].to_vec()).unwrap();
            assert_eq!(u32_at(local), 0x0403_4B50);
            let data_at = local + 30 + u16_at(local + 26);
            files.push((name, zip[data_at..data_at + size].to_vec(), crc as u32));
            at += 46 + name_len;
        }
        files
    }

    #[test]
    fn the_crc_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn the_archive_reads_back_with_its_files_and_checksums() {
        let files = read_back(&docx_of(&[Block::Title("Weekly".into())]));
        let names: Vec<_> = files.iter().map(|(n, _, _)| n.as_str()).collect();
        assert_eq!(
            names,
            ["[Content_Types].xml", "_rels/.rels", "word/document.xml"]
        );
        for (_, data, crc) in &files {
            assert_eq!(crc32(data), *crc);
        }
        assert!(String::from_utf8_lossy(&files[2].1).contains(">Weekly</w:t>"));
    }

    #[test]
    fn text_is_escaped_as_xml_and_unusable_characters_are_dropped() {
        let blocks = [
            Block::Paragraph("a < b & \"c\" > d\u{0}\u{7}é日".into()),
            Block::List(vec![Item {
                done: true,
                at_ms: Some(65_000),
                text: "</w:t><evil/>".into(),
                ..Item::default()
            }]),
        ];
        let xml = document_xml(&blocks);
        assert!(
            xml.contains("a &lt; b &amp; &quot;c&quot; &gt; dé日"),
            "{xml}"
        );
        assert!(
            xml.contains("• [x] [1:05] &lt;/w:t&gt;&lt;evil/&gt;"),
            "{xml}"
        );
        assert!(!xml.contains("<evil/>"));
    }
}
