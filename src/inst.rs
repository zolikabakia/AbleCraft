//! AbleCraft's own instruments beyond the borrowed synth, sampler and drum kit: an FM synth, a
//! wavetable synth, an electric piano, two physical models (a struck bar and a plucked string)
//! and six single drum synths. Each is a small polyphonic engine written here; names, controls
//! and sound are AbleCraft's own.

use crate::fx::{Params, lin, log};
use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, Unit, db_to_gain};
use std::f32::consts::TAU;

const MAX_VOICES: usize = 16;
/// The voices of a synth: those notes play on, and those a new note took (`Ages::take`).
const ALL_VOICES: usize = MAX_VOICES + TAKEN;
const MAX_EVENTS: usize = 512;

/// Note events waiting for the next block: (offset, note, velocity; 0 = note off), plus the
/// player's pitch bend (semitones), the sustain pedal and the notes it is holding (pitch and
/// note id: the pedal coming up lets each go by its own id), the mod
/// wheel and pressure (0..1), the vibrato's phase, the pitch bend range (semitones, set with
/// RPN 0), which RPN is picked (bit 1: CC 101 = 0, bit 2: CC 100 = 0) and the slide (CC 74,
/// 0..1: an MPE controller's up-down, or a clip's note expression).
struct Events(Vec<(usize, u8, u8, u32)>, f32, bool, Vec<(u8, u32)>, f32, f32, f32, f32, u8, f32);
impl Events {
    fn new() -> Self {
        // (room for the note-ons and as many note-offs again, and for the pedal's held notes:
        // nothing is asked for while sound plays)
        Self(Vec::with_capacity(queue_room(MAX_EVENTS)), 0.0, false, Vec::with_capacity(128), 0.0, 0.0, 0.0, 2.0, 0, 0.0)
    }
    /// A stand-in held while a block takes the real one (`std::mem::replace` in `process`): it
    /// asks for no memory, so no block allocates on the audio thread.
    fn empty() -> Self {
        Self(Vec::new(), 0.0, false, Vec::new(), 0.0, 0.0, 0.0, 2.0, 0, 0.0)
    }
    /// The pitch offset for this block (semitones): the pitch bend plus a vibrato (5.5 Hz,
    /// up to half a semitone) as deep as the mod wheel or pressure, whichever is further in.
    fn pitch(&mut self, frames: usize, sr: f32) -> f32 {
        let depth = self.4.max(self.5);
        let vib = if depth > 0.001 { (TAU * self.6).sin() * 0.5 * depth } else { 0.0 };
        self.6 = fr(self.6 + 5.5 * frames as f32 / sr.max(1.0));
        self.1 + vib
    }
    /// Panic or Stop: the sustain pedal is up and holds nothing, and no note waits to start
    /// (else every note-off after it would be held, and notes would hang).
    fn let_go(&mut self) {
        self.0.clear();
        self.2 = false;
        self.3.clear();
    }
    fn push(&mut self, e: (usize, u8, u8)) {
        self.push_id((e.0, e.1, e.2, 0));
    }
    /// An event with its note's id (`Plugin::note_on_id`; 0: none), by `queue_note`.
    fn push_id(&mut self, e: NoteEv) {
        queue_note(&mut self.0, e, MAX_EVENTS);
    }
}

/// The sustain pedal holds note `note` (`id`, 0: none) until it comes up. A note already held
/// is held once. The list never grows past 128 (it was made with that room): when full, each
/// pitch keeps one entry that lets the whole pitch go at pedal-up - put in order in place, so
/// nothing is asked for on the audio thread.
pub(crate) fn pedal_hold(list: &mut Vec<(u8, u32)>, note: u8, id: u32) {
    if list.iter().any(|h| h.0 == note && (h.1 == id || h.1 == 0)) {
        return;
    }
    if list.len() >= 128 {
        list.sort_unstable_by_key(|h| h.0);
        list.dedup_by_key(|h| h.0);
        list.iter_mut().for_each(|h| h.1 = 0);
        if list.iter().any(|h| h.0 == note) {
            return;
        }
    }
    list.push((note, id));
}

/// A note event waiting for a block: offset, note, velocity (0: a note-off) and note id.
pub(crate) type NoteEv = (usize, u8, u8, u32);

/// The room a note queue taking `ons` note-ons is made with: as many note-offs again, and one
/// for each pitch (see `queue_note`).
pub(crate) const fn queue_room(ons: usize) -> usize {
    2 * ons + 128
}

/// Queues note event `e` in `q` (made with `queue_room(ons)`): past `ons` waiting, new notes
/// are dropped. A note-off is never lost - it would hang its note - and never makes the queue
/// grow past its room: in a burst that has filled it, a note-off whose note-on still waits takes
/// that out (the note never starts), a repeat of one waiting is dropped, and any other lets go
/// of its whole pitch (id 0), once per pitch.
pub(crate) fn queue_note(q: &mut Vec<NoteEv>, e: NoteEv, ons: usize) {
    if e.2 != 0 {
        if q.len() < ons {
            q.push(e);
        }
        return;
    }
    if q.len() < 2 * ons {
        q.push(e);
        return;
    }
    if let Some(k) = q.iter().rposition(|x| x.2 != 0 && x.1 == e.1 && x.3 == e.3) {
        q.remove(k);
    } else if !q.iter().any(|x| x.2 == 0 && x.1 == e.1 && (x.3 == e.3 || x.3 == 0)) {
        q.push((e.0, e.1, 0, 0));
    }
}

/// Puts a note queue in offset order, keeping the order of events at one offset (a note-on
/// before its note-off): an insertion sort in place - the queue is nearly in order already, and
/// a stable library sort may ask for memory on a busy block.
pub(crate) fn sort_by_offset(q: &mut [NoteEv]) {
    for i in 1..q.len() {
        let mut j = i;
        while j > 0 && q[j - 1].0 > q[j].0 {
            q.swap(j - 1, j);
            j -= 1;
        }
    }
}

/// e^x for the drums' envelopes (x at most 0), about a hundred times cheaper than `exp` and
/// within 1e-5 of it: 2^(x / ln 2) from the float's exponent bits and a short polynomial.
#[inline]
pub fn fexp(x: f32) -> f32 {
    // (below e^-20 - about 2e-9 - an envelope is silent: zero, before it shrinks into the
    // slow tiny numbers)
    if x < -20.0 {
        return 0.0;
    }
    let y = x.min(80.0) * std::f32::consts::LOG2_E;
    // (whole part by a plain conversion, rounded down for negatives: no library call)
    let mut i = y as i32;
    if (i as f32) > y {
        i -= 1;
    }
    let f = y - i as f32;
    let p = 1.0 + f * (std::f32::consts::LN_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_1 + f * (0.001_333_6 + f * (0.000_154_0 + f * 0.000_015_3))))));
    let bits = ((i + 127).clamp(0, 254) as u32) << 23;
    p * f32::from_bits(bits)
}

/// sin(2 pi t) for a phase `t` in turns (any size), about four times cheaper than `sin` and
/// within 4e-6 of it: the phase folded to a quarter turn (no library calls), then a short odd
/// polynomial.
#[inline]
pub fn sin_t(t: f32) -> f32 {
    // to -0.5..0.5 by an integer conversion (rounding to nearest)
    // (no branches: a phase's quarter is random to the processor, so guessing them costs more
    // than the sum itself)
    let r = (t + 0.5f32.copysign(t)) as i32;
    let x = t - r as f32;
    // to -0.25..0.25: sin is symmetric about the quarter turns
    let x = (0.25 - (x.abs() - 0.25).abs()).copysign(x);
    let a = x * std::f32::consts::TAU;
    let a2 = a * a;
    a * (1.0 + a2 * (-1.0 / 6.0 + a2 * (1.0 / 120.0 + a2 * (-1.0 / 5040.0 + a2 * (1.0 / 362_880.0)))))
}

const INV_TAU: f32 = 1.0 / std::f32::consts::TAU;

/// The part after the point (like `fract`), without the library call `fract` makes on
/// processors where rounding isn't one instruction: a phase kept in 0..1.
#[inline]
pub fn fr(p: f32) -> f32 {
    p - (p as i32) as f32
}

/// Each note's pitch in Hz for this block (the bend holds still within a block), so the
/// instruments look it up instead of working out a power every sample.
fn pitch_table(bend: f32) -> [f32; 128] {
    std::array::from_fn(|k| mtof(k as f32 + bend))
}

/// A note's frequency in the Set's tuning (`note` may carry a pitch bend).
fn mtof(note: f32) -> f32 {
    // (the shared lookup: a track's own tuning while its devices play, else the Set's; a bent
    // note blends the offsets of the keys either side, so a bend past half a semitone glides
    // instead of jumping to the next key's offset)
    let n = note.clamp(0.0, 127.0);
    let lo = n.floor();
    let f = n - lo;
    let c0 = soundcraft_dsp::tune_cents(lo as u8);
    let cents = if f > 0.0 { c0 + (soundcraft_dsp::tune_cents((lo as u8).saturating_add(1).min(127)) - c0) * f } else { c0 };
    440.0 * 2f32.powf((note + cents / 100.0 - 69.0) / 12.0)
}

/// A plain ADSR envelope (times in seconds, sustain 0..1).
#[derive(Clone, Copy, Default)]
struct Adsr {
    stage: u8,
    level: f32,
}
impl Adsr {
    fn gate_on(&mut self) {
        self.stage = 1;
    }
    fn gate_off(&mut self) {
        if self.stage != 0 {
            self.stage = 4;
        }
    }
    fn active(&self) -> bool {
        self.stage != 0
    }
    /// Let go and fading out (the release stage).
    fn releasing(&self) -> bool {
        self.stage == 4
    }
    fn next(&mut self, k: &AdsrK) -> f32 {
        let s = k.s;
        match self.stage {
            1 => {
                self.level += k.up;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = 2;
                }
            }
            2 => {
                self.level = s + (self.level - s) * k.dk;
                if (self.level - s).abs() < 1e-4 {
                    self.stage = 3;
                }
            }
            3 => self.level = s,
            4 => {
                self.level *= k.rk;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.stage = 0;
                }
            }
            _ => self.level = 0.0,
        }
        self.level
    }
}

/// An envelope's settings as the steps it takes each sample (worked out once a block).
struct AdsrK {
    up: f32,
    dk: f32,
    s: f32,
    rk: f32,
}
impl AdsrK {
    fn new(a: f32, d: f32, s: f32, r: f32, sr: f32) -> Self {
        Self { up: 1.0 / (a.max(0.0005) * sr), dk: (-1.0 / (d.max(0.001) * sr)).exp(), s, rk: (-1.0 / (r.max(0.001) * sr)).exp() }
    }
}

/// Which voice a new note takes: a free one, else the one started longest ago. (The quietest
/// was taken before, and a voice just started sits at level 0 in its attack: with every voice
/// sounding, the second note of a chord took the voice the first had just taken, and only one
/// new note sounded while older notes rang on - #833.) Counts the starts, without asking for
/// memory: up to `AGES` voices, any past them counted as the oldest.
#[derive(Clone)]
pub(crate) struct Ages {
    next: u64,
    born: [u64; AGES],
}
const AGES: usize = 128;
impl Default for Ages {
    fn default() -> Self {
        Self { next: 0, born: [0; AGES] }
    }
}
impl Ages {
    /// The voice for a new note, of those whose sounding (`on`) is given in turn; marked as
    /// started now.
    pub(crate) fn pick(&mut self, on: impl Iterator<Item = bool>) -> usize {
        let mut best = (u64::MAX, 0usize);
        let mut chosen = None;
        for (i, on) in on.enumerate() {
            if !on {
                chosen = Some(i);
                break;
            }
            let born = self.born.get(i).copied().unwrap_or(0);
            if born < best.0 {
                best = (born, i);
            }
        }
        let i = chosen.unwrap_or(best.1);
        self.next += 1;
        if let Some(b) = self.born.get_mut(i) {
            *b = self.next;
        }
        i
    }
    /// The voice for a new note, of an instrument's voices `v`: `own` of its own, then `TAKEN` for those
    /// fading out. One that still sounds goes there and fades in a few milliseconds (`fading`): cut dead,
    /// it clicked (#1792). Returns the voice, and where the one it played went.
    pub(crate) fn take<V: Voiced>(&mut self, v: &mut [V], own: usize) -> (usize, Option<usize>) {
        let first = v.len() - TAKEN;
        let (playing, going) = v.split_at_mut(first);
        let i = self.pick(playing[..own.min(first)].iter().map(V::sounding));
        let mut to = None;
        if playing[i].sounding() {
            // (a free one, else the one nearest its end)
            let left = |x: &mut V| if x.sounding() { *x.cut() } else { -1.0 };
            let k = (0..TAKEN).min_by(|a, b| left(&mut going[*a]).total_cmp(&left(&mut going[*b]))).unwrap_or(0);
            std::mem::swap(&mut playing[i], &mut going[k]);
            *going[k].cut() = 1.0;
            to = Some(first + k);
        }
        *playing[i].cut() = 0.0;
        (i, to)
    }
}

