//! Rules the Windows backend follows that do not need Windows to be tested: how an
//! `HRESULT` becomes a [`CaptureError`], which mix formats are usable, and how a pause in
//! WASAPI's packets is measured. Nothing here uses a Windows type.

use super::CaptureError;
use followgrid_domain::AudioSource;

/// `E_ACCESSDENIED`: Windows refuses desktop apps the microphone in its privacy settings.
pub const E_ACCESSDENIED: i32 = 0x8007_0005_u32 as i32;
/// `E_NOTFOUND` (`HRESULT_FROM_WIN32(ERROR_NOT_FOUND)`): there is no default endpoint.
pub const E_NOTFOUND: i32 = 0x8007_0490_u32 as i32;
/// `AUDCLNT_E_UNSUPPORTED_FORMAT`.
pub const AUDCLNT_E_UNSUPPORTED_FORMAT: i32 = 0x8889_0008_u32 as i32;

/// WASAPI timestamps count 100 ns units.
const UNITS_PER_SECOND: u64 = 10_000_000;
/// Timestamp jitter below this is not a gap (5 ms).
const GAP_TOLERANCE: u64 = UNITS_PER_SECOND / 200;

/// The capture error for a failed call. Only the microphone can be refused by the privacy
/// setting, so `E_ACCESSDENIED` on any other source stays a plain system error.
#[must_use]
pub fn map_hresult(hr: i32, call: &'static str, source: AudioSource) -> CaptureError {
    match hr {
        E_ACCESSDENIED if source == AudioSource::Mic => CaptureError::PermissionDenied,
        E_NOTFOUND => CaptureError::NoDevice(source),
        status => CaptureError::Os { call, status },
    }
}

/// Rate and channel count of a usable shared-mode mix format: 32-bit IEEE float with at
/// least one channel and a non-zero rate. WASAPI delivers it interleaved.
pub fn check_mix_format(
    is_float: bool,
    bits_per_sample: u16,
    channels: u16,
    rate_hz: u32,
) -> Result<(u32, usize), CaptureError> {
    if is_float && bits_per_sample == 32 && channels > 0 && rate_hz > 0 {
        Ok((rate_hz, usize::from(channels)))
    } else {
        Err(CaptureError::Os {
            call: "GetMixFormat",
            status: AUDCLNT_E_UNSUPPORTED_FORMAT,
        })
    }
}

/// The process to capture for an app, among all its processes as `(pid, parent pid)`: the
/// lowest pid whose parent is not one of them, so the capture of its tree takes in the
/// helpers. When every process has a parent among the others (a parent id was reused), the
/// lowest pid overall.
#[must_use]
pub fn root_process(processes: &[(u32, u32)]) -> Option<u32> {
    let is_root = |parent: u32| !processes.iter().any(|(pid, _)| *pid == parent);
    processes
        .iter()
        .filter(|(_, parent)| is_root(*parent))
        .map(|(pid, _)| *pid)
        .min()
        .or_else(|| processes.iter().map(|(pid, _)| *pid).min())
}

/// Measures time a stream delivered nothing for.
///
/// A loopback stream produces no packets while nothing plays, so the packet timestamps are
/// the only way to know how much time passed. Feed it every packet in order; it returns
/// the interleaved samples missing before that packet.
#[derive(Debug)]
pub struct GapTracker {
    rate_hz: u32,
    channels: usize,
    /// Timestamp the next packet should carry if nothing was skipped; unknown until the
    /// first packet when the stream's start could not be read.
    expected: Option<u64>,
}

impl GapTracker {
    /// `origin` is the clock reading (100 ns units, the clock packet timestamps use) when
    /// the stream started, so silence before the first packet counts as a gap too. Pass
    /// `None` when the clock could not be read; the first packet then starts the timeline.
    #[must_use]
    pub fn new(rate_hz: u32, channels: usize, origin: Option<u64>) -> Self {
        Self {
            rate_hz,
            channels,
            expected: origin,
        }
    }

