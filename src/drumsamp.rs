//! One-Shot Sampler: one sample played as a one-shot drum hit - every note plays it through to its
//! end (or its decay), pitched from Root Key, with a pitch envelope for drops and zaps, one of
//! several playback effects, a low-pass filter and velocity. Designed and named by AbleCraft.

use crate::dsp_common::plugin_basics;
use crate::fx::{Params, choice, lin, log};
use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, SampleSource, Unit, db_to_gain};
use std::sync::Arc;

/// The playback effects.
pub const DS_EFFECTS: &[&str] = &["None", "FM", "Ring Mod", "Noise", "Sub Tone", "Crush"];

static DS_PARAMS: [ParamInfo; 15] = [
    lin("start", "Start", 0.0, 100.0, 0.0, Unit::Percent),
    lin("length", "Length", 1.0, 100.0, 100.0, Unit::Percent),
    lin("transpose", "Transpose", -48.0, 48.0, 0.0, Unit::Semitones),
    lin("root", "Root Key", 0.0, 127.0, 60.0, Unit::None),
    lin("pitch_env", "Pitch Env", -48.0, 48.0, 0.0, Unit::Semitones),
    log("pitch_decay", "Pitch Decay", 1.0, 2000.0, 60.0, Unit::Ms),
    choice("effect", "Effect", DS_EFFECTS, 0),
    lin("fx_amount", "Effect Amount", 0.0, 100.0, 0.0, Unit::Percent),
    log("fx_freq", "Effect Freq", 20.0, 8000.0, 440.0, Unit::Hz),
    log("attack", "Attack", 0.1, 200.0, 0.5, Unit::Ms),
    log("decay", "Decay", 10.0, 10000.0, 10000.0, Unit::Ms),
    log("cutoff", "Filter", 40.0, 20000.0, 20000.0, Unit::Hz),
    lin("res", "Resonance", 0.0, 100.0, 10.0, Unit::Percent),
    lin("vel_vol", "Vel > Vol", 0.0, 100.0, 60.0, Unit::Percent),
    lin("level", "Level", -36.0, 6.0, -3.0, Unit::Db),
];
pub static DS_INFO: PluginInfo = PluginInfo { id: "drum_sampler", name: "One-Shot Sampler", short_name: "One-Shot", category: Category::Instrument, params: &DS_PARAMS, is_instrument: true, audiosuite: false };

const VOICES: usize = 8;
/// The most hits queued in one block (room reserved up front).
const EVENTS_MAX: usize = 256;

#[derive(Clone, Copy, Default)]
struct Voice {
    on: bool,
    note: u8,
    vel: f32,
    /// where in the sample (frames), the end, seconds since the hit, the effect's phase
    pos: f64,
    end: f64,
    t: f32,
    ph: f32,
    /// the amplitude and pitch envelopes
    amp: f32,
    pitch: f32,
    rising: bool,
    /// Stop: fading out over about 10 ms
    stopping: bool,
}

pub struct DrumSampler {
    p: Params,
    sr: f32,
    sample: Option<Arc<dyn SampleSource>>,
    v: [Voice; VOICES],
    filt: [Biquad; 2],
    rng: crate::dsp_common::Rng,
    events: Vec<(usize, u8, u8)>,
}

impl DrumSampler {
    pub fn new() -> Self {
        let f = Biquad::design(FilterType::LowPass, 20000.0, 0.7, 0.0, 48000.0);
        Self { p: Params::new(&DS_INFO), sr: 48000.0, sample: None, v: [Voice::default(); VOICES], filt: [f, f], rng: crate::dsp_common::Rng(0x9e37_79b9), events: Vec::with_capacity(EVENTS_MAX) }
    }
    fn g(&self, id: &str) -> f32 {
        self.p.get(id).unwrap_or(0.0)
    }
    fn hit(&mut self, note: u8, vel: u8) {
        let Some(src) = self.sample.as_ref() else { return };
        let frames = src.frames() as f64;
        let start = (self.g("start") / 100.0) as f64 * frames;
        let end = (start + (self.g("length") / 100.0) as f64 * frames).min(frames - 1.0);
        // a free voice, else the oldest
        let k = self.v.iter().position(|v| !v.on).unwrap_or_else(|| (0..VOICES).max_by(|a, b| self.v[*a].t.total_cmp(&self.v[*b].t)).unwrap_or(0));
        self.v[k] = Voice { on: true, note, vel: vel as f32 / 127.0, pos: start, end, t: 0.0, ph: 0.0, amp: 0.0, pitch: 1.0, rising: true, stopping: false };
    }
}

