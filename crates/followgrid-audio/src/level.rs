//! RMS and peak metering for the live level indicator.

/// Level of one block of samples, linear scale in `[0, 1]` for normalised audio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub rms: f32,
    pub peak: f32,
}

impl Level {
    pub const SILENCE: Self = Self {
        rms: 0.0,
        peak: 0.0,
    };

    #[must_use]
    pub fn measure(samples: &[f32]) -> Self {
        if samples.is_empty() {
            return Self::SILENCE;
        }
        let mut sum_sq = 0.0_f64;
        let mut peak = 0.0_f32;
        for &s in samples {
            sum_sq += f64::from(s) * f64::from(s);
            peak = peak.max(s.abs());
        }
        Self {
            rms: (sum_sq / samples.len() as f64).sqrt() as f32,
            peak,
        }
    }

    /// RMS in dB relative to full scale, floored at -120 dB for silence.
    #[must_use]
    pub fn rms_dbfs(self) -> f32 {
        to_dbfs(self.rms)
    }

    #[must_use]
    pub fn peak_dbfs(self) -> f32 {
        to_dbfs(self.peak)
    }
}

fn to_dbfs(linear: f32) -> f32 {
    if linear <= 1e-6 {
        -120.0
    } else {
        20.0 * linear.log10()
    }
}

/// Meter whose displayed peak falls off gradually between blocks so short
/// transients stay visible.
#[derive(Debug, Clone)]
pub struct LevelMeter {
    decay: f32,
    held_peak: f32,
}

impl LevelMeter {
    /// `decay` is the fraction of the held peak kept per block, clamped to `[0, 1]`.
    #[must_use]
    pub fn new(decay: f32) -> Self {
        Self {
            decay: decay.clamp(0.0, 1.0),
            held_peak: 0.0,
        }
    }

    /// Measures `samples` and returns the level with the held peak applied.
    pub fn push(&mut self, samples: &[f32]) -> Level {
        let level = Level::measure(samples);
        self.held_peak = level.peak.max(self.held_peak * self.decay);
        Level {
            rms: level.rms,
            peak: self.held_peak,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_and_empty() {
        assert_eq!(Level::measure(&[]), Level::SILENCE);
        let l = Level::measure(&[0.0; 16]);
        assert_eq!(l, Level::SILENCE);
        assert_eq!(l.rms_dbfs(), -120.0);
    }

    #[test]
    fn square_wave_rms_equals_amplitude() {
        let l = Level::measure(&[0.5, -0.5, 0.5, -0.5]);
        assert!((l.rms - 0.5).abs() < 1e-6);
        assert_eq!(l.peak, 0.5);
        assert!((l.peak_dbfs() + 6.0206).abs() < 1e-3);
    }

    #[test]
    fn full_scale_sine_rms_is_inverse_sqrt2() {
        let n = 480;
        let s: Vec<f32> = (0..n)
            .map(|i| (std::f32::consts::TAU * i as f32 / n as f32).sin())
            .collect();
        let l = Level::measure(&s);
        assert!((l.rms - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3);
        assert!((l.peak - 1.0).abs() < 1e-3);
    }

    #[test]
    fn meter_holds_and_decays_peak() {
        let mut m = LevelMeter::new(0.5);
        assert_eq!(m.push(&[1.0]).peak, 1.0);
        assert_eq!(m.push(&[0.0]).peak, 0.5);
        assert_eq!(m.push(&[0.0]).peak, 0.25);
        assert_eq!(m.push(&[0.75]).peak, 0.75);
    }
}