    /// Interleaved samples missing before a packet of `frames` device frames that starts
    /// at `timestamp`, or 0 when it follows the previous packet. A packet whose timestamp
    /// WASAPI flags as unreliable passes `None`: it is taken to follow the previous one.
    pub fn packet(&mut self, timestamp: Option<u64>, frames: u32) -> u64 {
        let expected = self.expected;
        let start = timestamp.or(expected);
        let skipped = start
            .zip(expected)
            .and_then(|(start, expected)| start.checked_sub(expected))
            .filter(|&gap| gap > GAP_TOLERANCE)
            .map_or(0, |gap| {
                let frames =
                    u128::from(gap) * u128::from(self.rate_hz) / u128::from(UNITS_PER_SECOND);
                u64::try_from(frames * self.channels as u128).unwrap_or(u64::MAX)
            });
        // Follow the device clock, so a small error never builds up.
        let duration = u64::from(frames) * UNITS_PER_SECOND / u64::from(self.rate_hz);
        self.expected = start.map(|start| start + duration);
        skipped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hresults_map_to_capture_errors() {
        assert_eq!(
            map_hresult(E_ACCESSDENIED, "Activate", AudioSource::Mic),
            CaptureError::PermissionDenied
        );
        assert_eq!(
            map_hresult(E_NOTFOUND, "GetDefaultAudioEndpoint", AudioSource::System),
            CaptureError::NoDevice(AudioSource::System)
        );
        assert_eq!(
            map_hresult(E_NOTFOUND, "GetDefaultAudioEndpoint", AudioSource::Mic),
            CaptureError::NoDevice(AudioSource::Mic)
        );
        // Loopback has no privacy setting, so a refusal there is just a failed call.
        assert_eq!(
            map_hresult(E_ACCESSDENIED, "Initialize", AudioSource::System),
            CaptureError::Os {
                call: "Initialize",
                status: E_ACCESSDENIED
            }
        );
        assert_eq!(
            map_hresult(-1, "Start", AudioSource::Mic),
            CaptureError::Os {
                call: "Start",
                status: -1
            }
        );
    }

    #[test]
    fn the_codes_match_their_windows_values() {
        assert_eq!(E_ACCESSDENIED as u32, 0x8007_0005);
        assert_eq!(E_NOTFOUND as u32, 0x8007_0490);
        assert_eq!(AUDCLNT_E_UNSUPPORTED_FORMAT as u32, 0x8889_0008);
    }

    #[test]
    fn a_float_mix_format_is_accepted() {
        assert_eq!(check_mix_format(true, 32, 2, 48_000), Ok((48_000, 2)));
        assert_eq!(check_mix_format(true, 32, 1, 44_100), Ok((44_100, 1)));
    }

    #[test]
    fn other_mix_formats_are_rejected() {
        let unsupported = Err(CaptureError::Os {
            call: "GetMixFormat",
            status: AUDCLNT_E_UNSUPPORTED_FORMAT,
        });
        assert_eq!(check_mix_format(false, 16, 2, 48_000), unsupported);
        assert_eq!(check_mix_format(true, 64, 2, 48_000), unsupported);
        assert_eq!(check_mix_format(true, 32, 0, 48_000), unsupported);
        assert_eq!(check_mix_format(true, 32, 2, 0), unsupported);
    }

    #[test]
    fn the_root_process_is_the_one_whose_parent_is_not_the_app() {
        // 40 launched 10 and 11; 11 launched 12 (a helper of a helper).
        let processes = [(12, 11), (10, 40), (11, 10)];
        assert_eq!(root_process(&processes), Some(10));
        assert_eq!(root_process(&[(7, 1)]), Some(7));
        assert_eq!(root_process(&[]), None);
    }

    #[test]
    fn two_instances_pick_the_lowest_root_and_a_parent_cycle_still_answers() {
        assert_eq!(root_process(&[(30, 1), (20, 1)]), Some(20));
        assert_eq!(root_process(&[(5, 6), (6, 5)]), Some(5));
    }

    /// 480 frames at 48 kHz is 10 ms.
    const PACKET: u64 = 100_000;

    #[test]
    fn steady_packets_report_no_gap() {
        let mut gaps = GapTracker::new(48_000, 2, Some(1_000));
        assert_eq!(gaps.packet(Some(1_000), 480), 0);
        assert_eq!(gaps.packet(Some(1_000 + PACKET), 480), 0);
        assert_eq!(gaps.packet(Some(1_000 + 2 * PACKET), 480), 0);
    }

    #[test]
    fn small_timestamp_jitter_is_not_a_gap() {
        let mut gaps = GapTracker::new(48_000, 2, Some(0));
        assert_eq!(gaps.packet(Some(0), 480), 0);
        // 2 ms late.
        assert_eq!(gaps.packet(Some(PACKET + 20_000), 480), 0);
        // The jitter did not build up: the next packet is on time again.
        assert_eq!(gaps.packet(Some(2 * PACKET + 20_000), 480), 0);
    }

    #[test]
    fn a_pause_reports_the_idle_time_as_interleaved_samples() {
        let mut gaps = GapTracker::new(48_000, 2, Some(0));
        assert_eq!(gaps.packet(Some(0), 480), 0);
        // The next packet starts 2 s after the previous one ended.
        let resume = PACKET + 2 * UNITS_PER_SECOND;
        assert_eq!(gaps.packet(Some(resume), 480), 2 * 48_000 * 2);
        assert_eq!(gaps.packet(Some(resume + PACKET), 480), 0);
    }

    #[test]
    fn silence_before_the_first_packet_is_a_gap() {
        let mut gaps = GapTracker::new(48_000, 1, Some(5_000));
        // Nothing played for the first second.
        assert_eq!(gaps.packet(Some(5_000 + UNITS_PER_SECOND), 480), 48_000);
    }

    #[test]
    fn a_timestamp_that_goes_backwards_is_not_a_gap() {
        let mut gaps = GapTracker::new(48_000, 2, Some(1_000_000));
        assert_eq!(gaps.packet(Some(500_000), 480), 0);
        assert_eq!(gaps.packet(Some(500_000 + PACKET), 480), 0);
    }

    #[test]
    fn a_packet_with_an_unreliable_timestamp_is_not_a_gap() {
        let mut gaps = GapTracker::new(48_000, 2, Some(0));
        assert_eq!(gaps.packet(Some(0), 480), 0);
        assert_eq!(gaps.packet(None, 480), 0);
        // The unreliable packet still advanced the position by its own duration.
        assert_eq!(gaps.packet(Some(2 * PACKET), 480), 0);
    }

    #[test]
    fn without_an_origin_the_first_packet_starts_the_timeline() {
        let mut gaps = GapTracker::new(48_000, 2, None);
        assert_eq!(gaps.packet(Some(9 * UNITS_PER_SECOND), 480), 0);
        assert_eq!(gaps.packet(Some(9 * UNITS_PER_SECOND + PACKET), 480), 0);
        let mut untimed = GapTracker::new(48_000, 2, None);
        assert_eq!(untimed.packet(None, 480), 0);
    }
}
