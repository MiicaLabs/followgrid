//! Finds what the microphone only heard from the speakers, by comparing the loudness of both
//! channels over time. Without headphones, the other side of a call reaches the microphone too
//! and would be transcribed twice, the second time as the user's own words.
//!
//! Loudness is compared rather than the waveforms: the two devices run on their own clocks, and
//! a room changes the sound too much to subtract it.

/// Samples per frame: 20 ms at 16 kHz.
const FRAME: usize = 320;
const FRAME_MS: i64 = 20;
const RATE_HZ: f32 = 16_000.0;
/// Centres of the bands loudness is measured in; together they cover speech.
const BANDS_HZ: [f32; 5] = [300.0, 600.0, 1_200.0, 2_400.0, 4_800.0];
const BANDS: usize = BANDS_HZ.len();
const SILENCE_DB: f32 = -90.0;

/// The volume and the devices can change during a call, so each 30 s is judged on its own.
const WINDOW: usize = 1_500;
/// The two channels may be this far apart, either way (1 s).
const MAX_SHIFT: usize = 50;
/// Speaker sound needed to judge a window (2 s); one with less follows the window before it.
const MIN_ACTIVE: usize = 100;
/// Speaker frames this far under the loudest of the window count as pauses.
const ACTIVE_RANGE_DB: f32 = 35.0;
/// How alike both channels must be to call it an echo. On synthetic calls an echo alone scores
/// over 0.8 and two unrelated voices under 0.25. In between, as when both sides talk all along,
/// nothing is removed: a line said twice is better than one of the user's lost.
const MIN_LIKENESS: f32 = 0.55;
/// The echo's level is read from one part in `CLEAREST` of the window, in parts of 1 s.
const PART: usize = 50;
const CLEAREST: usize = 4;
/// How fast a room is taken to go quiet, per frame.
const ROOM_DECAY_DB: f32 = 1.5;
/// The microphone must be this much louder than the expected echo to be the user speaking.
const VOICE_MARGIN_DB: f32 = 5.0;
/// The user is speaking when enough frames around say so; half a second around is kept too, so
/// that no word is cut.
const VOTE_REACH: usize = 5;
const VOTES: usize = 5;
const KEEP_REACH: usize = 25;

/// Parts of what was kept (2 s) that are this much like the speakers' sound are still an echo.
const SAME_PART: usize = 100;
const SAME_STEP: usize = 25;
const SAME_SOUND: f32 = 0.88;

type Bands = [f32; BANDS];

/// A band-pass filter (constant peak gain).
#[derive(Debug, Clone, Copy)]
struct BandPass {
    gain: f32,
    a1: f32,
    a2: f32,
    x: [f32; 2],
    y: [f32; 2],
}

impl BandPass {
    fn new(centre_hz: f32) -> Self {
        let w = std::f32::consts::TAU * centre_hz / RATE_HZ;
        let alpha = w.sin() / 2.0;
        let a0 = 1.0 + alpha;
        Self {
            gain: alpha / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            x: [0.0; 2],
            y: [0.0; 2],
        }
    }

