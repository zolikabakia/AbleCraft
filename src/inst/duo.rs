//! Duo Synth: AbleCraft's own two-engine synthesizer. Each engine is one of four kinds - Shaped
//! (a wave morphing sine > triangle > saw > square), Noise (coloured), Plucked (a string,
//! Karplus-Strong) or Harmonic (eight partials, dark to bright) - and both go through a
//! resonant low-pass filter, an amp envelope, a mod envelope and an LFO. Three modulation slots
//! route any source (LFO, Mod Env, Velocity, Slide, Pressure, Key) to any target (Pitch, Cutoff,
//! Shape A / B, Engine B level, Amp), so a note's expression - bend, slide (CC 74) and
//! pressure, from an MPE controller or a clip's note expression - shapes the sound as it plays.

use super::*;
use crate::fx::choice;

pub const DUO_ENGINES: &[&str] = &["Shaped", "Noise", "Plucked", "Harmonic"];
pub const DUO_SOURCES: &[&str] = &["Off", "LFO", "Mod Env", "Velocity", "Slide", "Pressure", "Key"];
pub const DUO_TARGETS: &[&str] = &["Pitch", "Cutoff", "Shape A", "Shape B", "Engine B", "Amp"];
pub const DUO_OCTAVES: &[&str] = &["-2", "-1", "0", "+1", "+2"];
pub const DUO_LFO_SHAPES: &[&str] = &["Sine", "Triangle", "Square", "Random"];

static DUO_PARAMS: [ParamInfo; 30] = [
    choice("a_type", "Engine A", DUO_ENGINES, 0),
    lin("a_shape", "Shape A", 0.0, 100.0, 66.0, Unit::Percent),
    choice("a_oct", "Octave A", DUO_OCTAVES, 2),
    lin("a_level", "Level A", 0.0, 100.0, 80.0, Unit::Percent),
    choice("b_type", "Engine B", DUO_ENGINES, 0),
    lin("b_shape", "Shape B", 0.0, 100.0, 100.0, Unit::Percent),
    lin("b_pitch", "Pitch B", -24.0, 24.0, 0.0, Unit::Semitones),
    lin("b_detune", "Detune B", -50.0, 50.0, 7.0, Unit::Cents),
    lin("b_level", "Level B", 0.0, 100.0, 50.0, Unit::Percent),
    log("cutoff", "Cutoff", 30.0, 18000.0, 2500.0, Unit::Hz),
    lin("res", "Resonance", 0.0, 100.0, 20.0, Unit::Percent),
    lin("f_env", "Filter Env", -100.0, 100.0, 40.0, Unit::Percent),
    log("attack", "Attack", 1.0, 5000.0, 5.0, Unit::Ms),
    log("decay", "Decay", 5.0, 8000.0, 600.0, Unit::Ms),
    lin("sustain", "Sustain", 0.0, 100.0, 70.0, Unit::Percent),
    log("release", "Release", 5.0, 8000.0, 400.0, Unit::Ms),
    log("m_attack", "Mod Attack", 1.0, 5000.0, 2.0, Unit::Ms),
    log("m_decay", "Mod Decay", 5.0, 8000.0, 400.0, Unit::Ms),
    log("lfo_rate", "LFO Rate", 0.05, 30.0, 5.0, Unit::Hz),
    choice("lfo_shape", "LFO Shape", DUO_LFO_SHAPES, 0),
    choice("m1_src", "Mod 1 From", DUO_SOURCES, 4),
    choice("m1_dst", "Mod 1 To", DUO_TARGETS, 1),
    lin("m1_amt", "Mod 1 Amt", -100.0, 100.0, 50.0, Unit::Percent),
    choice("m2_src", "Mod 2 From", DUO_SOURCES, 5),
    choice("m2_dst", "Mod 2 To", DUO_TARGETS, 2),
    lin("m2_amt", "Mod 2 Amt", -100.0, 100.0, 40.0, Unit::Percent),
    choice("m3_src", "Mod 3 From", DUO_SOURCES, 1),
    choice("m3_dst", "Mod 3 To", DUO_TARGETS, 0),
    lin("m3_amt", "Mod 3 Amt", -100.0, 100.0, 0.0, Unit::Percent),
    lin("level", "Level", -36.0, 6.0, -8.0, Unit::Db),
];
pub static DUO_INFO: PluginInfo = PluginInfo { id: "duo_synth", name: "Duo Synth", short_name: "Duo", category: Category::Instrument, params: &DUO_PARAMS, is_instrument: true, audiosuite: false };

/// The longest string a Plucked engine holds: its lowest note, 20 Hz, at 192 kHz (9,600
/// samples), with room for the fractional read.
const KS_MAX: usize = 9_728;