/// How many voices an instrument has beside its own, for those a new note took: as many as the most any
/// has, so a chord that takes every one of them cuts none off (with four, a fifth note's was).
pub(crate) const TAKEN: usize = 16;

/// A voice as `Ages::take` sees it.
pub(crate) trait Voiced {
    /// Whether it sounds (one whose `cut` ran out doesn't).
    fn sounding(&self) -> bool;
    /// How much of it is left as it fades out, taken by another note: 1 to 0, then below 0; 0 before.
    fn cut(&mut self) -> &mut f32;
}

/// The level of a voice as it fades out, `step` less each sample (all of it while no note took it).
#[inline]
pub(crate) fn fading(cut: &mut f32, step: f32) -> f32 {
    if *cut == 0.0 {
        return 1.0;
    }
    *cut -= step;
    if *cut <= 0.0 {
        *cut = -1.0;
    }
    cut.max(0.0)
}

/// `fading`'s step at `sr`: a taken voice is gone in 5 ms.
pub(crate) fn fading_step(sr: f32) -> f32 {
    1.0 / (0.005 * sr.max(1.0))
}

macro_rules! voiced {
    ($voice:ty, $on:expr) => {
        impl Voiced for $voice {
            fn sounding(&self) -> bool {
                #[allow(clippy::redundant_closure_call)]
                let on: bool = ($on)(self);
                on && self.cut >= 0.0
            }
            fn cut(&mut self) -> &mut f32 {
                &mut self.cut
            }
        }
    };
}
voiced!(FmVoice, |v: &FmVoice| v.env.active());
voiced!(WtVoice, |v: &WtVoice| v.env.active());
voiced!(EpVoice, |v: &EpVoice| v.on);
voiced!(MalVoice, |v: &MalVoice| v.on);
voiced!(StrVoice, |v: &StrVoice| v.on);
voiced!(DrumVoice, |v: &DrumVoice| v.on);

macro_rules! basics {
    ($info:expr) => {
        crate::dsp_common::plugin_basics!($info);
        fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
            // (a key struck again under the pedal is a new note: pedal-up doesn't end it)
            self.ev.3.retain(|h| !(h.0 == note && h.1 == 0));
            self.ev.push((offset, note, velocity.max(1)));
        }
        fn note_off(&mut self, offset: usize, note: u8) {
            // the sustain pedal holds the note until it comes up
            if self.ev.2 {
                pedal_hold(&mut self.ev.3, note, 0);
            } else {
                self.ev.push((offset, note, 0));
            }
        }
        fn midi(&mut self, offset: usize, msg: [u8; 3]) {
            match (msg[0] & 0xF0, msg[1]) {
                // pitch bend, two semitones either way
                (0xE0, _) => {
                    let v = ((msg[2] as i32 & 0x7F) << 7 | (msg[1] as i32 & 0x7F)) - 8192;
                    self.ev.1 = v as f32 / 8192.0 * self.ev.7;
                }
                // RPN 0 (pitch bend range): CC 101 and 100 at 0 pick it, CC 6 sets the semitones
                (0xB0, 101) => self.ev.8 = if msg[2] == 0 { self.ev.8 | 1 } else { self.ev.8 & !1 },
                (0xB0, 100) => self.ev.8 = if msg[2] == 0 { self.ev.8 | 2 } else { self.ev.8 & !2 },
                // (an NRPN picked instead: the data after it is not the bend range - #1120)
                (0xB0, 98 | 99) => self.ev.8 = 0,
                (0xB0, 6) if self.ev.8 == 3 => {
                    // a bend already held follows the new range: it is kept as the wheel's
                    // position times the range, and the range is never below 1 (#919)
                    let range = (msg[2] & 0x7F).clamp(1, 48) as f32;
                    self.ev.1 *= range / self.ev.7;
                    self.ev.7 = range;
                }
                // the sustain pedal; Reset All Controllers lifts it, with bend, mod wheel, pressure
                // and slide back to rest (the notes it held rang on - #1365)
                (0xB0, 64 | 121) => {
                    let down = msg[1] == 64 && msg[2] >= 64;
                    if msg[1] == 121 {
                        self.ev.1 = 0.0;
                        self.ev.4 = 0.0;
                        self.ev.5 = 0.0;
                        self.ev.9 = 0.0;
                    }
                    if !down {
                        // (emptied in place: the list keeps its room for the next pedal)
                        while let Some((n, id)) = self.ev.3.pop() {
                            self.ev.push_id((offset, n, 0, id));
                        }
                    }
                    self.ev.2 = down;
                }
                // the mod wheel, channel pressure and key pressure deepen the vibrato
                (0xB0, 1) => self.ev.4 = (msg[2] & 0x7F) as f32 / 127.0,
                (0xD0, _) => self.ev.5 = (msg[1] & 0x7F) as f32 / 127.0,
                // slide (MPE's third dimension), for the instruments that use it
                (0xB0, 74) => self.ev.9 = (msg[2] & 0x7F) as f32 / 127.0,
                (0xA0, _) => self.ev.5 = (msg[2] & 0x7F) as f32 / 127.0,
                (0xB0, 120 | 123) => {
                    self.ev.4 = 0.0;
                    self.ev.5 = 0.0;
                    self.ev.9 = 0.0;
                    self.all_notes_off();
                    // All Sound Off: silent at once, release tails included
                    if msg[1] == 120 {
                        self.reset();
                    }
                }
                _ => {}
            }
        }
    };
}

/// Runs a block for a voice-based instrument: applies the note events at their offsets and asks
/// `render` for one stereo sample at a time (`run_block_id`, the notes' ids left out).
fn run_block<S>(state: &mut S, ev: &mut Events, io: &mut [Vec<f32>], frames: usize, mut on: impl FnMut(&mut S, u8, u8), mut off: impl FnMut(&mut S, u8), render: impl FnMut(&mut S) -> (f32, f32)) {
    run_block_id(state, ev, io, frames, |s, note, vel, _| on(s, note, vel), |s, note, _| off(s, note), render);
}

/// `run_block` for an instrument that tells notes apart by id (the Duo Synth): `on` and `off`
/// get each event's note id too (0: none).
#[allow(clippy::type_complexity)]
fn run_block_id<S>(state: &mut S, ev: &mut Events, io: &mut [Vec<f32>], frames: usize, mut on: impl FnMut(&mut S, u8, u8, u32), mut off: impl FnMut(&mut S, u8, u32), mut render: impl FnMut(&mut S) -> (f32, f32)) {
    let nc = io.len().min(2);
    let n = frames.min(io.iter().map(|c| c.len()).min().unwrap_or(0));
    sort_by_offset(&mut ev.0);
    let mut k = 0;
    for i in 0..n {
        while k < ev.0.len() && ev.0[k].0 <= i {
            let (_, note, vel, id) = ev.0[k];
            if vel == 0 { off(state, note, id) } else { on(state, note, vel, id) }
            k += 1;
        }
        let (l, r) = render(state);
        if nc > 0 {
            io[0][i] = l;
        }
        if nc > 1 {
            io[1][i] = r;
        }
    }
    // anything past the block end comes first next time
    while k < ev.0.len() {
        let (_, note, vel, id) = ev.0[k];
        if vel == 0 { off(state, note, id) } else { on(state, note, vel, id) }
        k += 1;
    }
    ev.0.clear();
}

// ------------------------------------------------------------------ Duo Synth (inst/duo.rs)

mod duo;
pub use duo::{DUO_INFO, DuoSynth};

// ------------------------------------------------------------------ FM Synth

static FM_PARAMS: [ParamInfo; 10] = [
    lin("ratio", "Mod Ratio", 0.5, 16.0, 2.0, Unit::None),
    lin("index", "Mod Amount", 0.0, 10.0, 3.0, Unit::None),
    lin("feedback", "Feedback", 0.0, 100.0, 0.0, Unit::Percent),
    log("mod_decay", "Mod Decay", 5.0, 5000.0, 400.0, Unit::Ms),
    log("attack", "Attack", 1.0, 5000.0, 2.0, Unit::Ms),
    log("decay", "Decay", 5.0, 8000.0, 600.0, Unit::Ms),
    lin("sustain", "Sustain", 0.0, 100.0, 60.0, Unit::Percent),
    log("release", "Release", 5.0, 8000.0, 300.0, Unit::Ms),
    lin("velocity", "Vel > Mod", 0.0, 100.0, 50.0, Unit::Percent),
    lin("level", "Level", -36.0, 6.0, -8.0, Unit::Db),
];
pub static FM_INFO: PluginInfo = PluginInfo { id: "fm_synth", name: "FM Synth", short_name: "FM", category: Category::Instrument, params: &FM_PARAMS, is_instrument: true, audiosuite: false };

#[derive(Clone, Copy, Default)]
struct FmVoice {
    note: u8,
    vel: f32,
    pc: f32,
    pm: f32,
    prev: f32,
    menv: f32,
    env: Adsr,
    /// see `Voiced`, as in every synth's voice
    cut: f32,
}

/// Two operators: a modulator that shapes the carrier's tone, with its own decay and feedback.
pub struct FmSynth {
    p: Params,
    sr: f32,
    v: [FmVoice; ALL_VOICES],
    ev: Events,
    /// which voice a new note takes (#833)
    ages: Ages,
}
impl FmSynth {
    pub fn new() -> Self {
        Self { ages: Ages::default(), p: Params::new(&FM_INFO), sr: 48000.0, v: [FmVoice::default(); ALL_VOICES], ev: Events::new() }
    }
}
impl Plugin for FmSynth {
    basics!(FM_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        // (the pedal up and nothing waiting, here and in the others - #1526)
        self.ev.let_go();
        self.v = [FmVoice::default(); ALL_VOICES];
    }
    fn all_notes_off(&mut self) {
        self.ev.let_go();
        self.v.iter_mut().for_each(|v| v.env.gate_off());
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let g = |i: usize| self.p.g(i);
        let (ratio, index, fb, mdec) = (g(0), g(1), g(2) / 100.0 * 1.5, g(3) * 0.001);
        let (a, d, s, r) = (g(4) * 0.001, g(5) * 0.001, g(6) / 100.0, g(7) * 0.001);
        let vel_k = g(8) / 100.0;
        let level = db_to_gain(g(9));
        let sr = self.sr;
        let mk = (-1.0 / (mdec * sr)).exp();
        let ak = AdsrK::new(a, d, s, r, sr);
        let isr = 1.0 / sr;
        let mut ev = std::mem::replace(&mut self.ev, Events::empty());
        let bend = ev.pitch(frames, sr);
        let ftab = pitch_table(bend);
        // (how much modulation each key takes before the tones it makes - the modulator's own, and about
        // as many either side of the note as the amount, and one or two more - reach 0.45 of the sample rate:
        // they folded back, out of tune - #1795)
        let most: [f32; 128] = std::array::from_fn(|k| ((0.45 * sr - ftab[k]) / (ftab[k] * ratio).max(1e-3) - 1.5).max(0.0));
        let gone = fading_step(sr);
        run_block(
            &mut self.v,
            &mut ev,
            io,
            frames,
            |v, note, vel| {
                let i = self.ages.take(v, MAX_VOICES).0;
                v[i] = FmVoice { note, vel: vel as f32 / 127.0, menv: 1.0, ..FmVoice::default() };
                v[i].env.gate_on();
            },
            |v, note| v.iter_mut().filter(|x| x.note == note).for_each(|x| x.env.gate_off()),
            |v| {
                let mut out = 0.0;
                for x in v.iter_mut().filter(|x| x.sounding()) {
                    let f = ftab[x.note as usize & 127];
                    let e = x.env.next(&ak);
                    let m = sin_t(x.pm + x.prev * fb * INV_TAU);
                    x.prev = m;
                    let amount = (index * (0.25 + 0.75 * x.menv) * (1.0 - vel_k + vel_k * x.vel)).min(most[x.note as usize & 127]);
                    out += sin_t(x.pc + amount * m * INV_TAU) * e * (0.4 + 0.6 * x.vel) * fading(&mut x.cut, gone);
                    x.pc = fr(x.pc + f * isr);
                    x.pm = fr(x.pm + f * ratio * isr);
                    x.menv *= mk;
                }
                let o = out * level * 0.5;
                (o, o)
            },
        );
        self.ev = ev;
    }
}

