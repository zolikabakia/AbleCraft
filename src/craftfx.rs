//! AbleCraft's devices running on craft-libs' effects (`craft-audio-dsp`, the upstream crate in
//! `vendor/craft-libs/crates/audio-dsp`). Each device keeps its own parameters - their ids, names,
//! ranges, defaults and the keys Sets save them under - and a mapping turns them into the craft
//! effect's settings whenever one changes. Where the craft effect's design differs from the one
//! the device had, the sound differs too (the person's decision, 2026-12-23); what changed is in
//! `docs/AUDIO-MATHS.md` and `docs/CRAFT-LIBS-REFACTOR.md`.

use crate::dsp_common::io_size;
use crate::fx::Params;
use craft_audio_dsp::AudioEffect;
use soundcraft_dsp::{Plugin, PluginInfo};

/// A device whose sound is a craft-libs effect: `info` is the device's own (what the screen,
/// Sets and assistants see), `effect` the craft effect's id, and `map` sets the craft effect from
/// the device's parameters. A device that needs a little more than one craft effect gets it from
/// the pieces below - a second effect after the first (`then`), AbleCraft's own high-pass in
/// front (`low_cut`), AbleCraft's own dry/wet Mix around them (`mix`) - each kept as small as
/// what craft-libs lacks (#992).
pub struct CraftFx {
    p: Params,
    effect: &'static str,
    fx: Option<Box<dyn AudioEffect>>,
    map: fn(&Params, &mut dyn AudioEffect),
    /// a parameter changed since the craft effect was last set
    dirty: bool,
    /// the sidechain key for the next block (`sidechain`), in buffers sized in `prepare`, and
    /// how many of its samples there are (0: none, the effect listens to its own input)
    key: [Vec<f32>; 2],
    key_n: usize,
    /// rendering offline (an export, freeze or bounce): kept here, as the engine says so before
    /// `prepare`, which makes the craft effect anew - it started live (#967)
    offline: bool,
    /// makes the craft effect (craft-libs' `create_effect`; a test hands in its own)
    make: fn(&str, f32, usize) -> Option<Box<dyn AudioEffect>>,
    then: Option<Then>,
    low_cut: Option<LowCut>,
    mix: Option<DryWet>,
}

/// A second craft effect after the first, working while `on` says so (Trim: Amplify, then Invert
/// while Phase Invert is on). Switched in or out it crossfades over 10 ms, so the switch doesn't
/// click (the old Trim's polarity glided with its gain; craft-libs' invert flips at once).
struct Then {
    effect: &'static str,
    map: fn(&Params, &mut dyn AudioEffect),
    on: fn(&Params) -> bool,
    fx: Option<Box<dyn AudioEffect>>,
    fade: Fade,
}

/// The crossfade that switches a stage of a device in and out without a click, over 10 ms.
/// Where it stands is `pos`, 0 (the sound without the stage) to `len` (with it), moved a sample at
/// a time toward the end asked for - so a switch back halfway turns the fade round where it is,
/// never restarting it from the far end (#998); `buf` has room for the sound before the stage during
/// a fade. The lengths are made in `prepare`.
#[derive(Default)]
struct Fade {
    pos: usize,
    len: usize,
    buf: [Vec<f32>; 2],
}

impl Fade {
    fn new(sample_rate: f32, room: usize, on: bool) -> Self {
        let len = ((sample_rate.max(1.0) * 0.01) as usize).max(1);
        Self { pos: if on { len } else { 0 }, len, buf: [vec![0.0; room], vec![0.0; room]] }
    }

    /// At the end `on` asks for, with no fade to it.
    fn snap(&mut self, on: bool) {
        self.pos = if on { self.len } else { 0 };
    }

    /// The stage `work` over frames `s..e`: while on, or crossfading in or out after a switch.
    fn run(&mut self, on: bool, io: &mut [Vec<f32>], nc: usize, s: usize, e: usize, mut work: impl FnMut(&mut [Vec<f32>], usize, usize)) {
        let to = if on { self.len } else { 0 };
        if self.pos == to {
            if on {
                work(io, s, e);
            }
            return;
        }
        let room = self.buf[0].len().max(1);
        let mut a = s;
        while a < e {
            let b = (a + room).min(e);
            for c in 0..nc {
                self.buf[c][..b - a].copy_from_slice(&io[c][a..b]);
            }
            work(io, a, b);
            for i in 0..b - a {
                if self.pos < to {
                    self.pos += 1;
                } else if self.pos > to {
                    self.pos -= 1;
                }
                let w = self.pos as f32 / self.len as f32;
                for c in 0..nc {
                    io[c][a + i] = self.buf[c][i] * (1.0 - w) + io[c][a + i] * w;
                }
            }
            a = b;
        }
    }
}

/// AbleCraft's own high-pass in front of the craft effect, while the toggle `toggle` is on
/// (Channel EQ's Low Cut: craft-libs' simple EQ has none).
struct LowCut {
    toggle: &'static str,
    hz: f32,
    f: [soundcraft_dsp::biquad::Biquad; 2],
    /// (switched in and out over a moment: it was between two samples, and switched on it began
    /// with what it had heard the last time - #1339)
    fade: Fade,
}

