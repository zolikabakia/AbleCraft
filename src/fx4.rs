//! A fourth batch of AbleCraft's own audio effects, filling the last gaps in the standard set:
//! a resonant body, a tuner, a looper, a vocoder, a two-stage drive, a dual reverb, three
//! spectral effects (delay/freeze, blur, resonator), a three-band envelope shaper, a saturating
//! limiter and a pitch corrector. Names, controls and sound processing are AbleCraft's own
//! (filters from the borrowed SoundCraft biquad, FFTs from craft-libs through `crate::fft`).

use crate::fx::{Params, choice, lin, log, toggle};
use crate::dsp_common::{coef, fallen};
use crate::fx5::SLOW_RELEASE_MS;
use crate::dsp_common::io_size;
use crate::fft::{Complex32, Fft, Scratch};
use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, Unit, db_to_gain};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

fn bq(kind: FilterType, f: f32, q: f32, sr: f32) -> Biquad {
    Biquad::design(kind, f.clamp(10.0, sr * 0.45), q, 0.0, sr)
}

use crate::dsp_common::{DcBlock, Faded, Ring, Rng, ThreeBand, plugin_basics as basics};

/// Mixes `wet` into `dry` by `mix` (0..1).
fn blend(dry: f32, wet: f32, mix: f32) -> f32 {
    dry + (wet - dry) * mix
}

// ================================================================== Resonant Body

const BODY_TYPES: &[&str] = &["Beam", "Marimba", "String", "Membrane", "Plate", "Pipe", "Tube"];
/// Mode frequency ratios per body type (from the physics of each shape).
const BODY_RATIOS: [[f32; 8]; 7] = [
    [1.0, 2.756, 5.404, 8.933, 13.34, 18.64, 24.81, 31.87],
    [1.0, 3.99, 10.65, 20.38, 32.0, 46.0, 62.0, 80.0],
    [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
    [1.0, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501],
    [1.0, 1.6, 2.6, 3.4, 4.3, 5.1, 6.2, 7.0],
    [1.0, 3.0, 5.0, 7.0, 9.0, 11.0, 13.0, 15.0],
    [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
];
static BODY_PARAMS: [ParamInfo; 8] = [
    choice("type", "Type", BODY_TYPES, 0),
    log("tune", "Tune", 40.0, 2000.0, 220.0, Unit::Hz),
    lin("decay", "Decay", 0.0, 100.0, 55.0, Unit::Percent),
    lin("material", "Material", 0.0, 100.0, 50.0, Unit::Percent),
    lin("inharm", "Inharmonics", -100.0, 100.0, 0.0, Unit::Percent),
    lin("width", "Width", 0.0, 100.0, 60.0, Unit::Percent),
    lin("gain", "Gain", -24.0, 12.0, 0.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 50.0, Unit::Percent),
];
pub static BODY_INFO: PluginInfo = PluginInfo { id: "resonant_body", name: "Resonant Body", short_name: "Body", category: Category::Modulation, params: &BODY_PARAMS, is_instrument: false, audiosuite: true };

/// A bank of eight tuned resonators shaped like a struck beam, bar, string, skin, plate or tube:
/// the input excites the body, which rings at its own pitch.
pub struct ResonantBody {
    p: Params,
    sr: f32,
    st: [[(f32, f32); 8]; 2],
    /// The pitch (radians a sample) and decay a sample each mode rang with last.
    rang: [[(f32, f32); 8]; 2],
}
impl ResonantBody {
    pub fn new() -> Self {
        Self { p: Params::new(&BODY_INFO), sr: 48000.0, st: [[(0.0, 0.0); 8]; 2], rang: [[(0.0, 0.0); 8]; 2] }
    }
}

/// A ringing mode's last two samples as it moves from one pitch and decay to another
/// (`(radians, decay)` a sample), as loud and at the same place in its swing as it was. The same
/// two samples are a far louder ring at a lower pitch: a Tune thrown about grew without end (#1537).
fn ring_on((y1, y2): (f32, f32), was: (f32, f32), now: (f32, f32)) -> (f32, f32) {
    let ((w0, r0), (w1, r1)) = (was, now);
    if was == now || r0 <= 0.0 || r1 <= 0.0 || (y1 == 0.0 && y2 == 0.0) {
        return (y1, y2);
    }
    let (s0, c0) = (w0 as f64).sin_cos();
    let (s1, c1) = (w1 as f64).sin_cos();
    // the other part of the swing, a quarter behind
    let q = (y1 as f64 * c0 - r0 as f64 * y2 as f64) / s0.max(1e-9);
    (y1, ((y1 as f64 * c1 - q * s1) / r1 as f64) as f32)
}
impl Plugin for ResonantBody {
    basics!(BODY_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.reset();
    }
    fn reset(&mut self) {
        self.st = [[(0.0, 0.0); 8]; 2];
        self.rang = [[(0.0, 0.0); 8]; 2];
    }
    fn tail_samples(&self) -> usize {
        (self.sr * 5.0) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let ty = (self.p.g(0) as usize).min(6);
        let tune = self.p.g(1);
        let t60 = 0.04 + (self.p.g(2) / 100.0).powi(2) * 5.0;
        let mat = self.p.g(3) / 100.0;
        let inh = self.p.g(4) / 100.0;
        let width = self.p.g(5) / 100.0;
        let gain = db_to_gain(self.p.g(6));
        let mix = self.p.g(7) / 100.0;
        let mut co = [[(0.0f32, 0.0f32, 0.0f32); 8]; 2];
        for (c, cc) in co.iter_mut().enumerate() {
            let det = if c == 1 { 1.0 + width * 0.006 } else { 1.0 };
            for (k, m) in cc.iter_mut().enumerate() {
                let ratio = BODY_RATIOS[ty][k] * (1.0 + inh * 0.04 * k as f32) * det;
                let f = (tune * ratio).min(self.sr * 0.45);
                // brighter materials keep their high modes ringing longer
                let t = t60 / (1.0 + k as f32 * (1.0 - mat) * 0.9);
                let r = (-6.9 / (t * self.sr)).exp();
                let w = TAU * f / self.sr;
                let amp = if f >= self.sr * 0.45 { 0.0 } else { 1.0 / (1.0 + k as f32).powf(0.4 + (1.0 - mat) * 0.8) };
                // (a resonator is 1 / sin w louder at its own pitch the lower that is: taken out, so
                // the body is as loud and as clean at any Tune and sample rate as it is at 220 Hz
                // and 48 kHz - 34 dB up there, 49 dB at 40 Hz - #1249)
                let at_220 = TAU * (220.0 * ratio).min(21_600.0) / 48_000.0;
                self.st[c][k] = ring_on(self.st[c][k], self.rang[c][k], (w, r));
                self.rang[c][k] = (w, r);
                *m = (2.0 * r * w.cos(), -r * r, amp * (1.0 - r) * 3.0 * w.sin() / at_220.sin());
            }
        }
        for c in 0..nc {
            for i in 0..n {
                let x = io[c][i];
                let mut y = 0.0;
                for k in 0..8 {
                    let (b1, b2, a) = co[c][k];
                    let (y1, y2) = self.st[c][k];
                    let v = b1 * y1 + b2 * y2 + x * a;
                    self.st[c][k] = (v, y1);
                    y += v;
                }
                let wet = (y * gain).tanh();
                io[c][i] = blend(x, wet, mix);
            }
        }
    }
}

// ================================================================== Chorus

/// The chorus's modes.
pub const CHORUS_MODES: &[&str] = &["Classic", "Ensemble", "Vibrato"];

// (the first six keep the order the borrowed chorus had, so Sets saved with it still load)
static CHORUS_PARAMS: [ParamInfo; 14] = [
    log("rate", "Rate", 0.01, 20.0, 0.66, Unit::Hz),
    lin("depth", "Amount", 0.0, 100.0, 75.0, Unit::Percent),
    lin("delay", "Delay", 1.0, 30.0, 12.0, Unit::Ms),
    lin("feedback", "Feedback", 0.0, 95.0, 0.0, Unit::Percent),
    lin("mix", "Dry/Wet", 0.0, 100.0, 80.0, Unit::Percent),
    lin("spread", "Width", 0.0, 200.0, 100.0, Unit::Percent),
    choice("mode", "Mode", CHORUS_MODES, 0),
    toggle("hp_on", "High-Pass", true),
    log("hp_freq", "HP Freq", 20.0, 2000.0, 20.0, Unit::Hz),
    toggle("invert", "Invert Feedback", false),
    lin("warmth", "Warmth", 0.0, 100.0, 10.0, Unit::Percent),
    lin("output", "Output", -24.0, 12.0, 0.0, Unit::Db),
    lin("offset", "Offset", 0.0, 180.0, 0.0, Unit::None),
    lin("shape", "Shape", 0.0, 100.0, 0.0, Unit::Percent),
];
pub static CHORUS_INFO: PluginInfo = PluginInfo { id: "chorus", name: "Chorus", short_name: "Chorus", category: Category::Modulation, params: &CHORUS_PARAMS, is_instrument: false, audiosuite: true };

/// The chorus's sweep (-1..1) at `phase` (cycles): a sine, which Shape bends toward a
/// triangle and then a rounded square (Vibrato).
pub fn chorus_wave(phase: f32, shape: f32) -> f32 {
    let s = (phase * TAU).sin();
    let tri = 1.0 - 4.0 * ((phase.rem_euclid(1.0)) - 0.5).abs();
    let sq = (s * 4.0).tanh();
    let k = shape.clamp(0.0, 1.0);
    if k < 0.5 { s + (tri - s) * k * 2.0 } else { tri + (sq - tri) * (k - 0.5) * 2.0 }
}

/// A chorus in three modes. Classic: two sweeping delay lines, one a side, the Width setting
/// moving their sweeps apart. Ensemble: three lines a third of a cycle apart, spread across
/// the stereo field for a thicker sound. Vibrato: one line that moves the pitch, the Offset
/// setting sliding the two sides' sweeps apart and Shape bending the sweep. Feedback (with
/// its sign flipped by Invert) and a high-pass on what goes into the lines, Warmth (a gentle
/// drive and darkening), Output and Dry/Wet.
pub struct Chorus {
    p: Params,
    sr: f32,
    line: [Ring; 2],
    phase: f32,
    hp: [f32; 2],
    hp_x: [f32; 2],
    warm: [f32; 2],
    fb: [f32; 2],
    /// The sweep's middle and how far it goes, in samples.
    sweep: Faded<(f32, f32)>,
}
impl Chorus {
    pub fn new() -> Self {
        Self { p: Params::new(&CHORUS_INFO), sr: 48000.0, line: [Ring::new(8), Ring::new(8)], phase: 0.0, hp: [0.0; 2], hp_x: [0.0; 2], warm: [0.0; 2], fb: [0.0; 2], sweep: Faded::new() }
    }
}
impl Plugin for Chorus {
    basics!(CHORUS_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr.max(1.0);
        let len = (self.sr * 0.08) as usize;
        self.line = [Ring::new(len), Ring::new(len)];
        self.sweep.clear();
    }
    fn reset(&mut self) {
        self.sweep.clear();
        self.line.iter_mut().for_each(Ring::clear);
        self.hp = [0.0; 2];
        self.hp_x = [0.0; 2];
        self.warm = [0.0; 2];
        self.fb = [0.0; 2];
    }
    fn tail_samples(&self) -> usize {
        (self.sr * 0.5) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let g = |i: usize| self.p.g(i);
        let (rate, amount, base_ms) = (g(0), g(1) / 100.0, g(2));
        let fbk = g(3) / 100.0 * if g(9) >= 0.5 { -1.0 } else { 1.0 };
        let mix = g(4) / 100.0;
        let width = g(5) / 100.0;
        let mode = g(6).round() as usize;
        let hp_a = if g(7) >= 0.5 { (-TAU * g(8) / self.sr).exp() } else { 0.0 };
        let warmth = g(10) / 100.0;
        let warm_a = (-TAU * (18000.0 - warmth * 14000.0) / self.sr).exp();
        let out = db_to_gain(g(11));
        let (offset, shape) = (g(12) / 360.0, g(13) / 100.0);
        let inc = rate / self.sr;
        // sweep depth in samples: vibrato sweeps wider, around a shorter delay
        let sweep = match mode {
            2 => (0.004 * self.sr, (0.0035 * amount) * self.sr),
            _ => (base_ms * 0.001 * self.sr, (0.006 * amount) * self.sr),
        };
        for i in 0..n {
            let dry = [io[0][i], if nc > 1 { io[1][i] } else { io[0][i] }];
            let mut wet = [0.0f32; 2];
            for c in 0..2 {
                // into the line: the sound (high-passed when on) plus the feedback
                let x = dry[c];
                let hp = if hp_a > 0.0 {
                    self.hp[c] = hp_a * (self.hp[c] + x - self.hp_x[c]);
                    self.hp_x[c] = x;
                    self.hp[c]
                } else {
                    x
                };
                self.line[c].push(hp + self.fb[c] * fbk);
            }
            let sweep = self.sweep.at(sweep, self.sr);
            for c in 0..2 {
                let side = if c == 0 { -1.0 } else { 1.0 };
                // (what goes round again: the three voices together at most as loud as the line they
                // came from - fed back at the output's 1.1 the Ensemble grew without end - #1246)
                let mut again = None;
                let y = match mode {
                    1 => {
                        // three voices, a third of a cycle apart; each side hears the middle one
                        // and leans toward one of the outer ones by Width
                        let mut acc = 0.0;
                        for (v, w) in [(0usize, 0.5 - 0.5 * side * width.min(1.0)), (1, 1.0), (2, 0.5 + 0.5 * side * width.min(1.0))] {
                            let ph = self.phase + v as f32 / 3.0;
                            let at = 0.5 + 0.5 * (ph * TAU).sin();
                            acc += sweep.read(|(centre, swing)| self.line[c].read(centre + swing * at)) * w;
                        }
                        again = Some(acc * 0.5);
                        acc * 0.55
                    }
                    2 => {
                        let ph = self.phase + if c == 1 { offset } else { 0.0 };
                        let at = 0.5 + 0.5 * chorus_wave(ph, shape);
                        sweep.read(|(centre, swing)| self.line[c].read(centre + swing * at))
                    }
                    _ => {
                        // two lines, their sweeps a quarter cycle apart at full Width
                        let ph = self.phase + if c == 1 { 0.25 * width } else { 0.0 };
                        let at = 0.5 + 0.5 * (ph * TAU).sin();
                        sweep.read(|(centre, swing)| self.line[c].read(centre + swing * at))
                    }
                };
                self.fb[c] = again.unwrap_or(y).clamp(-2.0f32, 2.0);
                // warmth: a little drive and a darker top
                let y = if warmth > 0.0 { (y * (1.0 + warmth * 2.0)).tanh() / (1.0 + warmth) } else { y };
                self.warm[c] = y + (self.warm[c] - y) * warm_a;
                wet[c] = if warmth > 0.0 { self.warm[c] } else { y };
            }
            self.phase = crate::inst::fr(self.phase + inc);
            for c in 0..nc {
                // vibrato: the wet side only moves pitch, so Dry/Wet blends it with the dry
                io[c][i] = blend(dry[c.min(1)], wet[c.min(1)], mix) * out;
            }
        }
    }
}

// ================================================================== Rack

static RACK_PARAMS: [ParamInfo; 9] = [
    lin("macro1", "Macro 1", 0.0, 127.0, 0.0, Unit::None),
    lin("macro2", "Macro 2", 0.0, 127.0, 0.0, Unit::None),
    lin("macro3", "Macro 3", 0.0, 127.0, 0.0, Unit::None),
    lin("macro4", "Macro 4", 0.0, 127.0, 0.0, Unit::None),
    lin("macro5", "Macro 5", 0.0, 127.0, 0.0, Unit::None),
    lin("macro6", "Macro 6", 0.0, 127.0, 0.0, Unit::None),
    lin("macro7", "Macro 7", 0.0, 127.0, 0.0, Unit::None),
    lin("macro8", "Macro 8", 0.0, 127.0, 0.0, Unit::None),
    // which chains play (each chain's Chain zone), automatable like the macros
    lin("chain_sel", "Chain Selector", 0.0, 127.0, 0.0, Unit::None),
];
/// A rack: chains of devices side by side, mixed, with eight macro knobs that can move any of
/// their controls. The engine plays the chains (see `engine::process_rack`); the device itself
/// only holds the macros.
pub static RACK_INFO: PluginInfo = PluginInfo { id: "rack", name: "Rack", short_name: "Rack", category: Category::Other, params: &RACK_PARAMS, is_instrument: false, audiosuite: false };

// ================================================================== Modulators

/// The LFO modulator's shapes, in its Shape list.
pub const LFO_SHAPES: &[&str] = &["Sine", "Triangle", "Saw Up", "Saw Down", "Square", "Random", "Smooth Random", "Noise"];

static MOD_LFO_PARAMS: [ParamInfo; 12] = [
    log("rate", "Rate", 0.02, 20.0, 1.0, Unit::Hz),
    toggle("sync", "Sync", true),
    choice("sync_rate", "Sync Rate", crate::fx::SYNC_NAMES, 8),
    choice("shape", "Shape", LFO_SHAPES, 0),
    lin("depth", "Depth", 0.0, 100.0, 50.0, Unit::Percent),
    lin("phase", "Phase", 0.0, 360.0, 0.0, Unit::None),
    // (added last: older Sets keep their values) off, the LFO holds still while the song is
    // stopped instead of swinging on
    toggle("free_run", "Run When Stopped", false),
    // (added later, after the others: older Sets keep their values)
    // Width: where in the cycle the wave turns - a narrow or wide pulse, a lopsided sine or
    // triangle, a saw at the ends; Jitter adds wandering noise; Smooth glides the output;
    // Offset moves the wave up or down; Steps quantizes it into that many levels
    lin("width", "Width", 1.0, 99.0, 50.0, Unit::Percent),
    lin("jitter", "Jitter", 0.0, 100.0, 0.0, Unit::Percent),
    lin("smooth", "Smooth", 0.0, 100.0, 0.0, Unit::Percent),
    lin("offset", "Offset", -100.0, 100.0, 0.0, Unit::Percent),
    lin("steps", "Steps", 0.0, 16.0, 0.0, Unit::None),
];
pub static MOD_LFO_INFO: PluginInfo = PluginInfo { id: "mod_lfo", name: "LFO", short_name: "LFO", category: Category::Other, params: &MOD_LFO_PARAMS, is_instrument: false, audiosuite: false };

static MOD_ENV_PARAMS: [ParamInfo; 4] = [
    lin("gain", "Gain", 0.0, 24.0, 6.0, Unit::Db),
    log("rise", "Rise", 1.0, 1000.0, 20.0, Unit::Ms),
    log("fall", "Fall", 5.0, 3000.0, 200.0, Unit::Ms),
    lin("depth", "Depth", -100.0, 100.0, 50.0, Unit::Percent),
];
pub static MOD_ENV_INFO: PluginInfo = PluginInfo { id: "mod_env", name: "Envelope Follower", short_name: "Env Follow", category: Category::Other, params: &MOD_ENV_PARAMS, is_instrument: false, audiosuite: false };

/// Expression Control's inputs.
pub const EXPR_INPUTS: &[&str] = &["Velocity", "Mod Wheel", "Pitch Bend", "Pressure", "Key", "Random"];

static MOD_EXPR_PARAMS: [ParamInfo; 5] = [
    choice("input", "Input", EXPR_INPUTS, 0),
    lin("min", "Min", 0.0, 100.0, 0.0, Unit::Percent),
    lin("max", "Max", 0.0, 100.0, 100.0, Unit::Percent),
    log("rise", "Smooth", 1.0, 2000.0, 20.0, Unit::Ms),
    lin("depth", "Depth", -100.0, 100.0, 50.0, Unit::Percent),
];
pub static MOD_EXPR_INFO: PluginInfo = PluginInfo { id: "mod_expr", name: "Expression Control", short_name: "Expression", category: Category::Other, params: &MOD_EXPR_PARAMS, is_instrument: false, audiosuite: false };

static MOD_ENVMIDI_PARAMS: [ParamInfo; 6] = [
    log("attack", "Attack", 1.0, 5000.0, 10.0, Unit::Ms),
    log("decay", "Decay", 1.0, 5000.0, 300.0, Unit::Ms),
    lin("sustain", "Sustain", 0.0, 100.0, 50.0, Unit::Percent),
    log("release", "Release", 1.0, 10000.0, 400.0, Unit::Ms),
    lin("vel", "Velocity", 0.0, 100.0, 50.0, Unit::Percent),
    lin("depth", "Depth", -100.0, 100.0, 50.0, Unit::Percent),
];
pub static MOD_ENVMIDI_INFO: PluginInfo = PluginInfo { id: "mod_envmidi", name: "Envelope MIDI", short_name: "Env MIDI", category: Category::Other, params: &MOD_ENVMIDI_PARAMS, is_instrument: false, audiosuite: false };

/// Shaper MIDI's shapes and how it starts.
pub const SHAPER_SHAPES: &[&str] = &["Rise", "Fall", "Hump", "Steps", "Bounce", "Pulse"];
pub const SHAPER_TRIGGERS: &[&str] = &["Free", "Note"];

static MOD_SHAPER_PARAMS: [ParamInfo; 4] = [
    choice("shape", "Shape", SHAPER_SHAPES, 2),
    choice("sync_rate", "Rate", crate::fx::SYNC_NAMES, 8),
    choice("trigger", "Trigger", SHAPER_TRIGGERS, 0),
    lin("depth", "Depth", -100.0, 100.0, 50.0, Unit::Percent),
];
pub static MOD_SHAPER_INFO: PluginInfo = PluginInfo { id: "mod_shaper", name: "Shaper MIDI", short_name: "Shaper", category: Category::Other, params: &MOD_SHAPER_PARAMS, is_instrument: false, audiosuite: false };

/// Shaper MIDI's shape (0..1) at `f` (0..1 through one cycle).
pub fn shaper_shape(shape: usize, f: f32) -> f32 {
    let f = f.rem_euclid(1.0);
    match shape {
        0 => f,
        1 => 1.0 - f,
        2 => (f * PI).sin(),
        3 => (f * 4.0).floor() / 3.0,
        4 => (1.0 - f) * (f * PI * 3.0).sin().abs(),
        _ => if f < 0.25 { 1.0 } else { 0.0 },
    }
}

/// A modulator device: the sound passes through untouched; the engine reads its settings and
/// moves the control it is mapped to (see `engine::modulate`).
pub struct Modulator {
    p: Params,
    info: &'static PluginInfo,
}
impl Modulator {
    pub fn lfo() -> Self {
        Self { p: Params::new(&MOD_LFO_INFO), info: &MOD_LFO_INFO }
    }
    pub fn env() -> Self {
        Self { p: Params::new(&MOD_ENV_INFO), info: &MOD_ENV_INFO }
    }
    pub fn of(info: &'static PluginInfo) -> Self {
        Self { p: Params::new(info), info }
    }
}
impl Plugin for Modulator {
    fn info(&self) -> &'static PluginInfo {
        self.info
    }
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        self.p.set(id, v)
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.p.get(id)
    }
    fn prepare(&mut self, _sr: f32, _m: usize, _c: usize) {}
    fn reset(&mut self) {}
    fn process(&mut self, _io: &mut [Vec<f32>], _frames: usize) {}
}

