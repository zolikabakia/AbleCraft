//! Separate Stems: a stereo mix split into vocals, drums, bass and the rest - by signal
//! processing, no trained model. The short-time spectrum (2048-point windows, 75 % overlap) is
//! split twice: steady tones from short hits (each bin's level compared with its median along
//! time and its median across frequency: harmonic / percussive separation), then the tones by
//! where they sit - the low end is the bass, what is in the middle of the stereo picture in the
//! voice range is the vocals, the rest is the rest. The four masks add up to one in every bin,
//! so the stems add back up to the mix. It works best on stereo mixes with a centred voice; it
//! is a rough split, not a studio one.

use crate::fft::{Complex32, Fft};

const N: usize = 2048;
const HOP: usize = N / 4;
/// How many frames / bins each median looks across.
const MED: usize = 17;

/// The stems' names, in the order `separate` returns them.
pub const STEM_NAMES: [&str; 4] = ["Vocals", "Drums", "Bass", "Other"];

fn hann() -> Vec<f32> {
    (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos()).collect()
}

/// The median of `v` (changes its order).
fn median(v: &mut [f32]) -> f32 {
    let m = v.len() / 2;
    *v.select_nth_unstable_by(m, |a, b| a.total_cmp(b)).1
}

/// The short-time spectra of `x`: frames of `N / 2 + 1` bins, one every `HOP` samples (the
/// signal padded by half a window at each end).
fn stft(x: &[f32], win: &[f32], fft: &Fft) -> Vec<Vec<Complex32>> {
    let pad = N / 2;
    let frames = (x.len() + 2 * pad).div_ceil(HOP);
    let get = |i: isize| if i >= 0 && (i as usize) < x.len() { x[i as usize] } else { 0.0 };
    (0..frames)
        .map(|f| {
            let start = (f * HOP) as isize - pad as isize;
            let mut buf: Vec<Complex32> = (0..N).map(|k| Complex32::new(get(start + k as isize) * win[k], 0.0)).collect();
            fft.process(&mut buf);
            buf.truncate(N / 2 + 1);
            buf
        })
        .collect()
}

/// Back from spectra to `len` samples (overlap-add, the window applied again and the overlap's
/// sum divided out).
fn istft(spec: &[Vec<Complex32>], len: usize, win: &[f32], ifft: &Fft) -> Vec<f32> {
    let pad = N / 2;
    let mut out = vec![0.0f32; len + 2 * pad + N];
    let mut norm = vec![0.0f32; out.len()];
    let mut buf = vec![Complex32::default(); N];
    for (f, s) in spec.iter().enumerate() {
        buf[..=N / 2].copy_from_slice(&s[..=N / 2]);
        for k in 1..N / 2 {
            buf[N - k] = s[k].conj();
        }
        ifft.process(&mut buf);
        let at = f * HOP;
        for k in 0..N {
            out[at + k] += buf[k].re / N as f32 * win[k];
            norm[at + k] += win[k] * win[k];
        }
    }
    (0..len).map(|i| if norm[i + pad] > 1e-6 { out[i + pad] / norm[i + pad] } else { 0.0 }).collect()
}

/// A rising step from 0 at `a` to 1 at `b` (Hz).
fn ramp(f: f32, a: f32, b: f32) -> f32 {
    ((f - a) / (b - a)).clamp(0.0, 1.0)
}

/// The longest recording Separate Stems takes: it holds the whole file's spectra at once, and
/// past this a long recording would use up the memory (and AbleCraft would be stopped).
pub const MAX_SECS: f32 = 600.0;

/// Whether a recording of `frames` at `sr` is short enough to separate: up to `MAX_SECS` at
/// 48 kHz, counted in frames (the stems' memory follows the frames, not the seconds: ten
/// minutes at 96 kHz passed and held twice as much - #501).
pub fn fits(frames: usize, sr: f32) -> bool {
    frames as f32 / sr.max(1.0) <= MAX_SECS && frames <= (MAX_SECS * 48_000.0) as usize
}