/// AbleCraft's own dry/wet Mix (the control `param`, 0..100 %) around the craft effects, the dry
/// sound delayed by their latency so the two meet in step (Pitch Shifter: craft-libs' voice
/// pitch has no Mix). The buffers are made in `prepare`. The wet share heard, `cur`, follows the
/// control a sample at a time, the whole way in about 20 ms (`step` a sample), so turning or
/// automating Mix glides instead of jumping at each block's start (#996); it is snapped to the
/// control in `prepare` and `reset`, as the craft effects' settings are (#968).
struct DryWet {
    param: &'static str,
    dry: [Vec<f32>; 2],
    line: [Vec<f32>; 2],
    pos: [usize; 2],
    cur: f32,
    step: f32,
}

impl DryWet {
    /// The wet share the control asks for (0..1).
    fn target(&self, p: &Params) -> f32 {
        (p.get(self.param).unwrap_or(100.0) / 100.0).clamp(0.0, 1.0)
    }
}

impl LowCut {
    /// Its high-pass at `hz`, for `sample_rate`, on both channels (fresh).
    fn design(&mut self, sample_rate: f32) {
        let f = soundcraft_dsp::biquad::Biquad::design(soundcraft_dsp::biquad::FilterType::HighPass, self.hz, std::f32::consts::FRAC_1_SQRT_2, 0.0, sample_rate);
        self.f = [f, f];
    }
}

impl CraftFx {
    pub fn new(info: &'static PluginInfo, effect: &'static str, map: fn(&Params, &mut dyn AudioEffect)) -> Self {
        Self { p: Params::new(info), effect, fx: None, map, dirty: true, key: [Vec::new(), Vec::new()], key_n: 0, offline: false, make: craft_audio_dsp::create_effect, then: None, low_cut: None, mix: None }
    }

    /// With a second craft effect `effect` after the first, set by `map`, working while `on`.
    pub fn then(mut self, effect: &'static str, map: fn(&Params, &mut dyn AudioEffect), on: fn(&Params) -> bool) -> Self {
        self.then = Some(Then { effect, map, on, fx: None, fade: Fade::default() });
        self
    }

    /// With AbleCraft's own high-pass at `hz` in front, while the toggle `toggle` is on.
    pub fn low_cut(mut self, toggle: &'static str, hz: f32) -> Self {
        // (designed in `prepare`, at the rate it plays at: nothing runs before it)
        self.low_cut = Some(LowCut { toggle, hz, f: Default::default(), fade: Fade::default() });
        self
    }

    /// With AbleCraft's own dry/wet Mix, the control `param` (0..100 %).
    pub fn mix(mut self, param: &'static str) -> Self {
        self.mix = Some(DryWet { param, dry: [Vec::new(), Vec::new()], line: [Vec::new(), Vec::new()], pos: [0, 0], cur: 1.0, step: 1.0 / 960.0 });
        self
    }

    /// The craft effects made so far: the main one, then the second (`then`).
    fn effects_mut(&mut self) -> impl Iterator<Item = &mut Box<dyn AudioEffect>> {
        self.fx.iter_mut().chain(self.then.iter_mut().filter_map(|t| t.fx.as_mut()))
    }

    /// Whether AbleCraft's own high-pass in front is switched on.
    fn cut_on(&self) -> bool {
        self.low_cut.as_ref().is_some_and(|lc| self.p.get(lc.toggle).unwrap_or(0.0) >= 0.5)
    }

    /// Every craft effect set from the device's parameters.
    fn apply(&mut self) {
        if let Some(fx) = self.fx.as_mut() {
            (self.map)(&self.p, fx.as_mut());
        }
        if let Some(t) = self.then.as_mut()
            && let Some(fx) = t.fx.as_mut() {
                (t.map)(&self.p, fx.as_mut());
            }
        self.dirty = false;
    }
}

/// The kinds `create` makes on craft-libs' effects, as the tests' copy: `create`'s match is the
/// list the program uses (`fx::create` asks it first), and `every_kind_is_made_on_craft_libs`
/// keeps the two in step.
#[cfg(test)]
pub const KINDS: &[&str] = &["phaser", "flanger", "expander_gate", "maximizer", "ring_mod", "signal_generator", "gain", "dither", "invert", "eq_1band", "trim", "pitch_shifter", "channel_eq"];

/// The device of `kind` on its craft-libs effect, if it is one of `KINDS`.
pub fn create(kind: &str) -> Option<CraftFx> {
    Some(match kind {
        "phaser" => phaser(),
        "flanger" => flanger(),
        "expander_gate" => gate(),
        "maximizer" => maximizer(),
        "ring_mod" => ring_mod(),
        "signal_generator" => signal_generator(),
        "gain" => gain(),
        "dither" => dither(),
        "invert" => invert(),
        "eq_1band" => eq_1band(),
        "trim" => trim(),
        "pitch_shifter" => pitch_shifter(),
        "channel_eq" => channel_eq(),
        _ => return None,
    })
}

