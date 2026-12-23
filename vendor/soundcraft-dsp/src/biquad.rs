//! Second-order IIR filters designed from the RBJ "Audio EQ Cookbook" formulas, plus first-order
//! low/high-pass sections (bilinear transform) for 6 dB/oct slopes.

use std::f64::consts::PI;

use crate::util::sane_sr;

/// Filter response shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FilterType {
    LowPass,
    HighPass,
    BandPass,
    Notch,
    Peak,
    LowShelf,
    HighShelf,
    AllPass,
    /// First-order (6 dB/oct) low-pass; `q` and `gain_db` are ignored.
    LowPass1,
    /// First-order (6 dB/oct) high-pass; `q` and `gain_db` are ignored.
    HighPass1,
}

/// Normalized biquad coefficients (`a0 = 1`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl Default for Coeffs {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Coeffs {
    /// Passes the signal unchanged.
    pub const IDENTITY: Coeffs = Coeffs { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };

    /// Designs a filter. All inputs are sanitized: frequency is clamped to 1 Hz .. 0.49·sr,
    /// Q to 0.025 .. 100 and gain to ±48 dB.
    pub fn design(kind: FilterType, freq: f32, q: f32, gain_db: f32, sample_rate: f32) -> Coeffs {
        let sr = f64::from(sane_sr(sample_rate));
        let f = if freq.is_finite() { f64::from(freq).clamp(1.0, sr * 0.49) } else { 1000.0 };
        let q = if q.is_finite() { f64::from(q).clamp(0.025, 100.0) } else { std::f64::consts::FRAC_1_SQRT_2 };
        let g = if gain_db.is_finite() { f64::from(gain_db).clamp(-48.0, 48.0) } else { 0.0 };
        // AbleCraft: the second-order designs come from craft-libs (`craft_audio_dsp::biquad`, the
        // same RBJ cookbook formulas in f64), fed the inputs as this module has always sanitized
        // them (the first-order sections from craft-libs' designer, below); the f32 coefficients
        // stay here.
        use craft_audio_dsp::biquad::{Coeffs as Rbj, FilterType as Shape};
        let shape = match kind {
            FilterType::LowPass => Some(Shape::LowPass),
            FilterType::HighPass => Some(Shape::HighPass),
            FilterType::BandPass => Some(Shape::BandPass),
            FilterType::Notch => Some(Shape::Notch),
            FilterType::Peak => Some(Shape::Peaking),
            FilterType::LowShelf => Some(Shape::LowShelf),
            FilterType::HighShelf => Some(Shape::HighShelf),
            FilterType::AllPass => Some(Shape::AllPass),
            FilterType::LowPass1 | FilterType::HighPass1 => None,
        };
        if let Some(shape) = shape {
            let r = Rbj::design(shape, sr, f, q, g);
            let c = Coeffs { b0: r.b0 as f32, b1: r.b1 as f32, b2: r.b2 as f32, a1: r.a1 as f32, a2: r.a2 as f32 };
            return if [c.b0, c.b1, c.b2, c.a1, c.a2].iter().all(|v| v.is_finite()) { c } else { Coeffs::IDENTITY };
        }
        // first order (6 dB/oct): craft-libs' Butterworth of order 1, one section (the bilinear
        // transform of 1/(s+1) with a prewarped cutoff, as this module computed it before)
        use craft_audio_dsp::design::{Band, Family, Spec};
        let band = if kind == FilterType::LowPass1 { Band::LowPass } else { Band::HighPass };
        let spec = Spec { family: Family::Butterworth, band, order: 1, f1: f, f2: f, ripple_db: 0.0, stop_db: 0.0 };
        let r = craft_audio_dsp::design::design(&spec, sr).as_slice().first().copied().unwrap_or(Rbj::IDENTITY);
        let c = Coeffs { b0: r.b0 as f32, b1: r.b1 as f32, b2: r.b2 as f32, a1: r.a1 as f32, a2: r.a2 as f32 };
        if [c.b0, c.b1, c.b2, c.a1, c.a2].iter().all(|v| v.is_finite()) { c } else { Coeffs::IDENTITY }
    }

    /// Magnitude response in dB at `freq` Hz.
    pub fn magnitude_db(&self, freq: f32, sample_rate: f32) -> f32 {
        let sr = f64::from(sane_sr(sample_rate));
        let f = if freq.is_finite() { f64::from(freq).clamp(0.0, sr * 0.5) } else { 0.0 };
        let w = 2.0 * PI * f / sr;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let (b0, b1, b2, a1, a2) = (f64::from(self.b0), f64::from(self.b1), f64::from(self.b2), f64::from(self.a1), f64::from(self.a2));
        let nr = b0 + b1 * c1 + b2 * c2;
        let ni = -(b1 * s1 + b2 * s2);
        let dr = 1.0 + a1 * c1 + a2 * c2;
        let di = -(a1 * s1 + a2 * s2);
        let num = nr * nr + ni * ni;
        let den = (dr * dr + di * di).max(1e-30);
        let db = 10.0 * (num / den).max(1e-30).log10();
        db.max(-300.0) as f32
    }
}