/// Samples of a block worked out at once (30 s at 48 kHz), and the margin read on each side
/// so its middle comes out as it would from the whole file: the time medians reach 8 frames
/// and a frame's window one more.
const BLOCK: usize = 2_812 * HOP;
const MARGIN: usize = 20 * HOP;

/// Splits a mix (one or two channels at `sr`) into vocals, drums, bass and other - each with
/// the mix's channels and length - a block at a time, so the spectra of the whole file are
/// never held at once (about 92 bytes per time-frequency bin: 10 GB for 10 minutes at 96 kHz,
/// #501). `go` is told how much is done (0..1) before each block, and stops it by saying false:
/// None then.
pub fn separate(ch: &[Vec<f32>], sr: f32, go: &dyn Fn(f32) -> bool) -> Option<[Vec<Vec<f32>>; 4]> {
    separate_in_blocks(ch, sr, BLOCK, go)
}

/// `separate`, `block` samples (a whole number of hops) at a time.
fn separate_in_blocks(ch: &[Vec<f32>], sr: f32, block: usize, go: &dyn Fn(f32) -> bool) -> Option<[Vec<Vec<f32>>; 4]> {
    let len = ch.first().map(|c| c.len()).unwrap_or(0);
    if len <= block + 2 * MARGIN {
        return go(0.0).then(|| separate_whole(ch, sr));
    }
    let mut out: [Vec<Vec<f32>>; 4] = std::array::from_fn(|_| ch.iter().map(|_| vec![0.0f32; len]).collect());
    let mut s = 0;
    while s < len {
        if !go(s as f32 / len as f32) {
            return None;
        }
        let (a, b) = (s.saturating_sub(MARGIN), (s + block + MARGIN).min(len));
        let part: Vec<Vec<f32>> = ch.iter().map(|c| c[a..b].to_vec()).collect();
        let stems = separate_whole(&part, sr);
        let end = (s + block).min(len);
        for (o, st) in out.iter_mut().zip(stems.iter()) {
            for (oc, sc) in o.iter_mut().zip(st.iter()) {
                oc[s..end].copy_from_slice(&sc[s - a..end - a]);
            }
        }
        s = end;
    }
    Some(out)
}

