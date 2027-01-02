//! Cycle Blend: a hybrid of two sounds built from their cycles. Each sound is analysed and cut
//! up into its single cycles (one period of its wave each, found by its pitch and its upward
//! zero crossings); from those come a pitch curve (each cycle's length), an amp curve (each
//! cycle's loudness) and, optionally, an attack sample (the start, before the pitch settles).
//! A note then plays a new sound that takes each aspect from either source: the cycles of one
//! (or a mix of both, cycle by cycle, in time - not their spectra), the pitch curve of either
//! (or just the note), the amp curve of either (or none), and the attack of either (or none).
//! It is not a vocoder, a spectral morph or additive re-synthesis: the sound is the sources'
//! own cycles, replayed at the note's pitch along the chosen curves.
//!
//! Written from the person's description of the technique; AbleCraft's own code and name.

use crate::fx::{Params, choice, lin, log};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, SampleSource, Unit, db_to_gain};
use std::sync::Arc;

/// The analyses made, each kept while its sample lives (a `Weak` to it: freed with it, and a
/// new sample at a freed one's address is never taken for it).
type Kept = Vec<(std::sync::Weak<dyn SampleSource>, Arc<Analysis>)>;
static ANALYSES: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());

/// Whether `w` is `s` - the same sample, still alive - told by address without upgrading `w`:
/// an upgrade makes a strong reference for a moment, and when the other owner let go meanwhile,
/// dropping it freed that whole sample - on the audio thread, for `analysis_ready` (#746). (Two
/// live samples never share an address, and `s` is alive, so a live entry there is `s`.)
fn is_sample(w: &std::sync::Weak<dyn SampleSource>, s: &Arc<dyn SampleSource>) -> bool {
    w.strong_count() > 0 && std::ptr::addr_eq(w.as_ptr(), Arc::as_ptr(s))
}

/// A sample's analysis: the one made already while it lives, else made now and kept. The
/// screen asks for each Cycle Blend sample before the Set goes to the engine
/// (`warm_analyses`), so `set_sample` - under the engine's lock - only finds it; it ran the
/// whole analysis there, and the audio waited (#49).
pub fn analysis_of(s: &Arc<dyn SampleSource>) -> Arc<Analysis> {
    let found = ANALYSES.lock().ok().and_then(|m| m.iter().find(|(w, _)| is_sample(w, s)).map(|(_, a)| a.clone()));
    if let Some(a) = found {
        return a;
    }
    let a = Arc::new(analyse_sample(&**s));
    if let Ok(mut m) = ANALYSES.lock() {
        m.retain(|(w, _)| w.strong_count() > 0);
        m.push((Arc::downgrade(s), a.clone()));
    }
    a
}

/// A sample's analysis when it is made already; never waits (a lock that is busy is "not yet")
/// and asks for no memory - the audio thread asks this.
pub fn analysis_ready(s: &Arc<dyn SampleSource>) -> Option<Arc<Analysis>> {
    ANALYSES.try_lock().ok()?.iter().find(|(w, _)| is_sample(w, s)).map(|(_, a)| a.clone())
}

/// (tests: which thread each sample, by address, was analysed on)
#[cfg(test)]
static ANALYSED_ON: std::sync::Mutex<Vec<(usize, std::thread::ThreadId)>> = std::sync::Mutex::new(Vec::new());

/// Samples being analysed on threads of their own now.
static WORKING: std::sync::Mutex<Vec<std::sync::Weak<dyn SampleSource>>> = std::sync::Mutex::new(Vec::new());

/// Has `s` analysed on a thread of its own, unless it is made or being made already: the
/// interface and the engine never wait for it - a new sample froze the window while it was
/// analysed (#175). (With no thread to be had, it is analysed here.)
pub fn request_analysis(s: &Arc<dyn SampleSource>) {
    if analysis_ready(s).is_some() {
        return;
    }
    {
        let Ok(mut w) = WORKING.lock() else { return };
        w.retain(|x| x.strong_count() > 0);
        if w.iter().any(|x| is_sample(x, s)) {
            return;
        }
        w.push(Arc::downgrade(s));
    }
    let job = s.clone();
    let done = move || {
        analysis_of(&job);
        #[cfg(test)]
        if let Ok(mut on) = ANALYSED_ON.lock() {
            on.push((Arc::as_ptr(&job) as *const () as usize, std::thread::current().id()));
        }
        if let Ok(mut w) = WORKING.lock() {
            w.retain(|x| x.strong_count() > 0 && !is_sample(x, &job));
        }
    };
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Some(done)));
    let run = shared.clone();
    let started = std::thread::Builder::new().name("ablecraft-cycle-analysis".into()).spawn(move || {
        if let Some(f) = run.lock().ok().and_then(|mut g| g.take()) {
            f();
        }
    });
    if started.is_err()
        && let Some(f) = shared.lock().ok().and_then(|mut g| g.take()) {
            f();
        }
}

/// Starts the analyses of every Cycle Blend sample in `devices` (racks included), on threads
/// of their own, outside the engine's lock.
pub fn warm_analyses(devices: &[crate::model::Device]) {
    for d in devices {
        d.each_inside(&mut |d| {
            for z in d.zones.iter().filter(|_| d.kind == "cycle_blend") {
                if let Some(data) = &z.sample.data {
                    request_analysis(&(data.sample.clone() as Arc<dyn SampleSource>));
                }
            }
        });
    }
}

/// Samples each stored cycle is resampled to.
pub const CYCLE_N: usize = 512;
/// Most of a source analysed (seconds).
const MAX_SECONDS: f32 = 8.0;

/// A source sound, analysed.
#[derive(Clone, Debug, Default)]
pub struct Analysis {
    /// its length (seconds) and its own sample rate
    pub dur: f32,
    pub sr: f32,
    /// each cycle: where it starts (seconds), its pitch (Hz, from its length) and its
    /// loudness (0..1 of the loudest)
    pub times: Vec<f32>,
    pub pitch: Vec<f32>,
    pub amp: Vec<f32>,
    /// the cycles' shapes, `CYCLE_N` samples each, at the same loudness (RMS 1)
    pub frames: Vec<f32>,
    /// the loudest cycle's RMS (the cycles are played back at their own level with it)
    pub rms_max: f32,
    /// the pitch in the middle of the curve (the curve is played relative to it)
    pub median: f32,
    /// the attack: the sound's start, up to where its pitch settles (mono, at `sr`)
    pub attack: Vec<f32>,
    /// each cycle's highest harmonic that counts (above -80 dB of its strongest)
    pub top: Vec<u16>,
    /// the cycles with their harmonics cut at fewer and fewer (`CB_BANDS`): a note played
    /// higher than its cycles' harmonics allow plays one of these instead - they folded back
    /// across the band (#776)
    pub bands: Vec<CycleBand>,
}

/// The cycles band-limited: their harmonics up to `h`, `n` samples a cycle.
#[derive(Clone, Debug, Default)]
pub struct CycleBand {
    pub h: usize,
    pub n: usize,
    pub frames: Vec<f32>,
}

/// The harmonic counts the cycles are kept band-limited at, the fullest first.
const CB_BANDS: [usize; 8] = [128, 64, 32, 16, 8, 4, 2, 1];

/// Works out each cycle's top harmonic and its band-limited copies (`Analysis::bands`).
fn band_cycles(a: &mut Analysis) {
    use crate::fft::Complex32;
    let cycles = a.cycles();
    let fwd = crate::fft::forward(CYCLE_N);
    let mut bands: Vec<(CycleBand, std::sync::Arc<crate::fft::Fft>)> = CB_BANDS
        .iter()
        .map(|&h| {
            let n = (8 * h).clamp(16, CYCLE_N);
            (CycleBand { h, n, frames: Vec::with_capacity(cycles * n) }, crate::fft::inverse(n))
        })
        .collect();
    let mut spec = vec![Complex32::new(0.0, 0.0); CYCLE_N];
    let mut y = vec![Complex32::new(0.0, 0.0); CYCLE_N];
    a.top = Vec::with_capacity(cycles);
    for c in 0..cycles {
        for (s, v) in spec.iter_mut().zip(a.frame(c)) {
            *s = Complex32::new(*v, 0.0);
        }
        fwd.process(&mut spec);
        let half = CYCLE_N / 2;
        let peak = spec[1..half].iter().fold(0.0f32, |m, z| m.max(z.norm()));
        let top = (1..half).rev().find(|&k| spec[k].norm() > peak * 1e-4).unwrap_or(0);
        a.top.push(top as u16);
        for (b, inv) in bands.iter_mut() {
            let n = b.n;
            let y = &mut y[..n];
            y.fill(Complex32::new(0.0, 0.0));
            y[0] = spec[0];
            for k in 1..=b.h.min(n / 2 - 1) {
                y[k] = spec[k];
                y[n - k] = spec[CYCLE_N - k];
            }
            inv.process(y);
            b.frames.extend(y.iter().map(|z| z.re / CYCLE_N as f32));
        }
    }
    a.bands = bands.into_iter().map(|(b, _)| b).collect();
}

impl Analysis {
    pub fn cycles(&self) -> usize {
        self.times.len()
    }
    /// Cycle `c`'s shape.
    pub fn frame(&self, c: usize) -> &[f32] {
        &self.frames[c * CYCLE_N..(c + 1) * CYCLE_N]
    }
}

/// The pitch of `y` (at `sr`) in a window from `at`: YIN's cumulative mean normalised
/// difference, its first dip below the threshold (between samples by a parabola).
fn yin(y: &[f32], at: usize, w: usize, tau_lo: usize, tau_hi: usize, sr: f32) -> Option<f32> {
    let c = misfit(y, at, w, tau_hi)?;
    first_dip(&c, tau_lo, tau_hi).map(|tau| sr / dip(&c, tau).0)
}

