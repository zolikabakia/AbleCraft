//! AbleCraft's own effects (written here, on top of the borrowed SoundCraft plugin interface),
//! and one registry that covers both these and the borrowed ones.

use crate::dsp_common::{plugin_basics, read_at};
use soundcraft_dsp::biquad::{Biquad, Coeffs, FilterType};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, Taper, Transport, Unit, db_to_gain};

pub(crate) const fn lin(id: &'static str, name: &'static str, min: f32, max: f32, default: f32, unit: Unit) -> ParamInfo {
    ParamInfo { id, name, min, max, default, unit, taper: Taper::Linear, choices: &[] }
}
pub(crate) const fn log(id: &'static str, name: &'static str, min: f32, max: f32, default: f32, unit: Unit) -> ParamInfo {
    ParamInfo { id, name, min, max, default, unit, taper: Taper::Log, choices: &[] }
}
pub(crate) const fn toggle(id: &'static str, name: &'static str, on: bool) -> ParamInfo {
    ParamInfo { id, name, min: 0.0, max: 1.0, default: if on { 1.0 } else { 0.0 }, unit: Unit::Toggle, taper: Taper::Linear, choices: &[] }
}
pub(crate) const fn choice(id: &'static str, name: &'static str, choices: &'static [&'static str], default: usize) -> ParamInfo {
    ParamInfo { id, name, min: 0.0, max: (choices.len() - 1) as f32, default: default as f32, unit: Unit::Choice, taper: Taper::Linear, choices }
}

pub const SYNC_NAMES: &[&str] = &["1/32", "1/16T", "1/16", "1/8T", "1/16D", "1/8", "1/4T", "1/8D", "1/4", "1/4D", "1/2", "1 Bar", "2 Bars"];
const SYNC_BEATS: [f64; 13] = [0.125, 1.0 / 6.0, 0.25, 1.0 / 3.0, 0.375, 0.5, 2.0 / 3.0, 0.75, 1.0, 1.5, 2.0, 4.0, 8.0];

/// The bar in force, for what is timed in bars: a synced length of 4, 8 or 16 beats is written "1
/// Bar", "2 Bars" or "4 Bars", and is that many of the Set's own bars. (Counted as beats, it
/// drifted against the bar in any time signature but 4/4 - #1448.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bars {
    /// A bar's length in beats (quarter notes).
    len: f64,
    /// Added to the song's position, how far the bars are from the Set's start, were all as long.
    shift: f64,
}
impl Default for Bars {
    fn default() -> Self {
        Self::of_len(4.0)
    }
}
impl Bars {
    /// Bars of `len` beats from the Set's start.
    pub fn of_len(len: f64) -> Self {
        Self { len: if len > 0.0 { len } else { 4.0 }, shift: 0.0 }
    }
    /// The bars where the song is.
    pub fn at(t: &Transport) -> Self {
        let b = Self::of_len(if t.denominator > 0 { t.numerator as f64 * 4.0 / t.denominator as f64 } else { 4.0 });
        let shift = t.bar as f64 * b.len - t.bar_start;
        Self { shift: if shift.abs() < 1e-9 { 0.0 } else { shift }, ..b }
    }
    /// A synced length of `beats` as it is played, and what to add to the song's position for its
    /// steps to begin on their lines.
    pub fn step(self, beats: f64) -> (f64, f64) {
        if beats >= 4.0 { (beats / 4.0 * self.len, self.shift) } else { (beats, 0.0) }
    }
    /// `step` of choice `i` of `SYNC_NAMES`.
    pub fn sync(self, i: f32) -> (f64, f64) {
        self.step(SYNC_BEATS[(i as usize).min(SYNC_BEATS.len() - 1)])
    }
}

/// Simple param storage shared by the effects below.
pub(crate) struct Params {
    pub(crate) info: &'static PluginInfo,
    pub(crate) v: Vec<f32>,
}
impl Params {
    pub(crate) fn new(info: &'static PluginInfo) -> Self {
        Self { info, v: info.params.iter().map(|p| p.default).collect() }
    }
    pub(crate) fn set(&mut self, id: &str, value: f32) -> bool {
        match self.info.params.iter().position(|p| p.id == id) {
            Some(i) => {
                self.v[i] = self.info.params[i].clamp(value);
                true
            }
            None => false,
        }
    }
    pub(crate) fn get(&self, id: &str) -> Option<f32> {
        self.info.params.iter().position(|p| p.id == id).map(|i| self.v[i])
    }
    pub(crate) fn g(&self, i: usize) -> f32 {
        self.v[i]
    }
}

// ------------------------------------------------------------------ Auto Filter

/// (Morph, added last so Sets saved before keep their types: one filter that slides from
/// low-pass through band-pass to high-pass as Morph turns.)
///
/// Round 144 adds five more, in the same order as the original's file numbers them (so a Set
/// from it keeps its type; AbleCraft's own sound for each): DJ (one knob: left of the middle a
/// low-pass, right of it a high-pass, the middle lets everything through), Comb (a tuned
/// echo comb; Resonance is its feedback), Resampling (holds each sample, the frequency as the
/// new sample rate), Notch + Low-pass, and Vowel (two formant peaks; Morph glides A-E-I-O-U,
/// the frequency moves them up or down).
const FILTER_TYPES: &[&str] = &["Low-pass", "High-pass", "Band-pass", "Notch", "Morph", "DJ", "Comb", "Resampling", "Notch + Low-pass", "Vowel"];

/// The vowels' first two formants (Hz) for the Vowel filter, at its frequency's default.
const VOWELS: [(f32, f32); 5] = [(730.0, 1090.0), (530.0, 1840.0), (270.0, 2290.0), (570.0, 840.0), (300.0, 870.0)];

/// The Vowel filter's two formants for Morph `m` (0..1) and frequency `f` (1200 Hz: as spoken).
pub fn vowel_formants(m: f32, f: f32) -> (f32, f32) {
    let x = m.clamp(0.0, 1.0) * 4.0;
    let i = (x.floor() as usize).min(3);
    let t = x - i as f32;
    let (a, b) = (VOWELS[i], VOWELS[i + 1]);
    let k = (f / 1200.0).clamp(0.25, 4.0);
    ((a.0 + (b.0 - a.0) * t) * k, (a.1 + (b.1 - a.1) * t) * k)
}

/// The DJ filter for frequency `f` (26..19900 Hz on the knob): low-pass below the middle,
/// high-pass above it, with its cutoff; None in the middle (everything passes).
pub fn dj_filter(f: f32) -> Option<(FilterType, f32)> {
    let t = ((f / 26.0).ln() / (19900.0f32 / 26.0).ln()).clamp(0.0, 1.0);
    if (t - 0.5).abs() < 0.015 {
        None
    } else if t < 0.5 {
        Some((FilterType::LowPass, 20.0 * 1000f32.powf(t * 2.0)))
    } else {
        Some((FilterType::HighPass, 20.0 * 1000f32.powf((t - 0.5) * 2.0)))
    }
}

/// The comb's feedback for Resonance `res` (0..100).
pub fn comb_feedback(res: f32) -> f32 {
    (res / 100.0).clamp(0.0, 1.0) * 0.95
}

/// The response (dB at `fr`) of the round-144 filter types, for the display; None for the
/// first five (drawn as before).
#[allow(clippy::too_many_arguments)]
pub fn af_extra_db(ty: usize, f: f32, q: f32, res: f32, morph: f32, steep: bool, sr: f32, fr: f32) -> Option<f32> {
    let st = if steep { 2.0 } else { 1.0 };
    Some(match ty {
        5 => match dj_filter(f) {
            Some((k, c)) => Coeffs::design(k, c, 0.707, 0.0, sr).magnitude_db(fr, sr) * st,
            None => 0.0,
        },
        6 => {
            let fb = comb_feedback(res);
            let w = std::f32::consts::TAU * fr / f.max(1.0);
            // |(1 - fb) / (1 - fb e^-jw)|
            let den = ((1.0 - fb * w.cos()).powi(2) + (fb * w.sin()).powi(2)).sqrt().max(1e-6);
            20.0 * ((1.0 - fb) / den).log10()
        }
        // (holding samples: the band up to the new rate's half passes, above it folds back)
        7 => if fr < f { 0.0 } else { -6.0 - 6.0 * (fr / f).log2() },
        8 => {
            Coeffs::design(FilterType::Notch, f, q, 0.0, sr).magnitude_db(fr, sr)
                + Coeffs::design(FilterType::LowPass, (f * 2.0).min(sr * 0.45), 0.707, 0.0, sr).magnitude_db(fr, sr) * st
        }
        9 => {
            let (f1, f2) = vowel_formants(morph, f);
            let vq = 4.0 + res / 100.0 * 12.0;
            let lin = |c: f32, g: f32| 10f32.powf(Coeffs::design(FilterType::BandPass, c.min(sr * 0.45), vq, 0.0, sr).magnitude_db(fr, sr) / 20.0) * g;
            20.0 * (lin(f1, 1.0) + lin(f2, 0.7)).max(1e-6).log10()
        }
        _ => return None,
    })
}
/// The filter's slope: one stage, or two in a row for a steeper cut.
const FILTER_SLOPES: &[&str] = &["12 dB", "24 dB"];
const LFO_SHAPES: &[&str] = &["Sine", "Triangle", "Saw Down", "Square", "Random"];
/// The filter's circuit (AbleCraft's own designs): Clean is the plain filter; the others put
/// a different kind of saturation inside the filter's loop, so loud signals and high
/// resonance colour and tame it each in their own way, with Drive pushing into it.
pub const FILTER_CIRCUITS: &[&str] = &["Clean", "Warm", "Edge", "Smooth", "Bite"];
static AF_PARAMS: [ParamInfo; 16] = [
    choice("type", "Filter Type", FILTER_TYPES, 0),
    log("freq", "Frequency", 26.0, 19900.0, 1200.0, Unit::Hz),
    lin("res", "Resonance", 0.0, 100.0, 25.0, Unit::Percent),
    lin("env", "Env Amount", -100.0, 100.0, 0.0, Unit::Percent),
    log("env_release", "Env Release", 5.0, 2000.0, 200.0, Unit::Ms),
    lin("lfo_amount", "LFO Amount", 0.0, 100.0, 0.0, Unit::Percent),
    choice("lfo_shape", "LFO Shape", LFO_SHAPES, 0),
    log("lfo_rate", "LFO Rate", 0.02, 30.0, 1.0, Unit::Hz),
    toggle("lfo_sync", "LFO Sync", false),
    choice("lfo_sync_rate", "Sync Rate", SYNC_NAMES, 8),
    lin("phase", "Stereo Phase", 0.0, 180.0, 0.0, Unit::None),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
    lin("morph", "Morph", 0.0, 100.0, 0.0, Unit::Percent),
    choice("slope", "Slope", FILTER_SLOPES, 0),
    choice("circuit", "Circuit", FILTER_CIRCUITS, 0),
    lin("drive", "Drive", 0.0, 24.0, 0.0, Unit::Db),
];
pub static AUTO_FILTER_INFO: PluginInfo = PluginInfo {
    id: "auto_filter",
    name: "Auto Filter",
    short_name: "AutoFlt",
    category: Category::Eq,
    params: &AF_PARAMS,
    is_instrument: false,
    audiosuite: false,
};

pub fn lfo_value(shape: usize, phase: f32, rnd: f32) -> f32 {
    // (a phase below 0 - a count-in's position - wraps into 0..1 as well: `fract` kept it
    // negative, and a triangle reached -3.8 - #976)
    let p = phase.rem_euclid(1.0);
    match shape {
        1 => 1.0 - 4.0 * (p - 0.5).abs(),
        2 => 1.0 - 2.0 * p,
        3 => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        4 => rnd,
        _ => (p * std::f32::consts::TAU).sin(),
    }
}

/// The Auto Pan's Waveform `choice` at `phase` cycles, -1 (left) to 1, as it plays it (its own, in
/// soundcraft-dsp, can't be asked for: a test holds this one to what is heard).
pub fn auto_pan_wave(choice: usize, phase: f32) -> f32 {
    let t = phase.rem_euclid(1.0);
    let tri = if t < 0.5 { 4.0 * t - 1.0 } else { 3.0 - 4.0 * t };
    match choice {
        1 => tri,
        2 => if t < 0.5 { -1.0 } else { 1.0 },
        3 => 2.0 * t - 1.0,
        4 => 1.0 - 2.0 * t,
        5 => 2.0 * (std::f32::consts::PI * t).sin() - 1.0,
        6 => ((tri + 1.0) * 2.0).floor().clamp(0.0, 3.0) * 2.0 / 3.0 - 1.0,
        _ => -(std::f32::consts::TAU * t).cos(),
    }
}

/// Morph's blend (0..1): low-pass, through band-pass at the middle, to high-pass.
pub fn morph_mix(m: f32, lp: f32, bp: f32, hp: f32) -> f32 {
    if m < 0.5 {
        let t = m * 2.0;
        lp * (1.0 - t) + bp * t
    } else {
        let t = m * 2.0 - 1.0;
        bp * (1.0 - t) + hp * t
    }
}

pub fn filter_kind(t: usize) -> FilterType {
    match t {
        1 => FilterType::HighPass,
        2 => FilterType::BandPass,
        3 => FilterType::Notch,
        _ => FilterType::LowPass,
    }
}

/// One sample through a circuit filter: a state-variable filter whose resonating band passes
/// through the circuit's saturation each sample (`st` its two integrators, `g` the tuning,
/// `k` the damping, `kind` 0 low-pass, 1 high-pass, 2 band-pass, 3 notch).
pub fn circuit_svf(st: &mut [f32; 2], x: f32, g: f32, k: f32, kind: usize, circuit: usize) -> f32 {
    let [s1, s2] = st;
    let hp = (x - (k + g) * *s1 - *s2) / (1.0 + g * (k + g));
    let v1 = g * hp;
    let bp = v1 + *s1;
    let v2 = g * bp;
    let lp = v2 + *s2;
    *s1 = bp + v1;
    *s2 = lp + v2;
    *s1 = match circuit {
        // Warm: a soft curve - resonance grows round and full
        1 => s1.tanh(),
        // Edge: a hard limit - resonance squeals then flattens
        2 => s1.clamp(-1.0, 1.0),
        // Smooth: a gentle bend that only reins in the loudest peaks
        3 => *s1 / (1.0 + 0.25 * s1.abs()),
        // Bite: lopsided - harder on one side, so it growls
        4 => {
            if *s1 > 0.0 {
                s1.min(0.7)
            } else {
                (*s1 * 1.4).tanh() / 1.4
            }
        }
        _ => *s1,
    };
    *s2 = s2.clamp(-8.0, 8.0);
    match kind {
        1 => hp,
        2 => bp * k,
        3 => x - k * bp,
        _ => lp,
    }
}

/// A state-variable filter whose tuning glides from sample to sample. However fast that moves, its two
/// integrators never hold more than they were given: a second-order section designed anew with the old
/// one's state in it burst out (#1537). At rest it is the same filter as that.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Swept {
    s: [f64; 2],
    /// the tuning now (0: not tuned yet)
    g: f64,
}

impl Swept {
    /// The step from sample to sample that brings the tuning to `f` Hz in `n` of them (the first
    /// tuning is there at once).
    pub(crate) fn aim(&mut self, f: f32, sr: f32, n: usize) -> f64 {
        let g = (std::f64::consts::PI * f.clamp(1.0, sr * 0.45) as f64 / sr as f64).tan();
        if self.g <= 0.0 {
            self.g = g;
        }
        (g - self.g) / n.max(1) as f64
    }

    /// The next sample as [low, band, high], the tuning `step` on and damped by `k` (1 / Q; the band
    /// times `k` is as loud as the sound at the middle, the sound less that the notch).
    #[inline(always)]
    pub(crate) fn next(&mut self, x: f64, step: f64, k: f64) -> [f64; 3] {
        self.g += step;
        let g = self.g;
        let [s1, s2] = self.s;
        let hp = (x - (k + g) * s1 - s2) / (1.0 + g * (k + g));
        let v1 = g * hp;
        let bp = v1 + s1;
        let v2 = g * bp;
        let lp = v2 + s2;
        self.s = [bp + v1, lp + v2];
        if !lp.is_finite() {
            // (a sample that is no number doesn't stay in it)
            self.s = [0.0; 2];
            return [0.0; 3];
        }
        [lp, bp, hp]
    }
}

pub fn res_to_q(res: f32) -> f32 {
    0.5 + (res / 100.0).powf(2.0) * 14.0
}

struct AutoFilter {
    p: Params,
    sr: f32,
    /// per channel, the up to three filters of the DJ, Notch + Low-pass and Vowel types
    swept: [[Swept; 3]; 2],
    /// per channel, how much of the low-pass, the high-pass and the sound itself the DJ filter gives
    dj: [Option<[f64; 3]>; 2],
    /// the Morph filter's state (two stages, two channels: two integrators each)
    svf: [[[f32; 2]; 2]; 2],
    /// the Comb's delay lines and where they write
    comb: [Vec<f32>; 2],
    comb_pos: [usize; 2],
    /// how far back each reads (0: not read yet)
    comb_d: [f32; 2],
    /// Resampling: the held sample and how far to the next one, per channel
    hold: [f32; 2],
    hold_ph: [f32; 2],
    phase: f32,
    env: f32,
    rnd: f32,
    rng: u32,
    /// which of the synced LFO's cycles `rnd` was drawn for
    cycle: i64,
    tempo: f64,
    bars: Bars,
    beats: f64,
    playing: bool,
    dry: Vec<Vec<f32>>,
    /// a sidechain signal for the next block, and whether one was given
    key: Vec<Vec<f32>>,
    key_on: bool,
    /// the Type that played last
    last_ty: Option<usize>,
    /// each channel's filter tuning at the end of the last stretch: the next glides from it
    /// sample by sample (a state-variable filter stays stable and smooth however fast it moves)
    g_last: [f32; 2],
}

