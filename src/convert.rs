//! Convert Drums / Melody / Harmony to New MIDI Track (round 153): an audio clip's sound
//! worked out as notes, on a new MIDI track that plays them. AbleCraft's own simple analysis:
//! - Drums: the hits (sudden rises of energy), each sorted into kick, snare or hi-hat by where
//!   its energy lies (low, middle, high);
//! - Melody: the pitch followed every 10 ms (the Tuner's detector), held pitches become notes;
//! - Harmony: for each beat, how strong each of the 12 pitch classes is (from a spectrum), and
//!   the major or minor chord that fits best; repeated chords join.

use crate::app::{App, ClipSel};
use crate::model::*;

use crate::fft::Complex32;
use soundcraft_dsp::biquad::{Biquad, FilterType};

/// A mono copy of `ch` from `a` to `b`.
fn mono(ch: &[Vec<f32>], a: usize, b: usize) -> Vec<f32> {
    let n = ch.len().max(1) as f32;
    (a..b).map(|i| ch.iter().map(|c| c.get(i).copied().unwrap_or(0.0)).sum::<f32>() / n).collect()
}

fn band_energy(x: &[f32], kind: FilterType, f: f32, sr: f32) -> f32 {
    let mut b = Biquad::design(kind, f, 0.707, 0.0, sr);
    x.iter().map(|v| b.process_sample(*v).powi(2)).sum()
}

/// Drum hits in `x` (mono, at `sr`): (frame, note, velocity) - kick 36, snare 38, hi-hat 42.
pub fn drum_hits(x: &[f32], sr: f32) -> Vec<(usize, u8, u8)> {
    let on = crate::editops::onset_frames(&[x.to_vec()], sr, 0, x.len());
    let win = (sr * 0.05) as usize;
    let mut out = vec![];
    for (k, &f) in on.iter().enumerate() {
        let end = on.get(k + 1).copied().unwrap_or(x.len()).min(f + win).min(x.len());
        if end <= f + 16 {
            continue;
        }
        let seg = &x[f..end];
        let peak = seg.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        if peak < 0.01 {
            continue;
        }
        let low = band_energy(seg, FilterType::LowPass, 150.0, sr);
        let high = band_energy(seg, FilterType::HighPass, 5000.0, sr);
        let all: f32 = seg.iter().map(|v| v * v).sum::<f32>().max(1e-12);
        let note = if low / all > 0.5 {
            36
        } else if high / all > 0.35 {
            42
        } else {
            38
        };
        let vel = (40.0 + peak.min(1.0) * 87.0).round() as u8;
        out.push((f, note, vel));
    }
    out
}

/// A melody in `x`: (start frame, end frame, note, velocity), from the pitch followed every
/// 10 ms; pitches held at least 60 ms become notes, quiet or unclear parts are rests.
pub fn melody_notes(x: &[f32], sr: f32) -> Vec<(usize, usize, u8, u8)> {
    // (at least a frame's step and a short window: at a rate under 100 Hz the step was 0 and
    // the frames never ended - #504)
    let hop = ((sr * 0.01) as usize).max(1);
    let win = ((sr * 0.064) as usize).max(2);
    // every frame's pitch worked out side by side over the processor's cores
    let starts: Vec<usize> = (0..).map(|k| k * hop).take_while(|i| i + win <= x.len()).collect();
    let frames = crate::par::map(&starts, |&i| {
        let w = &x[i..i + win];
        let rms = (w.iter().map(|v| v * v).sum::<f32>() / win as f32).sqrt();
        let p = if rms > 0.01 {
            crate::fx4::detect_pitch(w, sr).filter(|(_, c)| *c > 0.6).map(|(f, _)| (69.0 + 12.0 * (f / 440.0).log2()).round().clamp(0.0, 127.0) as u8)
        } else {
            None
        };
        (p, rms)
    });
    let (mut track, level): (Vec<Option<u8>>, Vec<f32>) = frames.into_iter().unzip();
    // a little smoothing: a lone different frame takes its neighbours' note
    for k in 1..track.len().saturating_sub(1) {
        if track[k - 1] == track[k + 1] && track[k] != track[k - 1] {
            track[k] = track[k - 1];
        }
    }
    let min_frames = 6;
    let mut out = vec![];
    let mut k = 0;
    while k < track.len() {
        let Some(n) = track[k] else {
            k += 1;
            continue;
        };
        let mut j = k;
        while j < track.len() && track[j] == Some(n) {
            j += 1;
        }
        if j - k >= min_frames {
            let peak = level[k..j].iter().fold(0.0f32, |m, v| m.max(*v));
            let vel = (50.0 + (peak * 4.0).min(1.0) * 70.0).round() as u8;
            out.push((k * hop, j * hop + win / 2, n, vel));
        }
        k = j;
    }
    out
}