    fn step(&mut self, x: f32) -> f32 {
        let y = self.gain * (x - self.x[1]) - self.a1 * self.y[0] - self.a2 * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// The loudness of one 16 kHz channel, band by band, frame by frame.
#[derive(Debug)]
pub struct Loudness {
    filters: [BandPass; BANDS],
    sums: Bands,
    filled: usize,
    frames: Vec<Bands>,
}

impl Default for Loudness {
    fn default() -> Self {
        Self {
            filters: BANDS_HZ.map(BandPass::new),
            sums: [0.0; BANDS],
            filled: 0,
            frames: Vec::new(),
        }
    }
}

impl Loudness {
    /// Adds the next samples; a last partial frame is left out.
    pub fn push(&mut self, samples: &[f32]) {
        for &sample in samples {
            for (filter, sum) in self.filters.iter_mut().zip(&mut self.sums) {
                let y = filter.step(sample);
                *sum += y * y;
            }
            self.filled += 1;
            if self.filled == FRAME {
                self.frames.push(
                    self.sums
                        .map(|sum| (10.0 * (sum / FRAME as f32).log10()).max(SILENCE_DB)),
                );
                self.sums = [0.0; BANDS];
                self.filled = 0;
            }
        }
    }
}

/// How the speakers reach the microphone during one window.
#[derive(Debug, Clone, Copy)]
struct Path {
    /// Frames the microphone lags the speakers by; negative when it leads.
    shift: isize,
    /// Level of the echo against the sound played.
    gain: Bands,
}

/// The microphone frames that hold nothing but the speakers' sound.
#[derive(Debug, Default)]
pub struct EchoMask(Vec<bool>);

impl EchoMask {
    #[must_use]
    pub fn new(mic: &Loudness, speakers: &Loudness) -> Self {
        let played = with_room_decay(&speakers.frames);
        let mut mask = vec![false; mic.frames.len()];
        let mut path = None;
        for (index, heard) in mic.frames.chunks(WINDOW).enumerate() {
            let start = index * WINDOW;
            if let Some(judged) = find_path(heard, &played, start) {
                path = judged;
            }
            if let Some(path) = path {
                mark(heard, &played, start, path, &mut mask[start..]);
            }
        }
        Self(mask)
    }

    /// Whether the speakers were heard in the microphone around `start_ms..end_ms`.
    #[must_use]
    pub fn heard_around(&self, start_ms: i64, end_ms: i64) -> bool {
        let frame = |ms: i64| usize::try_from(ms / FRAME_MS).unwrap_or(0);
        let end = (frame(end_ms) + WINDOW).min(self.0.len());
        let start = frame(start_ms).saturating_sub(WINDOW).min(end);
        self.0[start..end].contains(&true)
    }

    /// Silences the echo in `samples`, whose first one is sample `start` of the microphone.
    pub fn apply(&self, start: u64, samples: &mut [f32]) {
        let start = usize::try_from(start).unwrap_or(usize::MAX);
        for (index, sample) in samples.iter_mut().enumerate() {
            let frame = start.saturating_add(index) / FRAME;
            if self.0.get(frame).copied().unwrap_or(false) {
                *sample = 0.0;
            }
        }
    }
}

/// What the room still carries of the sound played: it rises at once and dies out slowly.
fn with_room_decay(frames: &[Bands]) -> Vec<Bands> {
    let mut held = [SILENCE_DB; BANDS];
    frames
        .iter()
        .map(|frame| {
            for (held, now) in held.iter_mut().zip(frame) {
                *held = now.max(*held - ROOM_DECAY_DB);
            }
            held
        })
        .collect()
}

fn at(frames: &[Bands], index: usize, shift: isize) -> Option<&Bands> {
    frames.get(index.checked_add_signed(-shift)?)
}

/// `None` when too little was played to tell, `Some(None)` when what was played is not heard.
fn find_path(heard: &[Bands], played: &[Bands], start: usize) -> Option<Option<Path>> {
    let level = |frame: &Bands| frame.iter().copied().fold(SILENCE_DB, f32::max);
    let end = (start + heard.len()).min(played.len());
    let loudest = played
        .get(start..end)?
        .iter()
        .map(level)
        .fold(SILENCE_DB, f32::max);
    let floor = (loudest - ACTIVE_RANGE_DB).max(SILENCE_DB + 20.0);

    let reach = MAX_SHIFT as isize;
    let pairs = |shift: isize| -> Vec<(&Bands, &Bands)> {
        heard
            .iter()
            .enumerate()
            .filter_map(|(i, mic)| Some((mic, at(played, start + i, shift)?)))
            .filter(|(_, played)| level(played) > floor)
            .collect()
    };
    let mut best: Option<(f32, isize)> = None;
    for shift in -reach..=reach {
        let pairs = pairs(shift);
        if pairs.len() < MIN_ACTIVE {
            continue;
        }
        let likeness = likeness(&pairs);
        if best.is_none_or(|(top, _)| likeness > top) {
            best = Some((likeness, shift));
        }
    }
    let (likeness, shift) = best?;
    if likeness < MIN_LIKENESS {
        return Some(None);
    }
    // The level of the echo is read where the microphone follows the speakers best: there the
    // user is silent, so their voice does not pass for a louder echo.
    let pairs = pairs(shift);
    let mut parts: Vec<(f32, &[(&Bands, &Bands)])> = pairs
        .chunks(PART)
        .map(|part| (self::likeness(part), part))
        .collect();
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    parts.truncate(parts.len().div_ceil(CLEAREST));
    let gain = std::array::from_fn(|band| {
        let mut ratios: Vec<f32> = parts
            .iter()
            .flat_map(|(_, part)| part.iter())
            .map(|(mic, played)| mic[band] - played[band])
            .collect();
        ratios.sort_by(f32::total_cmp);
        ratios[ratios.len() / 2]
    });
    Some(Some(Path { shift, gain }))
}

/// Correlation of both loudness curves, each band around its own mean.
fn likeness(pairs: &[(&Bands, &Bands)]) -> f32 {
    let count = pairs.len() as f32;
    let (mut both, mut mic_power, mut played_power) = (0.0, 0.0, 0.0);
    for band in 0..BANDS {
        let mic_mean = pairs.iter().map(|(mic, _)| mic[band]).sum::<f32>() / count;
        let played_mean = pairs.iter().map(|(_, played)| played[band]).sum::<f32>() / count;
        for (mic, played) in pairs {
            let (m, p) = (mic[band] - mic_mean, played[band] - played_mean);
            both += m * p;
            mic_power += m * m;
            played_power += p * p;
        }
    }
    // A steady sound has no curve to compare.
    if mic_power < count || played_power < count {
        return 0.0;
    }
    both / (mic_power * played_power).sqrt()
}

/// Marks the frames of a window where the microphone holds no more than the expected echo.
fn mark(heard: &[Bands], played: &[Bands], start: usize, path: Path, mask: &mut [bool]) {
    let quiet: Bands = std::array::from_fn(|band| {
        let mut levels: Vec<f32> = heard.iter().map(|frame| frame[band]).collect();
        levels.sort_by(f32::total_cmp);
        levels[levels.len() / 10]
    });
    let louder: Vec<bool> = heard
        .iter()
        .enumerate()
        .map(|(i, mic)| {
            let excess: f32 = (0..BANDS)
                .map(|band| {
                    let echo = at(played, start + i, path.shift)
                        .map_or(SILENCE_DB, |played| played[band] + path.gain[band]);
                    (mic[band] - echo.max(quiet[band])).clamp(0.0, 20.0)
                })
                .sum();
            excess > VOICE_MARGIN_DB * BANDS as f32
        })
        .collect();
    let around = |flags: &[bool], i: usize, reach: usize| {
        let end = (i + reach + 1).min(flags.len());
        flags[i.saturating_sub(reach)..end]
            .iter()
            .filter(|flag| **flag)
            .count()
    };
    let voice: Vec<bool> = (0..louder.len())
        .map(|i| around(&louder, i, VOTE_REACH) >= VOTES)
        .collect();
    for (i, slot) in mask.iter_mut().take(voice.len()).enumerate() {
        *slot = around(&voice, i, KEEP_REACH) == 0;
    }
    // The volume may change within the window: sound louder than expected that still follows the
    // speakers closely is their echo at its new level, since a voice over it would not.
    let mut from = 0;
    for run in mask[..heard.len()].chunk_by_mut(|a, b| a == b) {
        let first = from;
        from += run.len();
        if run[0] {
            continue;
        }
        // Overlapping parts, so that one of them starts right after the change.
        for begin in (0..run.len()).step_by(SAME_STEP) {
            let end = (begin + SAME_PART).min(run.len());
            let pairs: Vec<(&Bands, &Bands)> = (first + begin..first + end)
                .filter_map(|i| Some((&heard[i], at(played, start + i, path.shift)?)))
                .collect();
            if likeness(&pairs) > SAME_SOUND {
                run[begin..end].fill(true);
            }
            if end == run.len() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = 16_000;

    /// Speech-like sound: syllables of 60 to 250 ms at changing loudness and pitch, with pauses.
    fn voice(seed: u64, seconds: usize) -> Vec<f32> {
        let mut state = seed;
        let mut random = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / 16_777_216.0
        };
        let mut out = Vec::new();
        while out.len() < seconds * SECOND {
            let length = 1_000 + (random() * 3_000.0) as usize;
            let loudness = if random() < 0.25 {
                0.0
            } else {
                0.05 + 0.4 * random()
            };
            let pitch = 250.0 + 2_500.0 * random() * random();
            out.extend((0..length).map(|i| {
                let phase = std::f32::consts::TAU * pitch * i as f32 / RATE_HZ;
                loudness * (phase.sin() + 0.3 * (random() - 0.5))
            }));
        }
        out.truncate(seconds * SECOND);
        out
    }

    /// `sound` as a microphone in the room hears it: later, softer, with two reflections.
    fn heard(sound: &[f32]) -> Vec<f32> {
        let tap = |i: usize, delay: usize| i.checked_sub(delay).map_or(0.0, |i| sound[i]);
        (0..sound.len())
            .map(|i| 0.2 * tap(i, 1_300) + 0.08 * tap(i, 2_100) + 0.04 * tap(i, 3_700))
            .collect()
    }

    /// Share of the seconds in `range` left in the microphone.
    fn kept(mic: &[f32], speakers: &[f32], range: std::ops::Range<usize>) -> f32 {
        let (mut near, mut far) = (Loudness::default(), Loudness::default());
        // Any block size gives the same frames.
        mic.chunks(7_001).for_each(|block| near.push(block));
        far.push(speakers);
        let mut left = vec![1.0; range.len() * SECOND];
        EchoMask::new(&near, &far).apply((range.start * SECOND) as u64, &mut left);
        left.iter().sum::<f32>() / left.len() as f32
    }

    #[test]
    fn a_microphone_that_only_hears_the_speakers_is_silenced() {
        let video = voice(1, 40);
        let left = kept(&heard(&video), &video, 0..40);
        assert!(left < 0.05, "{left}");
    }

    #[test]
    fn the_echo_is_still_removed_after_the_volume_is_raised() {
        let video = voice(1, 40);
        let mut mic = heard(&video);
        for sample in &mut mic[28 * SECOND..] {
            *sample *= 3.0;
        }
        let left = kept(&mic, &video, 28..40);
        assert!(left < 0.05, "{left}");
    }

    #[test]
    fn with_headphones_nothing_is_removed() {
        let left = kept(&voice(2, 40), &voice(1, 40), 0..40);
        assert!((left - 1.0).abs() < 1e-3, "{left}");
    }

    #[test]
    fn the_user_is_kept_when_they_speak_over_the_speakers() {
        let video = voice(1, 40);
        let mut mic = heard(&video);
        let user = voice(2, 40);
        for i in 10 * SECOND..18 * SECOND {
            mic[i] += user[i];
        }
        let left = kept(&mic, &video, 10..18);
        assert!(left > 0.95, "{left}");
        let left = kept(&mic, &video, 20..40);
        assert!(left < 0.05, "{left}");
    }

    #[test]
    fn the_user_is_kept_when_the_speakers_are_silent() {
        let user = voice(2, 40);
        let left = kept(&user, &vec![0.0; 40 * SECOND], 0..40);
        assert!((left - 1.0).abs() < 1e-3, "{left}");
    }

    #[test]
    fn channels_of_any_length_are_accepted() {
        for (mic, speakers) in [(0, 0), (0, 2), (2, 0), (35, 3), (3, 35)] {
            kept(&voice(2, mic), &voice(1, speakers), 0..1);
        }
    }
}
