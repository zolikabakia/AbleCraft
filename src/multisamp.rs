//! Multi Sampler: many samples in one instrument, each a zone over its own keys and velocities
//! (a whole sampled piano in one device, not a rack of hundreds). A note starts a voice for
//! every zone it falls in - so zones can overlap (layers) or split by velocity - each pitched
//! from its zone's root key, at its zone's level and pan, looping if the zone loops. Zones
//! that aren't playing cost nothing. AbleCraft's own instrument.
//!
//! A zone can play part of its sample (start and end - slices of one sample are zones over the
//! same sound), and can be **warped**: it then lasts its number of beats at the Set's tempo
//! whatever note plays it, the note changing only the pitch (two overlapping grains read the
//! sound at the note's pitch while the place they read from moves at the tempo).
//!
//! The engine hands the zones over through the plug-in interface: `zone_clear`, then for each
//! zone `target_zone` (its number), its sample (`set_sample`) and `z_lo` / `z_hi` / `z_root` /
//! `z_vlo` / `z_vhi` / `z_tune` / `z_gain` / `z_pan` / `z_loop` / `z_one_shot` / `z_track` / `z_warp` / `z_beats`, and its
//! start and end in frames as `z_start_k` / `z_start_r` (4096s and the rest: an f32 holds
//! frame numbers exactly only up to 16.7 million) and likewise `z_end_*` (0: the sample's end).

use crate::fx::{Params, lin, log};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, SampleSource, Unit, db_to_gain};
use std::sync::Arc;

static MS_PARAMS: [ParamInfo; 7] = [
    lin("transpose", "Transpose", -48.0, 48.0, 0.0, Unit::Semitones),
    log("attack", "Attack", 0.1, 5000.0, 1.0, Unit::Ms),
    log("decay", "Decay", 1.0, 20000.0, 20000.0, Unit::Ms),
    lin("sustain", "Sustain", 0.0, 100.0, 100.0, Unit::Percent),
    log("release", "Release", 1.0, 10000.0, 300.0, Unit::Ms),
    lin("vel_sens", "Velocity Sens", 0.0, 100.0, 70.0, Unit::Percent),
    lin("level", "Level", -36.0, 6.0, 0.0, Unit::Db),
];
pub static MS_INFO: PluginInfo = PluginInfo { id: "multi_sampler", name: "Multi Sampler", short_name: "Multi", category: Category::Instrument, params: &MS_PARAMS, is_instrument: true, audiosuite: false };

/// One zone as the instrument holds it.
#[derive(Clone)]
struct ZoneRt {
    sample: Option<Arc<dyn SampleSource>>,
    lo: u8,
    hi: u8,
    root: f32,
    vlo: u8,
    vhi: u8,
    tune: f32,
    gain: f32,
    gl: f32,
    gr: f32,
    looped: bool,
    /// where the loop starts, frames from `start` (0: the whole part)
    loop_start: usize,
    /// the part of the sample it plays (frames; `end` 0 = to the sample's end)
    start: usize,
    end: usize,
    /// warped: it lasts `beats` at the Set's tempo whatever the note
    warp: bool,
    beats: f64,
    /// one-shot: a note-off doesn't end it, it plays to the end of its part (#715)
    one_shot: bool,
    /// semitones of pitch a key (0: the same on every key - #1241)
    track: f32,
}
impl Default for ZoneRt {
    fn default() -> Self {
        Self { sample: None, lo: 0, hi: 127, root: 60.0, vlo: 1, vhi: 127, tune: 0.0, gain: 1.0, gl: 1.0, gr: 1.0, looped: false, loop_start: 0, start: 0, end: 0, warp: false, beats: 4.0, one_shot: false, track: 1.0 }
    }
}
impl ZoneRt {
    fn set_pan(&mut self, pan: f32) {
        let p = pan.clamp(-1.0, 1.0);
        (self.gl, self.gr) = ((1.0 - p).min(1.0), (1.0 + p).min(1.0));
    }
}

const VOICES: usize = 48;

/// A `z_*_k` value (a count of 4096 frames) in frames, at most `MAX_ZONE_FRAME` (#770).
fn k4096(v: f32) -> usize {
    ((v.max(0.0) as f64).min((crate::model::MAX_ZONE_FRAME / 4096) as f64) as usize) * 4096
}

/// Queued with the notes (see `MultiSampler::apply`): the sustain pedal and All Notes Off.
const PEDAL: u8 = 200;
const ALL_OFF: u8 = 201;
/// A warped zone's grain: 60 ms at the rate `sr`, in samples.
fn grain_len(sr: f32) -> u32 {
    ((0.06 * sr) as u32).max(64)
}

/// The most notes, pedal moves and All Notes Off queued in one block (room reserved up front).
const EVENTS_MAX: usize = 256;

#[derive(Clone, Copy, Default)]
struct Voice {
    on: bool,
    held: bool,
    note: u8,
    zone: usize,
    pos: f64,
    step: f64,
    gain: f32,
    /// the envelope: 1 attack, 2 decay / sustain, 3 release; its level
    stage: u8,
    env: f32,
    /// how long it has played (samples), for choosing which to cut when all are busy
    age: u32,
    /// warped: where in the part it is (frames, moving at the tempo), where each of its two
    /// grains began reading, and how far into a grain it is (samples)
    warp: bool,
    t: f64,
    ga: [f64; 2],
    gage: u32,
    /// the sample it was started on (its address) and the part of it its zone played: when the
    /// zones are sent again it finds its zone by these (`rebind_voices`), not by its number -
    /// slices share one sample, and after one was deleted the number led to another (#807)
    src: usize,
    start: usize,
    end: usize,
    loop_start: usize,
    looped: bool,
}