// ------------------------------------------------------------------ Wavetable Synth

const TABLE_LEN: usize = 2048;
const TABLES: usize = 8;
static WT_PARAMS: [ParamInfo; 10] = [
    lin("position", "Position", 0.0, 100.0, 30.0, Unit::Percent),
    lin("detune", "Unison Detune", 0.0, 50.0, 10.0, Unit::Cents),
    log("cutoff", "Cutoff", 30.0, 18000.0, 6000.0, Unit::Hz),
    lin("resonance", "Resonance", 0.0, 100.0, 15.0, Unit::Percent),
    lin("env_pos", "Env > Position", -100.0, 100.0, 0.0, Unit::Percent),
    log("attack", "Attack", 1.0, 5000.0, 5.0, Unit::Ms),
    log("decay", "Decay", 5.0, 8000.0, 800.0, Unit::Ms),
    lin("sustain", "Sustain", 0.0, 100.0, 70.0, Unit::Percent),
    log("release", "Release", 5.0, 8000.0, 400.0, Unit::Ms),
    lin("level", "Level", -36.0, 6.0, -10.0, Unit::Db),
];
pub static WT_INFO: PluginInfo = PluginInfo { id: "wavetable_synth", name: "Wavetable Synth", short_name: "Wavetbl", category: Category::Instrument, params: &WT_PARAMS, is_instrument: true, audiosuite: false };

/// The eight waves the position sweeps through, from a pure sine to buzzy and vocal shapes, in
/// each of `WT_BANDS` (made once: they never change).
fn wt_tables() -> std::sync::Arc<Vec<Vec<Vec<f32>>>> {
    static T: std::sync::OnceLock<std::sync::Arc<Vec<Vec<Vec<f32>>>>> = std::sync::OnceLock::new();
    T.get_or_init(|| std::sync::Arc::new(build_tables())).clone()
}

fn build_tables() -> Vec<Vec<Vec<f32>>> {
    let harmonics = |k: usize, h: usize| -> f32 {
        let h = h as f32;
        match k {
            0 => if h == 1.0 { 1.0 } else { 0.0 },
            1 => if (h as usize) % 2 == 1 { 1.0 / (h * h) } else { 0.0 },
            2 => 1.0 / (h * h * 0.5 + 0.5),
            3 => 1.0 / h,
            4 => if (h as usize) % 2 == 1 { 1.0 / h } else { 0.0 },
            5 => 1.0 / h.sqrt() * if (h as usize).is_multiple_of(3) { 0.2 } else { 1.0 },
            6 => (-((h - 6.0) * (h - 6.0)) / 6.0).exp() + 0.5 * (-((h - 14.0) * (h - 14.0)) / 10.0).exp() + if h == 1.0 { 0.6 } else { 0.0 },
            _ => [1.0, 0.0, 0.7, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.3, 0.0, 0.25].get(h as usize - 1).copied().unwrap_or(0.0),
        }
    };
    // [band][table]: each band the tables with their harmonics up to `WT_BANDS[band]` (the last
    // the whole table, made exactly as before), all at the whole table's level
    let mut bands: Vec<Vec<Vec<f32>>> = vec![Vec::with_capacity(TABLES); WT_BANDS.len()];
    for k in 0..TABLES {
        let mut t = vec![0.0f32; TABLE_LEN];
        let mut cut: Vec<Vec<f32>> = Vec::with_capacity(WT_BANDS.len());
        for h in 1..=48 {
            let a = harmonics(k, h);
            if a != 0.0 {
                for (i, s) in t.iter_mut().enumerate() {
                    *s += a * (TAU * h as f32 * i as f32 / TABLE_LEN as f32).sin();
                }
            }
            if WT_BANDS.contains(&h) && h < 48 {
                cut.push(t.clone());
            }
        }
        let peak = t.iter().fold(0.0f32, |m, x| m.max(x.abs())).max(1e-6);
        cut.push(t);
        for (b, mut w) in cut.into_iter().enumerate() {
            w.iter_mut().for_each(|x| *x /= peak);
            bands[b].push(w);
        }
    }
    bands
}

/// The harmonic counts the Wavetable's tables are kept band-limited at (the last, 48, the
/// whole table): a note plays the band whose top harmonic stays under half the sample rate.
const WT_BANDS: [usize; 11] = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48];

/// Which of `WT_BANDS` a step of `inc` (cycles a sample) plays: the whole table while its 48th
/// harmonic stays under half the sample rate - every note up to about B4 at 48 kHz, as before -
/// else the fullest band that does (the harmonics above folded back across the band, #776).
fn wt_band(inc: f32) -> usize {
    let room = if inc > 0.0 { 0.5 / inc } else { f32::MAX };
    WT_BANDS.iter().rposition(|h| *h as f32 <= room).unwrap_or(0)
}

#[derive(Clone)]
struct WtVoice {
    note: u8,
    vel: f32,
    ph: [f32; 3],
    env: Adsr,
    f: Biquad,
    /// The same filter for what the outer oscillators lean left and right
    side: Biquad,
    cut: f32,
}

/// Three slightly detuned oscillators reading waves that morph into each other, through a
/// resonant low-pass filter.
pub struct WavetableSynth {
    p: Params,
    sr: f32,
    /// [band][table] (see `WT_BANDS`)
    tables: std::sync::Arc<Vec<Vec<Vec<f32>>>>,
    v: Vec<WtVoice>,
    ev: Events,
    /// the wave at the current position in each band, blended from its two neighbours once
    /// (while no envelope moves the position), and the position it was blended for
    mix: Vec<Vec<f32>>,
    mix_at: f32,
    /// which voice a new note takes (#833)
    ages: Ages,
}
impl WavetableSynth {
    pub fn new() -> Self {
        let f = Biquad::design(FilterType::LowPass, 6000.0, 0.7, 0.0, 48000.0);
        let v = WtVoice { note: 0, vel: 0.0, ph: [0.0, 0.33, 0.66], env: Adsr::default(), f, side: f, cut: 0.0 };
        Self { ages: Ages::default(), p: Params::new(&WT_INFO), sr: 48000.0, tables: wt_tables(), v: vec![v; ALL_VOICES], ev: Events::new(), mix: vec![vec![0.0; TABLE_LEN]; WT_BANDS.len()], mix_at: -1.0 }
    }
}
fn table_read(t: &[f32], ph: f32) -> f32 {
    let x = ph * TABLE_LEN as f32;
    // (a phase is never below 0, so the whole part is the conversion: no floor call)
    let xi = x as usize;
    let f = x - xi as f32;
    let i = xi & (TABLE_LEN - 1);
    t[i] + (t[(i + 1) & (TABLE_LEN - 1)] - t[i]) * f
}
impl Plugin for WavetableSynth {
    basics!(WT_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.ev.let_go();
        for v in self.v.iter_mut() {
            v.env = Adsr::default();
            v.f.reset();
            v.side.reset();
        }
    }
    fn all_notes_off(&mut self) {
        self.ev.let_go();
        self.v.iter_mut().for_each(|v| v.env.gate_off());
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let g = |i: usize| self.p.g(i);
        let pos = g(0) / 100.0;
        let det = g(1);
        let (cut, q) = (g(2), 0.6 + (g(3) / 100.0).powi(2) * 10.0);
        let env_pos = g(4) / 100.0;
        let (a, d, s, r) = (g(5) * 0.001, g(6) * 0.001, g(7) / 100.0, g(8) * 0.001);
        let level = db_to_gain(g(9));
        let sr = self.sr;
        for v in self.v.iter_mut() {
            v.f.set(FilterType::LowPass, cut.min(sr * 0.45), q, 0.0, sr);
            v.side.set(FilterType::LowPass, cut.min(sr * 0.45), q, 0.0, sr);
        }
        // a still position: its blended wave made once (when it changes), so each oscillator
        // reads one wave instead of two
        let still = env_pos.abs() < 1e-6;
        if still {
            let p = pos.clamp(0.0, 0.999) * (TABLES - 1) as f32;
            if p != self.mix_at {
                let (k, frac) = (p as usize, fr(p));
                for (band, mix) in self.tables.iter().zip(self.mix.iter_mut()) {
                    let (a, b) = (&band[k], &band[(k + 1).min(TABLES - 1)]);
                    for i in 0..TABLE_LEN {
                        mix[i] = a[i] * (1.0 - frac) + b[i] * frac;
                    }
                }
                self.mix_at = p;
            }
        }
        let tables = &*self.tables;
        let mix = &self.mix;
        let mut ev = std::mem::replace(&mut self.ev, Events::empty());
        let bend = ev.pitch(frames, sr);
        let ftab = pitch_table(bend);
        let detune: [f32; 3] = std::array::from_fn(|u| 2f32.powf((u as f32 - 1.0) * det / 1200.0) / sr);
        let ak = AdsrK::new(a, d, s, r, sr);
        let gone = fading_step(sr);
        run_block(
            &mut self.v,
            &mut ev,
            io,
            frames,
            |v, note, vel| {
                let i = self.ages.take(v, MAX_VOICES).0;
                v[i].note = note;
                v[i].vel = vel as f32 / 127.0;
                v[i].env = Adsr::default();
                v[i].env.gate_on();
                v[i].f.reset();
                v[i].side.reset();
            },
            |v, note| v.iter_mut().filter(|x| x.note == note).for_each(|x| x.env.gate_off()),
            |v| {
                let (mut l, mut rr) = (0.0, 0.0);
                for x in v.iter_mut().filter(|x| x.sounding()) {
                    let e = x.env.next(&ak);
                    let p = (pos + env_pos * e).clamp(0.0, 0.999) * (TABLES - 1) as f32;
                    let (k, frac) = (p as usize, fr(p));
                    let f0 = ftab[x.note as usize & 127];
                    // (the band the fastest of the three oscillators allows)
                    let b = wt_band(f0 * detune[0].max(detune[2]));
                    let (mix, tables) = (&mix[b], &tables[b]);
                    let mut sum = [0.0f32; 3];
                    for u in 0..3 {
                        let w = if still { table_read(mix, x.ph[u]) } else { table_read(&tables[k], x.ph[u]) * (1.0 - frac) + table_read(&tables[(k + 1).min(TABLES - 1)], x.ph[u]) * frac };
                        sum[u] = w;
                        x.ph[u] = fr(x.ph[u] + f0 * detune[u]);
                    }
                    let v = e * (0.4 + 0.6 * x.vel) * fading(&mut x.cut, gone);
                    let y = x.f.process_sample((sum[0] + sum[1] + sum[2]) / 3.0) * v;
                    // the outer two oscillators lean left and right (through the filter and by
                    // the velocity too: they went past both - #1119)
                    let side = x.side.process_sample(sum[0] - sum[2]) * 0.1 * v;
                    l += y + side;
                    rr += y - side;
                }
                (l * level * 0.5, rr * level * 0.5)
            },
        );
        self.ev = ev;
    }
}

// ------------------------------------------------------------------ Electric Piano

static EP_PARAMS: [ParamInfo; 7] = [
    lin("tine", "Tine", 0.0, 100.0, 40.0, Unit::Percent),
    lin("hardness", "Hardness", 0.0, 100.0, 50.0, Unit::Percent),
    log("decay", "Decay", 200.0, 10000.0, 3000.0, Unit::Ms),
    log("release", "Release", 10.0, 3000.0, 250.0, Unit::Ms),
    log("trem_rate", "Tremolo Rate", 0.1, 12.0, 4.5, Unit::Hz),
    lin("trem_depth", "Tremolo", 0.0, 100.0, 0.0, Unit::Percent),
    lin("level", "Level", -36.0, 6.0, -6.0, Unit::Db),
];
pub static EP_INFO: PluginInfo = PluginInfo { id: "epiano", name: "Electric Piano", short_name: "E-Piano", category: Category::Instrument, params: &EP_PARAMS, is_instrument: true, audiosuite: false };