/// The map of craft-libs' invert flipping every channel (its Channels set to All): Invert's,
/// and Trim's second effect.
fn invert_all(_: &Params, fx: &mut dyn AudioEffect) {
    fx.set_param("channels", 0.0); // All
}

/// The map of a device whose controls the craft effect takes as they are: each of the device's
/// parameters set under its own id, in the device's order.
fn same_ids(p: &Params, fx: &mut dyn AudioEffect) {
    for pi in p.info.params {
        fx.set_param(pi.id, p.get(pi.id).unwrap_or(0.0));
    }
}

/// `fx` (keyed by `key`) over frames `s..e` of the first `nc` channels.
fn run(fx: &mut Box<dyn AudioEffect>, io: &mut [Vec<f32>], nc: usize, s: usize, e: usize, key: &[&[f32]; 2]) {
    // (planar slices over the block, no memory asked for)
    match nc {
        0 => {}
        1 => fx.process_keyed(&mut [&mut io[0][s..e]], key),
        _ => {
            let (l, r) = io.split_at_mut(1);
            fx.process_keyed(&mut [&mut l[0][s..e], &mut r[0][s..e]], key);
        }
    }
}

/// The second effect over frames `s..e`: while on, or crossfading in or out over its fade after
/// `on` changed (the sound without it kept in its buffer meanwhile).
fn run_then(t: &mut Then, on: bool, io: &mut [Vec<f32>], nc: usize, s: usize, e: usize) {
    let Then { fx: Some(fx), fade, .. } = t else { return };
    fade.run(on, io, nc, s, e, |io, a, b| run(fx, io, nc, a, b, &[&[], &[]]));
}

