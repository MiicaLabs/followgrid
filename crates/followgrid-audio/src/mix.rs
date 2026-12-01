//! Sums several capture lanes into one mono timeline, released as whole frames.

/// One source's place on the timeline.
#[derive(Debug, Default, Clone, Copy)]
struct Lane {
    /// Timeline index where this lane's next run lands.
    pos: u64,
    /// Capture index the next run should start at if nothing was missed.
    next_start: u64,
}

/// Mixes runs of samples tagged with a lane and the capture index of their first sample.
///
/// A run that starts after the lane's expected index leaves silence for the difference (a lost
/// device, a ring overrun); one that starts before it is a restarted capture and adds no gap.
/// Time is released once it is `lag` samples behind the newest lane, so a lane that went quiet
/// cannot hold the others back. A run for time already released is dropped.
#[derive(Debug)]
pub struct TimelineMixer {
    frame_samples: usize,
    lag: u64,
    lanes: Vec<Lane>,
    /// Timeline index of `buf[0]`.
    base: u64,
    buf: Vec<f32>,
}

impl TimelineMixer {
    #[must_use]
    pub fn new(frame_samples: usize, lag_samples: u64) -> Self {
        Self {
            frame_samples,
            lag: lag_samples,
            lanes: Vec::new(),
            base: 0,
            buf: Vec::new(),
        }
    }

    /// Adds a run and returns the whole frames that became final, clamped to [-1, 1].
    pub fn push(&mut self, lane: usize, start_sample: u64, samples: &[f32]) -> Vec<f32> {
        if self.lanes.len() <= lane {
            self.lanes.resize(lane + 1, Lane::default());
        }
        let l = &mut self.lanes[lane];
        l.pos += start_sample.saturating_sub(l.next_start);
        l.next_start = start_sample + samples.len() as u64;
        let at = l.pos;
        l.pos += samples.len() as u64;

        // The whole run is already released time: it cannot move the newest lane, so nothing new
        // is released either.
        if at + samples.len() as u64 <= self.base {
            return Vec::new();
        }
        // Drop whatever falls before the released part.
        let skip = usize::try_from(self.base.saturating_sub(at))
            .unwrap_or(usize::MAX)
            .min(samples.len());
        let first = (at + skip as u64 - self.base) as usize;
        let kept = &samples[skip..];
        if self.buf.len() < first + kept.len() {
            self.buf.resize(first + kept.len(), 0.0);
        }
        for (slot, s) in self.buf[first..].iter_mut().zip(kept) {
            *slot += s;
        }
        self.release(self.newest().saturating_sub(self.lag))
    }

    /// Releases everything buffered and moves every lane to its end, so a resumed capture
    /// continues on one timeline. A trailing partial frame stays buffered.
    pub fn flush(&mut self) -> Vec<f32> {
        let end = self.newest();
        for l in &mut self.lanes {
            l.pos = end;
        }
        self.release(end)
    }

    /// Like [`flush`](Self::flush), then pads the last partial frame with silence.
    #[must_use]
    pub fn finish(mut self) -> Vec<f32> {
        let mut out = self.flush();
        if !self.buf.is_empty() {
            self.buf.resize(self.frame_samples, 0.0);
            out.extend(self.buf.iter().map(|s| s.clamp(-1.0, 1.0)));
        }
        out
    }

    fn newest(&self) -> u64 {
        self.lanes.iter().map(|l| l.pos).max().unwrap_or(0)
    }