/// One engine's state in one voice.
#[derive(Clone)]
struct Eng {
    ph: f32,
    /// Noise: its colouring filter; Plucked: the string, where it is, how long, the last sample
    lp: f32,
    ks: Vec<f32>,
    ks_pos: usize,
    /// plucked (2) or not (0): the string's length follows the pitch as it plays
    ks_len: usize,
    ks_last: f32,
    /// Since the pluck, the string from here to its end holds its noise: filled as far back as
    /// the read head reaches, not all 9,728 samples on every note - a burst of 512 notes on
    /// two Plucked engines wrote ten million in one block (#397). 0 once the string has come
    /// round (every sample of it written since).
    ks_lo: usize,
}
impl Eng {
    fn new() -> Self {
        // (not plucked yet: a Plucked engine chosen while a voice already sounds stays silent
        // until that voice's next note plucks it)
        Self { ph: 0.0, lp: 0.0, ks: vec![0.0; KS_MAX], ks_pos: 0, ks_len: 0, ks_last: 0.0, ks_lo: 0 }
    }
}

#[derive(Clone)]
struct DuoVoice {
    note: u8,
    /// its note's id (`Plugin::note_on_id`; 0: none) and that note's own expression now
    id: u32,
    ex: Option<[f32; 3]>,
    vel: f32,
    env: Adsr,
    /// the mod envelope: rising (true) then falling, its level
    m_up: bool,
    m_lvl: f32,
    a: Eng,
    b: Eng,
    /// the filter's two integrators, its tuning (glided every 16 samples) and the count
    s1: f32,
    s2: f32,
    g: f32,
    /// the filter's divisor, worked out with its tuning (no division every sample)
    d: f32,
    tick: u8,
    /// see `Voiced`
    cut: f32,
}
voiced!(DuoVoice, |v: &DuoVoice| v.env.active());

/// One sample of the polyBLEP correction around a jump at phase 0 (`dt` the phase step).
#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// The Shaped wave at phase `t`: `shape` 0..1 morphs sine > triangle > saw > square (the saw
/// and square smoothed at their jumps so they don't alias). All four start on the way down through
/// the middle, as the saw does, so a mix of two next to each other keeps its fundamental: with the
/// square the other way up it was gone a third of the way there, an octave jump (#1361).
#[inline]
fn shaped(t: f32, dt: f32, shape: f32) -> f32 {
    let wave = |k: usize| match k {
        0 => -sin_t(t),
        1 => 4.0 * (fr(t + 0.25) - 0.5).abs() - 1.0,
        2 => 2.0 * t - 1.0 - blep(t, dt),
        _ => (if t < 0.5 { -1.0 } else { 1.0 }) - blep(t, dt) + blep(fr(t + 0.5), dt),
    };
    let x = shape.clamp(0.0, 1.0) * 3.0;
    let k = (x as usize).min(2);
    let f = x - k as f32;
    wave(k) * (1.0 - f) + wave(k + 1) * f
}

pub struct DuoSynth {
    p: Params,
    sr: f32,
    v: Vec<DuoVoice>,
    ev: Events,
    lfo_ph: f32,
    lfo_hold: f32,
    /// each note's own expression this block (bend, slide, pressure), if it has any
    nexpr: Vec<(u32, u8, [f32; 3])>,
    rng: crate::dsp_common::Rng,
    /// the plucks' own random numbers (their noise bursts)
    prng: crate::dsp_common::Rng,
    /// which voice a new note takes (#833)
    ages: Ages,
}

impl DuoSynth {
    pub fn new() -> Self {
        let voice = DuoVoice { note: 0, id: 0, ex: None, vel: 0.0, env: Adsr::default(), m_up: false, m_lvl: 0.0, a: Eng::new(), b: Eng::new(), s1: 0.0, s2: 0.0, g: 0.1, d: 1.0, tick: 0, cut: 0.0 };
        Self { ages: Ages::default(), p: Params::new(&DUO_INFO), sr: 48000.0, v: vec![voice; ALL_VOICES], ev: Events::new(), lfo_ph: 0.0, lfo_hold: 0.0, nexpr: Vec::with_capacity(128), rng: crate::dsp_common::Rng(0x1357_9bdf), prng: crate::dsp_common::Rng(0x2468_ace1) }
    }
}

impl Default for DuoSynth {
    fn default() -> Self {
        Self::new()
    }
}

/// A random number -1..1 (`Rng::bi`).
#[inline]
fn rnd(r: &mut crate::dsp_common::Rng) -> f32 {
    r.bi()
}

