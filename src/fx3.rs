//! A third batch of AbleCraft's own audio effects, filling the gaps found when the person's
//! workstation was surveyed: a time-align delay, a speaker cabinet, a channel tone EQ, a
//! three-line filter delay, a granular delay, a bus compressor, three-band dynamics and a
//! tempo-synced stutter. Names, controls and sound processing are AbleCraft's own (filters from
//! the borrowed SoundCraft biquad, ring buffers, envelope followers).

use crate::fx::{Bars, Params, SYNC_NAMES, choice, lin, log, toggle};
use crate::dsp_common::{coef, fallen, gain_or_off, to_db};
use crate::dsp_common::io_size;
use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, Transport, Unit, db_to_gain};

const LP: FilterType = FilterType::LowPass;
const HP: FilterType = FilterType::HighPass;
const BP: FilterType = FilterType::BandPass;
const PK: FilterType = FilterType::Peak;
const HS: FilterType = FilterType::HighShelf;

fn bq(kind: FilterType, f: f32, q: f32, g: f32, sr: f32) -> Biquad {
    Biquad::design(kind, f.clamp(10.0, sr * 0.45), q, g, sr)
}

/// Equal-power pan, -1 (left) .. 1 (right).
fn pan_gains(p: f32) -> (f32, f32) {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2)
}

use crate::dsp_common::{Faded, Ring, Rng, ThreeBand, plugin_basics};

// ------------------------------------------------------------------ Time Align

static ALIGN_PARAMS: [ParamInfo; 3] = [
    lin("left", "Left Delay", 0.0, 100.0, 0.0, Unit::Ms),
    lin("right", "Right Delay", 0.0, 100.0, 0.0, Unit::Ms),
    toggle("link", "Link", true),
];
pub static ALIGN_INFO: PluginInfo = PluginInfo { id: "time_align", name: "Time Align", short_name: "Align", category: Category::Delay, params: &ALIGN_PARAMS, is_instrument: false, audiosuite: true };

/// Nudges each side later by up to 100 ms, to line up microphones or speakers.
pub struct TimeAlign {
    p: Params,
    sr: f32,
    r: [Ring; 2],
    at: [Faded<f32>; 2],
}
impl TimeAlign {
    pub fn new() -> Self {
        Self { p: Params::new(&ALIGN_INFO), sr: 48000.0, r: [Ring::new(5000), Ring::new(5000)], at: [Faded::new(), Faded::new()] }
    }
}
impl Plugin for TimeAlign {
    plugin_basics!(ALIGN_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        let len = (sr * 0.11) as usize + 8;
        self.r = [Ring::new(len), Ring::new(len)];
        self.at.iter_mut().for_each(Faded::clear);
    }
    fn reset(&mut self) {
        self.r.iter_mut().for_each(Ring::clear);
        self.at.iter_mut().for_each(Faded::clear);
    }
    /// The delayed sound still to come after the input goes quiet: the longer side's delay (the
    /// engine rested it after three silent blocks, before a delayed hit came out - #657).
    fn tail_samples(&self) -> usize {
        let l = self.p.g(0);
        let r = if self.p.g(2) >= 0.5 { l } else { self.p.g(1) };
        (l.max(r).max(0.0) * 0.001 * self.sr) as usize + 2
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let l = self.p.g(0);
        let r = if self.p.g(2) >= 0.5 { l } else { self.p.g(1) };
        for (c, ms) in [l, r].into_iter().enumerate().take(nc) {
            let d = ms * 0.001 * self.sr;
            for i in 0..n {
                let x = io[c][i];
                self.r[c].push(x);
                io[c][i] = self.at[c].at(d, self.sr).read(|d| if d < 0.5 { x } else { self.r[c].read(d + 1.0) });
            }
        }
    }
}

// ------------------------------------------------------------------ Speaker Cabinet

const CAB_SPEAKERS: &[&str] = &["1x12", "2x12", "4x12", "4x10", "4x10 Bass"];
const CAB_MICS: &[&str] = &["Near On-Axis", "Near Off-Axis", "Far"];
const CAB_MIC_TYPES: &[&str] = &["Dynamic", "Condenser"];
static CAB_PARAMS: [ParamInfo; 5] = [
    choice("speaker", "Speaker", CAB_SPEAKERS, 0),
    choice("mic", "Microphone", CAB_MICS, 0),
    choice("mic_type", "Mic Type", CAB_MIC_TYPES, 1),
    toggle("mono", "Mono Output", true),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static CAB_INFO: PluginInfo = PluginInfo { id: "speaker_cab", name: "Speaker Cabinet", short_name: "Cab", category: Category::Harmonic, params: &CAB_PARAMS, is_instrument: false, audiosuite: true };

/// (low cut, high cut, body peak, peak gain dB, peak Q) for each speaker box.
const CAB_SHAPES: [(f32, f32, f32, f32, f32); 5] = [
    (95.0, 5200.0, 1900.0, 4.0, 1.4),
    (80.0, 5600.0, 1600.0, 3.5, 1.2),
    (70.0, 4800.0, 1300.0, 4.5, 1.1),
    (75.0, 6200.0, 2300.0, 3.0, 1.3),
    (40.0, 3800.0, 700.0, 4.0, 0.9),
];

/// A guitar or bass speaker box heard through a microphone: band-limited, with a resonant
/// body, darker off-axis, roomier from afar.
pub struct SpeakerCab {
    p: Params,
    sr: f32,
    f: [[Biquad; 4]; 2],
    room: [Ring; 2],
    shape: (usize, usize, usize),
}
impl SpeakerCab {
    pub fn new() -> Self {
        let b = bq(LP, 1000.0, 0.7, 0.0, 48000.0);
        let set = [b, b, b, b];
        Self { p: Params::new(&CAB_INFO), sr: 48000.0, f: [set, set], room: [Ring::new(256), Ring::new(256)], shape: (usize::MAX, 0, 0) }
    }
    fn design(&mut self) {
        let key = (self.p.g(0) as usize, self.p.g(1) as usize, self.p.g(2) as usize);
        if key == self.shape {
            return;
        }
        self.shape = key;
        let (hp, mut lp, pf, pg, pq) = CAB_SHAPES[key.0.min(4)];
        let mut bright = 0.0;
        match key.1 {
            1 => lp *= 0.7,
            2 => {
                lp *= 0.8;
                bright -= 1.5;
            }
            _ => {}
        }
        if key.2 == 1 {
            bright += 2.5;
        }
        for ch in self.f.iter_mut() {
            ch[0].set(HP, hp, 0.8, 0.0, self.sr);
            ch[1].set(LP, lp.min(self.sr * 0.45), 0.9, 0.0, self.sr);
            ch[2].set(PK, pf, pq, pg, self.sr);
            ch[3].set(HS, 3000.0, 0.7, bright, self.sr);
        }
    }
}
impl Plugin for SpeakerCab {
    plugin_basics!(CAB_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        let len = (sr * 0.01) as usize + 8;
        self.room = [Ring::new(len), Ring::new(len)];
        self.shape = (usize::MAX, 0, 0);
    }
    fn reset(&mut self) {
        for ch in self.f.iter_mut() {
            ch.iter_mut().for_each(Biquad::reset);
        }
        self.room.iter_mut().for_each(Ring::clear);
    }
    /// The Far microphone's floor bounce, a moment after the sound: at 96 kHz, with a very quiet sound,
    /// the effect was rested before it came (a loud one's filters ring until then - #1418).
    fn tail_samples(&self) -> usize {
        if self.p.g(1) as usize == 2 { self.room[0].len() } else { 0 }
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        self.design();
        let (nc, n) = io_size(io, frames);
        let wet = self.p.g(4) / 100.0;
        let far = self.p.g(1) as usize == 2;
        let mono = self.p.g(3) >= 0.5 && nc == 2;
        let reflect = 0.0028 * self.sr;
        for i in 0..n {
            let mut outs = [0.0f32; 2];
            for c in 0..nc {
                let x = if mono { (io[0][i] + io[1][i]) * 0.5 } else { io[c][i] };
                let mut y = x;
                for b in self.f[c].iter_mut() {
                    y = b.process_sample(y);
                }
                if far {
                    // the far microphone also catches the floor bounce
                    self.room[c].push(y);
                    y = y * 0.8 + self.room[c].read(reflect) * 0.35;
                }
                outs[c] = io[c][i] * (1.0 - wet) + y * wet;
            }
            for c in 0..nc {
                io[c][i] = outs[c];
            }
        }
    }
}

// ------------------------------------------------------------------ Tone EQ (channel EQ)

static TONE_PARAMS: [ParamInfo; 6] = [
    toggle("low_cut", "Low Cut", false),
    lin("low", "Low", -15.0, 15.0, 0.0, Unit::Db),
    lin("mid", "Mid", -12.0, 12.0, 0.0, Unit::Db),
    log("mid_freq", "Mid Freq", 120.0, 7500.0, 1500.0, Unit::Hz),
    lin("high", "High", -15.0, 15.0, 0.0, Unit::Db),
    lin("output", "Output", -12.0, 12.0, 0.0, Unit::Db),
];
pub static TONE_INFO: PluginInfo = PluginInfo { id: "channel_eq", name: "Tone EQ", short_name: "ToneEQ", category: Category::Eq, params: &TONE_PARAMS, is_instrument: false, audiosuite: true };

// ------------------------------------------------------------------ Triple Filter Delay

const FD_STEPS: &[&str] = &["1", "2", "3", "4", "5", "6", "8", "16"];
const FD_STEP_N: [f32; 8] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 16.0];
/// Writes the filter delay's whole parameter list: nine controls for each of its three lines
/// (prefix, display name, default sixteenths, pan, volume), then the dry level.
macro_rules! fd_params {
    ($( ($p:literal, $name:literal, $step:expr, $pan:expr, $vol:expr) ),*) => {
        static FD_PARAMS: [ParamInfo; 28] = [
            $(
                toggle(concat!($p, "on"), concat!($name, " On"), true),
                log(concat!($p, "freq"), concat!($name, " Freq"), 50.0, 18000.0, 800.0, Unit::Hz),
                lin(concat!($p, "width"), concat!($name, " Width"), 0.5, 9.0, 4.0, Unit::None),
                toggle(concat!($p, "sync"), concat!($name, " Sync"), true),
                choice(concat!($p, "steps"), concat!($name, " Sixteenths"), FD_STEPS, $step),
                log(concat!($p, "time"), concat!($name, " Time"), 1.0, 5000.0, 250.0, Unit::Ms),
                lin(concat!($p, "fb"), concat!($name, " Feedback"), 0.0, 100.0, 30.0, Unit::Percent),
                lin(concat!($p, "pan"), concat!($name, " Pan"), -50.0, 50.0, $pan, Unit::None),
                lin(concat!($p, "vol"), concat!($name, " Volume"), -36.0, 12.0, $vol, Unit::Db),
            )*
            lin("dry", "Dry", -36.0, 12.0, 0.0, Unit::Db),
        ];
    };
}
fd_params!(("l_", "L", 2, -50.0, 0.0), ("m_", "L+R", 0, 0.0, -4.0), ("r_", "R", 4, 50.0, 0.0));
pub static FD_INFO: PluginInfo = PluginInfo { id: "filter_delay", name: "Triple Filter Delay", short_name: "FltDly", category: Category::Delay, params: &FD_PARAMS, is_instrument: false, audiosuite: false };