    fn release(&mut self, end: u64) -> Vec<f32> {
        // Time nobody wrote to (a trailing hole) is silence.
        let span = end.saturating_sub(self.base) as usize;
        if self.buf.len() < span {
            self.buf.resize(span, 0.0);
        }
        let n = span / self.frame_samples * self.frame_samples;
        self.base += n as u64;
        self.buf.drain(..n).map(|s| s.clamp(-1.0, 1.0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: usize = 4;

    fn mixer(lag: u64) -> TimelineMixer {
        TimelineMixer::new(F, lag)
    }

    #[test]
    fn aligned_lanes_are_summed() {
        let mut m = mixer(0);
        let mut out = m.push(0, 0, &[0.25; 4]);
        out.extend(m.push(1, 0, &[0.5; 4]));
        // Lane 0 alone was released at once (lag 0), so lane 1's run is late and dropped.
        assert_eq!(out, vec![0.25; 4]);

        let mut m = mixer(8);
        let mut out = m.push(0, 0, &[0.25; 8]);
        out.extend(m.push(1, 0, &[0.5; 8]));
        out.extend(m.flush());
        assert_eq!(out, vec![0.75; 8]);
    }

    #[test]
    fn a_hole_in_one_lane_is_silence_and_the_other_lane_is_intact() {
        let mut m = mixer(4);
        let mut out = m.push(0, 0, &[0.5; 4]);
        out.extend(m.push(1, 0, &[0.25; 4]));
        // Lane 1 misses 4 samples, lane 0 keeps going.
        out.extend(m.push(0, 4, &[0.5; 4]));
        out.extend(m.push(1, 8, &[0.25; 4]));
        out.extend(m.push(0, 8, &[0.5; 4]));
        out.extend(m.flush());
        let expect: Vec<f32> = [0.75; 4]
            .into_iter()
            .chain([0.5; 4])
            .chain([0.75; 4])
            .collect();
        assert_eq!(out, expect);
    }

    #[test]
    fn a_restarted_lane_adds_no_gap() {
        let mut m = mixer(0);
        let mut out = m.push(0, 0, &[0.5; 4]);
        // Capture restarted: indexes begin again at 0.
        out.extend(m.push(0, 0, &[0.25; 4]));
        assert_eq!(out, [vec![0.5; 4], vec![0.25; 4]].concat());
    }

    #[test]
    fn the_sum_is_clamped() {
        let mut m = mixer(4);
        let mut out = m.push(0, 0, &[0.9; 4]);
        out.extend(m.push(1, 0, &[0.9; 4]));
        out.extend(m.flush());
        assert_eq!(out, vec![1.0; 4]);
    }

    #[test]
    fn a_stalled_lane_does_not_hold_time_back() {
        let mut m = mixer(4);
        m.push(1, 0, &[0.0; 4]);
        // Lane 1 goes quiet; lane 0 alone moves time forward.
        let out = m.push(0, 0, &[0.5; 12]);
        assert_eq!(out.len(), 8);
    }

    #[test]
    fn a_run_for_released_time_is_dropped() {
        let mut m = mixer(0);
        let first = m.push(0, 0, &[0.5; 8]);
        assert_eq!(first.len(), 8);
        // Lane 1 arrives for time 0..8, already released.
        assert!(m.push(1, 0, &[0.5; 8]).is_empty());
        assert!(m.flush().is_empty());
    }

    #[test]
    fn a_run_ending_before_released_time_is_dropped() {
        let mut m = mixer(0);
        assert_eq!(m.push(0, 0, &[0.5; 8]).len(), 8);
        // Lane 1's run covers 0..4, entirely before the released base at 8.
        assert!(m.push(1, 0, &[0.5; 4]).is_empty());
        assert_eq!(m.push(0, 8, &[0.25; 4]), vec![0.25; 4]);
    }

    #[test]
    fn flush_then_resume_stays_on_one_timeline() {
        let mut m = mixer(100);
        m.push(0, 0, &[0.5; 8]);
        m.push(1, 0, &[0.25; 4]);
        let mut out = m.flush();
        // Paused, then resumed: both captures restart at index 0.
        m.push(0, 0, &[0.5; 4]);
        m.push(1, 0, &[0.25; 4]);
        out.extend(m.flush());
        let expect: Vec<f32> = [0.75; 4]
            .into_iter()
            .chain([0.5; 4])
            .chain([0.75; 4])
            .collect();
        assert_eq!(out, expect);
    }

    #[test]
    fn finish_pads_the_last_frame() {
        let mut m = mixer(0);
        let mut out = m.push(0, 0, &[0.5; 6]);
        out.extend(m.finish());
        assert_eq!(out, [vec![0.5; 6], vec![0.0; 2]].concat());
    }
}
