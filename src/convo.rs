//! Convolution Reverb (round 153): a real space, or the sound of a device, from an impulse
//! response - any audio file dropped on it (or loaded) - or, without one, a room AbleCraft
//! makes itself from its Decay. The sound is convolved with the response in blocks through
//! FFTs (uniformly partitioned, overlap-save), so even long responses cost little. The wet sound
//! comes one block (about 21 ms) late, folded into the predelay. AbleCraft's own design.

use crate::fx::{Params, lin, log};
use crate::fft::{Complex32, Fft, Scratch};
use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, SampleSource, Unit};
use std::sync::Arc;

static CONV_PARAMS: [ParamInfo; 5] = [
    log("decay", "Decay", 0.2, 8.0, 2.0, Unit::Seconds),
    lin("predelay", "Predelay", 0.0, 200.0, 10.0, Unit::Ms),
    log("lowcut", "Low Cut", 20.0, 1000.0, 80.0, Unit::Hz),
    log("highcut", "High Cut", 1000.0, 20000.0, 9000.0, Unit::Hz),
    lin("mix", "Dry/Wet", 0.0, 100.0, 30.0, Unit::Percent),
];
pub static CONV_INFO: PluginInfo = PluginInfo { id: "convolution", name: "Convolution Reverb", short_name: "Convolve", category: Category::Reverb, params: &CONV_PARAMS, is_instrument: false, audiosuite: false };

/// The block (and partition) length; the FFTs are twice this.
pub const BLOCK: usize = 1024;
/// The longest response used, in seconds.
const MAX_SECS: f32 = 10.0;

/// One channel's convolution: the response's partitions in the frequency domain, the delay
/// line of the input's spectra, and the blocks coming in and going out.
struct Lane {
    h: Vec<Vec<Complex32>>,
    fdl: Vec<Vec<Complex32>>,
    fdl_pos: usize,
    prev: Vec<f32>,
    acc: Vec<f32>,
    out: Vec<f32>,
}

pub struct Convolver {
    p: Params,
    sr: f32,
    src: Option<Arc<dyn SampleSource>>,
    fwd: Arc<Fft>,
    inv: Arc<Fft>,
    lanes: Vec<Lane>,
    pos: usize,
    /// what the response was built from: (decay, predelay, low cut, high cut, sample rate, a file?)
    built: (f32, f32, f32, f32, f32, bool),
    scratch: Vec<Complex32>,
    /// the two sides' summed spectra (bins 0..=BLOCK: a real sound's other half mirrors them)
    yl: Vec<Complex32>,
    yr: Vec<Complex32>,
    work: Scratch,
}

/// Bins kept per spectrum: a real signal's spectrum above the middle mirrors the half below.
const HALF: usize = BLOCK + 1;

impl Convolver {
    pub fn new() -> Self {
        let fwd = crate::fft::forward(BLOCK * 2);
        let inv = crate::fft::inverse(BLOCK * 2);
        let n = BLOCK * 2;
        let mut c = Self {
            p: Params::new(&CONV_INFO),
            sr: 48000.0,
            src: None,
            fwd,
            inv,
            lanes: vec![],
            pos: 0,
            built: (0.0, 0.0, 0.0, 0.0, 0.0, false),
            scratch: vec![Complex32::default(); n],
            yl: vec![Complex32::default(); HALF],
            yr: vec![Complex32::default(); HALF],
            work: Scratch::default(),
        };
        c.work = c.fwd.scratch();
        c.rebuild();
        c
    }

    fn key(&self) -> (f32, f32, f32, f32, f32, bool) {
        (self.p.g(0), self.p.g(1), self.p.g(2), self.p.g(3), self.sr, self.src.is_some())
    }

    /// The impulse response in use, per channel (two), at the running sample rate: the loaded
    /// file's (read at its own rate, stepped to ours), else the made room.
    pub fn response(&self) -> Vec<Vec<f32>> {
        let sr = self.sr;
        let max = (MAX_SECS * sr) as usize;
        let mut ch: Vec<Vec<f32>> = match &self.src {
            Some(s) if s.frames() > 0 => {
                let ratio = s.sample_rate().max(1.0) / sr;
                let frames = ((s.frames() as f32 / ratio) as usize).min(max);
                (0..s.num_channels().clamp(1, 2))
                    .map(|c| {
                        let d = s.channel(c).unwrap_or(&[]);
                        (0..frames)
                            .map(|i| {
                                let x = i as f32 * ratio;
                                let k = x as usize;
                                let f = x - k as f32;
                                d.get(k).copied().unwrap_or(0.0) * (1.0 - f) + d.get(k + 1).copied().unwrap_or(0.0) * f
                            })
                            .collect()
                    })
                    .collect()
            }
            _ => made_room(self.p.g(0), sr),
        };
        if ch.len() == 1 {
            ch.push(ch[0].clone());
        }
        // the predelay (less the block the convolution already waits), then the tone controls
        let pre = ((self.p.g(1) * 0.001 * sr) as usize).saturating_sub(BLOCK);
        for c in ch.iter_mut() {
            let mut v = vec![0.0; pre];
            v.extend_from_slice(c);
            v.truncate(max);
            let mut hp = Biquad::design(FilterType::HighPass, self.p.g(2), 0.707, 0.0, sr);
            let mut lp = Biquad::design(FilterType::LowPass, self.p.g(3).min(sr * 0.45), 0.707, 0.0, sr);
            for x in v.iter_mut() {
                *x = lp.process_sample(hp.process_sample(*x));
            }
            *c = v;
        }
        // as loud as the sound it is fed, whatever the response's own level
        let energy: f32 = ch.iter().map(|c| c.iter().map(|x| x * x).sum::<f32>()).sum::<f32>() / 2.0;
        let g = if energy > 1e-12 { 0.7 / energy.sqrt() } else { 0.0 };
        for c in ch.iter_mut() {
            c.iter_mut().for_each(|x| *x *= g);
        }
        ch
    }