/// The chord in `x` (one stretch of sound at `sr`): its root (0 = C) and whether it is minor,
/// or None when nothing tonal stands out.
pub fn chord_of(x: &[f32], sr: f32) -> Option<(u8, bool)> {
    let n = x.len().next_power_of_two().clamp(1024, 16384);
    let mut buf: Vec<Complex32> = (0..n).map(|i| {
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
        Complex32::new(x.get(i).copied().unwrap_or(0.0) * w, 0.0)
    }).collect();
    crate::fft::forward(n).process(&mut buf);
    let mut chroma = [0.0f32; 12];
    for (k, c) in buf.iter().enumerate().take(n / 2).skip(1) {
        let f = k as f32 * sr / n as f32;
        if !(60.0..=2000.0).contains(&f) {
            continue;
        }
        let pc = ((69.0 + 12.0 * (f / 440.0).log2()).round() as i32).rem_euclid(12) as usize;
        chroma[pc] += c.norm();
    }
    let total: f32 = chroma.iter().sum();
    if total < 1e-3 {
        return None;
    }
    let mut best = (0.0f32, 0u8, false);
    for root in 0..12u8 {
        for minor in [false, true] {
            let third = if minor { 3 } else { 4 };
            let s = chroma[root as usize] + chroma[(root as usize + third) % 12] + chroma[(root as usize + 7) % 12];
            if s > best.0 {
                best = (s, root, minor);
            }
        }
    }
    (best.0 / total > 0.35).then_some((best.1, best.2))
}

/// What Convert works on: the selected audio clip, where it is, and its played part in beats.
struct Source {
    ti: usize,
    clip: Clip,
    slot: Option<usize>,
    arr_start: Option<f64>,
    b0: f64,
    b1: f64,
    /// An arrangement clip: how long it is placed, where its play begins and where its loop
    /// starts in the converted piece (`b0` on) - the MIDI clip plays as the audio did (#829)
    arr_len: f64,
    play_at: f64,
    loop_at: Option<f64>,
}

/// The most audio Convert to MIDI analyses in one go (seconds).
pub const CONVERT_MAX_SECS: f32 = 300.0;

impl App {
    fn convert_source(&mut self) -> Option<Source> {
        let src = match self.sel.clip()? {
            ClipSel::Slot(ti, s) => {
                let c = self.song.tracks.get(ti)?.slots.get(s)?.clone()?;
                // (to its End when it doesn't loop: past it is audio never heard - #118)
                let b1 = clip_end(&c).max(c.start_marker + 0.25);
                Source { ti, b0: c.start_marker, b1, clip: c, slot: Some(s), arr_start: None, arr_len: 0.0, play_at: 0.0, loop_at: None }
            }
            ClipSel::Arr(ti, k) => {
                let a = self.song.tracks.get(ti)?.arrangement.get(k)?.clone();
                // (one pass of what it plays, from where its play begins through its loop: past
                // the loop's end the audio read straight on instead of wrapping - #118)
                let b0 = clip_pos(&a.clip, a.offset);
                // (a looping clip placed longer than one pass: its whole loop is converted, from
                // the loop start or from where its play begins if that is earlier, so the MIDI
                // clip loops the same region and is placed as long - it became one partial pass,
                // looping from where the play began - #829)
                let looped = a.clip.looping && b0 + a.len > clip_end(&a.clip) + 1e-9;
                let ls = a.clip.loop_start.clamp(0.0, clip_end(&a.clip) - 0.0625);
                let from = if looped { b0.min(ls) } else { b0 };
                let b1 = if looped { clip_end(&a.clip) } else { (b0 + a.len).min(clip_end(&a.clip)) }.max(from + 0.25);
                Source { ti, b0: from, b1, clip: a.clip, slot: None, arr_start: Some(a.start), arr_len: a.len, play_at: b0 - from, loop_at: looped.then_some(ls - from) }
            }
        };
        if !src.clip.is_audio() {
            self.notify("Select an audio clip to convert");
            return None;
        }
        Some(src)
    }