/// A place `p` past the end of a looped part `len` frames long, back in its loop: the loop's
/// start `loop_start` (frames from the part's start; 0, the part's start) plus what it went past
/// by - more than once round for a step longer than the loop (a short single-cycle loop played
/// high held the part's last value, #771). Warped and unwarped voices both loop by it (#847).
fn loop_back(p: f64, len: f64, loop_start: usize) -> f64 {
    let ls = (loop_start as f64).min(len - 1.0).max(0.0);
    let p = p - (len - ls);
    if p >= len { ls + (p - ls).rem_euclid(len - ls) } else { p }
}

/// Where a read at `p` lands in a part `len` frames long: `p` inside it; past its end, round to
/// the loop's start when `looped`, else nowhere (None: silence, or the voice ends). Every read
/// position of a voice goes through this - its place, each grain's read, the unwarped place: the
/// grains wrapped to the part's start on their own and replayed the attack each pass (#933,
/// after #847 had moved only the voice's place).
fn part_pos(p: f64, len: f64, looped: bool, loop_start: usize) -> Option<f64> {
    if p < len {
        Some(p)
    } else if looped {
        Some(loop_back(p, len, loop_start))
    } else {
        None
    }
}

/// A sample's address, as a voice keeps it.
fn addr(s: &Arc<dyn SampleSource>) -> usize {
    Arc::as_ptr(s) as *const () as usize
}

pub struct MultiSampler {
    p: Params,
    sr: f32,
    zones: Vec<ZoneRt>,
    /// The zones before they were last sent again, kept until the next time: their samples
    /// stay alive while the new ones come in, so a new sample can't take a freed one's address
    /// and pass for it (#510).
    old_zones: Vec<ZoneRt>,
    target: usize,
    v: [Voice; VOICES],
    events: Vec<(usize, u8, u8)>,
    pedal: bool,
    pedal_held: Vec<u8>,
    /// the Set's tempo (warped zones follow it)
    tempo: f64,
    /// the zones were sent again: the voices find their zones before the next block
    rebind: bool,
}

impl MultiSampler {
    pub fn new() -> Self {
        Self { p: Params::new(&MS_INFO), sr: 48000.0, zones: vec![], old_zones: vec![], target: 0, v: [Voice::default(); VOICES], events: Vec::with_capacity(EVENTS_MAX), pedal: false, pedal_held: Vec::with_capacity(128), tempo: 120.0, rebind: false }
    }
    fn g(&self, id: &str) -> f32 {
        self.p.get(id).unwrap_or(0.0)
    }
    fn zone(&mut self) -> Option<&mut ZoneRt> {
        let t = self.target;
        if self.zones.len() <= t {
            self.zones.resize(t + 1, ZoneRt::default());
        }
        self.zones.get_mut(t)
    }
    fn start(&mut self, note: u8, vel: u8) {
        let transpose = self.g("transpose");
        let sens = self.g("vel_sens") / 100.0;
        let velg = 1.0 - sens + sens * (vel as f32 / 127.0).powi(2);
        for zi in 0..self.zones.len() {
            let z = &self.zones[zi];
            if note < z.lo.min(z.hi) || note > z.hi.max(z.lo) || vel < z.vlo.min(z.vhi) || vel > z.vhi.max(z.vlo) {
                continue;
            }
            let Some(src) = z.sample.as_ref() else { continue };
            if src.frames() < 2 {
                continue;
            }
            let semis = (note as f64 - z.root as f64) * z.track as f64 + transpose as f64 + z.tune as f64 / 100.0;
            let step = 2f64.powf(semis / 12.0) * src.sample_rate().max(1.0) as f64 / self.sr as f64;
            let gain = z.gain * velg;
            // (warped, the second grain is half way through at the start: it began half a grain
            // before the part, so both read its first sound together - it read 30 ms in, at full
            // level, and the attack only faded in under it - #1343)
            // a free voice, else the oldest
            let src = addr(src);
            let k = self.v.iter().position(|v| !v.on).unwrap_or_else(|| (0..VOICES).max_by_key(|&i| self.v[i].age).unwrap_or(0));
            self.v[k] = Voice { on: true, held: true, note, zone: zi, pos: 0.0, step, gain, stage: 1, env: 0.0, age: 0, warp: z.warp, t: 0.0, ga: [0.0, -((grain_len(self.sr) / 2) as f64) * step], gage: 0, src, start: z.start, end: z.end, loop_start: z.loop_start, looped: z.looped };
        }
        // (a key struck again under the pedal is a new note: pedal-up doesn't end it)
        self.pedal_held.retain(|&n| n != note);
    }
    /// After the zones were sent again (`zone_clear`), each sounding voice finds its zone: the
    /// one at its number if it still plays the voice's sample and part, else the first that
    /// does (over the voice's key first); with as many zones as before and the same sample at
    /// its number, that zone was edited and the voice plays on with it; else its zone is gone
    /// and it stops (#807). No memory asked for; voices times zones, once after a re-send.
    fn rebind_voices(&mut self) {
        self.rebind = false;
        let same_count = self.zones.len() == self.old_zones.len();
        let zones = &self.zones;
        for v in self.v.iter_mut().filter(|v| v.on) {
            let ours = |z: &ZoneRt| z.sample.as_ref().is_some_and(|s| addr(s) == v.src) && z.start == v.start && z.end == v.end && z.loop_start == v.loop_start && z.looped == v.looped;
            let keys = |z: &ZoneRt| v.note >= z.lo.min(z.hi) && v.note <= z.hi.max(z.lo);
            if zones.get(v.zone).is_some_and(ours) {
                continue;
            }
            if let Some(k) = zones.iter().position(|z| ours(z) && keys(z)).or_else(|| zones.iter().position(ours)) {
                v.zone = k;
                continue;
            }
            match zones.get(v.zone) {
                Some(z) if same_count && z.sample.as_ref().is_some_and(|s| addr(s) == v.src) => {
                    (v.start, v.end, v.loop_start, v.looped) = (z.start, z.end, z.loop_start, z.looped);
                }
                _ => v.on = false,
            }
        }
    }
    /// An event for this block, within the room reserved: past `EVENTS_MAX` in one block the
    /// rest are dropped rather than the list grown on the audio thread (#235).
    fn queue(&mut self, e: (usize, u8, u8)) {
        if self.events.len() < EVENTS_MAX {
            self.events.push(e);
        }
    }
    /// The sustain pedal up or down, in its place among the block's notes.
    fn set_pedal(&mut self, down: bool) {
        self.pedal = down;
        if !down {
            // (let go in place: the list keeps its room for the next time - #235)
            while let Some(n) = self.pedal_held.pop() {
                self.release(n);
            }
        }
    }
    /// One queued event in its place: a note (velocity 0: let go), or the pedal (`PEDAL`, its
    /// value) or All Notes Off (`ALL_OFF`).
    fn apply(&mut self, note: u8, vel: u8) {
        match note {
            PEDAL => self.set_pedal(vel >= 64),
            ALL_OFF => self.all_notes_off(),
            _ if vel == 0 => self.release(note),
            _ => self.start(note, vel),
        }
    }
    fn release(&mut self, note: u8) {
        if self.pedal {
            if !self.pedal_held.contains(&note) {
                self.pedal_held.push(note);
            }
            return;
        }
        // (a one-shot zone's voice plays on to its end: a note-off doesn't release it - #715)
        let zones = &self.zones;
        for v in self.v.iter_mut().filter(|v| v.on && v.held && v.note == note) {
            v.held = false;
            if !zones.get(v.zone).is_some_and(|z| z.one_shot) {
                v.stage = 3;
            }
        }
    }
}