    /// Builds the response's partitions (on the interface's thread: on loading a file or
    /// changing a control that shapes the response).
    fn rebuild(&mut self) {
        let ir = self.response();
        let n = BLOCK * 2;
        let parts = ir.iter().map(|c| c.len()).max().unwrap_or(0).div_ceil(BLOCK).max(1);
        self.lanes = ir
            .iter()
            .map(|c| {
                // (the partitions transformed side by side over the processor's cores)
                let ks: Vec<usize> = (0..parts).collect();
                let fwd = &self.fwd;
                let h: Vec<Vec<Complex32>> = crate::par::map(&ks, |&k| {
                    let mut buf = vec![Complex32::default(); n];
                    for (i, b) in buf.iter_mut().take(BLOCK).enumerate() {
                        b.re = c.get(k * BLOCK + i).copied().unwrap_or(0.0);
                    }
                    fwd.process(&mut buf);
                    buf.truncate(HALF);
                    buf
                });
                Lane { h, fdl: vec![vec![Complex32::default(); HALF]; parts], fdl_pos: 0, prev: vec![0.0; BLOCK], acc: vec![0.0; BLOCK], out: vec![0.0; BLOCK] }
            })
            .collect();
        self.pos = 0;
        self.built = self.key();
    }

    /// One block through both sides at once: the two sides packed into one complex transform
    /// (left as the real part, right as the imaginary), split into their spectra, each summed
    /// over its partitions on the lower half of the bins only (the upper half mirrors it), and
    /// both brought back by one inverse transform - half the work of doing each side in full.
    fn run_pair(fwd: &Fft, inv: &Fft, lanes: &mut [Lane], z: &mut [Complex32], yl: &mut [Complex32], yr: &mut [Complex32], work: &mut Scratch) {
        let n = BLOCK * 2;
        if lanes.is_empty() {
            return;
        }
        let two = lanes.len() >= 2;
        for i in 0..BLOCK {
            let (pl, al) = (lanes[0].prev[i], lanes[0].acc[i]);
            let (pr, ar) = if two { (lanes[1].prev[i], lanes[1].acc[i]) } else { (0.0, 0.0) };
            z[i] = Complex32::new(pl, pr);
            z[BLOCK + i] = Complex32::new(al, ar);
        }
        fwd.process_with_scratch(z, work);
        // each side's new spectrum into its delay line
        for lane in lanes.iter_mut() {
            let p = lane.fdl.len();
            lane.fdl_pos = (lane.fdl_pos + p - 1) % p;
        }
        for k in 0..HALF {
            let zk = z[k];
            let zn = z[(n - k) % n].conj();
            let l = (zk + zn) * 0.5;
            let r = (zk - zn) * Complex32::new(0.0, -0.5);
            let pos0 = lanes[0].fdl_pos;
            lanes[0].fdl[pos0][k] = l;
            if two {
                let pos1 = lanes[1].fdl_pos;
                lanes[1].fdl[pos1][k] = r;
            }
        }
        // each side summed over its partitions
        for (li, lane) in lanes.iter().enumerate().take(2) {
            let y: &mut [Complex32] = if li == 0 { &mut *yl } else { &mut *yr };
            y.iter_mut().for_each(|v| *v = Complex32::default());
            let p = lane.fdl.len();
            for part in 0..p {
                let xs = &lane.fdl[(lane.fdl_pos + part) % p];
                let hs = &lane.h[part];
                for k in 0..HALF {
                    y[k] += xs[k] * hs[k];
                }
            }
        }
        if !two {
            yr.iter_mut().for_each(|v| *v = Complex32::default());
        }
        // both sides back together: left real, right imaginary, the upper half mirrored
        let i_ = Complex32::new(0.0, 1.0);
        for k in 0..HALF {
            z[k] = yl[k] + i_ * yr[k];
        }
        for k in HALF..n {
            z[k] = yl[n - k].conj() + i_ * yr[n - k].conj();
        }
        inv.process_with_scratch(z, work);
        let scale = 1.0 / n as f32;
        for i in 0..BLOCK {
            lanes[0].out[i] = z[BLOCK + i].re * scale;
            if two {
                lanes[1].out[i] = z[BLOCK + i].im * scale;
            }
        }
        for lane in lanes.iter_mut() {
            lane.prev.copy_from_slice(&lane.acc);
        }
    }
}