/// A hashed value -1..1 for integer `k` (the random shapes and the jitter).
fn hash_unit(k: i64, salt: u64) -> f32 {
    let mut h = (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03 ^ salt;
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h % 20_001) as f32 / 10_000.0 - 1.0
}

/// The LFO's output at `phase` (cycles) before Depth: the shape with Width bending where in the
/// cycle it turns, Jitter's wandering noise, Steps and Offset (all as the LFO device has them,
/// in its own units). The display draws the same.
pub fn lfo_wave(shape: usize, phase: f64, width: f32, jitter: f32, steps: f32, offset: f32) -> f32 {
    let cycle = phase.floor();
    let f = phase.rem_euclid(1.0) as f32;
    // Width: the first half of the cycle takes `width` of it, the second the rest
    let w = (width / 100.0).clamp(0.01, 0.99);
    let bent = if f < w { 0.5 * f / w } else { 0.5 + 0.5 * (f - w) / (1.0 - w) };
    let mut v = match shape {
        // Smooth Random: from one random value to the next, eased
        6 => {
            let (a, b) = (hash_unit(cycle as i64, 1), hash_unit(cycle as i64 + 1, 1));
            let e = 0.5 - 0.5 * (bent * std::f32::consts::PI).cos();
            a + (b - a) * e
        }
        // Noise: a new random value 32 times a cycle, eased between
        7 => {
            let x = phase * 32.0;
            let k = x.floor() as i64;
            let t = (x - x.floor()) as f32;
            let e = 0.5 - 0.5 * (t * std::f32::consts::PI).cos();
            hash_unit(k, 2) + (hash_unit(k + 1, 2) - hash_unit(k, 2)) * e
        }
        _ => lfo_shape(shape, cycle + bent as f64),
    };
    // Jitter: noise wandering 16 times a cycle, added on top
    if jitter > 0.0 {
        let x = phase * 16.0;
        let k = x.floor() as i64;
        let t = (x - x.floor()) as f32;
        let n = hash_unit(k, 3) + (hash_unit(k + 1, 3) - hash_unit(k, 3)) * t;
        v += n * jitter / 100.0;
    }
    if steps >= 2.0 {
        let s = steps.round();
        v = ((v * 0.5 + 0.5) * (s - 1.0)).round() / (s - 1.0) * 2.0 - 1.0;
    }
    (v + offset / 100.0).clamp(-1.0, 1.0)
}

/// The LFO's value (-1..1) at `phase` (0..1, any number of cycles); Random holds one random
/// level per cycle.
pub fn lfo_shape(shape: usize, phase: f64) -> f32 {
    let f = phase.rem_euclid(1.0) as f32;
    match shape {
        0 => (f * TAU).sin(),
        1 => 1.0 - 4.0 * (f - 0.5).abs(),
        2 => 2.0 * f - 1.0,
        3 => 1.0 - 2.0 * f,
        4 => if f < 0.5 { 1.0 } else { -1.0 },
        _ => {
            let k = phase.floor() as i64 as u64;
            let mut h = k.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
            h ^= h >> 31;
            h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            h ^= h >> 29;
            (h % 20_001) as f32 / 10_000.0 - 1.0
        }
    }
}

// ================================================================== Tuner

static TUNER_PARAMS: [ParamInfo; 2] = [lin("reference", "Reference", 415.0, 466.0, 440.0, Unit::Hz), toggle("mute", "Mute Output", false)];
pub static TUNER_INFO: PluginInfo = PluginInfo { id: "tuner", name: "Tuner", short_name: "Tuner", category: Category::Other, params: &TUNER_PARAMS, is_instrument: false, audiosuite: false };

/// Shows the pitch of what it hears (its display reads the device's scope); the sound passes
/// through, or is muted while tuning.
pub struct Tuner {
    p: Params,
}
impl Tuner {
    pub fn new() -> Self {
        Self { p: Params::new(&TUNER_INFO) }
    }
}
impl Plugin for Tuner {
    basics!(TUNER_INFO);
    fn prepare(&mut self, _sr: f32, _m: usize, _c: usize) {}
    fn reset(&mut self) {}
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        if self.p.g(1) >= 0.5 {
            let (nc, n) = io_size(io, frames);
            for c in io.iter_mut().take(nc) {
                c[..n].iter_mut().for_each(|x| *x = 0.0);
            }
        }
    }
}

/// The fundamental of `x` in Hz (60..1500 Hz) and how sure the guess is (0..1), using the
/// cumulative-mean normalised difference (as in YIN). `None` for silence or noise.
pub fn detect_pitch(x: &[f32], sr: f32) -> Option<(f32, f32)> {
    detect_pitch_with(x, sr, &mut Vec::new())
}

/// `detect_pitch` with its working space in `scratch`: no allocation once `scratch` holds
/// `2 * (sr / 60 + 1)` values (Pitch Correct sizes it in `prepare` - #245).
pub fn detect_pitch_with(x: &[f32], sr: f32, scratch: &mut Vec<f32>) -> Option<(f32, f32)> {
    let tmin = (sr / 1500.0) as usize;
    let tmax = (sr / 60.0) as usize;
    let w = x.len().saturating_sub(tmax).min(2048);
    if w < 256 || tmin < 2 {
        return None;
    }
    let energy: f32 = x[..w].iter().map(|v| v * v).sum::<f32>() / w as f32;
    if energy < 1e-7 {
        return None;
    }
    scratch.clear();
    scratch.resize(2 * (tmax + 1), 0.0);
    let (d, cm) = scratch.split_at_mut(tmax + 1);
    cm.fill(1.0);
    for (tau, dv) in d.iter_mut().enumerate().skip(1) {
        let mut s = 0.0;
        for i in 0..w {
            let e = x[i] - x[i + tau];
            s += e * e;
        }
        *dv = s;
    }
    let mut run = 0.0;
    for tau in 1..=tmax {
        run += d[tau];
        cm[tau] = if run > 0.0 { d[tau] * tau as f32 / run } else { 1.0 };
    }
    let mut best = None;
    let mut tau = tmin;
    while tau < tmax {
        if cm[tau] < 0.15 {
            while tau + 1 < tmax && cm[tau + 1] < cm[tau] {
                tau += 1;
            }
            best = Some(tau);
            break;
        }
        tau += 1;
    }
    let tau = best?;
    let (a, b, c) = (cm[tau - 1], cm[tau], cm[(tau + 1).min(tmax)]);
    let den = a - 2.0 * b + c;
    let shift = if den.abs() > 1e-9 { 0.5 * (a - c) / den } else { 0.0 };
    let period = tau as f32 + shift.clamp(-1.0, 1.0);
    Some((sr / period, (1.0 - b).clamp(0.0, 1.0)))
}