impl Plugin for CraftFx {
    fn info(&self) -> &'static PluginInfo {
        self.p.info
    }
    fn prepare(&mut self, sample_rate: f32, max_block: usize, _channels: usize) {
        // (made here, on the screen's side: the craft effect sizes all its buffers when made)
        self.fx = (self.make)(self.effect, sample_rate, 2);
        if let Some(t) = self.then.as_mut() {
            t.fx = (self.make)(t.effect, sample_rate, 2);
        }
        // (the device's settings from the first sample: set and snapped, not glided to from the
        // craft effect's own defaults - a Gain at -96 dB opened with ~20 ms at full level - #968)
        self.apply();
        let offline = self.offline;
        for fx in self.effects_mut() {
            fx.set_offline(offline);
            fx.reset();
        }
        let room = max_block.max(crate::engine::CHUNK);
        if self.fx.as_ref().is_some_and(|f| f.key_channels() > 0) {
            self.key = [vec![0.0; room], vec![0.0; room]];
        }
        self.key_n = 0;
        let cut = self.cut_on();
        if let Some(lc) = self.low_cut.as_mut() {
            lc.design(sample_rate);
            lc.fade = Fade::new(sample_rate, room, cut);
        }
        let lat = self.latency();
        let on = self.then.as_ref().is_some_and(|t| (t.on)(&self.p));
        if let Some(t) = self.then.as_mut() {
            t.fade = Fade::new(sample_rate, room, on);
        }
        if let Some(m) = self.mix.as_mut() {
            m.dry = [vec![0.0; room], vec![0.0; room]];
            m.line = [vec![0.0; lat], vec![0.0; lat]];
            m.pos = [0, 0];
            m.step = 1.0 / (sample_rate.max(1.0) * 0.02);
            m.cur = m.target(&self.p);
        }
    }
    fn sidechain(&mut self, key: &[Vec<f32>], frames: usize) {
        // (copied within the room `prepare` made: a longer block keys only its first part)
        let n = frames.min(self.key[0].len());
        for (c, d) in self.key.iter_mut().enumerate() {
            let Some(src) = key.get(c).or_else(|| key.first()) else {
                self.key_n = 0;
                return;
            };
            let m = n.min(src.len());
            d[..m].copy_from_slice(&src[..m]);
            d[m..n].fill(0.0);
        }
        self.key_n = n;
    }
    fn set_offline(&mut self, offline: bool) {
        self.offline = offline;
        for fx in self.effects_mut() {
            fx.set_offline(offline);
        }
    }
    fn reset(&mut self) {
        // (settings changed since are taken first, so the reset snaps to them - #968)
        if self.dirty {
            self.apply();
        }
        for fx in self.effects_mut() {
            fx.reset();
        }
        let cut = self.cut_on();
        if let Some(lc) = self.low_cut.as_mut() {
            lc.f.iter_mut().for_each(soundcraft_dsp::biquad::Biquad::reset);
            lc.fade.snap(cut);
        }
        let on = self.then.as_ref().is_some_and(|t| (t.on)(&self.p));
        if let Some(t) = self.then.as_mut() {
            t.fade.snap(on);
        }
        if let Some(m) = self.mix.as_mut() {
            m.line.iter_mut().for_each(|l| l.fill(0.0));
            m.cur = m.target(&self.p);
        }
    }
    fn set_param(&mut self, id: &str, value: f32) -> bool {
        let ok = self.p.set(id, value);
        self.dirty |= ok;
        ok
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.p.get(id)
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        if self.fx.is_none() {
            return;
        }
        if self.dirty {
            self.apply();
        }
        let (nc, n) = io_size(io, frames);
        let cut = self.cut_on();
        let Self { p, fx, then, low_cut, mix, key, key_n, .. } = self;
        let Some(fx) = fx.as_mut() else { return };
        // AbleCraft's own high-pass in front, while its toggle is on
        if let Some(LowCut { f, fade, .. }) = low_cut.as_mut() {
            fade.run(cut, io, nc, 0, n, |io, a, b| {
                for (c, f) in f.iter_mut().enumerate().take(nc) {
                    for v in io[c][a..b].iter_mut() {
                        *v = f.process_sample(*v);
                    }
                }
            });
            // (switched out: it begins afresh the next time)
            if fade.pos == 0 {
                f.iter_mut().for_each(soundcraft_dsp::biquad::Biquad::reset);
            }
        }
        let on = then.as_ref().is_some_and(|t| (t.on)(p));
        match mix.as_mut() {
            None => {
                // (the key handed over for this block, if it covers it: the effect listens to it)
                let keyed = std::mem::take(key_n) >= n && n > 0;
                let kn = if keyed { n } else { 0 };
                let key: [&[f32]; 2] = [&key[0][..kn], &key[1][..kn]];
                run(fx, io, nc, 0, n, &key);
                if let Some(t) = then.as_mut() {
                    run_then(t, on, io, nc, 0, n);
                }
            }
            Some(m) => {
                // the dry sound kept, the block processed, the two mixed with the dry one delayed
                // by the effects' latency (in pieces as long as the room `prepare` made)
                let target = m.target(p);
                let room = m.dry[0].len().max(1);
                let none: [&[f32]; 2] = [&[], &[]];
                let mut s = 0;
                while s < n {
                    let e = (s + room).min(n);
                    for c in 0..nc {
                        m.dry[c][..e - s].copy_from_slice(&io[c][s..e]);
                    }
                    run(fx, io, nc, s, e, &none);
                    if let Some(t) = then.as_mut() {
                        run_then(t, on, io, nc, s, e);
                    }
                    // (the same glide for every channel, from where the last piece left it)
                    let (from, step) = (m.cur, m.step);
                    let mut to = from + (target - from).clamp(-step * (e - s) as f32, step * (e - s) as f32);
                    for c in 0..nc {
                        let (line, pos) = (&mut m.line[c], &mut m.pos[c]);
                        let mut wet = from;
                        for i in 0..e - s {
                            wet += (target - wet).clamp(-step, step);
                            let x = m.dry[c][i];
                            let d = if line.is_empty() {
                                x
                            } else {
                                let y = line[*pos];
                                line[*pos] = x;
                                *pos = (*pos + 1) % line.len();
                                y
                            };
                            io[c][s + i] = io[c][s + i] * wet + d * (1.0 - wet);
                        }
                        to = wet;
                    }
                    m.cur = to;
                    s = e;
                }
            }
        }
    }
    fn latency(&self) -> usize {
        self.fx.as_ref().map_or(0, |f| f.latency()) + self.then.as_ref().and_then(|t| t.fx.as_ref()).map_or(0, |f| f.latency())
    }
    fn tail_samples(&self) -> usize {
        self.fx.as_ref().map_or(0, |f| f.tail_samples())
    }
    fn gain_reduction_db(&self) -> f32 {
        self.fx.as_ref().map_or(0.0, |f| f.gain_reduction_db())
    }
}

// ------------------------------------------------------------------ Phaser

/// The Phaser's stage counts, by its Stages choice ("2", "4", "6", "8", "12").
const PHASER_STAGES: [f32; 5] = [2.0, 4.0, 6.0, 8.0, 12.0];

/// The Phaser on craft-libs' phaser. Its Center is the middle of the sweep: craft-libs' sweeps
/// down from an upper frequency by up to six octaves times Depth, so the upper frequency is
/// Center times 2^(3 x Depth). Rate, Depth, Feedback and Mix go across as they are.
pub fn phaser() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::modulation::PHASER_INFO, "phaser", |p, fx| {
        let g = |id: &str| p.get(id).unwrap_or(0.0);
        let depth = g("depth") / 100.0;
        fx.set_param("rate", g("rate"));
        fx.set_param("depth", g("depth"));
        fx.set_param("stages", PHASER_STAGES[(g("stages").round() as usize).min(4)]);
        fx.set_param("feedback", g("feedback"));
        fx.set_param("upper_freq", (g("center") * 2f32.powf(3.0 * depth)).min(20_000.0));
        fx.set_param("mix", g("mix"));
    })
}

// ------------------------------------------------------------------ Flanger

