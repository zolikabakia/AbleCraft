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
}

impl CraftFx {
    pub fn new(info: &'static PluginInfo, effect: &'static str, map: fn(&Params, &mut dyn AudioEffect)) -> Self {
        Self { p: Params::new(info), effect, fx: None, map, dirty: true }
    }
}

impl Plugin for CraftFx {
    fn info(&self) -> &'static PluginInfo {
        self.p.info
    }
    fn prepare(&mut self, sample_rate: f32, _max_block: usize, _channels: usize) {
        // (made here, on the screen's side: the craft effect sizes all its buffers when made)
        self.fx = craft_audio_dsp::create_effect(self.effect, sample_rate, 2);
        self.dirty = true;
    }
    fn set_offline(&mut self, offline: bool) {
        if let Some(fx) = self.fx.as_mut() {
            fx.set_offline(offline);
        }
    }
    fn reset(&mut self) {
        if let Some(fx) = self.fx.as_mut() {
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
        // (planar slices over the block, no memory asked for)
        match nc {
            0 => {}
            1 => fx.process(&mut [&mut io[0][..n]]),
            _ => {
                let (l, r) = io.split_at_mut(1);
                fx.process(&mut [&mut l[0][..n], &mut r[0][..n]]);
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