/// One engine's next sample at frequency `f`.
#[inline]
#[allow(clippy::too_many_arguments)]
fn engine(kind: usize, e: &mut Eng, f: f32, shape: f32, sr: f32, rng: &mut crate::dsp_common::Rng) -> f32 {
    let dt = (f / sr).min(0.5);
    match kind {
        // Noise: white, coloured from dark to bright by Shape
        1 => {
            let c = 0.02 + 0.98 * shape * shape;
            e.lp += c * (rnd(rng) - e.lp);
            e.lp
        }
        // Plucked: the string rings, its loss filter darker the lower Shape is
        // (the string is a delay line read a fractional length back: its length follows `f` as it
        // plays, so the pitch bend, a note's own bend and the Pitch slot move it like the other
        // engines - a Plucked and a Shaped engine stay together)
        2 => {
            if e.ks_len < 2 {
                return 0.0;
            }
            // (the loss filter is `d` samples late: the string is shorter by that much, and by no
            // more - half a sample at every Shape left bright high notes up to 38 cents sharp -
            // #1247)
            let d = 0.5 * (1.0 - shape);
            let delay = (sr / f.max(20.0) - d).clamp(1.0, (KS_MAX - 2) as f32);
            let mut at = e.ks_pos as f32 - delay;
            if at < 0.0 {
                at += KS_MAX as f32;
            }
            let i = (at as usize).min(KS_MAX - 1);
            let frac = at - i as f32;
            let j = if i + 1 == KS_MAX { 0 } else { i + 1 };
            // (the pluck's noise put in as the read head first reaches it)
            if i >= e.ks_pos && i < e.ks_lo {
                for s in &mut e.ks[i..e.ks_lo] {
                    *s = rnd(rng);
                }
                e.ks_lo = i;
            }
            if j == 0 && e.ks_pos == 0 && e.ks_lo > 0 {
                e.ks[0] = rnd(rng);
            }
            let out = e.ks[i] + (e.ks[j] - e.ks[i]) * frac;
            let y = (out * (1.0 - d) + e.ks_last * d) * 0.998;
            e.ks_last = out;
            e.ks[e.ks_pos] = y;
            e.ks_pos += 1;
            if e.ks_pos >= KS_MAX {
                e.ks_pos = 0;
                e.ks_lo = 0;
            }
            out
        }
        // Harmonic: eight partials, falling away steeply (dark) to gently (bright)
        3 => {
            let p = 2.5 - 2.0 * shape;
            let (mut s, mut norm) = (0.0, 0.0);
            for k in 1..=8 {
                let heard = crate::inst::near_top(k as f32 * f / sr);
                if heard <= 0.0 {
                    break;
                }
                let a = crate::inst::fexp(-p * (k as f32).ln()) * heard;
                s += sin_t(fr(e.ph * k as f32)) * a;
                norm += a;
            }
            e.ph = fr(e.ph + dt);
            if norm > 0.0 { s / norm } else { 0.0 }
        }
        // Shaped
        _ => {
            let s = shaped(e.ph, dt, shape);
            e.ph = fr(e.ph + dt);
            s
        }
    }
}

/// The LFO's value (-1..1) at phase `ph` for `shape` (sine, triangle, square, random: `hold`).
#[inline]
fn lfo_value(shape: usize, ph: f32, hold: f32) -> f32 {
    match shape {
        1 => 1.0 - 4.0 * (ph - 0.5).abs(),
        2 => if ph < 0.5 { 1.0 } else { -1.0 },
        3 => hold,
        _ => sin_t(ph),
    }
}

/// A modulation slot's source value for voice `x` (None: Off): the LFO, the mod envelope, the
/// velocity, the note's own slide and pressure (else the shared ones), the key.
#[inline]
fn slot_source(src: usize, x: &DuoVoice, lfo: f32, slide: f32, press: f32) -> Option<f32> {
    Some(match src {
        1 => lfo,
        2 => x.m_lvl,
        3 => x.vel,
        // (a note's own slide and pressure when it has them)
        4 => x.ex.map_or(slide, |e| e[1]),
        5 => x.ex.map_or(press, |e| e[2]),
        6 => (x.note as f32 - 60.0) / 60.0,
        _ => return None,
    })
}

/// The Pitch target's factor for `amount` (up to two octaves either way at full amount).
#[inline]
fn pitch_mod(amount: f32) -> f32 {
    if amount != 0.0 { fexp(amount * 24.0 * (std::f32::consts::LN_2 / 12.0)) } else { 1.0 }
}

/// A string plucked: a burst of noise goes into it, a sample at a time as each is first read (`ks_lo`
/// says how far), so whatever length the pitch reads it at - now or later in the note - there is a
/// pluck there. Until it is read, a place still holds the last note's string.
fn pluck(e: &mut Eng, rng: &mut crate::dsp_common::Rng) {
    // (a new seed for this note's string)
    let _ = rnd(rng);
    e.ks_lo = KS_MAX;
    e.ks_pos = 0;
    e.ks_len = 2;
    e.ks_last = 0.0;
}