impl Default for MultiSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for MultiSampler {
    fn info(&self) -> &'static PluginInfo {
        &MS_INFO
    }
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        let byte = |v: f32| v.round().clamp(0.0, 127.0) as u8;
        match id {
            "zone_clear" => {
                // (the zones are sent again whenever one changes - a Tune or Gain dragged while a
                // chord is held: the voices play on, each finding its zone again before the next
                // block, `rebind_voices`; one whose zone is gone stops)
                // (the zones before are kept, with their samples, until the next time; the two
                // lists swap, so no memory is asked for once both have grown. Voices still to
                // find their zones from a re-send before find them now, while those live.)
                if self.rebind {
                    self.rebind_voices();
                }
                std::mem::swap(&mut self.zones, &mut self.old_zones);
                self.zones.clear();
                self.rebind = true;
            }
            "target_zone" => self.target = v.max(0.0) as usize,
            "z_lo" => self.zone().map(|z| z.lo = byte(v)).unwrap_or(()),
            "z_hi" => self.zone().map(|z| z.hi = byte(v)).unwrap_or(()),
            "z_root" => self.zone().map(|z| z.root = v.clamp(0.0, 127.0)).unwrap_or(()),
            "z_vlo" => self.zone().map(|z| z.vlo = byte(v)).unwrap_or(()),
            "z_vhi" => self.zone().map(|z| z.vhi = byte(v)).unwrap_or(()),
            "z_tune" => self.zone().map(|z| z.tune = v).unwrap_or(()),
            "z_gain" => self.zone().map(|z| z.gain = db_to_gain(v)).unwrap_or(()),
            "z_pan" => self.zone().map(|z| z.set_pan(v)).unwrap_or(()),
            "z_loop" => self.zone().map(|z| z.looped = v >= 0.5).unwrap_or(()),
            "z_one_shot" => self.zone().map(|z| z.one_shot = v >= 0.5).unwrap_or(()),
            "z_track" => self.zone().map(|z| z.track = v / 100.0).unwrap_or(()),
            "z_warp" => self.zone().map(|z| z.warp = v >= 0.5).unwrap_or(()),
            "z_beats" => self.zone().map(|z| z.beats = (v as f64).max(0.25)).unwrap_or(()),
            // (4096s at most 2^28 of them - MAX_ZONE_FRAME: a larger count overflowed here, on the
            // audio thread, and the wrong part played - #770)
            "z_start_k" => self.zone().map(|z| z.start = k4096(v) + z.start % 4096).unwrap_or(()),
            "z_start_r" => self.zone().map(|z| z.start = z.start / 4096 * 4096 + (v.max(0.0) as usize).min(4095)).unwrap_or(()),
            "z_end_k" => self.zone().map(|z| z.end = k4096(v) + z.end % 4096).unwrap_or(()),
            "z_end_r" => self.zone().map(|z| z.end = z.end / 4096 * 4096 + (v.max(0.0) as usize).min(4095)).unwrap_or(()),
            "z_ls_k" => self.zone().map(|z| z.loop_start = k4096(v) + z.loop_start % 4096).unwrap_or(()),
            "z_ls_r" => self.zone().map(|z| z.loop_start = z.loop_start / 4096 * 4096 + (v.max(0.0) as usize).min(4095)).unwrap_or(()),
            _ => return self.p.set(id, v),
        }
        true
    }
    fn param(&self, id: &str) -> Option<f32> {
        match id {
            "zone_count" => Some(self.zones.len() as f32),
            _ => self.p.get(id),
        }
    }
    fn set_sample(&mut self, sample: Option<Arc<dyn SampleSource>>) -> bool {
        // (a voice whose sample is gone stops before the next block, `rebind_voices`, while the
        // sample it played is still alive in `old_zones` and its address can't have been given
        // to a new one - #510)
        if let Some(z) = self.zone() {
            z.sample = sample;
        }
        true
    }
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr.max(1.0);
    }
    fn reset(&mut self) {
        self.v = [Voice::default(); VOICES];
        // (the pedal too: its coming up may never arrive - #1526)
        self.pedal = false;
        self.pedal_held.clear();
        self.events.clear();
    }
    fn set_transport(&mut self, t: &soundcraft_dsp::Transport) {
        self.tempo = t.tempo.max(1.0);
    }
    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        self.queue((offset, note, velocity.max(1)));
    }
    fn note_off(&mut self, offset: usize, note: u8) {
        self.queue((offset, note, 0));
    }
    fn midi(&mut self, offset: usize, msg: [u8; 3]) {
        // (queued with the notes, in their order: a pedal or All Notes Off later in the block
        // doesn't act ahead of the notes before it)
        match (msg[0] & 0xF0, msg[1]) {
            // the sustain pedal holds released notes until it comes up
            (0xB0, 64) => self.queue((offset, PEDAL, msg[2])),
            // Reset All Controllers lifts it (#1365)
            (0xB0, 121) => self.queue((offset, PEDAL, 0)),
            (0xB0, 120 | 123) => self.queue((offset, ALL_OFF, 0)),
            _ => {}
        }
    }
    fn all_notes_off(&mut self) {
        self.pedal = false;
        self.pedal_held.clear();
        for v in self.v.iter_mut().filter(|v| v.on) {
            v.held = false;
            v.stage = 3;
        }
    }
    fn tail_samples(&self) -> usize {
        (self.g("release") * 0.001 * self.sr * 8.0) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let n = io.iter().map(|c| c.len()).min().unwrap_or(0).min(frames);
        for c in io.iter_mut() {
            c[..n].fill(0.0);
        }
        if self.rebind {
            self.rebind_voices();
        }
        let sr = self.sr;
        let att = 1.0 / (self.g("attack") * 0.001 * sr).max(1.0);
        let dk = (-1.0 / (self.g("decay") * 0.001 * sr).max(1.0)).exp();
        let sus = self.g("sustain") / 100.0;
        let rk = (-1.0 / (self.g("release") * 0.001 * sr).max(1.0)).exp();
        let level = db_to_gain(self.g("level"));
        let mut evs = std::mem::take(&mut self.events);
        evs.sort_by_key(|e| e.0);
        let mut k = 0;
        // between events, each voice runs through its stretch at once
        let mut start = 0;
        while start <= n {
            while k < evs.len() && evs[k].0 <= start {
                let (_, note, vel) = evs[k];
                self.apply(note, vel);
                k += 1;
            }
            if start == n {
                break;
            }
            let end = if k < evs.len() { evs[k].0.clamp(start + 1, n) } else { n };
            for v in self.v.iter_mut().filter(|v| v.on) {
                let Some(z) = self.zones.get(v.zone) else {
                    v.on = false;
                    continue;
                };
                let Some(src) = z.sample.as_ref() else {
                    v.on = false;
                    continue;
                };
                if addr(src) != v.src {
                    v.on = false;
                    continue;
                }
                let ch0 = src.channel(0).unwrap_or(&[]);
                let ch1 = src.channel(1).unwrap_or(ch0);
                let frames = ch0.len().min(ch1.len());
                let last = frames.saturating_sub(1);
                // the part it plays: from its start up to its end (the frame past its last; the
                // sample's end by default) - capped at the sample's last frame, a zone ending
                // there (an SFZ's end = loop end + 1) played one frame short and a short loop
                // sharp (#914)
                let s0 = z.start.min(last.saturating_sub(1));
                let e0 = if z.end == 0 || z.end > frames { frames } else { z.end.max(s0 + 1) };
                let len = (e0 - s0) as f64;
                if last < 1 || len < 1.0 {
                    v.on = false;
                    continue;
                }
                // (where a looped part goes on from after its last frame)
                let ls_i = s0 + z.loop_start.min(e0 - s0 - 1);
                let looped = z.looped;
                let read = |p: f64| -> (f32, f32) {
                    let p = s0 as f64 + p.clamp(0.0, len - 1e-6);
                    let i0 = (p as usize).min(e0 - 1);
                    let f = (p - i0 as f64) as f32;
                    // the frame after: within the sample, or for a looped part past its end, its
                    // loop start
                    let i1 = if i0 + 1 >= e0 && looped { ls_i } else { (i0 + 1).min(last) };
                    (ch0[i0] + (ch0[i1] - ch0[i0]) * f, ch1[i0] + (ch1[i1] - ch1[i0]) * f)
                };
                // warped: the place moves at the tempo (the part lasts its beats), the grains
                // read at the note's pitch, each 60 ms long, half a grain apart
                let grain = grain_len(sr);
                let speed = len / (z.beats.max(0.25) * 60.0 / self.tempo * sr as f64);
                let (gl, gr) = (z.gl * v.gain * level, z.gr * v.gain * level);
                for i in start..end {
                    // the envelope
                    match v.stage {
                        1 => {
                            v.env += att;
                            if v.env >= 1.0 {
                                v.env = 1.0;
                                v.stage = 2;
                            }
                        }
                        2 => v.env = sus + (v.env - sus) * dk,
                        _ => {
                            v.env *= rk;
                            if v.env < 1e-4 {
                                v.on = false;
                                break;
                            }
                        }
                    }
                    // (a looped part loops through its release too: the envelope ends it)
                    let looping_now = z.looped && (v.held || v.stage == 3);
                    let (l, r) = if v.warp {
                        // (to the loop's start, as unwarped - #847)
                        match part_pos(v.t, len, looping_now, z.loop_start) {
                            Some(t) => v.t = t,
                            None => {
                                v.on = false;
                                break;
                            }
                        }
                        let (mut l, mut r) = (0.0, 0.0);
                        for g in 0..2 {
                            let age = (v.gage + g as u32 * grain / 2) % grain;
                            if age == 0 {
                                v.ga[g] = v.t;
                            }
                            let w = crate::inst::sin_t(age as f32 / grain as f32 * 0.5);
                            // (past the part's end: round to the loop's start, or silent)
                            let (a, b) = match part_pos(v.ga[g] + age as f64 * v.step, len, z.looped, z.loop_start) {
                                Some(p) => read(p),
                                None => (0.0, 0.0),
                            };
                            l += a * w * w;
                            r += b * w * w;
                        }
                        v.gage = (v.gage + 1) % grain;
                        v.t += speed;
                        (l, r)
                    } else {
                        match part_pos(v.pos, len, looping_now, z.loop_start) {
                            Some(pos) => v.pos = pos,
                            None => {
                                v.on = false;
                                break;
                            }
                        }
                        let x = read(v.pos);
                        v.pos += v.step;
                        x
                    };
                    io[0][i] += l * v.env * gl;
                    if io.len() > 1 {
                        io[1][i] += r * v.env * gr;
                    }
                }
                v.age = v.age.saturating_add((end - start) as u32);
            }
            start = end;
        }
        // anything past the block's end comes first next time
        while k < evs.len() {
            let (_, note, vel) = evs[k];
            self.apply(note, vel);
            k += 1;
        }
        evs.clear();
        self.events = evs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Buf(Vec<f32>);
    impl SampleSource for Buf {
        fn sample_rate(&self) -> f32 {
            48_000.0
        }
        fn num_channels(&self) -> usize {
            1
        }
        fn channel(&self, ch: usize) -> Option<&[f32]> {
            (ch == 0).then_some(self.0.as_slice())
        }
    }

    fn block(m: &mut MultiSampler) -> f32 {
        let mut io = vec![vec![0.0f32; 512]; 2];
        m.process(&mut io, 512);
        io[0].iter().fold(0.0f32, |a, x| a.max(x.abs()))
    }

    /// A key struck again under the pedal keeps sounding at pedal-up (#233); a pedal-down later
    /// in a block doesn't hold a note let go before it (#376); the zones sent again keep the
    /// chord playing (#234); a looped note releases through its loop (#370).
    #[test]
    fn notes_live_through_pedals_zone_changes_and_loops() {
        let mut m = two_zones();
        m.set_param("release", 300.0);
        // pedal, C, let go, C again held, pedal up: the held C stays
        m.midi(0, [0xB0, 64, 127]);
        m.note_on(0, 50, 100);
        block(&mut m);
        m.note_off(0, 50);
        m.note_on(10, 50, 100);
        block(&mut m);
        m.midi(0, [0xB0, 64, 0]);
        for _ in 0..40 {
            block(&mut m);
        }
        assert!(m.v.iter().any(|v| v.on && v.held && v.note == 50), "the key held stays");
        // a note let go at 10, the pedal down at 200 of the same block: the note is let go
        let mut m = two_zones();
        m.note_on(0, 52, 100);
        block(&mut m);
        m.note_off(10, 52);
        m.midi(200, [0xB0, 64, 127]);
        block(&mut m);
        assert!(m.v.iter().all(|v| !v.on || !v.held), "let go before the pedal came down");
        // a chord held while the zones are sent again (a Tune dragged): it plays on
        let mut m = two_zones();
        m.note_on(0, 50, 100);
        m.note_on(0, 55, 100);
        block(&mut m);
        let tone = m.zones[0].sample.clone();
        m.set_param("zone_clear", 1.0);
        for (z, (lo, hi, root)) in [(48.0, 59.0, 55.5), (60.0, 72.0, 66.0)].into_iter().enumerate() {
            m.set_param("target_zone", z as f32);
            m.set_sample(tone.clone());
            m.set_param("z_lo", lo);
            m.set_param("z_hi", hi);
            m.set_param("z_root", root);
        }
        assert!(block(&mut m) > 0.05, "still sounding");
        // a looped zone: let go, it fades with its release, not cut at the loop's end
        let mut m = two_zones();
        m.set_param("target_zone", 0.0);
        m.set_param("z_loop", 1.0);
        m.set_param("release", 2_000.0);
        m.note_on(0, 55, 100);
        for _ in 0..90 {
            block(&mut m);
        }
        m.note_off(0, 55);
        let mut last = 0.0;
        for _ in 0..20 {
            last = block(&mut m);
        }
        assert!(last > 0.01, "still ringing in its release: {last}");
    }

    /// A one-shot zone plays its whole sample after a short note: a drum hit from an SFZ kit
    /// marked one_shot was cut off at the note-off, with the release (#715).
    #[test]
    fn a_one_shot_zone_plays_on_after_its_note_off() {
        let level_after = |one_shot: bool| {
            let mut m = two_zones();
            m.set_param("target_zone", 0.0);
            m.set_param("z_one_shot", if one_shot { 1.0 } else { 0.0 });
            m.set_param("release", 20.0);
            m.note_on(0, 55, 100);
            let mut io = vec![vec![0.0f32; 512]; 2];
            m.process(&mut io, 512);
            m.note_off(0, 55);
            // 0.25 s after the note-off (the sample is a second long)
            let mut last = 0.0f32;
            for _ in 0..24 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                m.process(&mut io, 512);
                last = io[0].iter().fold(0.0f32, |a, v| a.max(v.abs()));
            }
            last
        };
        assert!(level_after(true) > 0.1, "the one-shot plays on: {}", level_after(true));
        assert!(level_after(false) < 1e-3, "an ordinary zone ends with its release");
    }

    /// A Multi Sampler with two zones of a 240 Hz tone: keys 48-59 (root 55) and 60-72 (root
    /// 66, soft notes only).
    fn two_zones() -> MultiSampler {
        let mut m = MultiSampler::new();
        m.prepare(48_000.0, 512, 2);
        let tone: Arc<dyn SampleSource> = Arc::new(Buf((0..48_000).map(|i| (i as f32 * 240.0 / 48_000.0 * std::f32::consts::TAU).sin() * 0.5).collect()));
        m.set_param("zone_clear", 1.0);
        for (z, (lo, hi, root, vhi)) in [(48.0, 59.0, 55.0, 127.0), (60.0, 72.0, 66.0, 90.0)].into_iter().enumerate() {
            m.set_param("target_zone", z as f32);
            m.set_sample(Some(tone.clone()));
            m.set_param("z_lo", lo);
            m.set_param("z_hi", hi);
            m.set_param("z_root", root);
            m.set_param("z_vhi", vhi);
        }
        m
    }

    fn play(m: &mut MultiSampler, note: u8, vel: u8) -> Vec<f32> {
        m.note_on(0, note, vel);
        let mut out = vec![];
        for _ in 0..20 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            m.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        out
    }

    /// A note held while its zone gets another sample stops when the sample is set, and the
    /// zones sent before keep their samples alive until the next re-send, so a new sample can't
    /// take a freed one's address and pass for it (#510).
    #[test]
    fn a_replaced_sample_stops_its_notes() {
        let mut m = MultiSampler::new();
        m.prepare(48_000.0, 512, 2);
        let old: Arc<dyn SampleSource> = Arc::new(Buf(vec![0.5; 48_000]));
        m.set_param("zone_clear", 1.0);
        m.set_param("target_zone", 0.0);
        m.set_sample(Some(old.clone()));
        m.set_param("z_lo", 0.0);
        m.set_param("z_hi", 127.0);
        m.note_on(0, 60, 100);
        block(&mut m);
        assert!(m.v.iter().any(|v| v.on && v.note == 60), "the note plays");
        // the zones sent again: the old sample is still held by the kept zones
        m.set_param("zone_clear", 1.0);
        m.set_param("target_zone", 0.0);
        assert!(Arc::strong_count(&old) > 1, "the zones before keep their sample");
        let new: Arc<dyn SampleSource> = Arc::new(Buf(vec![0.25; 48_000]));
        m.set_sample(Some(new));
        // (it stops before the next block plays anything)
        assert_eq!(block(&mut m), 0.0, "nothing of the old note is heard");
        assert!(!m.v.iter().any(|v| v.on && v.note == 60), "the note stops when its sample is replaced");
    }

    /// Three slices of one sample (keys 60-62, a quarter second each): a held note on slice 3
    /// plays on exactly as before when slice 1 is deleted or the slices are reordered, the voice
    /// now on slice 3's new number - it jumped into another slice, the sample being the same
    /// (#807).
    #[test]
    fn a_held_slice_plays_on_when_other_slices_go_or_move() {
        let ramp: Arc<dyn SampleSource> = Arc::new(Buf((0..48_000).map(|i| i as f32 / 48_000.0).collect()));
        let send = |m: &mut MultiSampler, order: &[usize]| {
            m.set_param("zone_clear", 1.0);
            for (z, &k) in order.iter().enumerate() {
                let (a, b) = (k * 12_000, (k + 1) * 12_000);
                m.set_param("target_zone", z as f32);
                m.set_sample(Some(ramp.clone()));
                for (id, v) in [("z_lo", 60 + k), ("z_hi", 60 + k), ("z_root", 60 + k), ("z_start_k", a / 4096), ("z_start_r", a % 4096), ("z_end_k", b / 4096), ("z_end_r", b % 4096)] {
                    m.set_param(id, v as f32);
                }
            }
        };
        for (order, now) in [(vec![1usize, 2], 1usize), (vec![2, 0, 1], 0)] {
            let sampler = || {
                let mut m = MultiSampler::new();
                m.prepare(48_000.0, 512, 2);
                send(&mut m, &[0, 1, 2]);
                m.note_on(0, 62, 100);
                m
            };
            let (mut reference, mut m) = (sampler(), sampler());
            let (mut want, mut got) = (vec![], vec![]);
            for k in 0..16 {
                if k == 6 {
                    send(&mut m, &order);
                }
                for (s, out) in [(&mut reference, &mut want), (&mut m, &mut got)] {
                    let mut io = vec![vec![0.0f32; 512]; 2];
                    s.process(&mut io, 512);
                    out.extend_from_slice(&io[0]);
                }
            }
            assert!(want.iter().any(|x| x.abs() > 0.1), "the note sounds");
            assert!(want == got, "slices {order:?}: the held note plays on as it was");
            assert!(m.v.iter().any(|v| v.on && v.note == 62 && v.zone == now), "slices {order:?}: on slice 3's new number");
        }
    }

    #[test]
    fn a_note_plays_its_zone_at_its_pitch() {
        let mut m = two_zones();
        assert_eq!(m.param("zone_count"), Some(2.0));
        // the root key plays the sample as it is: 240 Hz
        let x = play(&mut m, 55, 100);
        let crossings = x[1000..5800].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((crossings as i32 - 24).abs() <= 1, "{crossings} in 0.1 s");
        // an octave above the root (67 in the second zone, root 66 + 1... ) - here 66 + 12 = 78
        // is outside it; 72 is 6 semitones up
        let mut m = two_zones();
        let up = play(&mut m, 72, 60);
        let c2 = up[1000..5800].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((c2 as f32 - 24.0 * 2f32.powf(6.0 / 12.0)).abs() <= 1.5, "{c2}");
    }

    /// An 8-frame looped part played almost four octaves up (a step of about 15 frames, past
    /// the whole loop) keeps reading inside its loop - a moving tone, not one value held (#771).
    #[test]
    fn a_short_loop_played_high_keeps_looping() {
        let mut m = two_zones();
        m.set_param("target_zone", 0.0);
        m.set_param("z_hi", 127.0);
        m.set_param("z_start_k", 0.0);
        m.set_param("z_start_r", 0.0);
        m.set_param("z_end_k", 0.0);
        m.set_param("z_end_r", 8.0);
        m.set_param("z_ls_k", 0.0);
        m.set_param("z_ls_r", 0.0);
        m.set_param("z_loop", 1.0);
        m.note_on(0, 55 + 47, 100);
        let mut io = vec![vec![0.0f32; 512]; 2];
        for _ in 0..4 {
            io = vec![vec![0.0f32; 512]; 2];
            m.process(&mut io, 512);
        }
        let peak = io[0].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let moves = io[0].windows(2).fold(0.0f32, |a, w| a.max((w[1] - w[0]).abs()));
        assert!(peak > 1e-3, "it plays: {peak}");
        assert!(moves > peak * 0.1, "the loop keeps moving: steps of {moves} against a peak of {peak}");
    }

    /// A huge count of 4096 frames sent for a zone's start, end or loop start is bounded, and
    /// a note on it plays: it overflowed here, on the audio thread (#770).
    #[test]
    fn a_huge_zone_place_is_bounded() {
        let mut m = two_zones();
        m.set_param("target_zone", 0.0);
        for id in ["z_start_k", "z_end_k", "z_ls_k"] {
            m.set_param(id, 4.5e15);
        }
        m.set_param("z_loop", 1.0);
        let z = &m.zones[0];
        let max = crate::model::MAX_ZONE_FRAME;
        assert!(z.start <= max && z.end <= max && z.loop_start <= max, "{} {} {}", z.start, z.end, z.loop_start);
        m.note_on(0, 55, 100);
        let mut io = vec![vec![0.0f32; 512]; 2];
        m.process(&mut io, 512);
        assert!(io[0].iter().all(|v| v.is_finite()));
    }

    #[test]
    fn a_zone_plays_only_its_part() {
        // one zone: frames 12 000 to 24 000 of the tone (a quarter second), one shot
        let mut m = two_zones();
        m.set_param("target_zone", 0.0);
        m.set_param("z_start_k", 2.0);
        m.set_param("z_start_r", 12_000.0 - 8192.0);
        m.set_param("z_end_k", 5.0);
        m.set_param("z_end_r", 24_000.0 - 20_480.0);
        m.note_on(0, 55, 100);
        let mut x = vec![];
        for _ in 0..40 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            m.process(&mut io, 512);
            x.extend_from_slice(&io[0]);
        }
        let last = x.iter().rposition(|v| v.abs() > 1e-4).unwrap();
        assert!((11_900..12_100).contains(&last), "it ends after its part: {last}");
    }

    #[test]
    fn a_warped_zone_lasts_its_beats_at_the_tempo_whatever_the_note() {
        // the first zone warped to 1 beat, one shot: at 120 BPM it lasts half a second, also
        // when played an octave up (where unwarped it would last half as long)
        let lasting = |note: u8, tempo: f64| {
            let mut m = two_zones();
            m.set_param("target_zone", 0.0);
            m.set_param("z_warp", 1.0);
            m.set_param("z_beats", 1.0);
            m.set_transport(&soundcraft_dsp::Transport { tempo, ..Default::default() });
            m.note_on(0, note, 100);
            let mut out = vec![];
            for _ in 0..120 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                m.process(&mut io, 512);
                out.extend_from_slice(&io[0]);
            }
            out.iter().rposition(|v| v.abs() > 1e-4).unwrap_or(0) as f32 / 48_000.0
        };
        let base = lasting(55, 120.0);
        assert!((base - 0.5).abs() < 0.02, "{base} s");
        let up = lasting(59, 120.0);
        assert!((up - 0.5).abs() < 0.02, "a higher note keeps the length: {up} s");
        let slow = lasting(55, 60.0);
        assert!((slow - 1.0).abs() < 0.03, "half the tempo, twice as long: {slow} s");
    }

    /// A warped, looped zone held through three passes never plays its attack again: its grains
    /// read past the part's end wrapped to the part's start, not the loop's (#933).
    #[test]
    fn a_warped_looped_zone_never_replays_its_attack() {
        let mut m = MultiSampler::new();
        m.prepare(48_000.0, 512, 2);
        // a loud flat attack, silence, then a quiet tone from the loop's start on
        let x: Vec<f32> = (0..48_000).map(|i| if i < 2_000 { 0.5 } else if i < 24_000 { 0.0 } else { (i as f32 * 0.05).sin() * 0.05 }).collect();
        let s: Arc<dyn SampleSource> = Arc::new(Buf(x));
        m.set_param("zone_clear", 1.0);
        m.set_param("target_zone", 0.0);
        m.set_sample(Some(s));
        for (id, v) in [("z_root", 60.0), ("z_warp", 1.0), ("z_beats", 1.0), ("z_loop", 1.0), ("z_ls_k", 5.0), ("z_ls_r", 24_000.0 - 20_480.0)] {
            m.set_param(id, v);
        }
        m.set_transport(&soundcraft_dsp::Transport { tempo: 120.0, ..Default::default() });
        m.note_on(0, 60, 100);
        let mut out = vec![];
        for _ in 0..150 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            m.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        let attack = out[..2_000].iter().fold(0.0f32, |a, v| a.max(v.abs()));
        let later = out[4_000..].iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!(attack > 0.2, "the attack is heard first: {attack}");
        assert!(later < attack * 0.5, "and never again: {later} against {attack}");
    }

    /// A warped zone that loops, its loop starting halfway: after the first pass it plays the
    /// second half only - it went back to the part's start and replayed the attack (#847).
    #[test]
    fn a_warped_looped_zone_loops_from_its_loop_start() {
        let mut m = MultiSampler::new();
        m.prepare(48_000.0, 512, 2);
        let tone: Arc<dyn SampleSource> = Arc::new(Buf((0..48_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()));
        m.set_param("zone_clear", 1.0);
        m.set_param("target_zone", 0.0);
        m.set_sample(Some(tone));
        for (id, v) in [("z_root", 60.0), ("z_warp", 1.0), ("z_beats", 1.0), ("z_loop", 1.0), ("z_ls_k", 5.0), ("z_ls_r", 24_000.0 - 20_480.0)] {
            m.set_param(id, v);
        }
        m.set_transport(&soundcraft_dsp::Transport { tempo: 120.0, ..Default::default() });
        m.note_on(0, 60, 100);
        // (the whole part in half a second: 2 frames a sample; 0.6 s held is one pass and a fifth)
        let mut lowest_after_wrap = f64::MAX;
        let mut wrapped = false;
        let mut last = 0.0;
        for _ in 0..56 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            m.process(&mut io, 512);
            let v = m.v.iter().find(|v| v.on).expect("the note plays on");
            if v.t < last {
                wrapped = true;
            }
            if wrapped {
                lowest_after_wrap = lowest_after_wrap.min(v.t);
            }
            last = v.t;
        }
        assert!(wrapped, "it went round");
        assert!(lowest_after_wrap >= 24_000.0, "from the loop's start on: {lowest_after_wrap}");
    }

    /// A 100-frame single-cycle loop on the sample's last frames plays a period of 100 frames
    /// (480 Hz at 48 kHz from its root): it ran 99 and played about 17 cents sharp (#914).
    #[test]
    fn a_loop_on_the_last_frame_keeps_its_length() {
        let mut m = MultiSampler::new();
        m.prepare(48_000.0, 512, 2);
        // 900 frames of silence, then one cycle of a sine 100 frames long
        let data: Vec<f32> = (0..1_000).map(|i| if i < 900 { 0.0 } else { ((i - 900) as f32 / 100.0 * std::f32::consts::TAU).sin() * 0.5 }).collect();
        let tone: Arc<dyn SampleSource> = Arc::new(Buf(data));
        m.set_param("zone_clear", 1.0);
        m.set_param("target_zone", 0.0);
        m.set_sample(Some(tone));
        for (id, v) in [("z_root", 60.0), ("z_loop", 1.0), ("z_start_k", 0.0), ("z_start_r", 900.0), ("z_end_k", 0.0), ("z_end_r", 1_000.0)] {
            m.set_param(id, v);
        }
        m.note_on(0, 60, 100);
        let mut out = vec![];
        for _ in 0..120 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            m.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        let ups = out[4_800..4_800 + 48_000].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((ups as i64 - 480).abs() <= 1, "{ups} cycles a second");
    }

    #[test]
    fn keys_and_velocities_outside_every_zone_are_silent() {
        let loud = |x: &[f32]| x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(loud(&play(&mut two_zones(), 40, 100)) < 1e-6, "below every zone");
        assert!(loud(&play(&mut two_zones(), 64, 120)) < 1e-6, "too hard for the soft-only zone");
        assert!(loud(&play(&mut two_zones(), 64, 80)) > 0.1, "soft enough");
    }
}