impl AutoFilter {
    fn new() -> Self {
        Self { p: Params::new(&AUTO_FILTER_INFO), sr: 48000.0, swept: Default::default(), dj: [None; 2], svf: [[[0.0; 2]; 2]; 2], comb: [vec![], vec![]], comb_pos: [0; 2], comb_d: [0.0; 2], hold: [0.0; 2], hold_ph: [0.0; 2], phase: 0.0, env: 0.0, rnd: 0.0, rng: 12345, cycle: i64::MIN, tempo: 120.0, bars: Bars::default(), beats: 0.0, playing: false, dry: vec![], key: vec![], key_on: false, last_ty: None, g_last: [0.0; 2] }
    }
}

impl Plugin for AutoFilter {
    plugin_basics!(AUTO_FILTER_INFO);
    fn sidechain(&mut self, key: &[Vec<f32>], frames: usize) {
        // (copied into the two channels sized in `prepare`, within their room: nothing
        // allocated here, on the audio thread - #392)
        for (c, d) in self.key.iter_mut().enumerate() {
            d.clear();
            if let Some(s) = key.get(c) {
                d.extend_from_slice(&s[..frames.min(s.len()).min(d.capacity())]);
            }
        }
        self.key_on = !key.is_empty();
    }
    fn prepare(&mut self, sr: f32, max_block: usize, ch: usize) {
        self.sr = sr.max(8000.0);
        self.dry = vec![vec![0.0; max_block]; ch.max(2)];
        self.key = (0..2).map(|_| Vec::with_capacity(max_block)).collect();
        // (the comb's longest delay: its lowest frequency, 20 Hz)
        let len = (self.sr / 20.0) as usize + 4;
        self.comb = [vec![0.0; len], vec![0.0; len]];
        self.reset();
    }
    fn reset(&mut self) {
        (self.swept, self.dj) = Default::default();
        self.svf = [[[0.0; 2]; 2]; 2];
        for c in self.comb.iter_mut() {
            c.fill(0.0);
        }
        self.comb_pos = [0; 2];
        self.comb_d = [0.0; 2];
        self.hold = [0.0; 2];
        self.hold_ph = [0.0; 2];
        self.env = 0.0;
    }
    fn set_transport(&mut self, t: &Transport) {
        self.tempo = t.tempo.max(1.0);
        self.bars = Bars::at(t);
        self.beats = t.quarters;
        self.playing = t.playing;
    }
    /// The Comb's ringing: its longest repeat comes up to 50 ms on, and each is as much quieter as
    /// Resonance says. Rested after three silent blocks, it lost them, and played them under the
    /// next sound (#1368). The other types ring on at once: nothing to wait for.
    /// With Env Amount up, its envelope has to fall too: after a pause the filter was still open (#1604).
    fn tail_samples(&self) -> usize {
        let env = if self.p.g(3) == 0.0 { 0 } else { crate::dsp_common::fallen(self.p.g(4), self.sr) };
        if self.p.g(0) as usize != 6 {
            return env;
        }
        let repeats = (1e-4f32.ln() / comb_feedback(self.p.g(2)).clamp(0.01, 0.999).ln()).ceil() as usize;
        env.max(self.comb[0].len() * (repeats + 1))
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let n = io.iter().map(|c| c.len()).min().unwrap_or(0).min(frames);
        let chans = io.len().min(2);
        if n == 0 || chans == 0 {
            return;
        }
        for c in 0..chans {
            self.dry[c][..n].copy_from_slice(&io[c][..n]);
        }

        let ty = self.p.g(0) as usize;
        if self.last_ty != Some(ty) {
            self.begin_type(ty);
        }
        let morph_on = ty == 4;
        let res = self.p.g(2);
        let morph = (self.p.g(12) / 100.0).clamp(0.0, 1.0);
        let steep = self.p.g(13) >= 0.5;
        let base = self.p.g(1);
        let q = res_to_q(self.p.g(2));
        let env_amt = self.p.g(3) / 100.0;
        let rel = (-1.0 / (self.p.g(4) * 0.001 * self.sr)).exp();
        let lfo_amt = self.p.g(5) / 100.0;
        let shape = self.p.g(6) as usize;
        let sync = self.p.g(8) >= 0.5;
        let rate = if sync {
            (self.tempo / 60.0 / self.bars.sync(self.p.g(9)).0) as f32
        } else {
            self.p.g(7)
        };
        let st_phase = self.p.g(10) / 360.0;
        let mix = self.p.g(11) / 100.0;
        let circuit = (self.p.get("circuit").unwrap_or(0.0) as usize).min(FILTER_CIRCUITS.len() - 1);
        let drive = soundcraft_dsp::db_to_gain(self.p.get("drive").unwrap_or(0.0));
        // (driven harder, the level comes back down part of the way)
        let makeup = 1.0 / drive.sqrt();
        let synced = sync && self.playing;
        let (cycle_beats, shift) = self.bars.sync(self.p.g(9));
        let beats = self.beats + shift;
        if synced {
            // (from a count-in's negative position too: into 0..1 - #976)
            self.phase = ((beats / cycle_beats).rem_euclid(1.0)) as f32;
        }
        let beats_per_sample = self.tempo / 60.0 / self.sr as f64;
        let step = 16;
        let mut i = 0;
        while i < n {
            let end = (i + step).min(n);
            // synced, a random value per cycle of the song's own position: seen as the phase
            // wrapping, a cycle that began just with a block was missed (#1115)
            if synced {
                let cycle = ((beats + i as f64 * beats_per_sample) / cycle_beats + 1e-6).floor() as i64;
                if cycle != self.cycle {
                    self.cycle = cycle;
                    self.draw();
                }
            }
            // envelope follower on the block
            let mut pk = 0.0f32;
            if self.key_on {
                // the envelope listens to the sidechain instead of the input
                for k in &self.key {
                    for v in k.get(i..end.min(k.len())).unwrap_or(&[]) {
                        pk = pk.max(v.abs());
                    }
                }
            } else {
                for c in 0..chans {
                    for v in &io[c][i..end] {
                        pk = pk.max(v.abs());
                    }
                }
            }
            self.env = if pk > self.env { pk } else { self.env * rel.powi((end - i) as i32) };
            for c in 0..chans {
                let ph = self.phase + if c == 1 { st_phase } else { 0.0 };
                let l = lfo_value(shape, ph, self.rnd);
                let octs = l * lfo_amt * 4.0 + self.env.min(1.0) * env_amt * 6.0;
                let f = (base * 2f32.powf(octs)).clamp(20.0, self.sr * 0.45);
                // (the tuning of the types below glides from the last stretch's to this one's sample
                // by sample: no steps while it sweeps - Morph held it, #1700)
                let g1 = (std::f32::consts::PI * f / self.sr).tan();
                let g0 = if self.g_last[c] > 0.0 { self.g_last[c] } else { g1 };
                self.g_last[c] = g1;
                let dg = (g1 - g0) / (end - i) as f32;
                if ty >= 5 {
                    self.extra(ty, c, &mut io[c][i..end], f, q, res, morph, steep);
                } else if morph_on {
                    // a state-variable filter: its low, band and high outputs blended by Morph
                    let mut g = g0;
                    let k = 1.0 / q;
                    let stages = if steep { 2 } else { 1 };
                    for s in &mut io[c][i..end] {
                        g += dg;
                        let a1 = 1.0 / (1.0 + g * (g + k));
                        let mut x = *s;
                        for st in 0..stages {
                            let [ic1, ic2] = &mut self.svf[st][c];
                            let v1 = a1 * (*ic1 + g * (x - *ic2));
                            let v2 = *ic2 + g * v1;
                            *ic1 = 2.0 * v1 - *ic1;
                            *ic2 = 2.0 * v2 - *ic2;
                            let (lp, bp) = (v2, v1);
                            let hp = x - k * bp - lp;
                            x = morph_mix(morph, lp, bp * k, hp);
                        }
                        *s = x;
                    }
                } else {
                    // a state-variable (TPT) filter - the clean one, or a circuit with its
                    // saturation inside and Drive pushing into it
                    // (Smooth keeps its resonance a little lower)
                    let k = 1.0 / q * if circuit == 3 { 1.3 } else { 1.0 };
                    let stages = if steep { 2 } else { 1 };
                    let ty_k = ty.min(3);
                    let mut g = g0;
                    if circuit == 0 {
                        // the clean filter: its output is a weighted sum of the four (no choice per
                        // sample). Its divisor is worked out from the tuning of each sample: gliding in
                        // a straight line between the two ends' it was far too large on the way
                        // through a wide jump, and the filter burst out (#1537)
                        // weights of (low, band, high, input): low-, high-, band-pass, notch
                        let (wl, wb, wh, wx) = match ty_k {
                            1 => (0.0, 0.0, 1.0, 0.0),
                            2 => (0.0, k, 0.0, 0.0),
                            3 => (0.0, -k, 0.0, 1.0),
                            _ => (1.0, 0.0, 0.0, 0.0),
                        };
                        for st in 0..stages {
                            let [s1, s2] = &mut self.svf[st][c];
                            let (mut a, mut b) = (*s1, *s2);
                            let mut gg = g0;
                            for s in &mut io[c][i..end] {
                                gg += dg;
                                let x = *s;
                                let hp = (x - (k + gg) * a - b) / (1.0 + gg * (k + gg));
                                let v1 = gg * hp;
                                let bp = v1 + a;
                                let v2 = gg * bp;
                                let lp = v2 + b;
                                a = bp + v1;
                                b = lp + v2;
                                *s = wl * lp + wb * bp + wh * hp + wx * x;
                            }
                            (*s1, *s2) = (a, b);
                        }
                    } else {
                        for s in &mut io[c][i..end] {
                            g += dg;
                            let mut x = (*s * drive).tanh();
                            for st in 0..stages {
                                x = circuit_svf(&mut self.svf[st][c], x, g, k, ty_k, circuit);
                            }
                            *s = x * makeup;
                        }
                    }
                }
            }
            let adv = rate * (end - i) as f32 / self.sr;
            let before = self.phase;
            self.phase = (self.phase + adv).rem_euclid(1.0);
            if self.phase < before && !synced {
                self.draw();
            }
            i = end;
        }
        if mix < 0.999 {
            for c in 0..chans {
                for k in 0..n {
                    io[c][k] = self.dry[c][k] * (1.0 - mix) + io[c][k] * mix;
                }
            }
        }
        // a sidechain lasts one block
        self.key_on = false;
    }
}

impl AutoFilter {
    /// Type `ty` begins with nothing in it: what it held when another was chosen sounded again, a chord
    /// of some bars ago out of the Comb's line (#1790). (The low-, high-, band-pass, notch and Morph are
    /// one filter, which goes on from one to the next.)
    fn begin_type(&mut self, ty: usize) {
        let same = self.last_ty.is_some_and(|l| l < 5 && ty < 5);
        self.last_ty = Some(ty);
        match ty {
            _ if same => {}
            0..=4 => (self.svf, self.g_last) = ([[[0.0; 2]; 2]; 2], [0.0; 2]),
            6 => {
                self.comb.iter_mut().for_each(|l| l.fill(0.0));
                self.comb_d = [0.0; 2];
            }
            // (the first sample that comes is the first it holds)
            7 => (self.hold, self.hold_ph) = ([0.0; 2], [1.0; 2]),
            _ => (self.swept, self.dj) = Default::default(),
        }
    }