#[derive(Clone, Copy, Default)]
struct EpVoice {
    note: u8,
    vel: f32,
    on: bool,
    held: bool,
    pc: f32,
    pm: f32,
    pb: f32,
    amp: f32,
    bell: f32,
    mi: f32,
    cut: f32,
}

/// A struck tine: a sine with a short bright attack (frequency modulation that dies away), a
/// high bell partial, a long decay and stereo tremolo.
pub struct EPiano {
    p: Params,
    sr: f32,
    v: [EpVoice; ALL_VOICES],
    ev: Events,
    trem: f32,
    /// which voice a new note takes (#833)
    ages: Ages,
}
impl EPiano {
    pub fn new() -> Self {
        Self { ages: Ages::default(), p: Params::new(&EP_INFO), sr: 48000.0, v: [EpVoice::default(); ALL_VOICES], ev: Events::new(), trem: 0.0 }
    }
}
impl Plugin for EPiano {
    basics!(EP_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.ev.let_go();
        self.v = [EpVoice::default(); ALL_VOICES];
    }
    fn all_notes_off(&mut self) {
        self.ev.let_go();
        self.v.iter_mut().for_each(|v| v.held = false);
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let g = |i: usize| self.p.g(i);
        let (tine, hard) = (g(0) / 100.0, g(1) / 100.0);
        let sr = self.sr;
        let dk = (-1.0 / (g(2) * 0.001 * sr)).exp();
        let rk = (-1.0 / (g(3) * 0.001 * sr)).exp();
        let mk = (-1.0 / (0.08 * sr)).exp();
        let bk = (-1.0 / (0.25 * sr)).exp();
        let trate = g(4) / sr;
        let tdepth = g(5) / 100.0;
        let level = db_to_gain(g(6));
        let isr = 1.0 / sr;
        let mut trem = self.trem;
        let mut ev = std::mem::replace(&mut self.ev, Events::empty());
        let bend = ev.pitch(frames, sr);
        let ftab = pitch_table(bend);
        let gone = fading_step(sr);
        run_block(
            &mut self.v,
            &mut ev,
            io,
            frames,
            |v, note, vel| {
                let i = self.ages.take(v, MAX_VOICES).0;
                let vf = vel as f32 / 127.0;
                v[i] = EpVoice { note, vel: vf, on: true, held: true, amp: 1.0, bell: 1.0, mi: 0.5 + 4.0 * hard * vf, ..EpVoice::default() };
            },
            |v, note| v.iter_mut().filter(|x| x.note == note).for_each(|x| x.held = false),
            // (sample by sample with the voices side by side: the voices' steps don't wait on
            // each other, which measured faster than a voice at a time or four lanes at once)
            |v| {
                let mut out = 0.0;
                for x in v.iter_mut().filter(|x| x.sounding()) {
                    let inc = ftab[x.note as usize & 127] * isr;
                    let m = sin_t(x.pm) * x.mi;
                    let body = sin_t(x.pc + m * INV_TAU);
                    // (the bell, 13.9 times the note, fades out as it nears the top of the band:
                    // above it, it folded back as an out-of-tune tone - #775; below 0.40 of the
                    // sample rate it is untouched)
                    let bg = near_top(inc * 13.9);
                    let bell = sin_t(x.pb) * x.bell * tine * 0.5 * bg;
                    out += (body + bell) * x.amp * (0.3 + 0.7 * x.vel) * fading(&mut x.cut, gone);
                    x.pc = fr(x.pc + inc);
                    x.pm = fr(x.pm + inc);
                    x.pb = fr(x.pb + inc * 13.9);
                    x.mi *= mk;
                    x.bell *= bk;
                    // (the key up: whichever dies away sooner - a long Release made a note with a
                    // short Decay ring on after it, longer than held - #1251)
                    x.amp *= if x.held { dk } else { dk.min(rk) };
                    if x.amp < 1e-4 {
                        x.on = false;
                    }
                }
                trem = fr(trem + trate);
                let t = sin_t(trem) * tdepth * 0.5;
                let o = out * level * 0.4;
                (o * (1.0 - t), o * (1.0 + t))
            },
        );
        self.trem = trem;
        self.ev = ev;
    }
}

// ------------------------------------------------------------------ Mallet Physics

static MAL_PARAMS: [ParamInfo; 6] = [
    lin("material", "Material", 0.0, 100.0, 30.0, Unit::Percent),
    log("decay", "Decay", 50.0, 8000.0, 1500.0, Unit::Ms),
    lin("brightness", "Brightness", 0.0, 100.0, 50.0, Unit::Percent),
    lin("hardness", "Mallet Hardness", 0.0, 100.0, 40.0, Unit::Percent),
    log("release", "Release", 10.0, 4000.0, 600.0, Unit::Ms),
    lin("level", "Level", -36.0, 6.0, -6.0, Unit::Db),
];
pub static MAL_INFO: PluginInfo = PluginInfo { id: "mallet_synth", name: "Mallet Physics", short_name: "Mallet", category: Category::Instrument, params: &MAL_PARAMS, is_instrument: true, audiosuite: false };

/// Partials of a struck bar: wood (tuned, marimba-like) morphing to metal (bell-like).
const MAL_WOOD: [f32; 4] = [1.0, 4.0, 9.94, 17.6];
const MAL_METAL: [f32; 4] = [1.0, 2.756, 5.404, 8.933];

#[derive(Clone, Copy, Default)]
struct MalVoice {
    note: u8,
    on: bool,
    held: bool,
    amp: [f32; 4],
    click: f32,
    rng: crate::dsp_common::Rng,
    /// each partial as a turning pair (cos, sin) and the turn it takes each sample - worked
    /// out once a block (or at the strike), instead of a power and four sines every sample
    osc: [(f32, f32); 4],
    rot: [(f32, f32); 4],
    /// how much of each partial is heard (`near_top`)
    live: [f32; 4],
    cut: f32,
}

/// How much of a partial at `f` (a part of the sample rate) is heard: all of it up to 0.40, and from
/// there ever less up to 0.45, past which it would fold back as an out-of-tune tone (#775) - not all or
/// nothing, which ticked as the pitch moved a partial past the limit (#1701, #1707).
#[inline]
pub(crate) fn near_top(f: f32) -> f32 {
    ((0.45 - f) * 20.0).clamp(0.0, 1.0)
}

/// Sets a mallet voice's partials turning at `f` Hz times each ratio (and keeps its turning
/// pairs at unit length, against rounding drift).
fn mal_tune(x: &mut MalVoice, f: f32, ratios: &[f32; 4], sr: f32) {
    for k in 0..4 {
        let fk = f * ratios[k];
        x.live[k] = near_top(fk / sr);
        let (s, c) = (std::f32::consts::TAU * fk / sr).sin_cos();
        x.rot[k] = (c, s);
        let (re, im) = x.osc[k];
        let m = (re * re + im * im).sqrt();
        if m > 1e-9 {
            x.osc[k] = (re / m, im / m);
        } else {
            x.osc[k] = (1.0, 0.0);
        }
    }
}

/// A bar struck by a mallet, made of four decaying partials whose spacing moves from wood to
/// metal, plus a short knock for the mallet's hardness.
pub struct MalletSynth {
    p: Params,
    sr: f32,
    v: [MalVoice; ALL_VOICES],
    ev: Events,
    /// which voice a new note takes (#833)
    ages: Ages,
}
impl MalletSynth {
    pub fn new() -> Self {
        Self { ages: Ages::default(), p: Params::new(&MAL_INFO), sr: 48000.0, v: [MalVoice::default(); ALL_VOICES], ev: Events::new() }
    }
}
impl Plugin for MalletSynth {
    basics!(MAL_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.ev.let_go();
        self.v = [MalVoice::default(); ALL_VOICES];
    }
    fn all_notes_off(&mut self) {
        self.ev.let_go();
        self.v.iter_mut().for_each(|v| v.held = false);
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let g = |i: usize| self.p.g(i);
        let mat = g(0) / 100.0;
        let sr = self.sr;
        let dec = g(1) * 0.001;
        let bright = g(2) / 100.0;
        let hard = g(3) / 100.0;
        let rk = (-1.0 / (g(4) * 0.001 * sr)).exp();
        let level = db_to_gain(g(5));
        let ratios: [f32; 4] = std::array::from_fn(|k| MAL_WOOD[k] + (MAL_METAL[k] - MAL_WOOD[k]) * mat);
        // higher partials die faster; metal rings longer
        let decays: [f32; 4] = std::array::from_fn(|k| (-1.0 / (dec * (1.0 + mat * 2.0) / (1.0 + k as f32 * (2.5 - mat * 1.5)) * sr)).exp());
        let ck = (-1.0 / (0.004 * sr)).exp();
        let mut ev = std::mem::replace(&mut self.ev, Events::empty());
        let bend = ev.pitch(frames, sr);
        // (each sounding voice's partials tuned once for the block: the bend and the material
        // hold still within it)
        for x in self.v.iter_mut().filter(|x| x.on) {
            mal_tune(x, mtof(x.note as f32 + bend), &ratios, sr);
        }
        let gone = fading_step(sr);
        run_block(
            &mut self.v,
            &mut ev,
            io,
            frames,
            |v, note, vel| {
                let i = self.ages.take(v, MAX_VOICES).0;
                let vf = vel as f32 / 127.0;
                let amps: [f32; 4] = std::array::from_fn(|k| vf * (bright * (0.4 + vf * 0.6)).powf(k as f32 * 0.5) * if k == 0 { 1.0 } else { 0.6 });
                v[i] = MalVoice { note, on: true, held: true, amp: amps, click: vf * hard, rng: crate::dsp_common::Rng(0x9E37_79B9 ^ note as u32), osc: [(1.0, 0.0); 4], rot: [(1.0, 0.0); 4], live: [0.0; 4], cut: 0.0 };
                mal_tune(&mut v[i], mtof(note as f32 + bend), &ratios, sr);
            },
            |v, note| v.iter_mut().filter(|x| x.note == note).for_each(|x| x.held = false),
            |v| {
                let mut out = 0.0;
                for x in v.iter_mut().filter(|x| x.sounding()) {
                    let left = fading(&mut x.cut, gone);
                    for k in 0..4 {
                        let (re, im) = x.osc[k];
                        out += im * x.amp[k] * x.live[k] * left;
                        let (c, sn) = x.rot[k];
                        x.osc[k] = (re * c - im * sn, re * sn + im * c);
                        x.amp[k] *= if x.held { decays[k] } else { decays[k].min(rk) };
                    }
                    out += x.rng.bi() * x.click * 0.5 * left;
                    x.click *= ck;
                    if x.amp[0] < 1e-4 && x.click < 1e-4 {
                        x.on = false;
                    }
                }
                let o = out * level * 0.5;
                (o, o)
            },
        );
        self.ev = ev;
    }
}

// ------------------------------------------------------------------ String Physics

static STR_PARAMS: [ParamInfo; 6] = [
    lin("decay", "Decay", 0.0, 100.0, 70.0, Unit::Percent),
    lin("brightness", "Brightness", 0.0, 100.0, 50.0, Unit::Percent),
    lin("position", "Pluck Position", 5.0, 50.0, 20.0, Unit::Percent),
    lin("body", "Body", 0.0, 100.0, 40.0, Unit::Percent),
    log("release", "Damping", 10.0, 2000.0, 120.0, Unit::Ms),
    lin("level", "Level", -36.0, 6.0, -4.0, Unit::Db),
];
pub static STR_INFO: PluginInfo = PluginInfo { id: "string_synth", name: "String Physics", short_name: "String", category: Category::Instrument, params: &STR_PARAMS, is_instrument: true, audiosuite: false };

/// The longest string, in samples: 20 Hz at 192 kHz (a shorter one played low notes sharp
/// at high sample rates).
const STR_MAX: usize = 16_384;