impl Plugin for DuoSynth {
    basics!(DUO_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        // (the pedal up and nothing waiting, as the others - #1704)
        self.ev.let_go();
        for v in self.v.iter_mut() {
            v.env = Adsr::default();
            v.s1 = 0.0;
            v.s2 = 0.0;
        }
    }
    fn all_notes_off(&mut self) {
        self.ev.let_go();
        self.v.iter_mut().for_each(|v| v.env.gate_off());
    }
    fn per_note_expression(&self) -> bool {
        true
    }
    fn note_expression(&mut self, note: u8, bend: f32, slide: f32, pressure: f32) {
        self.note_expression_id(note, 0, bend, slide, pressure);
    }
    // notes told apart by id: two of one pitch (two MPE fingers) are two voices, each let go by
    // its own note-off and given its own expression
    fn note_ids(&self) -> bool {
        true
    }
    fn note_on_id(&mut self, offset: usize, note: u8, velocity: u8, id: u32) {
        // (a key struck again under the pedal is a new note: pedal-up doesn't end it - #512)
        if id == 0 {
            self.ev.3.retain(|h| !(h.0 == note && h.1 == 0));
        }
        self.ev.push_id((offset, note, velocity.max(1), id));
    }
    fn note_off_id(&mut self, offset: usize, note: u8, id: u32) {
        // the sustain pedal holds the note until it comes up, then lets it go by its own id (a
        // key pressed again meanwhile is another note, and keeps sounding)
        if self.ev.2 {
            // (bounded: a long pedalled passage keeps at most one entry a pitch once full)
            crate::inst::pedal_hold(&mut self.ev.3, note, id);
        } else {
            self.ev.push_id((offset, note, 0, id));
        }
    }
    fn note_expression_id(&mut self, note: u8, id: u32, bend: f32, slide: f32, pressure: f32) {
        if self.nexpr.len() < 128 {
            self.nexpr.push((id, note, [bend, slide, pressure]));
        }
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let g = |id: &str| self.p.get(id).unwrap_or(0.0);
        let (a_kind, b_kind) = (g("a_type") as usize, g("b_type") as usize);
        let (a_shape, b_shape) = (g("a_shape") / 100.0, g("b_shape") / 100.0);
        // (Octave A is a choice: -2, -1, 0, +1, +2)
        let a_mul = 2f32.powf(g("a_oct").round() - 2.0);
        let b_mul = 2f32.powf((g("b_pitch") + g("b_detune") / 100.0) / 12.0);
        let (a_lvl, b_lvl) = (g("a_level") / 100.0, g("b_level") / 100.0);
        let cutoff = g("cutoff");
        let k_res = 1.0 / (0.6 + (g("res") / 100.0).powi(2) * 12.0);
        let f_env = g("f_env") / 100.0;
        let sr = self.sr;
        let isr = 1.0 / sr;
        let ak = AdsrK::new(g("attack") * 0.001, g("decay") * 0.001, g("sustain") / 100.0, g("release") * 0.001, sr);
        let m_up = 1.0 / (g("m_attack") * 0.001 * sr).max(1.0);
        let m_dk = (-isr / (g("m_decay") * 0.001).max(1e-4)).exp();
        let lfo_inc = g("lfo_rate") * isr;
        let lfo_shape = g("lfo_shape") as usize;
        // (the slots' control names are fixed: no text is built on the audio thread)
        const SLOT_IDS: [[&str; 3]; 3] = [["m1_src", "m1_dst", "m1_amt"], ["m2_src", "m2_dst", "m2_amt"], ["m3_src", "m3_dst", "m3_amt"]];
        let slots: [(usize, usize, f32); 3] = std::array::from_fn(|k| (g(SLOT_IDS[k][0]) as usize, g(SLOT_IDS[k][1]) as usize, g(SLOT_IDS[k][2]) / 100.0));
        let level = db_to_gain(g("level"));
        let mut ev = std::mem::replace(&mut self.ev, Events::empty());
        let bend = ev.pitch(frames, sr);
        // the expression this block: slide (CC 74) and pressure
        let (slide, press) = (ev.9, ev.5);
        let ftab = pitch_table(bend);
        // each note's own expression this block: by its id, or (none) by its pitch
        let nexpr = std::mem::take(&mut self.nexpr);
        let expr_of = |id: u32, note: u8| nexpr.iter().find(|e| id != 0 && e.0 == id).or_else(|| nexpr.iter().find(|e| e.0 == 0 && e.1 == note)).map(|e| e.2);
        for x in self.v.iter_mut().filter(|x| x.env.active()) {
            // (only this block's own expression replaces a note's, as Granular keeps its voices'
            // bend: a released note is sent none, and its bend fell back mid-tail - #916; one
            // sent by pitch alone is the held key's, not an older note of that pitch fading out,
            // which it bent too - #917)
            let e = if x.id == 0 && x.env.releasing() { None } else { expr_of(x.id, x.note) };
            if let Some(e) = e {
                x.ex = Some(e);
            }
        }
        let mut rng = self.rng;
        let mut prng = self.prng;
        let gone = fading_step(sr);
        let (mut lfo_ph, mut lfo_hold) = (self.lfo_ph, self.lfo_hold);
        run_block_id(
            &mut self.v,
            &mut ev,
            io,
            frames,
            |v, note, vel, id| {
                let i = self.ages.take(v, MAX_VOICES).0;
                let x = &mut v[i];
                x.note = note;
                x.id = id;
                x.ex = expr_of(id, note);
                x.vel = vel as f32 / 127.0;
                x.env = Adsr::default();
                x.env.gate_on();
                x.m_up = true;
                x.m_lvl = 0.0;
                x.a.ph = 0.0;
                x.b.ph = 0.0;
                // (a reused voice starts with a quiet filter: the last note's state would click)
                x.s1 = 0.0;
                x.s2 = 0.0;
                x.tick = 0;
                // (the whole string is plucked, so however far its pitch goes down - a bend, the
                // mod envelope, the LFO - the note is never late; an engine that isn't Plucked has
                // no string, so switching to Plucked mid-note never wakes an old one)
                if a_kind == 2 {
                    pluck(&mut x.a, &mut prng);
                } else {
                    x.a.ks_len = 0;
                }
                if b_kind == 2 {
                    pluck(&mut x.b, &mut prng);
                } else {
                    x.b.ks_len = 0;
                }
            },
            // a note-off lets go of its own note's voice (by id; one already letting go just goes
            // on). With no voice of that id (taken by another note, or a source that lost it) it
            // lets go only voices of the pitch that have no id - never another finger's note;
            // without an id, every voice of the pitch
            |v, note, id| {
                let mine = id != 0 && v.iter().any(|x| x.id == id && x.env.active());
                v.iter_mut()
                    .filter(|x| x.env.active() && if mine { x.id == id } else if id != 0 { x.note == note && x.id == 0 } else { x.note == note })
                    .for_each(|x| x.env.gate_off())
            },
            |v| {
                // the LFO, shared by the voices
                let wrapped = lfo_ph + lfo_inc >= 1.0;
                lfo_ph = fr(lfo_ph + lfo_inc);
                if wrapped {
                    lfo_hold = rnd(&mut rng);
                }
                let lfo = lfo_value(lfo_shape, lfo_ph, lfo_hold);
                let mut out = 0.0;
                for x in v.iter_mut().filter(|x| x.sounding()) {
                    let e = x.env.next(&ak);
                    // the mod envelope: up, then down
                    if x.m_up {
                        x.m_lvl += m_up;
                        if x.m_lvl >= 1.0 {
                            x.m_lvl = 1.0;
                            x.m_up = false;
                        }
                    } else {
                        x.m_lvl *= m_dk;
                    }
                    // the modulation slots
                    let mut m = [0.0f32; 6];
                    for &(src, dst, amt) in &slots {
                        let Some(s) = slot_source(src, x, lfo, slide, press) else { continue };
                        m[dst.min(5)] += s * amt;
                    }
                    // pitch: up to two octaves either way at full amount
                    let pm = pitch_mod(m[0]);
                    // (and its own bend)
                    let nb = x.ex.map_or(1.0, |e| if e[0] != 0.0 { fexp(e[0] * (std::f32::consts::LN_2 / 12.0)) } else { 1.0 });
                    let f = ftab[x.note as usize & 127] * pm * nb;
                    let sa = engine(a_kind, &mut x.a, f * a_mul, (a_shape + m[2]).clamp(0.0, 1.0), sr, &mut rng);
                    let sb = engine(b_kind, &mut x.b, f * b_mul, (b_shape + m[3]).clamp(0.0, 1.0), sr, &mut rng);
                    let src = sa * a_lvl + sb * (b_lvl + m[4]).clamp(0.0, 1.0);
                    // the filter's tuning: every 16 samples (cutoff with the Filter Env and the
                    // Cutoff slots, in octaves)
                    if x.tick == 0 {
                        let octs = f_env * x.m_lvl * 5.0 + m[1] * 5.0;
                        let fc = (cutoff * fexp(octs * std::f32::consts::LN_2)).clamp(20.0, sr * 0.45);
                        x.g = (std::f32::consts::PI * fc / sr).tan();
                        x.d = 1.0 / (1.0 + x.g * (k_res + x.g));
                    }
                    x.tick = (x.tick + 1) & 15;
                    // a state-variable low-pass
                    let gg = x.g;
                    let hp = (src - (k_res + gg) * x.s1 - x.s2) * x.d;
                    let v1 = gg * hp;
                    let bp = v1 + x.s1;
                    let v2 = gg * bp;
                    let lp = v2 + x.s2;
                    x.s1 = bp + v1;
                    x.s2 = lp + v2;
                    let amp = (1.0 + m[5]).clamp(0.0, 2.0);
                    out += lp * e * amp * (0.35 + 0.65 * x.vel) * fading(&mut x.cut, gone);
                }
                let o = out * level * 0.5;
                (o, o)
            },
        );
        self.rng = rng;
        self.prng = prng;
        // (the host sends each note's expression again before the next block)
        let mut nexpr = nexpr;
        nexpr.clear();
        self.nexpr = nexpr;
        self.lfo_ph = lfo_ph;
        self.lfo_hold = lfo_hold;
        self.ev = ev;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp_common::test_util::crossings;

    fn play(set: &[(&str, f32)], midi: &[[u8; 3]]) -> Vec<f32> {
        let mut d = DuoSynth::new();
        d.prepare(48_000.0, 512, 2);
        for (k, v) in set {
            d.set_param(k, *v);
        }
        for m in midi {
            d.midi(0, *m);
        }
        d.note_on(0, 57, 110);
        let mut out = vec![];
        for _ in 0..40 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            d.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        out
    }

    /// A pluck writes nothing up front: its noise goes into the string as the read head first
    /// reaches it, so a burst of note-ons can't fill 9,728 samples each in one block (#397).
    #[test]
    fn a_pluck_fills_the_string_as_it_is_read() {
        let mut e = Eng::new();
        let mut rng = crate::dsp_common::Rng(1);
        pluck(&mut e, &mut rng);
        assert!(e.ks.iter().all(|&v| v == 0.0), "nothing written at the pluck");
        assert_eq!(e.ks_lo, KS_MAX, "all of it still to fill");
    }

    /// Notes told apart by id: two of one pitch are two voices, and one's note-off leaves the
    /// other sounding; a note moved by a MIDI effect (sounding A4, sent as A3) still gets its
    /// own expression by its id.
    #[test]
    fn notes_are_told_apart_by_id() {
        let mut d = DuoSynth::new();
        d.prepare(48_000.0, 512, 2);
        assert!(d.note_ids());
        d.note_on_id(0, 60, 100, 1);
        d.note_on_id(0, 60, 100, 2);
        let mut io = vec![vec![0.0f32; 512]; 2];
        d.process(&mut io, 512);
        assert_eq!(d.v.iter().filter(|x| x.env.active() && x.note == 60).count(), 2);
        d.note_off_id(0, 60, 1);
        d.process(&mut io, 512);
        let held: Vec<u32> = d.v.iter().filter(|x| x.env.active() && x.note == 60 && x.env.stage != 4).map(|x| x.id).collect();
        assert_eq!(held, vec![2]);
        // expression given for the pitch before a transpose reaches the note by its id
        d.note_on_id(0, 69, 100, 7);
        d.note_expression_id(57, 7, 12.0, 0.5, 0.0);
        d.process(&mut io, 512);
        assert_eq!(d.v.iter().find(|x| x.id == 7).and_then(|x| x.ex), Some([12.0, 0.5, 0.0]));
    }

    /// A plain keyboard (no note ids): pedal down, C played and let go, C struck again and held,
    /// pedal up - the key still down keeps sounding (#512).
    #[test]
    fn a_key_struck_again_under_the_pedal_stays() {
        let mut d = DuoSynth::new();
        d.prepare(48_000.0, 512, 2);
        let mut io = vec![vec![0.0f32; 512]; 2];
        d.midi(0, [0xB0, 64, 127]);
        d.note_on_id(0, 60, 100, 0);
        d.process(&mut io, 512);
        d.note_off_id(0, 60, 0);
        d.process(&mut io, 512);
        d.note_on_id(0, 60, 100, 0);
        d.process(&mut io, 512);
        d.midi(0, [0xB0, 64, 0]);
        d.process(&mut io, 512);
        assert!(d.v.iter().any(|x| x.env.active() && x.env.stage != 4), "the key still down sounds");
    }

    /// The sustain pedal lets each held-over note go by its own id: a key pressed again while
    /// the pedal is down keeps sounding when the pedal comes up. A note-off whose id no voice has
    /// never lets go of another finger's note.
    #[test]
    fn the_pedal_and_lost_note_offs_spare_other_notes() {
        let held = |d: &DuoSynth| -> Vec<u32> { d.v.iter().filter(|x| x.env.active() && x.env.stage != 4).map(|x| x.id).collect() };
        let mut d = DuoSynth::new();
        d.prepare(48_000.0, 512, 2);
        let mut io = vec![vec![0.0f32; 512]; 2];
        d.note_on_id(0, 60, 100, 1);
        d.midi(0, [0xB0, 64, 127]);
        d.note_off_id(0, 60, 1);
        d.process(&mut io, 512);
        assert_eq!(held(&d), vec![1], "the pedal holds it");
        d.note_on_id(0, 60, 100, 2);
        d.process(&mut io, 512);
        d.midi(0, [0xB0, 64, 0]);
        d.process(&mut io, 512);
        assert_eq!(held(&d), vec![2], "pedal up: the held-over note goes, the key still down stays");
        // a note-off for an id no voice has (its voice was taken): the other finger stays
        d.note_off_id(0, 60, 99);
        d.process(&mut io, 512);
        assert_eq!(held(&d), vec![2]);
        d.note_off_id(0, 60, 2);
        d.process(&mut io, 512);
        assert!(held(&d).is_empty());
    }

    /// Switching an engine to Plucked mid-note doesn't wake an old string: a voice started
    /// under another engine has none, so engine A stays silent until the next note plucks.
    #[test]
    fn switching_to_plucked_mid_note_wakes_no_old_string() {
        let mut d = DuoSynth::new();
        d.prepare(48_000.0, 512, 2);
        for (k, v) in [("a_type", 2.0), ("b_level", 0.0), ("release", 5.0)] {
            d.set_param(k, v);
        }
        let mut io = vec![vec![0.0f32; 512]; 2];
        d.note_on(0, 57, 110);
        d.process(&mut io, 512);
        d.note_off(0, 57);
        for _ in 0..20 {
            d.process(&mut io, 512);
        }
        // the next note under the Shaped engine, then Plucked chosen while it sounds
        d.set_param("a_type", 0.0);
        d.note_on(0, 57, 110);
        d.process(&mut io, 512);
        d.set_param("a_type", 2.0);
        d.process(&mut io, 512);
        d.process(&mut io, 512);
        let peak = io[0].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak < 1e-6, "an old string woke up: {peak}");
    }