    /// The Random LFO's next value.
    fn draw(&mut self) {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rnd = (self.rng >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
    }

    /// One stretch of channel `c` through the round-144 filter types, at frequency `f`.
    #[allow(clippy::too_many_arguments)]
    fn extra(&mut self, ty: usize, c: usize, buf: &mut [f32], f: f32, q: f32, res: f32, morph: f32, steep: bool) {
        let sr = self.sr;
        match ty {
            5 => {
                // one filter whose low-pass goes over into its high-pass, through the sound as it is
                // in the middle: the cutoff and the blend both glide
                let ([one, two, _], blend) = (&mut self.swept[c], &mut self.dj[c]);
                let (to, cut) = match dj_filter(f) {
                    Some((FilterType::HighPass, cut)) => ([0.0, 1.0, 0.0], cut),
                    Some((_, cut)) => ([1.0, 0.0, 0.0], cut),
                    // (in the middle it stands where it was)
                    None => ([0.0, 0.0, 1.0], if one.g > 0.0 { 0.0 } else { 20_000.0 }),
                };
                let steps = if cut > 0.0 { [one.aim(cut, sr, buf.len()), two.aim(cut, sr, buf.len())] } else { [0.0; 2] };
                let was = blend.unwrap_or(to);
                *blend = Some(to);
                let part = 1.0 / buf.len().max(1) as f64;
                for (i, s) in buf.iter_mut().enumerate() {
                    let t = (i + 1) as f64 * part;
                    let w: [f64; 3] = std::array::from_fn(|j| was[j] + (to[j] - was[j]) * t);
                    let mut y = *s as f64;
                    for (stage, step) in [&mut *one, &mut *two].into_iter().zip(steps).take(if steep { 2 } else { 1 }) {
                        let [lp, _, hp] = stage.next(y, step, 1.0 / 0.707);
                        y = w[0] * lp + w[1] * hp + w[2] * y;
                    }
                    *s = y as f32;
                }
            }
            6 => {
                let fb = comb_feedback(res);
                let line = &mut self.comb[c];
                let len = line.len();
                if len < 4 {
                    return;
                }
                let to = (sr / f.max(20.0)).clamp(1.0, (len - 2) as f32);
                // (the read glides there, at most two samples a sample: jumped to, it crackled as the
                // frequency moved - #1602)
                let mut d = if self.comb_d[c] > 0.0 { self.comb_d[c] } else { to };
                let step = ((to - d) / buf.len().max(1) as f32).clamp(-2.0, 2.0);
                let mut pos = self.comb_pos[c] % len;
                for s in buf.iter_mut() {
                    d = (d + step).max(1.0);
                    // the line read d samples back (between two samples: in between)
                    let rp = pos as f32 + len as f32 - d;
                    let (i0, fr) = (rp.floor() as usize % len, rp.fract());
                    let past = line[i0] * (1.0 - fr) + line[(i0 + 1) % len] * fr;
                    let y = *s + fb * past;
                    line[pos] = y;
                    pos = (pos + 1) % len;
                    *s = y * (1.0 - fb);
                }
                (self.comb_pos[c], self.comb_d[c]) = (pos, d);
            }
            7 => {
                let step = (f * 2.0 / sr).min(1.0);
                for s in buf {
                    self.hold_ph[c] += step;
                    if self.hold_ph[c] >= 1.0 {
                        self.hold_ph[c] -= 1.0;
                        self.hold[c] = *s;
                    }
                    *s = self.hold[c];
                }
            }
            8 => {
                let [notch, one, two] = &mut self.swept[c];
                let k = 1.0 / q as f64;
                let (step, low) = (notch.aim(f, sr, buf.len()), [one.aim(f * 2.0, sr, buf.len()), two.aim(f * 2.0, sr, buf.len())]);
                for s in buf {
                    let x = *s as f64;
                    let mut y = x - k * notch.next(x, step, k)[1];
                    for (stage, step) in [&mut *one, &mut *two].into_iter().zip(low).take(if steep { 2 } else { 1 }) {
                        y = stage.next(y, step, 1.0 / 0.707)[0];
                    }
                    *s = y as f32;
                }
            }
            _ => {
                let (f1, f2) = vowel_formants(morph, f);
                let k = 1.0 / (4.0 + res as f64 / 100.0 * 12.0);
                let [one, two, _] = &mut self.swept[c];
                let steps = (one.aim(f1, sr, buf.len()), two.aim(f2, sr, buf.len()));
                for s in buf {
                    let x = *s as f64;
                    *s = (k * (one.next(x, steps.0, k)[1] + 0.7 * two.next(x, steps.1, k)[1])) as f32;
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Stereo Utility

static UT_PARAMS: [ParamInfo; 8] = [
    lin("gain", "Gain", -35.0, 35.0, 0.0, Unit::Db),
    lin("width", "Width", 0.0, 400.0, 100.0, Unit::Percent),
    lin("balance", "Balance", -50.0, 50.0, 0.0, Unit::None),
    toggle("mono", "Mono", false),
    toggle("bass_mono", "Bass Mono", false),
    log("bass_freq", "Bass Freq", 50.0, 500.0, 120.0, Unit::Hz),
    toggle("phase_l", "Invert L", false),
    toggle("phase_r", "Invert R", false),
];
pub static UTILITY_INFO: PluginInfo = PluginInfo {
    id: "stereo_utility",
    name: "Stereo Utility",
    short_name: "Utility",
    category: Category::Other,
    params: &UT_PARAMS,
    is_instrument: false,
    audiosuite: false,
};

struct Utility {
    p: Params,
    sr: f32,
    hp: Biquad,
}

impl Plugin for Utility {
    plugin_basics!(UTILITY_INFO);
    fn prepare(&mut self, sr: f32, _max: usize, _ch: usize) {
        self.sr = sr.max(8000.0);
        self.reset();
    }
    fn reset(&mut self) {
        self.hp.reset();
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        if io.len() < 2 {
            return;
        }
        let n = io[0].len().min(io[1].len()).min(frames);
        let g = db_to_gain(self.p.g(0));
        let width = if self.p.g(3) >= 0.5 { 0.0 } else { self.p.g(1) / 100.0 };
        let bal = self.p.g(2) / 50.0;
        // (the mixer's balance law - craft-libs' `PanLaw::Zero`)
        let (bl, br) = crate::engine::pan_gains(bal);
        let bass_mono = self.p.g(4) >= 0.5;
        if bass_mono {
            self.hp.set(FilterType::HighPass, self.p.g(5), 0.707, 0.0, self.sr);
        }
        let il = if self.p.g(6) >= 0.5 { -1.0 } else { 1.0 };
        let ir = if self.p.g(7) >= 0.5 { -1.0 } else { 1.0 };
        let (a, b) = io.split_at_mut(1);
        for k in 0..n {
            let (l, r) = (a[0][k] * il, b[0][k] * ir);
            let m = (l + r) * 0.5;
            let mut s = (l - r) * 0.5 * width;
            if bass_mono {
                // the side without its bass, as the Stereo Widener's (a low-passed copy taken off
                // it was turned in phase and hardly cancelled anything - #1111)
                s = self.hp.process_sample(s);
            }
            a[0][k] = (m + s) * g * bl;
            b[0][k] = (m - s) * g * br;
        }
    }
}

// ------------------------------------------------------------------ Tempo Echo

/// How the echo moves to a new delay time: glide there (the repeats bend in pitch, like tape),
/// cross-fade to it, or jump straight there.
pub const ECHO_TRANSITIONS: &[&str] = &["Repitch", "Fade", "Jump"];

static ECHO_PARAMS: [ParamInfo; 15] = [
    toggle("sync", "Sync", true),
    choice("sync_l", "Time L", SYNC_NAMES, 5),
    choice("sync_r", "Time R", SYNC_NAMES, 7),
    log("time_l", "Time L ms", 1.0, 2000.0, 250.0, Unit::Ms),
    log("time_r", "Time R ms", 1.0, 2000.0, 375.0, Unit::Ms),
    toggle("link", "Link", false),
    lin("feedback", "Feedback", 0.0, 95.0, 45.0, Unit::Percent),
    toggle("ping_pong", "Ping Pong", false),
    log("hp", "Filter Low", 20.0, 2000.0, 150.0, Unit::Hz),
    log("lp", "Filter High", 500.0, 20000.0, 7000.0, Unit::Hz),
    lin("mod", "Wobble", 0.0, 100.0, 0.0, Unit::Percent),
    lin("width", "Stereo", 0.0, 100.0, 100.0, Unit::Percent),
    lin("mix", "Dry/Wet", 0.0, 100.0, 35.0, Unit::Percent),
    // (after the others, so Sets saved before still load)
    choice("transition", "Transition", ECHO_TRANSITIONS, 0),
    toggle("freeze", "Freeze", false),
];
pub static ECHO_INFO: PluginInfo = PluginInfo {
    id: "tempo_echo",
    name: "Tempo Echo",
    short_name: "Echo",
    category: Category::Delay,
    params: &ECHO_PARAMS,
    is_instrument: false,
    audiosuite: false,
};

struct Echo {
    p: Params,
    sr: f32,
    buf: [Vec<f32>; 2],
    w: usize,
    hp: [Biquad; 2],
    lp: [Biquad; 2],
    tempo: f64,
    bars: Bars,
    mphase: f32,
    /// how far back each side reads (in f64: its glide to a long time stopped some samples short of
    /// it - #1605)
    cur: [f64; 2],
    /// Fade transition: the delay being faded away from, and how far the fade has got (1 = done)
    fade_from: [f64; 2],
    fade_t: [f32; 2],
    /// Whether Wobble moves the read (1) or it stands still for Freeze (0), and the same of the read
    /// faded away from
    sway: [f32; 2],
    fade_sway: [f32; 2],
}

impl Echo {
    /// One read of channel `c`'s line `d` samples back (between samples, straight lines).
    fn read(&self, c: usize, d: f64) -> f32 {
        let len = self.buf[c].len();
        // (within the line: a time and wobble past its end would read near the write head)
        let d = d.clamp(1.0, len as f64 - 2.0);
        // (the whole samples in integers, only the fraction in f32: worked out as one f32 the
        // position lost its fraction on a long line - at 192 kHz whole samples only, so Wobble
        // and glides moved in steps - #831)
        let (i0, fr) = read_at(self.w, len, d);
        let a = self.buf[c][i0];
        let b = self.buf[c][(i0 + 1) % len];
        a + (b - a) * fr
    }
}

/// How long the Tempo Echo's line is, in seconds (two bars of 4/4 at 20 BPM are 24), and the longest
/// synced time read from it: as much less as Wobble moves the read, 4 ms, and a few samples (one that
/// still fitted was halved - #1885).
const ECHO_LINE: f64 = 24.5;
const ECHO_LONGEST: f64 = ECHO_LINE - 0.005;

/// A synced time of `secs` seconds as long as fits in `most`: halved until it does, so it stays on the
/// beat. (Cut short, two bars of 7/4 at 30 BPM came three and a half seconds early - #1797.)
pub(crate) fn fits(mut secs: f64, most: f64) -> f64 {
    while secs > most {
        secs /= 2.0;
    }
    secs
}

/// The Echo's left and right times in ms from its settings `p` at `tempo` with bars like `bars`
/// (synced: its beat choices, each as long as its line holds: `fits`; linked: the left time on both
/// sides).
pub fn echo_times(p: &[f32], tempo: f64, bars: Bars) -> (f32, f32) {
    if p[0] >= 0.5 {
        let b = |i: f32| bars.sync(i).0;
        let ms = |i: f32| (fits(b(i) * 60.0 / tempo, ECHO_LONGEST) * 1000.0) as f32;
        let l = ms(p[1]);
        let r = if p[5] >= 0.5 { l } else { ms(p[2]) };
        (l, r)
    } else {
        (p[3], if p[5] >= 0.5 { p[3] } else { p[4] })
    }
}

impl Plugin for Echo {
    plugin_basics!(ECHO_INFO);
    fn prepare(&mut self, sr: f32, _max: usize, _ch: usize) {
        self.sr = sr.max(8000.0);
        // (long enough for the longest synced time - 8 beats - at the slowest tempo, 20 BPM,
        // plus the wobble: a 2-bar echo below about 107 BPM was cut short)
        let len = (self.sr as f64 * ECHO_LINE) as usize;
        self.buf = [vec![0.0; len], vec![0.0; len]];
        self.w = 0;
        self.cur = [0.0; 2];
    }
    fn reset(&mut self) {
        for b in &mut self.buf {
            b.fill(0.0);
        }
        for f in self.hp.iter_mut().chain(self.lp.iter_mut()) {
            f.reset();
        }
    }
    /// Its longest time (a synced echo can be 24 s): no repeat is lost to the engine resting it
    /// between repeats (#203).
    fn tail_samples(&self) -> usize {
        self.buf[0].len().max((self.sr * 4.0) as usize)
    }
    fn set_transport(&mut self, t: &Transport) {
        self.tempo = t.tempo.max(1.0);
        self.bars = Bars::at(t);
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        if io.len() < 2 || self.buf[0].is_empty() {
            return;
        }
        let n = io[0].len().min(io[1].len()).min(frames);
        let len = self.buf[0].len();
        let (tl, tr) = echo_times(&self.p.v, self.tempo, self.bars);
        let target = [tl, tr].map(|t| (t * 0.001 * self.sr).clamp(1.0, len as f32 - 4.0) as f64);
        let fb = self.p.g(6) / 100.0;
        let pp = self.p.g(7) >= 0.5;
        for c in 0..2 {
            self.hp[c].set(FilterType::HighPass, self.p.g(8), 0.707, 0.0, self.sr);
            self.lp[c].set(FilterType::LowPass, self.p.g(9), 0.707, 0.0, self.sr);
        }
        let md = self.p.g(10) / 100.0 * 0.004 * self.sr;
        let width = self.p.g(11) / 100.0;
        let mix = self.p.g(12) / 100.0;
        if self.cur[0] == 0.0 {
            self.cur = target;
            self.fade_t = [1.0; 2];
            self.sway = [1.0; 2];
        }
        let transition = self.p.g(13).round() as usize;
        let freeze = self.p.g(14) >= 0.5;
        let fade_step = 1.0 / (0.06 * self.sr);
        // (Repitch's glide, as quick at every sample rate - #1706)
        let glide = 1.0 - 0.9995f64.powf(48_000.0 / self.sr as f64);
        for k in 0..n {
            let x = [io[0][k], io[1][k]];
            let m = (self.mphase * std::f32::consts::TAU).sin() * md;
            self.mphase = crate::inst::fr(self.mphase + 0.7 / self.sr);
            let mut wet = [0.0f32; 2];
            let mut raw = [0.0f32; 2];
            for c in 0..2 {
                // Freeze: a whole number of samples, without Wobble, so each pass is the last one
                // exactly - read between samples and written back, it lost its highs pass by pass
                // (#1362). Faded over to, and back.
                let whole = target[c].round();
                let gliding = transition == 0 && (whole - self.cur[c]).abs() > 4.0;
                if self.fade_t[c] >= 1.0 && (if freeze { !gliding && (self.cur[c] != whole || self.sway[c] > 0.0) } else { self.sway[c] == 0.0 }) {
                    self.fade_from[c] = self.cur[c];
                    self.fade_sway[c] = self.sway[c];
                    self.fade_t[c] = 0.0;
                    self.sway[c] = if freeze { 0.0 } else { 1.0 };
                    if freeze {
                        self.cur[c] = whole;
                    }
                }
                match transition {
                    // (frozen, the glide to a new time only: the last of the way is a fade, above)
                    _ if freeze && !gliding => {}
                    // Jump: straight to the new time
                    2 => self.cur[c] = target[c],
                    // Fade: a new time starts a short cross-fade from the old one
                    1 => {
                        if (target[c] - self.cur[c]).abs() > 0.5 && self.fade_t[c] >= 1.0 {
                            self.fade_from[c] = self.cur[c];
                            self.fade_sway[c] = self.sway[c];
                            self.cur[c] = target[c];
                            self.fade_t[c] = 0.0;
                        }
                    }
                    // Repitch: glide there
                    _ => self.cur[c] += (target[c] - self.cur[c]) * glide,
                }
                let wob = if c == 0 { m } else { -m };
                let mut v = self.read(c, self.cur[c] + (wob * self.sway[c]) as f64);
                if self.fade_t[c] < 1.0 {
                    let old = self.read(c, self.fade_from[c] + (wob * self.fade_sway[c]) as f64);
                    v = old + (v - old) * self.fade_t[c];
                    self.fade_t[c] = (self.fade_t[c] + fade_step).min(1.0);
                }
                raw[c] = v;
                wet[c] = self.lp[c].process_sample(self.hp[c].process_sample(v));
            }
            if freeze {
                // Freeze: the line keeps playing what it holds, round and round; nothing new
                // goes in
                self.buf[0][self.w] = raw[0];
                self.buf[1][self.w] = raw[1];
            } else if pp {
                let mono_in = (x[0] + x[1]) * 0.5;
                self.buf[0][self.w] = mono_in + wet[1] * fb;
                self.buf[1][self.w] = wet[0] * fb;
            } else {
                self.buf[0][self.w] = x[0] + wet[0] * fb;
                self.buf[1][self.w] = x[1] + wet[1] * fb;
            }
            self.w = (self.w + 1) % len;
            let mid = (wet[0] + wet[1]) * 0.5;
            let side = (wet[0] - wet[1]) * 0.5 * width;
            io[0][k] = x[0] * (1.0 - mix) + (mid + side) * mix;
            io[1][k] = x[1] * (1.0 - mix) + (mid - side) * mix;
        }
    }
}

// ------------------------------------------------------------------ Spectrum (analysis only)

static SPEC_PARAMS: [ParamInfo; 2] = [
    lin("floor", "Range", -120.0, -30.0, -84.0, Unit::Db),
    lin("smooth", "Average", 0.0, 95.0, 60.0, Unit::Percent),
];
pub static SPECTRUM_INFO: PluginInfo = PluginInfo {
    id: "spectrum",
    name: "Spectrum Analyzer",
    short_name: "Spectrum",
    category: Category::Other,
    params: &SPEC_PARAMS,
    is_instrument: false,
    audiosuite: false,
};

struct Spectrum {
    p: Params,
}
impl Plugin for Spectrum {
    plugin_basics!(SPECTRUM_INFO);
    fn prepare(&mut self, _sr: f32, _m: usize, _c: usize) {}
    fn reset(&mut self) {}
    fn process(&mut self, _io: &mut [Vec<f32>], _frames: usize) {}
}

// ------------------------------------------------------------------ MIDI effects
// They sit before the instrument and reshape the notes on their way in. The audio
// `process` does nothing; the engine calls `crate::engine` note transforms with their params.

/// What Pitch does with notes outside its key range.
pub const RANGE_MODES: &[&str] = &["Let Through", "Drop", "Fold In"];
static MPITCH_PARAMS: [ParamInfo; 4] = [
    lin("semi", "Pitch", -48.0, 48.0, 0.0, Unit::Semitones),
    lin("lowest", "Lowest", 0.0, 127.0, 0.0, Unit::None),
    lin("highest", "Highest", 0.0, 127.0, 127.0, Unit::None),
    choice("range_mode", "Out of Range", RANGE_MODES, 0),
];
pub static MIDI_PITCH_INFO: PluginInfo = PluginInfo { id: "midi_pitch", name: "Pitch", short_name: "Pitch", category: Category::Other, params: &MPITCH_PARAMS, is_instrument: false, audiosuite: false };

/// Chord's types: Manual uses the six shifts; the others stack their own intervals.
pub const CHORD_TYPES: &[&str] = &["Manual", "Major", "Minor", "Seventh", "Major 7", "Minor 7", "Sus 2", "Sus 4", "Power", "Diminished", "Augmented", "Add 9", "Octaves"];
/// The intervals each chord type adds above the played note (index as CHORD_TYPES).
pub const CHORD_SHAPES: &[&[i32]] = &[&[], &[4, 7], &[3, 7], &[4, 7, 10], &[4, 7, 11], &[3, 7, 10], &[2, 7], &[5, 7], &[7, 12], &[3, 6], &[4, 8], &[4, 7, 14], &[12, -12]];
static MCHORD_PARAMS: [ParamInfo; 8] = [
    lin("s1", "Shift 1", -36.0, 36.0, 4.0, Unit::Semitones),
    lin("s2", "Shift 2", -36.0, 36.0, 7.0, Unit::Semitones),
    lin("s3", "Shift 3", -36.0, 36.0, 0.0, Unit::Semitones),
    lin("vel", "Velocity", 1.0, 200.0, 100.0, Unit::Percent),
    lin("s4", "Shift 4", -36.0, 36.0, 0.0, Unit::Semitones),
    lin("s5", "Shift 5", -36.0, 36.0, 0.0, Unit::Semitones),
    lin("s6", "Shift 6", -36.0, 36.0, 0.0, Unit::Semitones),
    choice("type", "Chord Type", CHORD_TYPES, 0),
];
pub static MIDI_CHORD_INFO: PluginInfo = PluginInfo { id: "midi_chord", name: "Chord", short_name: "Chord", category: Category::Other, params: &MCHORD_PARAMS, is_instrument: false, audiosuite: false };

/// Velocity's modes: Scale spreads the input range over the output range, Clip holds
/// velocities inside the input range first, Gate lets through only notes inside it, Fixed
/// plays every note at one velocity.
pub const VEL_MODES: &[&str] = &["Scale", "Clip", "Gate", "Fixed"];
static MVEL_PARAMS: [ParamInfo; 8] = [
    lin("lo", "Out Low", 1.0, 127.0, 1.0, Unit::None),
    lin("hi", "Out High", 1.0, 127.0, 127.0, Unit::None),
    lin("random", "Random", 0.0, 64.0, 0.0, Unit::None),
    choice("mode", "Mode", VEL_MODES, 0),
    lin("in_lo", "In Low", 1.0, 127.0, 1.0, Unit::None),
    lin("in_hi", "In High", 1.0, 127.0, 127.0, Unit::None),
    lin("drive", "Curve", -100.0, 100.0, 0.0, Unit::Percent),
    lin("fixed", "Fixed", 1.0, 127.0, 100.0, Unit::None),
];
pub static MIDI_VELOCITY_INFO: PluginInfo = PluginInfo { id: "midi_velocity", name: "Velocity", short_name: "Velocity", category: Category::Other, params: &MVEL_PARAMS, is_instrument: false, audiosuite: false };

/// MIDI Monitor: the notes pass through unchanged; its display lists what goes by.
static MMON_PARAMS: [ParamInfo; 1] = [toggle("hold", "Hold", false)];
static MCC_PARAMS: [ParamInfo; 7] = [
    lin("modwheel", "Mod Wheel", 0.0, 127.0, 0.0, Unit::None),
    lin("bend", "Pitch Bend", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pressure", "Pressure", 0.0, 127.0, 0.0, Unit::None),
    lin("cc_a", "CC A", 0.0, 127.0, 74.0, Unit::None),
    lin("val_a", "Value A", 0.0, 127.0, 64.0, Unit::None),
    lin("cc_b", "CC B", 0.0, 127.0, 71.0, Unit::None),
    lin("val_b", "Value B", 0.0, 127.0, 64.0, Unit::None),
];
/// CC Control: sends the mod wheel, pitch bend, pressure and two chosen controllers to the
/// instrument after it (and to an external synth on MIDI To) whenever they change.
pub static MIDI_CC_INFO: PluginInfo = PluginInfo { id: "midi_cc", name: "CC Control", short_name: "CC Control", category: Category::Other, params: &MCC_PARAMS, is_instrument: false, audiosuite: false };

static MMPE_PARAMS: [ParamInfo; 5] = [
    lin("bend_amt", "Bend", 0.0, 200.0, 100.0, Unit::Percent),
    lin("slide_amt", "Slide", 0.0, 200.0, 100.0, Unit::Percent),
    lin("slide_curve", "Slide Curve", -100.0, 100.0, 0.0, Unit::Percent),
    lin("press_amt", "Pressure", 0.0, 200.0, 100.0, Unit::Percent),
    lin("press_curve", "Pressure Curve", -100.0, 100.0, 0.0, Unit::Percent),
];
/// MPE Control: shapes the expression that reaches the instrument after it - how far pitch
/// bend, slide (CC 74) and pressure go, and the curve of slide and pressure.
pub static MIDI_MPE_INFO: PluginInfo = PluginInfo { id: "midi_mpe", name: "MPE Control", short_name: "MPE Control", category: Category::Other, params: &MMPE_PARAMS, is_instrument: false, audiosuite: false };

/// The output and input pairs the External Audio Effect offers.
pub const EXT_TO: &[&str] = &["1/2", "3/4", "5/6", "7/8"];
pub const EXT_FROM: &[&str] = &["1/2", "1", "2"];
static EXTFX_PARAMS: [ParamInfo; 5] = [
    choice("to", "Audio To", EXT_TO, 1),
    choice("from", "Audio From", EXT_FROM, 0),
    lin("gain", "Gain", -24.0, 24.0, 0.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
    // the outboard gear's own delay, on top of the sound card's round trip (which AbleCraft
    // measures): Delay Compensation lines the other tracks up with both
    lin("latency", "Hardware Latency", 0.0, 100.0, 0.0, Unit::Ms),
];
/// The MIDI outputs and channels the External Instrument offers (ports in the order Settings >
/// Link, Tempo & MIDI lists them).
pub const EXT_PORTS: &[&str] = &["Port 1", "Port 2", "Port 3", "Port 4", "Port 5", "Port 6", "Port 7", "Port 8"];
pub const EXT_CHANNELS: &[&str] = &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16"];
static EXTINST_PARAMS: [ParamInfo; 5] = [
    choice("port", "MIDI To", EXT_PORTS, 0),
    choice("channel", "Channel", EXT_CHANNELS, 0),
    choice("from", "Audio From", EXT_FROM, 0),
    lin("gain", "Gain", -24.0, 24.0, 0.0, Unit::Db),
    // the synth's own delay, on top of the sound card's round trip (which AbleCraft measures)
    lin("latency", "Hardware Latency", 0.0, 100.0, 0.0, Unit::Ms),
];
/// External Instrument: plays a hardware synth - the track's notes go out of a MIDI port on a
/// channel, and the synth's sound comes back in through the sound card's inputs, lined up by
/// Delay Compensation with its Hardware Latency.
pub static EXT_INST_INFO: PluginInfo = PluginInfo { id: "ext_inst", name: "External Instrument", short_name: "Ext. Instr", category: Category::Instrument, params: &EXTINST_PARAMS, is_instrument: true, audiosuite: false };

/// Whether a device can sit in a rack's or drum kit's chain: not the External Audio Effect or
/// External Instrument, which reach the sound card only as a track's own devices - in a chain
/// they did nothing (#596) - nor a modulator, which runs only there too (#1615).
pub fn chain_ok(kind: &str) -> bool {
    !matches!(kind, "ext_fx" | "ext_inst") && !is_modulator(kind)
}

/// External Audio Effect: sends the track's sound out of a pair of the sound card's outputs to
/// an outboard effect and brings it back in through its inputs.
pub static EXT_FX_INFO: PluginInfo = PluginInfo { id: "ext_fx", name: "External Audio Effect", short_name: "Ext. Effect", category: Category::Other, params: &EXTFX_PARAMS, is_instrument: false, audiosuite: false };

pub static MIDI_MONITOR_INFO: PluginInfo = PluginInfo { id: "midi_monitor", name: "MIDI Monitor", short_name: "Monitor", category: Category::Other, params: &MMON_PARAMS, is_instrument: false, audiosuite: false };

/// Which way Scale moves a note that isn't in the scale.
pub const SNAP_DIRS: &[&str] = &["Nearest", "Up", "Down"];
static MSCALE_PARAMS: [ParamInfo; 5] = [
    lin("transpose", "Transpose", -24.0, 24.0, 0.0, Unit::Semitones),
    toggle("own", "Own Scale", false),
    choice("root", "Root", &crate::model::NOTE_NAMES, 0),
    choice("scale", "Scale", SCALE_NAMES, 0),
    choice("dir", "Snap", SNAP_DIRS, 0),
];
/// The scale names, for Scale's own scale (as the Set's scale chooser lists them).
pub const SCALE_NAMES: &[&str] = &["Major", "Minor", "Dorian", "Phrygian", "Lydian", "Mixolydian", "Harmonic Minor", "Minor Blues", "Major Pentatonic", "Minor Pentatonic", "Locrian", "Whole Tone", "Half-whole Dim.", "Whole-half Dim.", "Harmonic Major", "Dorian #4", "Phrygian Dominant", "Melodic Minor", "Lydian Augmented", "Lydian Dominant", "Super Locrian", "8-Tone Spanish", "Bhairav", "Hungarian Minor", "Hirajoshi", "In-Sen", "Iwato", "Kumoi", "Pelog Selisir", "Pelog Tembung", "Chromatic"];
pub static MIDI_SCALE_INFO: PluginInfo = PluginInfo { id: "midi_scale", name: "Scale", short_name: "Scale", category: Category::Other, params: &MSCALE_PARAMS, is_instrument: false, audiosuite: false };

// ---- stateful MIDI effects (the engine keeps their timing and held notes)

pub const ARP_STYLES: &[&str] = &["Up", "Down", "Up & Down", "Random", "As Played", "Down & Up", "Converge", "Diverge", "Chord", "Pinky Up", "Thumb Up"];
/// When the Arpeggiator starts its pattern again: never, on each new note, on each beat.
pub const ARP_RETRIG: &[&str] = &["Off", "Note", "Beat"];
static MARP_PARAMS: [ParamInfo; 9] = [
    choice("style", "Style", ARP_STYLES, 0),
    choice("rate", "Rate", SYNC_NAMES, 2),
    lin("gate", "Gate", 10.0, 200.0, 60.0, Unit::Percent),
    lin("octaves", "Steps", 1.0, 8.0, 1.0, Unit::None),
    toggle("hold_vel", "Played Velocity", true),
    lin("distance", "Distance", -24.0, 24.0, 12.0, Unit::Semitones),
    lin("decay", "Velocity Decay", 0.0, 100.0, 0.0, Unit::Percent),
    choice("retrig", "Retrigger", ARP_RETRIG, 0),
    lin("swing", "Swing", 0.0, 75.0, 0.0, Unit::Percent),
];
pub static MIDI_ARP_INFO: PluginInfo = PluginInfo { id: "midi_arp", name: "Arpeggiator", short_name: "Arp", category: Category::Other, params: &MARP_PARAMS, is_instrument: false, audiosuite: false };

/// When Note Duration plays a note: as the key goes down, or as it comes up.
pub const LEN_TRIGGERS: &[&str] = &["Key Down", "Key Up"];
static MLEN_PARAMS: [ParamInfo; 4] = [
    toggle("sync", "Sync", false),
    choice("rate", "Sync Length", SYNC_NAMES, 5),
    log("length", "Length", 10.0, 4000.0, 250.0, Unit::Ms),
    choice("trigger", "Trigger", LEN_TRIGGERS, 0),
];
pub static MIDI_LENGTH_INFO: PluginInfo = PluginInfo { id: "midi_length", name: "Note Duration", short_name: "Duration", category: Category::Other, params: &MLEN_PARAMS, is_instrument: false, audiosuite: false };

static MECHO_PARAMS: [ParamInfo; 6] = [
    choice("rate", "Time", SYNC_NAMES, 5),
    lin("feedback", "Feedback", 0.0, 100.0, 60.0, Unit::Percent),
    lin("repeats", "Repeats", 1.0, 8.0, 3.0, Unit::None),
    lin("pitch", "Pitch Step", -12.0, 12.0, 0.0, Unit::Semitones),
    toggle("sync", "Sync", true),
    log("time_ms", "Time (ms)", 10.0, 2000.0, 250.0, Unit::Ms),
];
pub static MIDI_ECHO_INFO: PluginInfo = PluginInfo { id: "midi_echo", name: "MIDI Echo", short_name: "MEcho", category: Category::Other, params: &MECHO_PARAMS, is_instrument: false, audiosuite: false };

/// How the Pitch Randomizer picks: at random, or one after another (Alternate).
pub const RAND_MODES: &[&str] = &["Random", "Alternate"];
/// Which way it moves notes.
pub const RAND_SIGNS: &[&str] = &["Up", "Down", "Both"];
static MRAND_PARAMS: [ParamInfo; 5] = [
    lin("chance", "Chance", 0.0, 100.0, 50.0, Unit::Percent),
    lin("choices", "Choices", 1.0, 24.0, 4.0, Unit::None),
    lin("step", "Step", 1.0, 12.0, 1.0, Unit::Semitones),
    choice("mode", "Mode", RAND_MODES, 0),
    choice("sign", "Direction", RAND_SIGNS, 0),
];
pub static MIDI_RANDOM_INFO: PluginInfo = PluginInfo { id: "midi_random", name: "Pitch Randomizer", short_name: "Random", category: Category::Other, params: &MRAND_PARAMS, is_instrument: false, audiosuite: false };

struct MidiFx {
    p: Params,
}
impl Plugin for MidiFx {
    fn info(&self) -> &'static PluginInfo {
        self.p.info
    }
    fn prepare(&mut self, _sr: f32, _m: usize, _c: usize) {}
    fn reset(&mut self) {}
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        self.p.set(id, v)
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.p.get(id)
    }
    fn process(&mut self, _io: &mut [Vec<f32>], _frames: usize) {}
}

/// Modulator devices (the browser's Modulators section): they move another device's control.
pub fn is_modulator(kind: &str) -> bool {
    kind.starts_with("mod_") && kind != "mod_delay"
}

pub fn modulators() -> Vec<&'static PluginInfo> {
    OWN.iter().copied().filter(|i| is_modulator(i.id)).collect()
}

pub fn is_midi_fx(kind: &str) -> bool {
    kind.starts_with("midi_")
}

pub fn midi_effects() -> Vec<&'static PluginInfo> {
    vec![
        &MIDI_ARP_INFO,
        &crate::fx5::MIDI_BOUNCE_INFO,
        &MIDI_CC_INFO,
        &MIDI_CHORD_INFO,
        &crate::fx5::MIDI_HUMANIZE_INFO,
        &crate::fx5::MIDI_LATCH_INFO,
        &MIDI_ECHO_INFO,
        &MIDI_LENGTH_INFO,
        &MIDI_MONITOR_INFO,
        &MIDI_MPE_INFO,
        &crate::fx5::MIDI_CHANCE_INFO,
        &crate::fx5::MIDI_REPEAT_INFO,
        &MIDI_PITCH_INFO,
        &MIDI_RANDOM_INFO,
        &MIDI_SCALE_INFO,
        &crate::fx5::MIDI_STRUM_INFO,
        &MIDI_VELOCITY_INFO,
    ]
}

// ------------------------------------------------------------------ Drum Sampler Kit
// A 16-pad sample player for drum kits (.ackit files). Pad 1 is note 36 (C1), like the usual
// drum-pad layout; each pad plays its sample once, whole, on every hit. The host hands it a
// pad's sample by setting the hidden "target_pad" value and then calling `set_sample`.

/// A drum kit has a pad for every MIDI note (pad = note), shown 16 at a time in banks.
pub const KIT_PADS: usize = 128;
pub const KIT_BASE_NOTE: u8 = 0;
/// The most macro mappings a kit takes: every control of every pad on every macro.
const KIT_MAPS_MAX: usize = 8 * KIT_PADS * 3;
/// The first pad the kit shows when made (C1, where kits usually start).
pub const KIT_FIRST_SHOWN: u8 = 36;

static KIT_PARAMS: [ParamInfo; 12] = [
    lin("level", "Volume", -36.0, 6.0, -3.0, Unit::Db),
    lin("tune", "Transpose", -24.0, 24.0, 0.0, Unit::Semitones),
    lin("vel", "Vel Sens", 0.0, 100.0, 60.0, Unit::Percent),
    toggle("choke", "Hat Choke", true),
    // macros: each moves the pad controls mapped to it (right-click a pad's Volume, Pan or
    // Transpose in the pad panel)
    lin("macro1", "Macro 1", 0.0, 127.0, 0.0, Unit::None),
    lin("macro2", "Macro 2", 0.0, 127.0, 0.0, Unit::None),
    lin("macro3", "Macro 3", 0.0, 127.0, 0.0, Unit::None),
    lin("macro4", "Macro 4", 0.0, 127.0, 0.0, Unit::None),
    lin("macro5", "Macro 5", 0.0, 127.0, 0.0, Unit::None),
    lin("macro6", "Macro 6", 0.0, 127.0, 0.0, Unit::None),
    lin("macro7", "Macro 7", 0.0, 127.0, 0.0, Unit::None),
    lin("macro8", "Macro 8", 0.0, 127.0, 0.0, Unit::None),
];

/// A kit pad control a macro can move (index into this): its range.
pub const KIT_PAD_CONTROLS: [(&str, f32, f32); 3] = [("Volume", -36.0, 12.0), ("Pan", -1.0, 1.0), ("Transpose", -24.0, 24.0)];

/// A pad's mixing with the kit's macros applied: each mapping (pad = `chain`, control =
/// `param`: 0 volume, 1 pan, 2 transpose) sets its control across `lo..hi` of the control's
/// range as its macro turns.
#[cfg(test)]
pub fn kit_pad_mix(d: &crate::model::Device, pad: usize) -> crate::model::PadMix {
    let mut m = d.pad_mix.get(pad).copied().unwrap_or_default();
    for mm in d.macro_maps.iter().filter(|mm| mm.chain == pad) {
        let Some(&(_, lo, hi)) = KIT_PAD_CONTROLS.get(mm.param) else { continue };
        let t = (d.get(&format!("macro{}", mm.mac + 1)).unwrap_or(0.0) / 127.0).clamp(0.0, 1.0);
        let v = lo + (hi - lo) * (mm.lo + (mm.hi - mm.lo) * t);
        match mm.param {
            0 => m.vol = v,
            1 => m.pan = v,
            _ => m.tune = v.round(),
        }
    }
    m
}
pub static DRUM_KIT_INFO: PluginInfo = PluginInfo {
    id: "drum_kit",
    name: "Drum Sampler Kit",
    short_name: "Kit",
    category: Category::Instrument,
    params: &KIT_PARAMS,
    is_instrument: true,
    audiosuite: false,
};

#[derive(Clone, Copy, Default)]
struct KitVoice {
    pad: usize,
    /// Position in source frames; below zero counts down output frames until the hit starts.
    pos: f64,
    gain: f32,
    on: bool,
    /// Cut (choked, a hat closed on it, Stop): how many frames until it starts to fade, and how
    /// loud it still is, going to nothing over `KIT_CUT_MS`. Off at once, it clicked (#1117).
    cut: Option<(usize, f32)>,
}

/// How long a cut kit voice takes to fade, in ms.
const KIT_CUT_MS: f32 = 4.0;
/// How many hits a kit plays at once, and how many more fade out as newer ones take their places.
const KIT_VOICES: usize = 32;
const KIT_FADING: usize = 8;

impl KitVoice {
    /// Lets it fade, from `at` frames into the next block (sooner when it was cut already).
    fn cut_at(&mut self, at: usize) {
        self.cut = Some(match self.cut {
            Some((was, level)) => (was.min(at), level),
            None => (at, 1.0),
        });
    }
}

/// One pad's mixing inside the kit: gain, pan (-1..1), mute, solo, choke group, tuning.
#[derive(Clone, Copy)]
struct PadState {
    gain: f32,
    pan: f32,
    mute: bool,
    solo: bool,
    choke: u8,
    tune: f32,
}
impl Default for PadState {
    fn default() -> Self {
        Self { gain: 1.0, pan: 0.0, mute: false, solo: false, choke: 0, tune: 0.0 }
    }
}

struct KitPlayer {
    p: Params,
    sr: f32,
    pads: [Option<std::sync::Arc<dyn soundcraft_dsp::SampleSource>>; KIT_PADS],
    /// each pad's settings as played (its own, with the macros' moves on top)
    mix: [PadState; KIT_PADS],
    /// each pad's own settings, as set in the kit
    base: [PadState; KIT_PADS],
    /// the macros' mappings (macro, pad, control 0 vol / 1 pan / 2 tune, lo, hi), and the one
    /// being handed over
    maps: Vec<(u8, usize, usize, f32, f32)>,
    staged: (u8, usize, usize, f32, f32),
    /// Mappings handed over since the macros were last applied: applied once, at the next
    /// `process`, not after each push - every push walked every mapping so far (#391).
    maps_due: bool,
    /// per-pad effects: which pads have their own (the host plays those through them), and
    /// what the next block renders (-1 every pad, -2 the pads without their own effects, or
    /// one pad)
    has_fx: [bool; KIT_PADS],
    render_only: i32,
    target: usize,
    /// `KIT_VOICES` playing, then `KIT_FADING` cut off by a newer hit
    voices: [KitVoice; KIT_VOICES + KIT_FADING],
    ages: crate::inst::Ages,
    fades: crate::inst::Ages,
}

impl KitPlayer {
    fn new() -> Self {
        Self { p: Params::new(&DRUM_KIT_INFO), sr: 48000.0, pads: std::array::from_fn(|_| None), mix: [PadState::default(); KIT_PADS], base: [PadState::default(); KIT_PADS], maps: vec![], staged: (0, 0, 0, 0.0, 1.0), maps_due: false, has_fx: [false; KIT_PADS], render_only: -1, target: 0, voices: [KitVoice::default(); KIT_VOICES + KIT_FADING], ages: Default::default(), fades: Default::default() }
    }

    /// The pads' settings as played: their own, then each macro's mapped controls set from it
    /// (so a macro moved by automation or a modulator is heard at once).
    fn apply_macros(&mut self) {
        for &(_, pad, _, _, _) in &self.maps {
            if pad < KIT_PADS {
                self.mix[pad] = self.base[pad];
            }
        }
        for &(mac, pad, ctl, lo, hi) in &self.maps {
            let (Some(&(_, rlo, rhi)), true) = (KIT_PAD_CONTROLS.get(ctl), pad < KIT_PADS) else { continue };
            // (macro1-8 are settings 4-11: read by index, not by a name built each time - #51)
            let m = if (mac as usize) < 8 { self.p.g(4 + mac as usize) } else { 0.0 };
            let t = (m / 127.0).clamp(0.0, 1.0);
            let v = rlo + (rhi - rlo) * (lo + (hi - lo) * t);
            let m = &mut self.mix[pad];
            match ctl {
                0 => m.gain = if v <= -69.9 { 0.0 } else { db_to_gain(v.clamp(-70.0, 12.0)) },
                1 => m.pan = v.clamp(-1.0, 1.0),
                _ => m.tune = v.round().clamp(-48.0, 48.0),
            }
        }
    }
}

impl Plugin for KitPlayer {
    fn info(&self) -> &'static PluginInfo {
        &DRUM_KIT_INFO
    }
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr.max(1.0);
    }
    fn reset(&mut self) {
        self.voices.iter_mut().for_each(|v| v.on = false);
    }
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        if id == "target_pad" {
            self.target = (v.max(0.0) as usize).min(KIT_PADS - 1);
            return true;
        }
        // the macros' mappings, handed over one at a time: map_clear, then for each the map_*
        // values and map_push
        match id {
            "map_clear" => {
                self.maps.clear();
                self.mix = self.base;
                return true;
            }
            "map_mac" => self.staged.0 = v.clamp(0.0, 7.0) as u8,
            "map_pad" => self.staged.1 = (v.max(0.0) as usize).min(KIT_PADS - 1),
            "map_ctl" => self.staged.2 = v.clamp(0.0, 2.0) as usize,
            "map_lo" => self.staged.3 = v.clamp(0.0, 1.0),
            "map_hi" => self.staged.4 = v.clamp(0.0, 1.0),
            "map_push" => {
                // (a kit has 8 macros x 128 pads x 3 controls at most; a Set asking more is
                // cut there - #391)
                if self.maps.len() < KIT_MAPS_MAX {
                    self.maps.push(self.staged);
                }
                self.maps_due = true;
            }
            _ => {}
        }
        match id {
            "render_only" => {
                self.render_only = v.round() as i32;
                return true;
            }
            "pad_fx" => {
                self.has_fx[self.target] = v >= 0.5;
                return true;
            }
            _ => {}
        }
        if id.starts_with("map_") {
            return true;
        }
        // the selected pad's own mixing (set by the host after "target_pad")
        let m = &mut self.base[self.target];
        match id {
            "pad_vol" => m.gain = if v <= -69.9 { 0.0 } else { db_to_gain(v.clamp(-70.0, 12.0)) },
            "pad_pan" => m.pan = v.clamp(-1.0, 1.0),
            "pad_mute" => m.mute = v >= 0.5,
            "pad_solo" => m.solo = v >= 0.5,
            "pad_choke" => m.choke = v.clamp(0.0, 16.0) as u8,
            "pad_tune" => m.tune = v.clamp(-48.0, 48.0),
            _ => {
                let ok = self.p.set(id, v);
                if id.starts_with("macro") && !self.maps.is_empty() {
                    self.apply_macros();
                }
                return ok;
            }
        }
        self.mix[self.target] = self.base[self.target];
        if !self.maps.is_empty() {
            self.apply_macros();
        }
        true
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.p.get(id)
    }
    fn set_sample(&mut self, sample: Option<std::sync::Arc<dyn soundcraft_dsp::SampleSource>>) -> bool {
        let t = self.target;
        for v in self.voices.iter_mut().filter(|v| v.pad == t) {
            v.on = false;
        }
        self.pads[t] = sample;
        true
    }
    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        let Some(pad) = note.checked_sub(KIT_BASE_NOTE).map(|p| p as usize).filter(|p| *p < KIT_PADS) else { return };
        if self.pads[pad].is_none() {
            return;
        }
        // a muted pad is silent; while any pad is soloed only soloed pads play
        let any_solo = self.mix.iter().any(|m| m.solo);
        if self.mix[pad].mute || (any_solo && !self.mix[pad].solo) {
            return;
        }
        // pads in the same choke group cut each other off
        let group = self.mix[pad].choke;
        if group > 0 {
            let mix = self.mix;
            for v in self.voices.iter_mut().filter(|v| v.on && v.pad != pad && mix[v.pad].choke == group) {
                v.cut_at(offset);
            }
        }
        // a closed or pedal hat (F#1 and G#1) cuts a ringing open hat (A#1) - every note has
        // its own pad, so these are the hats' notes
        if self.p.g(3) >= 0.5 && (pad == 42 || pad == 44) {
            for v in self.voices.iter_mut().filter(|v| v.on && v.pad == 46) {
                v.cut_at(offset);
            }
        }
        let sens = self.p.g(2) / 100.0;
        let vel = velocity as f32 / 127.0;
        let gain = 1.0 - sens + sens * vel * vel;
        // (a free voice, else the one started longest ago, as every instrument picks - taken in
        // turn, one just started went while older tails rang on - and it fades out: #1450)
        let (playing, fading) = self.voices.split_at_mut(KIT_VOICES);
        let slot = self.ages.pick(playing.iter().map(|v| v.on));
        if playing[slot].on {
            let k = self.fades.pick(fading.iter().map(|v| v.on));
            fading[k] = playing[slot];
            fading[k].cut_at(offset);
        }
        self.voices[slot] = KitVoice { pad, pos: -(offset as f64), gain, on: true, cut: None };
    }
    /// All Sound Off and All Notes Off: every hit fades out at once, as at Stop (#1451).
    fn midi(&mut self, offset: usize, msg: [u8; 3]) {
        if matches!((msg[0] & 0xF0, msg[1]), (0xB0, 120 | 123)) {
            for v in self.voices.iter_mut().filter(|v| v.on) {
                v.cut_at(offset);
            }
        }
    }
    fn all_notes_off(&mut self) {
        self.midi(0, [0xB0, 123, 0]);
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        if self.maps_due {
            self.maps_due = false;
            self.apply_macros();
        }
        for c in io.iter_mut() {
            let n = frames.min(c.len());
            c[..n].fill(0.0);
        }
        let level = db_to_gain(self.p.g(0));
        let pitch = 2f64.powf(self.p.g(1) as f64 / 12.0);
        let nch = io.len().min(2);
        // (one pad, or the pads without their own effects, when the host asks for them apart)
        let only = self.render_only;
        let has_fx = self.has_fx;
        let wanted = move |pad: usize| match only {
            -1 => true,
            -2 => !has_fx[pad],
            p => p >= 0 && pad == p as usize,
        };
        for v in self.voices.iter_mut().filter(|v| v.on && wanted(v.pad)) {
            let Some(src) = self.pads[v.pad].as_ref() else {
                v.on = false;
                continue;
            };
            let m = self.mix[v.pad];
            let step = src.sample_rate() as f64 / self.sr as f64 * pitch * 2f64.powf(m.tune as f64 / 12.0);
            let l = src.channel(0).unwrap_or(&[]);
            let r = src.channel(1).unwrap_or(l);
            // (each channel read only within its own length: a source's frames() is a promise
            // it may not keep - one giving its first channel's length read past a shorter right
            // channel and panicked on the audio thread - #808)
            let len = src.frames().min(l.len()).min(r.len());
            let g = v.gain * level * m.gain;
            // equal-power pan per pad
            let a = (m.pan + 1.0) * std::f32::consts::FRAC_PI_4;
            let (gl, gr) = (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2);
            let fade = 1.0 / (KIT_CUT_MS * 0.001 * self.sr);
            for i in 0..frames {
                let mut g = g;
                if let Some((wait, level)) = &mut v.cut {
                    if *wait > 0 {
                        *wait -= 1;
                    } else {
                        *level -= fade;
                        if *level <= 0.0 {
                            v.on = false;
                            break;
                        }
                        g *= *level;
                    }
                }
                if v.pos < 0.0 {
                    v.pos += 1.0;
                    continue;
                }
                let idx = v.pos as usize;
                if idx + 1 >= len {
                    v.on = false;
                    break;
                }
                let f = (v.pos - idx as f64) as f32;
                let sl = l[idx] + (l[idx + 1] - l[idx]) * f;
                let sr = r[idx] + (r[idx + 1] - r[idx]) * f;
                if nch > 0 && i < io[0].len() {
                    io[0][i] += sl * g * gl;
                }
                if nch > 1 && i < io[1].len() {
                    io[1][i] += sr * g * gr;
                }
                v.pos += step;
            }
        }
    }
}

