//! Utilities: Time Shift and DC Offset Removal, and the parameters of Gain, Trim, Invert, Signal
//! Generator and Dither, whose sound runs on craft-libs (AbleCraft's src/craftfx.rs; their old
//! implementations were taken out - #983).

use crate::params::{Params, choice, lin, log, param_plumbing, toggle};
use crate::util::{DcBlocker, DelayLine, frames_in, ms_to_samples, sane_channels, sane_sr};
use crate::{Category, ParamInfo, Plugin, PluginInfo, Unit};

/// Gain parameter floor that means "-inf".
const OFF_DB: f32 = -96.0;

// ---------------------------------------------------------------------------------------------

const MAX_SHIFT_MS: f32 = 1000.0;
const MAX_SHIFT_SAMPLES: f32 = 10_000.0;
const XFADE: usize = 256;

static SHIFT_PARAMS: [ParamInfo; 2] =
    [lin("delay_ms", "Delay", 0.0, MAX_SHIFT_MS, 0.0, Unit::Ms), lin("delay_samples", "Samples", 0.0, MAX_SHIFT_SAMPLES, 0.0, Unit::None)];

pub static SHIFT_INFO: PluginInfo = PluginInfo {
    id: "time_shift",
    name: "Time Shift",
    short_name: "TShift",
    category: Category::Other,
    params: &SHIFT_PARAMS,
    is_instrument: false,
    audiosuite: false,
};

/// Delays the signal by `delay_ms + delay_samples`; changes crossfade between taps (no clicks).
pub struct TimeShift {
    p: Params,
    sr: f32,
    lines: Vec<DelayLine>,
    cur: usize,
    target: usize,
    fade: usize,
}

impl Default for TimeShift {
    fn default() -> Self {
        Self::new()
    }
}

impl TimeShift {
    pub fn new() -> Self {
        Self { p: Params::new(&SHIFT_PARAMS), sr: 48_000.0, lines: Vec::new(), cur: 0, target: 0, fade: 0 }
    }

    fn delay_samples(&self) -> usize {
        let max = self.lines.first().map(|l| l.max_delay() as usize).unwrap_or(1).saturating_sub(2);
        ((ms_to_samples(self.p.v(0), self.sr) + self.p.v(1).max(0.0)).round() as usize).min(max)
    }

    fn update(&mut self) {
        let d = self.delay_samples();
        if d != self.target {
            if self.fade == 0 {
                self.fade = XFADE;
            }
            self.target = d;
        }
    }
}

impl Plugin for TimeShift {
    param_plumbing!(SHIFT_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.sr = sane_sr(sample_rate);
        let max = (ms_to_samples(MAX_SHIFT_MS, self.sr) + MAX_SHIFT_SAMPLES) as usize + 8;
        self.lines = (0..sane_channels(channels))
            .map(|_| {
                let mut d = DelayLine::default();
                d.allocate(max);
                d
            })
            .collect();
        self.reset();
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.target = self.delay_samples();
        self.cur = self.target;
        self.fade = 0;
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.lines.len().min(io.len());
        let frames = frames_in(io, frames, ch);
        for n in 0..frames {
            let t = if self.fade > 0 { 1.0 - self.fade as f32 / XFADE as f32 } else { 1.0 };
            for c in 0..ch {
                let (Some(buf), Some(line)) = (io.get_mut(c), self.lines.get_mut(c)) else { continue };
                let Some(x) = buf.get_mut(n) else { continue };
                line.push(if x.is_finite() { *x } else { 0.0 });
                let new = line.tap(self.target + 1);
                *x = if self.fade > 0 { line.tap(self.cur + 1) * (1.0 - t) + new * t } else { new };
            }
            if self.fade > 0 {
                self.fade -= 1;
                if self.fade == 0 {
                    self.cur = self.target;
                }
            }
        }
    }

    fn tail_samples(&self) -> usize {
        self.target
    }
}