impl Default for DrumSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for DrumSampler {
    plugin_basics!(DS_INFO);
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr.max(1.0);
    }
    fn reset(&mut self) {
        self.v = [Voice::default(); VOICES];
        self.events.clear();
        self.filt.iter_mut().for_each(Biquad::reset);
    }
    fn set_sample(&mut self, sample: Option<Arc<dyn SampleSource>>) -> bool {
        self.sample = sample;
        self.v = [Voice::default(); VOICES];
        true
    }
    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        // (within the room reserved: past it in one block, hits are dropped rather than the
        // list grown on the audio thread - #235)
        if self.events.len() < EVENTS_MAX {
            self.events.push((offset, note, velocity.max(1)));
        }
    }
    // one-shot: a hit plays through whatever the key does
    fn note_off(&mut self, _offset: usize, _note: u8) {}
    fn all_notes_off(&mut self) {
        // (stopping lets the hits fade out fast instead of cutting them: see `stopping`)
        for v in self.v.iter_mut() {
            v.stopping = true;
        }
    }
    /// All Sound Off and All Notes Off: every hit fades out at once, those waiting in this block
    /// not begun (#1451).
    fn midi(&mut self, offset: usize, msg: [u8; 3]) {
        if matches!((msg[0] & 0xF0, msg[1]), (0xB0, 120 | 123)) {
            self.events.retain(|e| e.0 > offset);
            self.all_notes_off();
        }
    }
    fn tail_samples(&self) -> usize {
        (self.g("decay") * 0.001 * self.sr * 8.0) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let n = io.iter().map(|c| c.len()).min().unwrap_or(0).min(frames);
        for c in io.iter_mut() {
            c[..n].fill(0.0);
        }
        let mut evs = std::mem::take(&mut self.events);
        evs.sort_by_key(|e| e.0);
        let Some(src) = self.sample.clone() else {
            evs.clear();
            self.events = evs;
            return;
        };
        let ch0 = src.channel(0).unwrap_or(&[]);
        let ch1 = src.channel(1).unwrap_or(ch0);
        if ch0.len() < 4 {
            evs.clear();
            self.events = evs;
            return;
        }
        let sr = self.sr;
        let isr = 1.0 / sr;
        let ratio = src.sample_rate().max(1.0) as f64 / sr as f64;
        let root = self.g("root").round();
        let transpose = self.g("transpose");
        let penv = self.g("pitch_env");
        let pk = (-isr / (self.g("pitch_decay") * 0.001).max(1e-4)).exp();
        let effect = self.g("effect") as usize;
        let amt = self.g("fx_amount") / 100.0;
        let ffreq = self.g("fx_freq");
        let att = 1.0 / (self.g("attack") * 0.001 * sr).max(1.0);
        let dk = (-isr / (self.g("decay") * 0.001).max(1e-4)).exp();
        // (Stop's fade: down 80 dB in about 10 ms)
        let stop_k = (-isr / 0.00115f32).exp();
        let vel_vol = self.g("vel_vol") / 100.0;
        let level = db_to_gain(self.g("level"));
        let q = 0.6 + (self.g("res") / 100.0).powi(2) * 8.0;
        let cut = self.g("cutoff").min(sr * 0.45);
        for f in self.filt.iter_mut() {
            f.set(FilterType::LowPass, cut, q, 0.0, sr);
        }
        let mut k = 0;
        for i in 0..n {
            while k < evs.len() && evs[k].0 <= i {
                let (_, note, vel) = evs[k];
                self.hit(note, vel);
                k += 1;
            }
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for vi in 0..VOICES {
                if !self.v[vi].on {
                    continue;
                }
                let nz = if effect == 3 { self.rng.bi() } else { 0.0 };
                let x = &mut self.v[vi];
                // the envelope: a short rise, then the decay
                // (a hit stopped in its attack rises no more: the rise and the stop's fade met at a
                // level that held until the sample ended - #714)
                if x.stopping {
                    x.rising = false;
                }
                if x.rising {
                    x.amp += att;
                    if x.amp >= 1.0 {
                        x.amp = 1.0;
                        x.rising = false;
                    }
                } else {
                    x.amp *= dk;
                }
                // Stop: a fade of about 10 ms, then the hit ends - not a cut to nothing
                if x.stopping {
                    x.amp *= stop_k;
                    if x.amp < 1e-4 {
                        x.on = false;
                        continue;
                    }
                }
                // the read position, Pitch Env falling to nothing from its start
                let semis = x.note as f32 - root + transpose + penv * x.pitch;
                x.pitch *= pk;
                let step = crate::inst::fexp(semis * (std::f32::consts::LN_2 / 12.0)) as f64 * ratio;
                // FM: the read position wobbled at Effect Freq
                let read = if effect == 1 { x.pos + (crate::inst::sin_t(x.ph) * amt * 0.002 * sr) as f64 * ratio } else { x.pos };
                let p = read.clamp(0.0, (ch0.len() - 2) as f64);
                let i0 = p as usize;
                let fr = (p - i0 as f64) as f32;
                let mut sl = ch0[i0] + (ch0[i0 + 1] - ch0[i0]) * fr;
                let mut sr_ = ch1.get(i0).copied().unwrap_or(sl) + (ch1.get(i0 + 1).copied().unwrap_or(sl) - ch1.get(i0).copied().unwrap_or(sl)) * fr;
                match effect {
                    // ring modulation: the hit times a sine at Effect Freq
                    2 => {
                        let m = 1.0 - amt + amt * crate::inst::sin_t(x.ph);
                        sl *= m;
                        sr_ *= m;
                    }
                    // noise riding on the hit's own envelope
                    3 => {
                        sl += nz * amt * 0.5;
                        sr_ += nz * amt * 0.5;
                    }
                    // a sine at Effect Freq under the hit
                    4 => {
                        let s = crate::inst::sin_t(x.ph) * amt * 0.7;
                        sl += s;
                        sr_ += s;
                    }
                    // fewer bits: from 16 down to 2
                    5 => {
                        let steps = 2f32.powf(16.0 - amt * 14.0);
                        sl = (sl * steps).round() / steps;
                        sr_ = (sr_ * steps).round() / steps;
                    }
                    _ => {}
                }
                x.ph = crate::inst::fr(x.ph + ffreq * isr);
                let g = x.amp * (1.0 - vel_vol + vel_vol * x.vel);
                l += sl * g;
                r += sr_ * g;
                x.pos += step;
                x.t += isr;
                if x.pos >= x.end || (x.t > 0.01 && x.amp < 1e-4) {
                    x.on = false;
                }
            }
            io[0][i] = self.filt[0].process_sample(l * level);
            if io.len() > 1 {
                io[1][i] = self.filt[1].process_sample(r * level);
            }
        }
        while k < evs.len() {
            let (_, note, vel) = evs[k];
            self.hit(note, vel);
            k += 1;
        }
        evs.clear();
        self.events = evs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Buf(Vec<Vec<f32>>);
    impl SampleSource for Buf {
        fn sample_rate(&self) -> f32 {
            48_000.0
        }
        fn num_channels(&self) -> usize {
            self.0.len()
        }
        fn channel(&self, ch: usize) -> Option<&[f32]> {
            self.0.get(ch).map(|c| c.as_slice())
        }
    }

    /// Stop fades a long hit out over about 10 ms - no jump from full level to nothing (#242).
    #[test]
    fn stop_fades_a_hit_out() {
        let mut d = DrumSampler::new();
        d.prepare(48_000.0, 512, 2);
        let tone: Vec<f32> = (0..96_000).map(|i| (i as f32 * 60.0 / 48_000.0 * std::f32::consts::TAU).sin() * 0.8).collect();
        d.set_sample(Some(Arc::new(Buf(vec![tone.clone(), tone]))));
        d.set_param("decay", 4_000.0);
        d.note_on(0, 60, 127);
        let mut io = vec![vec![0.0f32; 512]; 2];
        d.process(&mut io, 512);
        d.all_notes_off();
        let mut out = vec![];
        for _ in 0..4 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            d.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        let jump = crate::dsp_common::test_util::largest(out.windows(2).map(|w| w[1] - w[0]));
        assert!(jump < 0.05, "no sudden step: {jump}");
        assert!(out[1_500..].iter().all(|x| x.abs() < 1e-3), "silent within about 30 ms");
    }

    /// Stop during a hit's attack fades it out too: with a slow attack it held at a level where
    /// the rise and the fade met, until the sample ended (#714).
    #[test]
    fn stop_in_the_attack_fades_the_hit_out() {
        let mut d = DrumSampler::new();
        d.prepare(48_000.0, 512, 2);
        let tone: Vec<f32> = (0..96_000).map(|i| (i as f32 * 60.0 / 48_000.0 * std::f32::consts::TAU).sin() * 0.8).collect();
        d.set_sample(Some(Arc::new(Buf(vec![tone.clone(), tone]))));
        d.set_param("decay", 4_000.0);
        d.set_param("attack", 200.0);
        d.note_on(0, 60, 127);
        let mut io = vec![vec![0.0f32; 512]; 2];
        d.process(&mut io, 512);
        d.all_notes_off();
        let mut last = 1.0f32;
        for _ in 0..8 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            d.process(&mut io, 512);
            last = crate::dsp_common::test_util::largest(&io[0]);
        }
        assert!(last < 1e-4, "silent soon after Stop: {last}");
    }

    fn play(set: &[(&str, f32)], note: u8) -> Vec<f32> {
        let mut d = DrumSampler::new();
        d.prepare(48_000.0, 512, 2);
        // a decaying 200 Hz tone, half a second
        let tone: Vec<f32> = (0..24_000).map(|i| (i as f32 * 200.0 / 48_000.0 * std::f32::consts::TAU).sin() * (-(i as f32) / 6000.0).exp()).collect();
        d.set_sample(Some(Arc::new(Buf(vec![tone.clone(), tone]))));
        for (k, v) in set {
            d.set_param(k, *v);
        }
        d.note_on(0, note, 127);
        let mut out = vec![];
        for _ in 0..60 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            d.process(&mut io, 512);
            // the key coming up changes nothing: one-shot
            d.note_off(0, note);
            out.extend_from_slice(&io[0]);
        }
        out
    }

    use crate::dsp_common::test_util::crossings;

    #[test]
    fn a_hit_plays_through_pitched_from_the_root_key() {
        let at_root = play(&[], 60);
        assert!(at_root[..4000].iter().any(|v| v.abs() > 0.3), "it sounds");
        // an octave up it plays twice as fast: about twice the crossings over its first part,
        // and it ends in half the time
        let up = play(&[], 72);
        let (a, b) = (crossings(&at_root[..4800]), crossings(&up[..4800]));
        assert!(b as f32 > a as f32 * 1.8, "{a} {b}");
        let last = |x: &[f32]| x.iter().rposition(|v| v.abs() > 1e-6).unwrap_or(0);
        assert!(last(&up) < last(&at_root) * 6 / 10);
        // the sample's end ends it (well before the 30 000 samples rendered)
        assert!(last(&at_root) < 24_500);
    }

    #[test]
    fn the_pitch_envelope_and_effects_change_the_hit() {
        let plain = play(&[], 60);
        // a downward pitch envelope starts higher: more crossings early on
        let drop = play(&[("pitch_env", 24.0), ("pitch_decay", 200.0)], 60);
        assert!(crossings(&drop[..2400]) > crossings(&plain[..2400]) + 5);
        // every effect at full amount changes the sound and stays bounded
        for e in 1..DS_EFFECTS.len() {
            let x = play(&[("effect", e as f32), ("fx_amount", 100.0), ("fx_freq", 1000.0)], 60);
            let diff: f32 = x.iter().zip(&plain).map(|(a, b)| (a - b).abs()).sum();
            assert!(diff > 1.0, "{} changes nothing", DS_EFFECTS[e]);
            assert!(x.iter().all(|v| v.is_finite() && v.abs() < 4.0));
        }
    }
}