/// The separation of the whole of `ch` at once.
fn separate_whole(ch: &[Vec<f32>], sr: f32) -> [Vec<Vec<f32>>; 4] {
    let len = ch.first().map(|c| c.len()).unwrap_or(0);
    let left = ch.first().cloned().unwrap_or_default();
    let right = ch.get(1).cloned().unwrap_or_else(|| left.clone());
    let fwd = crate::fft::forward(N);
    let win = hann();
    let (sl, sr_) = (stft(&left, &win, &fwd), stft(&right, &win, &fwd));
    let (frames, bins) = (sl.len(), N / 2 + 1);
    // the mix's level in each bin: of the two sides' levels, not of their sum - in that a sound whose
    // sides are opposite isn't there, and it went half into the drums (#1350)
    let mag: Vec<Vec<f32>> = (0..frames).map(|f| (0..bins).map(|k| (sl[f][k].norm() + sr_[f][k].norm()) * 0.5).collect()).collect();
    // harmonic: the median along time; percussive: the median across frequency
    let half = MED / 2;
    let mut harm = vec![vec![0.0f32; bins]; frames];
    let mut perc = vec![vec![0.0f32; bins]; frames];
    let mut w = [0.0f32; MED];
    for f in 0..frames {
        for k in 0..bins {
            let mut n = 0;
            for j in f.saturating_sub(half)..(f + half + 1).min(frames) {
                w[n] = mag[j][k];
                n += 1;
            }
            harm[f][k] = median(&mut w[..n]);
            let mut n = 0;
            for j in k.saturating_sub(half)..(k + half + 1).min(bins) {
                w[n] = mag[f][j];
                n += 1;
            }
            perc[f][k] = median(&mut w[..n]);
        }
    }
    let hz = |k: usize| k as f32 * sr / N as f32;
    let mut stems: [Vec<Vec<Complex32>>; 8] = Default::default();
    for s in stems.iter_mut() {
        *s = vec![vec![Complex32::default(); bins]; frames];
    }
    for f in 0..frames {
        for k in 0..bins {
            let (h, p) = (harm[f][k] * harm[f][k], perc[f][k] * perc[f][k]);
            let mh = if h + p > 1e-12 { h / (h + p) } else { 0.5 };
            let mp = 1.0 - mh;
            // the low end is the bass (all of it under 120 Hz, none over 250)
            let fq = hz(k);
            let bass = 1.0 - ramp(fq, 120.0, 250.0);
            // the middle of the stereo picture, in the voice's range
            let (l, r) = (sl[f][k], sr_[f][k]);
            let centre = (1.0 - (l - r).norm() / (l.norm() + r.norm() + 1e-9)).clamp(0.0, 1.0).powi(4);
            let band = ramp(fq, 150.0, 250.0) * (1.0 - ramp(fq, 6000.0, 10_000.0));
            let voc = centre * band;
            let masks = [mh * (1.0 - bass) * voc, mp, mh * bass, mh * (1.0 - bass) * (1.0 - voc)];
            for (i, m) in masks.iter().enumerate() {
                stems[i * 2][f][k] = l * *m;
                stems[i * 2 + 1][f][k] = r * *m;
            }
        }
    }
    let two = ch.len() > 1;
    let outs: Vec<Vec<f32>> = crate::par::map(stems.as_ref(), |s| {
        // (stft and istft lock the plan once per frame; the stems are each transformed on their own core with their own plan)
        let inv = crate::fft::inverse(N);
        istft(s, len, &hann(), &inv)
    });
    let mut it = outs.into_iter();
    std::array::from_fn(|_| {
        let l = it.next().unwrap_or_default();
        let r = it.next().unwrap_or_default();
        if two { vec![l, r] } else { vec![l] }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mix_comes_apart_into_its_stems() {
        let sr = 44_100.0f32;
        let n = (sr * 3.0) as usize;
        let tau = std::f32::consts::TAU;
        // a centred "voice" (440 Hz with harmonics), clicks every quarter second, a 55 Hz bass,
        // and a 1 kHz tone hard left
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        let mut rng = crate::dsp_common::Rng(1);
        for i in 0..n {
            let t = i as f32 / sr;
            let voice = (0..4).map(|h| (tau * 440.0 * (h + 1) as f32 * t).sin() / (h + 1) as f32).sum::<f32>() * 0.2;
            let bass = (tau * 55.0 * t).sin() * 0.3;
            let left_only = (tau * 1000.0 * t).sin() * 0.15;
            let k = i % (sr as usize / 4);
            // (drawn every sample, used in a click)
            let noise = rng.bi();
            let click = if k < 300 { noise * (1.0 - k as f32 / 300.0) * 0.8 } else { 0.0 };
            l[i] = voice + bass + left_only + click;
            r[i] = voice + bass + click;
        }
        let [vocals, drums, bass, other] = separate(&[l.clone(), r.clone()], sr, &|_| true).unwrap();
        let energy = |x: &[f32], f: &dyn Fn(usize) -> bool| x.iter().enumerate().skip(4410).take(n - 8820).filter(|(i, _)| f(*i)).map(|(_, v)| v * v).sum::<f32>();
        let at_clicks = |i: usize| i % (sr as usize / 4) < 300;
        let between = |i: usize| !at_clicks(i);
        // the drums stem is the clicks: far louder at them than between them
        let d = (energy(&drums[0], &at_clicks) / 300.0) / (energy(&drums[0], &between) / (sr / 4.0 - 300.0)).max(1e-9);
        assert!(d > 20.0, "drums at clicks vs between: {d}");
        // the bass is the 55 Hz tone (in both sides), the vocals the centred 440, the left-only
        // tone in Other: each stem holds most of its own part
        let tone = |x: &[f32], hz: f32| {
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, v) in x.iter().enumerate().skip(4410).take(n - 8820) {
                let a = i as f64 * hz as f64 / sr as f64 * std::f64::consts::TAU;
                re += *v as f64 * a.cos();
                im += *v as f64 * a.sin();
            }
            (re * re + im * im).sqrt()
        };
        let share = |hz: f32, stem: &[Vec<f32>], side: usize| {
            let all: f64 = [&vocals, &drums, &bass, &other].iter().map(|s| tone(&s[side], hz)).sum();
            tone(&stem[side], hz) / all.max(1e-9)
        };
        assert!(share(55.0, &bass, 1) > 0.8, "bass {}", share(55.0, &bass, 1));
        assert!(share(440.0, &vocals, 1) > 0.6, "voice {}", share(440.0, &vocals, 1));
        assert!(share(1000.0, &other, 0) > 0.6, "left tone {}", share(1000.0, &other, 0));
        // and the stems add back up to the mix
        let worst = (8820..n - 8820).map(|i| (vocals[0][i] + drums[0][i] + bass[0][i] + other[0][i] - l[i]).abs()).fold(0.0f32, f32::max);
        assert!(worst < 1e-3, "sum differs by {worst}");
    }

    /// A wide sound whose two sides are opposite stays in Other, and clicks between them in Drums:
    /// half of it was put in each (#1350).
    #[test]
    fn a_sound_with_opposite_sides_keeps_its_stem() {
        let sr = 44_100.0f32;
        let n = (sr * 2.0) as usize;
        let click = |i: usize| i % 11_025 < 200;
        let mut rng = crate::dsp_common::Rng(3);
        for (part, own) in [(0, 3), (1, 1)] {
            let l: Vec<f32> = (0..n).map(|i| {
                let noise = rng.bi();
                if part == 0 { (std::f32::consts::TAU * 1000.0 * i as f32 / sr).sin() * 0.3 } else if click(i) { noise * 0.5 } else { 0.0 }
            }).collect();
            let r: Vec<f32> = l.iter().map(|v| -v).collect();
            let stems = separate(&[l, r], sr, &|_| true).unwrap();
            let energy = |s: &[Vec<f32>]| s.iter().flat_map(|c| &c[4_410..n - 4_410]).map(|v| v * v).sum::<f32>();
            let share = energy(&stems[own]) / stems.iter().map(|s| energy(s)).sum::<f32>();
            assert!(share > 0.8, "sound {part}: {share} of it in its own stem");
        }
    }
}

/// Worked a block at a time, the stems come out as from the whole file at once (#501).
#[cfg(test)]
mod block_tests {
    use super::*;

    #[test]
    fn blocks_give_the_same_stems_as_the_whole() {
        let sr = 22_050.0f32;
        let n = (sr * 6.0) as usize;
        let mut rng = crate::dsp_common::Rng(7);
        let mut sig = |k: f32| -> Vec<f32> {
            (0..n).map(|i| {
                let noise = rng.next() - 0.5;
                let t = i as f32 / sr;
                (t * 220.0 * k * std::f32::consts::TAU).sin() * 0.3 + (t * 55.0 * std::f32::consts::TAU).sin() * 0.2 + if i % 5_000 < 200 { noise * 0.8 } else { 0.0 }
            }).collect()
        };
        let ch = vec![sig(1.0), sig(1.5)];
        let whole = separate_whole(&ch, sr);
        let blocks = separate_in_blocks(&ch, sr, 40 * HOP, &|_| true).unwrap();
        // (stopped half way, and told how far it was)
        let told = std::cell::RefCell::new(vec![]);
        let half = separate_in_blocks(&ch, sr, 40 * HOP, &|d| { told.borrow_mut().push(d); d < 0.5 });
        assert!(half.is_none() && told.borrow().windows(2).all(|w| w[0] < w[1]) && told.borrow().last().is_some_and(|d| (0.5..1.0).contains(d)), "{told:?}");
        for (w, b) in whole.iter().zip(blocks.iter()) {
            for (wc, bc) in w.iter().zip(b.iter()) {
                let worst = wc.iter().zip(bc).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
                assert!(worst < 1e-4, "a stem differs by {worst}");
            }
        }
        assert!(fits(48_000 * 600, 96_000.0) && !fits(48_000 * 600 + 1, 96_000.0), "counted in frames");
    }
}