/// Three delays fed from the left input, both inputs and the right input; each filters what
/// it repeats, has its own time, feedback, pan and level.
pub struct FilterDelay {
    p: Params,
    sr: f32,
    tempo: f64,
    lines: [(Ring, Biquad, Faded<f32>); 3],
}
impl FilterDelay {
    pub fn new() -> Self {
        let mk = || (Ring::new(16), bq(BP, 800.0, 1.0, 0.0, 48000.0), Faded::new());
        Self { p: Params::new(&FD_INFO), sr: 48000.0, tempo: 120.0, lines: [mk(), mk(), mk()] }
    }
}
impl Plugin for FilterDelay {
    plugin_basics!(FD_INFO);
    /// Its longest time: no repeat is lost to the engine resting it between repeats (#203).
    fn tail_samples(&self) -> usize {
        self.lines[0].0.len()
    }
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        // (16 sixteenths at the slowest tempo, 20 BPM, are 12 s)
        let len = (sr * 12.2) as usize;
        for l in self.lines.iter_mut() {
            l.0 = Ring::new(len);
            l.2.clear();
        }
    }
    fn reset(&mut self) {
        for l in self.lines.iter_mut() {
            l.0.clear();
            l.1.reset();
            l.2.clear();
        }
    }
    fn set_transport(&mut self, t: &Transport) {
        self.tempo = t.tempo.max(1.0);
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        if nc == 0 {
            return;
        }
        let dry = gain_or_off(self.p.g(27), -36.0);
        let mut set = [(false, 0.0f32, 0.0f32, 0.0f32, 0.0f32); 3];
        for (k, l) in self.lines.iter_mut().enumerate() {
            let b = k * 9;
            let on = self.p.g(b) >= 0.5;
            let q = (9.5 - self.p.g(b + 2)).max(0.3) * 0.35;
            l.1.set(BP, self.p.g(b + 1).min(self.sr * 0.45), q, 0.0, self.sr);
            let secs = if self.p.g(b + 3) >= 0.5 { FD_STEP_N[self.p.g(b + 4) as usize % 8] as f64 * 0.25 * 60.0 / self.tempo } else { self.p.g(b + 5) as f64 * 0.001 };
            let d = (secs as f32 * self.sr).clamp(1.0, self.sr * 12.0);
            set[k] = (on, d, self.p.g(b + 6) / 100.0 * 0.95, self.p.g(b + 7) / 50.0, gain_or_off(self.p.g(b + 8), -36.0));
        }
        for i in 0..n {
            let l_in = io[0][i];
            let r_in = if nc > 1 { io[1][i] } else { l_in };
            let ins = [l_in, (l_in + r_in) * 0.5, r_in];
            let (mut ol, mut or) = (l_in * dry, r_in * dry);
            for (k, l) in self.lines.iter_mut().enumerate() {
                let (on, d, fb, pan, vol) = set[k];
                let delayed = l.2.at(d, self.sr).read(|d| l.0.read(d));
                let x = if on { ins[k] } else { 0.0 };
                let y = l.1.process_sample(x + delayed * fb);
                l.0.push(y);
                let (gl, gr) = pan_gains(pan);
                ol += delayed * gl * vol;
                or += delayed * gr * vol;
            }
            io[0][i] = ol;
            if nc > 1 {
                io[1][i] = or;
            }
        }
    }
}

// ------------------------------------------------------------------ Granular Delay

static GD_PARAMS: [ParamInfo; 9] = [
    toggle("sync", "Sync", false),
    choice("sync_rate", "Sync Rate", SYNC_NAMES, 2),
    log("time", "Delay Time", 1.0, 1000.0, 100.0, Unit::Ms),
    lin("spray", "Spray", 0.0, 500.0, 0.0, Unit::Ms),
    log("frequency", "Frequency", 1.0, 150.0, 60.0, Unit::Hz),
    lin("pitch", "Pitch", -36.0, 12.0, 0.0, Unit::Semitones),
    lin("random", "Random Pitch", 0.0, 100.0, 0.0, Unit::Percent),
    lin("feedback", "Feedback", 0.0, 95.0, 0.0, Unit::Percent),
    lin("mix", "Dry/Wet", 0.0, 100.0, 50.0, Unit::Percent),
];
pub static GD_INFO: PluginInfo = PluginInfo { id: "grain_delay", name: "Granular Delay", short_name: "GrnDly", category: Category::Delay, params: &GD_PARAMS, is_instrument: false, audiosuite: false };

