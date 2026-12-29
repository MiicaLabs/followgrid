//! The `followgrid://play/<meeting id>?t=<seconds>` link, the same canonical form the editor
//! builds. A link comes from outside the app, so only an exact match survives and only the id
//! and the seconds are kept.

use serde::Serialize;

const PREFIX: &str = "followgrid://play/";
const MAX_ID_CHARS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayLink {
    pub meeting_id: String,
    pub seconds: u32,
}

pub fn is_id(text: &str) -> bool {
    (1..=MAX_ID_CHARS).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A non-negative integer with no sign, padding or other characters.
fn seconds(text: &str) -> Option<u32> {
    let canonical = text == "0" || (!text.starts_with('0') && !text.is_empty());
    if !canonical || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `None` for anything but the canonical link.
pub fn parse(link: &str) -> Option<PlayLink> {
    let rest = link.strip_prefix(PREFIX)?;
    let (id, query) = rest.split_once("?t=")?;
    if !is_id(id) {
        return None;
    }
    Some(PlayLink {
        meeting_id: id.to_owned(),
        seconds: seconds(query)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_canonical_link_is_accepted() {
        let link = parse("followgrid://play/m_01-AbC?t=754").unwrap();
        assert_eq!((link.meeting_id.as_str(), link.seconds), ("m_01-AbC", 754));
        assert_eq!(parse("followgrid://play/m1?t=0").unwrap().seconds, 0);
        let longest = format!("followgrid://play/{}?t=1", "a".repeat(64));
        assert!(parse(&longest).is_some());
        assert_eq!(
            parse("followgrid://play/m1?t=4294967295").unwrap().seconds,
            u32::MAX
        );
    }

    #[test]
    fn anything_else_is_dropped() {
        let too_long = format!("followgrid://play/{}?t=1", "a".repeat(65));
        let rejected = [
            "",
            "followgrid://play/",
            "followgrid://play/m1",
            "followgrid://play/m1?",
            "followgrid://play/?t=1",
            "FOLLOWGRID://play/m1?t=1",
            "followgrid://PLAY/m1?t=1",
            "followgrid://open/m1?t=1",
            "http://play/m1?t=1",
            "followgrid://play/m 1?t=1",
            "followgrid://play/m.1?t=1",
            "followgrid://play/m%201?t=1",
            "followgrid://play/m1/extra?t=1",
            "followgrid://play/../m1?t=1",
            "followgrid://user@play/m1?t=1",
            "followgrid://play:80/m1?t=1",
            "followgrid://play/m1?t=",
            "followgrid://play/m1?t=-1",
            "followgrid://play/m1?t=+1",
            "followgrid://play/m1?t=007",
            "followgrid://play/m1?t=1.5",
            "followgrid://play/m1?t=1s",
            "followgrid://play/m1?t=4294967296",
            "followgrid://play/m1?t=99999999999999999999",
            "followgrid://play/m1?t=1&x=2",
            "followgrid://play/m1?x=2&t=1",
            "followgrid://play/m1?t=1#frag",
            "followgrid://play/m1?t=1\n",
            "followgrid://play/m1?t=1?t=2",
            too_long.as_str(),
        ];
        for link in rejected {
            assert_eq!(parse(link), None, "{link:?}");
        }
    }
}