/// How badly `y` from `at` (`w` samples) fits itself a little later, for each lag to `tau_hi`: 0 for a whole
/// period, about 1 for no likeness.
fn misfit(y: &[f32], at: usize, w: usize, tau_hi: usize) -> Option<Vec<f32>> {
    if at + w + tau_hi >= y.len() {
        return None;
    }
    let energy: f32 = y[at..at + w].iter().map(|v| v * v).sum();
    if energy < 1e-6 * w as f32 {
        return None;
    }
    let mut d = vec![0.0f32; tau_hi + 1];
    for (tau, dv) in d.iter_mut().enumerate().skip(1) {
        let mut s = 0.0;
        for j in 0..w {
            let e = y[at + j] - y[at + j + tau];
            s += e * e;
        }
        *dv = s;
    }
    // cumulative mean normalised
    let mut cmnd = vec![1.0f32; tau_hi + 1];
    let mut run = 0.0;
    for tau in 1..=tau_hi {
        run += d[tau];
        cmnd[tau] = if run > 0.0 { d[tau] * tau as f32 / run } else { 1.0 };
    }
    Some(cmnd)
}

/// The bottom of the first dip of `cmnd` that is a fit, from lag `tau_lo`.
fn first_dip(cmnd: &[f32], tau_lo: usize, tau_hi: usize) -> Option<usize> {
    let mut tau = tau_lo.max(2);
    while tau < tau_hi {
        if cmnd[tau] < 0.2 {
            while tau + 1 < tau_hi && cmnd[tau + 1] < cmnd[tau] {
                tau += 1;
            }
            return Some(tau);
        }
        tau += 1;
    }
    None
}

/// The dip at lag `tau` between samples: its lag and how low it is there.
fn dip(cmnd: &[f32], tau: usize) -> (f32, f32) {
    let (a, b, c) = (cmnd[tau - 1], cmnd[tau], cmnd[tau + 1]);
    let den = a - 2.0 * b + c;
    let shift = if den.abs() > 1e-9 { (0.5 * (a - c) / den).clamp(-0.5, 0.5) } else { 0.0 };
    (tau as f32 + shift, (b - 0.25 * (a - c) * shift).max(0.0))
}

/// The best fit of `cmnd` from lag `lo` to `hi`.
fn best_fit(cmnd: &[f32], lo: usize, hi: usize) -> f32 {
    let at = |t: usize| if cmnd[t] <= cmnd[t - 1] && cmnd[t] <= cmnd[t + 1] { dip(cmnd, t).1 } else { cmnd[t] };
    (lo.max(1)..hi.min(cmnd.len() - 1)).map(at).fold(f32::MAX, f32::min)
}

/// How even the loudness of `y` is from one period of `tau` samples to the next, its fading or swelling
/// left out: the least over the most, 1 for a steady tone. One that is struck anew in every period of a
/// lower note swings.
fn evenness(y: &[f32], tau: usize) -> f32 {
    let mut sum: f64 = y[..tau].iter().map(|v| (*v as f64).powi(2)).sum();
    let mut loud = vec![sum];
    for i in tau..y.len() {
        sum += (y[i] as f64).powi(2) - (y[i - tau] as f64).powi(2);
        loud.push(sum.max(1e-12));
    }
    let half = loud.len() / 2;
    let (a, b): (f64, f64) = (loud[..half].iter().sum(), loud[half..half * 2].iter().sum());
    let fade = (b / a).ln() / half as f64;
    let (least, most) = loud.iter().enumerate().map(|(i, v)| v * (-fade * i as f64).exp()).fold((f64::MAX, 0.0f64), |(l, m), v| (l.min(v), m.max(v)));
    (least / most) as f32
}