#[derive(Clone)]
struct StrVoice {
    note: u8,
    on: bool,
    held: bool,
    buf: Vec<f32>,
    len: f32,
    /// What a trip round the string leaves of it once the key is let go
    fade: f32,
    w: usize,
    lp: f32,
    level: f32,
    quiet: usize,
    /// Since its note began, the string below this (and from the write head up) still holds an
    /// earlier note's samples, read as silence until the head has gone round once (`wrapped`):
    /// a note-on no longer clears the whole 16,384-sample string - a burst of them overloaded
    /// one block (#658).
    clean_from: usize,
    wrapped: bool,
    cut: f32,
}

/// String `x`'s sample at `idx`: silence where an earlier note's samples still lie (`clean_from`).
fn str_read(x: &StrVoice, idx: usize) -> f32 {
    if !x.wrapped && idx >= x.w && idx < x.clean_from { 0.0 } else { x.buf[idx] }
}

/// A plucked string: a burst of noise circulating in a tuned delay loop that loses its highs
/// on every pass, followed by a resonant body.
pub struct StringSynth {
    p: Params,
    sr: f32,
    v: Vec<StrVoice>,
    ev: Events,
    body: [Biquad; 2],
    rng: crate::dsp_common::Rng,
    /// The pluck's noise, made here (not on the audio thread's stack)
    pluck: Vec<f32>,
    /// which voice a new note takes (#833)
    ages: Ages,
}
impl StringSynth {
    pub fn new() -> Self {
        let v = StrVoice { note: 0, on: false, held: false, buf: vec![0.0; STR_MAX], len: 100.0, fade: 1.0, w: 0, lp: 0.0, level: 0.0, quiet: 0, clean_from: 0, wrapped: true, cut: 0.0 };
        let b = Biquad::design(FilterType::Peak, 220.0, 1.2, 6.0, 48000.0);
        Self { ages: Ages::default(), p: Params::new(&STR_INFO), sr: 48000.0, v: vec![v; 12 + TAKEN], ev: Events::new(), body: [b, b], rng: crate::dsp_common::Rng(0x1357_9BDF), pluck: vec![0.0; STR_MAX] }
    }
}
impl Plugin for StringSynth {
    basics!(STR_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.ev.let_go();
        for v in self.v.iter_mut() {
            v.on = false;
            v.buf.iter_mut().for_each(|x| *x = 0.0);
        }
        self.body.iter_mut().for_each(Biquad::reset);
    }
    fn all_notes_off(&mut self) {
        self.ev.let_go();
        self.v.iter_mut().for_each(|v| v.held = false);
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let g = |i: usize| self.p.g(i);
        let sr = self.sr;
        let keep = 0.990 + g(0) / 100.0 * 0.0099;
        let bright = 0.15 + g(1) / 100.0 * 0.8;
        let pos = g(2) / 100.0;
        let body_amt = g(3) / 100.0;
        // a string at `f` Hz: how long its loop is - shorter by as much as the low-pass in it is
        // late, which made it flat (#1108) - and what one trip round it leaves after the key is
        // let go: Damping's fade for as long as the trip takes (a sample's worth was taken each
        // trip, and it rang on for seconds - #1106)
        let ms = g(4);
        let string = |f: f32| {
            let late = crate::dsp_common::one_pole_at(bright, TAU * f / sr).1;
            ((sr / f - late).clamp(2.0, (STR_MAX - 2) as f32), (-1.0 / (ms * 0.001 * f)).exp())
        };
        let level = db_to_gain(g(5));
        self.body[0].set(FilterType::Peak, 180.0, 1.0, 9.0 * body_amt, sr);
        self.body[1].set(FilterType::Peak, 420.0, 1.4, 6.0 * body_amt, sr);
        let mut rng = self.rng;
        let body = &mut self.body;
        let pluck = &mut self.pluck;
        let mut ev = std::mem::replace(&mut self.ev, Events::empty());
        let bend = ev.pitch(frames, sr);
        // (the strings already sounding follow the bend and the vibrato: their length worked
        // out again each block)
        for x in self.v.iter_mut().filter(|x| x.on) {
            (x.len, x.fade) = string(mtof(x.note as f32 + bend));
        }
        let gone = fading_step(sr);
        run_block(
            &mut self.v,
            &mut ev,
            io,
            frames,
            |v, note, vel| {
                let i = self.ages.take(v, 12).0;
                let (len, fade) = string(mtof(note as f32 + bend));
                let x = &mut v[i];
                let n = len as usize;
                // (only the pluck is written: the rest of the string reads as silence until the
                // loop has written it - `str_read`)
                *x = StrVoice { note, on: true, held: true, len, fade, w: 0, lp: 0.0, level: 1.0, quiet: 0, buf: std::mem::take(&mut x.buf), clean_from: STR_MAX - n, wrapped: false, cut: 0.0 };
                // the pluck: noise, with a notch where the string is plucked (a comb)
                let amp = vel as f32 / 127.0;
                let off = ((len * pos) as usize).max(1);
                let noise = &mut pluck[..n.min(STR_MAX)];
                for s in noise.iter_mut() {
                    *s = rng.bi() * amp;
                }
                // written just behind the write head, so the loop plays it straight away
                for j in 0..n {
                    x.buf[(STR_MAX - n + j) % STR_MAX] = noise[j] - noise[(j + n - off) % n] * 0.9;
                }
            },
            |v, note| v.iter_mut().filter(|x| x.note == note).for_each(|x| x.held = false),
            |v| {
                let mut out = 0.0;
                for x in v.iter_mut().filter(|x| x.sounding()) {
                    let n = x.len.floor() as usize;
                    let frac = x.len - n as f32;
                    let r0 = str_read(x, (x.w + STR_MAX - n) % STR_MAX);
                    let r1 = str_read(x, (x.w + STR_MAX - n - 1) % STR_MAX);
                    let y = r0 + (r1 - r0) * frac;
                    x.lp += (y - x.lp) * bright;
                    let g = if x.held { keep } else { keep * x.fade };
                    let fbv = x.lp * g;
                    x.buf[x.w] = fbv;
                    x.w = (x.w + 1) % STR_MAX;
                    if x.w == 0 {
                        x.wrapped = true;
                    }
                    out += y * fading(&mut x.cut, gone);
                    x.level = x.level * 0.999 + y.abs() * 0.001;
                    if y.abs() < 1e-4 {
                        x.quiet += 1;
                        if x.quiet > n * 4 + 64 {
                            x.on = false;
                        }
                    } else {
                        x.quiet = 0;
                    }
                }
                let mut o = out;
                for b in body.iter_mut() {
                    o = b.process_sample(o);
                }
                let o = o * level * 0.6;
                (o, o)
            },
        );
        self.rng = rng;
        self.ev = ev;
    }
}

// ------------------------------------------------------------------ single drum synths

/// The six one-voice drum synths: kick, snare, hi-hat, clap, tom and cymbal. They play the
/// note C3 at their own pitch; other notes tune them up or down.
#[derive(Clone, Copy, PartialEq)]
enum DrumKind {
    Kick,
    Snare,
    Hat,
    Clap,
    Tom,
    Cymbal,
}

macro_rules! drum_params {
    ($name:ident, $tune_lo:expr, $tune_hi:expr, $tune:expr, $dec:expr, $third:literal, $third_name:literal, $third_def:expr) => {
        static $name: [ParamInfo; 5] = [
            log("tune", "Tune", $tune_lo, $tune_hi, $tune, Unit::Hz),
            log("decay", "Decay", 10.0, 4000.0, $dec, Unit::Ms),
            lin($third, $third_name, 0.0, 100.0, $third_def, Unit::Percent),
            lin("drive", "Drive", 0.0, 100.0, 0.0, Unit::Percent),
            lin("level", "Level", -36.0, 6.0, -6.0, Unit::Db),
        ];
    };
}
drum_params!(KICK_P, 30.0, 150.0, 52.0, 450.0, "pitch_env", "Pitch Env", 60.0);
drum_params!(SNARE_P, 100.0, 500.0, 190.0, 220.0, "snap", "Snap", 60.0);
drum_params!(HAT_P, 3000.0, 14000.0, 8000.0, 90.0, "tone", "Tone", 50.0);
drum_params!(CLAP_P, 600.0, 3000.0, 1200.0, 300.0, "spread", "Spread", 50.0);
drum_params!(TOM_P, 60.0, 400.0, 130.0, 400.0, "pitch_env", "Pitch Env", 40.0);
drum_params!(CYM_P, 2000.0, 12000.0, 5000.0, 1800.0, "tone", "Tone", 50.0);

macro_rules! drum_info {
    ($name:ident, $id:literal, $title:literal, $short:literal, $params:ident) => {
        pub static $name: PluginInfo = PluginInfo { id: $id, name: $title, short_name: $short, category: Category::Instrument, params: &$params, is_instrument: true, audiosuite: false };
    };
}
drum_info!(KICK_INFO, "kick_synth", "Kick Synth", "Kick", KICK_P);
drum_info!(SNARE_INFO, "snare_synth", "Snare Synth", "Snare", SNARE_P);
drum_info!(HAT_INFO, "hat_synth", "Hi-Hat Synth", "HiHat", HAT_P);
drum_info!(CLAP_INFO, "clap_synth", "Clap Synth", "Clap", CLAP_P);
drum_info!(TOM_INFO, "tom_synth", "Tom Synth", "Tom", TOM_P);
drum_info!(CYM_INFO, "cymbal_synth", "Cymbal Synth", "Cymbal", CYM_P);

/// Inharmonic ratios for the metal sounds (six square-ish oscillators).
const METAL: [f32; 6] = [1.0, 1.342, 1.2312, 1.6532, 1.9523, 2.1523];

#[derive(Clone, Copy, Default)]
struct DrumVoice {
    on: bool,
    t: f32,
    vel: f32,
    pitch: f32,
    ph: f32,
    /// the snare's second partial, on a phase of its own (#135)
    ph2: f32,
    mph: [f32; 6],
    /// the hit's decays, each multiplied down every sample instead of an exponential worked
    /// out from the time: the body, the pitch drop, the click and the snare's tone
    env: [f32; 4],
    /// how long its body has been as good as silent
    past: f32,
    cut: f32,
}

/// Where a drum hit's body is as good as silent: eight of its decays on, -70 dB.
const DRUM_GONE: f32 = 3.354_626_3e-4;