    /// The Plucked engine follows the pitch bend like the other engines (two semitones up:
    /// about 12 % higher), so a Plucked and a Shaped engine stay together.
    #[test]
    fn a_plucked_string_bends() {
        let pluck = [("a_type", 2.0), ("a_shape", 0.0), ("b_level", 0.0), ("cutoff", 18000.0), ("f_env", 0.0), ("m1_amt", 0.0), ("m2_amt", 0.0)];
        // the period by autocorrelation (a string's noisy start crosses zero far more often than
        // its fundamental)
        let period = |x: &[f32]| -> f32 {
            let w = &x[9_600..9_600 + 4_800];
            let score = |lag: usize| -> f32 { (0..w.len() - lag).map(|i| w[i] * w[i + lag]).sum() };
            (60..600).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap() as f32
        };
        // bent while it rings: the note starts, then the wheel goes up
        let ringing = |bend: bool| -> Vec<f32> {
            let mut d = DuoSynth::new();
            d.prepare(48_000.0, 512, 2);
            for (k, v) in &pluck {
                d.set_param(k, *v);
            }
            d.note_on(0, 57, 110);
            let mut out = vec![];
            for b in 0..40 {
                if bend && b == 4 {
                    d.midi(0, [0xE0, 0x7F, 0x7F]);
                }
                let mut io = vec![vec![0.0f32; 512]; 2];
                d.process(&mut io, 512);
                out.extend_from_slice(&io[0]);
            }
            out
        };
        let (a, b) = (period(&ringing(false)), period(&ringing(true)));
        // A3 = 220 Hz: about 218 samples; two semitones up about 194
        assert!((a - 218.0).abs() < 3.0, "unbent period {a}");
        assert!((a / b - 1.122).abs() < 0.03, "{a} -> {b}");
    }

