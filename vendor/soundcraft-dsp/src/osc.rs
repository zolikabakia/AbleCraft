//! Band-limited (PolyBLEP) oscillators for the synth.

use std::f32::consts::TAU;

/// Oscillator waveforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Waveform {
    Sine,
    Square,
    Saw,
    Triangle,
}

#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        0.0
    } else if t < dt {
        let t = t / dt;
        2.0 * t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

/// Phase-accumulator oscillator. Output peaks at ±1.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Osc {
    pub(crate) phase: f32,
}

impl Osc {
    pub(crate) fn new() -> Self {
        Self { phase: 0.0 }
    }

    pub(crate) fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Produces one sample; `inc` is frequency / sample rate.
    #[inline]
    pub(crate) fn next(&mut self, wave: Waveform, inc: f32) -> f32 {
        let dt = if inc.is_finite() { inc.clamp(0.0, 0.49) } else { 0.0 };
        let t = self.phase;
        let out = match wave {
            Waveform::Sine => (t * TAU).sin(),
            Waveform::Saw => 2.0 * t - 1.0 - poly_blep(t, dt),
            Waveform::Square => {
                let naive = if t < 0.5 { 1.0 } else { -1.0 };
                let t2 = if t + 0.5 >= 1.0 { t - 0.5 } else { t + 0.5 };
                naive + poly_blep(t, dt) - poly_blep(t2, dt)
            }
            Waveform::Triangle => {
                // Starts at 0 rising, like a sine.
                let u = t + 0.25;
                let u = if u >= 1.0 { u - 1.0 } else { u };
                1.0 - 4.0 * (u - 0.5).abs()
            }
        };
        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        out
    }
}