// ------------------------------------------------------------------ registry

static OWN: [&PluginInfo; 86] = [
    &crate::fx5::SUR_INFO,
    &crate::cycleblend::CB_INFO, &crate::multisamp::MS_INFO, &EXT_INST_INFO, &crate::drumsamp::DS_INFO, &crate::inst::DUO_INFO,
    &crate::convo::CONV_INFO,
    &crate::fx5::MIDI_BOUNCE_INFO,
    &crate::fx5::TS_INFO, &crate::fx5::FS_INFO, &crate::fx5::WAH_INFO, &crate::fx5::PUMP_INFO, &crate::fx5::SW_INFO,
    &crate::fx5::MIDI_STRUM_INFO, &crate::fx5::MIDI_REPEAT_INFO, &crate::fx5::MIDI_HUMANIZE_INFO, &crate::fx5::MIDI_CHANCE_INFO, &crate::fx5::MIDI_LATCH_INFO,
    &AUTO_FILTER_INFO, &UTILITY_INFO, &ECHO_INFO, &SPECTRUM_INFO, &MIDI_PITCH_INFO, &MIDI_CHORD_INFO, &MIDI_VELOCITY_INFO, &MIDI_SCALE_INFO, &MIDI_MONITOR_INFO, &DRUM_KIT_INFO, &MIDI_ARP_INFO, &MIDI_LENGTH_INFO, &MIDI_ECHO_INFO, &MIDI_RANDOM_INFO,
    &crate::fx2::EQ3_INFO, &crate::fx2::OD_INFO, &crate::fx2::PEDAL_INFO, &crate::fx2::AMP_INFO, &crate::fx2::TUBE_INFO,
    &crate::fx2::DRUMBUS_INFO, &crate::fx2::RES_INFO, &crate::fx2::ERODE_INFO, &crate::fx2::VINYL_INFO,
    &crate::fx3::ALIGN_INFO, &crate::fx3::CAB_INFO, &crate::fx3::TONE_INFO, &crate::fx3::FD_INFO, &crate::fx3::GD_INFO, &crate::fx3::BC_INFO,
    &crate::fx3::MB_INFO, &crate::fx3::BR_INFO,
    &crate::fx4::BODY_INFO, &crate::fx4::TUNER_INFO, &crate::fx4::LOOPER_INFO, &crate::fx4::VOC_INFO, &crate::fx4::DRIVE_INFO, &crate::fx4::DREV_INFO,
    &crate::fx4::MOD_LFO_INFO, &crate::fx4::MOD_ENV_INFO, &crate::fx4::MOD_EXPR_INFO, &crate::fx4::MOD_ENVMIDI_INFO, &crate::fx4::MOD_SHAPER_INFO, &MIDI_CC_INFO, &MIDI_MPE_INFO, &EXT_FX_INFO, &crate::fx4::CHORUS_INFO, &crate::fx4::RACK_INFO, &crate::grain::GRAIN_PLAYER_INFO, &crate::grain::GRAIN_CLOUD_INFO, &crate::grain::GRAIN_STREAM_INFO, &crate::grain::GRAIN_STUDIO_INFO,
    &crate::fx4::SPT_INFO, &crate::fx4::SPB_INFO, &crate::fx4::SPR_INFO, &crate::fx4::BS_INFO, &crate::fx4::SL_INFO, &crate::fx4::PC_INFO,
    &crate::inst::FM_INFO, &crate::inst::WT_INFO, &crate::inst::EP_INFO, &crate::inst::MAL_INFO, &crate::inst::STR_INFO,
    &crate::inst::KICK_INFO, &crate::inst::SNARE_INFO, &crate::inst::HAT_INFO, &crate::inst::CLAP_INFO, &crate::inst::TOM_INFO, &crate::inst::CYM_INFO,
];

