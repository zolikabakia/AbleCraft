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

/// Drum notes (in the order they come), each ended by the next of its pitch: hits closer than a
/// note's length ran into each other, and the first one's end cut the second (#1441).
fn drum_notes(hits: &[Note]) -> Vec<Note> {
    let next = |k: usize| hits[k + 1..].iter().find(|n| n.pitch == hits[k].pitch).map_or(f64::MAX, |n| n.start - hits[k].start);
    hits.iter().enumerate().map(|(k, n)| Note { len: n.len.min(next(k)), ..*n }).collect()
}

/// Drum hits in `x` (mono, at `sr`): (frame, note, velocity) - kick 36, snare 38, hi-hat 42.
pub fn drum_hits(x: &[f32], sr: f32) -> Vec<(usize, u8, u8)> {
    let on = crate::editops::onset_frames(&[x.to_vec()], sr, 0, x.len());
    let win = (sr * 0.05) as usize;
    let peak_of = |s: &[f32]| s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let loudest = on.iter().map(|&f| peak_of(&x[f..x.len().min(f + win)])).fold(0.0, f32::max);
    let mut out = vec![];
    for (k, &f) in on.iter().enumerate() {
        let end = on.get(k + 1).copied().unwrap_or(x.len()).min(f + win).min(x.len());
        if end <= f + 16 {
            continue;
        }
        let seg = &x[f..end];
        let peak = peak_of(seg);
        if peak < 0.01 {
            continue;
        }
        // (the first is where the part starts, hit or not: one there is a fair share of the
        // loudest, or dies away as a hit does. Room noise or a ringing tail made a note - #1245)
        if k == 0 {
            let tenth = seg.len() / 10;
            let dies = peak_of(&seg[..tenth * 2]) > 2.0 * peak_of(&seg[tenth * 8..]);
            if peak < 0.25 * loudest && !dies {
                continue;
            }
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
    // (a note's last window reaches past its last frame: never into the next note, whose start
    // its note-off would have cut - #1094)
    for i in 1..out.len() {
        out[i - 1].1 = out[i - 1].1.min(out[i].0);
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

/// What Convert, Slice and Extract Groove work on: a clip, where it is, and its played part.
pub(crate) struct Source {
    pub ti: usize,
    /// The clip, an audio one's timing as it is heard there (`editops::as_heard`)
    pub clip: Clip,
    pub slot: Option<usize>,
    pub arr_start: Option<f64>,
    /// An arrangement clip: how long it is placed
    pub arr_len: f64,
    /// Which part plays and how the MIDI clip loops (`model::played_region`, #829, #932)
    pub region: crate::model::PlayedRegion,
    /// The pool groove the clip's audio plays with: a warped clip's only, as `model::grooved` has it.
    /// `clip` is without it, so what is made of the clip gets it (#1536).
    pub groove: Option<usize>,
}

impl Source {
    /// How many semitones above the file's the part from `a` to `z` (beats of its region) is heard:
    /// the clip's Transpose and Detune (#1093) or, with Repitch, what the speed it plays at makes of
    /// it (#1351).
    pub(crate) fn heard_shift(&self, song: &Song, a: f64, z: f64) -> f32 {
        let (c, r) = (&self.clip, &self.region);
        if !c.warp || crate::model::WARP_MODES.get(c.warp_mode as usize).is_none_or(|m| m.1 > 0.0) {
            return c.transpose + c.detune / 100.0;
        }
        let secs = audio_secs(c, r.from + z, song.tempo) - audio_secs(c, r.from + a, song.tempo);
        // (at the tempo where that part is first heard: a clip that starts inside its loop plays
        // what lies before its start only when it has come round - #1599)
        let at = a - r.play_at;
        let heard = if at >= -1e-9 { at.max(0.0) } else { (r.to - r.from - r.play_at + a - r.loop_at.unwrap_or(0.0)).max(0.0) };
        let bpm = self.arr_start.and_then(|s| crate::model::tempo_at(song, s + heard)).unwrap_or(song.tempo);
        (12.0 * (secs * bpm / (60.0 * (z - a).max(1e-9))).clamp(1.0 / 64.0, 64.0).log2()) as f32
    }
}

/// The most audio Convert to MIDI analyses in one go (seconds).
pub const CONVERT_MAX_SECS: f32 = 300.0;

impl App {
    /// The clip `sel` names, for an analysis of what it plays.
    pub(crate) fn clip_source(&self, sel: ClipSel) -> Option<Source> {
        let groove = |c: &Clip| c.groove.filter(|_| c.is_audio() && c.warp);
        // (what is made keeps in step with the groove's pattern)
        let in_step = |c: &Clip, region: crate::model::PlayedRegion| {
            let pattern = groove(c).and_then(|g| self.song.groove_pool.get(g)).map_or(0.0, |p| p.groove.grid * p.groove.timing.len() as f64);
            region.in_step(pattern)
        };
        Some(match sel {
            ClipSel::Slot(ti, s) => {
                let c = self.song.tracks.get(ti)?.slots.get(s)?.as_ref()?;
                let region = in_step(c, crate::model::played_region(c, None));
                Source { ti, clip: crate::editops::as_heard(&self.song, c, None), slot: Some(s), arr_start: None, arr_len: 0.0, region, groove: groove(c) }
            }
            ClipSel::Arr(ti, k) => {
                let a = self.song.tracks.get(ti)?.arrangement.get(k)?;
                let region = in_step(&a.clip, crate::model::played_region(&a.clip, Some((a.offset, a.len))));
                Source { ti, clip: crate::editops::as_heard(&self.song, &a.clip, Some((a.start, a.offset))), slot: None, arr_start: Some(a.start), arr_len: a.len, region, groove: groove(&a.clip) }
            }
        })
    }

    fn convert_source(&mut self) -> Option<Source> {
        if self.clip_out_of_sight() {
            return None;
        }
        let src = self.clip_source(self.sel.clip()?)?;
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
        let (b0, b1) = (src.region.from, src.region.to);
        let (f0, f1) = (frame_at(b0), frame_at(b1));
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
        let beat = |f: usize| (crate::editops::beat_of_secs(&src.clip, (f0 + f) as f64 / sr as f64, tempo) - b0).max(0.0);
        let shift = |a: f64, z: f64| src.heard_shift(&self.song, a, z).round() as i32;
        let note = |pitch: u8, start: f64, len: f64, vel: u8| Note { pitch, start, len: len.max(1.0 / 64.0), vel, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        let (notes, instrument, label): (Vec<Note>, &str, &str) = match what {
            "drums" => (drum_notes(&drum_hits(&x, sr).into_iter().map(|(f, p, v)| note(p, beat(f), 0.25, v)).collect::<Vec<_>>()), "drum_synth", "Drums"),
            "melody" => (melody_notes(&x, sr).into_iter().map(|(a, b, p, v)| note((p as i32 + shift(beat(a), beat(b))).clamp(0, 127) as u8, beat(a), beat(b) - beat(a), v)).collect(), "subtractive_synth", "Melody"),
            _ => {
                // a chord a beat, repeated chords joined
                let mut v: Vec<Note> = vec![];
                let mut last: Option<((u8, bool), f64)> = None;
                let mut b = 0.0;
                let total = b1 - b0;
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
                    let (a, z) = (frame_at(b0 + b).saturating_sub(f0), frame_at(b0 + e).saturating_sub(f0).min(x.len()));
                    let c = if z > a + 512 { chord_of(&x[a..z], sr) } else { None };
                    let c = c.map(|(root, minor)| ((root as i32 + shift(b, e)).rem_euclid(12) as u8, minor));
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
        let mut midi = Clip::midi(&format!("{} {label}", src.clip.name), src.clip.color, src.region.beats());
        src.region.shape(&mut midi);
        let n = notes.len();
        midi.notes = notes.into_iter().map(|n| Note { start: n.start + src.region.lead, ..n }).collect();
        (midi.groove, midi.sig) = (src.groove, src.clip.sig);
        if let Some(s) = src.slot {
            if t.slots.len() <= s {
                t.slots.resize(s + 1, None);
            }
            t.slots[s] = Some(midi);
            self.sel.set_clip(Some(ClipSel::Slot(nt, s)));
        } else if let Some(st) = src.arr_start {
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

    /// A note sung again after a short gap starts after the first one's end (#1094).
    #[test]
    fn a_repeated_note_doesnt_overlap_the_one_before() {
        let mut x = tone(440.0, 0.5);
        x.extend(vec![0.0; (SR * 0.05) as usize]);
        x.extend(tone(440.0, 0.5));
        let n = melody_notes(&x, SR);
        assert_eq!(n.iter().map(|m| m.2).collect::<Vec<_>>(), vec![69, 69], "{n:?}");
        assert!(n[0].1 <= n[1].0, "{n:?}");
        assert!(n[0].1 > n[0].0);
    }

    /// Convert gives the pitches heard: a clip transposed by 5 and detuned by 60 cents converts
    /// six semitones up, its melody and its chords (#1093).
    #[test]
    fn a_transposed_clip_converts_at_the_pitch_heard() {
        let mut app = App::for_tests();
        app.song = Song::empty();
        let t = app.song.add_track(TrackKind::Audio, 0);
        app.song.tempo = 120.0;
        // an A major chord, and its A4 alone
        let chord: Vec<f32> = tone(440.0, 2.0).iter().zip(tone(554.37, 2.0)).zip(tone(659.26, 2.0)).map(|((a, b), c)| a + 0.3 * b + 0.3 * c).collect();
        for (what, x, want) in [("harmony", chord, vec![51, 55, 58]), ("melody", tone(440.0, 2.0), vec![75])] {
            let mut c = Clip::midi("Chord", [0, 0, 0], 4.0);
            c.audio = Some(AudioRef { path: "c.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(SR, vec![x]))) });
            (c.warp, c.warp_bpm, c.transpose, c.detune) = (true, 120.0, 5.0, 60.0);
            app.song.tracks[t].slots[0] = Some(c);
            app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
            app.convert_to_midi(what);
            let mut p: Vec<u8> = app.song.tracks[t + 1].slots[0].as_ref().expect(&app.status).notes.iter().map(|n| n.pitch).collect();
            p.sort();
            p.dedup();
            assert_eq!(p, want, "{what}");
        }
    }

    /// A clip warped with Repitch converts at the pitch its speed gives it, whatever its Transpose
    /// says (Repitch has no use for it), its melody and its chords: half as fast again is seven
    /// semitones up, and after a marker that slows it to three quarters five down (#1351).
    #[test]
    fn a_repitched_clip_converts_at_the_pitch_heard() {
        let chord: Vec<f32> = tone(440.0, 4.0).iter().zip(tone(554.37, 4.0)).zip(tone(659.26, 4.0)).map(|((a, b), c)| a + 0.3 * b + 0.3 * c).collect();
        // (A4 and an A major chord, four seconds: eight beats at 120)
        let converted = |what: &str, x: Vec<f32>, tempo: f64, markers: Vec<[f64; 2]>, mode: u8| -> Vec<(f64, u8)> {
            let mut app = App::for_tests();
            app.song = Song::empty();
            let t = app.song.add_track(TrackKind::Audio, 0);
            app.song.tempo = tempo;
            let mut c = Clip::midi("a", [0, 0, 0], 8.0);
            c.audio = Some(AudioRef { path: "c.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(SR, vec![x]))) });
            (c.warp, c.warp_bpm, c.warp_mode, c.warp_markers) = (true, 120.0, mode, markers);
            if mode == 3 {
                c.transpose = 4.0;
            }
            app.song.tracks[t].slots[0] = Some(c);
            app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
            app.convert_to_midi(what);
            let mut v: Vec<(f64, u8)> = app.song.tracks[t + 1].slots[0].as_ref().expect(&app.status).notes.iter().map(|n| (n.start.round(), n.pitch)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            v
        };
        assert_eq!(converted("melody", tone(440.0, 4.0), 180.0, vec![], 3), [(0.0, 76)]);
        assert_eq!(converted("melody", tone(440.0, 4.0), 180.0, vec![], 1), [(0.0, 69)], "Tonal keeps the pitch");
        assert_eq!(converted("harmony", chord.clone(), 180.0, vec![], 3), [(0.0, 52), (0.0, 56), (0.0, 59)]);
        // four beats over two seconds of it, then four over one and a half: from beat 4 at three
        // quarters of the speed, five semitones down
        let slows = vec![[4.0, 2.0], [8.0, 3.5]];
        assert_eq!(converted("harmony", chord, 120.0, slows, 3), [(0.0, 57), (0.0, 61), (0.0, 64), (4.0, 52), (4.0, 56), (4.0, 59)]);
    }

    /// A Repitch clip that starts inside its loop has each part at the pitch of the tempo where it is
    /// first heard: the tempo was looked up as far late as the clip starts in (#1599).
    #[test]
    fn a_repitched_clip_started_late_converts_at_its_tempo() {
        let chord: Vec<f32> = tone(440.0, 4.0).iter().zip(tone(554.37, 4.0)).zip(tone(659.26, 4.0)).map(|((a, b), c)| a + 0.3 * b + 0.3 * c).collect();
        for (offset, want) in [(4.0, [(0.0, 49), (4.0, 54)]), (0.0, [(0.0, 54), (4.0, 49)])] {
            let mut app = App::for_tests();
            app.song = Song::empty();
            app.view = crate::app::View::Arrange;
            let t = app.song.add_track(TrackKind::Audio, 0);
            app.song.tempo = 100.0;
            let p = |beat: f64, bpm: f64| AutoPoint { beat, value: crate::model::tempo_to_norm(bpm), curve: 0.0 };
            app.song.master.auto = vec![AutoLane { target: AutoTarget::Tempo, points: vec![p(0.0, 100.0), p(19.9, 100.0), p(19.9, 150.0), p(64.0, 150.0)], unlinked: 0.0 }];
            let mut c = Clip::midi("a", [0, 0, 0], 8.0);
            c.audio = Some(AudioRef { path: "c.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(SR, vec![chord.clone()]))) });
            (c.warp, c.warp_bpm, c.warp_mode, c.looping) = (true, 120.0, 3, true);
            let mut a = ArrClip::new(16.0, 16.0, c);
            a.offset = offset;
            app.song.tracks[t].arrangement = vec![a];
            app.finish_edit();
            app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
            app.convert_to_midi("harmony");
            // (A at 100 BPM of a 120 BPM sample: three semitones down, F sharp; at 150 BPM four up, C sharp)
            let made = &app.song.tracks[t + 1].arrangement.first().expect(&app.status).clip;
            let mut low: Vec<(f64, u8)> = vec![];
            for n in &made.notes {
                match low.iter_mut().find(|(s, _)| (*s - n.start).abs() < 0.5) {
                    Some(x) => x.1 = x.1.min(n.pitch),
                    None => low.push((n.start.round(), n.pitch)),
                }
            }
            low.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(low, want, "begun {offset} beats in");
        }
    }

    #[test]
    fn kicks_and_hats_are_told_apart() {
        let mut x = vec![0.0f32; (SR * 1.2) as usize];
        // a low thump at 0.1 s, a hiss at 0.6 s
        for i in 0..4000 {
            let t = i as f32 / SR;
            x[4800 + i] = (std::f32::consts::TAU * 60.0 * t).sin() * 0.9 * (1.0 - i as f32 / 4000.0);
        }
        let mut rng = crate::dsp_common::Rng(1);
        for i in 0..2000 {
            let n = rng.bi();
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

    /// A Set at `tempo` with one clip of `beats` beats playing the samples `x`, picked; warped, it is
    /// at the Set's own tempo.
    fn holding(x: Vec<f32>, tempo: f64, beats: f64, warp: bool) -> App {
        let mut app = App::for_tests();
        app.song = Song::empty();
        app.song.tempo = tempo;
        let t = app.song.add_track(TrackKind::Audio, 0);
        app.song.fix();
        let mut c = Clip::midi("loop", [0, 0, 0], beats);
        c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(SR, vec![x]))) });
        if warp {
            (c.warp, c.warp_bpm) = (true, tempo);
        }
        app.song.tracks[t].slots[0] = Some(c);
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app
    }

    /// The clip on the MIDI track that was made in `song`.
    fn made_clip(song: &Song) -> &Clip {
        song.tracks.iter().filter(|t| t.kind == TrackKind::Midi).find_map(|t| t.slots.iter().flatten().next()).expect("the new track's clip")
    }

    /// What Convert Drums makes of `holding`'s clip.
    fn drums_of(x: Vec<f32>, tempo: f64, beats: f64, warp: bool) -> Clip {
        let mut app = holding(x, tempo, beats, warp);
        app.convert_to_midi("drums");
        made_clip(&app.song).clone()
    }

    /// Convert Drums on a loop that starts with room noise or a ringing tail makes no note there;
    /// one that starts with a hit, loud or soft, does (#1245).
    #[test]
    fn a_drum_loops_quiet_start_is_no_hit() {
        let starts = |start: &dyn Fn(f32) -> f32| {
            let mut rng = crate::dsp_common::Rng(7);
            let mut x: Vec<f32> = (0..(SR * 2.0) as usize).map(|i| rng.bi() * start(i as f32 / SR)).collect();
            // (the loop's hit, on beat 2)
            for i in 0..4_000 {
                x[(SR * 0.5) as usize + i] = (std::f32::consts::TAU * 60.0 * i as f32 / SR).sin() * 0.9 * (1.0 - i as f32 / 4_000.0);
            }
            drums_of(x, 120.0, 4.0, true).notes.iter().map(|n| (n.start * 10.0).round() / 10.0).collect::<Vec<f64>>()
        };
        assert_eq!(starts(&|_| 0.02), [1.0], "room noise");
        assert_eq!(starts(&|t| 0.12 * (-t * 3.0).exp()), [1.0], "a ringing cymbal tail");
        assert_eq!(starts(&|t| 0.12 * (-t * 80.0).exp()), [0.0, 1.0], "a soft hi-hat");
        assert_eq!(starts(&|t| if t < 0.05 { 0.6 } else { 0.0 }), [0.0, 1.0], "a hit");
    }

    /// Convert and Slice of a warped clip with a pool groove play where the clip is heard: the notes
    /// were straight, and flammed with it (#1536). An unwarped one's audio no groove moves.
    #[test]
    fn a_grooved_clips_notes_have_its_feel() {
        let dir = crate::test_dir::TestDir::new("convert-1536");
        // (a hit each eighth at 120 BPM)
        let mut x = vec![0.0f32; (SR * 2.0) as usize];
        for k in 0..8 {
            for i in 0..4_000 {
                x[(SR * 0.25) as usize * k + i] = (std::f32::consts::TAU * 60.0 * i as f32 / SR).sin() * 0.9 * (1.0 - i as f32 / 4_000.0);
            }
        }
        for (warp, slice) in [(true, false), (true, true), (false, false), (false, true)] {
            let mut app = holding(x.clone(), 120.0, 4.0, warp);
            app.path = Some(dir.join("Set.ablecraft"));
            app.song.groove_pool = vec![crate::model::PoolGroove::new(crate::model::swing_groove("Swing", 0.5, 66.0))];
            app.song.tracks[0].slots[0].as_mut().unwrap().groove = Some(0);
            app.changed();
            app.finish_edit();
            if slice {
                app.slice_to_new_midi_track(crate::editops::SLICE_BY.iter().position(|s| s.1 == 0.5).expect("eighths"));
            } else {
                app.convert_to_midi("drums");
            }
            let heard = crate::model::grooved(&app.song);
            let audio = heard.tracks.iter().find(|t| t.kind == TrackKind::Audio).and_then(|t| t.slots[0].as_ref()).unwrap();
            let notes = &made_clip(&heard).notes;
            assert_eq!(notes.len(), 8, "{}", app.status);
            for (k, n) in notes.iter().enumerate() {
                let hit = k as f64 * 0.5;
                assert!((crate::model::ungroove(audio, n.start) - hit).abs() < 0.03, "warped {warp}, sliced {slice}: the note at {} is not at the hit of beat {hit}", n.start);
            }
            assert_eq!((notes[1].start - 0.5).abs() > 0.05, warp, "{}", notes[1].start);
        }
    }

    /// When notes begin and hits are heard over the first `beats` that `c` plays, placed at `offset` for
    /// `len` beats or in a slot: each hit of `of` where the clip's own grooved timing has it.
    fn heard_at(c: &Clip, offset: f64, beats: f64, of: &[f64]) -> Vec<f64> {
        let steps = 2_000;
        let (mut v, mut was) = (vec![], None);
        for i in 0..=(beats * steps as f64) as usize {
            let at = i as f64 / steps as f64;
            let place = crate::model::clip_pos(c, offset + at);
            let place = if c.is_audio() { crate::model::ungroove(c, place) } else { place };
            if of.iter().any(|h| was.is_some_and(|w: f64| w < *h - 1e-9 && place >= *h - 1e-9 && place - w < 0.1) || (was.is_none() && (place - h).abs() < 1e-6)) {
                v.push((at * 100.0).round() / 100.0);
            }
            was = Some(place);
        }
        v
    }

    /// So do those of a clip whose play or loop begins inside the groove's pattern, in a slot and in the
    /// Arrangement: they were moved the wrong way round, the straight ones late and the late ones not
    /// (#1536).
    #[test]
    fn a_groove_keeps_its_step_from_inside_its_pattern() {
        let dir = crate::test_dir::TestDir::new("convert-1536b");
        let mut x = vec![0.0f32; (SR * 2.0) as usize];
        for k in 0..8 {
            for i in 0..4_000 {
                x[(SR * 0.25) as usize * k + i] = (std::f32::consts::TAU * 60.0 * i as f32 / SR).sin() * 0.9 * (1.0 - i as f32 / 4_000.0);
            }
        }
        // (where its play begins, where its loop does if it loops, and placed from there)
        for (from, loops, placed) in [(0.5, Some(0.5), false), (0.5, None, false), (0.0, Some(0.5), false), (1.5, Some(0.5), false), (0.5, None, true), (0.5, Some(0.0), true), (1.0, Some(1.0), false), (0.0, Some(0.0), false)] {
            for slice in [false, true] {
                let what = format!("from {from}, loop {loops:?}, placed {placed}, sliced {slice}");
                let mut app = holding(x.clone(), 120.0, 4.0, true);
                app.path = Some(dir.join("Set.ablecraft"));
                app.song.groove_pool = vec![crate::model::PoolGroove::new(crate::model::swing_groove("Swing", 0.5, 66.0))];
                let c = app.song.tracks[0].slots[0].as_mut().unwrap();
                (c.groove, c.looping) = (Some(0), loops.is_some());
                c.loop_start = loops.unwrap_or(0.0);
                c.start_marker = if placed { 0.0 } else { from };
                let c = c.clone();
                if placed {
                    let mut a = ArrClip::new(8.0, 2.0, c);
                    a.offset = from;
                    app.song.tracks[0].slots[0] = None;
                    app.song.tracks[0].arrangement = vec![a];
                    app.view = crate::app::View::Arrange;
                    app.sel.set_clip(Some(ClipSel::Arr(0, 0)));
                }
                app.changed();
                app.finish_edit();
                if slice {
                    app.slice_to_new_midi_track(crate::editops::SLICE_BY.iter().position(|s| s.1 == 0.5).expect("eighths"));
                } else {
                    app.convert_to_midi("drums");
                }
                let heard = crate::model::grooved(&app.song);
                let midi = heard.tracks.iter().find(|t| t.kind == TrackKind::Midi && !(t.arrangement.is_empty() && t.slots.iter().all(Option::is_none))).unwrap_or_else(|| panic!("{what}: {}", app.status));
                let audio = heard.tracks.iter().find(|t| t.kind == TrackKind::Audio).unwrap();
                let hits: Vec<f64> = (0..8).map(|k| k as f64 * 0.5).collect();
                let (of_audio, of_midi, beats) = if placed {
                    let (a, m) = (&audio.arrangement[0], &midi.arrangement[0]);
                    assert_eq!(m.start, a.start, "{what}");
                    ((&a.clip, a.offset), (&m.clip, m.offset), 1.9)
                } else {
                    ((audio.slots[0].as_ref().unwrap(), 0.0), (midi.slots[0].as_ref().unwrap(), 0.0), if loops.is_some() { 7.4 } else { 3.4 })
                };
                let sound = heard_at(of_audio.0, of_audio.1, beats, &hits);
                let starts: Vec<f64> = of_midi.0.notes.iter().map(|n| n.start).collect();
                let notes = heard_at(of_midi.0, of_midi.1, beats, &starts);
                assert!(sound.len() >= 3, "{what}: {sound:?}");
                // (a note at the very first beat stands for the hit before it, cut into; a hit less than
                // the hair Convert places it by is the same)
                for s in &sound {
                    assert!(notes.iter().any(|n| (n - s).abs() < 0.03), "{what}: heard at {sound:?}, the notes at {notes:?}");
                }
                assert!(notes.len() <= sound.len() + 2, "{what}: heard at {sound:?}, the notes at {notes:?}");
            }
        }
    }

    /// Quick hits of one drum make notes that end where the next begins (#1441): a sixteenth each, they
    /// ran over it, and the first one's end cut the second.
    #[test]
    fn quick_hits_dont_run_into_each_other() {
        // hi-hats every 1/32 note for a beat (0.125 s at 60 BPM), then one alone a beat later
        let mut rng = crate::dsp_common::Rng(5);
        let mut x = vec![0.0f32; (SR * 3.0) as usize];
        let mut last = 0.0;
        for at in (0..8).map(|k| k as f32 * 0.125).chain([2.0]) {
            for i in 0..1_200 {
                let n = rng.bi();
                x[(SR * at) as usize + i] = (n - last) * 0.4 * (-(i as f32) / 200.0).exp();
                last = n;
            }
        }
        let made = drums_of(x, 60.0, 3.0, false);
        let hats: Vec<(f64, f64)> = made.notes.iter().filter(|n| n.pitch == 42).map(|n| (n.start, n.len)).collect();
        assert_eq!(hats.len(), 9, "{hats:?}");
        for w in hats.windows(2) {
            assert!(w[0].0 + w[0].1 <= w[1].0 + 1e-9, "{:?} runs into {:?}", w[0], w[1]);
        }
        assert!((hats[0].1 - 0.125).abs() < 0.01 && hats[8].1 == 0.25, "{hats:?}");
        // (another drum in between ends nothing)
        let n = |pitch, start| Note { pitch, start, len: 0.25, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        assert_eq!(drum_notes(&[n(36, 0.0), n(42, 0.1), n(36, 0.2)]).iter().map(|n| n.len).collect::<Vec<_>>(), [0.2, 0.25, 0.25]);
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