    /// A mod slot lowering the pitch - at the note-on (Velocity > Pitch) or just after it (the
    /// Mod Envelope > Pitch, rising in a millisecond) - never leaves a Plucked note silent for a
    /// stretch: the whole string is plucked, however long the pitch makes it.
    #[test]
    fn a_pitch_slot_lowering_a_pluck_doesnt_make_it_late() {
        // the first sample heard, and the quietest stretch of 32 samples in the first 512
        let heard = |src: f32, amt: f32| -> (usize, f32) {
            let set = [("a_type", 2.0), ("a_shape", 0.5), ("b_level", 0.0), ("cutoff", 18000.0), ("f_env", 0.0), ("attack", 1.0), ("m_attack", 1.0), ("m_decay", 8000.0), ("m1_src", src), ("m1_dst", 0.0), ("m1_amt", amt), ("m2_amt", 0.0)];
            let x = play(&set, &[]);
            let onset = x.iter().position(|v| v.abs() > 1e-3).unwrap_or(usize::MAX);
            let gap = x[48..512].chunks(32).map(|w| w.iter().fold(0.0f32, |m, v| m.max(v.abs()))).fold(f32::MAX, f32::min);
            (onset, gap)
        };
        // (at -50 %: about 10 semitones down - a string nearly twice as long)
        for (src, name) in [(3.0, "velocity"), (2.0, "mod envelope")] {
            for amt in [0.0, -50.0] {
                let (onset, gap) = heard(src, amt);
                assert!(onset < 48, "{name} {amt}: starts at {onset}");
                assert!(gap > 1e-3, "{name} {amt}: falls silent ({gap})");
            }
        }
    }