pub fn info(kind: &str) -> Option<&'static PluginInfo> {
    if crate::plugins::is_hosted(kind) {
        return crate::plugins::info(kind);
    }
    OWN.iter().copied().find(|i| i.id == kind).or_else(|| soundcraft_dsp::plugin_info(kind))
}

/// As `create`, with what a hosted plug-in asks for while it runs.
pub fn create_asking(kind: &str) -> Option<crate::plugins::Made> {
    if !crate::plugins::is_hosted(kind) {
        return create(kind).map(|p| (p, None));
    }
    // a plug-in that cannot load (removed, or hosting off) is silent; the device stays
    crate::plugins::create(kind).inspect_err(|e| log::warn!("{e}")).ok()
}

pub fn create(kind: &str) -> Option<Box<dyn Plugin>> {
    if crate::plugins::is_hosted(kind) {
        return create_asking(kind).map(|(p, _)| p);
    }
    // (the devices on craft-libs' effects: src/craftfx.rs, `create`)
    if let Some(fx) = crate::craftfx::create(kind) {
        return Some(Box::new(fx));
    }
    let flat = Biquad::new(Coeffs::design(FilterType::LowPass, 1000.0, 0.7, 0.0, 48000.0));
    Some(match kind {
        "auto_filter" => Box::new(AutoFilter::new()),
        "stereo_utility" => Box::new(Utility { p: Params::new(&UTILITY_INFO), sr: 48000.0, hp: flat }),
        "tempo_echo" => Box::new(Echo {
            p: Params::new(&ECHO_INFO),
            sr: 48000.0,
            buf: [vec![], vec![]],
            w: 0,
            hp: [flat, flat],
            lp: [flat, flat],
            bars: Bars::default(), tempo: 120.0,
            mphase: 0.0,
            cur: [0.0; 2],
            fade_from: [0.0; 2],
            sway: [1.0; 2],
            fade_sway: [1.0; 2],
            fade_t: [1.0; 2],
        }),
        "spectrum" => Box::new(Spectrum { p: Params::new(&SPECTRUM_INFO) }),
        "midi_pitch" => Box::new(MidiFx { p: Params::new(&MIDI_PITCH_INFO) }),
        "midi_chord" => Box::new(MidiFx { p: Params::new(&MIDI_CHORD_INFO) }),
        "midi_velocity" => Box::new(MidiFx { p: Params::new(&MIDI_VELOCITY_INFO) }),
        "midi_monitor" => Box::new(MidiFx { p: Params::new(&MIDI_MONITOR_INFO) }),
        "midi_cc" => Box::new(MidiFx { p: Params::new(&MIDI_CC_INFO) }),
        "midi_mpe" => Box::new(MidiFx { p: Params::new(&MIDI_MPE_INFO) }),
        // (the engine does the sending and returning; the device itself passes nothing)
        "ext_fx" => Box::new(crate::fx4::Modulator::of(&EXT_FX_INFO)),
        "ext_inst" => Box::new(crate::fx4::Modulator::of(&EXT_INST_INFO)),
        "midi_scale" => Box::new(MidiFx { p: Params::new(&MIDI_SCALE_INFO) }),
        "midi_arp" => Box::new(MidiFx { p: Params::new(&MIDI_ARP_INFO) }),
        "midi_length" => Box::new(MidiFx { p: Params::new(&MIDI_LENGTH_INFO) }),
        "midi_echo" => Box::new(MidiFx { p: Params::new(&MIDI_ECHO_INFO) }),
        "midi_random" => Box::new(MidiFx { p: Params::new(&MIDI_RANDOM_INFO) }),
        "drum_kit" => Box::new(KitPlayer::new()),
        "eq_three" => Box::new(crate::fx2::EqThree::new()),
        "overdrive" => Box::new(crate::fx2::Overdrive::new()),
        "pedal" => Box::new(crate::fx2::Pedal::new()),
        "amp_sim" => Box::new(crate::fx2::AmpSim::new()),
        "tube_drive" => Box::new(crate::fx2::TubeDrive::new()),
        "drum_bus" => Box::new(crate::fx2::DrumBus::new()),
        "resonators" => Box::new(crate::fx2::Resonators::new()),
        "erode" => Box::new(crate::fx2::Erode::new()),
        "transient" => Box::new(crate::fx5::TransientShaper::new()),
        "convolution" => Box::new(crate::convo::Convolver::new()),
        "freq_shifter" => Box::new(crate::fx5::FreqShifter::new()),
        "auto_wah" => Box::new(crate::fx5::AutoWah::new()),
        "pump" => Box::new(crate::fx5::Pump::new()),
        "stereo_widener" => Box::new(crate::fx5::StereoWidener::new()),
        "surround_panner" => Box::new(crate::fx5::SurroundPanner::new()),
        "midi_strum" => Box::new(MidiFx { p: Params::new(&crate::fx5::MIDI_STRUM_INFO) }),
        "midi_repeat" => Box::new(MidiFx { p: Params::new(&crate::fx5::MIDI_REPEAT_INFO) }),
        "midi_humanize" => Box::new(MidiFx { p: Params::new(&crate::fx5::MIDI_HUMANIZE_INFO) }),
        "midi_chance" => Box::new(MidiFx { p: Params::new(&crate::fx5::MIDI_CHANCE_INFO) }),
        "midi_latch" => Box::new(MidiFx { p: Params::new(&crate::fx5::MIDI_LATCH_INFO) }),
        "midi_bounce" => Box::new(MidiFx { p: Params::new(&crate::fx5::MIDI_BOUNCE_INFO) }),
        "vinyl" => Box::new(crate::fx2::Vinyl::new()),
        "time_align" => Box::new(crate::fx3::TimeAlign::new()),
        "speaker_cab" => Box::new(crate::fx3::SpeakerCab::new()),
        "filter_delay" => Box::new(crate::fx3::FilterDelay::new()),
        "grain_delay" => Box::new(crate::fx3::GrainDelay::new()),
        "bus_comp" => Box::new(crate::fx3::BusComp::new()),
        "multiband_dyn" => Box::new(crate::fx3::MultibandDyn::new()),
        "beat_repeat" => Box::new(crate::fx3::StutterRepeat::new()),
        "resonant_body" => Box::new(crate::fx4::ResonantBody::new()),
        "tuner" => Box::new(crate::fx4::Tuner::new()),
        // AbleCraft's own chorus (three modes) takes over from the borrowed one
        "chorus" => Box::new(crate::fx4::Chorus::new()),
        "rack" => Box::new(crate::fx4::Modulator::of(&crate::fx4::RACK_INFO)),
        "grain_player" => Box::new(crate::grain::Granular::player()),
        "drum_sampler" => Box::new(crate::drumsamp::DrumSampler::new()),
        "duo_synth" => Box::new(crate::inst::DuoSynth::new()),
        "multi_sampler" => Box::new(crate::multisamp::MultiSampler::new()),
        "cycle_blend" => Box::new(crate::cycleblend::CycleBlend::new()),
        "grain_cloud" => Box::new(crate::grain::Granular::cloud()),
        "grain_stream" => Box::new(crate::grain::Granular::stream()),
        "grain_studio" => Box::new(crate::grain::Granular::studio()),
        "mod_lfo" => Box::new(crate::fx4::Modulator::lfo()),
        "mod_env" => Box::new(crate::fx4::Modulator::env()),
        "mod_expr" => Box::new(crate::fx4::Modulator::of(&crate::fx4::MOD_EXPR_INFO)),
        "mod_envmidi" => Box::new(crate::fx4::Modulator::of(&crate::fx4::MOD_ENVMIDI_INFO)),
        "mod_shaper" => Box::new(crate::fx4::Modulator::of(&crate::fx4::MOD_SHAPER_INFO)),
        "looper" => Box::new(crate::fx4::Looper::new()),
        "vocoder" => Box::new(crate::fx4::Vocoder::new()),
        "multi_drive" => Box::new(crate::fx4::MultiDrive::new()),
        "dual_reverb" => Box::new(crate::fx4::DualReverb::new()),
        "spectral_time" => Box::new(crate::fx4::SpectralTime::new()),
        "spectral_blur" => Box::new(crate::fx4::SpectralBlur::new()),
        "spectral_resonator" => Box::new(crate::fx4::SpectralResonator::new()),
        "band_shaper" => Box::new(crate::fx4::BandShaper::new()),
        "color_limiter" => Box::new(crate::fx4::SatLimiter::new()),
        "pitch_correct" => Box::new(crate::fx4::PitchCorrect::new()),
        "fm_synth" => Box::new(crate::inst::FmSynth::new()),
        "wavetable_synth" => Box::new(crate::inst::WavetableSynth::new()),
        "epiano" => Box::new(crate::inst::EPiano::new()),
        "mallet_synth" => Box::new(crate::inst::MalletSynth::new()),
        "string_synth" => Box::new(crate::inst::StringSynth::new()),
        "kick_synth" => Box::new(crate::inst::DrumSynth::kick()),
        "snare_synth" => Box::new(crate::inst::DrumSynth::snare()),
        "hat_synth" => Box::new(crate::inst::DrumSynth::hat()),
        "clap_synth" => Box::new(crate::inst::DrumSynth::clap()),
        "tom_synth" => Box::new(crate::inst::DrumSynth::tom()),
        "cymbal_synth" => Box::new(crate::inst::DrumSynth::cymbal()),
        _ => return soundcraft_dsp::create(kind),
    })
}