#[derive(Clone, Copy, Default)]
struct Grain {
    on: bool,
    /// how far back it starts reading, in samples
    back: f32,
    rate: f32,
    age: f32,
    len: f32,
}

/// Cuts the delayed sound into short overlapping grains that can be re-pitched and scattered.
pub struct GrainDelay {
    p: Params,
    sr: f32,
    tempo: f64,
    bars: Bars,
    r: [Ring; 2],
    grains: [Grain; 6],
    next: f32,
    rng: Rng,
}
impl GrainDelay {
    pub fn new() -> Self {
        Self { p: Params::new(&GD_INFO), sr: 48000.0, bars: Bars::default(), tempo: 120.0, r: [Ring::new(16), Ring::new(16)], grains: [Grain::default(); 6], next: 0.0, rng: Rng(0x2545_F491) }
    }
}
/// How long the Grain Delay's line is, in seconds, and the longest synced time read from it: the most
/// Spray and a few samples less (one that still fitted was halved - #1885).
const GD_LINE: f64 = 26.0;
const GD_LONGEST: f64 = GD_LINE - 0.505;

impl Plugin for GrainDelay {
    plugin_basics!(GD_INFO);
    /// Its longest time and spray: no repeat is lost to the engine resting it (#203).
    fn tail_samples(&self) -> usize {
        self.r[0].len()
    }
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        // (the longest synced time - 8 beats at 20 BPM, 24 s - and the spray behind it)
        let len = (sr as f64 * GD_LINE) as usize;
        self.r = [Ring::new(len), Ring::new(len)];
    }
    fn reset(&mut self) {
        self.r.iter_mut().for_each(Ring::clear);
        self.grains = [Grain::default(); 6];
        self.next = 0.0;
    }
    fn set_transport(&mut self, t: &Transport) {
        self.tempo = t.tempo.max(1.0);
        self.bars = Bars::at(t);
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        if nc == 0 {
            return;
        }
        let spray = self.p.g(3) * 0.001 * self.sr;
        let every = self.sr / self.p.g(4).max(0.5);
        let glen = every * 2.0;
        // (turned up, the next grain comes as soon as the new Frequency says: until the slow one's turn
        // came, for up to a second, only the old long grains sounded - #1788)
        self.next = self.next.min(every);
        let (pitch, rnd) = (self.p.g(5), self.p.g(6) / 100.0);
        let secs = if self.p.g(0) >= 0.5 {
            // (the most a grain reads beside its time: a slow one falls behind as it plays, a fast one
            // starts further back. A time that leaves no room for it is halved, not begun early - #1896)
            let turned = |by: f32| 2f32.powf((pitch + by * rnd * 12.0) / 12.0) - 1.0;
            let beside = spray + turned(1.0).max(-turned(-1.0)).max(0.0) * glen + 8.0;
            let longest = (self.r[0].len() as f64 - beside as f64) / self.sr as f64;
            crate::fx::fits(self.bars.sync(self.p.g(1)).0 * 60.0 / self.tempo, longest.clamp(1.0, GD_LONGEST))
        } else {
            self.p.g(2) as f64 * 0.001
        };
        let base = (secs as f32 * self.sr).max(1.0);
        let fb = self.p.g(7) / 100.0;
        let wet = self.p.g(8) / 100.0;
        for i in 0..n {
            self.next -= 1.0;
            if self.next <= 0.0 {
                self.next += every;
                if let Some(g) = self.grains.iter_mut().find(|g| !g.on) {
                    let st = pitch + (self.rng.next() * 2.0 - 1.0) * rnd * 12.0;
                    let rate = 2f32.powf(st / 12.0);
                    // a grain that plays faster than real time must start further back
                    let extra = if rate > 1.0 { (rate - 1.0) * glen } else { 0.0 };
                    // (never further back than the line holds: a fast grain starts that far back,
                    // and its read stays inside the line as it catches up)
                    let room = self.r[0].len() as f32 - 4.0;
                    // (and a slow grain - pitched down - falls further behind as it plays, by
                    // (1 - rate) x its length: it starts that much nearer, so its end stays in
                    // the line too, rather than its read being held at the line's end and its
                    // pitch jumping back up mid-grain - #745)
                    let drift = (1.0 - rate).max(0.0) * glen;
                    let most = (room - drift).max(2.0);
                    *g = Grain { on: true, back: (base + self.rng.next() * spray + extra + 2.0).min(most), rate, age: 0.0, len: glen };
                }
            }
            let mut wetv = [0.0f32; 2];
            for g in self.grains.iter_mut().filter(|g| g.on) {
                let ph = g.age / g.len;
                let win = 0.5 - 0.5 * (ph * std::f32::consts::TAU).cos();
                // reading position moves at `rate` while the buffer moves at 1
                let d = g.back - g.age * (g.rate - 1.0);
                for c in 0..nc {
                    wetv[c] += self.r[c].read(d) * win;
                }
                g.age += 1.0;
                if g.age >= g.len {
                    g.on = false;
                }
            }
            for c in 0..nc {
                let x = io[c][i];
                let w = wetv[c] * 0.8;
                self.r[c].push(x + (w * fb).clamp(-2.0, 2.0));
                io[c][i] = x * (1.0 - wet) + w * wet;
            }
        }
    }
}

// ------------------------------------------------------------------ Bus Compressor