    #[test]
    fn each_note_bends_on_its_own() {
        let freq = |expr: Option<(u8, f32)>| {
            let mut d = DuoSynth::new();
            d.prepare(48_000.0, 512, 2);
            for (k, v) in [("a_shape", 0.0), ("b_level", 0.0), ("cutoff", 18000.0), ("f_env", 0.0), ("m1_amt", 0.0), ("m2_amt", 0.0)] {
                d.set_param(k, v);
            }
            d.note_on(0, 57, 110);
            let mut out = vec![];
            for _ in 0..40 {
                if let Some((note, bend)) = expr {
                    d.note_expression(note, bend, 0.5, 0.0);
                }
                let mut io = vec![vec![0.0f32; 512]; 2];
                d.process(&mut io, 512);
                out.extend_from_slice(&io[0]);
            }
            out[4800..4800 + 12_000].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 * 4.0
        };
        // A3 is 220 Hz; its own bend of an octave makes it 440; another note's bend leaves it
        assert!(DuoSynth::new().per_note_expression());
        assert!((freq(None) - 220.0).abs() < 8.0, "{}", freq(None));
        assert!((freq(Some((57, 12.0))) - 440.0).abs() < 12.0, "{}", freq(Some((57, 12.0))));
        assert!((freq(Some((64, 12.0))) - 220.0).abs() < 8.0, "{}", freq(Some((64, 12.0))));
    }