/// Borrowed effects with no counterpart among the original's audio effects (editing tools
/// and mastering helpers from the library). They stay loadable, so older Sets still open and
/// play, but the browser and the device menus don't offer them.
pub const NOT_OFFERED: [&str; 14] = [
    "signal_generator", "gain", "time_shift", "trim", "invert", "dc_offset_removal", "dither",
    "de_esser", "rectifier", "subharmonic", "ring_mod", "plate_reverb", "eq_1band", "channel_strip",
];

/// Every instrument AbleCraft has (its own and the borrowed ones), for menus.
pub fn instruments() -> Vec<&'static PluginInfo> {
    let mut v: Vec<&'static PluginInfo> = OWN.iter().copied().filter(|i| i.is_instrument).collect();
    v.extend(soundcraft_dsp::plugins().iter().copied().filter(|i| i.is_instrument && !NOT_OFFERED.contains(&i.id) && !OWN.iter().any(|o| o.id == i.id)));
    v
}

/// Every device AbleCraft offers - instruments, effects, MIDI effects, modulators - once each
/// (the manual's Device Reference lists them).
pub fn all_devices() -> Vec<&'static PluginInfo> {
    let mut v: Vec<&'static PluginInfo> = OWN.to_vec();
    v.extend(soundcraft_dsp::plugins().iter().copied().filter(|i| !NOT_OFFERED.contains(&i.id) && !OWN.iter().any(|o| o.id == i.id)));
    v
}

/// Every audio effect offered (not instrument, not MIDI effect), own ones first.
pub fn effects() -> Vec<&'static PluginInfo> {
    let mut v: Vec<&'static PluginInfo> = OWN.iter().copied().filter(|i| !is_midi_fx(i.id) && !is_modulator(i.id) && !i.is_instrument).collect();
    // (a borrowed effect AbleCraft has its own version of - the Chorus - is listed once, as ours)
    v.extend(soundcraft_dsp::plugins().iter().copied().filter(|i| !i.is_instrument && !NOT_OFFERED.contains(&i.id) && !OWN.iter().any(|o| o.id == i.id)));
    v
}

/// Kinds whose device view shows a spectrum of their output.
pub fn wants_scope(kind: &str) -> bool {
    matches!(kind, "spectrum" | "eq_7band" | "eq_1band" | "auto_filter" | "tuner")
}

/// Auto Filter's tempo-synced LFO through a count-in (the position below 0): its phase stays in
/// 0..1 and every shape's value in -1..1 - a negative phase sent the triangle to -3.8 and pinned
/// the cutoff at 20 Hz (#976).
#[cfg(test)]
mod count_in_lfo_tests {
    use super::*;

    #[test]
    fn a_count_in_keeps_the_synced_lfo_in_range() {
        for shape in 0..5 {
            let mut af = AutoFilter::new();
            af.prepare(48_000.0, 512, 2);
            for (id, v) in [("lfo_sync", 1.0), ("lfo_shape", shape as f32), ("lfo_amount", 100.0), ("phase", 90.0)] {
                af.set_param(id, v);
            }
            let mut q = -4.0;
            while q < 0.0 {
                af.set_transport(&Transport { playing: true, tempo: 120.0, quarters: q, ..Default::default() });
                let mut io = vec![vec![0.1f32; 512]; 2];
                af.process(&mut io, 512);
                assert!((0.0..1.0).contains(&af.phase), "shape {shape} at {q}: phase {}", af.phase);
                for st in [0.0, 0.25] {
                    let v = lfo_value(shape, af.phase + st, af.rnd);
                    assert!((-1.0..=1.0).contains(&v), "shape {shape} at {q}: {v}");
                }
                q += 0.37;
            }
        }
    }
}

#[cfg(test)]
mod kit_tests {
    use super::*;

    fn kit_with_two_pads() -> KitPlayer {
        let mut k = KitPlayer::new();
        k.prepare(48000.0, 512, 2);
        for pad in 0..2 {
            let data = crate::model::AudioData::new(48000.0, vec![vec![0.5; 4000], vec![0.5; 4000]]);
            k.set_param("target_pad", pad as f32);
            k.set_sample(Some(data.sample.clone() as std::sync::Arc<dyn soundcraft_dsp::SampleSource>));
        }
        k
    }

    fn hit(k: &mut KitPlayer, pad: u8) -> f32 {
        k.note_on(0, KIT_BASE_NOTE + pad, 127);
        let mut io = vec![vec![0.0f32; 256]; 2];
        k.process(&mut io, 256);
        crate::dsp_common::test_util::largest(&io[0])
    }

    #[test]
    fn a_muted_pad_is_silent_and_a_solo_silences_the_others() {
        let mut k = kit_with_two_pads();
        k.set_param("target_pad", 0.0);
        k.set_param("pad_mute", 1.0);
        assert_eq!(hit(&mut k, 0), 0.0, "muted pad played");
        k.set_param("pad_mute", 0.0);
        k.set_param("target_pad", 1.0);
        k.set_param("pad_solo", 1.0);
        k.all_notes_off();
        assert_eq!(hit(&mut k, 0), 0.0, "an unsoloed pad played while another was soloed");
        k.all_notes_off();
        assert!(hit(&mut k, 1) > 0.0, "the soloed pad stayed silent");
    }

    /// A pad whose right channel is shorter than its left plays to the shorter end and stops,
    /// without reading past it: the kit ends a voice at `SampleSource::frames`, the shortest
    /// channel (#808 said it was channel 0's length; re-checked, it is not - this guards it).
    #[test]
    fn a_pad_with_a_short_right_channel_plays_without_reading_past_it() {
        let mut k = KitPlayer::new();
        k.prepare(48000.0, 512, 2);
        let data = std::sync::Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48000.0, channels: vec![vec![0.5; 4000], vec![0.5; 100]] });
        k.set_param("target_pad", 0.0);
        k.set_sample(Some(data as std::sync::Arc<dyn soundcraft_dsp::SampleSource>));
        k.note_on(0, KIT_BASE_NOTE, 127);
        let mut io = vec![vec![0.0f32; 256]; 2];
        let played = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| k.process(&mut io, 256)));
        assert!(played.is_ok(), "the short right channel was read past its end");
        assert!(io[1][..90].iter().all(|v| v.abs() > 0.0), "it plays while both channels have sound");
        assert!(!k.voices.iter().any(|v| v.on && v.pad == 0), "and stops at the shorter end");
    }

    /// A pad from a source whose `frames()` is its first channel's length (as `AudioData::frames`
    /// is), with a shorter right channel, played to the end: the kit reads each channel only
    /// within its own length and stops at the shorter one, rather than trusting `frames()` and
    /// panicking on the audio thread (#808).
    #[test]
    fn a_pad_whose_source_overstates_its_length_plays_to_the_end() {
        struct FirstChannelLength(Vec<Vec<f32>>);
        impl soundcraft_dsp::SampleSource for FirstChannelLength {
            fn sample_rate(&self) -> f32 {
                48000.0
            }
            fn num_channels(&self) -> usize {
                self.0.len()
            }
            fn channel(&self, ch: usize) -> Option<&[f32]> {
                self.0.get(ch).map(Vec::as_slice)
            }
            fn frames(&self) -> usize {
                self.0[0].len()
            }
        }
        let mut k = KitPlayer::new();
        k.prepare(48000.0, 512, 2);
        let src = std::sync::Arc::new(FirstChannelLength(vec![vec![0.5; 4000], vec![0.5; 100]]));
        k.set_param("target_pad", 0.0);
        k.set_sample(Some(src as std::sync::Arc<dyn soundcraft_dsp::SampleSource>));
        k.note_on(0, KIT_BASE_NOTE, 127);
        let mut io = vec![vec![0.0f32; 512]; 2];
        let played = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for _ in 0..10 {
                io.iter_mut().for_each(|c| c.fill(0.0));
                k.process(&mut io, 512);
            }
        }));
        assert!(played.is_ok(), "the short right channel was read past its end");
        assert!(!k.voices.iter().any(|v| v.on && v.pad == 0), "it stops at the shorter end");
    }

    #[test]
    fn pads_in_one_choke_group_cut_each_other_off() {
        let mut k = kit_with_two_pads();
        for pad in 0..2 {
            k.set_param("target_pad", pad as f32);
            k.set_param("pad_choke", 1.0);
        }
        hit(&mut k, 0);
        assert!(k.voices.iter().any(|v| v.on && v.pad == 0));
        hit(&mut k, 1);
        assert!(!k.voices.iter().any(|v| v.on && v.pad == 0), "pad 1 still ringing after pad 2 in its choke group");
    }
}

#[cfg(test)]
mod kit_macro_tests {
    #[test]
    fn a_kit_macro_moves_the_pad_controls_mapped_to_it() {
        let mut d = crate::model::Device::new(1, "drum_kit").unwrap();
        d.pad_mix = vec![crate::model::PadMix::default(); super::KIT_PADS];
        // macro 1 sweeps pad 36's tuning across its whole range, macro 2 pad 38's pan
        d.macro_maps.push(crate::model::MacroMap { mac: 0, chain: 36, dev: 0, param: 2, lo: 0.0, hi: 1.0 });
        d.macro_maps.push(crate::model::MacroMap { mac: 1, chain: 38, dev: 0, param: 1, lo: 0.0, hi: 1.0 });
        d.set("macro1", 127.0);
        d.set("macro2", 0.0);
        assert_eq!(super::kit_pad_mix(&d, 36).tune, 24.0);
        assert_eq!(super::kit_pad_mix(&d, 38).pan, -1.0);
        d.set("macro1", 63.5);
        assert_eq!(super::kit_pad_mix(&d, 36).tune, 0.0);
        // an unmapped pad keeps its own settings
        assert_eq!(super::kit_pad_mix(&d, 40).tune, 0.0);
    }
}

#[cfg(test)]
mod echo_mode_tests {
    use super::*;

    fn echo() -> Box<dyn Plugin> {
        let mut e = create("tempo_echo").unwrap();
        e.prepare(48_000.0, 256, 2);
        e.set_param("sync", 0.0);
        e.set_param("time_l", 100.0);
        e.set_param("link", 1.0);
        e.set_param("mix", 100.0);
        e.set_param("hp", 20.0);
        e.set_param("lp", 20_000.0);
        e
    }

    fn run(e: &mut Box<dyn Plugin>, input: f32, blocks: usize) -> f32 {
        let mut peak = 0.0f32;
        for b in 0..blocks {
            // a tone (the echo's low filter takes out anything steady)
            let tone: Vec<f32> = (0..256).map(|k| input * ((b * 256 + k) as f32 * 0.05).sin()).collect();
            let mut io = vec![tone.clone(), tone];
            e.process(&mut io, 256);
            peak = peak.max(io[0].iter().fold(0.0f32, |m, v| m.max(v.abs())));
        }
        peak
    }

    #[test]
    fn frozen_echo_keeps_repeating_without_new_sound() {
        let mut e = echo();
        e.set_param("feedback", 50.0);
        run(&mut e, 0.5, 20);
        e.set_param("freeze", 1.0);
        // a second later, with silence going in, it still sounds as loud
        run(&mut e, 0.0, 190);
        assert!(run(&mut e, 0.0, 10) > 0.3);
        // unfrozen with no feedback, it dies away
        e.set_param("freeze", 0.0);
        e.set_param("feedback", 0.0);
        run(&mut e, 0.0, 40);
        assert!(run(&mut e, 0.0, 5) < 1e-3);
    }

    #[test]
    fn every_transition_settles_on_the_new_time() {
        for t in 0..3 {
            let mut e = echo();
            e.set_param("transition", t as f32);
            e.set_param("feedback", 0.0);
            run(&mut e, 0.0, 4);
            e.set_param("time_l", 20.0);
            // after a while the delay is 20 ms: an impulse comes back 960 samples later
            run(&mut e, 0.0, 200);
            let mut io = vec![vec![0.0f32; 2048]; 2];
            io[0][0] = 1.0;
            io[1][0] = 1.0;
            e.process(&mut io, 2048);
            let at = io[0].iter().position(|v| v.abs() > 0.3).unwrap();
            assert!((at as i32 - 960).abs() <= 2, "transition {t}: {at}");
        }
    }
}

#[cfg(test)]
mod filter_and_kit_tests {
    use super::*;

