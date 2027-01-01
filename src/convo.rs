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
/// The most partitions a response takes: ten seconds at 96 kHz. The work grows with the square
/// of the rate, so at 192 kHz (Hi-Quality on a 96 kHz Set) an 8-second response was 1,500
/// partitions a side and overloaded the audio thread; there it is cut at five seconds, faded
/// (#390).
pub(crate) const MAX_PARTS: usize = 938;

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
    /// The response just replaced: the next block is played with both, fading from this one to the
    /// new one, then it is let go
    fading: Option<Vec<Lane>>,
    pos: usize,
    /// what the response was built from
    built: Key,
    scratch: Vec<Complex32>,
    /// the two sides' summed spectra (bins 0..=BLOCK: a real sound's other half mirrors them)
    yl: Vec<Complex32>,
    yr: Vec<Complex32>,
    work: Scratch,
    /// A response being built on the builder thread (`BUILDER`) for a control changed while
    /// sound plays: what it is for, and where the finished lanes are left
    building: Option<Key>,
    done: Arc<std::sync::Mutex<Option<Built>>>,
    /// The builder's queue (taken when the reverb is made, on the interface's side: the thread
    /// is never started from the audio thread), which responses are current (bumped by every
    /// build done here, so one asked for before it is thrown away), and partitions waiting to
    /// go to the builder to be freed (when its queue was full)
    tx: std::sync::mpsc::SyncSender<ToBuilder>,
    generation: u64,
    trash: [Option<Vec<Lane>>; 4],
    /// Whether sound has gone through it (before that, and offline, a response is built at
    /// once - the first blocks, and a render, always have the right one)
    started: bool,
    offline: bool,
    /// A file loaded while sound plays, not yet asked of the builder (the key can't tell one
    /// file from another - #656)
    stale: bool,
}

/// What a response is built from: decay, predelay, low cut, high cut, sample rate, a file?
type Key = (f32, f32, f32, f32, f32, bool);

/// A finished response: which generation, what it was built from, its lanes.
type Built = (u64, Key, Vec<Lane>);

/// A response to build, for the builder thread.
struct Job {
    generation: u64,
    key: Key,
    src: Option<Arc<dyn SampleSource>>,
    fwd: Arc<Fft>,
    done: Arc<std::sync::Mutex<Option<Built>>>,
}

