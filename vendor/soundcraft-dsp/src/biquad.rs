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
        Self::narrow(&Self::design_wide(kind, freq, q, gain_db, sample_rate))
    }

    /// `design` in f64, as craft-libs' section takes it.
    fn design_wide(kind: FilterType, freq: f32, q: f32, gain_db: f32, sample_rate: f32) -> craft_audio_dsp::biquad::Coeffs {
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
        match shape {
            Some(shape) => Rbj::design(shape, sr, f, q, g),
            // first order (6 dB/oct): craft-libs' Butterworth of order 1, one section (the bilinear
            // transform of 1/(s+1) with a prewarped cutoff, as this module computed it before)
            None => {
                use craft_audio_dsp::design::{Band, Family, Spec};
                let band = if kind == FilterType::LowPass1 { Band::LowPass } else { Band::HighPass };
                let spec = Spec { family: Family::Butterworth, band, order: 1, f1: f, f2: f, ripple_db: 0.0, stop_db: 0.0 };
                craft_audio_dsp::design::design(&spec, sr).as_slice().first().copied().unwrap_or(Rbj::IDENTITY)
            }
        }
    }

    /// The f64 design `r` in f32.
    fn narrow(r: &craft_audio_dsp::biquad::Coeffs) -> Coeffs {
        // (to f32 once, and a design that isn't a number is no filter at all)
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
    /// how `state` of the filter last designed by `set` comes out of what its two integrators would
    /// hold (`integrators`)
    from_integrators: Option<[[f64; 2]; 2]>,
}

/// The same filter as `r` with two integrators in a row (a state-variable filter) holds the same in
/// another form: the matrix that gives `r`'s two states from the integrators'.
///
/// AbleCraft: a section designed anew kept its state as it was, though that means something else at
/// another frequency: thrown far or often enough, it burst out, up to no number at all (AbleCraft's
/// #1537). The integrators never hold more than they were given however the filter moves, so `set`
/// carries over what they would hold. A filter that isn't moved sounds as it did, to the last bit.
fn integrators(r: &craft_audio_dsp::biquad::Coeffs) -> Option<[[f64; 2]; 2]> {
    // the tuning g and the damping k: a1 = 2 (g^2 - 1) / a0, a2 = (1 - g k + g^2) / a0, with
    // a0 = 1 + g k + g^2
    let a0 = 4.0 / (1.0 - r.a1 + r.a2);
    let g = ((1.0 + r.a1 + r.a2) * a0 * 0.25).sqrt();
    let k = (1.0 - r.a2) * a0 / (2.0 * g);
    // how much of its high-, band- and low-pass the filter gives
    let (high, band, low) = ((r.b0 - r.b1 + r.b2) * a0 * 0.25, (r.b0 - r.b2) * a0 / (2.0 * g), (r.b0 + r.b1 + r.b2) * a0 / (4.0 * g * g));
    // with nothing coming in: the next output, and the integrators then
    let next = |z: [f64; 2]| {
        let hp = -((k + g) * z[0] + z[1]) / a0;
        let bp = g * hp + z[0];
        let lp = g * bp + z[1];
        (high * hp + band * bp + low * lp, [2.0 * bp - z[0], 2.0 * lp - z[1]])
    };
    // (the section's next output is its first state, the one after that its second less a1 times the
    // first)
    let col = |z| {
        let (y0, z) = next(z);
        [y0, next(z).0 + r.a1 * y0]
    };
    let (a, b) = (col([1.0, 0.0]), col([0.0, 1.0]));
    [a[0], a[1], b[0], b[1]].iter().all(|v| v.is_finite()).then_some([[a[0], b[0]], [a[1], b[1]]])
}

/// `c` widened to f64, as craft-libs' section takes it.
fn widen(c: &Coeffs) -> craft_audio_dsp::biquad::Coeffs {
    craft_audio_dsp::biquad::Coeffs { b0: f64::from(c.b0), b1: f64::from(c.b1), b2: f64::from(c.b2), a1: f64::from(c.a1), a2: f64::from(c.a2) }
}

impl Biquad {
    pub fn new(coeffs: Coeffs) -> Self {
        Self { coeffs, state: craft_audio_dsp::biquad::Biquad::new(), wide: Some((coeffs, widen(&coeffs))), last: None, from_integrators: None }
    }

    /// Designs a new filter (see [`Coeffs::design`]).
    pub fn design(kind: FilterType, freq: f32, q: f32, gain_db: f32, sample_rate: f32) -> Self {
        Self::new(Coeffs::design(kind, freq, q, gain_db, sample_rate))
    }

    /// Re-designs the coefficients, keeping what the filter holds (for smooth sweeps; see
    /// `integrators`).
    pub fn set(&mut self, kind: FilterType, freq: f32, q: f32, gain_db: f32, sample_rate: f32) {
        let key = (kind, [freq, q, gain_db, sample_rate]);
        // (only skipped while nobody has written the coefficients directly since)
        if let Some((k, c)) = self.last {
            if k == key && c == self.coeffs {
                return;
            }
        }
        // (the coefficients written directly since: what the state was made with isn't known)
        let was = self.from_integrators.filter(|_| self.last.is_some_and(|(_, c)| c == self.coeffs));
        let design = Coeffs::design_wide(kind, freq, q, gain_db, sample_rate);
        self.coeffs = Coeffs::narrow(&design);
        self.last = Some((key, self.coeffs));
        self.from_integrators = integrators(&design);
        if let (Some(old), Some(new)) = (was, self.from_integrators) {
            self.carry_over(old, new);
        }
    }

    /// The state made with `old` as `new` has it.
    fn carry_over(&mut self, old: [[f64; 2]; 2], new: [[f64; 2]; 2]) {
        use craft_audio_dsp::biquad::Coeffs as Wide;
        // (a first-order section holds one number only: nothing in it to carry over, nor to burst)
        let det = old[0][0] * old[1][1] - old[0][1] * old[1][0];
        let size = old.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
        if det.abs() <= 1e-12 * size * size {
            return;
        }
        // (craft-libs' section gives its two states out one after the other with nothing coming in and
        // no feedback, and takes two in as the taps of a single 1)
        let out = Wide { b0: 0.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };
        let (s1, s2) = (self.state.tick(&out, 0.0), self.state.tick(&out, 0.0));
        let z = [(old[1][1] * s1 - old[0][1] * s2) / det, (old[0][0] * s2 - old[1][0] * s1) / det];
        let s = [new[0][0] * z[0] + new[0][1] * z[1], new[1][0] * z[0] + new[1][1] * z[1]];
        self.state.tick(&Wide { b1: s[0], b2: s[1], ..out }, 1.0);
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
