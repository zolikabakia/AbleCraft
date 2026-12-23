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
/// the device's parameters.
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
}

impl CraftFx {
    pub fn new(info: &'static PluginInfo, effect: &'static str, map: fn(&Params, &mut dyn AudioEffect)) -> Self {
        Self { p: Params::new(info), effect, fx: None, map, dirty: true, key: [Vec::new(), Vec::new()], key_n: 0, offline: false, make: craft_audio_dsp::create_effect }
    }
}

impl Plugin for CraftFx {
    fn info(&self) -> &'static PluginInfo {
        self.p.info
    }
    fn prepare(&mut self, sample_rate: f32, max_block: usize, _channels: usize) {
        // (made here, on the screen's side: the craft effect sizes all its buffers when made)
        self.fx = (self.make)(self.effect, sample_rate, 2);
        // (the device's settings from the first sample: set and snapped, not glided to from the
        // craft effect's own defaults - a Gain at -96 dB opened with ~20 ms at full level - #968)
        if let Some(fx) = self.fx.as_mut() {
            fx.set_offline(self.offline);
            (self.map)(&self.p, fx.as_mut());
            fx.reset();
        }
        self.dirty = false;
        if self.fx.as_ref().is_some_and(|f| f.key_channels() > 0) {
            let room = max_block.max(crate::engine::CHUNK);
            self.key = [vec![0.0; room], vec![0.0; room]];
        }
        self.key_n = 0;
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
        if let Some(fx) = self.fx.as_mut() {
            fx.set_offline(offline);
        }
    }
    fn reset(&mut self) {
        if let Some(fx) = self.fx.as_mut() {
            // (settings changed since are taken first, so the reset snaps to them - #968)
            if self.dirty {
                (self.map)(&self.p, fx.as_mut());
                self.dirty = false;
            }
            fx.reset();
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
        let Some(fx) = self.fx.as_mut() else { return };
        if self.dirty {
            (self.map)(&self.p, fx.as_mut());
            self.dirty = false;
        }
        let (nc, n) = io_size(io, frames);
        // (the key handed over for this block, if it covers it: the effect listens to it)
        let keyed = std::mem::take(&mut self.key_n) >= n && n > 0;
        let key: [&[f32]; 2] = [&self.key[0][..if keyed { n } else { 0 }], &self.key[1][..if keyed { n } else { 0 }]];
        // (planar slices over the block, no memory asked for)
        match nc {
            0 => {}
            1 => fx.process_keyed(&mut [&mut io[0][..n]], &key),
            _ => {
                let (l, r) = io.split_at_mut(1);
                fx.process_keyed(&mut [&mut l[0][..n], &mut r[0][..n]], &key);
            }
        }
    }
    fn latency(&self) -> usize {
        self.fx.as_ref().map_or(0, |f| f.latency())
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
    CraftFx::new(&soundcraft_dsp::plugins::dynamics::GATE_INFO, "gate", |p, fx| {
        for id in ["threshold", "ratio", "range", "attack", "hold", "release"] {
            fx.set_param(id, p.get(id).unwrap_or(0.0));
        }
    })
}

// ------------------------------------------------------------------ Maximizer

/// The Maximizer on craft-libs' maximizer: the same three controls (Threshold, Ceiling, Release)
/// under the same ids; its look-ahead is the latency Delay Compensation sees.
pub fn maximizer() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::dynamics::MAX_INFO, "maximizer", |p, fx| {
        for id in ["threshold", "ceiling", "release"] {
            fx.set_param(id, p.get(id).unwrap_or(0.0));
        }
    })
}

// ------------------------------------------------------------------ Ring Mod

/// The Ring Mod (kept for older Sets) on craft-libs' ring modulator: the same seven controls
/// under the same ids (Effect, Frequency, Resonance, Mod Source, Mod Rate, Mod Depth, Mix).
pub fn ring_mod() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::modulation::RING_INFO, "ring_mod", |p, fx| {
        for id in ["effect", "frequency", "resonance", "mod_source", "mod_rate", "mod_depth", "mix"] {
            fx.set_param(id, p.get(id).unwrap_or(0.0));
        }
    })
}

// ------------------------------------------------------------------ Signal Generator

/// The Signal Generator (kept for older Sets) on craft-libs' signal generator: the same three
/// controls under the same ids and choices (Waveform: Sine, Square, Saw, Triangle, White Noise,
/// Pink Noise; Frequency; Level).
pub fn signal_generator() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::utility::GEN_INFO, "signal_generator", |p, fx| {
        for id in ["waveform", "freq", "level"] {
            fx.set_param(id, p.get(id).unwrap_or(0.0));
        }
    })
}

// ------------------------------------------------------------------ Gain

/// The Gain device (kept for older Sets) on craft-libs' amplify: the same control and range
/// (Gain, -96 to +24 dB; the bottom is silence).
pub fn gain() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::utility::GAIN_INFO, "amplify", |p, fx| {
        fx.set_param("gain", p.get("gain").unwrap_or(0.0));
    })
}

/// The Dither on craft-libs' dither: the same controls (Bit Depth 16/20/24, Noise Shaping).
pub fn dither() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::utility::DITHER_INFO, "dither", |p, fx| {
        for id in ["bits", "noise_shaping"] {
            fx.set_param(id, p.get(id).unwrap_or(0.0));
        }
    })
}

/// The Invert (no controls) on craft-libs' invert, flipping all channels.
pub fn invert() -> CraftFx {
    CraftFx::new(&soundcraft_dsp::plugins::utility::INVERT_INFO, "invert", |_, fx| {
        fx.set_param("channels", 0.0); // All
    })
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
        let loudest = io.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(loudest < 1e-6, "silent from the first sample: {loudest}");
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
