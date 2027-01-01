//! More of AbleCraft's own effects (round 147, the person asked for more MIDI and sound
//! effects). Audio: Transient Shaper, Frequency Shifter, Auto Wah, Pump and Stereo Widener;
//! and (round 182) the Surround Panner.
//! MIDI (played by the engine's MIDI effect stage): Strum, Note Repeat, Humanize, Note Chance
//! and Latch. The designs and the sound are AbleCraft's own.

use crate::dsp_common::plugin_basics;
use crate::dsp_common::{coef, fallen, to_db};
use crate::dsp_common::io_size;
use crate::fx::{Params, choice, lin, log, toggle};
use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, Transport, Unit, db_to_gain};

// ---------------------------------------------------------------- Transient Shaper
static TS_PARAMS: [ParamInfo; 4] = [
    lin("attack", "Attack", -100.0, 100.0, 0.0, Unit::Percent),
    lin("sustain", "Sustain", -100.0, 100.0, 0.0, Unit::Percent),
    lin("output", "Output", -24.0, 12.0, 0.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static TS_INFO: PluginInfo = PluginInfo { id: "transient", name: "Transient Shaper", short_name: "Transient", category: Category::Dynamics, params: &TS_PARAMS, is_instrument: false, audiosuite: true };

/// Makes the start of each hit stronger or softer (Attack) and its tail longer or shorter
/// (Sustain), whatever the level: a quick and a slow follower of the sound, and how far apart
/// they are, tell the hit from its tail.
pub struct TransientShaper {
    p: Params,
    sr: f32,
    fast: f32,
    slow: f32,
    /// the gain now and where it is gliding to (worked out every 16 samples)
    g: f32,
    g_to: f32,
    k: usize,
}
/// How long the slow follower takes to fall, here and in the Band Shaper.
pub(crate) const SLOW_RELEASE_MS: f32 = 250.0;

impl TransientShaper {
    pub fn new() -> Self {
        Self { p: Params::new(&TS_INFO), sr: 48000.0, fast: 0.0, slow: 0.0, g: 1.0, g_to: 1.0, k: 0 }
    }
}

/// How often the effects below work out their slower maths (logs, powers, tangents), in samples;
/// in between they glide or hold.
/// (16 normally; the benchmark sets 1 to measure the cost of working them out every sample.)
fn ctrl() -> usize {
    crate::engine::perf::ctrl_rate()
}
impl Plugin for TransientShaper {
    plugin_basics!(TS_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.fast = 0.0;
        self.slow = 0.0;
    }
    /// Its slow follower's fall - to -120 dB, where it meets the quick one: rested before, it took the
    /// sound after a pause for the tail of the one before it (#1604).
    fn tail_samples(&self) -> usize {
        2 * fallen(SLOW_RELEASE_MS, self.sr)
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let (att, sus) = (self.p.g(0) / 100.0, self.p.g(1) / 100.0);
        let out = self.p.g(2);
        let mix = self.p.g(3) / 100.0;
        let (fa, fr) = (coef(0.3, self.sr), coef(30.0, self.sr));
        let (sa, sr_) = (coef(25.0, self.sr), coef(SLOW_RELEASE_MS, self.sr));
        let ctrl = ctrl();
        for i in 0..n {
            let x = (0..nc).map(|c| io[c][i].abs()).fold(0.0f32, f32::max);
            self.fast = if x > self.fast { fa * self.fast + (1.0 - fa) * x } else { fr * self.fast + (1.0 - fr) * x };
            self.slow = if x > self.slow { sa * self.slow + (1.0 - sa) * x } else { sr_ * self.slow + (1.0 - sr_) * x };
            if self.k == 0 {
                let diff = to_db(self.fast) - to_db(self.slow);
                // the hit stands above the body; the tail falls below it
                let g_db = (att * diff.max(0.0) * 1.5 + sus * (-diff).max(0.0) * 1.5).clamp(-24.0, 24.0) + out;
                self.g_to = db_to_gain(g_db);
            }
            self.k = (self.k + 1) % ctrl;
            self.g += (self.g_to - self.g) * (2.0 / ctrl as f32).min(1.0);
            let g = self.g;
            for c in 0..nc {
                let d = io[c][i];
                io[c][i] = d * (1.0 - mix) + d * g * mix;
            }
        }
    }
}

// ---------------------------------------------------------------- Frequency Shifter
static FS_PARAMS: [ParamInfo; 4] = [
    lin("shift", "Shift", -1000.0, 1000.0, 100.0, Unit::Hz),
    lin("fine", "Fine", -10.0, 10.0, 0.0, Unit::Hz),
    toggle("wide", "Wide", false),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static FS_INFO: PluginInfo = PluginInfo { id: "freq_shifter", name: "Frequency Shifter", short_name: "FreqShift", category: Category::Modulation, params: &FS_PARAMS, is_instrument: false, audiosuite: false };

/// The coefficients of two chains of all-pass filters whose outputs stay a quarter-turn apart from
/// 20 Hz to as near the top at the rate `sr` (the elliptic half-band design, as in the published ones),
/// so the sound can be turned like a wheel: every frequency moves by the same number of Hz (not in tune,
/// unlike a pitch shift). Worked out for the rate: fixed ones, made for 44.1 kHz, let a copy of a bass
/// shifted the other way through at a higher one (#1794).
fn quarter_turn(sr: f32) -> [[f64; 6]; 2] {
    use std::f64::consts::PI;
    const N: usize = 12;
    let band = (20.0 / sr.max(8_000.0) as f64).min(0.01);
    let k = ((1.0 - band * 2.0) * PI / 4.0).tan().powi(2);
    let root = (1.0 - k * k).powf(0.25);
    let e = 0.5 * (1.0 - root) / (1.0 + root);
    let e4 = e.powi(4);
    let q = e * (1.0 + e4 * (2.0 + e4 * (15.0 + 150.0 * e4)));
    let order = (2 * N + 1) as f64;
    let mut out = [[0.0; 6]; 2];
    for i in 0..N {
        let c = (i + 1) as f64 * PI / order;
        let sign = |m: i32| if m % 2 == 0 { 1.0 } else { -1.0 };
        let top: f64 = (0..12).map(|m| sign(m) * q.powi(m * (m + 1)) * ((2 * m + 1) as f64 * c).sin()).sum::<f64>() * q.powf(0.25);
        let under: f64 = 0.5 + (1..12).map(|m| sign(m) * q.powi(m * m) * ((2 * m) as f64 * c).cos()).sum::<f64>();
        let w = (top / under).powi(2);
        let x = ((1.0 - w * k) * (1.0 - w / k)).sqrt() / (1.0 + w);
        out[1 - i % 2][i / 2] = (1.0 - x) / (1.0 + x);
    }
    out
}

/// (in f64: at high rates the poles stand so near the edge that an f32 can't tell them apart)
#[derive(Clone, Copy, Default)]
struct Ap2 {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}
impl Ap2 {
    fn run(&mut self, a: f64, x: f64) -> f64 {
        let y = a * (x + self.y2) - self.x2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

#[derive(Clone, Copy)]
pub struct Hilbert {
    k: [[f64; 6]; 2],
    a: [Ap2; 6],
    b: [Ap2; 6],
    a_prev: f64,
}
impl Hilbert {
    pub fn new(sr: f32) -> Self {
        Self { k: quarter_turn(sr), a: Default::default(), b: Default::default(), a_prev: 0.0 }
    }
    /// Silent again, at the same rate.
    fn clear(&mut self) {
        *self = Self { k: self.k, a: Default::default(), b: Default::default(), a_prev: 0.0 };
    }
    /// The sound and its quarter-turned twin.
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let x = x as f64;
        let mut ya = x;
        for (s, k) in self.a.iter_mut().zip(self.k[0]) {
            ya = s.run(k, ya);
        }
        let mut yb = x;
        for (s, k) in self.b.iter_mut().zip(self.k[1]) {
            yb = s.run(k, yb);
        }
        // (the one sample of wait belongs to this chain: on the other one the two stood a quarter-turn
        // apart only in the bass, and a tone at 5 kHz came out shifted both ways, as loud)
        (std::mem::replace(&mut self.a_prev, ya) as f32, yb as f32)
    }
}

pub struct FreqShifter {
    p: Params,
    sr: f32,
    h: [Hilbert; 2],
    phase: f64,
}
impl FreqShifter {
    pub fn new() -> Self {
        Self { p: Params::new(&FS_INFO), sr: 48000.0, h: [Hilbert::new(48_000.0); 2], phase: 0.0 }
    }
}
impl Plugin for FreqShifter {
    plugin_basics!(FS_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.h = [Hilbert::new(sr); 2];
    }
    fn reset(&mut self) {
        self.h.iter_mut().for_each(Hilbert::clear);
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        self.run(io, frames, ctrl() == 1);
    }
}
impl FreqShifter {
    /// The shift; `every_sample` is the benchmark's slower way (sine and cosine each sample).
    fn run(&mut self, io: &mut [Vec<f32>], frames: usize, every_sample: bool) {
        let (nc, n) = io_size(io, frames);
        let hz = (self.p.g(0) + self.p.g(1)) as f64;
        let wide = self.p.g(2) >= 0.5;
        let mix = self.p.g(3) / 100.0;
        let step = hz / self.sr as f64;
        // (sin and cos once per block; in between the pair is turned by a fixed small step)
        let (ds, dc) = (step * std::f64::consts::TAU).sin_cos();
        let ang = self.phase * std::f64::consts::TAU;
        let (mut s64, mut c64) = ang.sin_cos();
        for i in 0..n {
            if every_sample {
                // (the slower way, kept for the benchmark: sine and cosine for each sample)
                // (`self.phase` moves on every sample already: adding the steps again doubled it)
                let a = self.phase * std::f64::consts::TAU;
                (s64, c64) = a.sin_cos();
            }
            let (s, c) = (s64 as f32, c64 as f32);
            let (ns, ncos) = (s64 * dc + c64 * ds, c64 * dc - s64 * ds);
            s64 = ns;
            c64 = ncos;
            for ch in 0..nc {
                let x = io[ch][i];
                let (re, im) = self.h[ch].run(x);
                // Wide: the right side turns the other way (up on one side, down on the other)
                let y = if wide && ch == 1 { re * c - im * s } else { re * c + im * s };
                io[ch][i] = x * (1.0 - mix) + y * mix;
            }
            self.phase = (self.phase + step).rem_euclid(1.0);
        }
    }
}

// ---------------------------------------------------------------- Auto Wah
const WAH_MODES: &[&str] = &["Band-pass", "Low-pass"];
static WAH_PARAMS: [ParamInfo; 8] = [
    log("freq", "Frequency", 80.0, 4000.0, 350.0, Unit::Hz),
    lin("range", "Range", 0.0, 5.0, 3.0, Unit::None),
    lin("sens", "Sensitivity", 0.0, 100.0, 60.0, Unit::Percent),
    lin("res", "Resonance", 0.0, 100.0, 60.0, Unit::Percent),
    log("attack", "Attack", 0.5, 200.0, 8.0, Unit::Ms),
    log("release", "Release", 10.0, 2000.0, 160.0, Unit::Ms),
    choice("mode", "Mode", WAH_MODES, 0),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static WAH_INFO: PluginInfo = PluginInfo { id: "auto_wah", name: "Auto Wah", short_name: "AutoWah", category: Category::Modulation, params: &WAH_PARAMS, is_instrument: false, audiosuite: false };

/// A filter that opens as the sound gets louder: a follower of the input's level sweeps a
/// resonant filter up by Range octaves from Frequency.
pub struct AutoWah {
    p: Params,
    sr: f32,
    env: f32,
    st: [[f32; 2]; 2],
    /// the filter's tuning now (0: not tuned yet)
    g: f32,
}
impl AutoWah {
    pub fn new() -> Self {
        Self { p: Params::new(&WAH_INFO), sr: 48000.0, env: 0.0, st: [[0.0; 2]; 2], g: 0.0 }
    }
}
impl Plugin for AutoWah {
    plugin_basics!(WAH_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.env = 0.0;
        self.st = [[0.0; 2]; 2];
        self.g = 0.0;
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let base = self.p.g(0);
        let range = self.p.g(1);
        let sens = self.p.g(2) / 100.0 * 8.0;
        let q = 0.7 + (self.p.g(3) / 100.0).powi(2) * 11.0;
        let (ca, cr) = (coef(self.p.g(4), self.sr), coef(self.p.g(5), self.sr));
        let lowpass = self.p.g(6) >= 0.5;
        let mix = self.p.g(7) / 100.0;
        let k = 1.0 / q;
        let (mut g, mut step) = (self.g, 0.0);
        let ctrl = ctrl();
        for i in 0..n {
            let x = (0..nc).map(|c| io[c][i].abs()).fold(0.0f32, f32::max) * sens;
            let c = if x > self.env { ca } else { cr };
            self.env = c * self.env + (1.0 - c) * x;
            if i % ctrl == 0 {
                let f = (base * 2f32.powf(self.env.min(1.0) * range)).min(self.sr * 0.45);
                let to = (std::f32::consts::PI * f / self.sr).tan();
                if g <= 0.0 {
                    g = to;
                }
                // (it glides there sample by sample: held, a fast sweep was stepped - #1700)
                step = (to - g) / ctrl.min(n - i) as f32;
            }
            g += step;
            for ch in 0..nc {
                let [s1, s2] = &mut self.st[ch];
                let xin = io[ch][i];
                let hp = (xin - (k + g) * *s1 - *s2) / (1.0 + g * (k + g));
                let v1 = g * hp;
                let bp = v1 + *s1;
                let v2 = g * bp;
                let lp = v2 + *s2;
                *s1 = bp + v1;
                *s2 = lp + v2;
                let y = if lowpass { lp } else { bp * k * 2.0 };
                io[ch][i] = xin * (1.0 - mix) + y * mix;
            }
        }
        self.g = g;
    }
}

// ---------------------------------------------------------------- Pump
static PUMP_PARAMS: [ParamInfo; 4] = [
    choice("rate", "Rate", crate::fx::SYNC_NAMES, 8),
    lin("depth", "Depth", 0.0, 100.0, 80.0, Unit::Percent),
    lin("release", "Release", 5.0, 100.0, 60.0, Unit::Percent),
    lin("curve", "Curve", -100.0, 100.0, 30.0, Unit::Percent),
];
pub static PUMP_INFO: PluginInfo = PluginInfo { id: "pump", name: "Pump", short_name: "Pump", category: Category::Dynamics, params: &PUMP_PARAMS, is_instrument: false, audiosuite: false };

/// The level ducks at the start of every step of Rate and swells back over Release (a part of
/// the step), in time with the song - the "breathing" of a sidechained mix without a kick.
pub struct Pump {
    p: Params,
    sr: f32,
    tempo: f64,
    bars: crate::fx::Bars,
    quarters: f64,
    playing: bool,
    free: f64,
}
impl Pump {
    pub fn new() -> Self {
        Self { p: Params::new(&PUMP_INFO), sr: 48000.0, bars: Default::default(), tempo: 120.0, quarters: 0.0, playing: false, free: 0.0 }
    }
}

/// How far the level has come back (0..1) at `phase` (0..1) of a step.
pub fn pump_gain(phase: f32, depth: f32, release: f32, curve: f32) -> f32 {
    let t = (phase / release.max(0.01)).clamp(0.0, 1.0);
    let shaped = t.powf(2f32.powf(-curve * 2.0));
    1.0 - depth * (1.0 - shaped)
}

impl Plugin for Pump {
    plugin_basics!(PUMP_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.free = 0.0;
    }
    fn set_transport(&mut self, t: &Transport) {
        self.tempo = t.tempo.max(1.0);
        self.bars = crate::fx::Bars::at(t);
        self.quarters = t.quarters;
        self.playing = t.playing;
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let (beats, shift) = self.bars.sync(self.p.g(0));
        let depth = self.p.g(1) / 100.0;
        let rel = self.p.g(2) / 100.0;
        let curve = self.p.g(3) / 100.0;
        let per_frame = self.tempo / 60.0 / self.sr as f64;
        // in time with the song while it plays; free-running at its tempo while stopped
        let mut q = if self.playing { self.quarters + shift } else { self.free };
        // (at a step's start the level comes down over 2 ms, from full - where a step always ends: in
        // one sample it ticked - #1697)
        let fall = (0.002 * self.tempo / 60.0).min(beats * 0.25);
        let gain_at = |q: f64| {
            let phase = (q / beats).rem_euclid(1.0);
            let g = pump_gain(phase as f32, depth, rel, curve);
            let t = (phase * beats / fall).min(1.0) as f32;
            1.0 + (g - 1.0) * t * t * (3.0 - 2.0 * t)
        };
        let ctrl = ctrl();
        let mut i = 0;
        while i < n {
            let m = ctrl.min(n - i);
            let (g0, g1) = (gain_at(q), gain_at(q + per_frame * m as f64));
            // (a step's start is a quick way down: no gliding across it)
            let wrap = ((q + per_frame * m as f64) / beats).floor() > (q / beats).floor() || (q / beats).rem_euclid(1.0) * beats < fall;
            for j in 0..m {
                let g = if wrap { gain_at(q + per_frame * j as f64) } else { g0 + (g1 - g0) * j as f32 / m as f32 };
                for c in 0..nc {
                    io[c][i + j] *= g;
                }
            }
            q += per_frame * m as f64;
            i += m;
        }
        self.free = q;
    }
}

// ---------------------------------------------------------------- Stereo Widener
static SW_PARAMS: [ParamInfo; 4] = [
    lin("width", "Width", 0.0, 200.0, 140.0, Unit::Percent),
    lin("haas", "Delay", 0.0, 30.0, 0.0, Unit::Ms),
    log("mono_below", "Bass Mono", 20.0, 500.0, 120.0, Unit::Hz),
    lin("output", "Output", -24.0, 12.0, 0.0, Unit::Db),
];
pub static SW_INFO: PluginInfo = PluginInfo { id: "stereo_widener", name: "Stereo Widener", short_name: "Widener", category: Category::Other, params: &SW_PARAMS, is_instrument: false, audiosuite: true };

/// Wider or narrower stereo: the difference between the sides made louder or softer (Width),
/// the right side a few milliseconds late for more spread (Delay), and the bass kept in the
/// middle (below Bass Mono) so it stays solid.
pub struct StereoWidener {
    p: Params,
    sr: f32,
    hp: Biquad,
    buf: Vec<f32>,
    w: usize,
    late: crate::dsp_common::Faded<usize>,
}
impl StereoWidener {
    pub fn new() -> Self {
        Self { p: Params::new(&SW_INFO), sr: 48000.0, hp: Biquad::design(FilterType::HighPass, 120.0, 0.707, 0.0, 48000.0), buf: vec![0.0; 2048], w: 0, late: crate::dsp_common::Faded::new() }
    }
}
impl Plugin for StereoWidener {
    plugin_basics!(SW_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.buf = vec![0.0; (sr * 0.032) as usize + 4];
        self.w = 0;
        self.late.clear();
    }
    fn reset(&mut self) {
        self.hp.reset();
        self.buf.fill(0.0);
        self.late.clear();
    }
    /// The right side comes out as late as Delay says: rested sooner, a click's right half stayed
    /// in the line until the next sound (#1112).
    fn tail_samples(&self) -> usize {
        (self.p.g(1) * 0.001 * self.sr) as usize + 1
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        if nc < 2 || self.buf.is_empty() {
            return;
        }
        let width = self.p.g(0) / 100.0;
        let d = ((self.p.g(1) * 0.001 * self.sr) as usize).min(self.buf.len() - 1);
        self.hp.set(FilterType::HighPass, self.p.g(2), 0.707, 0.0, self.sr);
        let out = db_to_gain(self.p.g(3));
        let len = self.buf.len();
        for i in 0..n {
            let (l, r) = (io[0][i], io[1][i]);
            let mid = (l + r) * 0.5;
            // (the side's bass is taken out, so the low end sits in the middle)
            let side = self.hp.process_sample((l - r) * 0.5) * width;
            let (nl, nr) = (mid + side, mid - side);
            self.buf[self.w] = nr;
            // (no delay is the sample just written)
            let late = self.late.at(d, self.sr).read(|d| self.buf[(self.w + len - d) % len]);
            self.w = (self.w + 1) % len;
            io[0][i] = nl * out;
            io[1][i] = late * out;
        }
    }
}

// ---------------------------------------------------------------- Surround Panner
static SUR_PARAMS: [ParamInfo; 4] = [
    lin("x", "Left / Right", -100.0, 100.0, 0.0, Unit::Percent),
    lin("y", "Back / Front", -100.0, 100.0, 100.0, Unit::Percent),
    lin("spread", "Spread", 0.0, 100.0, 50.0, Unit::Percent),
    lin("lfe", "LFE", -70.0, 0.0, -70.0, Unit::Db),
];
pub static SUR_INFO: PluginInfo = PluginInfo { id: "surround_panner", name: "Surround Panner", short_name: "Surround", category: Category::Other, params: &SUR_PARAMS, is_instrument: false, audiosuite: false };

/// The 5.1 speakers around the listener (degrees clockwise from the front) and their channels
/// (L R C LFE Ls Rs, the order of a 5.1 WAV file), in order around the circle.
const RING: [(f32, usize); 6] = [(0.0, 2), (30.0, 1), (110.0, 5), (250.0, 4), (330.0, 0), (360.0, 2)];

/// How loud each 5.1 channel plays a sound coming from `deg` (clockwise from the front):
/// the two speakers either side of it share it at constant power.
pub fn surround_gains(deg: f32) -> [f32; 6] {
    let a = deg.rem_euclid(360.0);
    let mut g = [0f32; 6];
    for w in RING.windows(2) {
        let ((a0, c0), (a1, c1)) = (w[0], w[1]);
        if a >= a0 && a <= a1 {
            let p = (a - a0) / (a1 - a0) * std::f32::consts::FRAC_PI_2;
            g[c0] += p.cos();
            g[c1] += p.sin();
            break;
        }
    }
    g
}

/// The Surround Panner's gains for a track's left and right channels: the sound sits at
/// (`x` left -1 .. right 1, `y` back -1 .. front 1) - towards the middle of the room it comes
/// from every speaker - and Spread places the left and right channels up to 60 degrees either
/// side of it. Each channel's power stays the same wherever it goes.
pub fn panner_gains(x: f32, y: f32, spread: f32) -> ([f32; 6], [f32; 6]) {
    let r = x.hypot(y).min(1.0);
    let deg = x.atan2(y).to_degrees();
    let w = spread.clamp(0.0, 1.0) * 60.0;
    let one = |d: f32| {
        let p = surround_gains(d);
        let mut g = [0f32; 6];
        for c in [0usize, 1, 2, 4, 5] {
            g[c] = r * p[c] + (1.0 - r) * (1.0 / 5f32.sqrt());
        }
        let pow = g.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        g.map(|v| v / pow)
    };
    (one(deg - w), one(deg + w))
}

/// Places a track in a 5.1 mix (when the Main track's Main Out is 5.1): the engine reads its
/// controls and sends the track to the six channels; the sound itself passes through as it is.
pub struct SurroundPanner {
    p: Params,
}
impl SurroundPanner {
    pub fn new() -> Self {
        Self { p: Params::new(&SUR_INFO) }
    }
}
impl Plugin for SurroundPanner {
    plugin_basics!(SUR_INFO);
    fn prepare(&mut self, _sr: f32, _m: usize, _c: usize) {}
    fn reset(&mut self) {}
    fn process(&mut self, _io: &mut [Vec<f32>], _frames: usize) {}
}

// ---------------------------------------------------------------- MIDI effects
pub const STRUM_DIRS: &[&str] = &["Up", "Down", "Alternate"];
static STRUM_PARAMS: [ParamInfo; 3] = [
    lin("spread", "Spread", 0.0, 250.0, 40.0, Unit::Ms),
    choice("dir", "Direction", STRUM_DIRS, 0),
    lin("tilt", "Velocity Tilt", -50.0, 50.0, 0.0, Unit::Percent),
];
pub static MIDI_STRUM_INFO: PluginInfo = PluginInfo { id: "midi_strum", name: "Strum", short_name: "Strum", category: Category::Other, params: &STRUM_PARAMS, is_instrument: false, audiosuite: false };

static REPEAT_PARAMS: [ParamInfo; 3] = [
    choice("rate", "Rate", crate::fx::SYNC_NAMES, 2),
    lin("gate", "Gate", 5.0, 100.0, 50.0, Unit::Percent),
    lin("decay", "Velocity Decay", 0.0, 50.0, 0.0, Unit::Percent),
];
pub static MIDI_REPEAT_INFO: PluginInfo = PluginInfo { id: "midi_repeat", name: "Note Repeat", short_name: "Repeat", category: Category::Other, params: &REPEAT_PARAMS, is_instrument: false, audiosuite: false };

static HUMANIZE_PARAMS: [ParamInfo; 2] = [
    lin("timing", "Timing", 0.0, 60.0, 12.0, Unit::Ms),
    lin("velocity", "Velocity", 0.0, 40.0, 10.0, Unit::None),
];
pub static MIDI_HUMANIZE_INFO: PluginInfo = PluginInfo { id: "midi_humanize", name: "Humanize", short_name: "Humanize", category: Category::Other, params: &HUMANIZE_PARAMS, is_instrument: false, audiosuite: false };

static CHANCE_PARAMS: [ParamInfo; 2] = [
    lin("chance", "Chance", 0.0, 100.0, 75.0, Unit::Percent),
    lin("keep", "Always Above", 1.0, 128.0, 128.0, Unit::None),
];
pub static MIDI_CHANCE_INFO: PluginInfo = PluginInfo { id: "midi_chance", name: "Note Chance", short_name: "Chance", category: Category::Other, params: &CHANCE_PARAMS, is_instrument: false, audiosuite: false };

static BOUNCE_PARAMS: [ParamInfo; 5] = [
    choice("rate", "First Gap", crate::fx::SYNC_NAMES, 8),
    lin("bounces", "Bounces", 1.0, 24.0, 8.0, Unit::None),
    lin("shrink", "Shrink", 50.0, 95.0, 75.0, Unit::Percent),
    lin("decay", "Velocity Decay", 0.0, 50.0, 12.0, Unit::Percent),
    lin("pitch", "Pitch Step", -12.0, 12.0, 0.0, Unit::Semitones),
];
pub static MIDI_BOUNCE_INFO: PluginInfo = PluginInfo { id: "midi_bounce", name: "Bounce", short_name: "Bounce", category: Category::Other, params: &BOUNCE_PARAMS, is_instrument: false, audiosuite: false };

/// When the bounces of a note come, in beats after it: the first after `first`, each next gap
/// `shrink` times the last, like a ball coming to rest.
/// (Worked out as they are taken: a list of them asked for memory on the audio thread, in every
/// block - #1253.)
pub fn bounce_times(first: f64, bounces: usize, shrink: f64) -> impl Iterator<Item = f64> {
    let (mut t, mut gap) = (0.0, first);
    (0..bounces).map_while(move |k| {
        if k > 0 && gap < 1.0 / 128.0 {
            return None;
        }
        t += gap;
        gap *= shrink;
        Some(t)
    })
}

pub const LATCH_MODES: &[&str] = &["Until Next Chord", "Toggle"];
static LATCH_PARAMS: [ParamInfo; 1] = [choice("mode", "Mode", LATCH_MODES, 0)];
pub static MIDI_LATCH_INFO: PluginInfo = PluginInfo { id: "midi_latch", name: "Latch", short_name: "Latch", category: Category::Other, params: &LATCH_PARAMS, is_instrument: false, audiosuite: false };

#[cfg(test)]
mod tests {
    /// The Frequency Shifter shifts one way only, from the bass to the top and at every sample rate: a copy
    /// shifted the other way was heard with it, in the bass at high rates (#1794), and above 1 kHz at all of
    /// them.
    #[test]
    fn the_frequency_shifter_shifts_one_way() {
        use crate::dsp_common::test_util::{part_at, run_at, sine};
        use soundcraft_dsp::Plugin;
        for sr in [44_100.0f32, 48_000.0, 96_000.0, 192_000.0] {
            for (hz, by) in [(30.0f32, 200.0f32), (41.0, 100.0), (400.0, -150.0), (1_000.0, 100.0), (5_000.0, 300.0), (12_000.0, -700.0), (17_000.0, 500.0)] {
                let mut p = super::FreqShifter::new();
                p.set_param("shift", by);
                let n = sr as usize;
                let y = run_at(&mut p, sr, &sine(hz, sr, n * 2));
                let (to, other) = (part_at(&y[n..], (hz + by).abs(), sr), part_at(&y[n..], (hz - by).abs(), sr));
                assert!((to - 0.5).abs() < 0.03 && other < to * 0.006, "{hz} Hz by {by} at {sr}: {to}, and {other} the other way");
            }
        }
    }

    #[test]
    fn the_surround_panner_places_a_sound_around_the_room() {
        use super::{panner_gains, surround_gains};
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // a speaker's own direction is that speaker alone
        assert!(near(surround_gains(0.0)[2], 1.0));
        assert!(near(surround_gains(30.0)[1], 1.0));
        assert!(near(surround_gains(-110.0)[4], 1.0));
        // half way between two, both at constant power
        let g = surround_gains(15.0);
        assert!(near(g[2], g[1]) && near(g[2] * g[2] + g[1] * g[1], 1.0));
        // the default (front, spread 50 %) is plain stereo: left in L, right in R
        let (l, r) = panner_gains(0.0, 1.0, 0.5);
        assert!(near(l[0], 1.0) && near(r[1], 1.0));
        // behind on the left: the left surround
        let (l, _) = panner_gains(-0.94, -0.34, 0.0);
        assert!(l[4] > 0.95, "{l:?}");
        // in the middle of the room: every speaker, the same power, none in the LFE
        let (m, _) = panner_gains(0.0, 0.0, 0.0);
        assert!(near(m.iter().map(|v| v * v).sum::<f32>(), 1.0));
        assert!(m[3] == 0.0 && near(m[0], m[4]));
    }

    use super::*;
    use crate::dsp_common::test_util::run_once;

    fn peak(v: &[f32]) -> f32 {
        v.iter().fold(0.0f32, |m, x| m.max(x.abs()))
    }

    #[test]
    fn the_transient_shaper_lifts_the_hit() {
        // a hit: a burst that dies away
        let hit: Vec<f32> = (0..9600).map(|i| (i as f32 * 0.06).sin() * (-(i as f32) / 2000.0).exp() * 0.5).collect();
        let plain = run_once(&mut TransientShaper::new(), &hit);
        let mut ts = TransientShaper::new();
        ts.set_param("attack", 100.0);
        let shaped = run_once(&mut ts, &hit);
        // the first few milliseconds stand out more against the tail
        let ratio = |v: &[f32]| peak(&v[..240]) / peak(&v[4800..]).max(1e-6);
        assert!(ratio(&shaped) > ratio(&plain) * 1.3, "{} vs {}", ratio(&shaped), ratio(&plain));
        assert!(shaped.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn the_frequency_shifter_moves_a_tone_by_hertz() {
        let sr = 48000.0;
        let tone: Vec<f32> = (0..48000).map(|i| (std::f32::consts::TAU * 1000.0 * i as f32 / sr).sin() * 0.5).collect();
        let mut fs = FreqShifter::new();
        fs.set_param("shift", 300.0);
        let out = run_once(&mut fs, &tone);
        // count zero crossings over the last half second: 1300 Hz now
        let tail = &out[24000..];
        let crossings = tail.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((crossings as i32 - 650).abs() < 20, "{crossings}");
    }

    #[test]
    fn the_auto_wah_and_widener_stay_bounded() {
        let loud: Vec<f32> = (0..24000).map(|i| if (i / 100) % 2 == 0 { 0.9 } else { -0.9 }).collect();
        let mut w = AutoWah::new();
        w.set_param("res", 100.0);
        assert!(run_once(&mut w, &loud).iter().all(|x| x.is_finite() && x.abs() < 8.0));
        let mut sw = StereoWidener::new();
        sw.set_param("haas", 20.0);
        assert!(run_once(&mut sw, &loud).iter().all(|x| x.is_finite() && x.abs() < 4.0));
    }

    #[test]
    fn the_pump_ducks_at_each_step_and_swells_back() {
        assert!((pump_gain(0.0, 0.8, 0.6, 0.0) - 0.2).abs() < 1e-5);
        assert!(pump_gain(0.3, 0.8, 0.6, 0.0) > 0.2 && pump_gain(0.3, 0.8, 0.6, 0.0) < 1.0);
        assert_eq!(pump_gain(0.7, 0.8, 0.6, 0.0), 1.0);
        // a widener at 100 % changes nothing in the middle
        let mut sw = StereoWidener::new();
        sw.set_param("width", 100.0);
        sw.prepare(48000.0, 64, 2);
        let mut io = vec![vec![0.3; 64], vec![0.3; 64]];
        sw.process(&mut io, 64);
        assert!((io[0][63] - 0.3).abs() < 1e-4 && (io[1][63] - 0.3).abs() < 1e-4);
    }
}

/// In benchmark mode the Frequency Shifter shifts by the amount set, as it plays (#257).
#[cfg(test)]
mod bench_shift_tests {
    use super::*;

    #[test]
    fn the_benchmark_way_shifts_the_same() {
        let out = |every: bool| {
            let mut p = FreqShifter::new();
            p.prepare(48_000.0, 512, 2);
            p.set_param("mix", 100.0);
            p.set_param("shift", 100.0);
            let mut all = vec![];
            for b in 0..8 {
                let mut io: Vec<Vec<f32>> = (0..2).map(|_| (0..512).map(|i| ((b * 512 + i) as f32 * 0.07).sin() * 0.5).collect()).collect();
                p.run(&mut io, 512, every);
                all.extend_from_slice(&io[0]);
            }
            all
        };
        let (fast, slow) = (out(false), out(true));
        let diff = crate::dsp_common::test_util::largest(fast.iter().zip(&slow).map(|(a, b)| a - b));
        assert!(diff < 1e-3, "the two ways differ by {diff}");
    }
}