    #[test]
    fn morph_slides_from_low_through_band_to_high() {
        assert_eq!(morph_mix(0.0, 1.0, 2.0, 3.0), 1.0);
        assert_eq!(morph_mix(0.5, 1.0, 2.0, 3.0), 2.0);
        assert_eq!(morph_mix(1.0, 1.0, 2.0, 3.0), 3.0);
        // the Morph filter at full low-pass keeps a low tone and quietens a high one
        let level = |freq: f32, morph: f32, slope: f32| -> f32 {
            let mut f = create("auto_filter").unwrap();
            f.prepare(48_000.0, 4096, 2);
            f.set_param("type", 4.0);
            f.set_param("freq", 1000.0);
            f.set_param("res", 0.0);
            f.set_param("morph", morph);
            f.set_param("slope", slope);
            let tone: Vec<f32> = (0..4096).map(|i| (i as f32 * freq / 48_000.0 * std::f32::consts::TAU).sin()).collect();
            let mut io = vec![tone.clone(), tone];
            f.process(&mut io, 4096);
            crate::dsp_common::test_util::largest(&io[0][2048..])
        };
        assert!(level(100.0, 0.0, 0.0) > 0.8 && level(8000.0, 0.0, 0.0) < 0.1);
        // at full high-pass the other way round
        assert!(level(100.0, 100.0, 0.0) < 0.1 && level(8000.0, 100.0, 0.0) > 0.8);
        // the 24 dB slope cuts deeper
        assert!(level(8000.0, 0.0, 1.0) < level(8000.0, 0.0, 0.0));
    }

    /// A tone's level through the Auto Filter of type `ty` at `freq_set`, with `res` and `morph`.
    fn af_level(ty: f32, freq_set: f32, res: f32, morph: f32, tone_hz: f32) -> f32 {
        let mut f = create("auto_filter").unwrap();
        f.prepare(48_000.0, 8192, 2);
        for (k, v) in [("type", ty), ("freq", freq_set), ("res", res), ("morph", morph)] {
            f.set_param(k, v);
        }
        let tone: Vec<f32> = (0..8192).map(|i| (i as f32 * tone_hz / 48_000.0 * std::f32::consts::TAU).sin()).collect();
        let mut io = vec![tone.clone(), tone];
        f.process(&mut io, 8192);
        crate::dsp_common::test_util::largest(&io[0][4096..])
    }

    #[test]
    fn the_newer_filter_types_shape_the_sound() {
        // the list keeps the older types where they were (Sets saved before still load)
        assert_eq!(&FILTER_TYPES[..5], &["Low-pass", "High-pass", "Band-pass", "Notch", "Morph"]);
        assert_eq!(FILTER_TYPES.len(), 10);
        // DJ: at the middle everything passes; turned down it is a low-pass, up a high-pass
        let mid = (26.0f32 * 19900.0).sqrt();
        assert!(dj_filter(mid).is_none());
        // (an 8 kHz tone at 48 kHz peaks at 0.87 in its samples)
        assert!(af_level(5.0, mid, 0.0, 0.0, 8000.0) > 0.85 && af_level(5.0, mid, 0.0, 0.0, 100.0) > 0.9);
        assert!(af_level(5.0, 200.0, 0.0, 0.0, 8000.0) < 0.1);
        assert!(af_level(5.0, 5000.0, 0.0, 0.0, 60.0) < 0.1);
        // Comb: a tone on the comb's pitch rings through, one between its teeth is held back
        assert!(af_level(6.0, 400.0, 90.0, 0.0, 400.0) > 3.0 * af_level(6.0, 400.0, 90.0, 0.0, 600.0));
        // Resampling: a low rate turns a smooth tone into steps (its peak stays, but the
        // samples repeat)
        let mut f = create("auto_filter").unwrap();
        f.prepare(48_000.0, 4800, 2);
        f.set_param("type", 7.0);
        f.set_param("freq", 1000.0);
        let tone: Vec<f32> = (0..4800).map(|i| (i as f32 * 100.0 / 48_000.0 * std::f32::consts::TAU).sin()).collect();
        let mut io = vec![tone.clone(), tone];
        f.process(&mut io, 4800);
        let repeats = io[0].windows(2).filter(|w| w[0] == w[1]).count();
        assert!(repeats > 4000, "{repeats}");
        // Notch + Low-pass: the notch's own frequency is cut, and so are the highs
        assert!(af_level(8.0, 1000.0, 0.0, 0.0, 1000.0) < 0.2 && af_level(8.0, 1000.0, 0.0, 0.0, 12000.0) < 0.1 && af_level(8.0, 1000.0, 0.0, 0.0, 150.0) > 0.8);
        // Vowel: "A" lets its first formant through and quietens a low hum; Morph moves it
        let (a1, _) = vowel_formants(0.0, 1200.0);
        assert_eq!(a1, 730.0);
        assert!(af_level(9.0, 1200.0, 30.0, 0.0, 730.0) > 5.0 * af_level(9.0, 1200.0, 30.0, 0.0, 80.0));
        let (i1, i2) = vowel_formants(0.5, 1200.0);
        assert_eq!((i1, i2), (270.0, 2290.0));
        // the display draws each one
        for ty in 5..10 {
            assert!(af_extra_db(ty, 1000.0, 1.0, 50.0, 0.3, false, 48_000.0, 500.0).is_some_and(f32::is_finite));
        }
        assert!(af_extra_db(2, 1000.0, 1.0, 50.0, 0.3, false, 48_000.0, 500.0).is_none());
    }

    #[test]
    fn a_kit_macro_is_heard_as_it_moves() {
        let mut k = KitPlayer::new();
        k.prepare(48_000.0, 256, 2);
        k.set_param("map_clear", 0.0);
        for (name, v) in [("map_mac", 0.0), ("map_pad", 36.0), ("map_ctl", 2.0), ("map_lo", 0.0), ("map_hi", 1.0)] {
            k.set_param(name, v);
        }
        k.set_param("map_push", 0.0);
        // macro 1 at the top: pad 36 tuned up two octaves; at the middle: as it was
        k.set_param("macro1", 127.0);
        assert_eq!(k.mix[36].tune, 24.0);
        k.set_param("macro1", 63.5);
        assert_eq!(k.mix[36].tune, 0.0);
        // other pads keep their own settings
        assert_eq!(k.mix[38].tune, 0.0);
    }
}

#[cfg(test)]
mod circuit_tests {
    use super::*;
    use crate::dsp_common::test_util::rms;

    #[test]
    fn every_circuit_filters_and_stays_bounded() {
        let sr = 48000.0;
        for circuit in 0..FILTER_CIRCUITS.len() {
            for (freq_in, expect_low) in [(5000.0f32, true), (100.0, false)] {
                let mut f = create("auto_filter").unwrap();
                f.prepare(sr, 512, 2);
                f.set_param("freq", 500.0);
                f.set_param("res", 40.0);
                f.set_param("circuit", circuit as f32);
                let mut out = vec![];
                for b in 0..40 {
                    let blk: Vec<f32> = (0..512).map(|i| 0.5 * (std::f32::consts::TAU * freq_in * (b * 512 + i) as f32 / sr).sin()).collect();
                    let mut io = vec![blk.clone(), blk];
                    f.process(&mut io, 512);
                    if b >= 20 {
                        out.extend_from_slice(&io[0]);
                    }
                }
                let r = rms(&out);
                if expect_low {
                    assert!(r < 0.05, "circuit {circuit}: 5 kHz through a 500 Hz low-pass {r}");
                } else {
                    assert!(r > 0.2, "circuit {circuit}: 100 Hz through a 500 Hz low-pass {r}");
                }
            }
        }
    }

    #[test]
    fn loud_resonant_circuits_do_not_run_away() {
        let sr = 48000.0;
        for circuit in 1..FILTER_CIRCUITS.len() {
            let mut f = create("auto_filter").unwrap();
            f.prepare(sr, 512, 2);
            f.set_param("freq", 800.0);
            f.set_param("res", 100.0);
            f.set_param("drive", 24.0);
            f.set_param("circuit", circuit as f32);
            let mut peak = 0.0f32;
            for b in 0..60 {
                let blk: Vec<f32> = (0..512).map(|i| if (b * 512 + i) % 300 < 150 { 1.0 } else { -1.0 }).collect();
                let mut io = vec![blk.clone(), blk];
                f.process(&mut io, 512);
                peak = peak.max(crate::dsp_common::test_util::largest(&io[0]));
                assert!(io[0].iter().all(|v| v.is_finite()));
            }
            assert!(peak < 6.0, "circuit {circuit}: peak {peak}");
        }
    }
}

/// A synced Tempo Echo of 2 bars at 90 BPM comes 5.33 s later, not cut to 4.5 s; its line holds
/// the longest synced time at 20 BPM (#52).
#[cfg(test)]
mod long_echo_tests {
    use super::*;

    /// Tempo Echo's line at 192 kHz (24.5 s, 4.7 M samples) read between two samples near its
    /// end gives a value between theirs, in proportion: Wobble and glides move smoothly (#831:
    /// the position worked out in f32 kept whole samples only there).
    #[test]
    fn the_echo_line_reads_between_samples_at_192_khz() {
        let flat = Biquad::default();
        let mut e = Echo { p: Params::new(&ECHO_INFO), sr: 48000.0, buf: [vec![], vec![]], w: 0, hp: [flat, flat], lp: [flat, flat], tempo: 120.0, bars: Bars::default(), mphase: 0.0, cur: [0.0; 2], fade_from: [0.0; 2], fade_t: [1.0; 2], sway: [1.0; 2], fade_sway: [1.0; 2] };
        e.prepare(192_000.0, 1024, 2);
        let len = e.buf[0].len();
        for (i, v) in e.buf[0].iter_mut().enumerate() {
            *v = (i % 2) as f32;
        }
        e.w = len - 10;
        for (d, want) in [(100.25f32, 0.25f32), (100.75, 0.75), (101.5, 0.5)] {
            let got = e.read(0, d as f64);
            assert!((got - want).abs() < 0.01, "{d} back: {got}, not {want}");
        }
    }

    #[test]
    fn a_long_synced_echo_comes_on_time() {
        let mut p = create("tempo_echo").expect("echo");
        p.prepare(48_000.0, 1024, 2);
        for (k, v) in [("sync", 1.0), ("sync_l", 12.0), ("sync_r", 12.0), ("feedback", 0.0), ("mix", 100.0), ("hp", 20.0), ("lp", 20_000.0)] {
            assert!(p.set_param(k, v), "{k}");
        }
        p.set_transport(&Transport { tempo: 90.0, ..Default::default() });
        let mut first = None;
        for b in 0..300 {
            let mut io = vec![vec![0.0f32; 1024]; 2];
            if b == 0 {
                io[0][0] = 1.0;
                io[1][0] = 1.0;
            }
            p.process(&mut io, 1024);
            if first.is_none()
                && let Some(i) = io[0].iter().position(|v| v.abs() > 0.05) {
                    first = Some(b * 1024 + i);
                }
        }
        let at = first.expect("an echo") as f32 / 48_000.0;
        assert!((at - 16.0 / 3.0).abs() < 0.01, "the echo at {at} s");
    }
}

/// A kit's macro mappings are applied once after they are handed over, not after each one, and
/// a Set can't hand over more than a kit has room for (#391).
#[cfg(test)]
mod kit_maps_tests {
    use super::*;

    #[test]
    fn many_mappings_apply_once_and_are_capped() {
        let mut k = KitPlayer::new();
        k.prepare(48_000.0, 512, 2);
        k.set_param("macro1", 127.0);
        k.set_param("map_clear", 0.0);
        for n in 0..(KIT_MAPS_MAX + 500) {
            k.set_param("map_mac", 0.0);
            k.set_param("map_pad", (n % KIT_PADS) as f32);
            k.set_param("map_ctl", 2.0);
            k.set_param("map_push", 0.0);
        }
        assert_eq!(k.maps.len(), KIT_MAPS_MAX, "capped");
        assert!(k.maps_due && k.mix[5].tune == 0.0, "not yet applied");
        let mut io = vec![vec![0.0f32; 512]; 2];
        k.process(&mut io, 512);
        assert!(!k.maps_due && k.mix[5].tune == 24.0, "applied at the next block: {}", k.mix[5].tune);
    }
}

/// How the devices of cycle 14's sound fixes measure: levels, pitch and ring times, not only a
/// recording of how they were (src/golden.rs).
#[cfg(test)]
mod measured_sound_tests {
    use super::*;
    use crate::dsp_common::test_util::{rms, sine};

    const SR: f32 = 48_000.0;

    fn device(kind: &str, set: &[(&str, f32)]) -> Box<dyn Plugin> {
        let mut p = create(kind).expect(kind);
        p.prepare(SR, 512, 2);
        for (k, v) in set {
            assert!(p.set_param(k, *v), "{kind}: {k}");
        }
        p
    }

    /// `l` and `r` through `p`, in blocks of 512.
    fn through(p: &mut dyn Plugin, l: &[f32], r: &[f32]) -> [Vec<f32>; 2] {
        let mut out = [vec![], vec![]];
        for (a, b) in l.chunks(512).zip(r.chunks(512)) {
            let mut io = vec![a.to_vec(), b.to_vec()];
            p.process(&mut io, a.len());
            out[0].extend_from_slice(&io[0]);
            out[1].extend_from_slice(&io[1]);
        }
        out
    }

    fn run(kind: &str, set: &[(&str, f32)], x: &[f32]) -> Vec<f32> {
        let [l, _] = through(device(kind, set).as_mut(), x, x);
        l
    }

    /// An instrument's `note` at `vel`, held `held` samples of `n`.
    fn note(p: &mut dyn Plugin, note: u8, vel: u8, held: usize, n: usize) -> [Vec<f32>; 2] {
        p.note_on(0, note, vel);
        let z = vec![0.0; held];
        let [mut l, mut r] = through(p, &z, &z);
        p.note_off(0, note);
        let z = vec![0.0; n - held];
        let [l2, r2] = through(p, &z, &z);
        l.extend(l2);
        r.extend(r2);
        [l, r]
    }

    fn db(a: f32, b: f32) -> f32 {
        20.0 * (a.max(1e-9) / b.max(1e-9)).log10()
    }