/// A room made from noise: two slightly different noises (so the sides differ), dying away over
/// `decay` seconds (-60 dB) and growing darker as they die, after a few early reflections.
pub fn made_room(decay: f32, sr: f32) -> Vec<Vec<f32>> {
    let len = ((decay.clamp(0.1, MAX_SECS) * sr) as usize).max(64);
    let mut seed = 0x2545_F491u32;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    (0..2)
        .map(|c| {
            let mut v = vec![0.0f32; len];
            let k = -6.9078 / (decay.max(0.05) * sr);
            let mut lp = 0.0f32;
            for (i, x) in v.iter_mut().enumerate() {
                let t = i as f32 / len as f32;
                // darker as it dies: the smoothing grows with time
                let a = 0.15 + 0.8 * t;
                lp = lp * a + rnd() * (1.0 - a);
                *x = lp * (k * i as f32).exp();
            }
            // a few early reflections
            for (ms, g) in [(7.0, 0.5), (13.0 + c as f32 * 2.0, -0.35), (21.0, 0.3), (29.0 - c as f32 * 3.0, 0.22)] {
                let i = (ms * 0.001 * sr) as usize;
                if i < len {
                    v[i] += g;
                }
            }
            v
        })
        .collect()
}

impl Plugin for Convolver {
    fn info(&self) -> &'static PluginInfo {
        &CONV_INFO
    }
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        if (sr - self.sr).abs() > 0.5 || self.lanes.is_empty() {
            self.sr = sr;
            self.rebuild();
        }
    }
    fn reset(&mut self) {
        for l in self.lanes.iter_mut() {
            l.fdl.iter_mut().for_each(|b| b.fill(Complex32::default()));
            l.prev.fill(0.0);
            l.acc.fill(0.0);
            l.out.fill(0.0);
        }
        self.pos = 0;
    }
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        let ok = self.p.set(id, v);
        // a control that shapes the response builds it again (only when it really changed)
        if ok && id != "mix" && self.key() != self.built {
            self.rebuild();
        }
        ok
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.p.get(id)
    }
    fn set_sample(&mut self, sample: Option<Arc<dyn SampleSource>>) -> bool {
        self.src = sample;
        self.rebuild();
        true
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let nc = io.len().min(2).min(self.lanes.len());
        let n = frames.min(io.first().map(|c| c.len()).unwrap_or(0));
        let mix = self.p.g(4) / 100.0;
        for i in 0..n {
            for c in 0..nc {
                let lane = &mut self.lanes[c];
                let x = io[c][i];
                lane.acc[self.pos] = x;
                io[c][i] = x * (1.0 - mix) + lane.out[self.pos] * mix;
            }
            self.pos += 1;
            if self.pos == BLOCK {
                self.pos = 0;
                Self::run_pair(&self.fwd, &self.inv, &mut self.lanes, &mut self.scratch, &mut self.yl, &mut self.yr, &mut self.work);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_impulse_comes_back_as_the_response() {
        let mut c = Convolver::new();
        c.prepare(48000.0, 512, 2);
        c.set_param("mix", 100.0);
        c.set_param("predelay", 0.0);
        let ir = c.response();
        // an impulse, then silence: the output is the response, one block late
        let total = BLOCK * 6;
        let mut out = vec![];
        let mut out_r = vec![];
        let mut first = true;
        let mut left = total;
        while left > 0 {
            let n = left.min(300);
            let mut io = vec![vec![0.0f32; n]; 2];
            if first {
                io[0][0] = 1.0;
                io[1][0] = 1.0;
                first = false;
            }
            c.process(&mut io, n);
            out.extend_from_slice(&io[0]);
            out_r.extend_from_slice(&io[1]);
            left -= n;
        }
        assert!(out[..BLOCK].iter().all(|x| x.abs() < 1e-6), "nothing before the block's wait");
        for k in [0usize, 10, 300, 2000, 4000] {
            assert!((out[BLOCK + k] - ir[0][k]).abs() < 1e-3, "at {k}: {} vs {}", out[BLOCK + k], ir[0][k]);
            // the right side (its own response) too
            assert!((out_r[BLOCK + k] - ir[1][k]).abs() < 1e-3, "right at {k}: {} vs {}", out_r[BLOCK + k], ir[1][k]);
        }
    }

    #[test]
    fn a_loaded_response_replaces_the_made_room() {
        let mut c = Convolver::new();
        c.prepare(48000.0, 512, 2);
        let made = c.response()[0].len();
        // a short click as the response
        let mut click = vec![0.0f32; 4800];
        click[0] = 1.0;
        let s: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48000.0, channels: vec![click] });
        c.set_sample(Some(s));
        let r = c.response();
        assert_eq!(r.len(), 2);
        assert!(r[0].len() < made);
        // longer Decay makes a longer room when nothing is loaded
        c.set_sample(None);
        c.set_param("decay", 4.0);
        assert!(c.response()[0].len() > made);
    }
}