/// How much the loudness of the tone with a period of `tau` samples swings in `y`, a slow swell left out:
/// two detuned notes beat and a tremolo swells fewer than about 40 times a second, and that is no lower
/// note's period (#1914). The most less the least against the mean: near 0 for a slow swell, more than 1 for
/// a tone struck anew in every period.
fn swing(y: &[f32], tau: f32) -> f32 {
    let n = (tau.round() as usize).clamp(1, y.len() - 1);
    // (the tone alone, as its overtones beat faster: turned down to 0 Hz and taken over one period)
    let w = std::f64::consts::TAU / tau as f64;
    let turned: Vec<(f64, f64)> = (0..y.len()).map(|i| (w * i as f64).sin_cos()).zip(y).map(|((s, c), v)| (*v as f64 * c, *v as f64 * s)).collect();
    let (mut re, mut im) = turned[..n].iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    let mut loud = vec![re * re + im * im];
    for i in n..turned.len() {
        re += turned[i].0 - turned[i - n].0;
        im += turned[i].1 - turned[i - n].1;
        loud.push(re * re + im * im);
    }
    let m = loud.len();
    let mean = loud.iter().sum::<f64>() / m as f64;
    // (the curve of the third degree that fits it best is the swell)
    let at = |i: usize| 2.0 * i as f64 / (m - 1).max(1) as f64 - 1.0;
    let curves: [fn(f64) -> f64; 4] = [|_| 1.0, |x| x, |x| 1.5 * x * x - 0.5, |x| 2.5 * x * x * x - 1.5 * x];
    for p in curves {
        let (sum, all) = loud.iter().enumerate().fold((0.0, 0.0), |(s, a), (i, v)| (s + v * p(at(i)), a + p(at(i)).powi(2)));
        loud.iter_mut().enumerate().for_each(|(i, v)| *v -= sum / all.max(1e-12) * p(at(i)));
    }
    let (least, most) = loud.iter().fold((0.0f64, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
    ((most - least) / mean.max(1e-12)) as f32
}

/// Analyses a sound (mono, at `sr`): its cycles, pitch curve, amp curve and attack.
pub fn analyse(x: &[f32], sr: f32) -> Analysis {
    let sr = sr.max(1000.0);
    let x = &x[..x.len().min((MAX_SECONDS * sr) as usize)];
    let mut a = Analysis { dur: x.len() as f32 / sr, sr, ..Default::default() };
    if x.len() < 64 {
        return a;
    }
    // ---- the pitch track, on a copy brought down to about 12 kHz (50 Hz to 1 kHz)
    let slower = |dec: usize| -> Vec<f32> { x.chunks(dec).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect() };
    let dec = ((sr / 12_000.0).round() as usize).max(1);
    let y = slower(dec);
    let sr_d = sr / dec as f32;
    // (and higher ones, to 4 kHz, on a finer copy; lower ones, from 25 Hz, over a longer stretch: a bass
    // on E1 was cut as if it were near 110 Hz, and a bell at 2 kHz two waves at a time - #1787)
    let fine = ((sr / 48_000.0).round() as usize).max(1);
    let (yf, sr_f) = (slower(fine), sr / fine as f32);
    let (tau_lo, tau_hi) = ((sr_d / 1000.0) as usize, (sr_d / 50.0) as usize);
    let (hop, w) = (128usize, 256usize);
    let places: Vec<usize> = (0..).map(|k| k * hop).take_while(|at| at + w + tau_hi < y.len()).collect();
    // (which of the three it is, settled once for the whole sound, over up to 24 places in it. High: a
    // fit above 1 kHz that no longer period, down to 50 Hz, betters by much, and as loud all along - a
    // resonance or a vowel rings at its own pitch in every period of a lower note, and is no pitch. Low:
    // none above 50 Hz fits, and one below does)
    let mostly = |is: &dyn Fn(usize) -> Option<bool>| {
        let votes: Vec<bool> = places.iter().step_by(places.len().div_ceil(24).max(1)).filter_map(|at| is(*at)).collect();
        votes.iter().filter(|v| **v).count() * 2 > votes.len()
    };
    let (high_lo, high_hi) = ((sr_f / 4_000.0) as usize, (sr_f / 900.0) as usize);
    let high = |place: usize| {
        let at = place * dec / fine;
        let Some(tau) = first_dip(&misfit(&yf, at, 512, high_hi)?, high_lo, high_hi).filter(|t| *t as f32 * 1_000.0 < sr_f) else {
            // (nothing fits there, high or low, as where a bell has faded into noise: that says nothing of
            // the rest - #1914)
            return first_dip(&misfit(&y, place, w, tau_hi)?, tau_lo, tau_hi).map(|_| false);
        };
        let (w, hi) = (1_024, (sr_f / 50.0) as usize);
        let c = misfit(&yf, at, w, hi.min(yf.len().saturating_sub(at + w + 1)).max(high_hi))?;
        // (several periods may fit better than one, as they come nearer a whole sample: bright sounds
        // were cut two or more waves at a time)
        let here = &yf[at..at + w + tau];
        Some(best_fit(&c, tau.saturating_sub(1), tau + 2) <= best_fit(&c, tau * 3 / 2, c.len()) + 0.15 && (evenness(here, tau) > 0.4 || swing(here, dip(&c, tau).0) < 0.8))
    };
    let (low_lo, low_hi) = ((sr_d / 52.0) as usize, (sr_d / 25.0) as usize);
    let low = |at: usize| {
        let c = misfit(&y, at, 512, low_hi)?;
        let (short, long) = (best_fit(&c, tau_lo, low_lo), best_fit(&c, low_lo, low_hi));
        Some(short > 0.1 && long < short * 0.5)
    };
    let range = if mostly(&high) { 2 } else if mostly(&low) { 1 } else { 0 };
    let pitch = |at: usize| match range {
        2 => yin(&yf, at * dec / fine, 512, high_lo, high_hi, sr_f),
        1 => yin(&y, at, 512, low_lo, low_hi, sr_d),
        _ => yin(&y, at, w, tau_lo, tau_hi, sr_d),
    };
    let track: Vec<(f32, Option<f32>)> = places.iter().map(|&at| ((at + w / 2) as f32 / sr_d, pitch(at))).collect();
    let voiced: Vec<f32> = track.iter().filter_map(|t| t.1).collect();
    let fallback = if voiced.is_empty() {
        110.0
    } else {
        let mut v = voiced;
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    };
    // where the pitch settles (three voiced frames in a row): the attack ends there
    let settle = track.windows(3).position(|w| w.iter().all(|t| t.1.is_some())).map(|i| track[i].0).unwrap_or(0.0);
    let attack_end = settle.clamp(0.005, 0.5);
    let pitch_at = |t: f32| -> f32 {
        // the nearest voiced estimate
        let i = track.partition_point(|p| p.0 < t);
        let mut best = None;
        for k in 0..track.len() {
            for j in [i.saturating_sub(k), i + k] {
                if let Some(Some(f)) = track.get(j).map(|p| p.1) {
                    best = Some(f);
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.unwrap_or(fallback)
    };
    // ---- the attack sample: the start, a little past where the pitch settles
    let atk_n = (((attack_end + 0.02) * sr) as usize).min(x.len());
    a.attack = x[..atk_n].to_vec();
    // ---- the cycles: from an upward zero crossing, one period on to the nearest next one
    // (a sound riding on a constant offset never crosses zero: its cycles are cut from it without
    // the offset - #1248)
    let from = ((attack_end * sr) as usize).clamp(1, x.len() - 1);
    let flat: Vec<f32>;
    let x = if (from..x.len()).any(|i| x[i - 1] < 0.0 && x[i] >= 0.0) {
        x
    } else {
        let mean = (x.iter().map(|v| *v as f64).sum::<f64>() / x.len() as f64) as f32;
        flat = x.iter().map(|v| v - mean).collect();
        &flat
    };
    let up = |i: usize| x[i - 1] < 0.0 && x[i] >= 0.0;
    let cross = |i: usize| -> f64 {
        // where between i-1 and i it crosses zero
        let (p, q) = (x[i - 1] as f64, x[i] as f64);
        (i - 1) as f64 + if (q - p).abs() > 1e-12 { -p / (q - p) } else { 0.0 }
    };
    let n = x.len();
    // (with no crossing at all it starts where the attack ends: the line through two samples
    // reached zero thousands of samples away, and the cycles were hundreds of times too loud, or
    // none - #1248)
    let mut p = (from..n).find(|&i| up(i)).map_or(from as f64, cross);
    let read = |pos: f64| -> f32 {
        let pos = pos.clamp(0.0, (n - 1) as f64);
        let i = (pos as usize).min(n - 2);
        let f = (pos - i as f64) as f32;
        x[i] + (x[i + 1] - x[i]) * f
    };
    let mut rms = vec![];
    while a.times.len() < 20_000 {
        let period = (sr / pitch_at(p as f32 / sr)) as f64;
        let target = p + period;
        if target + period * 0.3 >= (n - 2) as f64 {
            break;
        }
        // the upward crossing nearest one period on
        let (lo, hi) = (((target - period * 0.25) as usize).max(1), ((target + period * 0.25) as usize).min(n - 1));
        let mut next = target;
        let mut best = f64::MAX;
        for i in lo..=hi {
            if up(i) {
                let c = cross(i);
                if (c - target).abs() < best {
                    best = (c - target).abs();
                    next = c;
                }
            }
        }
        let len = (next - p).max(4.0);
        let mut frame = [0.0f32; CYCLE_N];
        let mut sum = 0.0;
        for (k, v) in frame.iter_mut().enumerate() {
            *v = read(p + len * k as f64 / CYCLE_N as f64);
            sum += *v * *v;
        }
        let r = (sum / CYCLE_N as f32).sqrt();
        let g = if r > 1e-6 { 1.0 / r } else { 0.0 };
        a.frames.extend(frame.iter().map(|v| v * g));
        a.times.push((p / sr as f64) as f32);
        a.pitch.push(sr / len as f32);
        rms.push(r);
        p = next;
    }
    band_cycles(&mut a);
    // the pitch curve smoothed a little (a 5-cycle median), the amp curve against the loudest
    let raw = a.pitch.clone();
    for (i, v) in a.pitch.iter_mut().enumerate() {
        let lo = i.saturating_sub(2);
        let hi = (i + 3).min(raw.len());
        let mut w: Vec<f32> = raw[lo..hi].to_vec();
        w.sort_by(f32::total_cmp);
        *v = w[w.len() / 2];
    }
    a.rms_max = rms.iter().copied().fold(0.0, f32::max);
    a.amp = rms.iter().map(|r| if a.rms_max > 0.0 { r / a.rms_max } else { 0.0 }).collect();
    let mut sorted = a.pitch.clone();
    sorted.sort_by(f32::total_cmp);
    a.median = sorted.get(sorted.len() / 2).copied().unwrap_or(fallback);
    a
}

/// The sources' channels mixed to one.
fn mono(src: &dyn SampleSource) -> Vec<f32> {
    let c0 = src.channel(0).unwrap_or(&[]);
    match src.channel(1) {
        Some(c1) if src.num_channels() > 1 => c0.iter().zip(c1).map(|(a, b)| (a + b) * 0.5).collect(),
        _ => c0.to_vec(),
    }
}

/// Analyses a sample.
pub fn analyse_sample(src: &dyn SampleSource) -> Analysis {
    analyse(&mono(src), src.sample_rate())
}

pub const CB_SOURCES: &[&str] = &["A", "B", "Blend"];
pub const CB_PITCH: &[&str] = &["Note Only", "A", "B"];
pub const CB_AMP: &[&str] = &["Flat", "A", "B"];
pub const CB_ATTACK: &[&str] = &["None", "A", "B"];
pub const CB_END: &[&str] = &["Hold", "Loop"];

static CB_PARAMS: [ParamInfo; 13] = [
    choice("cycles", "Cycles From", CB_SOURCES, 0),
    lin("blend", "Blend", 0.0, 100.0, 50.0, Unit::Percent),
    choice("pitch_from", "Pitch From", CB_PITCH, 1),
    lin("pitch_depth", "Pitch Depth", 0.0, 200.0, 100.0, Unit::Percent),
    choice("amp_from", "Amp From", CB_AMP, 1),
    choice("attack_from", "Attack From", CB_ATTACK, 1),
    log("attack_len", "Attack Fade", 5.0, 500.0, 60.0, Unit::Ms),
    lin("speed", "Speed", 10.0, 400.0, 100.0, Unit::Percent),
    lin("start", "Start", 0.0, 100.0, 0.0, Unit::Percent),
    choice("end", "At the End", CB_END, 0),
    log("release", "Release", 5.0, 5000.0, 300.0, Unit::Ms),
    lin("vel_sens", "Velocity Sens", 0.0, 100.0, 60.0, Unit::Percent),
    lin("level", "Level", -36.0, 6.0, -6.0, Unit::Db),
];
pub static CB_INFO: PluginInfo = PluginInfo { id: "cycle_blend", name: "Cycle Blend", short_name: "Blend", category: Category::Instrument, params: &CB_PARAMS, is_instrument: true, audiosuite: false };

const VOICES: usize = 16;
const ALL_VOICES: usize = VOICES + crate::inst::TAKEN;
/// Notes that may wait for one block (past them, new notes are dropped).
const CB_NOTES: usize = 1024;

#[derive(Clone, Copy, Default)]
struct Voice {
    on: bool,
    held: bool,
    note: u8,
    vel: f32,
    /// time through the curves (seconds), the oscillator's phase (0..1), the attack's read
    /// position (source frames), the release level
    t: f64,
    ph: f32,
    atk: f64,
    env: f32,
    /// cursors into each source's cycles
    cur: [usize; 2],
    /// the pitch ratio and loudness, worked out every 16 samples, and the count
    ratio: f32,
    amp: f32,
    tick: u8,
    /// samples since the note began (real time: the attack's fade runs on it, not on Speed)
    age: u32,
    /// see `crate::inst::Voiced`
    cut: f32,
}
impl crate::inst::Voiced for Voice {
    fn sounding(&self) -> bool {
        self.on && self.cut >= 0.0
    }
    fn cut(&mut self) -> &mut f32 {
        &mut self.cut
    }
}

pub struct CycleBlend {
    p: Params,
    sr: f32,
    src: [Option<Arc<Analysis>>; 2],
    /// A source whose analysis is still being made (live only): taken up by `process` once it
    /// is ready, so the engine's lock never waits for it (#175)
    pending: [Option<Arc<dyn SampleSource>>; 2],
    /// Playing live (not rendering offline): a new source is analysed on a thread of its own
    live: bool,
    target: usize,
    v: [Voice; ALL_VOICES],
    events: Vec<crate::inst::NoteEv>,
    /// pitch bend in semitones, the wheel's place (-1..1), its range (RPN 0) and the RPN picked
    bend: f32,
    bend_norm: f32,
    bend_range: f32,
    rpn: u8,
    /// the sustain pedal (CC 64): down, and the notes it holds
    pedal: bool,
    pedal_held: Vec<(u8, u32)>,
    /// which voice a new note takes (#833)
    ages: crate::inst::Ages,
}

impl CycleBlend {
    pub fn new() -> Self {
        Self { ages: Default::default(), p: Params::new(&CB_INFO), sr: 48_000.0, src: [None, None], pending: [None, None], live: false, target: 0, v: [Voice::default(); ALL_VOICES], events: Vec::with_capacity(crate::inst::queue_room(CB_NOTES)), bend: 0.0, bend_norm: 0.0, bend_range: 2.0, rpn: 0, pedal: false, pedal_held: Vec::with_capacity(128) }
    }
    fn g(&self, id: &str) -> f32 {
        self.p.get(id).unwrap_or(0.0)
    }
}

impl Default for CycleBlend {
    fn default() -> Self {
        Self::new()
    }
}

/// A source's cycle at time `t` for cursor `cur` (moved on as time passes): the cycle and how
/// far towards the next one (0..1).
fn locate(a: &Analysis, cur: &mut usize, t: f32) -> (usize, f32) {
    let n = a.cycles();
    if *cur >= n || a.times[*cur] > t {
        *cur = a.times.partition_point(|&x| x <= t).saturating_sub(1);
    }
    while *cur + 1 < n && a.times[*cur + 1] <= t {
        *cur += 1;
    }
    let c = (*cur).min(n - 1);
    if c + 1 >= n {
        return (c, 0.0);
    }
    let span = (a.times[c + 1] - a.times[c]).max(1e-6);
    (c, ((t - a.times[c]) / span).clamp(0.0, 1.0))
}

/// A source's curve value (pitch or amp) at cycle `c` + `f`.
fn curve(v: &[f32], c: usize, f: f32) -> f32 {
    let a = v[c];
    let b = v.get(c + 1).copied().unwrap_or(a);
    a + (b - a) * f
}

/// One sample of a source's cycles at phase `ph`, between cycle `c` and the next by `f`, with
/// no harmonic above `room` (how many fit under half the sample rate at the note's pitch): the
/// cycles as they are while theirs fit, else their fullest band-limited copy that does (#776).
fn shape(a: &Analysis, c: usize, f: f32, ph: f32, room: f32) -> f32 {
    let next = f > 0.0 && c + 1 < a.cycles();
    let top = a.top.get(c).copied().unwrap_or(0).max(if next { a.top.get(c + 1).copied().unwrap_or(0) } else { 0 });
    if top as f32 > room
        && let Some(b) = a.bands.iter().find(|b| b.h as f32 <= room).or(a.bands.last())
        && b.frames.len() >= a.cycles() * b.n
    {
        let n = b.n;
        let x = ph * n as f32;
        let i = (x as usize).min(n - 1);
        let fr = x - i as f32;
        let j = (i + 1) % n;
        let one = |c: usize| {
            let w = &b.frames[c * n..(c + 1) * n];
            w[i] + (w[j] - w[i]) * fr
        };
        let s0 = one(c);
        return if next { s0 + (one(c + 1) - s0) * f } else { s0 };
    }
    let x = ph * CYCLE_N as f32;
    let i = (x as usize).min(CYCLE_N - 1);
    let fr = x - i as f32;
    let j = (i + 1) % CYCLE_N;
    let one = |c: usize| {
        let fr_ = a.frame(c);
        fr_[i] + (fr_[j] - fr_[i]) * fr
    };
    let s0 = one(c);
    if f > 0.0 && c + 1 < a.cycles() { s0 + (one(c + 1) - s0) * f } else { s0 }
}

impl CycleBlend {
    /// A key going down (`vel` above 0) or coming up.
    fn key(&mut self, note: u8, vel: u8) {
        if vel == 0 {
            self.v.iter_mut().filter(|v| v.on && v.held && v.note == note).for_each(|v| v.held = false);
        } else {
            // (a free voice, else the one started longest ago: every held voice sits at
            // 1.0, so the quietest was always slot 0 - #833)
            let slot = self.ages.take(&mut self.v, VOICES).0;
            self.v[slot] = Voice { on: true, held: true, note, vel: vel as f32 / 127.0, env: 1.0, ratio: 1.0, amp: 1.0, ..Voice::default() };
        }
    }
}

impl Plugin for CycleBlend {
    fn info(&self) -> &'static PluginInfo {
        &CB_INFO
    }
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        match id {
            "zone_clear" => {
                self.src = [None, None];
                self.pending = [None, None];
                self.v = [Voice::default(); ALL_VOICES];
                true
            }
            "target_zone" => {
                self.target = (v.max(0.0) as usize).min(1);
                true
            }
            // (the zones' other settings mean nothing here)
            _ if id.starts_with("z_") => true,
            _ => self.p.set(id, v),
        }
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.p.get(id)
    }
    fn set_sample(&mut self, sample: Option<Arc<dyn SampleSource>>) -> bool {
        let t = self.target.min(1);
        self.pending[t] = None;
        self.src[t] = match sample {
            // (live: made on its own thread if not ready - taken up when it is; offline - an
            // export, a test - made here, so the render has it from its first sample)
            Some(s) if self.live => match analysis_ready(&s) {
                Some(a) => Some(a),
                None => {
                    request_analysis(&s);
                    self.pending[t] = Some(s);
                    None
                }
            },
            Some(s) => Some(analysis_of(&s)),
            None => None,
        };
        self.v = [Voice::default(); ALL_VOICES];
        true
    }
    fn set_offline(&mut self, offline: bool) {
        self.live = !offline;
    }
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr.max(1.0);
    }
    fn reset(&mut self) {
        // (the pedal up and nothing waiting, as the others - #1704)
        self.all_notes_off();
        self.v = [Voice::default(); ALL_VOICES];
    }
    // (the queue is bounded, with room made up front: past 1,024 waiting, new notes are dropped;
    // note-offs still go in, up to 2,048, so a flood can't leave a note hanging)
    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        // (a key struck again under the pedal is a new note: pedal-up doesn't end it)
        self.pedal_held.retain(|h| h.0 != note);
        crate::inst::queue_note(&mut self.events, (offset, note, velocity.max(1), 0), CB_NOTES);
    }
    fn note_off(&mut self, offset: usize, note: u8) {
        // the sustain pedal holds the note until it comes up
        if self.pedal {
            crate::inst::pedal_hold(&mut self.pedal_held, note, 0);
            return;
        }
        crate::inst::queue_note(&mut self.events, (offset, note, 0, 0), CB_NOTES);
    }
    fn all_notes_off(&mut self) {
        // (notes queued for this block don't start after it: nothing would end them - #514)
        self.events.clear();
        self.pedal = false;
        self.pedal_held.clear();
        self.v.iter_mut().for_each(|v| v.held = false);
    }
    /// Pitch bend (two semitones, or the RPN 0 range), the sustain pedal, and All Notes Off,
    /// All Sound Off and Reset All Controllers, as the other instruments take them.
    fn midi(&mut self, offset: usize, msg: [u8; 3]) {
        match (msg[0] & 0xF0, msg[1]) {
            (0xE0, _) => {
                self.bend_norm = ((((msg[2] as i32 & 0x7F) << 7) | (msg[1] as i32 & 0x7F)) - 8192) as f32 / 8192.0;
                self.bend = self.bend_norm * self.bend_range;
            }
            (0xB0, 101) => self.rpn = if msg[2] == 0 { self.rpn | 1 } else { self.rpn & !1 },
            (0xB0, 100) => self.rpn = if msg[2] == 0 { self.rpn | 2 } else { self.rpn & !2 },
            // (an NRPN picked instead: the data after it is not the bend range - #1120)
            (0xB0, 98 | 99) => self.rpn = 0,
            (0xB0, 6) if self.rpn == 3 => {
                self.bend_range = (msg[2] & 0x7F).clamp(1, 48) as f32;
                self.bend = self.bend_norm * self.bend_range;
            }
            // (Reset All Controllers lifts the pedal too - #1365)
            (0xB0, 64 | 121) => {
                self.pedal = msg[1] == 64 && msg[2] >= 64;
                if msg[1] == 121 {
                    self.bend_norm = 0.0;
                    self.bend = 0.0;
                }
                if !self.pedal {
                    while let Some((n, id)) = self.pedal_held.pop() {
                        crate::inst::queue_note(&mut self.events, (offset, n, 0, id), CB_NOTES);
                    }
                }
            }
            (0xB0, 123) => self.all_notes_off(),
            (0xB0, 120) => {
                self.all_notes_off();
                self.reset();
            }
            _ => {}
        }
    }
    fn tail_samples(&self) -> usize {
        (self.g("release") * 0.001 * self.sr * 8.0) as usize
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        // (a source analysed meanwhile is taken up - no waiting, no memory asked for)
        for t in 0..2 {
            if let Some(s) = &self.pending[t]
                && let Some(a) = analysis_ready(s) {
                    self.src[t] = Some(a);
                    self.pending[t] = None;
                }
        }
        let n = io.iter().map(|c| c.len()).min().unwrap_or(0).min(frames);
        for c in io.iter_mut() {
            c[..n].fill(0.0);
        }
        let sr = self.sr;
        let bend = self.bend;
        let isr = 1.0 / sr;
        let cyc = self.g("cycles") as usize;
        let blend = self.g("blend") / 100.0;
        let pitch_from = self.g("pitch_from") as usize;
        let depth = self.g("pitch_depth") / 100.0;
        let amp_from = self.g("amp_from") as usize;
        let attack_from = self.g("attack_from") as usize;
        let atk_len = (self.g("attack_len") * 0.001).max(0.001);
        let speed = self.g("speed") / 100.0;
        let looped = self.g("end") >= 0.5;
        let rk = (-1.0 / (self.g("release") * 0.001 * sr).max(1.0)).exp();
        let sens = self.g("vel_sens") / 100.0;
        let level = db_to_gain(self.g("level"));
        // (a silent file is as good as none: it is cut into cycles too, all of them silent)
        let src = self.src.clone().map(|s| s.filter(|a| a.cycles() <= 1 || a.rms_max > 1e-5));
        // which source gives each aspect (None: not used). The cycles come from the sample asked
        // for if it has any, else the other one (a silent or very short file loaded as A silenced a
        // good B: whether it has cycles was asked after the choice - #1366)
        let usable = |k: usize| src[k].clone().filter(|a| a.cycles() > 1).map(|a| (k, a));
        let main = if cyc == 1 { usable(1).or_else(|| usable(0)) } else { usable(0).or_else(|| usable(1)) };
        let other = if cyc == 2 { usable(1).map(|o| o.1) } else { None };
        let pick = |k: usize| if k == 0 { None } else { src[k - 1].clone() };
        let (p_src, a_src, k_src) = (pick(pitch_from), pick(amp_from), pick(attack_from));
        let Some((main_i, main)) = main else {
            // no usable source: nothing plays, but the notes start and stop all the same: one held
            // until the sample is analysed is heard from then (#1452), and a key let go now stays
            // let go - its voice ends (nothing can play its release), so it doesn't sound again
            // when a source comes back
            let mut evs = std::mem::take(&mut self.events);
            crate::inst::sort_by_offset(&mut evs);
            for &(_, note, vel, _) in &evs {
                self.key(note, vel);
            }
            for v in self.v.iter_mut().filter(|v| v.on && !v.held) {
                v.on = false;
            }
            evs.clear();
            self.events = evs;
            return;
        };
        let start = self.g("start") / 100.0 * main.dur;
        let mut evs = std::mem::take(&mut self.events);
        crate::inst::sort_by_offset(&mut evs);
        let mut k = 0;
        // the time through a source's curves: from Start, at Speed; held at the end or looped
        // (counted in f64: a sample's step was lost in an f32 after a minute or so, and a held
        // note's loop slowed down and stopped - #1121)
        let time = |a: &Analysis, t: f64| -> f32 {
            let tt = start as f64 + t;
            let (t0, t1) = (a.times[0] as f64, *a.times.last().unwrap_or(&0.0) as f64);
            (if looped && t1 > t0 { t0 + (tt - t0).rem_euclid(t1 - t0) } else { tt.clamp(t0, t1) }) as f32
        };
        // (looped, the last of it goes over into how it starts, so it comes round without a step in the
        // wave, the loudness or the pitch: 40 ms at the speed played, a quarter of a short one - #1791)
        let seam = |a: &Analysis, t: f64| -> f32 {
            let (t0, t1) = (a.times[0] as f64, *a.times.last().unwrap_or(&0.0) as f64);
            if !looped || t1 <= t0 {
                return 0.0;
            }
            let len = t1 - t0;
            let over = (0.04 * speed.max(0.01) as f64).min(len / 4.0);
            (1.0 - (len - (start as f64 + t - t0).rem_euclid(len)) / over).clamp(0.0, 1.0) as f32
        };
        let gone = crate::inst::fading_step(sr);
        for i in 0..n {
            while k < evs.len() && evs[k].0 <= i {
                self.key(evs[k].1, evs[k].2);
                k += 1;
            }
            let mut out = 0.0;
            for v in self.v.iter_mut().filter(|v| crate::inst::Voiced::sounding(*v)) {
                // (in the Set's tuning, as every instrument)
                let f_note = 440.0 * 2f32.powf((v.note as f32 + soundcraft_dsp::tune_cents(v.note) / 100.0 + bend - 69.0) / 12.0);
                // the pitch and amp curves, every 16 samples
                if v.tick == 0 {
                    v.ratio = match &p_src {
                        Some(a) if a.cycles() > 1 => {
                            let (ci, f) = locate(a, &mut v.cur[(pitch_from - 1).min(1)], time(a, v.t));
                            let (p, over) = (curve(&a.pitch, ci, f), seam(a, v.t));
                            ((p + (curve(&a.pitch, 0, 0.0) - p) * over) / a.median.max(1.0)).max(0.01).powf(depth)
                        }
                        _ => 1.0,
                    };
                    v.amp = match &a_src {
                        Some(a) if a.cycles() > 1 => {
                            let (ci, f) = locate(a, &mut v.cur[(amp_from - 1).min(1)], time(a, v.t));
                            let p = curve(&a.amp, ci, f);
                            p + (curve(&a.amp, 0, 0.0) - p) * seam(a, v.t)
                        }
                        _ => 1.0,
                    };
                }
                v.tick = (v.tick + 1) & 15;
                // the cycles: the main source's (and the other's, mixed in by Blend)
                // (how many harmonics fit under half the sample rate at the pitch played)
                let room = 0.5 / (f_note * v.ratio * isr).max(1e-9);
                let (ci, f) = locate(&main, &mut v.cur[main_i], time(&main, v.t));
                let wave = |a: &Analysis, ci: usize, f: f32| {
                    let s = shape(a, ci, f, v.ph, room);
                    let over = seam(a, v.t);
                    (if over > 0.0 { s + (shape(a, 0, 0.0, v.ph, room) - s) * over } else { s }) * a.rms_max
                };
                let mut s = wave(&main, ci, f);
                if let Some(o) = &other {
                    let (oc, of) = locate(o, &mut v.cur[1], time(o, v.t));
                    s = s * (1.0 - blend) + wave(o, oc, of) * blend;
                }
                let mut y = s * v.amp;
                // the attack: the source's own start, in tune with the note, fading into the cycles
                // (the fade runs in real time and is over by the time the attack sample runs out:
                // timed by the curves' clock - Speed - and longer than the sample, it faded
                // from silence, a dip and a click on every note - #774)
                let atk_n = atk_len * sr;
                if let Some(a) = k_src.as_ref().filter(|a| a.attack.len() > 1)
                    && (v.age as f32) < atk_n
                    && v.atk + 1.0 < a.attack.len() as f64 {
                        let pos = v.atk as usize;
                        let fr = (v.atk - pos as f64) as f32;
                        let atk = a.attack[pos] + (a.attack[pos + 1] - a.attack[pos]) * fr;
                        let rate = (f_note / a.median.max(1.0) * a.sr * isr).max(1e-6) as f64;
                        let left = ((a.attack.len() - 1) as f64 - v.atk) / rate;
                        let total = (atk_n as f64).min(v.age as f64 + left).max(1.0);
                        let x = (v.age as f64 / total).min(1.0) as f32;
                        y = atk * (1.0 - x) + y * x;
                        v.atk += rate;
                    }
                v.age = v.age.saturating_add(1);
                let velg = 1.0 - sens + sens * v.vel;
                out += y * v.env * velg * crate::inst::fading(&mut v.cut, gone);
                v.ph = crate::inst::fr(v.ph + f_note * v.ratio * isr);
                v.t += (speed * isr) as f64;
                if !v.held {
                    v.env *= rk;
                    if v.env < 1e-4 {
                        v.on = false;
                    }
                }
            }
            let o = out * level;
            io[0][i] = o;
            if io.len() > 1 {
                io[1][i] = o;
            }
        }
        while k < evs.len() {
            let (_, note, vel, _) = evs[k];
            if vel == 0 {
                self.v.iter_mut().filter(|v| v.on && v.held && v.note == note).for_each(|v| v.held = false);
            }
            k += 1;
        }
        evs.clear();
        self.events = evs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp_common::test_util::crossings;
    /// Low and high sounds are cut into their own cycles: a bass below 50 Hz was cut as if near 110 Hz, and
    /// a bell above 1 kHz two waves or more at a time (#1787). A note with a loud high overtone stays
    /// itself.
    #[test]
    fn low_and_high_sounds_are_cut_into_their_cycles() {
        for sr in [44_100.0f32, 48_000.0, 96_000.0] {
            let made = |parts: &[(f32, f32)]| -> Vec<f32> { (0..(sr * 1.5) as usize).map(|i| parts.iter().map(|(hz, a)| (i as f64 * *hz as f64 / sr as f64 * std::f64::consts::TAU).sin() as f32 * a).sum()).collect() };
            let bass = |f: f32| made(&[(f, 0.4), (f * 2.0, 0.2), (f * 3.0, 0.1)]);
            for (what, x, f) in [
                ("E1", bass(41.2), 41.2),
                ("30 Hz", bass(30.0), 30.0),
                ("a low sine", made(&[(36.7, 0.5)]), 36.7),
                ("a 2 kHz bell", made(&[(2_000.0, 0.5)]), 2_000.0),
                ("2.3 kHz", made(&[(2_310.0, 0.4), (4_620.0, 0.1)]), 2_310.0),
                ("3.7 kHz", made(&[(3_700.0, 0.5)]), 3_700.0),
                ("150 Hz", bass(150.0), 150.0),
                ("150 Hz and its tenth", made(&[(150.0, 0.3), (1_500.0, 0.1)]), 150.0),
                ("600 Hz and its second", made(&[(600.0, 0.15), (1_200.0, 0.3)]), 600.0),
                ("60 Hz", bass(60.0), 60.0),
            ] {
                let a = analyse(&x, sr);
                assert!((a.median / f - 1.0).abs() < 0.01, "{what} at {sr}: taken for {} Hz", a.median);
            }
        }
    }

    /// A note with a strong resonance, as a synth's filter gives, is cut into its own cycles, not those of
    /// the resonance or two at a time (#1787).
    #[test]
    fn a_resonance_is_not_the_pitch() {
        let sr = 48_000.0f32;
        let mut wrong = vec![];
        for f in [55.0f32, 65.4, 73.4, 82.4, 110.0, 164.8, 220.0, 330.0] {
            for cut in [500.0f32, 1_100.0, 1_800.0, 2_700.0, 3_600.0] {
                // (sharper still near the note, little but the resonance is left of it)
                for q in [0.7f32, 2.0, 4.0, 10.0, 20.0].into_iter().filter(|q| *q < 20.0 || cut > 1_500.0) {
                    let mut lp = soundcraft_dsp::biquad::Biquad::design(soundcraft_dsp::biquad::FilterType::LowPass, cut, q, 0.0, sr);
                    // (a saw of the partials it has room for)
                    let n = (16_000.0 / f) as usize;
                    let x: Vec<f32> = (0..24_000).map(|i| {
                        let ph = i as f64 * f as f64 / sr as f64 * std::f64::consts::TAU;
                        lp.process_sample((1..=n).map(|k| ((ph * k as f64).sin() / k as f64) as f32).sum::<f32>() * 0.2)
                    }).collect();
                    let got = analyse(&x, sr).median;
                    if (got / f - 1.0).abs() > 0.015 {
                        wrong.push(format!("{f} Hz, cutoff {cut}, Q {q}: {got}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    }

    /// Bright sounds on every note from C6 up are cut into single waves - a saw, a square and a bell that
    /// fades fast - and a deep voice with a loud vowel and vibrato into its own (#1787).
    #[test]
    fn bright_high_notes_and_loud_vowels_keep_their_pitch() {
        use std::f64::consts::TAU;
        let mut wrong = vec![];
        let mut is = |what: String, x: Vec<f32>, sr: f32, f: f64| {
            let got = analyse(&x, sr).median;
            if (got as f64 / f - 1.0).abs() > if what == "a bell" { 0.05 } else { 0.02 } {
                wrong.push(format!("{what}, {f:.1} Hz at {sr}: {got}"));
            }
        };
        for sr in [44_100.0f32, 48_000.0, 96_000.0] {
            let made = |parts: &[(f64, f64)], fade: f64| -> Vec<f32> {
                (0..(sr * 0.5) as usize).map(|i| { let t = i as f64 / sr as f64; (parts.iter().map(|(hz, a)| (t * hz * TAU).sin() * a).sum::<f64>() * (-fade * t).exp() * 0.3) as f32 }).collect()
            };
            for semi in 0..24 {
                let f = 1046.5 * 2f64.powf(semi as f64 / 12.0);
                let partials = |step: usize| (1..=(20_000.0 / f) as usize).step_by(step).map(|k| (f * k as f64, 1.0 / k as f64)).collect::<Vec<_>>();
                is("a saw".into(), made(&partials(1), 0.0), sr, f);
                is("a square".into(), made(&partials(2), 0.0), sr, f);
                if semi % 6 == 0 && f < 3_000.0 {
                    is("a bell".into(), made(&[(f, 1.0), (f * 2.76, 0.4), (f * 5.4, 0.2)], 30.0), sr, f);
                }
            }
        }
        let sr = 48_000.0f32;
        for f in [82.4f64, 104.0, 131.0, 147.0] {
            for vowel in [2_300.0f64, 3_000.0] {
                for (loud, vibrato) in [(2.0, 0.0), (2.0, 0.01), (2.0, 0.03), (2.5, 0.01), (2.5, 0.03)] {
                    let x: Vec<f32> = (0..24_000).map(|i| {
                        let t = i as f64 / sr as f64;
                        let (ph, now) = (f * (t + vibrato * (TAU * 5.5 * t).sin() / (TAU * 5.5)), f * (1.0 + vibrato * (TAU * 5.5 * t).cos()));
                        let bump = |hz: f64, at: f64, wide: f64| (-((hz - at) / wide).powi(2)).exp();
                        (1..(8_000.0 / f) as usize).map(|k| { let hz = now * k as f64; (1.0 / k as f64 + 0.6 * bump(hz, 600.0, 120.0) + loud * bump(hz, vowel, 90.0)) * (TAU * ph * k as f64).sin() }).sum::<f64>() as f32 * 0.05
                    }).collect();
                    // (so loud a vowel pulls the pitch a little towards one of its own waves)
                    let got = analyse(&x, sr).median;
                    if (got as f64 / f - 1.0).abs() > 0.06 {
                        wrong.push(format!("a vowel at {vowel}, {loud} loud, vibrato {vibrato}, {f} Hz: {got}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    }

    /// Two detuned saws that beat, a deep tremolo and a bell that fades into noise are cut into single waves:
    /// they were cut several at a time, and sounded octaves high (#1914).
    #[test]
    fn high_sounds_that_beat_or_fade_into_noise_keep_their_pitch() {
        use std::f64::consts::TAU;
        let mut wrong = vec![];
        for sr in [44_100.0f32, 48_000.0, 96_000.0] {
            let saw = |t: f64, f: f64| (1..=(20_000.0 / f) as usize).map(|k| (t * f * k as f64 * TAU).sin() / k as f64).sum::<f64>();
            let mut is = |what: &str, f: f64, tol: f64, hiss: f64, y: &dyn Fn(f64) -> f64| {
                let mut r = crate::dsp_common::Rng(77);
                let x: Vec<f32> = (0..(sr * 0.5) as usize).map(|i| (y(i as f64 / sr as f64) + (r.next() * 2.0 - 1.0) as f64 * hiss) as f32).collect();
                let got = analyse(&x, sr).median as f64;
                if (got / f - 1.0).abs() > tol {
                    wrong.push(format!("{what}, {f} Hz at {sr}: {got}"));
                }
            };
            for f in [1_480.0, 2_794.0, 3_322.0, 3_729.0] {
                for hiss in [0.0, 0.01] {
                    is("detuned saws", f, 0.03, hiss, &|t| (saw(t, f) + saw(t + 0.0001, f * 2f64.powf(14.0 / 1200.0))) * 0.2);
                }
                is("a saw with tremolo", f, 0.03, 0.0, &|t| saw(t, f) * 0.2 * (1.0 + 0.9 * (TAU * 20.0 * t).sin()));
            }
            for (f, fade) in [(1_200.0, 10.0), (1_200.0, 40.0), (2_163.0, 20.0), (3_900.0, 20.0)] {
                is("a fading bell", f, 0.08, 0.01, &|t| ((f * t * TAU).sin() + 0.4 * (f * 2.76 * t * TAU).sin()) * (-fade * t).exp() * 0.3);
            }
        }
        assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    }

    /// Held with At the End on Loop, a decaying sound comes round without a click: its level went from
    /// almost nothing to its loudest between two samples (#1791).
    #[test]
    fn a_looped_note_comes_round_without_a_click() {
        let sr = 48_000.0f32;
        let x: Vec<f32> = (0..36_000).map(|i| { let t = i as f32 / sr; (t * 220.0 * std::f32::consts::TAU).sin() * 0.8 * (-t * 5.0).exp() }).collect();
        let src: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: sr, channels: vec![x] });
        let play = |end: f32| {
            let mut c = CycleBlend::new();
            c.prepare(sr, 512, 2);
            c.set_offline(true);
            c.set_param("target_zone", 0.0);
            c.set_sample(Some(src.clone()));
            for (k, v) in [("end", end), ("amp_from", 1.0), ("attack_from", 0.0)] {
                assert!(c.set_param(k, v), "{k}");
            }
            c.note_on(0, 45, 127);
            let mut out = vec![];
            for _ in 0..300 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                c.process(&mut io, 512);
                out.extend_from_slice(&io[0]);
            }
            out
        };
        let (held, looped) = (play(0.0), play(1.0));
        let step = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        // (the note from its loudest on, before it comes round, moves as fast as it ever does)
        let plain = step(&held[..20_000]);
        assert!(step(&looped[2_400..]) < plain * 1.15, "{} against {plain}", step(&looped[2_400..]));
        let loud = |x: &[f32]| crate::dsp_common::test_util::largest(x);
        assert!(loud(&looped[100_000..]) > loud(&held[..20_000]) * 0.6 && loud(&held[100_000..]) < loud(&held[..20_000]) * 0.2, "it goes round");
    }


    const SR: f32 = 48_000.0;

    /// A sample riding on a constant offset is cut into cycles as loud as the tone in it - never
    /// hundreds of times too loud, and never none - and so is one with no tone at all (#1248).
    #[test]
    fn a_sample_with_an_offset_plays_as_its_tone_does() {
        let n = SR as usize;
        let wave = |i: usize| (std::f32::consts::TAU * 220.0 * i as f32 / SR).sin();
        let cases: [(&str, Vec<f32>, f32); 5] = [
            ("up", (0..n).map(|i| 0.5 + 0.3 * wave(i)).collect(), 0.3),
            ("down", (0..n).map(|i| -0.5 + 0.3 * wave(i)).collect(), 0.3),
            ("one-sided", (0..n).map(|i| wave(i).max(0.0) * 0.5 + 0.01).collect(), 0.5),
            // (a steep start, then next to flat: the line through two samples of it meets zero far
            // before the start or past the end)
            ("rising", (0..n).map(|i| 0.5 + 0.4 * (1.0 - (-(i as f32) / 40.0).exp()) + 1e-5 * i as f32 * 0.1).collect(), 0.6),
            ("falling", (0..n).map(|i| 0.5 - 0.4 * (i as f32 / n as f32).powf(1.5)).collect(), 0.6),
        ];
        for (what, x, most) in cases {
            let a = analyse(&x, SR);
            assert!(!a.times.is_empty(), "{what}: no cycles");
            assert!(a.times.iter().all(|t| (0.0..=a.dur).contains(t)), "{what}: cut from the sample");
            assert!(a.rms_max < most, "{what}: {} loud", a.rms_max);
        }
        let plain = analyse(&(0..n).map(|i| 0.3 * wave(i)).collect::<Vec<_>>(), SR);
        let offset = analyse(&(0..n).map(|i| 0.5 + 0.3 * wave(i)).collect::<Vec<_>>(), SR);
        assert!((plain.rms_max - offset.rms_max).abs() < 0.01, "{} and {}", plain.rms_max, offset.rms_max);
    }

    /// A new Cycle Blend sample is analysed on a thread of its own - not the one asking for it -
    /// and the analysis is ready later. A sample let go takes its analysis with it: a new one
    /// (even at the freed address) isn't given it (#175: the view analysed on the window's thread
    /// and kept analyses by address). (Checked by the thread it ran on: a timing - asking against
    /// analysing - failed on a busy macOS Intel runner, where starting the thread took as long as
    /// the analysis - #732.)
    #[test]
    fn a_new_sample_is_analysed_off_the_window_thread() {
        let long = |hz: f32| -> Arc<dyn SampleSource> { Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: SR, channels: vec![tone(hz, 0.0, 60.0)] }) };
        let s = long(220.0);
        request_analysis(&s);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while analysis_ready(&s).is_none() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(analysis_ready(&s).is_some(), "the analysis came");
        let at = Arc::as_ptr(&s) as *const () as usize;
        let on = ANALYSED_ON.lock().unwrap().iter().rev().find(|(p, _)| *p == at).map(|(_, t)| *t);
        assert!(on.is_some_and(|t| t != std::thread::current().id()), "analysed on a thread of its own, not the asker's: {on:?}");
        drop(s);
        let fresh = long(220.0);
        assert!(analysis_ready(&fresh).is_none(), "a new sample isn't given a let-go one's analysis");
    }

    /// The audio thread's check for a ready analysis tells samples apart by address, without
    /// upgrading other devices' entries (an upgrade could leave it holding, and so freeing,
    /// another sample's last reference - #746): its own sample is found, another live one isn't,
    /// and one let go isn't. (Whether an upgrade happens can't be seen from outside: the check's
    /// own code is read too.)
    #[test]
    fn the_ready_check_never_holds_another_sample() {
        let one = |hz: f32| -> Arc<dyn SampleSource> { Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: SR, channels: vec![tone(hz, 0.0, 0.2)] }) };
        let (a, b) = (one(220.0), one(330.0));
        let wa = Arc::downgrade(&a);
        let wb = Arc::downgrade(&b);
        assert!(is_sample(&wa, &a) && is_sample(&wb, &b), "each found");
        assert!(!is_sample(&wb, &a) && !is_sample(&wa, &b), "not the other");
        drop(b);
        assert!(!is_sample(&wb, &a), "a let-go sample is no one");
        let src = crate::test_dir::repo_text("src/cycleblend.rs").expect("this file");
        let body = src.split("pub fn analysis_ready").nth(1).and_then(|r| r.split("\n}\n").next()).expect("analysis_ready");
        assert!(!body.contains(".upgrade()"), "analysis_ready upgrades no entry: {body}");
    }

    /// Blend mode with only sample B plays B (#143).
    #[test]
    fn blend_with_only_sample_b_plays() {
        let mut c = CycleBlend::new();
        c.prepare(SR, 512, 2);
        c.set_param("target_zone", 1.0);
        let b: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: SR, channels: vec![tone(220.0, 0.0, 1.0)] });
        c.set_sample(Some(b));
        c.set_param("cycles", 2.0);
        c.note_on(0, 57, 100);
        let mut peak = 0.0f32;
        for _ in 0..20 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            c.process(&mut io, 512);
            peak = io[0].iter().fold(peak, |m, x| m.max(x.abs()));
        }
        assert!(peak > 0.01, "{peak}");
    }

    /// A Stop's all-notes-off drops a note-on queued for the block: it doesn't start after it,
    /// held, with nothing to end it (#514).
    #[test]
    fn a_note_queued_before_a_stop_never_starts() {
        let mut c = CycleBlend::new();
        c.prepare(SR, 512, 2);
        let b: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: SR, channels: vec![tone(220.0, 0.0, 1.0)] });
        c.set_sample(Some(b));
        c.note_on(300, 57, 100);
        c.all_notes_off();
        let mut io = vec![vec![0.0f32; 512]; 2];
        c.process(&mut io, 512);
        assert!(c.v.iter().all(|v| !v.held), "no note held after the Stop");
    }

    /// Cycle Blend takes the pitch bend, the sustain pedal and the panic messages (#132, #249).
    #[test]
    fn cycle_blend_takes_bend_pedal_and_panic() {
        let mut c = CycleBlend::new();
        c.midi(0, [0xE0, 0x7F, 0x7F]);
        assert!((c.bend - 2.0).abs() < 0.01, "{}", c.bend);
        c.midi(0, [0xB0, 121, 0]);
        assert_eq!(c.bend, 0.0);
        c.note_on(0, 60, 100);
        c.midi(0, [0xB0, 64, 127]);
        c.note_off(0, 60);
        assert!(c.events.iter().all(|e| !(e.1 == 60 && e.2 == 0)), "held by the pedal");
        c.midi(0, [0xB0, 64, 0]);
        assert!(c.events.iter().any(|e| e.1 == 60 && e.2 == 0), "let go at pedal-up");
        c.midi(0, [0xB0, 64, 127]);
        c.midi(0, [0xB0, 123, 0]);
        assert!(!c.pedal && c.pedal_held.is_empty());
        // an NRPN's data after RPN 0, with no null RPN between, isn't the bend range (#1120)
        for m in [[0xB0, 101, 0], [0xB0, 100, 0], [0xB0, 6, 12], [0xB0, 99, 1], [0xB0, 98, 8], [0xB0, 6, 40], [0xE0, 0x7F, 0x7F]] {
            c.midi(0, m);
        }
        assert!((c.bend - 12.0).abs() < 0.01, "{}", c.bend);
    }

    /// A saw-like tone: `f0` Hz with a slow vibrato of `vib` semitones, decaying.
    fn tone(f0: f32, vib: f32, secs: f32) -> Vec<f32> {
        let mut ph = 0.0f32;
        (0..(secs * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                let f = f0 * 2f32.powf(vib * (std::f32::consts::TAU * 5.0 * t).sin() / 12.0);
                ph = (ph + f / SR).fract();
                let saw = (0..6).map(|h| (std::f32::consts::TAU * ph * (h + 1) as f32).sin() / (h + 1) as f32).sum::<f32>();
                saw * 0.5 * (-t * 1.5).exp()
            })
            .collect()
    }

    #[test]
    fn a_sound_is_cut_into_its_cycles_with_its_curves() {
        let a = analyse(&tone(220.0, 0.0, 2.0), SR);
        // about 220 cycles a second after the attack, each about 1/220 s long
        assert!((a.median - 220.0).abs() < 3.0, "median {}", a.median);
        assert!(a.cycles() > 380 && a.cycles() < 445, "{} cycles", a.cycles());
        // the amp curve falls as the tone decays; the attack is the start
        assert!(a.amp[10] > a.amp[a.cycles() - 10] * 3.0, "{} {}", a.amp[10], a.amp[a.cycles() - 10]);
        assert!(!a.attack.is_empty() && a.attack.len() < (0.6 * SR) as usize);
        // a vibrato shows in the pitch curve
        let v = analyse(&tone(220.0, 1.0, 2.0), SR);
        let (lo, hi) = v.pitch.iter().fold((f32::MAX, 0.0f32), |(l, h), p| (l.min(*p), h.max(*p)));
        assert!(hi / lo > 1.07, "vibrato range {lo}..{hi}");
    }

    struct Buf(Vec<f32>);
    impl SampleSource for Buf {
        fn sample_rate(&self) -> f32 {
            SR
        }
        fn num_channels(&self) -> usize {
            1
        }
        fn channel(&self, ch: usize) -> Option<&[f32]> {
            (ch == 0).then_some(self.0.as_slice())
        }
    }

    /// A key let go while no source is loaded stays let go: no voice is left to sound when the
    /// sources come back.
    #[test]
    fn a_note_off_with_no_source_is_kept() {
        let mut c = CycleBlend::new();
        c.prepare(SR, 512, 2);
        let load = |c: &mut CycleBlend, on: bool| {
            for k in [0.0, 1.0] {
                c.set_param("target_zone", k);
                c.set_sample(if on { Some(Arc::new(Buf(tone(220.0, 0.0, 1.0))) as Arc<dyn SampleSource>) } else { None });
            }
        };
        load(&mut c, true);
        let mut io = vec![vec![0.0f32; 512]; 2];
        c.note_on(0, 57, 120);
        c.process(&mut io, 512);
        assert!(c.v.iter().any(|v| v.on));
        load(&mut c, false);
        c.note_off(0, 57);
        c.process(&mut io, 512);
        assert!(!c.v.iter().any(|v| v.on), "the let-go note's voice ends");
        load(&mut c, true);
        c.process(&mut io, 512);
        assert!(io[0].iter().all(|v| v.abs() < 1e-6), "nothing sounds when the sources come back");
    }

    fn blend(a: Vec<f32>, b: Vec<f32>, set: &[(&str, f32)], note: u8) -> Vec<f32> {
        let mut c = CycleBlend::new();
        c.prepare(SR, 512, 2);
        for (k, s) in [(0.0, a), (1.0, b)] {
            c.set_param("target_zone", k);
            c.set_sample(Some(Arc::new(Buf(s))));
        }
        for (k, v) in set {
            c.set_param(k, *v);
        }
        c.note_on(0, note, 120);
        let mut out = vec![];
        for _ in 0..90 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            c.process(&mut io, 512);
            out.extend_from_slice(&io[0]);
        }
        out
    }

    /// A note held for minutes in Loop goes through its curves at the same speed as at first
    /// (#1121: past a minute or so an f32's step was too coarse, and it slowed down and stopped).
    #[test]
    fn a_long_held_note_keeps_its_speed() {
        let mut c = CycleBlend::new();
        c.prepare(SR, 480, 2);
        c.set_param("target_zone", 0.0);
        c.set_sample(Some(Arc::new(Buf(tone(220.0, 0.0, 0.5)))));
        c.note_on(0, 60, 120);
        let second = |c: &mut CycleBlend| {
            let at = c.v.iter().find(|v| v.on).expect("the note").t;
            for _ in 0..100 {
                c.process(&mut [vec![0.0f32; 480], vec![0.0; 480]], 480);
            }
            c.v.iter().find(|v| v.on).expect("the note").t - at
        };
        // (the note begins in the block after it)
        c.process(&mut [vec![0.0f32; 480], vec![0.0; 480]], 480);
        let first = second(&mut c);
        assert!(first > 0.5, "it moves: {first}");
        for t in [130.0, 600.0, 3600.0] {
            c.v.iter_mut().filter(|v| v.on).for_each(|v| v.t = t);
            let later = second(&mut c);
            assert!((later / first - 1.0).abs() < 0.001, "after {t} s: {later} a second, not {first}");
        }
    }

    /// Cycles taken from a bright 110 Hz sound played at C6 (1046.5 Hz) at 48 kHz: their
    /// harmonics past 22 are left out, so none folds back across the band - harmonic 44 landed
    /// at 1954 Hz (#776).
    #[test]
    fn cycles_played_high_have_no_folded_harmonics() {
        let saw: Vec<f32> = (0..(2.0 * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                (1..=200).map(|h| (std::f32::consts::TAU * 110.0 * h as f32 * t).sin() / h as f32).sum::<f32>() * 0.3
            })
            .collect();
        let x = blend(saw.clone(), saw, &[("pitch_from", 0.0), ("amp_from", 0.0), ("attack_from", 0.0)], 84);
        let x = &x[9600..9600 + 8192];
        let level = crate::inst::ep_bell_tests::level;
        let f0 = 440.0 * 2f32.powf((84.0 - 69.0) / 12.0);
        let body = level(x, f0, SR);
        assert!(body > 1e-3, "it plays: {body}");
        for h in [40.0, 44.0] {
            let folded = SR - f0 * h;
            let l = level(x, folded, SR);
            assert!(l < body * 1e-3, "harmonic {h} folded to {folded:.0} Hz: {l} against the note's {body}");
        }
    }

    /// With Attack From A and a 60 ms fade, a note's level doesn't dip after the attack sample
    /// (some 30 ms of it) ends, nor at Speed 10 % (#774).
    #[test]
    fn no_dip_after_the_attack_sample_ends() {
        for speed in [100.0, 10.0] {
            let x = blend(tone(220.0, 0.0, 2.0), tone(330.0, 0.0, 2.0), &[("pitch_from", 0.0), ("amp_from", 0.0), ("attack_from", 1.0), ("attack_len", 60.0), ("speed", speed)], 57);
            let win = |k: usize| x[k * 240..(k + 1) * 240].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let steady = (40..60).map(win).fold(0.0f32, f32::max);
            let low = (2..30).map(win).fold(f32::MAX, f32::min);
            assert!(low > steady * 0.75, "speed {speed}: the level falls to {low} against {steady} after the attack");
        }
    }

    #[test]
    fn the_note_plays_the_cycles_at_its_pitch() {
        // A's cycles, no pitch curve, no amp curve, no attack: a steady 440 Hz for A4
        let x = blend(tone(220.0, 0.0, 2.0), tone(330.0, 0.0, 2.0), &[("pitch_from", 0.0), ("amp_from", 0.0), ("attack_from", 0.0)], 69);
        let n = crossings(&x[4800..4800 + 24_000]) as f32 / 0.5;
        assert!((n - 440.0).abs() < 12.0, "{n} Hz");
    }

    /// Cycle Blend plays in the Set's tuning: an octave up for its key, twice the pitch (#138).
    #[test]
    fn the_note_follows_the_tuning() {
        let play = || blend(tone(220.0, 0.0, 2.0), tone(330.0, 0.0, 2.0), &[("pitch_from", 0.0), ("amp_from", 0.0), ("attack_from", 0.0)], 69);
        let plain = crossings(&play()[4800..28_800]) as f32;
        let mut table = [0.0f32; 128];
        table[69] = 1200.0;
        let tuned = crossings(&soundcraft_dsp::with_tuning(Some(&table), play)[4800..28_800]) as f32;
        assert!((tuned / plain - 2.0).abs() < 0.1, "{plain} -> {tuned}");
    }

    #[test]
    fn each_aspect_comes_from_the_chosen_source() {
        let (a, b) = (tone(220.0, 0.0, 2.0), tone(330.0, 1.5, 2.0));
        let loud = |x: &[f32], from: usize, to: usize| x[from..to].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        // Amp From A: the decay of A shows; Flat: it doesn't
        let amp_a = blend(a.clone(), b.clone(), &[("amp_from", 1.0), ("attack_from", 0.0)], 60);
        let flat = blend(a.clone(), b.clone(), &[("amp_from", 0.0), ("attack_from", 0.0)], 60);
        let decay = |x: &[f32]| loud(x, 2400, 9600) / loud(x, 38_400, 45_600).max(1e-6);
        assert!(decay(&amp_a) > 2.0 && decay(&flat) < 1.3, "{} {}", decay(&amp_a), decay(&flat));
        // Pitch From B (a vibrato): the cycles' lengths wobble; Note Only: they don't
        let wobble = |x: &[f32]| {
            let ups: Vec<usize> = x.windows(2).enumerate().skip(9600).take(24_000).filter(|(_, w)| w[0] <= 0.0 && w[1] > 0.0).map(|(i, _)| i).collect();
            let gaps: Vec<f32> = ups.windows(2).map(|w| (w[1] - w[0]) as f32).collect();
            let (lo, hi) = gaps.iter().fold((f32::MAX, 0.0f32), |(l, h), g| (l.min(*g), h.max(*g)));
            hi / lo
        };
        let pb = blend(a.clone(), b.clone(), &[("pitch_from", 2.0), ("amp_from", 0.0), ("attack_from", 0.0)], 60);
        let pn = blend(a.clone(), b.clone(), &[("pitch_from", 0.0), ("amp_from", 0.0), ("attack_from", 0.0)], 60);
        assert!(wobble(&pb) > wobble(&pn) + 0.05, "{} {}", wobble(&pb), wobble(&pn));
        // Blend: the cycles of both, everything bounded
        let mix = blend(a, b, &[("cycles", 2.0), ("blend", 50.0)], 60);
        assert!(mix.iter().all(|v| v.is_finite() && v.abs() < 4.0) && loud(&mix, 0, mix.len()) > 0.01);
    }
}

/// A Cycle Blend sample's analysis is made once, before the engine's lock, and found there; it
/// lives with its sample, and a new sample gets its own (#49, #175).
#[cfg(test)]
mod analysis_cache_tests {
    use super::*;

    fn tone(f: f32) -> Arc<dyn SampleSource> {
        let ch = (0..24_000).map(|i| (i as f32 * f * std::f32::consts::TAU / 48_000.0).sin() * 0.5).collect();
        Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![ch] })
    }

    #[test]
    fn an_analysis_is_made_once_and_lives_with_its_sample() {
        let s = tone(220.0);
        let a = analysis_of(&s);
        assert!(Arc::ptr_eq(&a, &analysis_of(&s)), "found, not made again");
        // set_sample only finds it: no analysis under the engine's lock
        let mut cb = CycleBlend::new();
        let (allocs, _, _) = crate::alloc_count::count(|| cb.set_sample(Some(s.clone())));
        assert!(allocs <= 2, "{allocs} allocations: the analysis ran again");
        // gone with its sample: another sample gets its own
        drop((cb, s));
        let other = tone(330.0);
        let b = analysis_of(&other);
        assert!(!Arc::ptr_eq(&a, &b));
    }
}

/// Playing live, a new source is analysed on a thread of its own: `set_sample` hands it over
/// at once, and the device takes the analysis up in `process` when it is ready (#175).
#[cfg(test)]
mod background_analysis_tests {
    use super::*;

    #[test]
    fn a_live_source_is_analysed_off_the_engine() {
        let ch = (0..96_000).map(|i| (i as f32 * 277.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5).collect();
        let s: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![ch] });
        let mut cb = CycleBlend::new();
        cb.set_offline(false);
        cb.prepare(48_000.0, 512, 2);
        cb.set_sample(Some(s.clone()));
        assert!(cb.src[0].is_none() && cb.pending[0].is_some(), "not analysed under the engine's lock");
        let mut io = vec![vec![0.0f32; 512]; 2];
        let t0 = std::time::Instant::now();
        while cb.src[0].is_none() && t0.elapsed() < std::time::Duration::from_secs(20) {
            std::thread::sleep(std::time::Duration::from_millis(5));
            cb.process(&mut io, 512);
        }
        assert!(cb.src[0].is_some() && cb.pending[0].is_none(), "taken up when ready");
        assert!(Arc::ptr_eq(cb.src[0].as_ref().unwrap(), &analysis_of(&s)), "the one kept for the sample");
    }
}