    /// A note bent up an octave by its own expression keeps that pitch through its release: the
    /// bend fell back to the note's own pitch as soon as the key was let go (#916).
    #[test]
    fn a_bent_notes_release_stays_bent() {
        let mut d = DuoSynth::new();
        d.prepare(48_000.0, 512, 2);
        for (k, v) in [("a_shape", 0.0), ("b_level", 0.0), ("cutoff", 18000.0), ("f_env", 0.0), ("m1_amt", 0.0), ("m2_amt", 0.0), ("release", 2000.0)] {
            d.set_param(k, v);
        }
        d.note_on(0, 57, 110);
        let block = |d: &mut DuoSynth| {
            let mut io = vec![vec![0.0f32; 512]; 2];
            d.process(&mut io, 512);
            io[0].clone()
        };
        for _ in 0..20 {
            d.note_expression(57, 12.0, 0.5, 0.0);
            block(&mut d);
        }
        d.note_off(0, 57);
        let mut tail = vec![];
        for _ in 0..30 {
            tail.extend(block(&mut d));
        }
        // (A3 is 220 Hz; bent an octave, 440 - counted over a quarter second of the release)
        let hz = crossings(&tail[2_400..2_400 + 12_000]) as f32 * 4.0;
        assert!((hz - 440.0).abs() < 12.0, "the release plays at {hz} Hz");
    }

    /// C4 struck again while its first note fades: an expression sent by pitch bends the held
    /// note, not the old one's tail (#917).
    #[test]
    fn a_pitch_expression_leaves_a_fading_note_of_that_pitch_alone() {
        let mut d = DuoSynth::new();
        d.prepare(48_000.0, 512, 2);
        d.set_param("release", 2000.0);
        let block = |d: &mut DuoSynth| {
            let mut io = vec![vec![0.0f32; 512]; 2];
            d.process(&mut io, 512);
        };
        d.note_on(0, 60, 100);
        block(&mut d);
        d.note_off(0, 60);
        block(&mut d);
        d.note_on(0, 60, 100);
        block(&mut d);
        d.note_expression(60, 12.0, 0.5, 0.0);
        block(&mut d);
        let fading: Vec<_> = d.v.iter().filter(|x| x.env.active() && x.env.releasing()).map(|x| x.ex).collect();
        let held: Vec<_> = d.v.iter().filter(|x| x.env.active() && !x.env.releasing()).map(|x| x.ex).collect();
        assert_eq!(fading, vec![None], "the fading C4 stays unbent");
        assert_eq!(held, vec![Some([12.0, 0.5, 0.0])], "the held C4 bends");
    }

    #[test]
    fn every_engine_sounds_and_stays_bounded() {
        for a in 0..DUO_ENGINES.len() {
            for b in 0..DUO_ENGINES.len() {
                let x = play(&[("a_type", a as f32), ("b_type", b as f32), ("cutoff", 12000.0)], &[]);
                let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                assert!(peak > 0.01 && peak < 2.0 && x.iter().all(|v| v.is_finite()), "{} + {}: {peak}", DUO_ENGINES[a], DUO_ENGINES[b]);
            }
        }
    }

    #[test]
    fn the_shaped_engine_plays_the_note() {
        // engine A alone, a sine (Shape 0), filter wide open: A3 = 220 Hz
        let x = play(&[("a_shape", 0.0), ("b_level", 0.0), ("cutoff", 18000.0), ("f_env", 0.0), ("m1_amt", 0.0), ("m2_amt", 0.0)], &[]);
        let n = crossings(&x[4800..4800 + 48_000 / 4]) as f32 * 4.0;
        assert!((n - 220.0).abs() < 6.0, "{n} Hz");
    }

    #[test]
    fn slide_opens_the_filter_and_pressure_shapes_the_tone() {
        // the default slots: Slide > Cutoff, Pressure > Shape A; a dark start
        let base = [("cutoff", 300.0), ("f_env", 0.0)];
        // (the highs: how much the sound bends from sample to sample)
        let energy = |x: &[f32]| x[4800..].windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).sum::<f32>();
        let closed = energy(&play(&base, &[]));
        // CC 74 at full: the cutoff rises by up to 2.5 octaves - more high content
        let opened = energy(&play(&base, &[[0xB0, 74, 127]]));
        assert!(opened > closed * 1.5, "slide: {closed} -> {opened}");
        let pressed = play(&base, &[[0xD0, 127, 0]]);
        assert!(pressed.iter().zip(play(&base, &[])).any(|(a, b)| (a - b).abs() > 1e-3), "pressure changes it");
    }
}

/// A pluck puts noise only into as much string as the note reads, as it reads it, not into all
/// 9,728 samples on every note (#397); the string still sounds.
#[cfg(test)]
mod pluck_tests {
    use super::*;

    #[test]
    fn a_pluck_fills_only_the_string_it_plays() {
        let mut e = Eng::new();
        e.ks.iter_mut().for_each(|s| *s = 7.0);
        let mut rng = crate::dsp_common::Rng(0x1234_5678);
        pluck(&mut e, &mut rng);
        assert!(e.ks.iter().all(|s| *s == 7.0), "nothing written at the pluck");
        // 440 Hz at 48 kHz: about 109 samples of string
        let mut peak = 0.0f32;
        for _ in 0..2_000 {
            peak = peak.max(engine(2, &mut e, 440.0, 0.5, 48_000.0, &mut rng).abs());
        }
        let touched = e.ks.iter().filter(|s| **s != 7.0).count();
        assert!(peak > 0.05, "it sounds: {peak}");
        assert!(touched < 2_300, "only what it read and wrote: {touched} samples");
    }
}