const BC_RATIOS: &[&str] = &["2", "4", "10"];
const BC_RATIO_V: [f32; 3] = [2.0, 4.0, 10.0];
const BC_ATTACKS: &[&str] = &["0.01", "0.1", "0.3", "1", "3", "10", "30"];
const BC_ATTACK_MS: [f32; 7] = [0.01, 0.1, 0.3, 1.0, 3.0, 10.0, 30.0];
const BC_RELEASES: &[&str] = &["0.1", "0.2", "0.4", "0.6", "0.8", "1.2", "Auto"];
const BC_RELEASE_S: [f32; 6] = [0.1, 0.2, 0.4, 0.6, 0.8, 1.2];
/// Auto's slower release.
const BC_AUTO_SLOW_MS: f32 = 1200.0;
static BC_PARAMS: [ParamInfo; 7] = [
    lin("threshold", "Threshold", -40.0, 0.0, 0.0, Unit::Db),
    choice("ratio", "Ratio", BC_RATIOS, 0),
    choice("attack", "Attack (ms)", BC_ATTACKS, 3),
    choice("release", "Release (s)", BC_RELEASES, 6),
    lin("makeup", "Makeup", 0.0, 20.0, 0.0, Unit::Db),
    toggle("soft_clip", "Soft Clip", false),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static BC_INFO: PluginInfo = PluginInfo { id: "bus_comp", name: "Bus Compressor", short_name: "BusComp", category: Category::Dynamics, params: &BC_PARAMS, is_instrument: false, audiosuite: true };

/// A gentle mix-bus compressor: stepped ratios and times, a self-adjusting release, an
/// optional soft clipper and parallel mixing.
pub struct BusComp {
    p: Params,
    sr: f32,
    gr_fast: f32,
    gr_slow: f32,
    /// the last gain reduction in dB, for the meter
    pub reduction: f32,
}
impl BusComp {
    pub fn new() -> Self {
        Self { p: Params::new(&BC_INFO), sr: 48000.0, gr_fast: 0.0, gr_slow: 0.0, reduction: 0.0 }
    }
}
/// Gain reduction in dB for a level, with a 6 dB soft knee.
fn reduction_db(level_db: f32, thr: f32, ratio: f32) -> f32 {
    let knee = 6.0;
    let over = level_db - thr;
    if over <= -knee * 0.5 {
        0.0
    } else if over >= knee * 0.5 {
        over * (1.0 - 1.0 / ratio)
    } else {
        let x = over + knee * 0.5;
        (1.0 - 1.0 / ratio) * x * x / (2.0 * knee)
    }
}
impl Plugin for BusComp {
    plugin_basics!(BC_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.gr_fast = 0.0;
        self.gr_slow = 0.0;
    }
    /// Its release: rested before that was over, it held down what came after a pause (#1604).
    fn tail_samples(&self) -> usize {
        fallen(BC_RELEASE_S.get(self.p.g(3) as usize).map_or(BC_AUTO_SLOW_MS, |s| s * 1000.0), self.sr)
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let thr = self.p.g(0);
        let ratio = BC_RATIO_V[self.p.g(1) as usize % 3];
        let att = coef(BC_ATTACK_MS[self.p.g(2) as usize % 7], self.sr);
        let rel_i = self.p.g(3) as usize;
        let auto = rel_i >= 6;
        let rel = coef(BC_RELEASE_S[rel_i.min(5)] * 1000.0, self.sr);
        let (rel_fast, rel_slow) = (coef(80.0, self.sr), coef(BC_AUTO_SLOW_MS, self.sr));
        // (the slow one fills in a fifth of a second: at the Attack it was as full as the quick one
        // after any peak, and held the level down for over a second after one drum hit - #1250)
        let att_slow = coef(200.0, self.sr).max(att);
        let makeup = db_to_gain(self.p.g(4));
        let clip = self.p.g(5) >= 0.5;
        let wet = self.p.g(6) / 100.0;
        let mut peak_gr = 0.0f32;
        for i in 0..n {
            let mut lvl = 0.0f32;
            for c in 0..nc {
                lvl = lvl.max(io[c][i].abs());
            }
            let target = reduction_db(to_db(lvl), thr, ratio);
            let gr = if auto {
                // a quick and a slow follower: short peaks recover fast, sustained ones slowly
                let up = |g: &mut f32, a: f32, r: f32| *g = if target > *g { a * *g + (1.0 - a) * target } else { r * *g + (1.0 - r) * target };
                up(&mut self.gr_fast, att, rel_fast);
                up(&mut self.gr_slow, att_slow, rel_slow);
                self.gr_fast.max(self.gr_slow * 0.7)
            } else {
                self.gr_fast = if target > self.gr_fast { att * self.gr_fast + (1.0 - att) * target } else { rel * self.gr_fast + (1.0 - rel) * target };
                self.gr_fast
            };
            peak_gr = peak_gr.max(gr);
            let g = db_to_gain(-gr) * makeup;
            for c in 0..nc {
                let x = io[c][i];
                let mut y = x * g;
                if clip {
                    y = y.clamp(-3.0, 3.0);
                    y = y / (1.0 + (y * y) * 0.08).sqrt() * 1.04;
                }
                io[c][i] = x * (1.0 - wet) + y * wet;
            }
        }
        self.reduction = peak_gr;
    }
}

// ------------------------------------------------------------------ Three-Band Dynamics

static MB_PARAMS: [ParamInfo; 13] = [
    log("x_low", "Low Crossover", 50.0, 1000.0, 120.0, Unit::Hz),
    log("x_high", "High Crossover", 1000.0, 15000.0, 2500.0, Unit::Hz),
    lin("low_thr", "Low Threshold", -60.0, 0.0, -20.0, Unit::Db),
    lin("low_ratio", "Low Ratio", 1.0, 20.0, 2.0, Unit::Ratio),
    lin("low_gain", "Low Gain", -24.0, 24.0, 0.0, Unit::Db),
    lin("mid_thr", "Mid Threshold", -60.0, 0.0, -20.0, Unit::Db),
    lin("mid_ratio", "Mid Ratio", 1.0, 20.0, 2.0, Unit::Ratio),
    lin("mid_gain", "Mid Gain", -24.0, 24.0, 0.0, Unit::Db),
    lin("high_thr", "High Threshold", -60.0, 0.0, -20.0, Unit::Db),
    lin("high_ratio", "High Ratio", 1.0, 20.0, 2.0, Unit::Ratio),
    lin("high_gain", "High Gain", -24.0, 24.0, 0.0, Unit::Db),
    lin("amount", "Amount", 0.0, 100.0, 100.0, Unit::Percent),
    lin("output", "Output", -24.0, 24.0, 0.0, Unit::Db),
];
pub static MB_INFO: PluginInfo = PluginInfo { id: "multiband_dyn", name: "Three-Band Dynamics", short_name: "3BandDyn", category: Category::Dynamics, params: &MB_PARAMS, is_instrument: false, audiosuite: true };

/// How long each band takes to let go.
const MB_RELEASE_MS: f32 = 120.0;

/// Splits the sound into low, mid and high bands and compresses each on its own.
pub struct MultibandDyn {
    p: Params,
    sr: f32,
    bands: ThreeBand,
    env: [f32; 3],
}
impl MultibandDyn {
    pub fn new() -> Self {
        Self { p: Params::new(&MB_INFO), sr: 48000.0, bands: ThreeBand::new(), env: [0.0; 3] }
    }
}
impl Plugin for MultibandDyn {
    plugin_basics!(MB_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.bands.reset();
        self.env = [0.0; 3];
    }
    /// Its bands' release, as the Bus Compressor's (#1604).
    fn tail_samples(&self) -> usize {
        fallen(MB_RELEASE_MS, self.sr)
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let fl = self.p.g(0);
        let fh = self.p.g(1).max(fl * 1.5);
        self.bands.set(fl, fh, self.sr);
        let amt = self.p.g(11) / 100.0;
        let out = db_to_gain(self.p.g(12));
        let att = coef(5.0, self.sr);
        let rel = coef(MB_RELEASE_MS, self.sr);
        let band = |k: usize| (self.p.g(2 + k * 3), self.p.g(3 + k * 3), db_to_gain(self.p.g(4 + k * 3)));
        let bands = [band(0), band(1), band(2)];
        // (each frame split as it is played, not into a buffer made each block - #48)
        for i in 0..n {
            let mut split = [[0.0f32; 3]; 2];
            for c in 0..nc {
                split[c] = self.bands.split(c, io[c][i]);
            }
            let mut ys = [0.0f32; 2];
            for k in 0..3 {
                let lvl = (0..nc).map(|c| split[c][k].abs()).fold(0.0f32, f32::max);
                let (thr, ratio, gain) = bands[k];
                let target = reduction_db(to_db(lvl), thr, ratio.max(1.0)) * amt;
                let e = &mut self.env[k];
                *e = if target > *e { att * *e + (1.0 - att) * target } else { rel * *e + (1.0 - rel) * target };
                let g = db_to_gain(-*e) * gain;
                for c in 0..nc {
                    ys[c] += split[c][k] * g;
                }
            }
            for c in 0..nc {
                io[c][i] = ys[c] * out;
            }
        }
    }
}

// ------------------------------------------------------------------ Stutter Repeat

const BR_INTERVALS: &[&str] = &["1/32", "1/16", "1/8", "1/4", "1/2", "1 Bar", "2 Bars", "4 Bars"];
const BR_INTERVAL_B: [f64; 8] = [0.125, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0];
const BR_GRIDS: &[&str] = &["1/32", "1/16", "1/8", "1/4", "1/2", "1 Bar"];
const BR_GRID_B: [f64; 6] = [0.125, 0.25, 0.5, 1.0, 2.0, 4.0];
const BR_MODES: &[&str] = &["Mix", "Insert", "Gate"];
static BR_PARAMS: [ParamInfo; 12] = [
    choice("interval", "Interval", BR_INTERVALS, 5),
    lin("offset", "Offset", 0.0, 15.0, 0.0, Unit::None),
    choice("grid", "Grid", BR_GRIDS, 1),
    lin("chance", "Chance", 0.0, 100.0, 100.0, Unit::Percent),
    lin("gate", "Gate", 1.0, 16.0, 8.0, Unit::None),
    lin("pitch", "Pitch", -48.0, 0.0, 0.0, Unit::Semitones),
    lin("decay", "Decay", 0.0, 100.0, 0.0, Unit::Percent),
    choice("mode", "Mode", BR_MODES, 1),
    lin("volume", "Volume", -36.0, 0.0, 0.0, Unit::Db),
    toggle("filter", "Filter", false),
    log("freq", "Filter Freq", 50.0, 18000.0, 1000.0, Unit::Hz),
    lin("width", "Filter Width", 0.5, 9.0, 4.0, Unit::None),
];
pub static BR_INFO: PluginInfo = PluginInfo { id: "beat_repeat", name: "Stutter Repeat", short_name: "Stutter", category: Category::Delay, params: &BR_PARAMS, is_instrument: false, audiosuite: false };

/// On the beat, catches a short slice of the incoming sound and repeats it for a while, in
/// time with the song: every `interval` (shifted by `offset` sixteenths), with `chance`, it
/// records one `grid` long and plays it back for `gate` sixteenths. Its bars are the Set's (#1448).
pub struct StutterRepeat {
    p: Params,
    sr: f32,
    tempo: f64,
    quarters: f64,
    playing: bool,
    buf: [Vec<f32>; 2],
    /// samples recorded into the slice so far, and the slice length
    rec: usize,
    slice: usize,
    /// samples left in the current repeat window (0 = not repeating), and samples played
    left: usize,
    played: f64,
    cycle: i64,
    /// where the song should be when the next block begins
    next_q: f64,
    bars: Bars,
    /// The longest block, and whether the last one wasn't played (the engine rests an effect
    /// after silence) with the song running straight on.
    block: usize,
    played_on: bool,
    rested: bool,
    rng: Rng,
    filt: [Biquad; 2],
}
impl StutterRepeat {
    pub fn new() -> Self {
        let b = bq(BP, 1000.0, 1.0, 0.0, 48000.0);
        Self {
            p: Params::new(&BR_INFO),
            sr: 48000.0,
            tempo: 120.0,
            quarters: 0.0,
            playing: false,
            buf: [vec![], vec![]],
            rec: 0,
            slice: 0,
            left: 0,
            played: 0.0,
            cycle: i64::MIN,
            next_q: 0.0,
            bars: Bars::default(),
            block: 0,
            played_on: false,
            rested: false,
            rng: Rng(0x1234_5679),
            filt: [b, b],
        }
    }
    /// The Interval, and what to add to the song's position for its lines, Offset included.
    fn interval(&self) -> (f64, f64) {
        let (len, shift) = self.bars.step(BR_INTERVAL_B[self.p.g(0) as usize % 8]);
        (len, shift - self.p.g(1).round() as f64 * 0.25)
    }
    /// The slice's length and the repeats' in samples: Grid, and Gate sixteenths.
    fn lengths(&self) -> (usize, usize) {
        let samples = |beats: f64| (beats * 60.0 / self.tempo * self.sr as f64) as usize;
        let grid = self.bars.step(BR_GRID_B[self.p.g(2) as usize % 6]).0;
        // (a bar longer than it can catch: half of it, so the repeats stay on the beat - #1797)
        let most = self.buf[0].len().max(16);
        let grid = crate::fx::fits(grid * 60.0 / self.tempo, (most as f64 + 1.0) / self.sr as f64) * self.tempo / 60.0;
        (samples(grid).clamp(16, most), samples(self.p.g(4).round().max(1.0) as f64 * 0.25))
    }
    /// An Interval's line: with Chance, a slice is caught from here and repeated. (Lines no further
    /// apart than the slice is long would each throw away the one being caught, so nothing was ever
    /// repeated: they pass until its Gate of repeats is over - #1542.)
    fn line(&mut self) {
        let (slice, gate) = self.lengths();
        // (a few samples off count as over: a line and the last repeat's end fall together)
        if self.left > 16 && self.interval().0 * 60.0 / self.tempo * self.sr as f64 <= slice as f64 + 1.0 {
            return;
        }
        if self.rng.next() < self.p.g(3) / 100.0 {
            self.slice = slice;
            // (the slice as it is caught, then Gate of repeats: Gate counted the catching
            // too, so one no longer than Grid gave no repeat at all - #1364)
            self.left = gate + slice;
            self.rec = 0;
            self.played = 0.0;
        }
    }
    /// Back from a rest, with nothing heard since `next_q`: the last line passed meanwhile was one
    /// all the same, and what it began is as far on as it would be, its slice silent so far. (Taken
    /// for a jump of the song, a hit just after the bar line got no repeats - #1444.)
    fn catch_up(&mut self, per_sample: f64) {
        let (interval, shift) = self.interval();
        let q = self.quarters + shift;
        let cycle = (q / interval).floor();
        self.left = 0;
        if q >= 0.0 && cycle as i64 != self.cycle && cycle * interval >= self.next_q + shift - 1e-9 {
            self.line();
            let gone = ((q - cycle * interval) / per_sample) as usize;
            if self.left > gone {
                self.left -= gone;
                self.rec = gone.min(self.slice);
                for b in self.buf.iter_mut() {
                    b[..self.rec].fill(0.0);
                }
                self.played = (gone - self.rec) as f64 * 2f64.powf(self.p.g(5) as f64 / 12.0);
            } else {
                self.left = 0;
            }
            self.cycle = cycle as i64;
        }
    }
}
impl Plugin for StutterRepeat {
    plugin_basics!(BR_INFO);
    fn prepare(&mut self, sr: f32, m: usize, _c: usize) {
        self.sr = sr;
        self.block = m;
        // room for one 4/4 bar at the slowest tempo, 20 BPM (12 s), as the delays have (#516)
        let len = (sr * 12.2) as usize;
        self.buf = [vec![0.0; len], vec![0.0; len]];
    }
    fn reset(&mut self) {
        self.left = 0;
        self.rec = 0;
        self.cycle = i64::MIN;
        self.filt.iter_mut().for_each(Biquad::reset);
    }
    fn set_transport(&mut self, t: &Transport) {
        self.tempo = t.tempo.max(1.0);
        self.bars = Bars::at(t);
        // (resting, it isn't told how long the last block was: no longer than the longest)
        let on = t.quarters - self.quarters;
        let resting = !std::mem::take(&mut self.played_on);
        self.rested = resting && self.playing && t.playing && on >= 0.0 && on <= self.block as f64 * self.tempo / 60.0 / self.sr as f64 + 0.01 && (self.rested || (t.quarters - self.next_q).abs() <= 0.01 + on);
        if resting && !self.rested {
            // (it starts, or jumped: its lines count from here)
            self.cycle = i64::MIN;
            self.next_q = t.quarters;
        }
        self.quarters = t.quarters;
        if !t.playing {
            self.left = 0;
            self.cycle = i64::MIN;
        }
        self.playing = t.playing;
    }
    /// A slice being caught and its repeats can sound after the input goes quiet: one Grid's
    /// recording plus one Gate's repeats, at the tempo (the engine rested it after three silent
    /// blocks, cutting the repeats - #657).
    fn tail_samples(&self) -> usize {
        let (slice, gate) = self.lengths();
        slice + gate
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        if nc == 0 || self.buf[0].is_empty() {
            return;
        }
        let mode = self.p.g(7) as usize;
        if !self.playing {
            if mode == 2 {
                for ch in io.iter_mut().take(nc) {
                    ch[..n].iter_mut().for_each(|x| *x = 0.0);
                }
            }
            return;
        }
        self.played_on = true;
        let beats_per_sample = self.tempo / 60.0 / self.sr as f64;
        let (interval, shift) = self.interval();
        let rate = 2f64.powf(self.p.g(5) as f64 / 12.0);
        let decay = self.p.g(6) / 100.0;
        let vol = gain_or_off(self.p.g(8), -36.0);
        let filt = self.p.g(9) >= 0.5;
        if filt {
            let q = (9.5 - self.p.g(11)).max(0.3) * 0.35;
            for f in self.filt.iter_mut() {
                f.set(BP, self.p.g(10).min(self.sr * 0.45), q, 0.0, self.sr);
            }
        }
        // (the song jumped - its loop came round, a locator: as at a start, the next repeat waits
        // for its line. Any change of cycle set one off, at the loop's start - #1116)
        if std::mem::take(&mut self.rested) {
            self.catch_up(beats_per_sample);
        } else if (self.quarters - self.next_q).abs() > 0.01 {
            self.cycle = i64::MIN;
        }
        self.next_q = self.quarters + n as f64 * beats_per_sample;
        for i in 0..n {
            let q = self.quarters + shift + i as f64 * beats_per_sample;
            let cyc = (q / interval).floor() as i64;
            if q >= 0.0 && cyc != self.cycle {
                // (the first boundary counts when playback starts on it: from bar 1, the first
                // repeat came one Interval late; started between two, it waits for the next -
                // #659)
                let on_line = q.rem_euclid(interval) < beats_per_sample + 1e-9;
                if self.cycle != i64::MIN || on_line {
                    self.line();
                }
                self.cycle = cyc;
            }
            let mut rep = [0.0f32; 2];
            let mut repeating = false;
            let mut catching = false;
            if self.left > 0 {
                self.left -= 1;
                if self.rec < self.slice {
                    catching = true;
                    // the first pass is the live sound itself, kept for the repeats
                    for c in 0..nc {
                        self.buf[c][self.rec] = io[c][i];
                    }
                    self.rec += 1;
                } else {
                    repeating = true;
                    let pos = self.played % self.slice as f64;
                    let k = (self.played / self.slice as f64).floor() as f32;
                    let fade = (1.0 - decay).powf(k + 1.0);
                    // (read between a sample and the next - at the slice's end, its first: with Pitch
                    // down, each one played twice and more was harsh - #1698)
                    let (idx, part) = (pos as usize, pos.fract() as f32);
                    let next = if idx + 1 < self.slice { idx + 1 } else { 0 };
                    for c in 0..nc {
                        let (a, b) = (self.buf[c][idx], self.buf[c][next]);
                        let mut y = (a + (b - a) * part) * fade * vol;
                        if filt {
                            y = self.filt[c].process_sample(y);
                        }
                        rep[c] = y;
                    }
                    self.played += rate;
                }
            }
            for c in 0..nc {
                let x = io[c][i];
                io[c][i] = match mode {
                    0 => x + rep[c],
                    1 => if repeating { rep[c] } else { x },
                    // Gate: only the stutter - the slice live while it is caught, then its
                    // repeats (the caught pass was silent - #612)
                    _ => if catching { x } else { rep[c] },
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp_common::test_util::run_once;
    /// Frequency turned up is heard at once: the next grain waited for the slow one's turn, and there was a
    /// hole in the delayed sound (#1788).
    #[test]
    fn grains_come_at_once_when_frequency_rises() {
        let mut d = GrainDelay::new();
        d.prepare(48_000.0, 512, 2);
        for (k, v) in [("sync", 0.0), ("time", 50.0), ("frequency", 1.0), ("spray", 0.0), ("random", 0.0), ("feedback", 0.0), ("mix", 100.0)] {
            assert!(d.set_param(k, v), "{k}");
        }
        let x = crate::dsp_common::test_util::sine(220.0, 48_000.0, 512 * 400);
        let mut out = vec![];
        for (k, b) in x.chunks(512).enumerate() {
            if k == 190 {
                d.set_param("frequency", 110.0);
                d.set_param("pitch", 12.0);
            }
            let mut io = vec![b.to_vec(), b.to_vec()];
            d.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        // (the new grains are an octave up, so they can be told from the old ones)
        let up = |a: usize| crate::dsp_common::test_util::part_at(&out[a * 512..(a + 16) * 512], 440.0, 48_000.0);
        let (steady, soon) = (up(380), up(196));
        assert!(steady > 0.1 && soon > steady * 0.3, "{soon} against {steady}");
    }

    /// Long grains turned down or up in pitch need more of the Granular Delay's line: a time they leave no
    /// room for is halved, and so on the beat; it came more than a second early (#1896). One they leave
    /// room for is as long as it was.
    #[test]
    fn long_turned_grains_stay_on_the_beat() {
        let sr = 8_000.0;
        // two bars of 7/4: at 33 BPM 25.45 s, at 40 BPM 21 s
        // (and at 34.7 BPM 24.21 s, which fits beside a grain three octaves down, but not beside half a
        // second of Spray as well - #1915)
        for (tempo, pitch, random, spray, want) in [
            (33.0, -36.0, 0.0, 0.0, 12.73),
            (33.0, 12.0, 0.0, 0.0, 12.73),
            (33.0, 0.0, 50.0, 0.0, 12.73),
            (33.0, 0.0, 0.0, 0.0, 25.45),
            (40.0, -36.0, 0.0, 0.0, 21.0),
            (40.0, 12.0, 0.0, 0.0, 21.0),
            (34.7, -36.0, 0.0, 0.0, 24.21),
            (34.7, -36.0, 0.0, 500.0, 12.1),
        ] {
            let t = Transport { playing: true, tempo, numerator: 7, denominator: 4, ..Default::default() };
            let mut p = GrainDelay::new();
            p.prepare(sr, 800, 2);
            let two = crate::fx::SYNC_NAMES.iter().position(|n| *n == "2 Bars").unwrap() as f32;
            for (k, v) in [("sync", 1.0), ("sync_rate", two), ("feedback", 0.0), ("mix", 100.0), ("spray", spray), ("random", random), ("pitch", pitch), ("frequency", 1.0)] {
                assert!(p.set_param(k, v), "{k}");
            }
            // (a tone from the start: the first sound is the first grain that reaches it, within its second)
            let mut first = None;
            for b in 0..280usize {
                p.set_transport(&t);
                let mut io = vec![(0..800).map(|i| ((b * 800 + i) as f32 * 0.5).sin() * 0.8).collect::<Vec<f32>>(); 2];
                p.process(&mut io, 800);
                first = first.or(io[0].iter().position(|v| v.abs() > 0.02).map(|i| (b * 800 + i) as f32 / sr));
            }
            let first = first.unwrap_or(f32::NAN);
            assert!(first > want - 0.05 && first < want + 1.4 + spray * 0.001, "{tempo} BPM, pitch {pitch}, random {random}, Spray {spray}: {first} s, not {want}");
        }
    }

    /// In long bars at a slow tempo a synced time that doesn't fit is halved, so it stays on the beat: two
    /// bars of 7/4 at 30 BPM, 28 seconds, came after 24.5 (#1797). One that fits, if only just, is left
    /// as it is (#1885).
    #[test]
    fn long_bars_stay_on_the_beat() {
        let slow = Transport { playing: true, tempo: 30.0, numerator: 7, denominator: 4, ..Default::default() };
        let sr = 8_000.0;
        for (id, tempo, want) in ["tempo_echo", "grain_delay"].into_iter().flat_map(|id| [(id, 30.0, 14.0), (id, 34.5, 840.0 / 34.5)]) {
            let t = Transport { tempo, ..slow };
            let mut p = crate::fx::create(id).unwrap();
            p.prepare(sr, 800, 2);
            let two = crate::fx::SYNC_NAMES.iter().position(|n| *n == "2 Bars").unwrap() as f32;
            for (k, v) in [("sync", 1.0), ("sync_l", two), ("sync_r", two), ("sync_rate", two), ("feedback", 0.0), ("mix", 100.0), ("spray", 0.0), ("random", 0.0), ("frequency", 20.0), ("mod", 0.0)] {
                p.set_param(k, v);
            }
            let mut first = None;
            for b in 0..300usize {
                p.set_transport(&t);
                let mut io = vec![vec![0.0f32; 800]; 2];
                if b == 0 {
                    (0..400).for_each(|i| (io[0][i], io[1][i]) = ((i as f32 * 0.5).sin(), (i as f32 * 0.5).sin()));
                }
                p.process(&mut io, 800);
                if first.is_none() && b > 0 {
                    first = io[0].iter().position(|v| v.abs() > 0.05).map(|i| (b * 800 + i) as f32 / sr);
                }
            }
            let first = first.unwrap_or(f32::NAN);
            assert!((first - want).abs() < 0.08, "{id} at {tempo} BPM: {first} s");
        }
        let mut s = StutterRepeat::new();
        s.prepare(sr, 800, 2);
        s.set_transport(&slow);
        for (grid, want) in [("1 Bar", 7.0), ("1/4", 2.0)] {
            let at = BR_GRIDS.iter().position(|n| *n == grid).unwrap();
            s.p.v[2] = at as f32;
            let got = s.lengths().0 as f32 / sr;
            assert!((got - want).abs() < 0.01, "{grid}: {got}");
        }
    }


    #[test]
    fn time_align_moves_the_sound_later() {
        let mut a = TimeAlign::new();
        a.set_param("left", 10.0);
        let mut x = vec![0.0; 2000];
        x[0] = 1.0;
        let y = run_once(&mut a, &x);
        let at = y.iter().position(|v| v.abs() > 0.5).unwrap();
        assert!((478..=482).contains(&at), "impulse came out at {at}");
    }

    #[test]
    fn every_new_effect_stays_finite_and_makes_sound() {
        let input: Vec<f32> = (0..48000).map(|i| (i as f32 * 0.03).sin() * 0.5).collect();
        let mut fx: Vec<Box<dyn Plugin>> = vec![
            Box::new(SpeakerCab::new()),
            Box::new(FilterDelay::new()),
            Box::new(GrainDelay::new()),
            Box::new(BusComp::new()),
            Box::new(MultibandDyn::new()),
        ];
        for f in fx.iter_mut() {
            let y = run_once(f.as_mut(), &input);
            assert!(y.iter().all(|v| v.is_finite()), "{} blew up", f.info().name);
            let e: f32 = y[24000..].iter().map(|v| v * v).sum();
            assert!(e > 1.0, "{} went silent", f.info().name);
        }
    }

    #[test]
    fn the_bus_compressor_turns_loud_sound_down() {
        let mut c = BusComp::new();
        c.set_param("threshold", -30.0);
        c.set_param("ratio", 2.0);
        let input = vec![0.9f32; 48000];
        let y = run_once(&mut c, &input);
        assert!(y[47000] < 0.3, "still at {}", y[47000]);
    }

    #[test]
    fn the_stutter_repeats_the_slice_it_caught() {
        let mut s = StutterRepeat::new();
        s.prepare(48000.0, 48000, 2);
        s.set_param("interval", 3.0); // every beat
        s.set_param("grid", 1.0); // a sixteenth slice
        s.set_param("gate", 4.0); // for a beat
        s.set_transport(&Transport { playing: true, tempo: 120.0, quarters: 0.999, ..Default::default() });
        // a ramp, so a repeat is easy to spot: after the slice it starts over
        let ramp: Vec<f32> = (0..24000).map(|i| i as f32 / 24000.0).collect();
        let mut io = vec![ramp.clone(), ramp];
        s.process(&mut io, 24000);
        // the beat lands 24 samples in; the slice is 6000 samples (a sixteenth at 120 BPM)
        let start = 24;
        let a = io[0][start + 6000 + 10];
        let b = io[0][start + 10];
        assert!((a - b).abs() < 1e-3, "repeat {a} vs original {b}");
    }

    /// #612: in Gate mode the slice is heard live while it is caught, then repeated; outside a
    /// stutter it stays silent.
    #[test]
    fn gate_mode_plays_the_caught_slice_then_its_repeats() {
        let mut s = StutterRepeat::new();
        s.prepare(48000.0, 48000, 2);
        s.set_param("interval", 3.0); // every beat
        s.set_param("grid", 1.0); // a sixteenth slice
        s.set_param("gate", 2.0); // for two sixteenths
        s.set_param("mode", 2.0); // Gate
        s.set_transport(&Transport { playing: true, tempo: 120.0, quarters: 0.999, ..Default::default() });
        let ramp: Vec<f32> = (0..24000).map(|i| 0.1 + i as f32 / 24000.0).collect();
        let mut io = vec![ramp.clone(), ramp.clone()];
        s.process(&mut io, 24000);
        let start = 24;
        assert!(io[0][start - 10].abs() < 1e-6, "silent before the stutter");
        let b = io[0][start + 10];
        assert!((b - ramp[start + 10]).abs() < 1e-6, "the slice live while caught: {b}");
        let a = io[0][start + 6000 + 10];
        assert!((a - b).abs() < 1e-3, "then repeated: {a} vs {b}");
        assert!((io[0][start + 12000 + 10] - b).abs() < 1e-3, "for the whole gate");
        assert!(io[0][start + 18000 + 10].abs() < 1e-6, "silent after the gate");
    }

    /// #659: playback started on an Interval line repeats from that line, not one Interval
    /// later; started between two lines, it waits for the next.
    #[test]
    fn a_stutter_starts_on_the_line_playback_starts_on() {
        let run_from = |quarters: f64| -> Vec<f32> {
            let mut s = StutterRepeat::new();
            s.prepare(48000.0, 48000, 2);
            assert!(s.set_param("chance", 100.0));
            s.set_param("interval", 3.0); // every beat
            s.set_param("grid", 1.0); // a sixteenth slice
            s.set_param("gate", 4.0); // for a beat
            s.set_transport(&Transport { playing: true, tempo: 120.0, quarters, ..Default::default() });
            let ramp: Vec<f32> = (0..24000).map(|i| i as f32 / 24000.0).collect();
            let mut io = vec![ramp.clone(), ramp];
            s.process(&mut io, 24000);
            io.swap_remove(0)
        };
        let ramp = |i: usize| i as f32 / 24000.0;
        let out = run_from(0.0);
        assert!((out[6000 + 10] - ramp(10)).abs() < 1e-3, "repeated from the first line: {} vs {}", out[6000 + 10], ramp(10));
        // between lines: nothing until the next one (a beat is 24,000 samples here)
        let out = run_from(0.5);
        assert!((out[6000 + 10] - ramp(6010)).abs() < 1e-6, "untouched before the next line");
    }
}

/// Stutter Repeat with Grid 1 Bar at 20 BPM, the slowest tempo, catches a whole bar (12 s),
/// not a slice cut short by its buffer (#516).
#[cfg(test)]
mod tail_tests {
    use super::*;

    /// Time Align and Stutter Repeat say how long their sound lasts after the input goes quiet,
    /// so the engine doesn't rest them first: they had no tail, and a delayed hit or a repeat was
    /// cut off (#657).
    #[test]
    fn delays_say_how_long_their_sound_lasts() {
        let mut ta = TimeAlign::new();
        ta.prepare(48_000.0, 512, 2);
        ta.set_param("left", 100.0);
        assert!(ta.tail_samples() >= 4_800, "Time Align at 100 ms: {}", ta.tail_samples());
        ta.set_param("link", 0.0);
        ta.set_param("left", 0.0);
        ta.set_param("right", 50.0);
        assert!(ta.tail_samples() >= 2_400, "the right side's 50 ms: {}", ta.tail_samples());
        let mut st = StutterRepeat::new();
        st.prepare(48_000.0, 512, 2);
        st.set_transport(&Transport { tempo: 120.0, playing: true, ..Default::default() });
        // a sixteenth's grid and a gate of 8 sixteenths at 120 BPM: 6,000 + 48,000 samples
        assert!(st.tail_samples() >= 54_000, "Stutter Repeat: {}", st.tail_samples());
    }
}

#[cfg(test)]
mod stutter_bar_tests {
    use super::*;

    #[test]
    fn a_one_bar_slice_fits_at_20_bpm() {
        let sr = 1_000.0f32;
        let mut s = StutterRepeat::new();
        s.prepare(sr, 512, 2);
        s.set_param("interval", 0.0); // every 1/32
        s.set_param("grid", 5.0); // 1 Bar
        s.set_transport(&Transport { playing: true, tempo: 20.0, quarters: 0.0, ..Default::default() });
        let mut io = vec![vec![0.1f32; 512]; 2];
        // past the second 1/32 (a beat is 3 s at 20 BPM): a slice is caught
        for _ in 0..4 {
            s.process(&mut io, 512);
        }
        let bar = (4.0 * 60.0 / 20.0 * sr as f64) as usize;
        assert_eq!(s.slice, bar, "a whole bar at 20 BPM");
    }
}

/// Granular Delay and Triple Filter Delay hold their longest synced times (#133); a fast
/// Granular Delay grain never starts further back than its line holds (#252).
#[cfg(test)]
mod long_delay_tests {
    use super::*;

    #[test]
    fn long_delays_fit_their_lines() {
        let mut g = GrainDelay::new();
        g.prepare(48_000.0, 512, 2);
        assert!(g.r[0].len() as f32 >= 24.0 * 48_000.0, "Granular Delay holds 24 s");
        let mut f = FilterDelay::new();
        f.prepare(48_000.0, 512, 2);
        assert!(f.lines[0].0.len() as f32 >= 12.0 * 48_000.0, "Triple Filter Delay holds 12 s");
        // Pitch +12, Random Pitch 100 %, the lowest Frequency, a long time: the farthest back
        for (k, v) in [("sync", 1.0), ("sync_rate", 12.0), ("pitch", 12.0), ("random", 100.0), ("frequency", 0.5), ("spray", 500.0)] {
            assert!(g.set_param(k, v), "{k}");
        }
        g.set_transport(&Transport { tempo: 20.0, ..Default::default() });
        let room = g.r[0].len() as f32 - 4.0;
        let mut io = vec![vec![0.1f32; 512]; 2];
        let mut most = 0.0f32;
        for _ in 0..800 {
            g.process(&mut io, 512);
            most = g.grains.iter().filter(|x| x.on).fold(most, |m, x| m.max(x.back));
        }
        assert!(most > 0.0 && most <= room, "grains start inside the line: {most} of {room}");
    }

    /// A long grain pitched far down, from far back: it falls further behind as it plays, and
    /// still ends inside the line - its read was held at the line's end and its pitch jumped
    /// back up mid-grain (#745).
    #[test]
    fn a_slow_grain_stays_inside_the_line_to_its_end() {
        let mut g = GrainDelay::new();
        g.prepare(48_000.0, 512, 2);
        for (k, v) in [("sync", 1.0), ("sync_rate", 12.0), ("pitch", -36.0), ("random", 100.0), ("frequency", 0.5), ("spray", 500.0)] {
            assert!(g.set_param(k, v), "{k}");
        }
        g.set_transport(&Transport { tempo: 20.0, ..Default::default() });
        let room = g.r[0].len() as f32 - 4.0;
        let mut io = vec![vec![0.1f32; 512]; 2];
        let mut farthest = 0.0f32;
        for _ in 0..800 {
            g.process(&mut io, 512);
            // where each grain reads at its last sample
            farthest = g.grains.iter().filter(|x| x.on).fold(farthest, |m, x| m.max(x.back - x.len * (x.rate - 1.0)));
        }
        assert!(farthest > room * 0.5 && farthest <= room, "a slow grain's end stays in the line: {farthest} of {room}");
    }
}

/// soundcraft-dsp's filters on craft-libs: the first-order sections, from craft-libs' designer,
/// keep the coefficients they had; and the filter section, running on craft-libs'
/// (`craft_audio_dsp::biquad`, f64 state), takes coefficients written straight into it on the
/// next sample (the widened copy it keeps for craft-libs never goes stale), while a non-finite
/// sample still resets it to silence.
#[cfg(test)]
mod craft_biquad_tests {
    use soundcraft_dsp::biquad::{Biquad, Coeffs, FilterType};

    /// The first-order sections, now from craft-libs' designer, have the coefficients this module
    /// computed itself before (the bilinear transform of 1/(s+1), prewarped), so the 7-band EQ's
    /// 6 and 18 dB/oct cuts sound as before.
    #[test]
    fn first_order_sections_keep_their_coefficients() {
        for sr in [44_100.0f32, 48_000.0, 96_000.0, 192_000.0] {
            for f in [1.0f32, 20.0, 80.0, 1000.0, 5000.0, 15_000.0, 0.49 * sr, sr] {
                let srd = f64::from(sr);
                let k = (std::f64::consts::PI * f64::from(f).clamp(1.0, srd * 0.49) / srd).tan();
                let norm = 1.0 / (1.0 + k);
                let a1 = ((k - 1.0) * norm) as f32;
                let old = [
                    [(k * norm) as f32, (k * norm) as f32, 0.0, a1, 0.0],
                    [norm as f32, -norm as f32, 0.0, a1, 0.0],
                ];
                for (kind, want) in [FilterType::LowPass1, FilterType::HighPass1].into_iter().zip(old) {
                    let c = Coeffs::design(kind, f, 0.707, 0.0, sr);
                    for (got, want) in [c.b0, c.b1, c.b2, c.a1, c.a2].into_iter().zip(want) {
                        assert!((got - want).abs() < 2e-6, "{kind:?} {f} Hz at {sr}: {got} vs {want}");
                    }
                }
            }
        }
    }

    #[test]
    fn coefficients_written_directly_take_effect_and_nan_resets() {
        let mut b = Biquad::design(FilterType::LowPass, 1000.0, 0.707, 0.0, 48_000.0);
        let _ = b.process_sample(1.0);
        // a pass-through written by hand: the very next sample comes out as it went in
        b.reset();
        b.coeffs = Coeffs::IDENTITY;
        assert_eq!(b.process_sample(0.25), 0.25, "the hand-written coefficients were used");
        // and back to a low-pass by hand: the output is no longer the input
        b.coeffs = Coeffs::design(FilterType::LowPass, 100.0, 0.707, 0.0, 48_000.0);
        b.reset();
        assert!(b.process_sample(1.0) < 0.1, "the new coefficients were used");
        assert_eq!(b.process_sample(f32::NAN), 0.0, "a non-finite sample gives silence");
        assert!(b.process_sample(0.5).is_finite(), "and the state was reset, not left broken");
    }
}