/// The Flanger on craft-libs' flanger. The old one swept from (1 - Depth) x Delay up to Delay;
/// craft-libs' sweeps from an initial to a final delay, so those are Delay x (1 - Depth) (at least
/// 0.1 ms) and Delay. Rate, Feedback and Mix go across as they are; the sides 90 degrees apart,
/// a sine sweep.
pub fn flanger() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::modulation::FLANGER_INFO, "flanger", |p, fx| {
        let g = |id: &str| p.get(id).unwrap_or(0.0);
        let delay = g("delay");
        fx.set_param("final_delay", delay);
        fx.set_param("initial_delay", (delay * (1.0 - g("depth") / 100.0)).max(0.1));
        fx.set_param("rate", g("rate"));
        fx.set_param("feedback", g("feedback"));
        fx.set_param("mix", g("mix"));
    })
}

// ------------------------------------------------------------------ Expander / Gate

/// The Expander / Gate on craft-libs' gate: the same six controls (Threshold, Ratio, Range,
/// Attack, Hold, Release) under the same ids; a sidechain key, when the device has one, drives it.
pub fn gate() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::dynamics::GATE_INFO, "gate", same_ids)
}

// ------------------------------------------------------------------ Maximizer

/// The Maximizer on craft-libs' maximizer: the same three controls (Threshold, Ceiling, Release)
/// under the same ids; its look-ahead is the latency Delay Compensation sees.
pub fn maximizer() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::dynamics::MAX_INFO, "maximizer", same_ids)
}

// ------------------------------------------------------------------ Ring Mod

/// The Ring Mod (kept for older Sets) on craft-libs' ring modulator: the same seven controls
/// under the same ids (Effect, Frequency, Resonance, Mod Source, Mod Rate, Mod Depth, Mix).
pub fn ring_mod() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::modulation::RING_INFO, "ring_mod", same_ids)
}

// ------------------------------------------------------------------ Signal Generator

/// The Signal Generator (kept for older Sets) on craft-libs' signal generator: the same three
/// controls under the same ids and choices (Waveform: Sine, Square, Saw, Triangle, White Noise,
/// Pink Noise; Frequency; Level).
pub fn signal_generator() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::utility::GEN_INFO, "signal_generator", same_ids)
}

// ------------------------------------------------------------------ Gain

/// The Gain device (kept for older Sets) on craft-libs' amplify: the same control and range
/// (Gain, -96 to +24 dB; the bottom is silence).
pub fn gain() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::utility::GAIN_INFO, "amplify", same_ids)
}

/// The Dither on craft-libs' dither: the same controls (Bit Depth 16/20/24, Noise Shaping).
pub fn dither() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::utility::DITHER_INFO, "dither", same_ids)
}

/// The Invert (no controls) on craft-libs' invert, flipping all channels.
pub fn invert() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::utility::INVERT_INFO, "invert", invert_all)
}

/// The EQ 1-Band on band 1 of craft-libs' parametric EQ (the other seven bands off). The same
/// controls and ranges; its type list is ordered Peak, Low Shelf, High Shelf, High Pass, Low
/// Pass, Notch, Band Pass, craft-libs' with Low Pass before High Pass.
pub fn eq_1band() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::eq::EQ1_INFO, "parametric_eq", |p, fx| {
        const TYPE: [f32; 7] = [0.0, 1.0, 2.0, 4.0, 3.0, 5.0, 6.0];
        let ty = p.get("type").unwrap_or(0.0).round().clamp(0.0, 6.0) as usize;
        fx.set_param("b1.on", 1.0);
        fx.set_param("b1.type", TYPE[ty]);
        fx.set_param("b1.freq", p.get("freq").unwrap_or(1000.0));
        fx.set_param("b1.gain", p.get("gain").unwrap_or(0.0));
        fx.set_param("b1.q", p.get("q").unwrap_or(1.0));
        for id in ["b2.on", "b3.on", "b4.on", "b5.on", "b6.on", "b7.on", "b8.on"] {
            fx.set_param(id, 0.0);
        }
        fx.set_param("output", p.get("output_gain").unwrap_or(0.0));
    })
}

// ------------------------------------------------------------------ Trim

/// The Trim on craft-libs' amplify, then its invert while Phase Invert is on: the same controls
/// and range (Trim -96 to +12 dB, the bottom silence, fits amplify's -96 to +24 dB).
pub fn trim() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::utility::TRIM_INFO, "amplify", |p, fx| {
        fx.set_param("gain", p.get("gain").unwrap_or(0.0));
    })
    .then("invert", invert_all, |p| p.get("invert").unwrap_or(0.0) >= 0.5)
}

// ------------------------------------------------------------------ Pitch Shifter

/// The Pitch Shifter on craft-libs' voice pitch with Keep Formants off (Semitones and Fine as they
/// are), and AbleCraft's own Mix around it, the dry sound delayed by the reported latency.
pub fn pitch_shifter() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::pitch::PITCH_INFO, "voice_pitch", |p, fx| {
        fx.set_param("semitones", p.get("semitones").unwrap_or(0.0));
        fx.set_param("cents", p.get("cents").unwrap_or(0.0));
        fx.set_param("formant_follow", 0.0);
    })
    .mix("mix")
}