    /// Convert to New MIDI Track: `what` is "drums", "melody" or "harmony".
    pub fn convert_to_midi(&mut self, what: &str) {
        let Some(src) = self.convert_source() else { return };
        let Some(data) = src.clip.audio.as_ref().and_then(|a| a.data.clone()) else {
            self.notify("The clip's audio isn't loaded");
            return;
        };
        let tempo = self.song.tempo;
        let sr = data.sr.max(1.0);
        let len = data.ch().first().map(|c| c.len()).unwrap_or(0);
        let frame_at = |b: f64| ((audio_secs(&src.clip, b, tempo) * sr as f64).max(0.0) as usize).min(len);
        let (f0, f1) = (frame_at(src.b0), frame_at(src.b1));
        if f1 <= f0 + 1024 {
            self.notify("The clip is too short to convert");
            return;
        }
        // (the analysis runs while the window waits: past a few minutes it would seem frozen)
        if (f1 - f0) as f32 / sr > CONVERT_MAX_SECS {
            self.notify(&format!("Convert to MIDI takes up to {} minutes of audio: select a shorter part of the clip", (CONVERT_MAX_SECS / 60.0) as u32));
            return;
        }
        let x = mono(data.ch(), f0, f1);
        // (each frame back to its beat through the clip's own warping, from where it begins:
        // a straight line from the first frame to the last put a stretched or warped clip's
        // notes at the wrong times - #118)
        let beat = |f: usize| (crate::editops::beat_of_secs(&src.clip, (f0 + f) as f64 / sr as f64, tempo) - src.b0).max(0.0);
        let note = |pitch: u8, start: f64, len: f64, vel: u8| Note { pitch, start, len: len.max(1.0 / 64.0), vel, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        let (notes, instrument, label): (Vec<Note>, &str, &str) = match what {
            "drums" => (drum_hits(&x, sr).into_iter().map(|(f, p, v)| note(p, beat(f), 0.25, v)).collect(), "drum_synth", "Drums"),
            "melody" => (melody_notes(&x, sr).into_iter().map(|(a, b, p, v)| note(p, beat(a), beat(b) - beat(a), v)).collect(), "subtractive_synth", "Melody"),
            _ => {
                // a chord a beat, repeated chords joined
                let mut v: Vec<Note> = vec![];
                let mut last: Option<((u8, bool), f64)> = None;
                let mut b = 0.0;
                let total = src.b1 - src.b0;
                let flush = |ch: Option<((u8, bool), f64)>, end: f64, v: &mut Vec<Note>| {
                    if let Some(((root, minor), start)) = ch {
                        let base = 48 + root;
                        for iv in [0u8, if minor { 3 } else { 4 }, 7] {
                            v.push(note(base + iv, start, end - start, 90));
                        }
                    }
                };
                while b < total - 1e-6 {
                    let e = (b + 1.0).min(total);
                    let (a, z) = (frame_at(src.b0 + b).saturating_sub(f0), frame_at(src.b0 + e).saturating_sub(f0).min(x.len()));
                    let c = if z > a + 512 { chord_of(&x[a..z], sr) } else { None };
                    match (last, c) {
                        (Some((lc, _)), Some(cc)) if lc == cc => {}
                        _ => {
                            flush(last, b, &mut v);
                            last = c.map(|cc| (cc, b));
                        }
                    }
                    b = e;
                }
                flush(last, total, &mut v);
                (v, "epiano", "Harmony")
            }
        };
        if notes.is_empty() {
            self.notify(&format!("No {} found in the clip", label.to_lowercase()));
            return;
        }
        let Some(dev) = self.song.device(instrument) else { return };
        self.sel.set_track(TrackRef::Track(src.ti));
        let nt = self.insert_track(TrackKind::Midi);
        let t = &mut self.song.tracks[nt];
        t.name = format!("{} {label}", src.clip.name);
        // (in the place of the default MIDI track's instrument, if it has one: never two)
        let _ = t.put_device(dev, None, &[]);
        let mut midi = Clip::midi(&format!("{} {label}", src.clip.name), src.clip.color, src.b1 - src.b0);
        midi.looping = src.clip.looping;
        let n = notes.len();
        midi.notes = notes;
        if let Some(s) = src.slot {
            if t.slots.len() <= s {
                t.slots.resize(s + 1, None);
            }
            t.slots[s] = Some(midi);
            self.sel.set_clip(Some(ClipSel::Slot(nt, s)));
        } else if let Some(st) = src.arr_start {
            match src.loop_at {
                Some(ls) => {
                    midi.looping = true;
                    midi.loop_start = ls;
                    midi.start_marker = src.play_at;
                }
                None => midi.looping = false,
            }
            // (placed as long as the clip it came from)
            t.arrangement.push(ArrClip::new(st, src.arr_len, midi));
        }
        self.notify(&format!("{label}: {n} notes on a new track"));
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48000.0;

    fn tone(f: f32, secs: f32) -> Vec<f32> {
        (0..(secs * SR) as usize).map(|i| (std::f32::consts::TAU * f * i as f32 / SR).sin() * 0.5).collect()
    }

    #[test]
    fn a_melody_of_two_notes_is_heard() {
        // A4 then C5, half a second each
        let mut x = tone(440.0, 0.5);
        x.extend(tone(523.25, 0.5));
        let n = melody_notes(&x, SR);
        let pitches: Vec<u8> = n.iter().map(|m| m.2).collect();
        assert_eq!(pitches, vec![69, 72], "{n:?}");
    }

    #[test]
    fn kicks_and_hats_are_told_apart() {
        let mut x = vec![0.0f32; (SR * 1.2) as usize];
        // a low thump at 0.1 s, a hiss at 0.6 s
        for i in 0..4000 {
            let t = i as f32 / SR;
            x[4800 + i] = (std::f32::consts::TAU * 60.0 * t).sin() * 0.9 * (1.0 - i as f32 / 4000.0);
        }
        let mut s = 1u32;
        for i in 0..2000 {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let n = s as f32 / u32::MAX as f32 * 2.0 - 1.0;
            // a crude high-pass: the difference of noise
            x[28800 + i] = n * 0.6 * (1.0 - i as f32 / 2000.0);
        }
        let mut hp = Biquad::design(FilterType::HighPass, 6000.0, 0.707, 0.0, SR);
        for v in &mut x[28800..30800] {
            *v = hp.process_sample(*v) * 2.0;
        }
        let hits: Vec<u8> = drum_hits(&x, SR).into_iter().map(|h| h.1).collect();
        assert_eq!(hits, vec![36, 42], "{hits:?}");
    }

    #[test]
    fn a_c_major_chord_is_recognised() {
        let x: Vec<f32> = (0..16384).map(|i| {
            let t = i as f32 / SR;
            [261.63f32, 329.63, 392.0].iter().map(|f| (std::f32::consts::TAU * f * t).sin()).sum::<f32>() * 0.2
        }).collect();
        assert_eq!(chord_of(&x, SR), Some((0, false)));
        // A minor
        let y: Vec<f32> = (0..16384).map(|i| {
            let t = i as f32 / SR;
            [220.0f32, 261.63, 329.63].iter().map(|f| (std::f32::consts::TAU * f * t).sin()).sum::<f32>() * 0.2
        }).collect();
        assert_eq!(chord_of(&y, SR), Some((9, true)));
    }
}

/// Audio at a rate under 100 Hz is followed in steps of at least a frame: the frames end (#504).
#[cfg(test)]
mod low_rate_tests {
    #[test]
    fn a_very_low_rate_ends() {
        let x = vec![0.2f32; 500];
        let _ = super::melody_notes(&x, 50.0);
        let _ = super::melody_notes(&x, 1.0);
    }
}
