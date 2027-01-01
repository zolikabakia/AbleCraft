//! More of AbleCraft's own audio effects, written after surveying what a full workstation offers
//! (three-band EQ, overdrive, pedal, amp, tube, drum bus, resonators, erode, vinyl). The sound
//! processing is AbleCraft's own: filters from the borrowed SoundCraft biquad, simple waveshapers,
//! comb filters and envelopes.

use crate::dsp_common::{DcBlock, ThreeBand, one_pole_at, plugin_basics, read_at};
use crate::dsp_common::gain_or_off;
use crate::dsp_common::io_size;
use crate::fx::{Params, choice, lin, log, toggle};
use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, Unit, db_to_gain};

const LP: FilterType = FilterType::LowPass;
const HP: FilterType = FilterType::HighPass;
const BP: FilterType = FilterType::BandPass;

fn bq(kind: FilterType, f: f32, q: f32, g: f32, sr: f32) -> [Biquad; 2] {
    let b = Biquad::design(kind, f, q, g, sr);
    [b, b]
}

fn set2(b: &mut [Biquad; 2], kind: FilterType, f: f32, q: f32, g: f32, sr: f32) {
    for x in b.iter_mut() {
        x.set(kind, f, q, g, sr);
    }
}

// (the noise source for the effects that need one: -1..1 from `Rng::bi`)
use crate::dsp_common::Rng as Noise;

// ------------------------------------------------------------------ Three-Band EQ

static EQ3_PARAMS: [ParamInfo; 8] = [
    lin("low", "Gain Low", -70.0, 6.0, 0.0, Unit::Db),
    lin("mid", "Gain Mid", -70.0, 6.0, 0.0, Unit::Db),
    lin("high", "Gain High", -70.0, 6.0, 0.0, Unit::Db),
    toggle("low_on", "Low On", true),
    toggle("mid_on", "Mid On", true),
    toggle("high_on", "High On", true),
    log("freq_low", "Freq Low", 50.0, 5000.0, 250.0, Unit::Hz),
    log("freq_high", "Freq High", 200.0, 18000.0, 2500.0, Unit::Hz),
];
pub static EQ3_INFO: PluginInfo = PluginInfo { id: "eq_three", name: "Three-Band EQ", short_name: "EQ3", category: Category::Eq, params: &EQ3_PARAMS, is_instrument: false, audiosuite: true };

pub struct EqThree {
    p: Params,
    sr: f32,
    bands: ThreeBand,
}
impl EqThree {
    pub fn new() -> Self {
        Self { p: Params::new(&EQ3_INFO), sr: 48000.0, bands: ThreeBand::new() }
    }
}
impl Plugin for EqThree {
    plugin_basics!(EQ3_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        self.bands.reset();
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let fl = self.p.g(6);
        let fh = self.p.g(7).max(fl * 1.2);
        self.bands.set(fl, fh, self.sr);
        // a band can be switched off entirely (a "kill"), or turned down to silence
        let g = |db: f32, on: f32| if on >= 0.5 { gain_or_off(db, -70.0) } else { 0.0 };
        let (gl, gm, gh) = (g(self.p.g(0), self.p.g(3)), g(self.p.g(1), self.p.g(4)), g(self.p.g(2), self.p.g(5)));
        for c in 0..nc {
            for i in 0..n {
                let [low, mid, high] = self.bands.split(c, io[c][i]);
                io[c][i] = low * gl + mid * gm + high * gh;
            }
        }
    }
}

// ------------------------------------------------------------------ Overdrive