// ================================================================== Looper

const LOOP_STATES: &[&str] = &["Stop", "Record", "Play", "Overdub"];
const LOOP_SPEEDS: &[&str] = &["Half", "Normal", "Double"];
static LOOPER_PARAMS: [ParamInfo; 6] = [
    choice("state", "State", LOOP_STATES, 0),
    lin("feedback", "Feedback", 0.0, 100.0, 100.0, Unit::Percent),
    choice("speed", "Speed", LOOP_SPEEDS, 1),
    toggle("reverse", "Reverse", false),
    lin("level", "Loop Level", -36.0, 6.0, 0.0, Unit::Db),
    lin("monitor", "Monitor", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static LOOPER_INFO: PluginInfo = PluginInfo { id: "looper", name: "Looper", short_name: "Looper", category: Category::Delay, params: &LOOPER_PARAMS, is_instrument: false, audiosuite: false };

/// Records what comes in, then plays it round: Record sets the loop's length when you switch
/// to Play or Overdub; Overdub layers more on top (Feedback fades the older layers); Stop keeps
/// the loop silently; Record again starts a new one. Up to 60 seconds.
pub struct Looper {
    p: Params,
    sr: f32,
    buf: [Vec<f32>; 2],
    len: usize,
    pos: f64,
    prev_state: usize,
}
impl Looper {
    pub fn new() -> Self {
        Self { p: Params::new(&LOOPER_INFO), sr: 48000.0, buf: [vec![], vec![]], len: 0, pos: 0.0, prev_state: 0 }
    }
    /// How long the recorded loop is, in seconds.
    #[cfg(test)]
    pub fn loop_seconds(&self) -> f32 {
        self.len as f32 / self.sr
    }
}
impl Plugin for Looper {
    basics!(LOOPER_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        if (self.sr - sr).abs() > 1.0 || self.buf[0].is_empty() {
            self.sr = sr;
            let cap = (sr * 60.0) as usize;
            self.buf = [vec![0.0; cap], vec![0.0; cap]];
            self.len = 0;
            self.pos = 0.0;
        }
    }
    fn reset(&mut self) {
        self.pos = 0.0;
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        if self.buf[0].is_empty() || nc == 0 {
            return;
        }
        let state = (self.p.g(0) as usize).min(3);
        if state != self.prev_state {
            if state == 1 {
                self.len = 0;
                self.pos = 0.0;
            } else if self.prev_state == 1 {
                self.pos = 0.0;
            }
            self.prev_state = state;
        }
        let fb = self.p.g(1) / 100.0;
        let speed = [0.5f64, 1.0, 2.0][(self.p.g(2) as usize).min(2)];
        let rev = self.p.g(3) >= 0.5;
        let level = db_to_gain(self.p.g(4));
        let mon = self.p.g(5) / 100.0;
        let cap = self.buf[0].len();
        for i in 0..n {
            let inp = [io[0][i], if nc > 1 { io[1][i] } else { io[0][i] }];
            let mut out = [inp[0] * mon, inp[1] * mon];
            match state {
                1 => {
                    if self.len < cap {
                        for c in 0..2 {
                            self.buf[c][self.len] = inp[c];
                        }
                        self.len += 1;
                    }
                }
                2 | 3 if self.len > 0 => {
                    let l = self.len as f64;
                    let p = self.pos.rem_euclid(l);
                    let i0 = p.floor() as usize % self.len;
                    let i1 = (i0 + 1) % self.len;
                    let f = (p - p.floor()) as f32;
                    for c in 0..2 {
                        let v = self.buf[c][i0] + (self.buf[c][i1] - self.buf[c][i0]) * f;
                        out[c] += v * level;
                    }
                    let step = if rev { -speed } else { speed };
                    if state == 3 {
                        // the input goes into each loop sample the head leaves this step, Feedback
                        // once on each: at Half speed a sample was written twice (+6 dB, older
                        // layers lowered twice), at Double every other one was skipped (#247)
                        let crossed = ((p + step).floor() - p.floor()).abs() as usize;
                        let dir: isize = if rev { -1 } else { 1 };
                        for j in 0..crossed {
                            let s = (i0 as isize + dir * j as isize).rem_euclid(self.len as isize) as usize;
                            for c in 0..2 {
                                self.buf[c][s] = self.buf[c][s] * fb + inp[c];
                            }
                        }
                    }
                    self.pos = (p + step).rem_euclid(l);
                }
                _ => {}
            }
            io[0][i] = out[0];
            if nc > 1 {
                io[1][i] = out[1];
            }
        }
    }
}

// ================================================================== Vocoder

const VOC_CARRIERS: &[&str] = &["Noise", "Saw", "Pulse"];
const VOC_BANDS: usize = 16;
static VOC_PARAMS: [ParamInfo; 9] = [
    choice("carrier", "Carrier", VOC_CARRIERS, 1),
    log("pitch", "Carrier Pitch", 40.0, 1000.0, 110.0, Unit::Hz),
    log("low", "Low Band", 60.0, 1000.0, 100.0, Unit::Hz),
    log("high", "High Band", 1500.0, 16000.0, 7000.0, Unit::Hz),
    lin("formant", "Formant", -12.0, 12.0, 0.0, Unit::Semitones),
    log("release", "Release", 2.0, 500.0, 40.0, Unit::Ms),
    lin("depth", "Depth", 0.0, 100.0, 100.0, Unit::Percent),
    lin("gain", "Gain", -12.0, 24.0, 6.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static VOC_INFO: PluginInfo = PluginInfo { id: "vocoder", name: "Vocoder", short_name: "Vocoder", category: Category::Modulation, params: &VOC_PARAMS, is_instrument: false, audiosuite: false };

/// Sixteen bands: the input's level in each band shapes an internal carrier (noise, a saw or a
/// pulse wave at Carrier Pitch), so whatever comes in "speaks" through the carrier.
pub struct Vocoder {
    p: Params,
    sr: f32,
    an: Vec<Biquad>,
    syn: Vec<Biquad>,
    env: [f32; VOC_BANDS],
    phase: f32,
    rng: Rng,
    key: (f32, f32, f32),
}
impl Vocoder {
    pub fn new() -> Self {
        Self { p: Params::new(&VOC_INFO), sr: 48000.0, an: vec![], syn: vec![], env: [0.0; VOC_BANDS], phase: 0.0, rng: Rng(0x1234_5678), key: (0.0, 0.0, 99.0) }
    }
    fn design(&mut self) {
        let (lo, hi, fm) = (self.p.g(2), self.p.g(3), self.p.g(4));
        if self.key == (lo, hi, fm) && !self.an.is_empty() {
            return;
        }
        self.key = (lo, hi, fm);
        let shift = 2f32.powf(fm / 12.0);
        let q = 5.0;
        let sr = self.sr;
        let f = |b: usize| lo * (hi / lo).powf(b as f32 / (VOC_BANDS - 1) as f32);
        if self.an.len() != VOC_BANDS || self.syn.len() != VOC_BANDS {
            // (made in `prepare`; a band moved later sets the filters in place - #48)
            self.an = (0..VOC_BANDS).map(|b| bq(FilterType::BandPass, f(b), q, sr)).collect();
            self.syn = (0..VOC_BANDS).map(|b| bq(FilterType::BandPass, f(b) * shift, q, sr)).collect();
            return;
        }
        for (b, (a, s)) in self.an.iter_mut().zip(self.syn.iter_mut()).enumerate() {
            a.set(FilterType::BandPass, f(b).clamp(10.0, sr * 0.45), q, 0.0, sr);
            s.set(FilterType::BandPass, (f(b) * shift).clamp(10.0, sr * 0.45), q, 0.0, sr);
        }
    }
}
impl Plugin for Vocoder {
    basics!(VOC_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.an.clear();
        self.design();
    }
    fn reset(&mut self) {
        self.env = [0.0; VOC_BANDS];
        self.an.iter_mut().chain(self.syn.iter_mut()).for_each(Biquad::reset);
    }
    /// A quiet sound opens the bands over the envelopes' attack, and the carrier may be near 0 then: a
    /// cycle of the lowest one, or the effect was rested before it was heard (#1418).
    fn tail_samples(&self) -> usize {
        (self.sr * 0.03) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        if nc == 0 {
            return;
        }
        self.design();
        let carrier = self.p.g(0) as usize;
        let inc = self.p.g(1) / self.sr;
        let rel = coef(self.p.g(5), self.sr);
        let att = coef(2.0, self.sr);
        let depth = self.p.g(6) / 100.0;
        let gain = db_to_gain(self.p.g(7));
        let mix = self.p.g(8) / 100.0;
        for i in 0..n {
            let m = if nc > 1 { (io[0][i] + io[1][i]) * 0.5 } else { io[0][i] };
            self.phase = crate::inst::fr(self.phase + inc);
            let car = match carrier {
                0 => self.rng.bi() * 0.5,
                1 => self.phase * 2.0 - 1.0,
                _ => {
                    if self.phase < 0.5 { 0.8 } else { -0.8 }
                }
            };
            let mut y = 0.0;
            for b in 0..VOC_BANDS {
                let a = self.an[b].process_sample(m).abs();
                let e = &mut self.env[b];
                let k = if a > *e { att } else { rel };
                *e = a + (*e - a) * k;
                let lvl = (1.0 - depth) + depth * (*e * 6.0).min(4.0);
                y += self.syn[b].process_sample(car) * lvl;
            }
            let wet = (y * gain * 0.5).tanh();
            for c in io.iter_mut().take(nc) {
                c[i] = blend(c[i], wet, mix);
            }
        }
    }
}

// ================================================================== Multi Drive

const DRIVE_ROUTES: &[&str] = &["Single", "Serial", "Parallel", "Mid/Side"];
const DRIVE_SHAPES: &[&str] = &["Soft", "Hard", "Fold", "Tube", "Rectify", "Crush"];
static DRIVE_PARAMS: [ParamInfo; 12] = [
    choice("routing", "Routing", DRIVE_ROUTES, 1),
    choice("shape1", "Shape 1", DRIVE_SHAPES, 0),
    lin("drive1", "Drive 1", 0.0, 36.0, 12.0, Unit::Db),
    log("filter1", "Filter 1", 60.0, 18000.0, 18000.0, Unit::Hz),
    choice("shape2", "Shape 2", DRIVE_SHAPES, 3),
    lin("drive2", "Drive 2", 0.0, 36.0, 6.0, Unit::Db),
    log("filter2", "Filter 2", 60.0, 18000.0, 9000.0, Unit::Hz),
    lin("feedback", "Feedback", 0.0, 95.0, 0.0, Unit::Percent),
    log("fb_time", "Feedback Time", 1.0, 1000.0, 30.0, Unit::Ms),
    lin("tone", "Tone", -100.0, 100.0, 0.0, Unit::Percent),
    lin("output", "Output", -24.0, 12.0, -6.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static DRIVE_INFO: PluginInfo = PluginInfo { id: "multi_drive", name: "Multi Drive", short_name: "Drive", category: Category::Harmonic, params: &DRIVE_PARAMS, is_instrument: false, audiosuite: true };

fn shape(x: f32, kind: usize) -> f32 {
    match kind {
        0 => x.tanh(),
        1 => x.clamp(-1.0, 1.0),
        2 => (x * PI * 0.5).sin(),
        3 => {
            // asymmetric, like a tube stage
            if x >= 0.0 { 1.0 - (-x).exp() } else { -(1.0 - (x * 1.25).exp()) * 0.8 }
        }
        4 => x.abs().min(1.5) - 0.5,
        _ => (x.clamp(-1.0, 1.0) * 8.0).round() / 8.0,
    }
}

/// Two drive stages, each with its own shape and low-pass filter, in series, side by side or
/// on the mid and side; a feedback loop around them adds ringing and grit.
pub struct MultiDrive {
    p: Params,
    sr: f32,
    f1: [Biquad; 2],
    f2: [Biquad; 2],
    lo: [Biquad; 2],
    hi: [Biquad; 2],
    fb: [Ring; 2],
    /// After the drive stages: Rectify's offset taken out before the tone and feedback (#129).
    dc: [DcBlock; 2],
    key: (f32, f32, f32),
    back: Faded<f32>,
}
impl MultiDrive {
    pub fn new() -> Self {
        let b = || bq(FilterType::LowPass, 1000.0, 0.7, 48000.0);
        Self { p: Params::new(&DRIVE_INFO), sr: 48000.0, f1: [b(), b()], f2: [b(), b()], lo: [b(), b()], hi: [b(), b()], fb: [Ring::new(8), Ring::new(8)], dc: [DcBlock::new(48000.0); 2], key: (-1.0, -1.0, -999.0), back: Faded::new() }
    }
    fn design(&mut self) {
        let k = (self.p.g(3), self.p.g(6), self.p.g(9));
        if k == self.key {
            return;
        }
        self.key = k;
        for c in 0..2 {
            self.f1[c].set(FilterType::LowPass, k.0.min(self.sr * 0.45), 0.8, 0.0, self.sr);
            self.f2[c].set(FilterType::LowPass, k.1.min(self.sr * 0.45), 0.8, 0.0, self.sr);
            // tone: a tilt around 1 kHz
            self.lo[c].set(FilterType::LowShelf, 300.0, 0.7, -k.2 * 0.06, self.sr);
            self.hi[c].set(FilterType::HighShelf, 3000.0, 0.7, k.2 * 0.06, self.sr);
        }
    }
}
impl Plugin for MultiDrive {
    basics!(DRIVE_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.fb = [Ring::new((sr * 1.05) as usize), Ring::new((sr * 1.05) as usize)];
        self.dc = [DcBlock::new(sr); 2];
        self.key = (-1.0, -1.0, -999.0);
        self.back.clear();
        self.design();
    }
    fn reset(&mut self) {
        self.back.clear();
        self.fb.iter_mut().for_each(Ring::clear);
        self.dc.iter_mut().for_each(DcBlock::reset);
        for f in self.f1.iter_mut().chain(self.f2.iter_mut()).chain(self.lo.iter_mut()).chain(self.hi.iter_mut()) {
            f.reset();
        }
    }
    fn tail_samples(&self) -> usize {
        self.sr as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        self.design();
        let route = self.p.g(0) as usize;
        let (s1, d1) = (self.p.g(1) as usize, db_to_gain(self.p.g(2)));
        let (s2, d2) = (self.p.g(4) as usize, db_to_gain(self.p.g(5)));
        let fbk = self.p.g(7) / 100.0;
        let fbt = self.p.g(8) * 0.001 * self.sr;
        let out_g = db_to_gain(self.p.g(10));
        let mix = self.p.g(11) / 100.0;
        // (what each stage gives with nothing coming in - Rectify's is -0.5 - left out of what its
        // filter hears, and so of the way out: let in when the effect starts, it thumped - #1453)
        let rest1 = shape(0.0, s1);
        let rest2 = shape(if route == 1 { rest1 * d2 } else { 0.0 }, s2);
        for i in 0..n {
            let dry = [io[0][i], if nc > 1 { io[1][i] } else { io[0][i] }];
            let back = self.back.at(fbt, self.sr);
            let mut x = [dry[0] + back.read(|t| self.fb[0].read(t)) * fbk, dry[1] + back.read(|t| self.fb[1].read(t)) * fbk];
            if route == 3 {
                x = [(x[0] + x[1]) * 0.5, (x[0] - x[1]) * 0.5];
            }
            let mut y = [0.0f32; 2];
            for c in 0..2 {
                let a = self.f1[c].process_sample(shape(x[c] * d1, s1) - rest1);
                y[c] = match route {
                    0 => a,
                    1 => self.f2[c].process_sample(shape((a + rest1) * d2, s2) - rest2),
                    2 => (a + self.f2[c].process_sample(shape(x[c] * d2, s2) - rest2)) * 0.6,
                    // mid/side: stage 1 on the mid, stage 2 on the side
                    _ => {
                        if c == 0 { a } else { self.f2[c].process_sample(shape(x[c] * d2, s2) - rest2) }
                    }
                };
            }
            if route == 3 {
                y = [y[0] + y[1], y[0] - y[1]];
            }
            for c in 0..2 {
                let y0 = self.dc[c].process(y[c]);
                let t = self.hi[c].process_sample(self.lo[c].process_sample(y0));
                self.fb[c].push(t.clamp(-2.0, 2.0));
                y[c] = t * out_g;
            }
            io[0][i] = blend(dry[0], y[0], mix);
            if nc > 1 {
                io[1][i] = blend(dry[1], y[1], mix);
            }
        }
    }
}

// ================================================================== Dual Reverb

const REV_ALGOS: &[&str] = &["Dark Hall", "Bright Room", "Shimmer", "Quartz"];
static DREV_PARAMS: [ParamInfo; 11] = [
    choice("algorithm", "Algorithm", REV_ALGOS, 0),
    lin("predelay", "Predelay", 0.0, 250.0, 20.0, Unit::Ms),
    lin("size", "Size", 0.0, 100.0, 60.0, Unit::Percent),
    log("decay", "Decay", 0.2, 30.0, 3.0, Unit::Seconds),
    log("damping", "Damping", 1000.0, 20000.0, 7000.0, Unit::Hz),
    lin("early", "Early", 0.0, 100.0, 40.0, Unit::Percent),
    lin("shimmer", "Shimmer", 0.0, 100.0, 0.0, Unit::Percent),
    lin("modulation", "Modulation", 0.0, 100.0, 25.0, Unit::Percent),
    lin("width", "Width", 0.0, 100.0, 100.0, Unit::Percent),
    lin("mix", "Dry/Wet", 0.0, 100.0, 30.0, Unit::Percent),
    // Freeze: the tail holds forever and takes in nothing new (after the others, so Sets
    // saved before still load)
    toggle("freeze", "Freeze", false),
];
pub static DREV_INFO: PluginInfo = PluginInfo { id: "dual_reverb", name: "Dual Reverb", short_name: "Dual Rev", category: Category::Reverb, params: &DREV_PARAMS, is_instrument: false, audiosuite: true };

const FDN_LENS: [f32; 8] = [1031.0, 1171.0, 1303.0, 1453.0, 1601.0, 1777.0, 1933.0, 2113.0];
const ER_TAPS: [(f32, f32); 6] = [(0.0043, 0.84), (0.0115, 0.7), (0.0191, 0.6), (0.0263, 0.5), (0.0349, 0.42), (0.0437, 0.35)];

/// Two reverbs in one: early reflections (a pattern of short echoes) and a dense late tail of
/// eight feedback lines; the Shimmer part sends the tail an octave up back into itself.
pub struct DualReverb {
    p: Params,
    sr: f32,
    pre: [Ring; 2],
    lines: Vec<Ring>,
    damp: [f32; 8],
    lfo: f32,
    shim: Ring,
    shim_ph: f32,
    /// how far Freeze has taken the lines over to whole, still lengths (1: all the way)
    still: f32,
    /// The Predelay in samples and the room's scale (`size`).
    room: Faded<(f32, f32)>,
    /// What each line kept of the sound each time round when the last block ended.
    kept: Option<[f32; 8]>,
}
impl DualReverb {
    pub fn new() -> Self {
        Self { p: Params::new(&DREV_INFO), sr: 48000.0, pre: [Ring::new(8), Ring::new(8)], lines: vec![], damp: [0.0; 8], lfo: 0.0, shim: Ring::new(8), shim_ph: 0.0, still: 0.0, room: Faded::new(), kept: None }
    }
    /// The room's scale for the reflections and the lines (the Size control, per algorithm).
    fn size(&self) -> f32 {
        0.45 + self.p.g(2) / 100.0 * (if self.p.g(0) as usize == 1 { 0.6 } else { 1.7 })
    }
}
impl Plugin for DualReverb {
    basics!(DREV_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        // (250 ms of predelay plus the last reflection at full Size, with room to spare)
        let pre = (sr * 0.42) as usize;
        self.pre = [Ring::new(pre), Ring::new(pre)];
        let k = sr / 48000.0;
        self.lines = FDN_LENS.iter().map(|l| Ring::new((l * k * 2.2) as usize + 64)).collect();
        self.shim = Ring::new((sr * 0.2) as usize);
        self.reset();
    }
    fn reset(&mut self) {
        self.pre.iter_mut().for_each(Ring::clear);
        self.lines.iter_mut().for_each(Ring::clear);
        self.shim.clear();
        self.damp = [0.0; 8];
        self.room.clear();
        self.kept = None;
    }
    /// The wet sound still to come after the input goes quiet: it starts after the predelay and
    /// the last early reflection, then decays. Counting only the decay let the engine rest it
    /// before a predelayed hit's reverb came out (#918).
    fn tail_samples(&self) -> usize {
        let start = self.p.g(1).clamp(0.0, 250.0) * 0.001 + ER_TAPS[ER_TAPS.len() - 1].0 * self.size() * 1.07;
        (self.sr * (start + self.p.g(3).min(30.0) * 1.2)) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        if self.lines.len() != 8 {
            return;
        }
        let algo = self.p.g(0) as usize;
        let pre = (self.p.g(1) * 0.001 * self.sr).max(1.0);
        let size = self.size();
        let decay = self.p.g(3);
        let damp_f = self.p.g(4) * if algo == 0 { 0.5 } else { 1.0 };
        let early = self.p.g(5) / 100.0;
        let shimmer = (self.p.g(6) / 100.0).max(if algo == 2 { 0.35 } else { 0.0 });
        let modu = self.p.g(7) / 100.0 * if algo == 3 { 2.5 } else { 1.0 };
        let width = self.p.g(8) / 100.0;
        let mix = self.p.g(9) / 100.0;
        let freeze = self.p.g(10) >= 0.5;
        let k = self.sr / 48000.0;
        let line = |j: usize, size: f32| FDN_LENS[j] * k * size;
        // frozen: no loss round the lines and no damping, so the tail neither fades nor dulls
        let gains: [f32; 8] = std::array::from_fn(|j| if freeze { 1.0 } else { 10f32.powf(-3.0 * line(j, size) / (decay * self.sr)) });
        // (over from the last block's, not in one step)
        let kept = self.kept.replace(gains).unwrap_or(gains);
        let dc = if freeze { 0.0 } else { (-TAU * damp_f / self.sr).exp() };
        // (the wobble's phase counted in turns: its eight sines the fast kind, wrapped without
        // a remainder call)
        let lfo_inc = 0.4 / self.sr;
        let shim_len = self.sr * 0.1;
        // (a quarter of a millisecond either way, at every rate - #1789)
        let sway = modu * 12.0 * self.sr / 48_000.0;
        let settle = 1.0 / (0.02 * self.sr);
        for i in 0..n {
            let dry = [io[0][i], if nc > 1 { io[1][i] } else { io[0][i] }];
            self.pre[0].push(dry[0]);
            self.pre[1].push(dry[1]);
            let room = self.room.at((pre, size), self.sr);
            let x = [room.read(|(pre, _)| self.pre[0].read(pre)), room.read(|(pre, _)| self.pre[1].read(pre))];
            // early reflections
            let mut er = [0.0f32; 2];
            for (j, (t, g)) in ER_TAPS.iter().enumerate() {
                // (the right side's a little later: the reflections only, not the predelay with
                // them - at 250 ms every one came 17 ms after its left partner - #1363)
                er[0] += room.read(|(pre, size)| self.pre[j % 2].read(pre + t * self.sr * size)) * g;
                er[1] += room.read(|(pre, size)| self.pre[(j + 1) % 2].read(pre + t * self.sr * size * 1.07)) * g;
            }
            // late tail: read, mix (a Householder reflection), damp, feed back
            self.lfo = crate::inst::fr(self.lfo + lfo_inc);
            // (frozen, each line a whole number of samples long and without the wobble, so what goes
            // round stays as it is: read between samples it lost its highs each time round, and was
            // dark within seconds - #1362. Over 20 ms, and back.)
            self.still = if freeze { (self.still + settle).min(1.0) } else { (self.still - settle).max(0.0) };
            let mut o = [0.0f32; 8];
            for j in 0..8 {
                if self.still < 1.0 {
                    let wob = crate::inst::sin_t(self.lfo + j as f32 / TAU) * sway;
                    o[j] = room.read(|(_, size)| self.lines[j].read(line(j, size) + wob + 2.0));
                }
                if self.still > 0.0 {
                    let held = room.read(|(_, size)| self.lines[j].read((line(j, size) + 2.0).round()));
                    o[j] += (held - o[j]) * self.still;
                }
            }
            let s: f32 = o.iter().sum::<f32>() * 0.25;
            // shimmer: the tail read back twice as fast (an octave up) by two crossfaded heads
            let ph2 = crate::inst::fr(self.shim_ph + 0.5);
            let shim_in = self.shim.read(shim_len * (1.0 - self.shim_ph) + 1.0) * (1.0 - (self.shim_ph * 2.0 - 1.0).abs())
                + self.shim.read(shim_len * (1.0 - ph2) + 1.0) * (1.0 - (ph2 * 2.0 - 1.0).abs());
            self.shim_ph = crate::inst::fr(self.shim_ph + 1.0 / shim_len);
            let inp = if freeze { 0.0 } else { (x[0] + x[1]) * 0.5 + shim_in * shimmer * 0.6 };
            let on = (i + 1) as f32 / n as f32;
            for j in 0..8 {
                let v = (o[j] - s) * (kept[j] + (gains[j] - kept[j]) * on);
                self.damp[j] = v * (1.0 - dc) + self.damp[j] * dc;
                let sign = if j % 2 == 0 { 1.0 } else { -1.0 };
                self.lines[j].push(self.damp[j] + inp * 0.35 * sign);
            }
            let tail_l = o[0] + o[2] + o[4] + o[6];
            let tail_r = o[1] + o[3] + o[5] + o[7];
            self.shim.push((tail_l + tail_r) * 0.25);
            let mid = (tail_l + tail_r) * 0.5;
            let side = (tail_l - tail_r) * 0.5 * width;
            let wet = [(mid + side) * 0.5 + er[0] * early * 0.5, (mid - side) * 0.5 + er[1] * early * 0.5];
            io[0][i] = blend(dry[0], wet[0], mix);
            if nc > 1 {
                io[1][i] = blend(dry[1], wet[1], mix);
            }
        }
    }
}

// ================================================================== STFT engine

const FFT_N: usize = 1024;
const HOP: usize = 256;
const BINS: usize = FFT_N / 2 + 1;

/// Short-time Fourier analysis and resynthesis (1024-point Hann windows, 75% overlap): every
/// 256 samples the latest window's spectrum is handed to the effect, then added back.
struct Stft {
    fwd: Arc<Fft>,
    inv: Arc<Fft>,
    win: Vec<f32>,
    /// The last FFT_N samples in, as a ring: `inp_w` is where the next one goes (the oldest).
    /// Moving the whole window along every sample was about 49 million floats a second (#253).
    inp: Vec<f32>,
    inp_w: usize,
    out: Vec<f32>,
    buf: Vec<Complex32>,
    scratch: Scratch,
    count: usize,
    pos: usize,
}
impl Stft {
    fn new() -> Self {
        let fwd = crate::fft::forward(FFT_N);
        let inv = crate::fft::inverse(FFT_N);
        let sl = fwd.scratch();
        let win = (0..FFT_N).map(|i| 0.5 - 0.5 * (TAU * i as f32 / FFT_N as f32).cos()).collect();
        Self { fwd, inv, win, inp: vec![0.0; FFT_N], inp_w: 0, out: vec![0.0; FFT_N * 2], buf: vec![Complex32::new(0.0, 0.0); FFT_N], scratch: sl, count: 0, pos: 0 }
    }
    fn zero(&mut self) {
        self.inp.iter_mut().for_each(|v| *v = 0.0);
        self.out.iter_mut().for_each(|v| *v = 0.0);
        self.inp_w = 0;
        self.count = 0;
    }
    /// Feeds one sample in and returns one out (FFT_N samples later); `f` edits the half
    /// spectrum (bins 0..=N/2) of each frame.
    fn tick(&mut self, x: f32, f: &mut dyn FnMut(&mut [Complex32])) -> f32 {
        self.inp[self.inp_w] = x;
        self.inp_w = (self.inp_w + 1) % FFT_N;
        let y = self.out[self.pos];
        self.out[self.pos] = 0.0;
        self.pos = (self.pos + 1) % self.out.len();
        self.count += 1;
        if self.count >= HOP {
            self.count = 0;
            // (the ring unrolled, oldest first, only when a frame is due)
            let (newer, older) = self.inp.split_at(self.inp_w);
            for (i, v) in older.iter().chain(newer).enumerate() {
                self.buf[i] = Complex32::new(v * self.win[i], 0.0);
            }
            self.fwd.process_with_scratch(&mut self.buf, &mut self.scratch);
            f(&mut self.buf[..BINS]);
            // keep the spectrum of a real signal
            for b in 1..FFT_N / 2 {
                self.buf[FFT_N - b] = self.buf[b].conj();
            }
            self.inv.process_with_scratch(&mut self.buf, &mut self.scratch);
            // Hann analysis + Hann synthesis at 75% overlap sums to 1.5
            let norm = 1.0 / (FFT_N as f32 * 1.5);
            let len = self.out.len();
            for i in 0..FFT_N {
                let k = (self.pos + i) % len;
                self.out[k] += self.buf[i].re * self.win[i] * norm;
            }
        }
        y
    }
}

/// A delay line for the dry signal, so it lines up with the spectral path.
fn dry_line() -> [Ring; 2] {
    [Ring::new(FFT_N + 8), Ring::new(FFT_N + 8)]
}

// ================================================================== Spectral Delay

static SPT_PARAMS: [ParamInfo; 6] = [
    toggle("freeze", "Freeze", false),
    log("time", "Delay Time", 10.0, 2000.0, 250.0, Unit::Ms),
    lin("feedback", "Feedback", 0.0, 95.0, 40.0, Unit::Percent),
    lin("tilt", "Tilt", -100.0, 100.0, 0.0, Unit::Percent),
    lin("spray", "Spray", 0.0, 100.0, 0.0, Unit::Percent),
    lin("mix", "Dry/Wet", 0.0, 100.0, 50.0, Unit::Percent),
];
pub static SPT_INFO: PluginInfo = PluginInfo { id: "spectral_time", name: "Spectral Delay", short_name: "Spec Dly", category: Category::Delay, params: &SPT_PARAMS, is_instrument: false, audiosuite: false };

const SPT_FRAMES: usize = 400;
/// How far back Spectral Delay can ask, in Delay Times: 1.8 with full Tilt, 1 more with full Spray.
const SPT_LONGEST: f32 = 2.85;

/// Delays each frequency on its own: Tilt makes highs or lows come back later, Spray scatters
/// them; Freeze holds the sound that is there now and lets it ring on.
pub struct SpectralTime {
    p: Params,
    sr: f32,
    stft: [Stft; 2],
    hist: [Vec<Complex32>; 2],
    frame: [usize; 2],
    frozen: [Vec<f32>; 2],
    phase: [Vec<f32>; 2],
    capture: [bool; 2],
    was_frozen: bool,
    dry: [Ring; 2],
    rng: Rng,
    /// how many frames the history holds: Delay Time's longest (2 s) at this sample rate
    frames: usize,
}
impl SpectralTime {
    pub fn new() -> Self {
        let z = Complex32::new(0.0, 0.0);
        Self {
            p: Params::new(&SPT_INFO),
            sr: 48000.0,
            stft: [Stft::new(), Stft::new()],
            hist: [vec![z; SPT_FRAMES * BINS], vec![z; SPT_FRAMES * BINS]],
            frame: [0; 2],
            frozen: [vec![0.0; BINS], vec![0.0; BINS]],
            phase: [vec![0.0; BINS], vec![0.0; BINS]],
            capture: [false; 2],
            was_frozen: false,
            dry: dry_line(),
            rng: Rng(0x9e37_79b9),
            frames: SPT_FRAMES,
        }
    }
}
impl Plugin for SpectralTime {
    basics!(SPT_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        // (the longest Delay Time, 2 s, with full Tilt - up to 1.8 times it - and full Spray - as
        // much again: past the end every bin came back at one moment - #1118. At any rate: at
        // 96 kHz 400 frames were only 1 s)
        self.frames = SPT_FRAMES.max((SPT_LONGEST * 2.0 * sr / HOP as f32).ceil() as usize + 4);
        let z = Complex32::new(0.0, 0.0);
        for h in &mut self.hist {
            h.resize(self.frames * BINS, z);
        }
        self.reset();
    }
    fn reset(&mut self) {
        self.stft.iter_mut().for_each(Stft::zero);
        for h in &mut self.hist {
            h.iter_mut().for_each(|v| *v = Complex32::new(0.0, 0.0));
        }
        self.dry.iter_mut().for_each(Ring::clear);
    }
    fn latency(&self) -> usize {
        FFT_N
    }
    fn tail_samples(&self) -> usize {
        (self.sr * 6.0) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let freeze = self.p.g(0) >= 0.5;
        let nf = self.frames;
        let base = (self.p.g(1) * 0.001 * self.sr / HOP as f32).clamp(1.0, (nf - 2) as f32);
        let fb = self.p.g(2) / 100.0;
        let tilt = self.p.g(3) / 100.0;
        let spray = self.p.g(4) / 100.0;
        let mix = self.p.g(5) / 100.0;
        if freeze && !self.was_frozen {
            self.capture = [true; 2];
        }
        self.was_frozen = freeze;
        let Self { stft, hist, frame, frozen, phase, capture, dry, rng, .. } = self;
        for c in 0..nc {
            for i in 0..n {
                let x = io[c][i];
                dry[c].push(x);
                let d = dry[c].read(FFT_N as f32 + 1.0);
                let fr = &mut frame[c];
                let cap = &mut capture[c];
                let (h, fz, ph) = (&mut hist[c], &mut frozen[c], &mut phase[c]);
                let mut f = |s: &mut [Complex32]| {
                    let now = *fr % nf;
                    if freeze {
                        if *cap {
                            for b in 0..BINS {
                                fz[b] = s[b].norm();
                                ph[b] = s[b].arg();
                            }
                            *cap = false;
                        }
                        // (what comes in goes on into the history: left as it was, its old sound
                        // came back when Freeze went off - #1114)
                        h[now * BINS..(now + 1) * BINS].copy_from_slice(&s[..BINS]);
                        for b in 0..BINS {
                            ph[b] = (ph[b] + TAU * b as f32 * HOP as f32 / FFT_N as f32) % TAU;
                            s[b] = Complex32::from_polar(fz[b], ph[b]);
                        }
                    } else {
                        for b in 0..BINS {
                            let t = b as f32 / BINS as f32 - 0.5;
                            let del = (base * (1.0 + tilt * t * 1.6) + spray * base * rng.next()).clamp(1.0, (nf - 1) as f32) as usize;
                            let past = h[((now + nf - del) % nf) * BINS + b];
                            h[now * BINS + b] = s[b] + past * fb;
                            s[b] = past;
                        }
                    }
                    *fr += 1;
                };
                let y = stft[c].tick(x, &mut f);
                io[c][i] = blend(d, y, mix);
            }
        }
    }
}

// ================================================================== Spectral Blur

static SPB_PARAMS: [ParamInfo; 6] = [
    lin("amount", "Blur", 0.0, 100.0, 60.0, Unit::Percent),
    log("low", "Low Freq", 20.0, 20000.0, 200.0, Unit::Hz),
    log("high", "High Freq", 20.0, 20000.0, 12000.0, Unit::Hz),
    lin("halo", "Halo", 0.0, 100.0, 30.0, Unit::Percent),
    lin("residual", "Residual", 0.0, 100.0, 0.0, Unit::Percent),
    lin("mix", "Dry/Wet", 0.0, 100.0, 70.0, Unit::Percent),
];
pub static SPB_INFO: PluginInfo = PluginInfo { id: "spectral_blur", name: "Spectral Blur", short_name: "Blur", category: Category::Reverb, params: &SPB_PARAMS, is_instrument: false, audiosuite: false };

/// Smears the sound in time and pitch between Low Freq and High Freq, into a soft wash; Halo
/// spreads each frequency to its neighbours, Residual keeps some of the frequencies outside.
pub struct SpectralBlur {
    p: Params,
    sr: f32,
    stft: [Stft; 2],
    avg: [Vec<f32>; 2],
    tmp: Vec<f32>,
    dry: [Ring; 2],
    rng: Rng,
}
impl SpectralBlur {
    pub fn new() -> Self {
        Self { p: Params::new(&SPB_INFO), sr: 48000.0, stft: [Stft::new(), Stft::new()], avg: [vec![0.0; BINS], vec![0.0; BINS]], tmp: vec![0.0; BINS], dry: dry_line(), rng: Rng(0x2545_f491) }
    }
}
impl Plugin for SpectralBlur {
    basics!(SPB_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.reset();
    }
    fn reset(&mut self) {
        self.stft.iter_mut().for_each(Stft::zero);
        self.avg.iter_mut().for_each(|a| a.iter_mut().for_each(|v| *v = 0.0));
        self.dry.iter_mut().for_each(Ring::clear);
    }
    fn latency(&self) -> usize {
        FFT_N
    }
    fn tail_samples(&self) -> usize {
        (self.sr * 8.0) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        // (the blur as long at every sample rate - #1706)
        let a = (0.5 + (self.p.g(0) / 100.0).powf(0.5) * 0.495).powf(48_000.0 / self.sr);
        let bin_hz = self.sr / FFT_N as f32;
        let (lo, hi) = (self.p.g(1).min(self.p.g(2)), self.p.g(1).max(self.p.g(2)));
        let (b0, b1) = (((lo / bin_hz) as usize).min(BINS - 1), ((hi / bin_hz) as usize).min(BINS - 1));
        let halo = (self.p.g(3) / 100.0 * 6.0) as usize;
        let resid = self.p.g(4) / 100.0;
        let mix = self.p.g(5) / 100.0;
        let Self { stft, avg, tmp, dry, rng, .. } = self;
        for c in 0..nc {
            for i in 0..n {
                let x = io[c][i];
                dry[c].push(x);
                let d = dry[c].read(FFT_N as f32 + 1.0);
                let av = &mut avg[c];
                let mut f = |s: &mut [Complex32]| {
                    for b in 0..BINS {
                        tmp[b] = s[b].norm();
                    }
                    for b in 0..BINS {
                        // halo: the loudest neighbour within reach
                        let (l, r) = (b.saturating_sub(halo), (b + halo).min(BINS - 1));
                        let m = tmp[l..=r].iter().fold(0.0f32, |acc, v| acc.max(*v)) * 0.6 + tmp[b] * 0.4;
                        // (outside Low to High too: once that opened again, it played on from the sound
                        // of long ago - #1696)
                        av[b] = av[b] * a + m * (1.0 - a);
                        if b < b0 || b > b1 {
                            s[b] *= resid;
                            continue;
                        }
                        s[b] = Complex32::from_polar(av[b], rng.next() * TAU);
                    }
                };
                let y = stft[c].tick(x, &mut f);
                io[c][i] = blend(d, y, mix);
            }
        }
    }
}

// ================================================================== Spectral Resonator

static SPR_PARAMS: [ParamInfo; 6] = [
    lin("pitch", "Pitch", 24.0, 96.0, 48.0, Unit::Semitones),
    lin("harmonics", "Harmonics", 1.0, 64.0, 16.0, Unit::None),
    log("decay", "Decay", 50.0, 8000.0, 800.0, Unit::Ms),
    lin("stretch", "Stretch", -100.0, 100.0, 0.0, Unit::Percent),
    lin("brightness", "Brightness", 0.0, 100.0, 60.0, Unit::Percent),
    lin("mix", "Dry/Wet", 0.0, 100.0, 60.0, Unit::Percent),
];
pub static SPR_INFO: PluginInfo = PluginInfo { id: "spectral_resonator", name: "Spectral Resonator", short_name: "Spec Res", category: Category::Modulation, params: &SPR_PARAMS, is_instrument: false, audiosuite: false };

/// Makes the sound ring at a pitch (a note number, 60 = middle C) and its harmonics:
/// frequencies near them are caught and held, fading with Decay; Stretch bends the harmonics
/// apart or together like a bell or a stiff string.
pub struct SpectralResonator {
    p: Params,
    sr: f32,
    stft: [Stft; 2],
    res: [Vec<f32>; 2],
    phase: [Vec<f32>; 2],
    weight: Vec<f32>,
    /// The frequency each bin rings at: its harmonic's, or the one it had while it still rings
    /// after a change of Pitch
    hz: Vec<f32>,
    key: (f32, f32, f32, f32),
    dry: [Ring; 2],
}
impl SpectralResonator {
    pub fn new() -> Self {
        Self {
            p: Params::new(&SPR_INFO),
            sr: 48000.0,
            stft: [Stft::new(), Stft::new()],
            res: [vec![0.0; BINS], vec![0.0; BINS]],
            phase: [vec![0.0; BINS], vec![0.0; BINS]],
            weight: vec![0.0; BINS],
            hz: vec![0.0; BINS],
            key: (-1.0, 0.0, 0.0, 0.0),
            dry: dry_line(),
        }
    }
    fn weights(&mut self) {
        let k = (self.p.g(0), self.p.g(1), self.p.g(3), self.p.g(4));
        if k == self.key {
            return;
        }
        self.key = k;
        let f0 = 440.0 * 2f32.powf((k.0 - 69.0) / 12.0);
        let bin_hz = self.sr / FFT_N as f32;
        self.weight.iter_mut().for_each(|w| *w = 0.0);
        for h in 1..=(k.1 as usize).max(1) {
            let f = f0 * h as f32 * (1.0 + k.2 / 100.0 * 0.02 * (h as f32 - 1.0));
            if f >= self.sr * 0.48 || f <= 0.0 {
                break;
            }
            let amp = (h as f32).powf(-(1.0 - k.3 / 100.0) * 1.2);
            let cb = f / bin_hz;
            let lo = (cb - 2.0).floor().max(0.0) as usize;
            let mid = (cb.round() as usize).min(BINS - 1);
            for b in lo..((cb + 3.0) as usize).min(BINS) {
                let dist = (b as f32 - cb).abs();
                let w = amp * (-dist * dist * 1.5).exp();
                if w > self.weight[b] {
                    self.weight[b] = w;
                    self.hz[b] = f;
                    // (the bins of one harmonic move together: one tone, not a beating few)
                    for ph in &mut self.phase {
                        ph[b] = ph[mid];
                    }
                }
            }
        }
    }
}
impl Plugin for SpectralResonator {
    basics!(SPR_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.key = (-1.0, 0.0, 0.0, 0.0);
        self.reset();
    }
    fn reset(&mut self) {
        self.stft.iter_mut().for_each(Stft::zero);
        self.res.iter_mut().for_each(|a| a.iter_mut().for_each(|v| *v = 0.0));
        self.dry.iter_mut().for_each(Ring::clear);
    }
    fn latency(&self) -> usize {
        FFT_N
    }
    fn tail_samples(&self) -> usize {
        (self.sr * 10.0) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        self.weights();
        let decay = (-(HOP as f32) / (self.p.g(2) * 0.001 * self.sr / 6.9)).exp();
        let mix = self.p.g(5) / 100.0;
        let turn = TAU * HOP as f32 / self.sr;
        let Self { stft, res, phase, weight, hz, dry, .. } = self;
        for c in 0..nc {
            for i in 0..n {
                let x = io[c][i];
                dry[c].push(x);
                let d = dry[c].read(FFT_N as f32 + 1.0);
                let (rs, ph) = (&mut res[c], &mut phase[c]);
                let mut f = |s: &mut [Complex32]| {
                    for b in 0..BINS {
                        let caught = s[b].norm() * weight[b];
                        rs[b] = (rs[b] * decay).max(caught);
                        // (at the harmonic's own frequency: at the bin's, a step of 47 Hz, low
                        // notes rang up to a semitone and more off - #1107. Every other bin half a
                        // turn on, so a tone's bins add up in the middle of the window)
                        ph[b] = (ph[b] + hz[b] * turn) % TAU;
                        s[b] = Complex32::from_polar(rs[b], ph[b] + if b % 2 == 1 { PI } else { 0.0 });
                    }
                };
                let y = stft[c].tick(x, &mut f);
                io[c][i] = blend(d, y.clamp(-2.0, 2.0), mix);
            }
        }
    }
}

// ================================================================== Band Shaper

static BS_PARAMS: [ParamInfo; 10] = [
    log("low_x", "Low Crossover", 60.0, 1000.0, 200.0, Unit::Hz),
    log("high_x", "High Crossover", 1000.0, 12000.0, 3000.0, Unit::Hz),
    lin("low_attack", "Low Attack", -100.0, 100.0, 0.0, Unit::Percent),
    lin("low_sustain", "Low Sustain", -100.0, 100.0, 0.0, Unit::Percent),
    lin("mid_attack", "Mid Attack", -100.0, 100.0, 0.0, Unit::Percent),
    lin("mid_sustain", "Mid Sustain", -100.0, 100.0, 0.0, Unit::Percent),
    lin("high_attack", "High Attack", -100.0, 100.0, 0.0, Unit::Percent),
    lin("high_sustain", "High Sustain", -100.0, 100.0, 0.0, Unit::Percent),
    lin("output", "Output", -24.0, 12.0, 0.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static BS_INFO: PluginInfo = PluginInfo { id: "band_shaper", name: "Band Shaper", short_name: "Shaper", category: Category::Dynamics, params: &BS_PARAMS, is_instrument: false, audiosuite: true };

/// Reshapes the envelope of three frequency bands: Attack makes each band's hits punchier or
/// softer, Sustain brings up or pushes down what rings after them.
pub struct BandShaper {
    p: Params,
    sr: f32,
    bands: ThreeBand,
    fast: [[f32; 3]; 2],
    slow: [[f32; 3]; 2],
}
impl BandShaper {
    pub fn new() -> Self {
        Self { p: Params::new(&BS_INFO), sr: 48000.0, bands: ThreeBand::new(), fast: [[0.0; 3]; 2], slow: [[0.0; 3]; 2] }
    }
}
impl Plugin for BandShaper {
    basics!(BS_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.reset();
    }
    fn reset(&mut self) {
        self.fast = [[0.0; 3]; 2];
        self.slow = [[0.0; 3]; 2];
        self.bands.reset();
    }
    /// Its slow follower's fall, as the Transient Shaper's (#1604).
    fn tail_samples(&self) -> usize {
        2 * fallen(SLOW_RELEASE_MS, self.sr)
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        self.bands.set(self.p.g(0), self.p.g(1), self.sr);
        let amt: [(f32, f32); 3] = std::array::from_fn(|b| (self.p.g(2 + b * 2) / 100.0, self.p.g(3 + b * 2) / 100.0));
        let out = db_to_gain(self.p.g(8));
        let mix = self.p.g(9) / 100.0;
        let (fa, fr) = (coef(1.0, self.sr), coef(30.0, self.sr));
        let (sa, srl) = (coef(25.0, self.sr), coef(SLOW_RELEASE_MS, self.sr));
        for c in 0..nc {
            for i in 0..n {
                // (a real crossover, as the Three-Band EQ's: the middle was what the other two left
                // of the input, with much of the bass and treble in it - #1104. The dry side is the
                // bands' own sum: the input itself, not turned as they are, would cancel them)
                let bands = self.bands.split(c, io[c][i]);
                let x: f32 = bands.iter().sum();
                let mut y = 0.0;
                for (b, v) in bands.iter().enumerate() {
                    let a = v.abs();
                    let f = &mut self.fast[c][b];
                    *f = a + (*f - a) * if a > *f { fa } else { fr };
                    let s = &mut self.slow[c][b];
                    *s = a + (*s - a) * if a > *s { sa } else { srl };
                    let (ff, ss) = (self.fast[c][b].max(1e-6), self.slow[c][b].max(1e-6));
                    // above the slow envelope is the hit, below it the ring
                    let diff_db = 20.0 * (ff / ss).log10();
                    let g_db = (amt[b].0 * diff_db.max(0.0) * 1.5 - amt[b].1 * diff_db.min(0.0) * 1.5).clamp(-24.0, 24.0);
                    y += v * db_to_gain(g_db);
                }
                io[c][i] = blend(x, y * out, mix);
            }
        }
    }
}

// ================================================================== Saturating Limiter

static SL_PARAMS: [ParamInfo; 6] = [
    lin("gain", "Gain", 0.0, 24.0, 0.0, Unit::Db),
    lin("ceiling", "Ceiling", -12.0, 0.0, -0.3, Unit::Db),
    lin("saturation", "Saturation", 0.0, 100.0, 30.0, Unit::Percent),
    lin("color", "Color", -100.0, 100.0, 0.0, Unit::Percent),
    log("release", "Release", 5.0, 500.0, 60.0, Unit::Ms),
    toggle("lookahead", "Lookahead", true),
];
pub static SL_INFO: PluginInfo = PluginInfo { id: "color_limiter", name: "Saturating Limiter", short_name: "Sat Lim", category: Category::Dynamics, params: &SL_PARAMS, is_instrument: false, audiosuite: true };

/// A loudness limiter with character: Saturation rounds off peaks before they are caught,
/// Color tilts the tone darker or brighter as it pushes.
pub struct SatLimiter {
    p: Params,
    sr: f32,
    la: [Ring; 2],
    env: f32,
    /// The lowest gain wanted by any sample still in the lookahead, so every peak seen early is
    /// still held down when it comes out (#128) - a smaller peak behind a bigger one too, which
    /// a single hold forgot and the release clipped (#832): a running minimum over the window,
    /// `(gain, sample number)` from oldest to newest in a fixed ring (`win_at`, `win_len`).
    win: Vec<(f32, u64)>,
    win_at: usize,
    win_len: usize,
    /// the sample number, for what has left the window
    t: u64,
    /// The gain of each of the last `ramp_len` samples, and their sum: Lookahead plays their
    /// mean, which is down where a peak needs it just as the peak comes out (`ramped`).
    ramp: Vec<f32>,
    ramp_at: usize,
    ramp_len: usize,
    ramp_sum: f64,
    gr: f32,
    tilt: [[Biquad; 2]; 2],
    key: f32,
}
impl SatLimiter {
    pub fn new() -> Self {
        let b = || bq(FilterType::LowShelf, 300.0, 0.7, 48000.0);
        Self { p: Params::new(&SL_INFO), sr: 48000.0, la: [Ring::new(8), Ring::new(8)], env: 1.0, win: vec![(1.0, 0); 8], win_at: 0, win_len: 0, t: 0, ramp: vec![1.0; 8], ramp_at: 0, ramp_len: 0, ramp_sum: 0.0, gr: 0.0, tilt: [[b(), b()], [b(), b()]], key: -999.0 }
    }
    /// The gain sample `t` wants (`want`) taken into the window of the last `la + 1` samples;
    /// gives the lowest wanted in it. (A gain no lower than a newer one can't be the lowest
    /// again, so it goes: the ring holds at most `la + 1`, fewer than its room.)
    fn window_min(&mut self, want: f32, la: u64) -> f32 {
        let cap = self.win.len();
        while self.win_len > 0 && self.win[(self.win_at + self.win_len - 1) % cap].0 >= want {
            self.win_len -= 1;
        }
        if self.win_len == cap {
            // (never with the room `prepare` gives; the oldest makes way rather than the ring grow)
            self.win_at = (self.win_at + 1) % cap;
            self.win_len -= 1;
        }
        self.win[(self.win_at + self.win_len) % cap] = (want, self.t);
        self.win_len += 1;
        while self.win[self.win_at].1 + la < self.t {
            self.win_at = (self.win_at + 1) % cap;
            self.win_len -= 1;
        }
        self.t += 1;
        self.win[self.win_at].0
    }
    /// The gain to play: the mean of `env` over the last `la + 1` samples. The gain dropped in one
    /// step as a peak entered the lookahead, a click 3 ms ahead of every loud hit (#1539); as every
    /// one of those samples knows the peak by the time it comes out, their mean is low enough then.
    fn ramped(&mut self, la: usize) -> f32 {
        let len = (la + 1).min(self.ramp.len());
        if len != self.ramp_len {
            (self.ramp_len, self.ramp_at) = (len, 0);
            self.ramp[..len].fill(self.env);
            self.ramp_sum = self.env as f64 * len as f64;
        }
        self.ramp_sum += self.env as f64 - self.ramp[self.ramp_at] as f64;
        self.ramp[self.ramp_at] = self.env;
        self.ramp_at = (self.ramp_at + 1) % len;
        if self.ramp_at == 0 {
            // (added up afresh each time round: no rounding piles up)
            self.ramp_sum = self.ramp[..len].iter().map(|g| *g as f64).sum();
        }
        (self.ramp_sum / len as f64) as f32
    }
    /// The Lookahead's delay in whole samples (3 ms rounded), so the latency reported for
    /// compensation is the delay it adds.
    fn lookahead(&self) -> usize {
        (self.sr * 0.003).round() as usize
    }
}
impl Plugin for SatLimiter {
    basics!(SL_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        let n = (sr * 0.004) as usize + 8;
        self.la = [Ring::new(n), Ring::new(n)];
        self.win = vec![(1.0, 0); n];
        (self.win_at, self.win_len) = (0, 0);
        self.ramp = vec![1.0; n];
        self.ramp_len = 0;
        self.key = -999.0;
    }
    fn reset(&mut self) {
        self.la.iter_mut().for_each(Ring::clear);
        self.tilt.iter_mut().flatten().for_each(|f| f.reset());
        self.env = 1.0;
        (self.win_at, self.win_len) = (0, 0);
        self.ramp_len = 0;
    }
    fn latency(&self) -> usize {
        if self.p.g(5) >= 0.5 { self.lookahead() } else { 0 }
    }
    fn gain_reduction_db(&self) -> f32 {
        self.gr
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let color = self.p.g(3);
        if color != self.key {
            self.key = color;
            for c in 0..2 {
                self.tilt[c][0].set(FilterType::LowShelf, 250.0, 0.7, -color * 0.04, self.sr);
                self.tilt[c][1].set(FilterType::HighShelf, 4000.0, 0.7, color * 0.04, self.sr);
            }
        }
        let g = db_to_gain(self.p.g(0));
        let ceil = db_to_gain(self.p.g(1));
        let sat = self.p.g(2) / 100.0;
        let rel = coef(self.p.g(4), self.sr);
        // (whole samples, the very delay latency() reports)
        let la = if self.p.g(5) >= 0.5 { self.lookahead() as f32 } else { 0.0 };
        let knee = 1.0 + sat * 2.0;
        let mut max_gr = 0.0f32;
        for i in 0..n {
            let mut x = [0.0f32; 2];
            let mut peak = 0.0f32;
            for c in 0..nc {
                let mut v = io[c][i] * g;
                let lowshelved = self.tilt[c][0].process_sample(v);
                v = self.tilt[c][1].process_sample(lowshelved);
                // saturation: a soft knee that rounds peaks before the limiter
                let s = (v / ceil * knee).tanh() * ceil / knee.tanh();
                v = blend(v, s, sat);
                peak = peak.max(v.abs());
                self.la[c].push(v);
                x[c] = if la > 0.0 { self.la[c].read(la + 1.0) } else { v };
            }
            let want = if peak > ceil { ceil / peak } else { 1.0 };
            // instant attack, held while any peak needing it is in the lookahead, then a smooth
            // release (Lookahead off: a window of this sample alone)
            let target = self.window_min(want, la as u64);
            if target <= self.env {
                self.env = target;
            } else {
                self.env = target + (self.env - target) * rel;
            }
            let gain = self.ramped(la as usize);
            max_gr = max_gr.max(-20.0 * gain.max(1e-6).log10());
            for c in 0..nc {
                io[c][i] = (x[c] * gain).clamp(-ceil, ceil);
            }
        }
        self.gr = max_gr;
    }
}

// ================================================================== Pitch Correct

const PC_KEYS: &[&str] = &["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const PC_SCALES: &[&str] = &["Chromatic", "Major", "Minor", "Major Pentatonic", "Minor Pentatonic", "Blues"];
const PC_STEPS: [&[u8]; 6] = [&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], &[0, 2, 4, 5, 7, 9, 11], &[0, 2, 3, 5, 7, 8, 10], &[0, 2, 4, 7, 9], &[0, 3, 5, 7, 10], &[0, 3, 5, 6, 7, 10]];
static PC_PARAMS: [ParamInfo; 6] = [
    choice("key", "Key", PC_KEYS, 0),
    choice("scale", "Scale", PC_SCALES, 1),
    log("speed", "Retune Speed", 1.0, 400.0, 40.0, Unit::Ms),
    lin("amount", "Amount", 0.0, 100.0, 100.0, Unit::Percent),
    lin("shift", "Shift", -12.0, 12.0, 0.0, Unit::Semitones),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static PC_INFO: PluginInfo = PluginInfo { id: "pitch_correct", name: "Pitch Correct", short_name: "Correct", category: Category::PitchShift, params: &PC_PARAMS, is_instrument: false, audiosuite: false };

/// The window its two read heads sweep, in samples at 48 kHz and below; as long in time at the
/// rates above (`PitchCorrect::win`).
const PC_WIN: f32 = 1400.0;

/// Finds the pitch of a voice or a solo instrument and pulls it to the nearest note of the
/// chosen key and scale: quickly for a hard, robotic effect, slowly for a gentle one.
pub struct PitchCorrect {
    p: Params,
    sr: f32,
    ana: Vec<f32>,
    ana_w: usize,
    since: usize,
    work: Vec<f32>,
    /// `detect_pitch`'s working space, sized in `prepare`.
    scratch: Vec<f32>,
    ratio: f32,
    target: f32,
    lines: [Ring; 2],
    head: f32,
    /// The input, delayed by `latency()` to meet the wet sound (#127).
    dry: [Ring; 2],
    /// How far the sound has gone over to one still read head (0: the two moving heads, 1: one
    /// head at the latency), while no correction is being made (#136).
    still: f32,
}
impl PitchCorrect {
    pub fn new() -> Self {
        Self { p: Params::new(&PC_INFO), sr: 48000.0, ana: vec![0.0; 2048], ana_w: 0, since: 0, work: vec![0.0; 1024], scratch: vec![], ratio: 1.0, target: 1.0, lines: [Ring::new(8), Ring::new(8)], head: 0.5, dry: [Ring::new(8), Ring::new(8)], still: 1.0 }
    }
    /// The window in samples: 29 ms at 48 kHz, and at a higher rate as long. (Shorter there than a
    /// low voice's period, its two heads cancelled each other at every crossfade - #1447.)
    fn win(&self) -> f32 {
        PC_WIN * (self.sr / 48_000.0).max(1.0)
    }
    /// The analysis's step down in rate: to about 24 kHz, so a low voice's period fits the
    /// window at any rate (at 96 kHz halving left too short a window and nothing was found - #46).
    fn decimation(sr: f32) -> usize {
        ((sr / 24_000.0).round() as usize).max(1)
    }
    fn analyse(&mut self) {
        // the latest input at about 24 kHz (cheaper, and plenty for voices): 1024 samples
        let n = self.ana.len();
        let dec = Self::decimation(self.sr);
        for k in 0..self.work.len() {
            let mut s = 0.0;
            for j in 0..dec {
                s += self.ana[(self.ana_w + k * dec + j) % n];
            }
            self.work[k] = s / dec as f32;
        }
        let Some((f, clarity)) = detect_pitch_with(&self.work, self.sr / dec as f32, &mut self.scratch) else {
            self.target = 1.0;
            return;
        };
        if clarity < 0.75 {
            self.target = 1.0;
            return;
        }
        let midi = 69.0 + 12.0 * (f / 440.0).log2();
        let key = self.p.g(0) as i32;
        let steps = PC_STEPS[(self.p.g(1) as usize).min(5)];
        let mut best = midi.round();
        let mut bd = f32::MAX;
        for oct in -1..=1 {
            for s in steps {
                let base = ((midi / 12.0).floor() as i32 + oct) * 12 + key + *s as i32;
                let d = (base as f32 - midi).abs();
                if d < bd {
                    bd = d;
                    best = base as f32;
                }
            }
        }
        let amount = self.p.g(3) / 100.0;
        self.target = 2f32.powf(((best - midi) * amount) / 12.0);
    }
}
impl Plugin for PitchCorrect {
    basics!(PC_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        let dec = Self::decimation(sr);
        self.ana = vec![0.0; 1024 * dec];
        self.ana_w = 0;
        self.scratch = Vec::with_capacity(2 * ((sr / dec as f32 / 60.0) as usize + 1));
        let n = (self.win() * 2.0) as usize + 8;
        self.lines = [Ring::new(n), Ring::new(n)];
        self.dry = [Ring::new(n), Ring::new(n)];
        self.reset();
    }
    fn reset(&mut self) {
        self.ana.iter_mut().for_each(|v| *v = 0.0);
        self.lines.iter_mut().chain(self.dry.iter_mut()).for_each(Ring::clear);
        self.ratio = 1.0;
        self.target = 1.0;
        self.head = 0.5;
        self.still = 1.0;
    }
    fn latency(&self) -> usize {
        (self.win() * 0.5) as usize
    }
    /// Its read heads reach the whole window back, past the latency (#1368).
    fn tail_samples(&self) -> usize {
        self.win() as usize + 2
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        if nc == 0 {
            return;
        }
        let glide = coef(self.p.g(2), self.sr);
        let settle = 1.0 / (0.02 * self.sr);
        let shift = 2f32.powf(self.p.g(4) / 12.0);
        let mix = self.p.g(5) / 100.0;
        let len = self.ana.len();
        let win = self.win();
        for i in 0..n {
            let m = if nc > 1 { (io[0][i] + io[1][i]) * 0.5 } else { io[0][i] };
            self.ana[self.ana_w] = m;
            self.ana_w = (self.ana_w + 1) % len;
            self.since += 1;
            // (half the analysed stretch, as at 48 kHz)
            if self.since >= len / 2 {
                self.since = 0;
                self.analyse();
            }
            self.ratio = self.target + (self.ratio - self.target) * glide;
            let r = self.ratio * shift;
            // with nothing to correct, over to one head at the latency, fading in about 20 ms;
            // the two heads left wherever they stopped, half a window apart, comb-filtered the
            // voice (#136). They start again from there - head 0.5 is that one head alone.
            let at_rest = (r - 1.0).abs() < 5e-4;
            if at_rest {
                self.still = (self.still + settle).min(1.0);
                if self.still >= 1.0 {
                    self.head = 0.5;
                }
            } else {
                self.still = (self.still - settle).max(0.0);
            }
            // two read heads sweeping through a short window, crossfaded (a classic
            // delay-line pitch shifter)
            if !(at_rest && self.still >= 1.0) {
                self.head = (self.head + (1.0 - r) / win).rem_euclid(1.0);
            }
            let h2 = crate::inst::fr(self.head + 0.5);
            let w1 = 1.0 - (self.head * 2.0 - 1.0).abs();
            let w2 = 1.0 - (h2 * 2.0 - 1.0).abs();
            for c in 0..nc {
                let x = io[c][i];
                self.lines[c].push(x);
                let moving = self.lines[c].read(1.0 + self.head * win) * w1 + self.lines[c].read(1.0 + h2 * win) * w2;
                let one = self.lines[c].read(1.0 + 0.5 * win);
                let y = moving + (one - moving) * self.still;
                // (the dry sound delayed as the wet is: they met half a window apart - #127)
                self.dry[c].push(x);
                let d = self.dry[c].read(1.0 + 0.5 * win);
                io[c][i] = blend(d, y, mix);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp_common::test_util::{run_at, sine};

    #[test]
    fn the_chorus_has_three_modes_that_all_play() {
        // it is AbleCraft's own now (not the borrowed one), with its modes - and listed once
        let info = crate::fx::info("chorus").expect("chorus");
        assert!(info.params.iter().any(|p| p.id == "mode"));
        let all = crate::fx::effects();
        for e in &all {
            assert_eq!(all.iter().filter(|o| o.id == e.id).count(), 1, "{} is listed once", e.id);
        }
        // the borrowed chorus's first controls keep their places, so old Sets still load
        let ids: Vec<&str> = info.params.iter().take(6).map(|p| p.id).collect();
        assert_eq!(ids, vec!["rate", "depth", "delay", "feedback", "mix", "spread"]);
        for mode in 0..3 {
            let mut c = Chorus::new();
            c.prepare(48000.0, 512, 2);
            c.set_param("mode", mode as f32);
            c.set_param("warmth", 30.0);
            // silence in, silence out
            let mut io = vec![vec![0.0f32; 512]; 2];
            c.process(&mut io, 512);
            assert!(io.iter().flatten().all(|v| v.abs() < 1e-9), "mode {mode} is quiet on silence");
            // a tone in: sound out, finite, and the sides differ (it is a stereo effect)
            let mut peak = 0.0f32;
            let mut diff = 0.0f32;
            for b in 0..40 {
                let mut io: Vec<Vec<f32>> = (0..2).map(|_| (0..512).map(|i| ((b * 512 + i) as f32 * 0.03).sin() * 0.5).collect()).collect();
                c.process(&mut io, 512);
                assert!(io.iter().flatten().all(|v| v.is_finite()));
                peak = peak.max(io[0].iter().fold(0.0f32, |m, v| m.max(v.abs())));
                diff = diff.max(io[0].iter().zip(io[1].iter()).fold(0.0f32, |m, (a, b)| m.max((a - b).abs())));
            }
            assert!(peak > 0.1, "mode {mode} plays");
            if mode < 2 {
                assert!(diff > 0.01, "mode {mode} is wide");
            }
        }
    }

    /// The Ensemble's three voices go round at most as loud as they came in: a short tone dies away
    /// at the most Feedback, inverted or not, at any Amount, in every mode (#1246).
    #[test]
    fn the_chorus_dies_away_at_full_feedback() {
        for (mode, invert, amount) in [(1, 0.0, 0.0), (1, 0.0, 75.0), (1, 1.0, 0.0), (0, 0.0, 75.0), (2, 0.0, 75.0)] {
            let mut c = crate::fx::create("chorus").expect("chorus");
            c.prepare(48_000.0, 512, 2);
            for (k, v) in [("mode", mode as f32), ("invert", invert), ("depth", amount), ("feedback", 95.0), ("mix", 100.0), ("warmth", 0.0), ("hp_on", 0.0), ("rate", 0.01)] {
                c.set_param(k, v);
            }
            let mut peak = |from: usize, blocks: usize| {
                let mut most = 0.0f32;
                for b in from..from + blocks {
                    let mut io: Vec<Vec<f32>> = (0..2).map(|_| (0..512).map(|i| if b < 10 { ((b * 512 + i) as f32 * 110.0 / 48_000.0 * std::f32::consts::TAU).sin() * 0.5 } else { 0.0 }).collect()).collect();
                    c.process(&mut io, 512);
                    most = most.max(crate::dsp_common::test_util::largest(io.iter().flatten()));
                }
                most
            };
            // (6 s of silence after 0.1 s of sound)
            let (first, _, late) = (peak(0, 60), peak(60, 440), peak(500, 60));
            assert!(first < 8.0 && late < 0.2 * first, "mode {mode}, invert {invert}, amount {amount}: {first} at first, {late} after 5 s");
        }
    }

    #[test]
    fn the_midi_monitor_and_modulators_are_offered() {
        assert!(crate::fx::create("midi_monitor").is_some());
        assert!(crate::fx::midi_effects().iter().any(|i| i.id == "midi_monitor"));
        assert!(crate::fx::is_midi_fx("midi_monitor"));
        for m in ["mod_lfo", "mod_env"] {
            assert!(crate::fx::modulators().iter().any(|i| i.id == m));
            assert!(!crate::fx::effects().iter().any(|i| i.id == m), "{m} is not an audio effect");
        }
        assert!(crate::fx::effects().iter().any(|i| i.id == "mod_delay") || !crate::fx::is_modulator("mod_delay"));
    }

    #[test]
    fn the_new_devices_are_offered_and_can_be_made() {
        for id in ["resonant_body", "tuner", "looper", "vocoder", "multi_drive", "dual_reverb", "spectral_time", "spectral_blur", "spectral_resonator", "band_shaper", "color_limiter", "pitch_correct"] {
            assert!(crate::fx::create(id).is_some(), "{id} can be made");
            assert!(crate::fx::effects().iter().any(|i| i.id == id), "{id} is in the Audio Effects list");
        }
        for (name, kind, _) in crate::model::EFFECT_PRESETS {
            assert!(crate::fx::info(kind).is_some(), "preset {name} points at {kind}");
        }
    }

    #[test]
    fn the_pitch_finder_hears_the_right_note() {
        for f in [82.4f32, 220.0, 440.0, 987.8] {
            let x = sine(f, 48000.0, 4096);
            let (got, clarity) = detect_pitch(&x, 48000.0).expect("a pitch");
            assert!((got / f - 1.0).abs() < 0.01, "{f} Hz read as {got}");
            assert!(clarity > 0.8);
        }
        assert!(detect_pitch(&vec![0.0; 4096], 48000.0).is_none());
    }

    #[test]
    fn every_new_effect_stays_finite_and_bounded() {
        let mut fx: Vec<Box<dyn Plugin>> = vec![
            Box::new(ResonantBody::new()),
            Box::new(Tuner::new()),
            Box::new(Looper::new()),
            Box::new(Vocoder::new()),
            Box::new(MultiDrive::new()),
            Box::new(DualReverb::new()),
            Box::new(SpectralTime::new()),
            Box::new(SpectralBlur::new()),
            Box::new(SpectralResonator::new()),
            Box::new(BandShaper::new()),
            Box::new(SatLimiter::new()),
            Box::new(PitchCorrect::new()),
        ];
        let mut rng = Rng(7);
        let noise: Vec<f32> = (0..48000).map(|i| rng.bi() * 0.5 + (i as f32 * 0.03).sin() * 0.3).collect();
        for p in fx.iter_mut() {
            let name = p.info().name;
            let out = run_at(p.as_mut(), 48000.0, &noise);
            assert!(out.iter().all(|v| v.is_finite()), "{name} made NaN");
            let peak = crate::dsp_common::test_util::largest(&out);
            assert!(peak < 8.0, "{name} peaked at {peak}");
            assert!(peak > 0.001, "{name} is silent");
        }
    }

    #[test]
    fn the_looper_plays_back_what_it_recorded() {
        let mut l = Looper::new();
        l.prepare(48000.0, 512, 2);
        l.set_param("monitor", 0.0);
        l.set_param("state", 1.0);
        let tone = sine(300.0, 48000.0, 4800);
        for ch in tone.chunks(480) {
            let mut io = vec![ch.to_vec(), ch.to_vec()];
            l.process(&mut io, ch.len());
        }
        assert!((l.loop_seconds() - 0.1).abs() < 0.002);
        l.set_param("state", 2.0);
        let mut io = vec![vec![0.0; 4800], vec![0.0; 4800]];
        l.process(&mut io, 4800);
        let err: f32 = crate::engine::worst_difference(&io[0], &tone);
        assert!(err < 1e-4, "the loop comes back as recorded ({err})");
        l.set_param("state", 0.0);
        let mut io = vec![vec![0.0; 480], vec![0.0; 480]];
        l.process(&mut io, 480);
        assert!(io[0].iter().all(|v| *v == 0.0), "stopped means silent");
    }

    #[test]
    fn the_spectral_engine_gives_back_what_goes_in() {
        let mut s = Stft::new();
        let x = sine(1000.0, 48000.0, 8192);
        let mut out = vec![];
        for v in &x {
            out.push(s.tick(*v, &mut |_| {}));
        }
        // after the latency the signal comes back unchanged
        let err = crate::dsp_common::test_util::largest((3072..8192).map(|i| out[i] - x[i - FFT_N]));
        assert!(err < 1e-3, "resynthesis error {err}");
    }

    #[test]
    fn pitch_correct_pulls_a_flat_note_into_tune() {
        let mut p = PitchCorrect::new();
        p.prepare(48000.0, 512, 2);
        p.set_param("speed", 1.0);
        p.set_param("scale", 0.0);
        // 432 Hz is a little flat of A (440)
        let x = sine(432.0, 48000.0, 48000);
        let mut out = vec![];
        for ch in x.chunks(512) {
            let mut io = vec![ch.to_vec(), ch.to_vec()];
            p.process(&mut io, ch.len());
            out.extend_from_slice(&io[0]);
        }
        let (f, _) = detect_pitch(&out[40000..44096], 48000.0).expect("a pitch");
        assert!((f - 440.0).abs() < 4.0, "corrected to {f} Hz");
    }
}

#[cfg(test)]
mod reverb_freeze_tests {
    use super::*;

    #[test]
    fn frozen_reverb_holds_its_tail() {
        let mut r = DualReverb::new();
        r.prepare(48_000.0, 512, 2);
        r.set_param("mix", 100.0);
        r.set_param("decay", 0.5);
        let block = |r: &mut DualReverb, x: f32| {
            let mut io = vec![vec![x; 512]; 2];
            r.process(&mut io, 512);
            io[0].iter().map(|v| v * v).sum::<f32>()
        };
        for _ in 0..20 {
            block(&mut r, 0.3);
        }
        r.set_param("freeze", 1.0);
        let start = block(&mut r, 0.0);
        for _ in 0..180 {
            block(&mut r, 0.0);
        }
        // two seconds later (a 0.5 s decay would be long gone) it is still there
        let later = block(&mut r, 0.0);
        assert!(later > start * 0.3, "{start} -> {later}");
        r.set_param("freeze", 0.0);
        for _ in 0..200 {
            block(&mut r, 0.0);
        }
        assert!(block(&mut r, 0.0) < start * 0.01);
    }
}

/// Fix group 5: these devices ask for no memory on the audio thread (#48, #51, #235, #245, #392).
#[cfg(test)]
mod audio_thread_alloc_tests {
    use soundcraft_dsp::Plugin;

    fn make(id: &str) -> Box<dyn Plugin> {
        let mut p = crate::fx::create(id).expect(id);
        p.prepare(48_000.0, 512, 2);
        p
    }

    /// Allocations and frees while `f` runs on the device.
    fn allocs(p: &mut Box<dyn Plugin>, f: impl FnOnce(&mut Box<dyn Plugin>)) -> (usize, usize) {
        let (a, fr, ()) = crate::alloc_count::count(|| f(p));
        (a, fr)
    }

    fn tone() -> Vec<Vec<f32>> {
        let s: Vec<f32> = (0..512).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        vec![s.clone(), s]
    }

    #[test]
    fn effects_play_without_asking_for_memory() {
        // Resonators (its delay lengths), Three-Band Dynamics (its band split)
        for id in ["resonators", "multiband_dyn"] {
            let mut p = make(id);
            let mut io = tone();
            p.process(&mut io, 512);
            assert_eq!(allocs(&mut p, |p| p.process(&mut io, 512)), (0, 0), "{id}");
        }
        // the Vocoder with its bands moving, as under automation
        let mut p = make("vocoder");
        let mut io = tone();
        p.process(&mut io, 512);
        for k in 0..4 {
            let got = allocs(&mut p, |p| {
                p.set_param("low", 100.0 + k as f32 * 50.0);
                p.set_param("formant", k as f32);
                p.process(&mut io, 512);
            });
            assert_eq!(got, (0, 0), "vocoder, bands moved {k}");
        }
        // Pitch Correct, through several analyses
        let mut p = make("pitch_correct");
        let mut io = tone();
        p.process(&mut io, 512);
        assert_eq!(allocs(&mut p, |p| (0..8).for_each(|_| p.process(&mut io, 512))), (0, 0), "pitch_correct");
        // the Auto Filter given a sidechain key for the first time while playing
        let mut p = make("auto_filter");
        let mut io = tone();
        p.process(&mut io, 512);
        let key = tone();
        assert_eq!(allocs(&mut p, |p| { p.sidechain(&key, 512); p.process(&mut io, 512); }), (0, 0), "auto_filter key");
    }

    /// The Auto Filter's envelope still follows the sidechain key copied in place (#392).
    #[test]
    fn the_auto_filter_hears_its_key() {
        let out = |level: f32| {
            let mut p = make("auto_filter");
            p.set_param("freq", 200.0);
            p.set_param("env", 100.0);
            let key = vec![vec![level; 512]; 2];
            let mut io = tone();
            for _ in 0..4 {
                io = tone();
                p.sidechain(&key, 512);
                p.process(&mut io, 512);
            }
            io[0].iter().map(|v| v * v).sum::<f32>()
        };
        let (quiet, loud) = (out(0.0), out(0.9));
        assert!(loud > quiet * 1.5, "a loud key opens the filter: {quiet} -> {loud}");
    }

    /// A drum kit macro moved, with pads mapped to it (#51).
    #[test]
    fn a_kit_macro_moves_without_asking_for_memory() {
        let mut p = make("drum_kit");
        p.set_param("map_clear", 0.0);
        for pad in 36..52 {
            p.set_param("map_mac", 0.0);
            p.set_param("map_pad", pad as f32);
            p.set_param("map_ctl", 2.0);
            p.set_param("map_push", 0.0);
        }
        for v in [10.0, 64.0, 127.0] {
            assert_eq!(allocs(&mut p, |p| { p.set_param("macro1", v); }), (0, 0), "macro1 at {v}");
        }
    }

    /// The samplers given a dense block of notes, and the pedal held over them (#235).
    #[test]
    fn samplers_queue_notes_without_asking_for_memory() {
        for id in ["multi_sampler", "drum_sampler"] {
            let mut p = make(id);
            let mut io = vec![vec![0.0f32; 512]; 2];
            p.process(&mut io, 512);
            for round in 0..2 {
                let got = allocs(&mut p, |p| {
                    // a chord let go under the pedal, the pedal up at the block's end
                    p.midi(0, [0xB0, 64, 127]);
                    for k in 0..120usize {
                        p.note_on(k * 4, k as u8, 100);
                        p.note_off(k * 4 + 1, k as u8);
                    }
                    p.midi(511, [0xB0, 64, 0]);
                    p.process(&mut io, 512);
                    // more notes in one block than there is room for
                    for k in 0..400usize {
                        p.note_on(k % 512, (k % 128) as u8, 100);
                        p.note_off(k % 512 + 1, (k % 128) as u8);
                    }
                    p.process(&mut io, 512);
                });
                assert_eq!(got, (0, 0), "{id}, round {round}");
            }
        }
    }
}

/// Fix group 7: Pitch Correct at any rate, in time with its dry sound and with no comb once a
/// correction ends (#46, #127, #136); the spectral effects' dry sound in time (#246).
#[cfg(test)]
mod timing_tests {
    use super::*;
    use crate::dsp_common::test_util::{run_at, sine};

    fn noise(n: usize) -> Vec<f32> {
        let mut r = Rng(0x1357_9bdf);
        (0..n).map(|_| r.bi() * 0.5).collect()
    }

    #[test]
    fn pitch_correct_works_at_96_khz() {
        let mut p = PitchCorrect::new();
        p.set_param("speed", 1.0);
        p.set_param("scale", 0.0);
        let out = run_at(&mut p, 96_000.0, &sine(432.0, 96_000.0, 96_000));
        let (f, _) = detect_pitch(&out[80_000..88_192], 96_000.0).expect("a pitch");
        assert!((f - 440.0).abs() < 4.0, "corrected to {f} Hz");
    }

    /// At half Dry/Wet with nothing to correct, the dry and wet sound arrive together, at the
    /// latency reported: one click, not two 700 samples apart.
    #[test]
    fn pitch_correct_dry_meets_wet() {
        let mut p = PitchCorrect::new();
        p.set_param("mix", 50.0);
        let mut x = vec![0.0f32; 4096];
        x[100] = 1.0;
        let out = run_at(&mut p, 48_000.0, &x);
        let at = 100 + p.latency();
        assert!((out[at] - 1.0).abs() < 1e-3, "one click at the latency: {}", out[at]);
        let rest = crate::dsp_common::test_util::largest(out.iter().enumerate().filter(|&(i, _)| i != at).map(|(_, v)| v));
        assert!(rest < 1e-3, "nothing else: {rest}");
    }

    /// After a correction, a sound with no pitch to correct comes out as it went in, delayed by
    /// the latency: not mixed with a second copy 700 samples later.
    #[test]
    fn pitch_correct_settles_to_one_head() {
        let mut p = PitchCorrect::new();
        p.set_param("speed", 1.0);
        p.set_param("scale", 0.0);
        let mut x = sine(432.0, 48_000.0, 48_000);
        x.extend(noise(48_000));
        let out = run_at(&mut p, 48_000.0, &x);
        let lat = p.latency();
        let (mut err, mut sig) = (0.0f32, 0.0f32);
        for i in 80_000..96_000 {
            err += (out[i] - x[i - lat]).powi(2);
            sig += x[i - lat].powi(2);
        }
        assert!(err < sig * 1e-4, "the input, delayed: {} of its level off", (err / sig).sqrt());
    }

    /// The spectral effects' dry sound arrives at their latency, not a sample early.
    #[test]
    fn spectral_dry_sound_is_in_time() {
        for id in ["spectral_time", "spectral_blur", "spectral_resonator"] {
            let mut p = crate::fx::create(id).expect(id);
            p.set_param("mix", 0.0);
            let mut x = vec![0.0f32; 4096];
            x[100] = 1.0;
            let out = run_at(p.as_mut(), 48_000.0, &x);
            let at = 100 + p.latency();
            assert!((out[at] - 1.0).abs() < 1e-3 && out[at - 1].abs() < 1e-3, "{id}: {} {}", out[at - 1], out[at]);
        }
    }
}

/// The Saturating Limiter holds a peak it saw ahead down when it comes out: the sample after a
/// 2x peak is limited by the same gain, not clipped as the gain recovered (#128).
#[cfg(test)]
mod lookahead_tests {
    use super::*;

    #[test]
    fn a_peak_seen_ahead_is_held_down() {
        let mut p = SatLimiter::new();
        p.prepare(48_000.0, 512, 2);
        p.set_param("saturation", 0.0);
        p.set_param("release", 5.0);
        p.set_param("ceiling", 0.0);
        let mut x = vec![0.0f32; 512];
        x[100] = 2.0;
        x[101] = 1.9;
        let mut io = vec![x.clone(), x];
        p.process(&mut io, 512);
        let at = 100 + p.latency();
        assert!((io[0][at] - 1.0).abs() < 1e-3, "the peak at the ceiling: {}", io[0][at]);
        // (about 1.9 x 0.5; a recovering gain had it clipped at the ceiling)
        assert!((io[0][at + 1] - 0.95).abs() < 0.01, "the next sample by the same gain: {}", io[0][at + 1]);
    }

    /// A slightly smaller peak 100 samples behind a bigger one, still in the lookahead when the
    /// first has gone: both come out held down, under the ceiling - the hold ended with
    /// the first, the release let the second through at about 1.33 and it was clipped (#832).
    #[test]
    fn a_second_peak_in_the_lookahead_is_held_down_too() {
        let mut p = SatLimiter::new();
        p.prepare(48_000.0, 512, 2);
        p.set_param("saturation", 0.0);
        p.set_param("release", 5.0);
        p.set_param("ceiling", 0.0);
        let mut x = vec![0.0f32; 1024];
        x[100] = 2.0;
        x[200] = 1.98;
        let mut io = vec![x.clone(), x];
        p.process(&mut io, 1024);
        let y = &io[0];
        assert!(y.iter().all(|v| v.abs() <= 1.0 + 1e-6), "under the ceiling");
        let lat = p.latency();
        assert!((y[100 + lat] - 1.0).abs() < 1e-3, "the first at the ceiling: {}", y[100 + lat]);
        // (1.98 by a gain between the first's 0.5 and its own 0.505: under the ceiling, not
        // clipped onto it)
        assert!(y[200 + lat] > 0.98 && y[200 + lat] < 1.0 - 1e-4, "the second by its gain: {}", y[200 + lat]);
    }

    /// At 44.1 kHz 3 ms is 132.3 samples: the delay is a whole 132, the latency reported (#517).
    #[test]
    fn the_delay_is_the_latency_reported_at_44_1() {
        let mut p = SatLimiter::new();
        p.prepare(44_100.0, 512, 2);
        p.set_param("saturation", 0.0);
        p.set_param("ceiling", 0.0);
        let mut x = vec![0.0f32; 512];
        x[50] = 0.5;
        let mut io = vec![x.clone(), x];
        p.process(&mut io, 512);
        let lat = p.latency();
        assert_eq!(lat, 132);
        // (all of the click lands on the one sample: none smeared onto its neighbours)
        assert!((io[0][50 + lat] - 0.5).abs() < 1e-3, "{}", io[0][50 + lat]);
        assert!(io[0][49 + lat].abs() < 1e-4 && io[0][51 + lat].abs() < 1e-4, "{} {}", io[0][49 + lat], io[0][51 + lat]);
    }
}

/// Looper Overdub at Half and Double speed puts the input once into every loop sample: none
/// doubled, none skipped (#247).
#[cfg(test)]
mod looper_overdub_tests {
    use super::*;

    fn overdubbed(speed: f32, rev: bool) -> Vec<f32> {
        let mut p = Looper::new();
        p.prepare(48_000.0, 512, 2);
        p.set_param("feedback", 100.0);
        p.set_param("speed", speed);
        p.set_param("reverse", if rev { 1.0 } else { 0.0 });
        // a silent loop of 1024 samples
        p.set_param("state", 1.0);
        let mut io = vec![vec![0.0f32; 512]; 2];
        p.process(&mut io, 512);
        p.process(&mut io, 512);
        // one pass of overdub with a steady input
        p.set_param("state", 3.0);
        let pass = (1024.0 / [0.5, 1.0, 2.0][speed as usize]) as usize;
        let mut io = vec![vec![0.1f32; pass]; 2];
        p.process(&mut io, pass);
        p.buf[0][..p.len].to_vec()
    }

    #[test]
    fn overdub_writes_each_sample_once() {
        for (speed, name) in [(0.0, "Half"), (1.0, "Normal"), (2.0, "Double")] {
            for rev in [false, true] {
                let b = overdubbed(speed, rev);
                assert_eq!(b.len(), 1024);
                let (lo, hi) = b.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
                assert!((lo - 0.1).abs() < 1e-6 && (hi - 0.1).abs() < 1e-6, "{name} reverse {rev}: {lo}..{hi}");
            }
        }
    }
}

/// Spectral Delay holds 2 s at any rate (#139); Dual Reverb's predelay line holds the longest
/// predelay with the last reflection at full Size (#144).
#[cfg(test)]
mod line_length_tests {
    use super::*;

    #[test]
    fn lines_hold_their_longest_times() {
        for sr in [48_000.0f32, 96_000.0, 192_000.0] {
            let mut s = SpectralTime::new();
            s.prepare(sr, 512, 2);
            assert!((s.frames * HOP) as f32 >= 2.0 * sr, "{sr}: {} frames", s.frames);
            let mut r = DualReverb::new();
            r.prepare(sr, 512, 2);
            assert!(r.pre[0].len() as f32 >= 0.35 * sr, "{sr}: predelay line {}", r.pre[0].len());
        }
    }
}

/// The spectral effects' input window is a ring, unrolled only when a frame is due: between
/// frames a sample in costs under half of moving the whole window once, which the old `tick`
/// did every sample (#253).
#[cfg(test)]
mod stft_cost_tests {
    use super::*;

    #[test]
    // (a timing proof, run by hand with --ignored: on a loaded CI machine it could fail at random - #994)
    #[ignore]
    fn between_frames_a_sample_in_costs_less_than_moving_the_window() {
        let n = HOP * 2000;
        let input: Vec<f32> = (0..n).map(|i| (i as f32 * 0.01).sin()).collect();
        let mut tick_best = f64::MAX;
        let mut move_best = f64::MAX;
        for _ in 0..5 {
            let mut s = Stft::new();
            let mut keep = |b: &mut [Complex32]| {
                std::hint::black_box(b);
            };
            let t = std::time::Instant::now();
            let mut acc = 0.0f32;
            for &x in &input {
                // (no frame falls due: what a sample costs between frames)
                s.count = 0;
                acc += s.tick(std::hint::black_box(x), &mut keep);
            }
            std::hint::black_box(acc);
            tick_best = tick_best.min(t.elapsed().as_secs_f64() / n as f64);
            // the old way: the whole window moved along one place for each sample
            let mut win = vec![0.0f32; FFT_N];
            let t = std::time::Instant::now();
            for &x in &input {
                let w = std::hint::black_box(&mut win);
                w.copy_within(1.., 0);
                w[FFT_N - 1] = x;
            }
            std::hint::black_box(&win);
            move_best = move_best.min(t.elapsed().as_secs_f64() / n as f64);
        }
        assert!(tick_best * 2.0 < move_best, "between frames a sample in took {:.1} ns, moving the window once {:.1} ns", tick_best * 1e9, move_best * 1e9);
    }
}