/// What goes to the builder thread: a response to build, or lanes let go (freed there, not on
/// the audio thread).
enum ToBuilder {
    Build(Job),
    Free(#[allow(dead_code)] Vec<Lane>),
}

/// The thread that builds responses for controls changed while sound plays (made with the first
/// reverb, on the interface's side; a bounded queue, so handing it work asks for no memory).
static BUILDER: std::sync::OnceLock<std::sync::mpsc::SyncSender<ToBuilder>> = std::sync::OnceLock::new();

fn builder() -> std::sync::mpsc::SyncSender<ToBuilder> {
    BUILDER
        .get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<ToBuilder>(64);
        let started = std::thread::Builder::new().name("ablecraft-convolution".into()).spawn(move || {
            while let Ok(m) = rx.recv() {
                if let ToBuilder::Build(j) = m {
                    // (a build that panics is that build lost, not the thread: it served every
                    // reverb for the rest of the run - #389)
                    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let ir = response_of(j.key, j.src.as_ref());
                        lanes_of(&ir, &j.fwd)
                    }));
                    match built {
                        Ok(lanes) => {
                            if let Ok(mut g) = j.done.lock() {
                                *g = Some((j.generation, j.key, lanes));
                            }
                        }
                        Err(_) => {
                            log::error!("a Convolution Reverb response could not be built");
                            // (said back as a build with no partitions, so the reverb stops
                            // waiting for it and follows its controls again - #611)
                            if let Ok(mut g) = j.done.lock() {
                                *g = Some((j.generation, j.key, Vec::new()));
                            }
                        }
                    }
                }
            }
        });
        if let Err(e) = started {
            log::error!("the Convolution Reverb's builder thread could not start: {e}");
        }
        tx
        })
        .clone()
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
            fading: None,
            pos: 0,
            built: (0.0, 0.0, 0.0, 0.0, 0.0, false),
            scratch: vec![Complex32::default(); n],
            yl: vec![Complex32::default(); HALF],
            yr: vec![Complex32::default(); HALF],
            work: Scratch::default(),
            building: None,
            done: Arc::new(std::sync::Mutex::new(None)),
            started: false,
            offline: false,
            stale: false,
            tx: builder(),
            generation: 0,
            trash: [None, None, None, None],
        };
        c.work = c.fwd.scratch();
        c.rebuild();
        c
    }

    fn key(&self) -> Key {
        (self.p.g(0), self.p.g(1), self.p.g(2), self.p.g(3), self.sr, self.src.is_some())
    }

    /// The impulse response in use, per channel (two), at the running sample rate.
    pub fn response(&self) -> Vec<Vec<f32>> {
        response_of(self.key(), self.src.as_ref())
    }

    /// Builds the response's partitions at once (on loading a file, preparing, before any
    /// sound, offline).
    fn rebuild(&mut self) {
        let ir = self.response();
        self.lanes = lanes_of(&ir, &self.fwd);
        self.fading = None;
        self.pos = 0;
        self.built = self.key();
        self.building = None;
        self.stale = false;
        // (a build asked for before this one is out of date - another file, another rate)
        self.generation += 1;
        if let Ok(mut g) = self.done.lock() {
            *g = None;
        }
    }

    /// A control that shapes the response changed: built at once before any sound and offline;
    /// while sound plays, on the builder thread (it can take tens of milliseconds - every block,
    /// under automation), swapped in by `process` when ready.
    fn response_changed(&mut self) {
        if !self.started {
            self.rebuild();
        } else if !self.offline && self.building.is_none() {
            self.ask_build();
        }
        // (offline, once sound has gone through: `process` builds it before the next block of the
        // response needs it, keeping the sound in the line - built here, an automated control
        // started the reverb afresh every step and a render lost its sound: #1103)
    }

    fn ask_build(&mut self) {
        let key = self.key();
        let job = Job { generation: self.generation, key, src: self.src.clone(), fwd: self.fwd.clone(), done: self.done.clone() };
        if self.tx.try_send(ToBuilder::Build(job)).is_ok() {
            self.building = Some(key);
            self.stale = false;
        }
    }

    /// Whether the response in use is not the one the controls and file ask for.
    fn needs_build(&self) -> bool {
        self.stale || self.key() != self.built
    }

    /// Partitions let go, to the builder thread to be freed there; kept for a later block when
    /// its queue is full (never freed here on the audio thread).
    fn let_go(&mut self, lanes: Vec<Lane>) {
        // (with the builder gone - Disconnected - as with its queue full: never freed here, on the
        // audio thread - #389)
        if let Err(std::sync::mpsc::TrySendError::Full(ToBuilder::Free(back)) | std::sync::mpsc::TrySendError::Disconnected(ToBuilder::Free(back))) = self.tx.try_send(ToBuilder::Free(lanes)) {
            // (kept in a free waiting slot - a few fixed ones, nothing asked for; `take_built`
            // makes sure one is free before it lets anything go)
            if let Some(slot) = self.trash.iter_mut().find(|s| s.is_none()) {
                *slot = Some(back);
            }
        }
    }

    /// A response built on the builder thread, swapped in: the partitions change, the sound
    /// already in the delay line stays (the tail goes on). The old partitions are freed on the
    /// builder thread. Another build is asked for when the controls moved on meanwhile.
    fn take_built(&mut self) {
        for k in 0..self.trash.len() {
            if let Some(t) = self.trash[k].take() {
                self.let_go(t);
            }
        }
        // (with every waiting slot taken - the builder's queue full for many blocks - nothing is
        // swapped or asked for until one frees: the old partitions always have somewhere to wait,
        // and are never freed here on the audio thread)
        // (nor while the last change is still to be faded over)
        if self.fading.is_some() || self.trash.iter().all(|s| s.is_some()) {
            return;
        }
        if self.building.is_none() {
            if self.needs_build() && self.started && !self.offline {
                self.ask_build();
            }
            return;
        }
        let Some((generation, key, lanes)) = self.done.try_lock().ok().and_then(|mut g| g.take()) else { return };
        self.building = None;
        if generation != self.generation {
            // (asked for before a file was loaded or the rate changed: thrown away)
            self.let_go(lanes);
            return;
        }
        if lanes.is_empty() {
            // (that build failed: the old response stays, and it isn't asked for again until a
            // control moves on - #611)
            self.built = key;
            return;
        }
        self.swap_in(lanes, key);
        if self.needs_build() {
            self.ask_build();
        }
    }

    /// The response `lanes`, built from `key`, in use from now on: the sound already in the delay
    /// line stays (the tail goes on). The old partitions stay for one block more, to fade from.
    fn swap_in(&mut self, mut lanes: Vec<Lane>, key: Key) {
        for (new, old) in lanes.iter_mut().zip(self.lanes.iter_mut()) {
            if new.fdl.len() == old.fdl.len() {
                // (the same length: the old line is moved over whole)
                std::mem::swap(&mut new.fdl, &mut old.fdl);
                new.fdl_pos = old.fdl_pos;
            } else {
                // (a new length: the newest part of the line, as much as fits)
                let (pn, po) = (new.fdl.len(), old.fdl.len());
                for k in 0..pn.min(po) {
                    let src = (old.fdl_pos + k) % po;
                    new.fdl[k].copy_from_slice(&old.fdl[src]);
                }
                new.fdl_pos = 0;
            }
            new.prev.copy_from_slice(&old.prev);
            new.acc.copy_from_slice(&old.acc);
            new.out.copy_from_slice(&old.out);
        }
        self.built = key;
        self.fading = Some(std::mem::replace(&mut self.lanes, lanes));
    }

    /// One block through both sides at once: the two sides packed into one complex transform
    /// (left as the real part, right as the imaginary), split into their spectra, each summed
    /// over its partitions on the lower half of the bins only (the upper half mirrors it), and
    /// both brought back by one inverse transform - half the work of doing each side in full.
    /// `old`: the response just replaced; the block fades from it to the new one (at once, the wet
    /// sound jumped, a click at every step of an automated Predelay - #1367).
    #[allow(clippy::too_many_arguments)]
    fn run_pair(fwd: &Fft, inv: &Fft, lanes: &mut [Lane], old: Option<&mut [Lane]>, z: &mut [Complex32], yl: &mut [Complex32], yr: &mut [Complex32], work: &mut Scratch) {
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
        Self::answer(inv, lanes, None, z, yl, yr, work);
        if let Some(old) = old {
            // (as long as the new one, it gave its delay line away: that one is read; else it has
            // its own still, and hears this block too)
            for (o, l) in old.iter_mut().zip(lanes.iter()) {
                let p = o.fdl.len();
                if p != l.fdl.len() {
                    o.fdl_pos = (o.fdl_pos + p - 1) % p;
                    let at = o.fdl_pos;
                    o.fdl[at].copy_from_slice(&l.fdl[l.fdl_pos]);
                }
            }
            Self::answer(inv, old, Some(lanes), z, yl, yr, work);
            for (o, l) in old.iter().zip(lanes.iter_mut()) {
                for (i, (new, was)) in l.out.iter_mut().zip(&o.out).enumerate() {
                    *new = was + (*new - was) * (i + 1) as f32 / BLOCK as f32;
                }
            }
        }
        for lane in lanes.iter_mut() {
            lane.prev.copy_from_slice(&lane.acc);
        }
    }

    /// What the response in `lanes` makes of the sound in their delay lines (or, for one that gave
    /// its line away, in the line of `heard`), into their `out`.
    fn answer(inv: &Fft, lanes: &mut [Lane], heard: Option<&[Lane]>, z: &mut [Complex32], yl: &mut [Complex32], yr: &mut [Complex32], work: &mut Scratch) {
        let n = BLOCK * 2;
        let two = lanes.len() >= 2;
        // each side summed over its partitions
        for (li, lane) in lanes.iter().enumerate().take(2) {
            let y: &mut [Complex32] = if li == 0 { &mut *yl } else { &mut *yr };
            y.iter_mut().for_each(|v| *v = Complex32::default());
            let p = lane.fdl.len();
            let line = heard.and_then(|h| h.get(li)).filter(|h| h.fdl.len() == p).unwrap_or(lane);
            for part in 0..p {
                let xs = &line.fdl[(line.fdl_pos + part) % p];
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
    }
}

/// A response without what the running rate can't hold, for one recorded at a higher one (`from`, `to`): read
/// a sample here and there, what lies above folded back into what is heard (#1796). None at the running
/// rate or below it.
fn below(d: &[f32], from: f32, to: f32) -> Option<Vec<f32>> {
    if from <= to * 1.000_001 {
        return None;
    }
    // (twelve poles, flat to 0.42 of the running rate; what isn't a number would spread)
    let mut out: Vec<f32> = d.iter().map(|x| if x.is_finite() { *x } else { 0.0 }).collect();
    for k in 0..6 {
        let q = 0.5 / ((2 * k + 1) as f32 * std::f32::consts::PI / 24.0).cos();
        let mut f = Biquad::design(FilterType::LowPass, 0.42 * to, q, 0.0, from);
        out.iter_mut().for_each(|x| *x = f.process_sample(*x));
    }
    Some(out)
}

/// The impulse response for `key` (decay, predelay, low cut, high cut, sample rate, a file?),
/// per channel (two): the loaded file's (read at its own rate, stepped to the running one), else
/// the made room; then the predelay and the tone controls.
fn response_of(key: Key, src: Option<&Arc<dyn SampleSource>>) -> Vec<Vec<f32>> {
    let (decay, predelay, lowcut, highcut, sr, _) = key;
    let max = ((MAX_SECS * sr) as usize).min(MAX_PARTS * BLOCK);
    let mut ch: Vec<Vec<f32>> = match src {
        Some(s) if s.frames() > 0 => {
            let ratio = s.sample_rate().max(1.0) as f64 / sr as f64;
            let frames = ((s.frames() as f64 / ratio) as usize).min(max);
            (0..s.num_channels().clamp(1, 2))
                .map(|c| {
                    let d = s.channel(c).unwrap_or(&[]);
                    let kept = below(d, s.sample_rate(), sr);
                    let d = kept.as_deref().unwrap_or(d);
                    (0..frames)
                        .map(|i| {
                            // (in f64: seconds in, an f32 has little of the fraction left - #1703)
                            let x = i as f64 * ratio;
                            let k = x as usize;
                            let f = (x - k as f64) as f32;
                            d.get(k).copied().unwrap_or(0.0) * (1.0 - f) + d.get(k + 1).copied().unwrap_or(0.0) * f
                        })
                        .collect()
                })
                .collect()
        }
        _ => made_room(decay, sr),
    };
    if ch.len() == 1 {
        ch.push(ch[0].clone());
    }
    // the predelay (less the block the convolution already waits), then the tone controls
    let pre = ((predelay * 0.001 * sr) as usize).saturating_sub(BLOCK);
    for c in ch.iter_mut() {
        let mut v = vec![0.0; pre];
        v.extend_from_slice(c);
        if v.len() > max {
            // (cut at the limit with a short fade, not a click)
            v.truncate(max);
            let fade = 2048.min(max);
            for (k, x) in v[max - fade..].iter_mut().enumerate() {
                *x *= 1.0 - k as f32 / fade as f32;
            }
        }
        let mut hp = Biquad::design(FilterType::HighPass, lowcut, 0.707, 0.0, sr);
        let mut lp = Biquad::design(FilterType::LowPass, highcut.min(sr * 0.45), 0.707, 0.0, sr);
        for x in v.iter_mut() {
            *x = lp.process_sample(hp.process_sample(*x));
        }
        *c = v;
    }
    // as loud as the sound it is fed, whatever the response's own level
    // (a sample that isn't a number - from a source not read through `load_audio` - is silence:
    // else the energy, the level and every partition would be NaN)
    for c in ch.iter_mut() {
        for x in c.iter_mut().filter(|x| !x.is_finite()) {
            *x = 0.0;
        }
    }
    let energy: f32 = ch.iter().map(|c| c.iter().map(|x| x * x).sum::<f32>()).sum::<f32>() / 2.0;
    let g = if energy > 1e-12 { 0.7 / energy.sqrt() } else { 0.0 };
    for c in ch.iter_mut() {
        c.iter_mut().for_each(|x| *x *= g);
    }
    ch
}

/// The response's partitions in the frequency domain, one lane per channel (the partitions
/// transformed side by side over the processor's cores).
fn lanes_of(ir: &[Vec<f32>], fwd: &Fft) -> Vec<Lane> {
    let n = BLOCK * 2;
    let parts = ir.iter().map(|c| c.len()).max().unwrap_or(0).div_ceil(BLOCK).max(1);
    ir.iter()
        .map(|c| {
            let ks: Vec<usize> = (0..parts).collect();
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
        .collect()
}

/// A room made from noise: two slightly different noises (so the sides differ), dying away over
/// `decay` seconds (-60 dB) and growing darker as they die, after a few early reflections.
pub fn made_room(decay: f32, sr: f32) -> Vec<Vec<f32>> {
    let len = ((decay.clamp(0.1, MAX_SECS) * sr) as usize).max(64);
    let mut r = crate::dsp_common::Rng(0x2545_F491);
    let mut rnd = move || r.bi();
    (0..2)
        .map(|c| {
            let mut v = vec![0.0f32; len];
            let k = -6.9078 / (decay.max(0.05) * sr);
            // (as dark at every rate: the smoothing of a sample at 48 kHz, over as long - #1789)
            let per = 48_000.0 / sr;
            let mut lp = 0.0f32;
            for (i, x) in v.iter_mut().enumerate() {
                let t = i as f32 / len as f32;
                // darker as it dies: the smoothing grows with time
                let a = 0.15 + 0.8 * t;
                let a = if per == 1.0 { a } else { a.powf(per) };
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
        if let Some(old) = self.fading.take() {
            self.let_go(old);
        }
        self.pos = 0;
    }
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        let ok = self.p.set(id, v);
        // a control that shapes the response builds it again (only when it really changed)
        if ok && id != "mix" && self.needs_build() {
            self.response_changed();
        }
        ok
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.p.get(id)
    }
    fn set_sample(&mut self, sample: Option<Arc<dyn SampleSource>>) -> bool {
        self.src = sample;
        if !self.started || self.offline {
            self.rebuild();
        } else {
            // (while sound plays - under the engine's lock, on the way in - the build goes to the
            // builder thread, as for a control: tens of milliseconds for a long file; a build
            // already asked for is of the old file, so it is thrown away when it comes - #656)
            self.generation += 1;
            self.stale = true;
        }
        true
    }
    fn set_offline(&mut self, offline: bool) {
        self.offline = offline;
        if offline && self.needs_build() {
            self.rebuild();
        }
    }
    /// The wet sound still to come after the input goes quiet: the block the convolution waits,
    /// and the whole response (its predelay is in it). The engine rested the reverb after three
    /// silent blocks, before a predelayed hit came out (#657).
    fn tail_samples(&self) -> usize {
        let parts = self.lanes.iter().map(|l| l.fdl.len()).max().unwrap_or(0);
        (parts + 1) * BLOCK
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        self.started = true;
        self.take_built();
        let (nc, n) = crate::dsp_common::io_size(io, frames);
        let nc = nc.min(self.lanes.len());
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
                // (a render waits for the response its controls ask for now - #1103)
                if self.offline && self.needs_build() {
                    let key = self.key();
                    let lanes = lanes_of(&response_of(key, self.src.as_ref()), &self.fwd);
                    self.swap_in(lanes, key);
                    self.stale = false;
                }
                Self::run_pair(&self.fwd, &self.inv, &mut self.lanes, self.fading.as_deref_mut(), &mut self.scratch, &mut self.yl, &mut self.yr, &mut self.work);
                if let Some(old) = self.fading.take() {
                    self.let_go(old);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reverb says how long its wet sound lasts after the input goes quiet - the block it
    /// waits, its 200 ms predelay and its response - so the engine doesn't rest it first: it had
    /// no tail, and a predelayed hit was never heard (#657).
    #[test]
    fn the_reverb_says_how_long_its_sound_lasts() {
        let mut c = Convolver::new();
        c.set_offline(true);
        c.prepare(48_000.0, 512, 2);
        c.set_param("predelay", 200.0);
        c.set_param("decay", 1.0);
        // (the wet hit comes 200 ms in - the block it waits is part of the predelay - and lasts
        // the second its decay makes)
        assert!(c.tail_samples() >= 9_600 + 48_000, "{}", c.tail_samples());
    }

    /// Offline (an export, a freeze), a control swept while sound goes through keeps the reverb
    /// sounding, as live: it started afresh every step and stayed silent (#1103).
    #[test]
    fn a_control_swept_in_a_render_keeps_the_sound() {
        let mut c = Convolver::new();
        c.set_offline(true);
        c.prepare(48_000.0, 64, 2);
        c.set_param("mix", 100.0);
        c.set_param("predelay", 0.0);
        let level = |c: &mut Convolver, sweep: bool| {
            let mut sum = 0.0f64;
            for k in 0..750 {
                if sweep {
                    c.set_param("highcut", 12_000.0 - k as f32 * 4.0);
                }
                let mut io: Vec<Vec<f32>> = (0..2).map(|_| (0..64).map(|i| (((k * 64 + i) as f32) * 0.13).sin() * 0.5).collect()).collect();
                c.process(&mut io, 64);
                if k > 100 {
                    sum += io[0].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
                }
            }
            sum.sqrt()
        };
        let still = level(&mut c, false);
        let swept = level(&mut c, true);
        assert!(still > 1.0 && swept > still * 0.5, "still {still}, swept {swept}");
    }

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

    /// A control that shapes the response, moved while sound plays (automation, an LFO): the
    /// response is built on the builder thread, not in `set_param` on the audio thread, and
    /// swapped in when ready - with the tail still sounding (#44). Before any sound it is built
    /// at once.
    #[test]
    fn a_control_moved_while_playing_builds_off_the_audio_thread() {
        let mut c = Convolver::new();
        c.prepare(48000.0, 512, 2);
        c.set_param("mix", 100.0);
        c.set_param("decay", 3.0);
        assert_eq!(c.built, c.key(), "before any sound: built at once");
        // a burst of sound, so a tail rings
        let mut io = vec![vec![0.5f32; 512]; 2];
        c.process(&mut io, 512);
        for _ in 0..8 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            c.process(&mut io, 512);
        }
        // (handed over with nothing asked for: no thread started, no memory - #222)
        let (allocs, _, _) = crate::alloc_count::count(|| c.set_param("lowcut", 300.0));
        assert_eq!(allocs, 0, "the hand-over asks for nothing on the audio thread");
        assert!(c.building.is_some() && c.built != c.key(), "playing: handed to the builder");
        // (the builder's result waited for itself, playing nothing meanwhile: blocks played while
        // waiting let the tail die away when a loaded machine made the build slow - #1035)
        let t0 = std::time::Instant::now();
        while c.done.lock().unwrap().is_none() {
            assert!(t0.elapsed() < std::time::Duration::from_secs(120), "the builder never finished");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let mut io = vec![vec![0.0f32; 512]; 2];
        c.process(&mut io, 512);
        let heard = io[0].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert_eq!(c.built, c.key(), "the new response is swapped in");
        // the tail goes on after the swap
        let mut io = vec![vec![0.0f32; 512]; 2];
        c.process(&mut io, 512);
        let after = io[0].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(heard > 1e-4 && after > 1e-5, "the tail rings on: {heard} then {after}");
    }

    /// Responses swapped in while the builder's queue stays full: the old partitions wait in the
    /// reverb's few slots and, with every slot taken, nothing more is swapped - `process` never
    /// frees a partition or asks for memory (#223, #321, #334).
    #[test]
    fn old_partitions_are_never_freed_on_the_audio_thread() {
        let mut c = Convolver::new();
        c.prepare(48000.0, 512, 2);
        // a queue with no room, never read: as if the builder were far behind
        let (tx, rx) = std::sync::mpsc::sync_channel::<ToBuilder>(0);
        c.tx = tx;
        let mut io = vec![vec![0.1f32; 512]; 2];
        c.process(&mut io, 512);
        let mut swapped = 0;
        for k in 0..12 {
            // a finished response waiting, as the builder leaves one
            c.p.set("lowcut", 100.0 + k as f32 * 10.0);
            let key = c.key();
            let lanes = lanes_of(&response_of(key, None), &c.fwd);
            *c.done.lock().unwrap() = Some((c.generation, key, lanes));
            c.building = Some(key);
            let (allocs, frees, ()) = crate::alloc_count::count(|| c.process(&mut io, 512));
            // (the first swap on a thread may set up what the system makes once per thread - on
            // macOS it asked for one piece of memory: not work done on every swap, and freed
            // nothing; every later swap is held to none - #732)
            let allowed = if k == 0 { 1 } else { 0 };
            assert!(allocs <= allowed && frees == 0, "swap {k}: nothing asked for or freed on the audio thread: {allocs} asked for, {frees} freed");
            if c.built == key {
                swapped += 1;
            }
        }
        assert!(swapped >= 4, "the slots fill first: {swapped} swaps");
        assert!(c.trash.iter().all(|s| s.is_some()), "every slot holds partitions waiting");
        drop(rx);
    }

    /// A response the builder finishes for the file loaded before is thrown away: the reverb
    /// keeps the new file's sound (#224).
    #[test]
    fn a_late_response_for_the_old_file_is_thrown_away() {
        let file = |len: usize| -> Arc<dyn SampleSource> {
            let mut x = vec![0.0f32; len];
            x[0] = 1.0;
            Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48000.0, channels: vec![x] })
        };
        let (a, b) = (file(4_800), file(96_000));
        let mut c = Convolver::new();
        c.prepare(48000.0, 512, 2);
        c.set_sample(Some(a.clone()));
        let mut io = vec![vec![0.1f32; 512]; 2];
        c.process(&mut io, 512);
        // a build for file A asked for while it played...
        let (old_gen, key) = (c.generation, c.key());
        let late = lanes_of(&response_of(key, Some(&a)), &c.fwd);
        let short = late[0].fdl.len();
        // ...file B loaded meanwhile, and only then A's response finishes
        let long = lanes_of(&response_of(key, Some(&b)), &c.fwd)[0].fdl.len();
        assert!(long > short);
        c.set_sample(Some(b));
        let late_lanes = late.as_ptr();
        *c.done.lock().unwrap() = Some((old_gen, key, late));
        c.building = Some(key);
        c.process(&mut io, 512);
        assert_ne!(c.lanes.as_ptr(), late_lanes, "file A's late response is thrown away");
        // file B's response comes from the builder (#656) and stays
        let t0 = std::time::Instant::now();
        while c.lanes[0].fdl.len() != long && t0.elapsed() < std::time::Duration::from_secs(20) {
            c.process(&mut io, 512);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(c.lanes[0].fdl.len(), long, "file B's response is swapped in");
        for _ in 0..4 {
            c.process(&mut io, 512);
        }
        assert_eq!(c.lanes[0].fdl.len(), long, "file B's response stays");
    }

    /// A file loaded into a reverb that is playing is built on the builder thread, not where it
    /// is handed over (under the engine's lock, which the audio waits on): the hand-over asks for
    /// no memory, and the file's response comes in a moment later (#656).
    #[test]
    fn a_file_loaded_while_playing_builds_off_the_lock() {
        let mut x = vec![0.0f32; 480_000];
        x[0] = 1.0;
        let f: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48000.0, channels: vec![x] });
        let mut c = Convolver::new();
        c.prepare(48000.0, 512, 2);
        let mut io = vec![vec![0.1f32; 512]; 2];
        c.process(&mut io, 512);
        let want = lanes_of(&response_of(c.key(), Some(&f)), &c.fwd)[0].fdl.len();
        let before = c.lanes[0].fdl.len();
        assert_ne!(want, before);
        let (allocs, _, _) = crate::alloc_count::count(|| c.set_sample(Some(f.clone())));
        assert_eq!(allocs, 0, "loading while playing builds nothing where it is handed over");
        assert_eq!(c.lanes[0].fdl.len(), before, "the old response plays on meanwhile");
        let t0 = std::time::Instant::now();
        while c.lanes[0].fdl.len() != want && t0.elapsed() < std::time::Duration::from_secs(20) {
            c.process(&mut io, 512);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(c.lanes[0].fdl.len(), want, "the file's response comes in from the builder");
    }

    /// One sample that isn't a number in a loaded response becomes silence: the response and
    /// the reverb's sound stay numbers (#244).
    #[test]
    fn a_nan_in_the_response_is_silence() {
        let mut c = Convolver::new();
        c.prepare(48000.0, 512, 2);
        c.set_param("mix", 100.0);
        let mut click = vec![0.0f32; 4800];
        click[0] = 1.0;
        click[100] = f32::NAN;
        let s: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48000.0, channels: vec![click] });
        c.set_sample(Some(s));
        assert!(c.response().iter().flatten().all(|x| x.is_finite()));
        let mut io = vec![vec![0.5f32; 512]; 2];
        for _ in 0..8 {
            c.process(&mut io, 512);
        }
        assert!(io.iter().flatten().all(|x| x.is_finite()));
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

/// With the builder thread gone, old partitions still wait in a slot: none is freed on the audio
/// thread (#389).
#[cfg(test)]
mod builder_gone_tests {
    use super::*;

    #[test]
    fn partitions_wait_when_the_builder_is_gone() {
        let mut c = Convolver::new();
        c.prepare(48_000.0, 512, 2);
        let (tx, rx) = std::sync::mpsc::sync_channel::<ToBuilder>(1);
        drop(rx);
        c.tx = tx;
        let lanes = lanes_of(&response_of(c.key(), None), &c.fwd);
        let (allocs, frees, ()) = crate::alloc_count::count(|| c.let_go(lanes));
        assert_eq!((allocs, frees), (0, 0), "nothing freed on the audio thread");
        assert!(c.trash.iter().any(|s| s.is_some()), "kept in a waiting slot");
    }
}

/// At 192 kHz an 8-second Decay stays within the partition limit, so a block's work is bounded
/// at any rate; at 48 kHz the response is as long as before (#390).
#[cfg(test)]
mod partition_limit_tests {
    use super::*;

    #[test]
    fn a_long_decay_is_bounded_at_high_rates() {
        let parts = |sr: f32| {
            let mut c = Convolver::new();
            c.prepare(sr, 512, 2);
            c.set_param("decay", 8.0);
            response_of(c.key(), None).iter().map(|ch| ch.len()).max().unwrap_or(0).div_ceil(BLOCK)
        };
        let (at48, at192) = (parts(48_000.0), parts(192_000.0));
        assert!(at192 <= MAX_PARTS, "{at192} partitions at 192 kHz");
        assert!(at48 < MAX_PARTS && at48 > 300, "{at48} partitions at 48 kHz: the whole decay");
    }
}

/// A response whose build panics (its sample can't be read) loses that build only: the builder
/// thread goes on and builds the next one (#389).
#[cfg(test)]
mod builder_panic_tests {
    use super::*;

    struct Unreadable;
    impl SampleSource for Unreadable {
        fn sample_rate(&self) -> f32 {
            panic!("an unreadable sample");
        }
        fn num_channels(&self) -> usize {
            panic!("an unreadable sample");
        }
        fn channel(&self, _ch: usize) -> Option<&[f32]> {
            panic!("an unreadable sample");
        }
    }

    #[test]
    fn a_build_that_panics_leaves_the_builder_running() {
        let tx = builder();
        let fwd = crate::fft::forward(BLOCK * 2);
        let job = |key: Key, src: Option<Arc<dyn SampleSource>>| {
            let done = Arc::new(std::sync::Mutex::new(None));
            (Job { generation: 1, key, src, fwd: fwd.clone(), done: done.clone() }, done)
        };
        let (bad, _) = job((1.0, 0.0, 20.0, 20_000.0, 48_000.0, true), Some(Arc::new(Unreadable)));
        let (good, done) = job((0.5, 0.0, 20.0, 20_000.0, 48_000.0, false), None);
        tx.send(ToBuilder::Build(bad)).unwrap();
        tx.send(ToBuilder::Build(good)).unwrap();
        let t0 = std::time::Instant::now();
        while done.lock().unwrap().is_none() && t0.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(done.lock().unwrap().is_some(), "the build after the one that panicked was made");
    }

    /// After a build that panicked, the reverb goes on following its controls (#611).
    #[test]
    fn the_reverb_follows_its_controls_after_a_failed_build() {
        let mut c = Convolver::new();
        c.prepare(48_000.0, 256, 2);
        let mut io = vec![vec![0.0f32; 256]; 2];
        c.process(&mut io, 256);
        // a response that can't be built, asked for while sound plays
        c.src = Some(Arc::new(Unreadable));
        c.set_param("decay", 3.0);
        let wait = |c: &mut Convolver, io: &mut Vec<Vec<f32>>, what: &str, until: &dyn Fn(&Convolver) -> bool| {
            let t0 = std::time::Instant::now();
            while !until(c) && t0.elapsed().as_secs() < 10 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                c.process(io, 256);
            }
            assert!(until(c), "{what}");
        };
        wait(&mut c, &mut io, "the failed build stops being waited for", &|c| c.building.is_none());
        // a control moved afterwards is built and used
        c.src = None;
        c.set_param("lowcut", 300.0);
        wait(&mut c, &mut io, "Low Cut moved after the failure is built", &|c| c.building.is_none() && c.built == c.key());
        assert!(!c.lanes.is_empty(), "a response in use");
    }

    /// A response recorded at a higher rate is brought down without what the running rate can't hold: a
    /// tone at 30 kHz came out at 18 kHz, and one at 42 kHz at 6 kHz (#1796). What it can hold is as loud
    /// as it was.
    #[test]
    fn a_response_at_a_higher_rate_folds_nothing_back() {
        use crate::dsp_common::test_util::part_at;
        let (from, to) = (96_000.0f32, 48_000.0);
        let tones = |hz: &[f32]| -> Arc<dyn SampleSource> {
            let x = (0..48_000).map(|i| hz.iter().map(|f| (i as f64 * *f as f64 / from as f64 * std::f64::consts::TAU).sin() as f32 * 0.2).sum()).collect();
            Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: from, channels: vec![x] })
        };
        let y = &response_of((1.0, 0.0, 20.0, 20_000.0, to, true), Some(&tones(&[1_000.0, 15_000.0, 30_000.0, 42_000.0])))[0];
        let y = &y[2_000..22_000];
        let low = part_at(y, 1_000.0, to);
        for (hz, most) in [(18_000.0, 0.02), (6_000.0, 0.002)] {
            assert!(part_at(y, hz, to) < low * most, "{hz} Hz: {} against {low}", part_at(y, hz, to));
        }
        assert!(part_at(y, 15_000.0, to) > low * 0.6, "{}", part_at(y, 15_000.0, to));
    }

    /// The made room darkens alike at every sample rate (#1789): at 96 kHz twice as much of its end was
    /// above 4 kHz.
    #[test]
    fn a_made_room_is_as_dark_at_every_rate() {
        let bright = |sr: f32| {
            let v = &made_room(1.0, sr)[0][(sr * 0.3) as usize..(sr * 0.6) as usize];
            let mut f = Biquad::design(FilterType::HighPass, 4_000.0, 0.707, 0.0, sr);
            let high: f32 = v.iter().map(|x| f.process_sample(*x).powi(2)).sum();
            (high / v.iter().map(|x| x * x).sum::<f32>()).sqrt()
        };
        let want = bright(48_000.0);
        for sr in [44_100.0, 96_000.0, 192_000.0] {
            assert!((bright(sr) / want - 1.0).abs() < 0.12, "{sr}: {} against {want}", bright(sr));
        }
    }

    /// A long response read at another rate is as clean at its end as at its start: its places in the
    /// file, counted in an f32, lost what lies between two samples (#1703).
    #[test]
    fn a_long_response_is_read_cleanly_to_its_end() {
        let (from, to) = (96_000.0f32, 44_100.0);
        let x: Vec<f32> = (0..from as usize * 8).map(|i| (i as f64 * 200.0 / from as f64 * std::f64::consts::TAU).sin() as f32 * 0.5).collect();
        let src: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: from, channels: vec![x] });
        let y = &response_of((1.0, 0.0, 20.0, 20_000.0, to, true), Some(&src))[0];
        // what is left of a stretch of it once its 200 Hz are taken out
        let left = |a: usize| {
            let part = &y[a..a + 44_100];
            let w = |i: usize| (i as f64 * 200.0 / to as f64 * std::f64::consts::TAU).sin_cos();
            let (s, c) = part.iter().enumerate().fold((0.0, 0.0), |(s, c), (i, v)| (s + *v as f64 * w(i).0 / 22_050.0, c + *v as f64 * w(i).1 / 22_050.0));
            let rest = part.iter().enumerate().map(|(i, v)| (*v as f64 - s * w(i).0 - c * w(i).1).powi(2)).sum::<f64>() / 44_100.0;
            (rest * 2.0).sqrt() / s.hypot(c)
        };
        let (start, end) = (left(44_100), left(44_100 * 7 - 1_000));
        assert!(end < 1e-4 && end < 3.0 * start, "{end} of its end is noise, {start} of its start");
    }
}