// ------------------------------------------------------------------ Channel EQ

/// The Channel EQ on craft-libs' simple EQ: Low a shelf at 100 Hz, Mid a peak at Mid Freq whose
/// band widens as it is pushed harder (as before), High a shelf at 7 kHz, Output as it is; its
/// Low Cut, an 80 Hz high-pass craft-libs' EQ hasn't got, is AbleCraft's own, in front.
pub fn channel_eq() -> CraftFx {
    CraftFx::new(&crate::fx3::TONE_INFO, "simple_eq", |p, fx| {
        let g = |id: &str| p.get(id).unwrap_or(0.0);
        fx.set_param("low", g("low"));
        fx.set_param("low_freq", 100.0);
        fx.set_param("mid", g("mid"));
        fx.set_param("mid_freq", p.get("mid_freq").unwrap_or(1500.0));
        fx.set_param("mid_q", 0.7 + g("mid").abs() / 24.0);
        fx.set_param("high", g("high"));
        fx.set_param("high_freq", 7000.0);
        fx.set_param("output", g("output"));
    })
    .low_cut("low_cut", 80.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in craft effect that remembers whether it was told it renders offline.
    struct Probe(bool);
    static PROBE_OFFLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    impl AudioEffect for Probe {
        fn id(&self) -> &'static str {
            "probe"
        }
        fn params(&self) -> &'static [craft_audio_dsp::ParamSpec] {
            &[]
        }
        fn set_param(&mut self, _: &str, _: f32) -> bool {
            false
        }
        fn param(&self, _: &str) -> Option<f32> {
            None
        }
        fn reset(&mut self) {}
        fn process(&mut self, _: &mut [&mut [f32]]) {
            PROBE_OFFLINE.store(self.0, std::sync::atomic::Ordering::Relaxed);
        }
        fn set_offline(&mut self, offline: bool) {
            self.0 = offline;
        }
    }

    /// Each control a device hands to its craft effect as it is (same id) shows a range the
    /// effect takes whole: the Expander / Gate's Release went to 4 s and the gate cut it to 3 s
    /// without a sign (#969).
    #[test]
    fn controls_handed_on_as_they_are_fit_the_effects_ranges() {
        use soundcraft_dsp::plugins::{dynamics, modulation, utility};
        for (info, effect) in [(&dynamics::GATE_INFO, "gate"), (&dynamics::MAX_INFO, "maximizer"), (&modulation::RING_INFO, "ring_mod"), (&utility::GEN_INFO, "signal_generator"), (&utility::GAIN_INFO, "amplify"), (&utility::DITHER_INFO, "dither")] {
            let craft = craft_audio_dsp::effect_info(effect).expect("the craft effect");
            for p in info.params.iter() {
                let Some(c) = craft.params.iter().find(|c| c.id == p.id) else { continue };
                assert!(c.min <= p.min + 1e-6 && p.max <= c.max + 1e-6, "{}'s {} shows {}..{}, {effect} takes {}..{}", info.name, p.id, p.min, p.max, c.min, c.max);
            }
        }
    }

    /// The Trim on craft-libs: -6 dB is half the level, and Phase Invert flips it; off again,
    /// it doesn't (#992).
    #[test]
    fn the_trim_sets_its_level_and_phase() {
        let mut fx = trim();
        fx.set_param("gain", -6.0206);
        fx.set_param("invert", 1.0);
        fx.prepare(48_000.0, 512, 2);
        let mut io = vec![vec![0.5f32; 512]; 2];
        fx.process(&mut io, 512);
        assert!((io[0][300] + 0.25).abs() < 1e-3 && (io[1][300] + 0.25).abs() < 1e-3, "half, flipped: {}", io[0][300]);
        fx.set_param("invert", 0.0);
        let mut io = vec![vec![0.5f32; 512]; 2];
        fx.process(&mut io, 512);
        assert!((io[0][500] - 0.25).abs() < 1e-3, "not flipped: {}", io[0][500]);
        // (and the switch fades, no step: from -0.25 to 0.25 over 10 ms)
        let step = crate::dsp_common::test_util::largest(io[0].windows(2).map(|w| w[1] - w[0]));
        assert!(step < 0.01, "no click when Phase Invert is switched: {step}");
    }

    /// Phase Invert switched back halfway through its 10 ms fade turns the fade round where it
    /// is: the next sample moves by one fade step, not from half-inverted to fully inverted
    /// (the fade restarted from the far end - #998).
    #[test]
    fn trims_invert_switched_back_mid_fade_turns_round_smoothly() {
        fn run(fx: &mut CraftFx, n: usize) -> Vec<f32> {
            let mut io = vec![vec![1.0f32; n]; 2];
            fx.process(&mut io, n);
            io[0].clone()
        }
        let mut fx = trim();
        fx.prepare(48_000.0, 512, 2);
        let fade_len = 480.0f32;
        run(&mut fx, 64);
        fx.set_param("invert", 1.0);
        let half = run(&mut fx, 240);
        let before = *half.last().unwrap();
        assert!(before.abs() < 0.05, "halfway: about silent, {before}");
        fx.set_param("invert", 0.0);
        let after = run(&mut fx, 1)[0];
        assert!((after - before).abs() <= 2.0 / fade_len + 1e-4, "switched back halfway: from {before} to {after} (one fade step is {})", 2.0 / fade_len);
    }

    /// The Pitch Shifter's Mix meets the dry sound with the shifted one in step: at Mix 0 the
    /// output is the input delayed by exactly the latency it reports (so Delay Compensation lines
    /// it up), and at no shift and Mix 50 the two add up to the input, not a comb (#992).
    #[test]
    fn the_pitch_shifters_mix_is_in_step_with_its_latency() {
        let x: Vec<f32> = (0..4096).map(|i| (i as f32 * 0.031).sin() * 0.5).collect();
        let render = |mix: f32| {
            let mut fx = pitch_shifter();
            fx.set_param("mix", mix);
            fx.prepare(48_000.0, 512, 2);
            let lat = fx.latency();
            let mut out = vec![];
            for b in x.chunks(512) {
                let mut io = vec![b.to_vec(), b.to_vec()];
                fx.process(&mut io, b.len());
                out.extend_from_slice(&io[0]);
            }
            (out, lat)
        };
        let (dry, lat) = render(0.0);
        assert!(lat > 0, "it reports its latency");
        assert!((lat..x.len()).all(|i| (dry[i] - x[i - lat]).abs() < 1e-6), "Mix 0: the input, {lat} samples late");
        let (half, _) = render(50.0);
        let late = &half[lat + 2048..];
        let rms = |v: &[f32]| (v.iter().map(|a| a * a).sum::<f32>() / v.len() as f32).sqrt();
        let want = rms(&x[2048..x.len() - lat]);
        assert!((rms(late) / want - 1.0).abs() < 0.15, "Mix 50 at no shift keeps the level: {} vs {want}", rms(late));
    }

    /// The Pitch Shifter's Mix glides: turned from 0 to 100 (and back) between blocks, with the
    /// dry and the shifted sound apart, the output never steps by more than the signal itself
    /// does - it jumped at each block's start (#996).
    #[test]
    fn the_pitch_shifters_mix_glides_instead_of_jumping() {
        let x: Vec<f32> = (0..48_000).map(|i| (i as f32 * std::f32::consts::TAU * 220.0 / 48_000.0).sin() * 0.5).collect();
        let mut fx = pitch_shifter();
        fx.set_param("semitones", 7.0);
        fx.set_param("mix", 0.0);
        fx.prepare(48_000.0, 512, 2);
        let mut out = vec![];
        // Mix 0 for 20 blocks, then 100, 0, 100, 0 every 10 blocks, then 100 to the end
        let at = |k: usize| match k {
            0..20 => 0.0,
            20..30 | 40..50 => 100.0,
            30..40 | 50..60 => 0.0,
            _ => 100.0,
        };
        for (k, b) in x.chunks(512).enumerate() {
            fx.set_param("mix", at(k));
            let mut io = vec![b.to_vec(), b.to_vec()];
            fx.process(&mut io, b.len());
            out.extend_from_slice(&io[0]);
        }
        let steps = |r: std::ops::Range<usize>| crate::dsp_common::test_util::largest(r.map(|i| out[i] - out[i - 1]));
        // the sound's own steps: dry alone, and shifted alone once the glide is long over
        let own = steps(10 * 512..20 * 512).max(steps(70 * 512..90 * 512));
        let gliding = steps(20 * 512..62 * 512);
        assert!(own > 0.0);
        assert!(gliding <= own + 0.002, "Mix turned: a step of {gliding} against the sound's own {own}");
    }

    /// The Channel EQ on craft-libs: a +12 dB Mid lifts a tone at Mid Freq by about 12 dB, and
    /// its own Low Cut, in front, takes a 30 Hz tone well down only while it is on (#992).
    #[test]
    fn the_channel_eq_boosts_its_mid_and_cuts_its_lows() {
        let level = |settings: &[(&str, f32)], hz: f32| {
            let mut fx = channel_eq();
            for (id, v) in settings {
                fx.set_param(id, *v);
            }
            fx.prepare(48_000.0, 512, 2);
            let mut last = vec![];
            for b in 0..40 {
                let x: Vec<f32> = (0..512).map(|i| (std::f32::consts::TAU * hz * (b * 512 + i) as f32 / 48_000.0).sin() * 0.1).collect();
                let mut io = vec![x.clone(), x];
                fx.process(&mut io, 512);
                last = io[0].clone();
            }
            crate::dsp_common::test_util::largest(last)
        };
        let flat = level(&[], 1500.0);
        let boosted = level(&[("mid", 12.0), ("mid_freq", 1500.0)], 1500.0);
        let db = 20.0 * (boosted / flat).log10();
        assert!((db - 12.0).abs() < 1.0, "the Mid lifts by {db} dB");
        let (open, cut) = (level(&[], 30.0), level(&[("low_cut", 1.0)], 30.0));
        assert!(cut < open * 0.3, "Low Cut takes 30 Hz down: {cut} vs {open}");
    }

    /// `KINDS` and `create` name the same devices, each its own: every kind in KINDS is made
    /// as its own device, and every device kind there is is made exactly when it is in KINDS (the
    /// list and the match are written side by side: one left out of either is caught here).
    #[test]
    fn every_kind_is_made_on_craft_libs() {
        for kind in KINDS {
            let fx = create(kind).unwrap_or_else(|| panic!("{kind} isn't made"));
            assert_eq!(fx.info().id, *kind, "{kind} makes its own device");
        }
        assert!(create("chorus").is_none(), "only those");
        // (and the other way round: every device kind there is is made here exactly when it is
        // in KINDS - an arm added to create but not to KINDS was never checked - #1017)
        // (every kind there is: the offered ones and those kept off the browser - seven of KINDS
        // are NOT_OFFERED, and all_devices leaves those out - #1029)
        let ids = crate::fx::all_devices().into_iter().map(|i| i.id).chain(crate::fx::NOT_OFFERED);
        for id in ids {
            assert_eq!(create(id).is_some(), KINDS.contains(&id), "{id}: made on craft-libs only when it is in KINDS");
        }
    }

    /// A Gain at -96 dB, set before `prepare` as a render does it, is silent from the first
    /// sample: the craft effect began at its own 0 dB and glided down (#968).
    #[test]
    fn a_render_starts_at_the_devices_settings() {
        let mut fx = gain();
        fx.set_param("gain", -96.0);
        fx.set_offline(true);
        fx.prepare(48_000.0, 512, 2);
        let mut io = vec![vec![0.5f32; 512]; 2];
        fx.process(&mut io, 512);
        let loudest = crate::dsp_common::test_util::largest(io.iter().flatten());
        assert!(loudest < 1e-6, "silent from the first sample: {loudest}");
    }

    /// Reset, a device's stages stand where its switches do, with no fade to them, and Low Cut
    /// switched on hears nothing of the last time it was on (#1325, #1339).
    #[test]
    fn a_switched_stage_begins_afresh() {
        let steady = |v: f32| vec![vec![v; 480]; 2];
        let mut t = trim();
        t.prepare(48_000.0, 512, 2);
        t.set_param("invert", 1.0);
        t.reset();
        let mut io = steady(0.5);
        t.process(&mut io, 480);
        assert_eq!((io[0][0], io[1][0]), (-0.5, -0.5), "inverted from the first sample");
        let mut eq = channel_eq();
        eq.prepare(48_000.0, 512, 2);
        // (on for ten milliseconds of sound, off until the sound is over, then on in silence)
        for (on, level, blocks) in [(1.0, 0.5, 1), (0.0, 0.5, 4), (0.0, 0.0, 100), (1.0, 0.0, 10)] {
            eq.set_param("low_cut", on);
            for k in 0..blocks {
                let mut io = steady(level);
                eq.process(&mut io, 480);
                let loud = crate::dsp_common::test_util::largest(io.iter().flatten());
                assert!(level > 0.0 || blocks == 100 || loud < 1e-6, "block {k} of the silence: {loud} of the sound before");
            }
        }
    }

    /// Told it renders offline before `prepare` (as the engine does for an export, freeze or
    /// bounce), the craft effect `prepare` makes renders offline: it was made anew, live (#967).
    #[test]
    fn offline_reaches_the_effect_prepare_makes() {
        let mut fx = gain();
        fx.make = |_, _, _| Some(Box::new(Probe(false)));
        fx.set_offline(true);
        fx.prepare(48_000.0, 512, 2);
        let mut io = vec![vec![0.0f32; 64]; 2];
        fx.process(&mut io, 64);
        assert!(PROBE_OFFLINE.load(std::sync::atomic::Ordering::Relaxed), "the new effect renders offline");
    }

    /// A device on craft-libs listens to its sidechain key: a quiet input stays shut behind the
    /// Gate on its own, and comes through while a loud key opens it.
    #[test]
    fn a_key_drives_a_craft_device() {
        let level = |keyed: bool| {
            let mut g = gate();
            g.prepare(48_000.0, 512, 2);
            g.set_param("threshold", -20.0);
            let mut out = 0.0f32;
            for b in 0..40 {
                let tone: Vec<f32> = (0..512).map(|i| ((b * 512 + i) as f32 * 0.05).sin() * 0.03).collect();
                if keyed {
                    g.sidechain(&[vec![0.9; 512], vec![0.9; 512]], 512);
                }
                let mut io = vec![tone.clone(), tone];
                g.process(&mut io, 512);
                if b >= 30 {
                    out = out.max(io[0].iter().fold(0.0f32, |m, v| m.max(v.abs())));
                }
            }
            out
        };
        let (alone, keyed) = (level(false), level(true));
        assert!(keyed > 0.02, "the key opens the gate: {keyed}");
        assert!(alone < keyed * 0.5, "shut on its own: {alone} vs {keyed}");
    }
}