/// A biquad section with its own state (transposed direct form II).
///
/// AbleCraft: the section runs on craft-libs' (`craft_audio_dsp::biquad::Biquad`, the same
/// transposed direct form II with its state in f64), fed `coeffs` widened to f64 once whenever
/// they change; a non-finite output still resets the state and gives silence, as before.
#[derive(Debug, Clone, Copy, Default)]
pub struct Biquad {
    pub coeffs: Coeffs,
    /// the filter state: craft-libs' section
    state: craft_audio_dsp::biquad::Biquad,
    /// `coeffs` widened to f64 for craft-libs' section, and the `coeffs` they were widened from
    /// (`coeffs` is public: whoever writes it directly gets it widened on the next sample)
    wide: Option<(Coeffs, craft_audio_dsp::biquad::Coeffs)>,
    /// the settings the coefficients were last designed for (and what they came out as), so
    /// `set` with unchanged settings costs nothing - devices call it every block
    last: Option<((FilterType, [f32; 4]), Coeffs)>,
}

/// `c` widened to f64, as craft-libs' section takes it.
fn widen(c: &Coeffs) -> craft_audio_dsp::biquad::Coeffs {
    craft_audio_dsp::biquad::Coeffs { b0: f64::from(c.b0), b1: f64::from(c.b1), b2: f64::from(c.b2), a1: f64::from(c.a1), a2: f64::from(c.a2) }
}

impl Biquad {
    pub fn new(coeffs: Coeffs) -> Self {
        Self { coeffs, state: craft_audio_dsp::biquad::Biquad::new(), wide: Some((coeffs, widen(&coeffs))), last: None }
    }

    /// Designs a new filter (see [`Coeffs::design`]).
    pub fn design(kind: FilterType, freq: f32, q: f32, gain_db: f32, sample_rate: f32) -> Self {
        Self::new(Coeffs::design(kind, freq, q, gain_db, sample_rate))
    }

    /// Re-designs the coefficients, keeping the state (for smooth sweeps).
    pub fn set(&mut self, kind: FilterType, freq: f32, q: f32, gain_db: f32, sample_rate: f32) {
        let key = (kind, [freq, q, gain_db, sample_rate]);
        // (only skipped while nobody has written the coefficients directly since)
        if let Some((k, c)) = self.last {
            if k == key && c == self.coeffs {
                return;
            }
        }
        self.coeffs = Coeffs::design(kind, freq, q, gain_db, sample_rate);
        self.last = Some((key, self.coeffs));
    }

    pub fn reset(&mut self) {
        self.state.reset();
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let wide = match self.wide {
            Some((from, wide)) if from == self.coeffs => wide,
            _ => {
                let wide = widen(&self.coeffs);
                self.wide = Some((self.coeffs, wide));
                wide
            }
        };
        let y = self.state.tick(&wide, f64::from(x)) as f32;
        if y.is_finite() {
            y
        } else {
            self.reset();
            0.0
        }
    }

    pub fn process_block(&mut self, buf: &mut [f32]) {
        for s in buf {
            *s = self.process_sample(*s);
        }
    }

    /// Magnitude response in dB at `freq` Hz, for drawing curves.
    pub fn magnitude_db(&self, freq: f32, sample_rate: f32) -> f32 {
        self.coeffs.magnitude_db(freq, sample_rate)
    }
}

/// Butterworth Q values for cascaded sections making an `order`-th order filter (2, 4).
pub(crate) fn butterworth_qs(order: usize) -> &'static [f32] {
    match order {
        4 => &[0.541_196_1, 1.306_563],
        _ => &[std::f32::consts::FRAC_1_SQRT_2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_gain_at_center() {
        let c = Coeffs::design(FilterType::Peak, 1000.0, 1.0, 6.0, 48_000.0);
        assert!((c.magnitude_db(1000.0, 48_000.0) - 6.0).abs() < 0.01);
        assert!(c.magnitude_db(20.0, 48_000.0).abs() < 0.1);
    }

    #[test]
    fn lowpass_minus3_at_cutoff() {
        let c = Coeffs::design(FilterType::LowPass, 1000.0, std::f32::consts::FRAC_1_SQRT_2, 0.0, 48_000.0);
        assert!((c.magnitude_db(1000.0, 48_000.0) + 3.01).abs() < 0.05);
        let c1 = Coeffs::design(FilterType::HighPass1, 1000.0, 0.0, 0.0, 48_000.0);
        assert!((c1.magnitude_db(1000.0, 48_000.0) + 3.01).abs() < 0.05);
    }

    #[test]
    fn hostile_inputs() {
        let c = Coeffs::design(FilterType::Peak, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0);
        assert!(c.b0.is_finite());
        let mut b = Biquad::new(c);
        assert!(b.process_sample(f32::NAN) == 0.0);
    }
}