static OD_PARAMS: [ParamInfo; 6] = [
    log("freq", "Filter Freq", 50.0, 20000.0, 1250.0, Unit::Hz),
    lin("width", "Bandwidth", 0.5, 9.0, 6.5, Unit::None),
    lin("drive", "Drive", 0.0, 100.0, 50.0, Unit::Percent),
    lin("tone", "Tone", 0.0, 100.0, 50.0, Unit::Percent),
    lin("dynamics", "Dynamics", 0.0, 100.0, 50.0, Unit::Percent),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static OD_INFO: PluginInfo = PluginInfo { id: "overdrive", name: "Overdrive", short_name: "Overdrv", category: Category::Harmonic, params: &OD_PARAMS, is_instrument: false, audiosuite: true };

pub struct Overdrive {
    p: Params,
    sr: f32,
    band: [Biquad; 2],
    tone: [Biquad; 2],
}
impl Overdrive {
    pub fn new() -> Self {
        Self { p: Params::new(&OD_INFO), sr: 48000.0, band: bq(BP, 1250.0, 0.5, 0.0, 48000.0), tone: bq(LP, 4000.0, 0.707, 0.0, 48000.0) }
    }
}
impl Plugin for Overdrive {
    plugin_basics!(OD_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        for b in self.band.iter_mut().chain(self.tone.iter_mut()) {
            b.reset();
        }
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        // a wider band lets more of the dry spectrum into the drive
        let q = (1.8 / self.p.g(1)).clamp(0.15, 3.0);
        set2(&mut self.band, BP, self.p.g(0), q, 0.0, self.sr);
        set2(&mut self.tone, LP, 600.0 * 30f32.powf(self.p.g(3) / 100.0), 0.707, 0.0, self.sr);
        let g = 1.0 + self.p.g(2) * 0.25;
        let dynamics = self.p.g(4) / 100.0;
        let wet = self.p.g(5) / 100.0;
        let norm = 1.0 / g.tanh().max(0.05);
        for c in 0..nc {
            for i in 0..n {
                let x = io[c][i];
                let v = self.band[c].process_sample(x) * 2.0 + x * (self.p.g(1) / 9.0) * 0.5;
                // dynamics keeps more of the input's loudness changes after the clipping
                let level = x.abs().min(1.0);
                let y = (g * v).tanh() * (norm * (1.0 - dynamics) + dynamics * (0.3 + level * 1.5)) * 0.5;
                let y = self.tone[c].process_sample(y);
                io[c][i] = x * (1.0 - wet) + y * wet;
            }
        }
    }
}

// ------------------------------------------------------------------ Pedal

const PEDAL_TYPES: &[&str] = &["Overdrive", "Distortion", "Fuzz"];
static PEDAL_PARAMS: [ParamInfo; 8] = [
    lin("gain", "Gain", 0.0, 100.0, 0.0, Unit::Percent),
    lin("output", "Output", -20.0, 20.0, 0.0, Unit::Db),
    choice("type", "Type", PEDAL_TYPES, 0),
    lin("bass", "Bass", -100.0, 100.0, 0.0, Unit::Percent),
    lin("mid", "Mid", -100.0, 100.0, 0.0, Unit::Percent),
    lin("treble", "Treble", -100.0, 100.0, 0.0, Unit::Percent),
    toggle("sub", "Sub", false),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
/// The Pedal's Overdrive leans by this much; and its tanh, 0.15 (as uneven, for a quiet sound, as
/// v + 0.15 v squared).
const OD_LEAN: (f32, f32) = (0.151_140_44, 0.15);
pub static PEDAL_INFO: PluginInfo = PluginInfo { id: "pedal", name: "Pedal", short_name: "Pedal", category: Category::Harmonic, params: &PEDAL_PARAMS, is_instrument: false, audiosuite: true };

pub struct Pedal {
    p: Params,
    sr: f32,
    pre: [Biquad; 2],
    eq: [[Biquad; 2]; 4],
    /// After the uneven Overdrive curve: its offset taken out (#137).
    dc: [DcBlock; 2],
}
impl Pedal {
    pub fn new() -> Self {
        let f = bq(LP, 1000.0, 0.707, 0.0, 48000.0);
        Self { p: Params::new(&PEDAL_INFO), sr: 48000.0, pre: bq(HP, 40.0, 0.707, 0.0, 48000.0), eq: [f, f, f, f], dc: [DcBlock::new(48000.0); 2] }
    }
}
impl Plugin for Pedal {
    plugin_basics!(PEDAL_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.dc = [DcBlock::new(sr); 2];
    }
    fn reset(&mut self) {
        self.dc.iter_mut().for_each(DcBlock::reset);
        for b in self.pre.iter_mut() {
            b.reset();
        }
        for s in self.eq.iter_mut() {
            for b in s.iter_mut() {
                b.reset();
            }
        }
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let ty = self.p.g(2) as usize;
        set2(&mut self.pre, HP, if ty == 1 { 120.0 } else { 40.0 }, 0.707, 0.0, self.sr);
        set2(&mut self.eq[0], FilterType::LowShelf, 110.0, 0.707, self.p.g(3) * 0.12, self.sr);
        set2(&mut self.eq[1], FilterType::Peak, 800.0, 0.7, self.p.g(4) * 0.12, self.sr);
        set2(&mut self.eq[2], FilterType::HighShelf, 3200.0, 0.707, self.p.g(5) * 0.12, self.sr);
        set2(&mut self.eq[3], FilterType::LowShelf, 70.0, 0.707, if self.p.g(6) >= 0.5 { 6.0 } else { 0.0 }, self.sr);
        let g = 1.0 + self.p.g(0) * 0.5;
        let out = db_to_gain(self.p.g(1));
        let wet = self.p.g(7) / 100.0;
        for c in 0..nc {
            for i in 0..n {
                let x = io[c][i];
                let v = self.pre[c].process_sample(x) * g;
                let y = match ty {
                    // a soft, slightly uneven curve (a tanh leaning to one side, its offset taken
                    // off and its slope at rest 1: it only rises - v + 0.15 v squared turned back up
                    // below -3.3, so loud lows came out as highs, an octave up - #1360)
                    0 => ((v - OD_LEAN.0).tanh() + OD_LEAN.1) / (1.0 - OD_LEAN.1 * OD_LEAN.1) * 0.7,
                    // a harder clip
                    1 => (v * 1.5).clamp(-1.0, 1.0) * 0.6,
                    // fuzz: everything pushed to the edges
                    _ => v.signum() * (1.0 - (-3.0 * v.abs()).exp()) * 0.6,
                };
                let mut y = self.dc[c].process(y);
                for b in self.eq.iter_mut() {
                    y = b[c].process_sample(y);
                }
                io[c][i] = x * (1.0 - wet) + y * out * wet;
            }
        }
    }
}

// ------------------------------------------------------------------ Amp Sim

const AMP_TYPES: &[&str] = &["Clean", "Boost", "Blues", "Rock", "Lead", "Heavy", "Bass"];
static AMP_PARAMS: [ParamInfo; 8] = [
    choice("type", "Amp Type", AMP_TYPES, 2),
    lin("gain", "Gain", 0.0, 10.0, 5.0, Unit::None),
    lin("bass", "Bass", 0.0, 10.0, 5.0, Unit::None),
    lin("middle", "Middle", 0.0, 10.0, 5.0, Unit::None),
    lin("treble", "Treble", 0.0, 10.0, 5.0, Unit::None),
    lin("presence", "Presence", 0.0, 10.0, 5.0, Unit::None),
    lin("volume", "Volume", 0.0, 10.0, 5.0, Unit::None),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static AMP_INFO: PluginInfo = PluginInfo { id: "amp_sim", name: "Amp Sim", short_name: "Amp", category: Category::Harmonic, params: &AMP_PARAMS, is_instrument: false, audiosuite: true };

pub struct AmpSim {
    p: Params,
    sr: f32,
    pre: [Biquad; 2],
    stack: [[Biquad; 2]; 4],
    cab: [[Biquad; 2]; 2],
}
impl AmpSim {
    pub fn new() -> Self {
        let f = bq(LP, 1000.0, 0.707, 0.0, 48000.0);
        Self { p: Params::new(&AMP_INFO), sr: 48000.0, pre: bq(HP, 80.0, 0.707, 0.0, 48000.0), stack: [f, f, f, f], cab: [f, f] }
    }
}
impl Plugin for AmpSim {
    plugin_basics!(AMP_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
    }
    fn reset(&mut self) {
        for b in self.pre.iter_mut() {
            b.reset();
        }
        for s in self.stack.iter_mut().chain(self.cab.iter_mut()) {
            for b in s.iter_mut() {
                b.reset();
            }
        }
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let ty = (self.p.g(0) as usize).min(6);
        let base = [1.0, 3.0, 5.0, 8.0, 12.0, 18.0, 4.0][ty];
        let bias = [0.0, 0.05, 0.12, 0.1, 0.08, 0.05, 0.0][ty];
        let g = base * (0.2 + self.p.g(1) / 5.0);
        let bass_amp = ty == 6;
        set2(&mut self.pre, HP, if bass_amp { 30.0 } else { 80.0 }, 0.707, 0.0, self.sr);
        set2(&mut self.stack[0], FilterType::LowShelf, if bass_amp { 80.0 } else { 120.0 }, 0.707, (self.p.g(2) - 5.0) * 2.4, self.sr);
        set2(&mut self.stack[1], FilterType::Peak, 650.0, 0.8, (self.p.g(3) - 5.0) * 2.4, self.sr);
        set2(&mut self.stack[2], FilterType::HighShelf, 3200.0, 0.707, (self.p.g(4) - 5.0) * 2.4, self.sr);
        set2(&mut self.stack[3], FilterType::Peak, 5000.0, 1.0, (self.p.g(5) - 5.0) * 2.0, self.sr);
        // the speaker cabinet: no deep lows, no fizzy highs
        set2(&mut self.cab[0], LP, if bass_amp { 3000.0 } else { 5500.0 }, 0.8, 0.0, self.sr);
        set2(&mut self.cab[1], HP, if bass_amp { 35.0 } else { 70.0 }, 0.707, 0.0, self.sr);
        let vol = (self.p.g(6) / 5.0).powi(2) * 0.6 / (g.tanh() + 0.2);
        let wet = self.p.g(7) / 100.0;
        for c in 0..nc {
            for i in 0..n {
                let x = io[c][i];
                let v = self.pre[c].process_sample(x);
                let mut y = (g * v + bias).tanh() - bias.tanh();
                for b in self.stack.iter_mut().chain(self.cab.iter_mut()) {
                    y = b[c].process_sample(y);
                }
                io[c][i] = x * (1.0 - wet) + y * vol * wet;
            }
        }
    }
}

// ------------------------------------------------------------------ Tube Drive

static TUBE_PARAMS: [ParamInfo; 8] = [
    lin("drive", "Drive", 0.0, 36.0, 6.0, Unit::Db),
    lin("bias", "Bias", 0.0, 100.0, 0.0, Unit::Percent),
    lin("tone", "Tone", 0.0, 100.0, 50.0, Unit::Percent),
    lin("envelope", "Envelope", -100.0, 100.0, 0.0, Unit::Percent),
    log("attack", "Attack", 1.0, 200.0, 5.0, Unit::Ms),
    log("release", "Release", 10.0, 2000.0, 35.0, Unit::Ms),
    lin("output", "Output", -24.0, 12.0, 0.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static TUBE_INFO: PluginInfo = PluginInfo { id: "tube_drive", name: "Tube Drive", short_name: "Tube", category: Category::Harmonic, params: &TUBE_PARAMS, is_instrument: false, audiosuite: true };

pub struct TubeDrive {
    p: Params,
    sr: f32,
    env: f32,
    tone: [Biquad; 2],
    /// After the biased (lopsided) tube curve: its offset taken out (#137).
    dc: [DcBlock; 2],
}
impl TubeDrive {
    pub fn new() -> Self {
        Self { p: Params::new(&TUBE_INFO), sr: 48000.0, env: 0.0, tone: bq(LP, 8000.0, 0.707, 0.0, 48000.0), dc: [DcBlock::new(48000.0); 2] }
    }
}
impl Plugin for TubeDrive {
    plugin_basics!(TUBE_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.dc = [DcBlock::new(sr); 2];
    }
    fn reset(&mut self) {
        self.env = 0.0;
        self.dc.iter_mut().for_each(DcBlock::reset);
        for b in self.tone.iter_mut() {
            b.reset();
        }
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        set2(&mut self.tone, LP, 1500.0 * 13f32.powf(self.p.g(2) / 100.0), 0.707, 0.0, self.sr);
        let g = db_to_gain(self.p.g(0));
        let base_bias = self.p.g(1) / 100.0 * 0.6;
        let env_amt = self.p.g(3) / 100.0;
        let att = (-1.0 / (self.p.g(4) * 0.001 * self.sr)).exp();
        let rel = (-1.0 / (self.p.g(5) * 0.001 * self.sr)).exp();
        let out = db_to_gain(self.p.g(6));
        let wet = self.p.g(7) / 100.0;
        for i in 0..n {
            let level = (0..nc).map(|c| io[c][i].abs()).fold(0.0, f32::max);
            let k = if level > self.env { att } else { rel };
            self.env = level + (self.env - level) * k;
            // the bias (how uneven the tube is) can follow the input's loudness
            let b = (base_bias + env_amt * self.env * 0.6).clamp(-0.9, 0.9);
            for c in 0..nc {
                let x = io[c][i];
                let y = self.dc[c].process((g * x + b).tanh() - b.tanh());
                let y = self.tone[c].process_sample(y) / g.sqrt().max(1.0);
                io[c][i] = x * (1.0 - wet) + y * out * wet;
            }
        }
    }
}

// ------------------------------------------------------------------ Drum Bus

/// The Drum Bus's drive curves: gentle, firmer, and nearly a clipper.
pub const DRUMBUS_DRIVE_TYPES: &[&str] = &["Soft", "Medium", "Hard"];

static DRUMBUS_PARAMS: [ParamInfo; 12] = [
    lin("trim", "Trim", -24.0, 0.0, 0.0, Unit::Db),
    toggle("comp", "Comp", false),
    lin("drive", "Drive", 0.0, 100.0, 20.0, Unit::Percent),
    lin("crunch", "Crunch", 0.0, 100.0, 0.0, Unit::Percent),
    log("damp", "Damp", 500.0, 20000.0, 9200.0, Unit::Hz),
    lin("transients", "Transients", -100.0, 100.0, 0.0, Unit::Percent),
    lin("boom", "Boom", 0.0, 100.0, 0.0, Unit::Percent),
    log("boom_freq", "Boom Freq", 30.0, 90.0, 50.0, Unit::Hz),
    lin("boom_decay", "Boom Decay", 0.0, 100.0, 50.0, Unit::Percent),
    lin("output", "Output", -24.0, 12.0, 0.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
    // (added last, so older Sets load: they keep the soft curve they had)
    choice("drive_type", "Drive Type", DRUMBUS_DRIVE_TYPES, 0),
];
pub static DRUMBUS_INFO: PluginInfo = PluginInfo { id: "drum_bus", name: "Drum Bus", short_name: "DrumBus", category: Category::Dynamics, params: &DRUMBUS_PARAMS, is_instrument: false, audiosuite: true };

/// How quickly Comp takes hold and lets go.
const DRUMBUS_COMP_MS: f32 = 80.0;

pub struct DrumBus {
    p: Params,
    sr: f32,
    fast: f32,
    slow: f32,
    comp: f32,
    crunch_hp: [Biquad; 2],
    damp: [Biquad; 2],
    boom_in: [Biquad; 2],
    boom: [Biquad; 2],
    /// how loud the Boom's resonance is now (0..1, for the panel's Bass meter)
    boom_level: f32,
}
impl DrumBus {
    pub fn new() -> Self {
        Self {
            p: Params::new(&DRUMBUS_INFO),
            sr: 48000.0,
            fast: 0.0,
            slow: 0.0,
            comp: 1.0,
            crunch_hp: bq(HP, 2000.0, 0.707, 0.0, 48000.0),
            damp: bq(LP, 9200.0, 0.707, 0.0, 48000.0),
            boom_in: bq(LP, 120.0, 0.707, 0.0, 48000.0),
            boom: bq(BP, 50.0, 8.0, 0.0, 48000.0),
            boom_level: 0.0,
        }
    }
}
impl Plugin for DrumBus {
    plugin_basics!(DRUMBUS_INFO);
    /// The panel's Bass meter: how loud the Boom is now.
    fn display_points(&self, out: &mut Vec<f32>) {
        out.push(self.boom_level);
    }
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        // (the fixed filters too: designed at 48 kHz they sat off pitch at other rates - #610)
        set2(&mut self.crunch_hp, HP, 2000.0, 0.707, 0.0, sr);
        set2(&mut self.boom_in, LP, 120.0, 0.707, 0.0, sr);
    }
    fn reset(&mut self) {
        self.fast = 0.0;
        self.slow = 0.0;
        self.comp = 1.0;
        for b in self.crunch_hp.iter_mut().chain(self.damp.iter_mut()).chain(self.boom_in.iter_mut()).chain(self.boom.iter_mut()) {
            b.reset();
        }
    }
    /// Comp's release: rested before it was over, it held down what came after a pause (#1604).
    fn tail_samples(&self) -> usize {
        crate::dsp_common::fallen(DRUMBUS_COMP_MS, self.sr)
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        set2(&mut self.damp, LP, self.p.g(4), 0.707, 0.0, self.sr);
        // a longer boom decay rings longer (a narrower resonance)
        set2(&mut self.boom, BP, self.p.g(7), 2.0 + self.p.g(8) * 0.4, 0.0, self.sr);
        let trim = db_to_gain(self.p.g(0));
        let comp_on = self.p.g(1) >= 0.5;
        let drive = 1.0 + self.p.g(2) * 0.04;
        let crunch = self.p.g(3) / 100.0;
        let trans = self.p.g(5) / 100.0;
        let boom = self.p.g(6) / 100.0;
        let out = db_to_gain(self.p.g(9));
        let wet = self.p.g(10) / 100.0;
        let curve = self.p.g(11).round() as usize;
        let kf = (-1.0 / (0.002 * self.sr)).exp();
        let mut boom_peak = 0.0f32;
        let ks = (-1.0 / (0.05 * self.sr)).exp();
        let kc = (-1.0 / (DRUMBUS_COMP_MS * 0.001 * self.sr)).exp();
        for i in 0..n {
            let level = (0..nc).map(|c| io[c][i].abs()).fold(0.0, f32::max) * trim;
            self.fast = level + (self.fast - level) * kf;
            self.slow = level + (self.slow - level) * ks;
            // transients: lift (or soften) the moments where the fast envelope leads the slow one
            let lead = ((self.fast - self.slow) * 8.0).clamp(0.0, 1.0);
            let tgain = (1.0 + trans * lead * 1.5).max(0.1);
            // fixed bus compression when on: about 3:1 above -12 dB
            let target = if comp_on && self.fast > 0.25 { (0.25 / self.fast).powf(0.66) } else { 1.0 };
            self.comp = target + (self.comp - target) * kc;
            for c in 0..nc {
                let x = io[c][i];
                let v = x * trim * self.comp * tgain;
                // the drive's curve: Soft rounds gently, Medium pushes harder, Hard all but clips
                let mut y = match curve {
                    1 => ((v * drive * 1.8).tanh() * 0.85 + (v * drive * 0.5).tanh() * 0.15) / (drive * 1.8).tanh().max(0.3),
                    2 => (v * drive * 3.0).clamp(-1.0, 1.0) * 0.9 + (v * drive * 3.0).tanh() * 0.1,
                    _ => (v * drive).tanh() / drive.tanh().max(0.3),
                };
                let hi = self.crunch_hp[c].process_sample(y);
                y += ((hi * 6.0).tanh() * 0.3 - hi * 0.3) * crunch;
                y = self.damp[c].process_sample(y);
                let low = self.boom_in[c].process_sample(v);
                let b = self.boom[c].process_sample(low) * boom * 3.0;
                boom_peak = boom_peak.max(b.abs());
                y += b;
                io[c][i] = x * (1.0 - wet) + y * out * wet;
            }
        }
        // (the Bass meter falls back gently)
        self.boom_level = boom_peak.min(1.0).max(self.boom_level * 0.9);
    }
}

// ------------------------------------------------------------------ Resonators

const RES_N: usize = 5;
static RES_PARAMS: [ParamInfo; 16] = [
    log("filter", "Frequency", 50.0, 15000.0, 500.0, Unit::Hz),
    lin("note", "Note I", 24.0, 96.0, 48.0, Unit::None),
    lin("decay", "Decay", 0.0, 100.0, 60.0, Unit::Percent),
    lin("color", "Color", 0.0, 100.0, 50.0, Unit::Percent),
    lin("pitch2", "Pitch II", -24.0, 24.0, 7.0, Unit::Semitones),
    lin("pitch3", "Pitch III", -24.0, 24.0, 12.0, Unit::Semitones),
    lin("pitch4", "Pitch IV", -24.0, 24.0, 16.0, Unit::Semitones),
    lin("pitch5", "Pitch V", -24.0, 24.0, 19.0, Unit::Semitones),
    lin("gain1", "Gain I", 0.0, 100.0, 100.0, Unit::Percent),
    lin("gain2", "Gain II", 0.0, 100.0, 70.0, Unit::Percent),
    lin("gain3", "Gain III", 0.0, 100.0, 50.0, Unit::Percent),
    lin("gain4", "Gain IV", 0.0, 100.0, 0.0, Unit::Percent),
    lin("gain5", "Gain V", 0.0, 100.0, 0.0, Unit::Percent),
    lin("width", "Width", 0.0, 100.0, 100.0, Unit::Percent),
    lin("output", "Gain", -24.0, 12.0, 0.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 50.0, Unit::Percent),
];
pub static RES_INFO: PluginInfo = PluginInfo { id: "resonators", name: "Resonators", short_name: "Reson", category: Category::Other, params: &RES_PARAMS, is_instrument: false, audiosuite: true };

pub struct Resonators {
    p: Params,
    sr: f32,
    input: [Biquad; 2],
    buf: Vec<Vec<f32>>,
    pos: [usize; RES_N],
    damp: [f32; RES_N],
    lens: crate::dsp_common::Faded<[f32; RES_N]>,
}
impl Resonators {
    pub fn new() -> Self {
        Self { p: Params::new(&RES_INFO), sr: 48000.0, input: bq(BP, 500.0, 0.5, 0.0, 48000.0), buf: vec![], pos: [0; RES_N], damp: [0.0; RES_N], lens: crate::dsp_common::Faded::new() }
    }
    /// The loops' feedback and low-pass.
    fn loops(&self) -> (f32, f32) {
        (0.8 + self.p.g(2) / 100.0 * 0.1995, 0.05 + (1.0 - self.p.g(3) / 100.0) * 0.9)
    }
    /// Each resonator's note, in Hz.
    fn notes(&self) -> [f32; RES_N] {
        // (an array, not a Vec each block - #48)
        [0.0, self.p.g(4), self.p.g(5), self.p.g(6), self.p.g(7)].map(|p| 440.0 * 2f32.powf((self.p.g(1) + p - 69.0) / 12.0))
    }
}
impl Plugin for Resonators {
    plugin_basics!(RES_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        // the lowest possible note (24 - 24 semitones, about 8 Hz) sets the buffer length
        let len = (sr / 8.0) as usize + 4;
        self.buf = vec![vec![0.0; len]; RES_N];
        self.pos = [0; RES_N];
        self.lens.clear();
    }
    fn reset(&mut self) {
        for b in self.buf.iter_mut() {
            b.fill(0.0);
        }
        self.damp = [0.0; RES_N];
        self.lens.clear();
    }
    /// The longest any of them rings (to -60 dB; two rounds of its loop at least, 10 s at most): a
    /// short hit was rested before a low note's first repeat, and never rang (#1112).
    fn tail_samples(&self) -> usize {
        let (fb, lp) = self.loops();
        let ring = |f: f32| {
            let round = self.sr / f;
            let kept = (fb * one_pole_at(lp, std::f32::consts::TAU * f / self.sr).0).clamp(1e-6, 0.9999);
            (round * (0.001f32.ln() / kept.ln()).max(2.0)).min(self.sr * 10.0)
        };
        self.notes().into_iter().map(ring).fold(0.0, f32::max) as usize + 1
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        if self.buf.is_empty() {
            return;
        }
        set2(&mut self.input, BP, self.p.g(0), 0.5, 0.0, self.sr);
        let gains = [self.p.g(8), self.p.g(9), self.p.g(10), self.p.g(11), self.p.g(12)].map(|g| g / 100.0);
        let (fb, lp) = self.loops();
        let width = self.p.g(13) / 100.0;
        let out = db_to_gain(self.p.g(14));
        let wet = self.p.g(15) / 100.0;
        let len = self.buf[0].len();
        // (between two samples, and shorter by as much as the low-pass in the loop is late: whole
        // samples made high notes sharp, and Color made them all flat - #1109)
        let lens = self.notes().map(|f| (self.sr / f - one_pole_at(lp, std::f32::consts::TAU * f / self.sr).1).clamp(1.0, (len - 2) as f32));
        for i in 0..n {
            let x = if nc > 1 { (io[0][i] + io[1][i]) * 0.5 } else { io[0][i] };
            let exc = self.input[0].process_sample(x);
            let mut l = 0.0;
            let mut r = 0.0;
            // (another note fades in, its loop's length not jumped to - #1541)
            let place = self.lens.at(lens, self.sr);
            for k in 0..RES_N {
                let b = &mut self.buf[k];
                let p = self.pos[k];
                let past = place.read(|lens| {
                    let (at, f) = read_at(p, len, lens[k] as f64);
                    b[at] + (b[if at + 1 == len { 0 } else { at + 1 }] - b[at]) * f
                });
                // a comb filter with a little low-pass in its loop: the colour darkens the ring
                self.damp[k] += lp * (past - self.damp[k]);
                let y = exc + self.damp[k] * fb;
                b[p] = y.clamp(-4.0, 4.0);
                self.pos[k] = (p + 1) % len;
                let s = y * gains[k] * 0.2;
                // spread the resonators across the stereo field
                let side = if k % 2 == 0 { 1.0 } else { -1.0 } * width * 0.5;
                l += s * (0.5 + side);
                r += s * (0.5 - side);
            }
            if nc > 1 {
                io[0][i] = io[0][i] * (1.0 - wet) + l * 2.0 * out * wet;
                io[1][i] = io[1][i] * (1.0 - wet) + r * 2.0 * out * wet;
            } else {
                io[0][i] = io[0][i] * (1.0 - wet) + (l + r) * out * wet;
            }
        }
    }
}

// ------------------------------------------------------------------ Erode

const ERODE_MODES: &[&str] = &["Noise", "Wide Noise", "Sine"];
static ERODE_PARAMS: [ParamInfo; 4] = [
    choice("mode", "Mode", ERODE_MODES, 2),
    log("freq", "Frequency", 100.0, 18000.0, 1000.0, Unit::Hz),
    lin("width", "Width", 0.1, 10.0, 0.3, Unit::None),
    lin("amount", "Amount", 0.0, 100.0, 0.0, Unit::Percent),
];
pub static ERODE_INFO: PluginInfo = PluginInfo { id: "erode", name: "Erode", short_name: "Erode", category: Category::Harmonic, params: &ERODE_PARAMS, is_instrument: false, audiosuite: true };

pub struct Erode {
    p: Params,
    sr: f32,
    /// the last 1.3 ms of each side (64 samples at 48 kHz)
    buf: [Vec<f32>; 2],
    w: usize,
    phase: f32,
    noise: [Noise; 2],
    band: [Biquad; 2],
}
impl Erode {
    pub fn new() -> Self {
        Self { p: Params::new(&ERODE_INFO), sr: 48000.0, buf: [vec![0.0; 64], vec![0.0; 64]], w: 0, phase: 0.0, noise: [Noise(0x1234_5678), Noise(0x8765_4321)], band: bq(BP, 1000.0, 1.0, 0.0, 48000.0) }
    }
}
impl Plugin for Erode {
    plugin_basics!(ERODE_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        let len = (64.0 * sr / 48_000.0).ceil().max(64.0) as usize;
        self.buf = [vec![0.0; len], vec![0.0; len]];
        self.w = 0;
    }
    fn reset(&mut self) {
        self.buf.iter_mut().for_each(|b| b.fill(0.0));
        for b in self.band.iter_mut() {
            b.reset();
        }
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        let mode = self.p.g(0) as usize;
        let f = self.p.g(1);
        set2(&mut self.band, BP, f, (1.0 / self.p.g(2)).clamp(0.1, 10.0), 0.0, self.sr);
        // a very short delay whose time is shaken by noise or a sine: a rough, digital wobble
        // (as long at every sample rate, and with Hi-Quality on: it shook half as far at twice the
        // rate - #1789)
        let depth = self.p.g(3) / 100.0 * 12.0;
        let (per, len) = (self.sr / 48_000.0, self.buf[0].len());
        // (the noise too: made a sample at a time, its band holds less of it the higher the rate)
        let shake = 3.0 * per.sqrt();
        for i in 0..n {
            self.phase = crate::inst::fr(self.phase + f / self.sr);
            let sine = (self.phase * std::f32::consts::TAU).sin();
            let n0 = self.noise[0].bi();
            let n1 = self.noise[1].bi();
            for c in 0..nc {
                let m = match mode {
                    2 => sine,
                    1 => self.band[c].process_sample(if c == 0 { n0 } else { n1 }) * shake,
                    _ => self.band[c].process_sample(n0) * shake,
                };
                self.buf[c][self.w] = io[c][i];
                let d = (2.0 + depth * (1.0 + m.clamp(-1.0, 1.0))) * per;
                let rd = self.w as f32 - d.max(1.0) + len as f32;
                let i0 = rd.floor() as usize % len;
                let fr = rd.fract();
                let y = self.buf[c][i0] * (1.0 - fr) + self.buf[c][(i0 + 1) % len] * fr;
                io[c][i] = if depth <= 0.0 { io[c][i] } else { y };
            }
            self.w = (self.w + 1) % len;
        }
    }
}

// ------------------------------------------------------------------ Vinyl

static VINYL_PARAMS: [ParamInfo; 6] = [
    lin("tracing", "Tracing Drive", 0.0, 100.0, 20.0, Unit::Percent),
    log("tracing_freq", "Tracing Freq", 50.0, 18000.0, 2500.0, Unit::Hz),
    lin("pinch", "Pinch Drive", 0.0, 100.0, 0.0, Unit::Percent),
    lin("crackle", "Crackle Density", 0.0, 100.0, 20.0, Unit::Percent),
    lin("crackle_vol", "Crackle Volume", -40.0, 0.0, -18.0, Unit::Db),
    lin("mix", "Dry/Wet", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static VINYL_INFO: PluginInfo = PluginInfo { id: "vinyl", name: "Vinyl", short_name: "Vinyl", category: Category::Harmonic, params: &VINYL_PARAMS, is_instrument: false, audiosuite: true };

pub struct Vinyl {
    p: Params,
    sr: f32,
    band: [Biquad; 2],
    noise: Noise,
    click: [f32; 2],
    click_lp: [f32; 2],
    /// On what the tracing and pinch add: Pinch's offset taken out (#137).
    dc: [DcBlock; 2],
    /// How loud the sound coming in is (a peak follower: quick to rise, falling within about
    /// 0.15 s). The crackle is scaled by it - full under music, fading with it, and
    /// nothing under the near-silent remains a synth leaves after its notes stop - so a track
    /// with this device on it never crackles by itself.
    turning: f32,
}
impl Vinyl {
    pub fn new() -> Self {
        Self { p: Params::new(&VINYL_INFO), sr: 48000.0, band: bq(BP, 2500.0, 0.7, 0.0, 48000.0), noise: Noise(0x2468_ace1), click: [0.0; 2], click_lp: [0.0; 2], dc: [DcBlock::new(48000.0); 2], turning: 0.0 }
    }
}
impl Plugin for Vinyl {
    plugin_basics!(VINYL_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr;
        self.dc = [DcBlock::new(sr); 2];
    }
    fn reset(&mut self) {
        self.dc.iter_mut().for_each(DcBlock::reset);
        self.click = [0.0; 2];
        self.click_lp = [0.0; 2];
        self.turning = 0.0;
        for b in self.band.iter_mut() {
            b.reset();
        }
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let (nc, n) = io_size(io, frames);
        set2(&mut self.band, BP, self.p.g(1), 0.7, 0.0, self.sr);
        let tracing = self.p.g(0) / 100.0;
        let pinch = self.p.g(2) / 100.0;
        // up to ~40 clicks a second at full density
        let chance = self.p.g(3) / 100.0 * 40.0 / self.sr;
        let cvol = db_to_gain(self.p.g(4));
        let wet = self.p.g(5) / 100.0;
        let decay = (-1.0 / (0.0008 * self.sr)).exp();
        // (each click's edge rounded off alike at every sample rate - #1706)
        let round = 1.0 - 0.65f32.powf(48_000.0 / self.sr);
        // (it falls with the music within a fraction of a second: no crackle trailing on after
        // the sound has stopped)
        let fall = (-1.0 / (0.15 * self.sr)).exp();
        let rise = 1.0 - (-1.0 / (0.005 * self.sr)).exp();
        for i in 0..n {
            let level = (0..nc).fold(0f32, |m, c| m.max(io[c][i].abs()));
            if level > self.turning {
                self.turning += rise * (level - self.turning);
            } else {
                self.turning *= fall;
            }
            if (self.noise.bi() * 0.5 + 0.5) < chance && self.turning > 1e-3 {
                let a = self.noise.bi();
                self.click[0] = a;
                self.click[1] = a * (0.6 + 0.4 * self.noise.bi().abs());
            }
            for c in 0..nc {
                let x = io[c][i];
                let b = self.band[c].process_sample(x);
                // the stylus's uneven tracing (even harmonics), and "pinch" pulling the sides apart
                let t = b + tracing * 2.0 * b * b.abs();
                let pz = pinch * 1.5 * b * b * if c == 0 { 1.0 } else { -1.0 };
                self.click_lp[c] += round * (self.click[c] - self.click_lp[c]);
                self.click[c] *= decay;
                // full crackle from about -30 dB of music up; below that it fades out with it
                let amount = (self.turning / 0.03).min(1.0);
                let worn = self.dc[c].process(t - b + pz);
                let y = x + worn + self.click_lp[c] * cvol * amount * amount;
                io[c][i] = x * (1.0 - wet) + y * wet;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #610: the Drum Bus's fixed Crunch and Boom filters follow the sample rate.
    #[test]
    fn drum_bus_fixed_filters_follow_the_sample_rate() {
        for sr in [44100.0f32, 96000.0] {
            let mut d = DrumBus::new();
            d.prepare(sr, 512, 2);
            let (mut hp, mut lp) = (bq(HP, 2000.0, 0.707, 0.0, 48000.0), bq(LP, 120.0, 0.707, 0.0, 48000.0));
            set2(&mut hp, HP, 2000.0, 0.707, 0.0, sr);
            set2(&mut lp, LP, 120.0, 0.707, 0.0, sr);
            assert_eq!(format!("{:?}", d.crunch_hp), format!("{hp:?}"), "Crunch high-pass at {sr}");
            assert_eq!(format!("{:?}", d.boom_in), format!("{lp:?}"), "Boom low-pass at {sr}");
        }
    }

    fn run(p: &mut dyn Plugin, input: f32) -> Vec<Vec<f32>> {
        p.prepare(48000.0, 512, 2);
        let mut io = vec![vec![0.0f32; 512]; 2];
        for k in 0..8 {
            for c in io.iter_mut() {
                for (i, v) in c.iter_mut().enumerate() {
                    *v = input * ((i + k * 512) as f32 * 0.05).sin();
                }
            }
            p.process(&mut io, 512);
        }
        io
    }

    #[test]
    fn vinyl_crackles_only_under_sound() {
        let mut v = Vinyl::new();
        v.set_param("crackle", 100.0);
        v.set_param("crackle_vol", 0.0);
        // silence in: silence out, however long
        let out = run(&mut v, 0.0);
        assert!(out.iter().flatten().all(|s| s.abs() < 1e-6));
        // sound in: the crackle joins it
        let mut v = Vinyl::new();
        v.set_param("crackle", 100.0);
        v.set_param("crackle_vol", 0.0);
        let out = run(&mut v, 0.3);
        assert!(out.iter().flatten().any(|s| s.abs() > 1e-3));
        // the faint remains of a stopped synth (about -80 dB): no audible crackle on top
        let mut v = Vinyl::new();
        v.set_param("crackle", 100.0);
        v.set_param("crackle_vol", 0.0);
        v.set_param("tracing", 0.0);
        let out = run(&mut v, 1e-4);
        assert!(out.iter().flatten().all(|s| s.abs() < 1e-3), "crackle on a near-silent input");
    }

    #[test]
    fn every_new_effect_stays_finite_and_bounded() {
        let mut all: Vec<Box<dyn Plugin>> = vec![
            Box::new(EqThree::new()),
            Box::new(Overdrive::new()),
            Box::new(Pedal::new()),
            Box::new(AmpSim::new()),
            Box::new(TubeDrive::new()),
            Box::new(DrumBus::new()),
            Box::new(Resonators::new()),
            Box::new(Erode::new()),
            Box::new(Vinyl::new()),
        ];
        for p in all.iter_mut() {
            for &(id, v) in &[("drive", 100.0f32), ("gain", 100.0), ("decay", 100.0), ("amount", 100.0), ("boom", 100.0)] {
                p.set_param(id, v);
            }
            let out = run(p.as_mut(), 0.9);
            for c in &out {
                for v in c {
                    assert!(v.is_finite() && v.abs() < 8.0, "{} gave {v}", p.info().name);
                }
            }
        }
    }

    #[test]
    fn three_band_eq_with_every_band_on_passes_the_signal() {
        let mut eq = EqThree::new();
        let out = run(&mut eq, 0.5);
        let peak = out[0].iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.3 && peak < 0.7, "peak {peak}");
        // killing all three bands silences it
        for id in ["low_on", "mid_on", "high_on"] {
            eq.set_param(id, 0.0);
        }
        let out = run(&mut eq, 0.5);
        assert!(out[0].iter().all(|v| v.abs() < 1e-6));
    }
}

/// Fix group 7: no offset left by lopsided drive curves (#129, #137), and a snare partial with
/// no click each cycle (#135).
#[cfg(test)]
mod offset_tests {
    /// The mean (DC) and the peak of each channel over the last half second of two seconds of
    /// `input` through `id` with `set`.
    fn dc_of(id: &str, set: &[(&str, f32)], input: impl Fn(usize) -> f32) -> Vec<(f32, f32)> {
        let mut p = crate::fx::create(id).expect(id);
        p.prepare(48_000.0, 512, 2);
        for (k, v) in set {
            assert!(p.set_param(k, *v), "{id} {k}");
        }
        let mut sums = [(0.0f64, 0.0f32); 2];
        for b in 0..(96_000 / 512) {
            let mut io: Vec<Vec<f32>> = (0..2).map(|_| (0..512).map(|i| input(b * 512 + i)).collect()).collect();
            p.process(&mut io, 512);
            if b * 512 >= 72_000 {
                for c in 0..2 {
                    sums[c].0 += io[c].iter().map(|&v| v as f64).sum::<f64>();
                    sums[c].1 = io[c].iter().fold(sums[c].1, |m, v| m.max(v.abs()));
                }
            }
        }
        let n = (96_000 / 512 - 72_000usize.div_ceil(512)) * 512;
        sums.iter().map(|&(s, pk)| ((s / n as f64) as f32, pk)).collect()
    }

    fn sine(i: usize) -> f32 {
        (i as f32 * std::f32::consts::TAU * 220.0 / 48_000.0).sin() * 0.5
    }

    #[test]
    fn drives_leave_no_offset() {
        // Multi Drive's Rectify, on silence and on a tone (#129)
        for (what, input) in [("silence", (|_| 0.0) as fn(usize) -> f32), ("a tone", sine)] {
            let got = dc_of("multi_drive", &[("routing", 0.0), ("shape1", 4.0)], input);
            assert!(got.iter().all(|(dc, _)| dc.abs() < 1e-3), "Rectify on {what}: {got:?}");
        }
        // Pedal's Overdrive, Tube Drive with Bias, Vinyl's Pinch (#137)
        let cases: [(&str, &[(&str, f32)]); 3] = [
            ("pedal", &[("type", 0.0), ("gain", 100.0)]),
            ("tube_drive", &[("drive", 24.0), ("bias", 100.0)]),
            ("vinyl", &[("pinch", 100.0), ("tracing", 0.0), ("crackle", 0.0)]),
        ];
        for (id, set) in cases {
            let got = dc_of(id, set, sine);
            assert!(got.iter().all(|(dc, pk)| *pk > 0.01 && dc.abs() < 2e-3 * pk), "{id}: {got:?}");
        }
    }

    /// The Snare Synth's tone (no noise) moves smoothly: no jump each time a cycle wraps (#135).
    #[test]
    fn the_snare_tone_has_no_click_each_cycle() {
        let mut p = crate::fx::create("snare_synth").expect("snare");
        p.prepare(48_000.0, 512, 2);
        p.set_param("snap", 0.0);
        p.note_on(0, 60, 127);
        let mut out = vec![];
        for _ in 0..4 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            p.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let step = crate::dsp_common::test_util::largest(out.windows(2).skip(1).map(|w| w[1] - w[0]));
        assert!(peak > 0.01 && step < 0.2 * peak, "largest step {step} of a peak {peak}");
    }
}

/// Amounts that were counted in samples are as far at every sample rate (#1789).
#[cfg(test)]
mod rate_tests {
    use crate::dsp_common::test_util::{rms, run_at, sine};

    /// How much `set` changes a tone of `hz` through `id` at `sr`, as a part of it.
    fn change(id: &str, hz: f32, sr: f32, still: &[(&str, f32)], set: &[(&str, f32)]) -> f32 {
        let run = |more: &[(&str, f32)]| {
            let mut p = crate::fx::create(id).unwrap();
            for (k, v) in still.iter().chain(more) {
                assert!(p.set_param(k, *v), "{k}");
            }
            run_at(&mut *p, sr, &sine(hz, sr, (sr * 1.5) as usize)).split_off((sr * 0.5) as usize)
        };
        let (a, b) = (run(&[]), run(set));
        rms(&a.iter().zip(&b).map(|(a, b)| a - b).collect::<Vec<_>>()) / rms(&a)
    }

    #[test]
    fn a_wobble_is_as_wide_at_every_rate() {
        for (id, hz, still, set) in [
            ("erode", 300.0, &[("mode", 2.0), ("freq", 120.0)][..], &[("amount", 100.0)][..]),
            ("dual_reverb", 150.0, &[("modulation", 0.0), ("mix", 100.0), ("early", 0.0)][..], &[("modulation", 100.0)][..]),
        ] {
            let want = change(id, hz, 48_000.0, still, set);
            assert!(want > 0.05, "{id}: {want}");
            for sr in [44_100.0, 96_000.0, 192_000.0] {
                let got = change(id, hz, sr, still, set);
                assert!((got / want - 1.0).abs() < 0.12, "{id} {still:?} at {sr}: {got} against {want}");
            }
        }
        // (Erode's Noise and Wide Noise: how much of what comes out isn't the tone that went in)
        for mode in [0.0, 1.0] {
            let shaken = |sr: f32| {
                let mut p = crate::fx::create("erode").unwrap();
                for (k, v) in [("mode", mode), ("freq", 1_000.0), ("amount", 100.0)] {
                    assert!(p.set_param(k, v), "{k}");
                }
                let y = run_at(&mut *p, sr, &sine(300.0, sr, (sr * 1.5) as usize)).split_off((sr * 0.5) as usize);
                (1.0 - crate::dsp_common::test_util::part_at(&y, 300.0, sr).powi(2) / 2.0 / rms(&y).powi(2)).max(0.0).sqrt()
            };
            let want = shaken(48_000.0);
            assert!(want > 0.03, "{want}");
            for sr in [44_100.0, 96_000.0, 192_000.0] {
                assert!((shaken(sr) / want - 1.0).abs() < 0.12, "mode {mode} at {sr}: {} against {want}", shaken(sr));
            }
        }
    }
}