pub struct DrumSynth {
    kind: DrumKind,
    info: &'static PluginInfo,
    p: Params,
    sr: f32,
    v: [DrumVoice; 8 + TAKEN],
    ev: Events,
    rng: crate::dsp_common::Rng,
    hp: Biquad,
    bp: Biquad,
    /// which voice a new note takes (#833)
    ages: Ages,
}
impl DrumSynth {
    fn make(kind: DrumKind, info: &'static PluginInfo) -> Self {
        let b = Biquad::design(FilterType::HighPass, 5000.0, 0.7, 0.0, 48000.0);
        Self { ages: Ages::default(), kind, info, p: Params::new(info), sr: 48000.0, v: [DrumVoice::default(); 8 + TAKEN], ev: Events::new(), rng: crate::dsp_common::Rng(0x2468_ACE1), hp: b, bp: b }
    }
    pub fn kick() -> Self {
        Self::make(DrumKind::Kick, &KICK_INFO)
    }
    pub fn snare() -> Self {
        Self::make(DrumKind::Snare, &SNARE_INFO)
    }
    pub fn hat() -> Self {
        Self::make(DrumKind::Hat, &HAT_INFO)
    }
    pub fn clap() -> Self {
        Self::make(DrumKind::Clap, &CLAP_INFO)
    }
    pub fn tom() -> Self {
        Self::make(DrumKind::Tom, &TOM_INFO)
    }
    pub fn cymbal() -> Self {
        Self::make(DrumKind::Cymbal, &CYM_INFO)
    }
}
impl Plugin for DrumSynth {
    fn info(&self) -> &'static PluginInfo {
        self.info
    }
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        self.p.set(id, v)
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.p.get(id)
    }
    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        self.ev.push((offset, note, velocity.max(1)));
    }
    fn note_off(&mut self, _offset: usize, _note: u8) {}
    /// All Notes Off: the hits not yet played are dropped (one already struck rings out, as a
    /// drum does - #513).
    fn all_notes_off(&mut self) {
        self.ev.let_go();
    }
    /// All Sound Off (CC 120) silences at once; All Notes Off (CC 123) drops the queued hits.
    fn midi(&mut self, _offset: usize, msg: [u8; 3]) {
        if msg[0] & 0xF0 == 0xB0 && matches!(msg[1], 120 | 123) {
            self.all_notes_off();
            if msg[1] == 120 {
                self.reset();
            }
        }
    }
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.ev.let_go();
        self.v = [DrumVoice::default(); 8 + TAKEN];
        self.hp.reset();
        self.bp.reset();
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let g = |i: usize| self.p.g(i);
        let (tune, dec, third, drive, level) = (g(0), g(1) * 0.001, g(2) / 100.0, g(3) / 100.0, db_to_gain(g(4)));
        let sr = self.sr;
        let kind = self.kind;
        match kind {
            DrumKind::Hat | DrumKind::Cymbal => {
                self.hp.set(FilterType::HighPass, (tune * (0.6 + third * 0.6)).min(sr * 0.45), 0.7, 0.0, sr);
                self.bp.set(FilterType::BandPass, tune.min(sr * 0.45), 1.2, 0.0, sr);
            }
            DrumKind::Clap => self.bp.set(FilterType::BandPass, tune.min(sr * 0.45), 1.5, 0.0, sr),
            DrumKind::Snare => {
                self.hp.set(FilterType::HighPass, 1200.0, 0.7, 0.0, sr);
                self.bp.set(FilterType::BandPass, 5000.0, 0.8, 0.0, sr);
            }
            _ => {}
        }
        let mut st = (std::mem::take(&mut self.v), self.rng, self.hp, self.bp);
        let mut ev = std::mem::replace(&mut self.ev, Events::empty());
        let isr = 1.0 / sr;
        let gone = fading_step(sr);
        // each decay's step per sample: the body, the kick's pitch drop, its click, the snare tone
        let ek = [(-isr / dec.max(0.005)).exp(), (-isr / 0.035).exp(), (-isr / 0.002).exp(), (-isr / (dec * 0.4).max(1e-6)).exp()];
        run_block(
            &mut st,
            &mut ev,
            io,
            frames,
            |s, note, vel| {
                let i = self.ages.take(&mut s.0, 8).0;
                s.0[i] = DrumVoice { on: true, t: 0.0, vel: vel as f32 / 127.0, pitch: 2f32.powf((note as f32 - 60.0) / 12.0), ph: 0.0, ph2: 0.0, mph: [0.0; 6], env: [1.0; 4], past: 0.0, cut: 0.0 };
            },
            |_, _| {},
            |s| {
                let mut out = 0.0;
                let mut noise_sum = 0.0;
                for x in s.0.iter_mut().filter(|x| x.sounding()) {
                    let t = x.t;
                    let vel = x.vel * fading(&mut x.cut, gone);
                    let noise = s.1.bi();
                    // (past e^-20 a decay is silent: zero, before the numbers get tiny and slow)
                    let e0 = x.env;
                    let amp = e0[0];
                    for k in 0..4 {
                        let e = x.env[k] * ek[k];
                        x.env[k] = if e < 2e-9 { 0.0 } else { e };
                    }
                    let f = tune * x.pitch;
                    let y = match kind {
                        DrumKind::Kick | DrumKind::Tom => {
                            let pe = if kind == DrumKind::Kick { 6.0 } else { 1.5 } * third;
                            let fi = f * (1.0 + pe * e0[1]);
                            x.ph = fr(x.ph + fi * isr);
                            let click = if kind == DrumKind::Kick { noise * e0[2] * 0.3 } else { 0.0 };
                            sin_t(x.ph) * amp + click
                        }
                        DrumKind::Snare => {
                            x.ph = fr(x.ph + f * isr);
                            // (its own phase: one read from the fundamental's jumped each time
                            // that wrapped - a click every cycle)
                            x.ph2 = fr(x.ph2 + f * 1.77 * isr);
                            let tone = (sin_t(x.ph) + sin_t(x.ph2) * 0.5) * e0[3];
                            // (every part of a hit by its velocity: the noise went by none, so a
                            // hat, a cymbal and a clap were always as loud - #1105)
                            noise_sum += noise * amp * third * vel;
                            tone * (1.0 - third * 0.5)
                        }
                        DrumKind::Hat | DrumKind::Cymbal => {
                            let mut m = 0.0;
                            // (`f` holds the key already: once, not twice - two octaves a key octave)
                            let fm = f * 0.1 * isr;
                            for k in 0..6 {
                                x.mph[k] = fr(x.mph[k] + fm * METAL[k]);
                                m += if x.mph[k] < 0.5 { 1.0 } else { -1.0 };
                            }
                            noise_sum += (m / 6.0 * 0.6 + noise * 0.4) * amp * vel;
                            0.0
                        }
                        DrumKind::Clap => {
                            // three quick bursts, then a tail
                            let burst = [0.0f32, 0.011, 0.022].iter().map(|b| if t >= *b { fexp(-(t - b) / 0.004) } else { 0.0 }).sum::<f32>();
                            let spread = 0.5 + third;
                            noise_sum += noise * (burst * spread + amp * 0.6) * vel;
                            0.0
                        }
                    };
                    out += y * vel;
                    x.t += isr;
                    // (by how far it has died away, not by its age: with Decay turned down meanwhile, one
                    // still loud was cut dead - #1601; a while longer, for a clap's bursts)
                    if x.env[0] < DRUM_GONE {
                        x.past += isr;
                        if x.past > 0.05 {
                            x.on = false;
                        }
                    }
                }
                let noisy = match kind {
                    DrumKind::Snare => s.3.process_sample(s.2.process_sample(noise_sum)) * 1.5,
                    DrumKind::Hat | DrumKind::Cymbal => s.2.process_sample(noise_sum) * 0.8 + s.3.process_sample(noise_sum) * 0.4,
                    DrumKind::Clap => s.3.process_sample(noise_sum) * 1.5,
                    _ => 0.0,
                };
                let mut y = out + noisy;
                if drive > 0.0 {
                    let k = 1.0 + drive * 6.0;
                    y = (y * k).tanh() / k.tanh();
                }
                let o = y * level * 0.7;
                (o, o)
            },
        );
        self.v = st.0;
        self.rng = st.1;
        self.hp = st.2;
        self.bp = st.3;
        self.ev = ev;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(p: &mut dyn Plugin) -> Vec<f32> {
        p.prepare(48000.0, 512, 2);
        let mut out = vec![];
        let mut io = vec![vec![0.0f32; 512]; 2];
        for b in 0..60 {
            if b == 0 {
                p.note_on(10, 60, 110);
            }
            if b == 30 {
                p.note_off(0, 60);
            }
            p.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        out
    }

    /// A String Physics note-on writes only its pluck, not the whole 16,384-sample string (a
    /// burst of note-ons overloaded one block - #658), and an earlier note's samples left in the
    /// string are never heard: the note sounds exactly as on a cleared string, a bend down too.
    #[test]
    fn a_string_note_on_writes_only_its_pluck() {
        let mut st = StringSynth::new();
        st.prepare(48_000.0, 256, 2);
        // every string filled with a marker: whatever writes to a string - a pluck, the loop, a
        // clear however it is done - changes the samples it writes
        const MARK: f32 = 0.123_456_7;
        for v in st.v.iter_mut() {
            v.buf.iter_mut().for_each(|s| *s = MARK);
        }
        // a hundred low note-ons in one block
        for k in 0..100usize {
            st.note_on(k, 28 + (k % 3) as u8, 100);
        }
        let mut io = vec![vec![0.0f32; 256]; 2];
        st.process(&mut io, 256);
        let written: usize = st.v.iter().map(|v| v.buf.iter().filter(|s| **s != MARK).count()).sum();
        // (each string: at most its pluck, written again on each steal, and the block's samples
        // of the loop - the whole 16,384-sample string cleared would be about twelve times that)
        let n = (48_000.0 / mtof(28.0)) as usize;
        let most = st.v.len() * (n + 2 + 256);
        assert!(written <= most, "{written} samples of the strings written for 100 note-ons (at most {most}: a pluck is {n})");
        // a string full of an earlier note's samples plays a new note as a cleared one does
        let play = |clear: bool| -> Vec<f32> {
            let mut st = StringSynth::new();
            st.prepare(48_000.0, 256, 2);
            for v in st.v.iter_mut() {
                v.buf.iter_mut().for_each(|s| *s = if clear { 0.0 } else { 0.7 });
            }
            st.note_on(0, 72, 100);
            let mut out = vec![];
            let mut io = vec![vec![0.0f32; 256]; 2];
            for b in 0..40 {
                if b == 10 {
                    // two semitones down: a longer string, reaching further back
                    st.midi(0, [0xE0, 0x00, 0x00]);
                }
                st.process(&mut io, 256);
                out.extend_from_slice(&io[0]);
            }
            out
        };
        assert_eq!(play(false), play(true), "the old samples are never heard");
    }

    /// String Physics plays a low E (41.2 Hz) at its pitch at 192 kHz: the string is long enough
    /// for it, not cut short to a higher note (#142).
    #[test]
    fn a_low_string_is_in_tune_at_a_high_rate() {
        let sr = 192_000.0;
        let mut s = StringSynth::new();
        s.prepare(sr, 512, 2);
        s.note_on(0, 28, 110);
        let mut out = vec![];
        let mut io = vec![vec![0.0f32; 512]; 2];
        for _ in 0..150 {
            s.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        // the period: the lag (30-60 Hz) where the sound is most like itself
        let x = &out[19_200..19_200 + 38_400];
        let (lo, hi) = ((sr / 60.0) as usize, (sr / 30.0) as usize);
        let lag = (lo..hi).max_by(|&a, &b| {
            let c = |l: usize| x[..x.len() - hi].iter().zip(&x[l..]).map(|(p, q)| p * q).sum::<f32>();
            c(a).total_cmp(&c(b))
        }).unwrap();
        let hz = sr / lag as f32;
        assert!((hz - 41.2).abs() < 0.6, "E1 sounds at {hz} Hz");
    }

    /// The Hi-Hat and Cymbal Synths' metal partials go up an octave for a key an octave up, not
    /// two (#141).
    #[test]
    fn metal_partials_follow_the_key_once() {
        for make in [DrumSynth::hat as fn() -> DrumSynth, DrumSynth::cymbal] {
            let step = |note: u8| -> f32 {
                let mut d = make();
                d.prepare(48_000.0, 512, 2);
                d.note_on(0, note, 110);
                let mut io = vec![vec![0.0f32; 1]; 2];
                d.process(&mut io, 1);
                let x = d.v.iter().find(|x| x.on).expect("a voice plays");
                x.mph[0]
            };
            let r = step(72) / step(60);
            assert!((r - 2.0).abs() < 0.01, "an octave up moves the partials {r} times as fast");
        }
    }

    #[test]
    fn the_bend_range_follows_rpn_0() {
        let mut fm = FmSynth::new();
        // RPN 0 = 12 semitones, then full bend up
        for m in [[0xB0, 101, 0], [0xB0, 100, 0], [0xB0, 6, 12]] {
            fm.midi(0, m);
        }
        fm.midi(0, [0xE0, 0x7F, 0x7F]);
        assert!((fm.ev.1 - 12.0).abs() < 0.01, "{}", fm.ev.1);
        // CC 6 without RPN 0 picked changes nothing
        fm.midi(0, [0xB0, 101, 127]);
        fm.midi(0, [0xB0, 6, 2]);
        fm.midi(0, [0xE0, 0x7F, 0x7F]);
        assert!((fm.ev.1 - 12.0).abs() < 0.01);
        // nor an NRPN's data after RPN 0, with no null RPN between (#1120)
        for m in [[0xB0, 101, 0], [0xB0, 100, 0], [0xB0, 6, 12], [0xB0, 99, 1], [0xB0, 98, 8], [0xB0, 6, 40], [0xE0, 0x7F, 0x7F]] {
            fm.midi(0, m);
        }
        assert!((fm.ev.1 - 12.0).abs() < 0.01, "{}", fm.ev.1);
    }

    #[test]
    fn pitch_bend_and_the_sustain_pedal_reach_the_instruments() {
        let mut fm = FmSynth::new();
        // full bend up is two semitones; the middle is none
        fm.midi(0, [0xE0, 0x7F, 0x7F]);
        assert!((fm.ev.1 - 2.0).abs() < 0.01);
        fm.midi(0, [0xE0, 0x00, 0x40]);
        assert!(fm.ev.1.abs() < 1e-6);
        // with the pedal down a released note waits; lifting the pedal lets it go
        fm.midi(0, [0xB0, 64, 127]);
        fm.note_off(0, 60);
        assert_eq!(fm.ev.3, vec![(60, 0)]);
        assert!(fm.ev.0.is_empty());
        fm.midi(0, [0xB0, 64, 0]);
        assert!(fm.ev.3.is_empty());
        assert_eq!(fm.ev.0, vec![(0, 60, 0, 0)]);
    }

    /// The built-in synths take the controller messages: a key struck again under the pedal
    /// stays, Reset All Controllers and All Sound Off act, the pedal's list stays in its room,
    /// and a sounding string follows the bend.
    #[test]
    fn controller_messages_act_on_the_built_in_synths() {
        let mut io = vec![vec![0.0f32; 512]; 2];
        // a key struck again under the pedal is not let go at pedal-up (#131)
        let mut fm = FmSynth::new();
        fm.prepare(48_000.0, 512, 2);
        fm.note_on(0, 60, 100);
        fm.midi(0, [0xB0, 64, 127]);
        fm.note_off(0, 60);
        fm.note_on(0, 60, 100);
        assert!(fm.ev.3.iter().all(|h| h.0 != 60), "the struck-again key isn't held for pedal-up");
        // Reset All Controllers puts the bend back; All Sound Off is silent at once (#396)
        fm.midi(0, [0xE0, 0x7F, 0x7F]);
        fm.midi(0, [0xB0, 1, 127]);
        fm.midi(0, [0xB0, 121, 0]);
        assert_eq!((fm.ev.1, fm.ev.4), (0.0, 0.0));
        fm.process(&mut io, 512);
        fm.midi(0, [0xB0, 120, 0]);
        fm.process(&mut io, 512);
        assert!(io[0].iter().all(|x| x.abs() < 1e-6), "no release tail after All Sound Off");
        // the pedal's list stays within its room however long the pedal is down (#50)
        let mut list: Vec<(u8, u32)> = Vec::with_capacity(128);
        for k in 0..1_000u32 {
            pedal_hold(&mut list, (k % 3) as u8 + 60, k + 1);
        }
        assert!(list.len() <= 128 && list.capacity() == 128, "{} {}", list.len(), list.capacity());
        // a string already sounding follows the bend (#248)
        let mut st = StringSynth::new();
        st.prepare(48_000.0, 512, 2);
        st.note_on(0, 60, 100);
        st.process(&mut io, 512);
        let before = st.v.iter().find(|v| v.on).map(|v| v.len).unwrap();
        st.midi(0, [0xE0, 0x7F, 0x7F]);
        st.process(&mut io, 512);
        let after = st.v.iter().find(|v| v.on).map(|v| v.len).unwrap();
        assert!(after < before * 0.92, "two semitones up: a shorter string ({before} -> {after})");
    }

    /// In a tuning where the next key is 30 cents off, bending past half a semitone glides
    /// instead of jumping by those 30 cents (#395); a key unbent plays its own offset.
    #[test]
    fn a_bend_glides_between_tuned_keys() {
        let mut table = [0.0f32; 128];
        table[61] = 30.0;
        soundcraft_dsp::with_tuning(Some(&table), || {
            let cents = |a: f32, b: f32| 1200.0 * (mtof(b) / mtof(a)).log2();
            // 60.49 -> 60.51: two cents of bend and two percent of the blend, not a 30-cent jump
            let step = cents(60.49, 60.51);
            assert!(step.abs() < 3.0, "{step}");
            // key 61 itself plays its 30 cents
            let off = cents(61.0, 61.0) + 1200.0 * (mtof(61.0) / (440.0 * 2f32.powf((61.0 - 69.0) / 12.0))).log2();
            assert!((off - 30.0).abs() < 0.1, "{off}");
        });
    }

    /// A burst that fills a note queue: it never grows past the room it was made with, and no
    /// note-off is lost - one whose note-on still waits takes that out, a repeat is dropped,
    /// and any other lets go of its pitch.
    #[test]
    fn a_full_note_queue_neither_grows_nor_loses_note_offs() {
        let ons = 8;
        let mut q: Vec<NoteEv> = Vec::with_capacity(queue_room(ons));
        let room = q.capacity();
        for k in 0..ons as u8 {
            queue_note(&mut q, (0, 60 + k, 100, 100 + k as u32), ons);
        }
        // past `ons`, new notes are dropped
        queue_note(&mut q, (0, 90, 100, 1), ons);
        assert_eq!(q.len(), ons);
        // note-offs fill the rest (for notes sounding from before)
        for k in 0..ons as u8 {
            queue_note(&mut q, (1, 30 + k, 0, 7 + k as u32), ons);
        }
        assert_eq!(q.len(), 2 * ons);
        // full: a repeat is dropped
        queue_note(&mut q, (3, 30, 0, 7), ons);
        assert_eq!(q.len(), 2 * ons);
        // the note-off of a waiting note-on takes it out (and so makes room)
        queue_note(&mut q, (2, 61, 0, 101), ons);
        assert!(!q.iter().any(|e| e.1 == 61), "{q:?}");
        queue_note(&mut q, (3, 39, 0, 50), ons);
        assert_eq!(q.len(), 2 * ons);
        // any other lets go of its whole pitch, once
        for id in 0..500 {
            queue_note(&mut q, (3, 40 + (id % 100) as u8, 0, 1_000 + id), ons);
        }
        for p in 40..140u8 {
            assert_eq!(q.iter().filter(|e| e.1 == p && e.2 == 0 && e.3 == 0).count(), 1, "pitch {p} let go once");
        }
        assert!(q.len() <= room && q.capacity() == room, "{} of {room}", q.len());
    }

    /// Lifting the pedal in a block already full of notes: every held note still gets its
    /// note-off (none hangs), and the pedal's list keeps its room (no memory asked for on the
    /// next pedal).
    #[test]
    fn a_busy_block_never_drops_the_pedals_note_offs() {
        let mut fm = FmSynth::new();
        let room = fm.ev.3.capacity();
        fm.midi(0, [0xB0, 64, 127]);
        for k in 0..100u8 {
            fm.note_off(0, k);
        }
        // the block fills with new notes
        for _ in 0..MAX_EVENTS + 10 {
            fm.note_on(0, 120, 100);
        }
        assert_eq!(fm.ev.0.len(), MAX_EVENTS, "new notes past the limit are dropped");
        fm.midi(0, [0xB0, 64, 0]);
        let offs = fm.ev.0.iter().filter(|e| e.2 == 0).count();
        assert_eq!(offs, 100, "every held note is let go");
        assert!(fm.ev.3.is_empty());
        assert_eq!(fm.ev.3.capacity(), room, "the pedal's list keeps its room");
        assert!(fm.ev.0.capacity() >= 2 * MAX_EVENTS);
    }

    #[test]
    fn the_mod_wheel_and_pressure_add_vibrato() {
        let mut fm = FmSynth::new();
        // no wheel: the pitch stays put
        let flat: Vec<f32> = (0..40).map(|_| fm.ev.pitch(256, 48000.0)).collect();
        assert!(flat.iter().all(|p| p.abs() < 1e-6));
        // the wheel all the way up swings the pitch up to half a semitone either way
        fm.midi(0, [0xB0, 1, 127]);
        let wob: Vec<f32> = (0..200).map(|_| fm.ev.pitch(256, 48000.0)).collect();
        let (lo, hi) = wob.iter().fold((0.0f32, 0.0f32), |(a, b), p| (a.min(*p), b.max(*p)));
        assert!(hi > 0.4 && lo < -0.4 && hi <= 0.5 && lo >= -0.5, "{lo}..{hi}");
        // pressure works too once the wheel is back
        fm.midi(0, [0xB0, 1, 0]);
        fm.midi(0, [0xD0, 64, 0]);
        assert!((0..200).map(|_| fm.ev.pitch(256, 48000.0)).fold(0.0f32, |m, p| m.max(p)) > 0.2);
    }

    #[test]
    fn every_new_instrument_plays_a_note_and_stays_finite() {
        let mut all: Vec<Box<dyn Plugin>> = vec![
            Box::new(FmSynth::new()),
            Box::new(WavetableSynth::new()),
            Box::new(EPiano::new()),
            Box::new(MalletSynth::new()),
            Box::new(StringSynth::new()),
            Box::new(DrumSynth::kick()),
            Box::new(DrumSynth::snare()),
            Box::new(DrumSynth::hat()),
            Box::new(DrumSynth::clap()),
            Box::new(DrumSynth::tom()),
            Box::new(DrumSynth::cymbal()),
        ];
        for p in all.iter_mut() {
            let y = play(p.as_mut());
            assert!(y.iter().all(|v| v.is_finite()), "{} blew up", p.info().name);
            let peak = crate::dsp_common::test_util::largest(&y[..12000]);
            assert!(peak > 0.02, "{} made no sound (peak {peak})", p.info().name);
            assert!(peak < 4.0, "{} is far too loud (peak {peak})", p.info().name);
        }
    }

    #[test]
    fn the_plucked_string_is_in_tune() {
        // count zero crossings of A3 (220 Hz) over half a second
        let mut s = StringSynth::new();
        s.set_param("body", 0.0);
        s.prepare(48000.0, 512, 2);
        let mut io = vec![vec![0.0f32; 512]; 2];
        let mut out = vec![];
        for b in 0..60 {
            if b == 0 {
                s.note_on(0, 57, 120);
            }
            s.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        // the strongest self-similarity between 2 and 6 ms apart is the period
        let seg = &out[4800..14400];
        let lag = (100..300)
            .max_by(|&a, &b| {
                let c = |l: usize| seg.iter().zip(&seg[l..]).map(|(x, y)| x * y).sum::<f32>();
                c(a).total_cmp(&c(b))
            })
            .unwrap();
        let hz = 48000.0 / lag as f32;
        assert!((hz - 220.0).abs() < 12.0, "string sounded at {hz} Hz");
    }
}

#[cfg(test)]
mod mallet_speed_tests {
    use super::*;

    #[test]
    fn the_turning_partials_sound_like_sines() {
        // one partial turned by a fixed step stays a sine of the right pitch and size
        let mut x = MalVoice { on: true, osc: [(1.0, 0.0); 4], ..Default::default() };
        mal_tune(&mut x, 440.0, &[1.0, 2.0, 3.0, 4.0], 48000.0);
        let mut worst = 0.0f32;
        for i in 0..48000 {
            let want = (std::f32::consts::TAU * 440.0 * i as f32 / 48000.0).sin();
            worst = worst.max((x.osc[0].1 - want).abs());
            let (re, im) = x.osc[0];
            let (c, s) = x.rot[0];
            x.osc[0] = (re * c - im * s, re * s + im * c);
            if i % 512 == 511 {
                mal_tune(&mut x, 440.0, &[1.0, 2.0, 3.0, 4.0], 48000.0);
            }
        }
        assert!(worst < 2e-3, "{worst}");
        // and the instrument still plays
        let mut m = MalletSynth::new();
        m.prepare(48000.0, 512, 2);
        m.note_on(0, 60, 100);
        let mut io = vec![vec![0.0f32; 512]; 2];
        m.process(&mut io, 512);
        assert!(io[0].iter().any(|v| v.abs() > 1e-3) && io[0].iter().all(|v| v.is_finite()));
    }
}

#[cfg(test)]
mod fast_maths_tests {
    use super::*;

    #[test]
    fn the_fast_sine_matches_sin() {
        let mut worst = 0.0f32;
        let mut t = -3.0f32;
        while t <= 3.0 {
            worst = worst.max((sin_t(t) - (std::f32::consts::TAU * t).sin()).abs());
            t += 0.000_731;
        }
        assert!(worst < 1e-5, "{worst}");
    }

    #[test]
    fn the_fast_exponential_matches_exp() {
        let mut worst = 0.0f32;
        let mut x = -20.0f32;
        while x <= 0.0 {
            worst = worst.max((fexp(x) - x.exp()).abs());
            x += 0.0137;
        }
        assert!(worst < 2e-5, "{worst}");
        assert_eq!(fexp(-200.0), 0.0);
        // and the pitch table is the notes' pitches
        let t = pitch_table(0.0);
        assert!((t[69] - mtof(69.0)).abs() < 1e-3 && (t[60] - mtof(60.0)).abs() < 1e-3);
    }
}

/// All Sound Off silences the drum synths at once and All Notes Off drops their queued hits
/// (#513).
#[cfg(test)]
mod all_off_tests {
    fn loud(p: &mut Box<dyn soundcraft_dsp::Plugin>) -> f32 {
        let mut io = vec![vec![0.0f32; 512]; 2];
        p.process(&mut io, 512);
        crate::dsp_common::test_util::largest(io[0].iter().chain(&io[1]))
    }

    #[test]
    fn drum_synths_obey_the_all_offs() {
        let mut cym = crate::fx::create("cymbal_synth").unwrap();
        cym.prepare(48_000.0, 512, 2);
        cym.note_on(0, 60, 120);
        assert!(loud(&mut cym) > 0.01, "it rings");
        cym.midi(0, [0xB0, 120, 0]);
        assert!(loud(&mut cym) < 1e-6, "All Sound Off silences it");
        cym.note_on(300, 60, 120);
        cym.midi(0, [0xB0, 123, 0]);
        assert!(loud(&mut cym) < 1e-6, "the queued hit is dropped");
    }
}

/// The wheel held up, then a new pitch-bend range (RPN 0): the held bend follows the range at
/// once, on every built-in synth that shares the event handling (#919).
#[cfg(test)]
mod bend_range_tests {
    use super::*;

    #[test]
    fn a_new_bend_range_reaches_a_bend_already_held() {
        let mut fm = FmSynth::new();
        fm.prepare(48_000.0, 512, 2);
        fm.note_on(0, 60, 110);
        fm.midi(0, [0xE0, 0x7F, 0x7F]); // the wheel all the way up: +2 semitones
        let mut io = vec![vec![0.0f32; 512]; 2];
        fm.process(&mut io, 512);
        for msg in [[0xB0, 101, 0], [0xB0, 100, 0], [0xB0, 6, 12]] {
            fm.midi(0, msg);
        }
        let mut out = vec![];
        for _ in 0..12 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            fm.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        let tail = &out[out.len() - 4096..];
        let up12 = ep_bell_tests::level(tail, 523.25, 48_000.0);
        let up2 = ep_bell_tests::level(tail, 293.66, 48_000.0);
        assert!(up12 > up2 * 4.0, "the held C4 plays an octave up ({up12}), not 2 semitones up ({up2})");
    }
}

/// An Electric Piano C7 at 48 kHz: its bell partial (13.9 times 2093 Hz, past the top of the
/// band) is left out, so nothing folds back to about 18.9 kHz; a middle C keeps its bell
/// (#775).
#[cfg(test)]
pub(crate) mod ep_bell_tests {
    use super::*;

    /// The level of `f` Hz in `x` (one DFT bin, Hann-windowed).
    pub(crate) fn level(x: &[f32], f: f32, sr: f32) -> f32 {
        let n = x.len();
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
            let a = std::f64::consts::TAU * f as f64 * i as f64 / sr as f64;
            re += *v as f64 * w * a.cos();
            im += *v as f64 * w * a.sin();
        }
        ((re * re + im * im).sqrt() / n as f64) as f32
    }

    fn play(note: u8) -> Vec<f32> {
        let mut ep = EPiano::new();
        ep.prepare(48_000.0, 512, 2);
        ep.note_on(0, note, 120);
        let mut out = vec![];
        for _ in 0..8 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            ep.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        out
    }

    #[test]
    fn a_high_notes_bell_does_not_fold_back() {
        let x = play(96);
        let f0 = 440.0 * 2f32.powf((96.0 - 69.0) / 12.0);
        let folded = 48_000.0 - f0 * 13.9;
        let fold = level(&x, folded, 48_000.0);
        let body = level(&x, f0, 48_000.0);
        assert!(fold < body * 1e-3, "the folded bell at {folded:.0} Hz: {fold} against the note's {body}");
        // a middle C's bell (3.6 kHz) still rings
        let c = play(60);
        let f0 = 440.0 * 2f32.powf((60.0 - 69.0) / 12.0);
        assert!(level(&c, f0 * 13.9, 48_000.0) > level(&c, f0, 48_000.0) * 0.01, "the bell of a middle C");
    }
}

/// A Wavetable saw C6 (1046.5 Hz) at 48 kHz: its harmonics past 22 are left out, so nothing
/// folds back across the band - harmonic 44 landed at 1954 Hz; a C3 plays its whole table as
/// before (#776).
#[cfg(test)]
mod wt_band_tests {
    use super::*;

    fn play(note: u8) -> Vec<f32> {
        let mut wt = WavetableSynth::new();
        wt.prepare(48_000.0, 512, 2);
        // the saw (table 3), no unison detune, the filter wide open
        wt.set_param("position", 300.0 / 7.0);
        wt.set_param("detune", 0.0);
        wt.set_param("cutoff", 18_000.0);
        wt.note_on(0, note, 120);
        let mut out = vec![];
        for _ in 0..16 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            wt.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        out.split_off(4096)
    }

    #[test]
    fn a_saw_c6_has_no_folded_harmonics() {
        let level = super::ep_bell_tests::level;
        let x = play(84);
        let f0 = 440.0 * 2f32.powf((84.0 - 69.0) / 12.0);
        let body = level(&x, f0, 48_000.0);
        for h in [40.0, 44.0] {
            let folded = 48_000.0 - f0 * h;
            let l = level(&x, folded, 48_000.0);
            assert!(l < body * 1e-3, "harmonic {h} folded to {folded:.0} Hz: {l} against the note's {body}");
        }
        // a C3's 48 harmonics all fit: the band is the whole table
        assert_eq!(wt_band(261.6 / 48_000.0), WT_BANDS.len() - 1);
        assert_eq!(WT_BANDS[wt_band(f0 / 48_000.0)], 16, "a C6 plays the 16-harmonic band");
    }
}

/// With every voice held, a two-note chord sounds both its notes: a new note takes the voice
/// started longest ago, never one the chord itself just took (#833: the quietest was taken, a
/// voice just started in its attack, so the chord's second note took the first's).
#[cfg(test)]
mod voice_steal_tests {
    use super::*;

    /// A voice taken by a new note fades out on every instrument: cut dead, its sound stopped between two
    /// samples, a click (#1792). What the new note - as soft as can be - changes at once is next to
    /// nothing, wherever in its wave the old one was; and 10 ms on the old one is gone. (The other drums
    /// take their voices as the Kick and the Tom do; their noise can't be compared.)
    #[test]
    fn a_taken_voice_fades_out() {
        let ids = ["fm_synth", "wavetable_synth", "epiano", "mallet_synth", "string_synth", "duo_synth", "cycle_blend", "grain_player", "grain_cloud", "grain_stream", "grain_studio", "kick_synth", "tom_synth"];
        let tone: Vec<f32> = (0..96_000).map(|i| (i as f32 * 0.02).sin() * 0.6).collect();
        // (and a chord of eight, every voice in use: the fifth and later ones cut theirs off dead)
        for (id, chord) in ids.into_iter().flat_map(|id| [(id, 1u8), (id, 8)]) {
            let make = || {
                let mut p = crate::fx::create(id).unwrap_or_else(|| panic!("{id}"));
                p.prepare(48_000.0, 64, 2);
                if id.starts_with("grain") || id == "cycle_blend" {
                    p.set_offline(true);
                    p.set_sample(Some(std::sync::Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![tone.clone()] })));
                }
                for (k, v) in [("attack", 5.0), ("sustain", 100.0), ("decay", 4_000.0), ("release", 2_000.0), ("spray", 0.0), ("octaves", 0.0), ("reverse", 0.0), ("voices", 3.0)] {
                    p.set_param(k, v);
                }
                // (one note is loud and plays longest, so it is the first to go; the others are soft)
                let drum = matches!(id, "kick_synth" | "tom_synth");
                p.note_on(0, if drum { 48 } else { 45 }, 127);
                p.process(&mut [vec![0.0f32; 64], vec![0.0; 64]], 64);
                let own = match id {
                    _ if drum => 8,
                    "grain_stream" | "grain_studio" => 8,
                    "string_synth" => 12,
                    _ => MAX_VOICES as u8,
                };
                (1..own).for_each(|n| p.note_on(0, 60 + n, 1));
                p
            };
            let mut worst = (0.0f32, 0.0f32, 0.0f32);
            for blocks in 20..36 {
                let mut heard = vec![];
                for more in [false, true] {
                    let mut p = make();
                    let mut out = vec![];
                    for b in 0..blocks + 16 {
                        if more && b == blocks {
                            (0..chord).for_each(|k| p.note_on(b % 50, 80 + k, 1));
                        }
                        let mut io = vec![vec![0.0f32; 64]; 2];
                        p.process(&mut io, 64);
                        out.extend_from_slice(&io[0]);
                    }
                    heard.push(out);
                }
                let at = blocks * 64 + blocks % 50;
                let d = |k: usize| (heard[1][k] - heard[0][k]).abs();
                let old = crate::dsp_common::test_util::largest(&heard[0][at..at + 400]);
                worst = (worst.0.max(d(at)), worst.1.max(old), worst.2.max((at + 480..at + 800).map(d).fold(0.0, f32::max)));
            }
            assert!(worst.1 > 1e-3 && worst.0 < worst.1 * 0.05, "{id}, {chord} notes: the sound stepped by {} of {}", worst.0, worst.1);
            assert!(worst.2 > worst.1 * 0.2, "{id}, {chord} notes: the old note went on ({} of {})", worst.2, worst.1);
        }
    }

    /// High notes of the FM Synth have only tones that belong to them: the modulator, up to sixteen times
    /// the note, folded back at half the sample rate (#1795). Where there is room, the modulation is as it
    /// was.
    #[test]
    fn high_fm_notes_fold_nothing_back() {
        use crate::dsp_common::test_util::{part_at, rms};
        let play = |note: u8, ratio: f32, sr: f32| {
            let mut s = FmSynth::new();
            s.prepare(sr, 512, 2);
            for (k, v) in [("ratio", ratio), ("index", 3.0), ("mod_decay", 5_000.0), ("sustain", 100.0), ("velocity", 0.0)] {
                assert!(s.set_param(k, v), "{k}");
            }
            s.note_on(0, note, 127);
            let mut out = vec![];
            for _ in 0..40 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                s.process(&mut io, 512);
                out.extend_from_slice(&io[0]);
            }
            out.split_off(480)
        };
        // what isn't a tone of the note: the note itself, and it with the modulator's tones added to or
        // taken from it, below half the rate
        let stray = |note: u8, ratio: f32, sr: f32| {
            let x = play(note, ratio, sr);
            let f = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
            let own: f32 = (-6..=6).map(|k| (f + k as f32 * f * ratio).abs()).filter(|h| *h < sr * 0.5).map(|h| part_at(&x, h, sr).powi(2) / 2.0).sum();
            ((rms(&x).powi(2) - own).max(0.0) / rms(&x).powi(2)).sqrt()
        };
        for (note, ratio) in [(96, 16.0), (84, 16.0), (72, 15.0), (108, 7.0)] {
            assert!(stray(note, ratio, 48_000.0) < 0.06, "note {note}, ratio {ratio}: {}", stray(note, ratio, 48_000.0));
        }
        // (a middle note at the default ratio: as many overtones as ever)
        let x = play(60, 2.0, 48_000.0);
        assert!(part_at(&x, 261.63 * 5.0, 48_000.0) > 0.3 * part_at(&x, 261.63, 48_000.0));
    }

    #[test]
    fn a_chord_on_full_polyphony_sounds_both_notes() {
        let mut s = FmSynth::new();
        s.prepare(48_000.0, 512, 2);
        let mut io = vec![vec![0.0f32; 512]; 2];
        for n in 40..40 + MAX_VOICES as u8 {
            s.note_on(0, n, 100);
        }
        s.process(&mut io, 512);
        assert!(s.v[..MAX_VOICES].iter().all(|x| x.env.active()), "every voice held");
        s.note_on(0, 70, 100);
        s.note_on(0, 74, 100);
        s.process(&mut io, 512);
        // (the taken ones are fading out, beside these)
        let notes: Vec<u8> = s.v[..MAX_VOICES].iter().filter(|x| x.env.active()).map(|x| x.note).collect();
        assert!(notes.contains(&70) && notes.contains(&74), "both chord notes sound: {notes:?}");
        assert!(!notes.contains(&40) && !notes.contains(&41), "the oldest two made room: {notes:?}");
    }
}