    /// The level of `x` at `f` Hz (a Hann window over all of it).
    fn at(x: &[f32], f: f64) -> f64 {
        let n = x.len() as f64;
        let w = std::f64::consts::TAU * f / SR as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let win = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
            re += *v as f64 * win * (w * i as f64).cos();
            im += *v as f64 * win * (w * i as f64).sin();
        }
        (re * re + im * im).sqrt() / n
    }

    /// How many cents `x`'s strongest tone near `f` (within 1.5 semitones) is off it.
    fn cents(x: &[f32], f: f64) -> i32 {
        (-75..=75).map(|k| k * 2).max_by(|a, b| at(x, f * 2f64.powf(*a as f64 / 1200.0)).total_cmp(&at(x, f * 2f64.powf(*b as f64 / 1200.0)))).unwrap()
    }

    fn hz(note: f64) -> f64 {
        440.0 * 2f64.powf((note - 69.0) / 12.0)
    }

    fn noise(n: usize) -> Vec<f32> {
        let mut r = crate::dsp_common::Rng(9);
        (0..n).map(|_| r.bi() * 0.3).collect()
    }

    /// The level change, in dB, of a steady `f` Hz tone through the device.
    fn change(kind: &str, set: &[(&str, f32)], f: f32) -> f32 {
        let x = sine(f, SR, 24_000);
        let y = run(kind, set, &x);
        db(rms(&y[12_000..]), rms(&x[12_000..]))
    }

    /// A band switched off or turned down is gone, and the bands together leave every level as it
    /// was (#1104).
    #[test]
    fn a_band_switched_off_is_gone() {
        let off = |f: f32| change("eq_three", &[("low_on", 0.0)], f);
        assert!(off(50.0) < -40.0 && off(100.0) < -25.0, "50 Hz {} dB, 100 Hz {} dB", off(50.0), off(100.0));
        assert!(off(1000.0).abs() < 0.5, "the middle stays: {}", off(1000.0));
        assert!(change("eq_three", &[("high_on", 0.0)], 10_000.0) < -40.0);
        let still = [("low_thr", 0.0), ("mid_thr", 0.0), ("high_thr", 0.0)];
        let low = [&still[..], &[("low_gain", -24.0)]].concat();
        let d = change("multiband_dyn", &low, 50.0);
        assert!(d < -20.0, "Three-Band Dynamics' Low Gain at 50 Hz: {d} dB");
        for f in [40.0, 120.0, 250.0, 800.0, 2500.0, 9000.0] {
            for (kind, set) in [("eq_three", &[][..]), ("multiband_dyn", &still[..]), ("band_shaper", &[][..]), ("band_shaper", &[("mix", 50.0)][..])] {
                let d = change(kind, set, f);
                assert!(d.abs() < 0.2, "{kind} leaves {f} Hz as it was: {d} dB");
            }
        }
    }

    /// Hats, cymbals, claps and a snare's rattle follow the velocity (#1105).
    #[test]
    fn a_soft_hit_is_softer_on_every_drum_synth() {
        for (kind, set) in [("hat_synth", &[][..]), ("cymbal_synth", &[][..]), ("clap_synth", &[][..]), ("snare_synth", &[("snap", 100.0)][..])] {
            let hit = |vel: u8| {
                let [l, _] = note(device(kind, set).as_mut(), 60, vel, 2000, 4000);
                rms(&l)
            };
            let d = db(hit(20), hit(127));
            assert!((d - db(20.0, 127.0)).abs() < 3.0, "{kind}: velocity 20 is {d} dB under 127");
        }
    }

    /// String Physics dies away with Damping once the key is up (#1106), and is in tune over the
    /// keyboard and at any Brightness (#1108).
    #[test]
    fn a_string_is_damped_and_in_tune() {
        for (ms, most) in [(120.0, 1.2f32), (10.0, 0.3)] {
            let held = 9600;
            let [l, _] = note(device("string_synth", &[("release", ms)]).as_mut(), 60, 100, held, held + 96_000);
            let start = rms(&l[held - 2400..held]);
            let quiet = (held..l.len() - 1200).step_by(1200).find(|&i| rms(&l[i..i + 1200]) < start * 1e-3).map(|i| (i - held) as f32 / SR);
            assert!(quiet.is_some_and(|s| s < most), "Damping {ms} ms: quiet {quiet:?} s after the key is up");
        }
        for (n, bright) in [(45u8, 50.0), (69, 0.0), (69, 50.0), (69, 100.0), (84, 50.0)] {
            let [l, _] = note(device("string_synth", &[("brightness", bright), ("decay", 100.0), ("body", 0.0)]).as_mut(), n, 100, 48_000, 48_001);
            let off = cents(&l[2400..40_000], hz(n as f64));
            assert!(off.abs() <= 6, "note {n} at Brightness {bright}: {off} cents off");
        }
    }

    /// Duo Synth's Plucked engine is in tune at every Shape, high notes too, and so stays with a
    /// Shaped engine on the same note (#1247).
    #[test]
    fn a_plucked_engine_is_in_tune() {
        for (n, shape) in [(57u8, 0.0), (57, 100.0), (84, 0.0), (84, 66.0), (84, 100.0), (96, 50.0), (96, 100.0)] {
            let set = [("a_type", 2.0), ("a_shape", shape), ("b_level", 0.0), ("cutoff", 18_000.0), ("res", 0.0), ("sustain", 100.0), ("m1_amt", 0.0), ("m2_amt", 0.0)];
            let [l, _] = note(device("duo_synth", &set).as_mut(), n, 100, 24_000, 24_001);
            let off = cents(&l[600..14_000], hz(n as f64));
            assert!(off.abs() <= 6, "note {n} at Shape {shape}: {off} cents off");
        }
    }

    /// Resonant Body raises a tone at its own pitch by as much at any Tune and sample rate as at
    /// its default Tune: 15 dB more at 40 Hz and 6 dB more at 96 kHz drove it into its limiter
    /// (#1249).
    #[test]
    fn a_resonant_body_is_as_loud_at_any_tune() {
        let raised = |tune: f32, sr: f32, ty: f32| {
            let mut b = device("resonant_body", &[("tune", tune), ("type", ty), ("mix", 100.0), ("decay", 40.0)]);
            let n = (3.0 * sr) as usize;
            let x: Vec<f32> = sine(tune, sr, n).iter().map(|v| v * 1e-3).collect();
            let y = crate::dsp_common::test_util::run_at(b.as_mut(), sr, &x);
            db(rms(&y[n * 2 / 3..]), rms(&x[n * 2 / 3..]))
        };
        let usual = raised(220.0, SR, 0.0);
        assert!((25.0..40.0).contains(&usual), "at the default Tune as before: {usual} dB");
        for (tune, sr, ty) in [(40.0, SR, 0.0), (80.0, SR, 2.0), (2_000.0, SR, 0.0), (220.0, 96_000.0, 0.0), (40.0, 44_100.0, 3.0)] {
            let got = raised(tune, sr, ty);
            assert!((got - usual).abs() < 2.0, "Tune {tune} Hz at {sr} Hz, type {ty}: {got} dB, {usual} dB at the default");
        }
    }

    /// The Bus Compressor's Auto release lets go soon after one short hit, and slowly after a long
    /// loud part (#1250).
    #[test]
    fn auto_release_tells_a_hit_from_a_loud_part() {
        // the gain, in dB, `after` seconds past `loud` seconds of a loud tone
        let held = |loud: f32, after: f32| {
            let n = (loud * SR) as usize;
            let mut x = sine(1_000.0, SR, n + 96_000);
            x.iter_mut().enumerate().for_each(|(i, v)| *v *= if i < n { 2.0 } else { 0.01 });
            let y = run("bus_comp", &[("threshold", -30.0), ("ratio", 2.0), ("attack", 3.0)], &x);
            let at = n + (after * SR) as usize;
            db(rms(&y[at..at + 2_400]), rms(&x[at..at + 2_400]))
        };
        assert!(held(0.005, 0.0) < -5.0, "the hit is turned down: {} dB", held(0.005, 0.0));
        assert!(held(0.005, 0.3) > -1.0, "0.3 s after a hit: {} dB", held(0.005, 0.3));
        assert!(held(2.0, 0.3) < -8.0, "0.3 s after a loud part: {} dB", held(2.0, 0.3));
    }

    /// An Electric Piano's key let go never rings longer than held (#1251), and a short Release
    /// still ends it.
    #[test]
    fn a_let_go_electric_piano_key_rings_no_longer_than_a_held_one() {
        let level = |release: f32, held: usize| {
            let [l, _] = note(device("epiano", &[("decay", 200.0), ("release", release), ("tine", 0.0)]).as_mut(), 60, 100, held, 60_000);
            rms(&l[38_400..43_200])
        };
        let (held, let_go) = (level(3_000.0, 59_000), level(3_000.0, 2_400));
        assert!(held > 1e-4 && let_go <= held * 1.05, "0.8 s in: {let_go} let go, {held} held");
        assert!(level(10.0, 2_400) < 1e-3 * held.max(1e-3), "a short Release ends it");
    }

    /// The Resonators ring at their notes, high ones too, whatever Color is (#1109).
    #[test]
    fn the_resonators_are_in_tune() {
        for (n, color) in [(48.0, 50.0), (67.0, 100.0), (67.0, 0.0), (96.0, 50.0), (84.0, 0.0)] {
            let mut x = noise(2400);
            x.resize(40_000, 0.0);
            let set = [("filter", hz(n) as f32), ("note", n as f32), ("decay", 100.0), ("color", color), ("gain2", 0.0), ("gain3", 0.0), ("mix", 100.0)];
            let y = run("resonators", &set, &x);
            let off = cents(&y[2400..14_400], hz(n));
            assert!(off.abs() <= 12, "note {n} at Color {color}: {off} cents off");
        }
    }

    /// The Spectral Resonator rings at the pitch it is set to, not at the nearest step of its
    /// analysis (#1107).
    #[test]
    fn the_spectral_resonator_is_in_tune() {
        for n in [48.0, 51.0, 57.0, 64.0] {
            let y = run("spectral_resonator", &[("pitch", n), ("harmonics", 1.0), ("mix", 100.0), ("decay", 4000.0)], &noise(72_000));
            let off = cents(&y[24_000..], hz(n as f64));
            assert!(off.abs() <= 8, "pitch {n}: {off} cents off");
            assert!(rms(&y[24_000..]) > 1e-3, "and is heard");
        }
    }

    /// Grain Studio with its Filter off plays its grains as they are, whatever type is chosen
    /// (#1110).
    #[test]
    fn grain_studio_with_its_filter_off_is_unfiltered() {
        let play = |ty: f32| {
            let mut p = create("grain_studio").unwrap();
            p.prepare(SR, 512, 2);
            p.set_sample(Some(std::sync::Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: SR, channels: vec![sine(220.0, SR, 48_000); 2] })));
            p.set_param("filter", 0.0);
            p.set_param("variation", 0.0);
            p.set_param("flt_type", ty);
            let [l, _] = note(p.as_mut(), 60, 100, 24_000, 24_001);
            rms(&l[4800..])
        };
        let open = play(0.0);
        assert!(open > 1e-3);
        for ty in [2.0, 3.0] {
            assert!(db(play(ty), open).abs() < 1.0, "type {ty}: {} against {open}", play(ty));
        }
    }

    /// Bass Mono takes the bass out of the sides (#1111).
    #[test]
    fn bass_mono_narrows_the_bass() {
        let side = |f: f32| {
            let l = sine(f, SR, 24_000);
            let r: Vec<f32> = l.iter().map(|v| -v).collect();
            let [y, _] = through(device("stereo_utility", &[("bass_mono", 1.0)]).as_mut(), &l, &r);
            db(rms(&y[12_000..]), rms(&l[12_000..]))
        };
        assert!(side(60.0) < -10.0 && side(100.0) < -4.0, "60 Hz {} dB, 100 Hz {} dB", side(60.0), side(100.0));
        assert!(side(1000.0).abs() < 0.2, "above it the sides stay");
    }

    /// A late right side, or a low note's first repeat, isn't rested away (#1112).
    #[test]
    fn a_delayed_side_and_a_low_ring_keep_their_device_awake() {
        let w = device("stereo_widener", &[("haas", 30.0)]);
        assert!(w.tail_samples() >= 1440, "{}", w.tail_samples());
        assert!(device("stereo_widener", &[]).tail_samples() < 64, "no delay: none");
        let r = device("resonators", &[("note", 24.0), ("pitch2", -24.0)]);
        assert!(r.tail_samples() >= (SR / 8.0) as usize && r.tail_samples() <= 480_001, "{}", r.tail_samples());
    }

    /// Spectral Delay after Freeze plays what came in since, not what was there before it
    /// (#1114); Tilt still spreads the bins at the longest Delay Time (#1118).
    #[test]
    fn spectral_delay_keeps_its_history_straight() {
        let mut p = device("spectral_time", &[("time", 2000.0), ("feedback", 0.0), ("mix", 100.0)]);
        let loud = noise(48_000);
        through(p.as_mut(), &loud, &loud);
        p.set_param("freeze", 1.0);
        // (as long as its history and a little more: the slots read next then held the loud second)
        let z = vec![0.0; 48_000 * 7];
        through(p.as_mut(), &z, &z);
        p.set_param("freeze", 0.0);
        let z = vec![0.0; 512 * 300];
        let [y, _] = through(p.as_mut(), &z, &z);
        assert!(rms(&y[4096..]) < 1e-5, "silence came in for 7 s: {}", rms(&y[4096..]));
        // a burst at 18 kHz, with full Tilt: 1.4 times the Delay Time later
        let mut x = sine(18_000.0, SR, 4800);
        x.resize(48_000 * 4, 0.0);
        let y = run("spectral_time", &[("time", 2000.0), ("feedback", 0.0), ("tilt", 100.0), ("mix", 100.0)], &x);
        let peak = (0..y.len() / 1200).max_by(|a, b| rms(&y[a * 1200..(a + 1) * 1200]).total_cmp(&rms(&y[b * 1200..(b + 1) * 1200]))).unwrap() as f32 * 1200.0 / SR;
        assert!((2.7..3.0).contains(&peak), "it comes {peak} s later");
    }

    /// The synced Random LFO takes a new value in every cycle, though each begins exactly with a
    /// block (#1115).
    #[test]
    fn the_synced_random_lfo_never_skips_a_cycle() {
        // (tempos and rates whose cycles are whole numbers of blocks)
        for (tempo, rate, blocks) in [(120.0, 8.0, 375), (100.0, 10.0, 900), (100.0, 5.0, 225), (125.0, 10.0, 720), (125.0, 8.0, 360), (150.0, 8.0, 300), (90.0, 8.0, 500)] {
            let mut f = AutoFilter::new();
            f.prepare(SR, 64, 2);
            for (k, v) in [("lfo_shape", 4.0), ("lfo_sync", 1.0), ("lfo_sync_rate", rate), ("lfo_amount", 50.0)] {
                assert!(f.set_param(k, v), "{k}");
            }
            let mut seen = vec![];
            for b in 0..blocks * 20 {
                f.set_transport(&Transport { tempo, quarters: b as f64 * 64.0 * tempo / 60.0 / SR as f64, playing: true, ..Default::default() });
                f.process(&mut [vec![0.0; 64], vec![0.0; 64]], 64);
                if b % blocks == blocks / 2 {
                    seen.push(f.rnd);
                }
            }
            assert_eq!(seen.len(), 20);
            assert!(seen.windows(2).all(|w| w[0] != w[1]), "{tempo} BPM, rate {rate}: a new value every cycle: {seen:?}");
        }
    }

    /// Stutter Repeat after the song's loop came round waits for its next line (#1116).
    #[test]
    fn a_stutter_waits_for_its_line_after_a_jump() {
        let mut p = device("beat_repeat", &[("interval", 5.0), ("mode", 2.0), ("gate", 4.0), ("grid", 1.0)]);
        let x = vec![0.5f32; 480];
        // beats 2 to 6 twice, at 120 BPM: 50 blocks of 480 to a beat
        let mut heard = vec![];
        for round in 0..2 {
            for b in 0..200 {
                let q = 2.0 + b as f64 / 50.0;
                p.set_transport(&Transport { tempo: 120.0, quarters: q, playing: true, ..Default::default() });
                let mut io = [x.clone(), x.clone()];
                p.process(&mut io, 480);
                if rms(&io[0]) > 1e-3 {
                    heard.push((round, q));
                }
            }
        }
        for round in 0..2 {
            let first = heard.iter().find(|h| h.0 == round).expect("it repeats").1;
            assert!((first - 4.0).abs() < 0.03, "round {round}: from beat 4, not {first}");
        }
    }

    /// A kit's hits cut by a choke group, a closed hat or Stop fade in a few ms, without a click
    /// (#1117).
    #[test]
    fn a_cut_kit_hit_fades() {
        let kit = || {
            let mut k = KitPlayer::new();
            k.prepare(SR, 512, 2);
            for pad in [36.0, 42.0, 46.0] {
                k.set_param("target_pad", pad);
                // (a long steady level: any cut at once is a step of all of it; the hats' own quiet)
                let v = if pad == 42.0 { 0.0 } else { 0.5 };
                k.set_sample(Some(std::sync::Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: SR, channels: vec![vec![v; 48_000]] })));
            }
            k
        };
        let play = |k: &mut KitPlayer| {
            let mut io = vec![vec![0.0f32; 512]; 2];
            k.process(&mut io, 512);
            io[0].clone()
        };
        let check = |what: &str, first: Vec<f32>, second: Vec<f32>, from: usize| {
            let level = first[511];
            assert!(level > 0.1, "{what}: it sounds");
            let mut all = vec![level];
            all.extend(&second);
            let step = crate::dsp_common::test_util::largest(all.windows(2).map(|w| w[1] - w[0]));
            assert!(step < level * 0.02, "{what}: a step of {step} from {level}");
            assert!(second[..from].iter().all(|v| (v - level).abs() < 1e-4), "{what}: until then it sounds on");
            assert!(second[from + 240] == 0.0, "{what}: gone 5 ms later");
        };
        let mut k = kit();
        k.note_on(0, KIT_BASE_NOTE + 36, 127);
        let first = play(&mut k);
        k.all_notes_off();
        let second = play(&mut k);
        check("Stop", first, second, 0);
        // a closed hat, 100 samples into the block, on the open one
        let mut k = kit();
        k.set_param("choke", 1.0);
        k.note_on(0, KIT_BASE_NOTE + 46, 127);
        let first = play(&mut k);
        k.note_on(100, KIT_BASE_NOTE + 42, 127);
        let second = play(&mut k);
        check("Hat Choke", first, second, 100);
        // a choke group
        let mut k = kit();
        for pad in [36.0, 42.0] {
            k.set_param("target_pad", pad);
            k.set_param("pad_choke", 1.0);
        }
        k.note_on(0, KIT_BASE_NOTE + 36, 127);
        let first = play(&mut k);
        k.note_on(50, KIT_BASE_NOTE + 42, 127);
        let second = play(&mut k);
        check("a choke group", first, second, 50);
    }

    /// The Wavetable Synth's stereo part goes through its filter and by the velocity (#1119).
    #[test]
    fn the_wavetables_sides_are_filtered() {
        let side = |cut: f32, vel: u8| {
            let [l, r] = note(device("wavetable_synth", &[("position", 100.0), ("cutoff", cut)]).as_mut(), 84, vel, 24_000, 24_001);
            let s: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a - b) * 0.5).collect();
            rms(&s[2400..])
        };
        let open = side(18_000.0, 127);
        assert!(open > 1e-4);
        let closed = db(side(100.0, 127), open);
        assert!(closed < -30.0, "Cutoff at 100 Hz: the sides are {closed} dB down");
        let soft = db(side(18_000.0, 1), open);
        assert!(soft < -6.0, "velocity 1: the sides are {soft} dB down");
    }
}

#[cfg(test)]
mod type_tests {
    use crate::dsp_common::test_util::{largest, sine};
    use soundcraft_dsp::Plugin;

    /// Switched to another Type and back, the Auto Filter starts with nothing in it: a chord of some bars
    /// ago rang out of the Comb again, and the Resampling type held its last value (#1790).
    #[test]
    fn a_filter_type_begins_empty() {
        for (ty, name) in [(6.0, "Comb"), (7.0, "Resampling"), (5.0, "DJ"), (8.0, "Notch + Low-pass"), (9.0, "Vowel"), (0.0, "Low-pass")] {
            let mut p = crate::fx::create("auto_filter").unwrap();
            p.prepare(48_000.0, 512, 2);
            for (k, v) in [("type", ty), ("freq", 900.0), ("res", 95.0), ("mix", 100.0)] {
                assert!(p.set_param(k, v), "{k}");
            }
            let play = |p: &mut dyn Plugin, x: &[f32]| {
                let mut out = vec![];
                for b in x.chunks(512) {
                    let mut io = vec![b.to_vec(), b.to_vec()];
                    p.process(&mut io, b.len());
                    out.extend_from_slice(&io[0]);
                }
                largest(&out)
            };
            assert!(play(&mut *p, &sine(200.0, 48_000.0, 512 * 20 + 61)) > 0.003, "{name}");
            p.set_param("type", if ty == 0.0 { 6.0 } else { 0.0 });
            play(&mut *p, &vec![0.0; 48_000]);
            p.set_param("type", ty);
            let left = play(&mut *p, &vec![0.0; 4_800]);
            assert!(left < 1e-6, "{name}: {left} out of silence");
        }
    }
}
