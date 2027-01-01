//! Finds the user's lines that only repeat what the speakers played. The sound comparison leaves
//! pieces of the echo, often the first words after a pause; their words give them away.

use followgrid_audio::EchoMask;
use followgrid_domain::{AudioSource, TranscriptSegment};

/// The two channels are cut into lines on their own, so their times differ a little.
const REACH_MS: i64 = 2_000;
/// Share of a line's words, in percent, that the other side must have said in the same order.
/// Both channels are transcribed apart, so an echo rarely matches word for word.
const SAME_WORDS_PERCENT: usize = 75;

/// The keys of the microphone's lines to leave out. Only where the speakers were heard in the
/// microphone: with headphones, a user who repeats the other side is kept.
pub(crate) fn echoed_lines(lines: &[(i64, TranscriptSegment)], echo: &EchoMask) -> Vec<i64> {
    lines
        .iter()
        .filter(|(_, line)| {
            line.source == AudioSource::Mic && echo.heard_around(line.start_ms, line.end_ms)
        })
        .filter(|(_, line)| {
            let played: Vec<String> = lines
                .iter()
                .map(|(_, other)| other)
                .filter(|other| {
                    other.source == AudioSource::System
                        && other.end_ms > line.start_ms - REACH_MS
                        && other.start_ms < line.end_ms + REACH_MS
                })
                .flat_map(|other| words(&other.text))
                .collect();
            repeats(&words(&line.text), &played)
        })
        .map(|(key, _)| *key)
        .collect()
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether enough of `said` is in `played`, in the same order (longest common subsequence).
fn repeats(said: &[String], played: &[String]) -> bool {
    let mut common = vec![0_usize; played.len() + 1];
    for word in said {
        let mut before = 0;
        for (i, other) in played.iter().enumerate() {
            let above = common[i + 1];
            common[i + 1] = if word == other {
                before + 1
            } else {
                above.max(common[i])
            };
            before = above;
        }
    }
    !said.is_empty() && common[played.len()] * 100 >= said.len() * SAME_WORDS_PERCENT
}

#[cfg(test)]
mod tests {
    use super::*;
    use followgrid_audio::Loudness;
    use followgrid_domain::MeetingId;

    /// Twenty seconds of a sound of changing loudness, played and heard softer.
    fn speakers_heard() -> EchoMask {
        let channel = |gain: f32| {
            let mut loudness = Loudness::default();
            let samples: Vec<f32> = (0..320_000_usize)
                .map(|i| {
                    let level = ((i / 1_600) * 7 % 11) as f32 / 11.0;
                    let phase = std::f32::consts::TAU * 600.0 * (i % 16_000) as f32 / 16_000.0;
                    gain * level * phase.sin()
                })
                .collect();
            loudness.push(&samples);
            loudness
        };
        EchoMask::new(&channel(0.1), &channel(0.5))
    }

    fn lines(all: &[(AudioSource, i64, i64, &str)]) -> Vec<(i64, TranscriptSegment)> {
        let id = MeetingId::new("m1").unwrap();
        (0..)
            .zip(all)
            .map(|(key, (source, start, end, text))| {
                let line = TranscriptSegment::new(
                    id.clone(),
                    *source,
                    *start,
                    *end,
                    (*text).to_owned(),
                    None,
                );
                (key, line.unwrap())
            })
            .collect()
    }

    use AudioSource::{Mic, System};

    #[test]
    fn pieces_of_what_the_speakers_played_are_left_out() {
        let all = lines(&[
            (System, 0, 2_000, "They need a blue-sky plan, every time."),
            (
                System,
                2_500,
                5_000,
                "Then the team wrote their own version.",
            ),
            (Mic, 100, 1_900, "They need a bluesky plan every time"),
            (Mic, 2_400, 5_500, "Then their own"),
        ]);
        assert_eq!(echoed_lines(&all, &speakers_heard()), [2, 3]);
    }

    #[test]
    fn the_users_own_words_are_kept() {
        let all = lines(&[
            (System, 0, 3_000, "Can we ship the new version this week?"),
            (Mic, 3_200, 6_000, "Yes, I will ship it on Thursday."),
            // The same words much later are the user's.
            (Mic, 15_000, 17_000, "Can we ship the new version?"),
        ]);
        assert!(echoed_lines(&all, &speakers_heard()).is_empty());
    }

    #[test]
    fn with_headphones_a_repeated_line_is_kept() {
        let all = lines(&[
            (System, 0, 2_000, "Is Thursday fine?"),
            (Mic, 2_100, 3_000, "Is Thursday fine?"),
        ]);
        assert!(echoed_lines(&all, &EchoMask::default()).is_empty());
    }
}