// ---------------------------------------------------------------------------------------------

static GAIN_PARAMS: [ParamInfo; 1] = [lin("gain", "Gain", OFF_DB, 24.0, 0.0, Unit::Db)];

pub static GAIN_INFO: PluginInfo = PluginInfo {
    id: "gain",
    name: "Gain",
    short_name: "Gain",
    category: Category::Other,
    params: &GAIN_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

// ---------------------------------------------------------------------------------------------

static TRIM_PARAMS: [ParamInfo; 2] = [lin("gain", "Trim", OFF_DB, 12.0, 0.0, Unit::Db), toggle("invert", "Phase Invert", false)];

pub static TRIM_INFO: PluginInfo = PluginInfo {
    id: "trim",
    name: "Trim",
    short_name: "Trim",
    category: Category::Other,
    params: &TRIM_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

// ---------------------------------------------------------------------------------------------

pub static INVERT_INFO: PluginInfo =
    PluginInfo { id: "invert", name: "Invert", short_name: "Invert", category: Category::Other, params: &[], is_instrument: false, audiosuite: true };

// ---------------------------------------------------------------------------------------------

static DC_PARAMS: [ParamInfo; 1] = [log("cutoff", "Cutoff", 1.0, 40.0, 5.0, Unit::Hz)];

pub static DC_INFO: PluginInfo = PluginInfo {
    id: "dc_offset_removal",
    name: "DC Offset Removal",
    short_name: "DC Rmv",
    category: Category::Other,
    params: &DC_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

/// One-pole DC-blocking high-pass.
pub struct DcRemoval {
    p: Params,
    sr: f32,
    f: Vec<DcBlocker>,
}

impl Default for DcRemoval {
    fn default() -> Self {
        Self::new()
    }
}

impl DcRemoval {
    pub fn new() -> Self {
        Self { p: Params::new(&DC_PARAMS), sr: 48_000.0, f: Vec::new() }
    }

    fn update(&mut self) {
        let (fc, sr) = (self.p.v(0), self.sr);
        self.f.iter_mut().for_each(|f| f.set_cutoff(fc, sr));
    }
}

impl Plugin for DcRemoval {
    param_plumbing!(DC_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.sr = sane_sr(sample_rate);
        self.f = vec![DcBlocker::new(self.p.v(0), self.sr); sane_channels(channels)];
    }

    fn reset(&mut self) {
        self.f.iter_mut().for_each(DcBlocker::reset);
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.f.len().min(io.len());
        let frames = frames_in(io, frames, ch);
        for (b, f) in io.iter_mut().zip(self.f.iter_mut()) {
            for x in b.iter_mut().take(frames) {
                *x = f.process(if x.is_finite() { *x } else { 0.0 });
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------

const WAVE_NAMES: &[&str] = &["Sine", "Square", "Saw", "Triangle", "White Noise", "Pink Noise"];

static GEN_PARAMS: [ParamInfo; 3] = [
    choice("waveform", "Waveform", WAVE_NAMES, 0),
    log("freq", "Frequency", 20.0, 20000.0, 1000.0, Unit::Hz),
    lin("level", "Level", OFF_DB, 0.0, -20.0, Unit::Db),
];

pub static GEN_INFO: PluginInfo = PluginInfo {
    id: "signal_generator",
    name: "Signal Generator",
    short_name: "SigGen",
    category: Category::Other,
    params: &GEN_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

// ---------------------------------------------------------------------------------------------

static DITHER_PARAMS: [ParamInfo; 2] = [choice("bits", "Bit Depth", &["16", "20", "24"], 0), toggle("noise_shaping", "Noise Shaping", false)];

pub static DITHER_INFO: PluginInfo = PluginInfo {
    id: "dither",
    name: "Dither",
    short_name: "Dither",
    category: Category::Dither,
    params: &DITHER_PARAMS,
    is_instrument: false,
    audiosuite: true,
};