/// With every voice held, a two-note chord sounds both its notes (#833: every held voice sits at
/// level 1.0, so the "quietest" was slot 0 each time and the chord's notes took each other's).
#[cfg(test)]
mod voice_steal_tests {
    use super::*;

    #[test]
    fn a_chord_on_full_polyphony_sounds_both_notes() {
        let mut c = CycleBlend::new();
        c.prepare(48_000.0, 512, 2);
        let sine: Vec<f32> = (0..48_000).map(|i| (i as f32 * std::f32::consts::TAU * 220.0 / 48_000.0).sin() * 0.5).collect();
        c.set_sample(Some(Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![sine] }) as Arc<dyn SampleSource>));
        let mut io = vec![vec![0.0f32; 512]; 2];
        for n in 0..VOICES as u8 {
            c.note_on(0, 40 + n, 100);
        }
        c.process(&mut io, 512);
        assert_eq!(c.v.iter().filter(|v| v.on).count(), VOICES, "every voice held");
        c.note_on(0, 70, 100);
        c.note_on(0, 74, 100);
        c.process(&mut io, 512);
        let notes: Vec<u8> = c.v.iter().filter(|v| v.on).map(|v| v.note).collect();
        assert!(notes.contains(&70) && notes.contains(&74), "both chord notes sound: {notes:?}");
    }
}
