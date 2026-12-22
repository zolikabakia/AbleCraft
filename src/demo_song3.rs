//! The 3-minute demo song (Help > Load 3-Minute Demo Song, or `ablecraft --export song.m4a
//! --demo3`): an original track in A minor at 128 BPM, 96 bars = exactly 3:00, made only from
//! AbleCraft's own instruments and effects. Eight sections (each also a Session scene, so it can
//! be played live): Intro, Build, Verse, Chorus, Breakdown, Build 2, Drop, Outro.
//!
//! Sounds are picked by preset name (not by list position: the old demo's positions drifted when
//! presets were added, so its "Bass" plays a guitar).

use crate::model::*;

/// Beats per bar and the song's length in bars.
const BAR: f64 = 4.0;
pub const BARS: f64 = 96.0;
pub const TEMPO: f64 = 128.0;

fn n(pitch: u8, start: f64, len: f64, vel: u8) -> Note {
    Note { pitch, start, len, vel, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }
}

fn place(c: &Clip, bar: f64, bars: f64) -> ArrClip {
    ArrClip::new(bar * BAR, bars * BAR, c.clone())
}

/// A device set up from the preset called `name` (instruments and effects alike).
fn preset(s: &mut Song, name: &str) -> Option<Device> {
    let p = INSTRUMENT_PRESETS.iter().chain(EFFECT_PRESETS).find(|p| p.0 == name)?;
    let mut d = s.device(p.1)?;
    apply_preset(&mut d, p);
    Some(d)
}

/// Main-fader position (0..1) for a level in dB, as volume automation stores it.
fn vol(db: f32) -> f32 {
    ((db + 70.0) / 76.0).clamp(0.0, 1.0)
}

/// The chords, one a bar: Am, F, C, G (pad voicings) and their bass roots.
const PAD: [[u8; 3]; 4] = [[57, 60, 64], [57, 60, 65], [55, 60, 64], [55, 59, 62]];
const ROOT: [u8; 4] = [33, 29, 36, 31];

/// Section starts (bar) and names; each is also a scene.
const SECTIONS: [(f64, &str); 8] = [(0.0, "Intro"), (8.0, "Build"), (16.0, "Verse"), (32.0, "Chorus"), (48.0, "Breakdown"), (56.0, "Build 2"), (64.0, "Drop"), (80.0, "Outro")];

pub fn song() -> Song {
    let mut s = Song::empty();
    s.tempo = TEMPO;
    s.key = 9; // A
    s.scale = 1; // minor
    s.scale_on = true;

    // ---------------------------------------------------------------- clips
    let four = BAR * 4.0;
    let col = |k: usize| CLIP_COLORS[k % CLIP_COLORS.len()];

    // drums (General MIDI-style pads: 36 kick, 38 snare, 39 clap, 42 closed hat, 46 open hat,
    // 45/48/50 toms, 49 crash)
    let mut hats = Clip::midi("Hats", col(0), four);
    let mut kick = Clip::midi("Kick", col(0), four);
    let mut beat = Clip::midi("Beat", col(0), four);
    let mut full = Clip::midi("Beat Full", col(0), four);
    for b in 0..16 {
        let st = b as f64;
        hats.notes.push(n(42, st + 0.5, 0.25, 70 + (b % 2) as u8 * 10));
        kick.notes.push(n(36, st, 0.25, 118));
        for c in [&mut beat, &mut full] {
            c.notes.push(n(36, st, 0.25, if b % 4 == 0 { 122 } else { 112 }));
            c.notes.push(n(42, st + 0.5, 0.25, 78));
            if b % 2 == 1 {
                c.notes.push(n(39, st, 0.25, 104));
            }
        }
        if b % 4 == 2 {
            beat.notes.push(n(46, st + 0.5, 0.5, 72));
            full.notes.push(n(46, st + 0.5, 0.5, 80));
        }
        // the full beat: sixteenth hats and a snare ghost
        full.notes.push(n(42, st + 0.25, 0.125, 48));
        full.notes.push(n(42, st + 0.75, 0.125, 52));
        if b % 4 == 3 {
            full.notes.push(n(38, st + 0.75, 0.25, 60));
        }
    }
    full.notes.push(n(36, 15.75, 0.25, 96));
    // a one-bar roll into the next section: snare sixteenths growing louder, then toms (a
    // clip of one bar, as it is placed: a longer one would play only its first bar)
    let mut fill = Clip::midi("Fill", col(0), BAR);
    for k in 0..12 {
        fill.notes.push(n(38, k as f64 * 0.25, 0.2, 60 + k as u8 * 5));
    }
    for (k, p) in [50u8, 48, 45, 45].iter().enumerate() {
        fill.notes.push(n(*p, 3.0 + k as f64 * 0.25, 0.25, 110));
    }
    // (the crash that opens a section is in the section's first pass of its beat, not a clip of
    // its own stacked on it: the editors keep one clip at a time on a track - #836)
    let crash_note = n(49, 0.0, 2.0, 110);
    let with_crash = |c: &Clip| {
        let mut c = c.clone();
        c.notes.push(crash_note);
        c.notes.sort_by(|a, b| a.start.total_cmp(&b.start));
        c
    };

    // bass: a pulsing root in the builds, a moving line in the verse and chorus, an acid line
    // in the drop
    let mut pulse = Clip::midi("Root Pulse", col(2), four);
    let mut line = Clip::midi("Bassline", col(2), four);
    let mut acid = Clip::midi("Acid Line", col(2), four);
    for (bar, &r) in ROOT.iter().enumerate() {
        let b0 = bar as f64 * BAR;
        for k in 0..8 {
            pulse.notes.push(n(r, b0 + k as f64 * 0.5 + 0.5, 0.25, 96));
        }
        for (st, add, len) in [(0.0, 0u8, 0.75), (0.75, 0, 0.5), (1.5, 12, 0.25), (2.0, 0, 0.75), (3.0, 7, 0.5), (3.5, 12, 0.25)] {
            line.notes.push(n(r + add, b0 + st, len, 104));
        }
        for k in 0..16 {
            let add = [0u8, 12, 0, 7, 0, 12, 10, 0][k % 8];
            acid.notes.push(n(r + add, b0 + k as f64 * 0.25, 0.2, if k % 4 == 0 { 118 } else { 92 }));
        }
    }

    // pad: whole-bar chords
    let mut pad = Clip::midi("Pad Chords", col(5), four);
    for (bar, ch) in PAD.iter().enumerate() {
        for &p in ch {
            pad.notes.push(n(p, bar as f64 * BAR, BAR - 0.05, 82));
        }
    }

    // keys: off-beat stabs of the chords, an octave up
    let mut keys = Clip::midi("Key Stabs", col(3), four);
    for (bar, ch) in PAD.iter().enumerate() {
        for st in [0.5, 1.5, 2.5, 3.0] {
            for &p in ch {
                keys.notes.push(n(p + 12, bar as f64 * BAR + st, 0.4, 84));
            }
        }
    }
    let mut keys_soft = Clip::midi("Key Chords", col(3), four);
    for (bar, ch) in PAD.iter().enumerate() {
        for &p in ch {
            keys_soft.notes.push(n(p + 12, bar as f64 * BAR, 3.5, 70));
        }
    }

    // arpeggio: the chord's notes in sixteenths, up two octaves and back
    let mut arp = Clip::midi("Arp", col(9), four);
    for (bar, ch) in PAD.iter().enumerate() {
        let tones = [ch[0], ch[1], ch[2], ch[0] + 12, ch[1] + 12, ch[2] + 12, ch[0] + 12, ch[2]];
        for k in 0..16 {
            arp.notes.push(n(tones[k % 8] + 12, bar as f64 * BAR + k as f64 * 0.25, 0.2, 70 + (k % 4 == 0) as u8 * 20));
        }
    }

    // lead: an eight-bar A minor melody (pentatonic, ending on the root)
    let mut lead = Clip::midi("Melody", col(6), BAR * 8.0);
    let tune: [(f64, f64, u8); 22] = [
        (0.0, 1.5, 76), (1.5, 0.5, 74), (2.0, 1.0, 72), (3.0, 1.0, 69),
        (4.0, 1.5, 72), (5.5, 0.5, 74), (6.0, 2.0, 76),
        (8.0, 1.0, 79), (9.0, 1.0, 76), (10.0, 1.0, 74), (11.0, 1.0, 72),
        (12.0, 3.0, 74), (15.0, 1.0, 72),
        (16.0, 1.5, 76), (17.5, 0.5, 79), (18.0, 2.0, 81),
        (20.0, 1.0, 79), (21.0, 1.0, 76), (22.0, 2.0, 74),
        (24.0, 2.0, 72), (26.0, 2.0, 74), (28.0, 4.0, 69),
    ];
    for (st, len, p) in tune {
        lead.notes.push(n(p, st, len - 0.05, 100));
    }

    // riser: one long note across the build's last four bars
    let mut rise = Clip::midi("Riser", col(10), four);
    rise.notes.push(n(69, 0.0, four - 0.1, 110));
    rise.looping = false;

    // ---------------------------------------------------------------- tracks
    let mk = |s: &mut Song, at: usize, name: &str, color: [u8; 3], devs: Vec<Option<Device>>, vol_db: f32, sends: [f32; 2]| -> usize {
        let i = s.add_track(TrackKind::Midi, at);
        let t = &mut s.tracks[i];
        t.name = name.into();
        t.color = color;
        t.devices = devs.into_iter().flatten().collect();
        t.volume_db = vol_db;
        t.sends = sends.to_vec();
        i
    };
    let kit = {
        let mut k = s.device("drum_synth");
        if let Some(k) = &mut k {
            apply_preset(k, &DRUM_PRESETS[0]);
        }
        k
    };
    let drum_comp = preset(&mut s, "Punchy Drums");
    let di = mk(&mut s, 0, "Drums", col(0), vec![kit, drum_comp], 0.0, [0.05, 0.0]);
    let bass_dev = preset(&mut s, "Sub Bass");
    let bass_sat = preset(&mut s, "Warm Tape");
    let bi = mk(&mut s, 1, "Bass", col(2), vec![bass_dev, bass_sat], -10.0, [0.0, 0.0]);
    let pad_dev = preset(&mut s, "Wide Sweep Pad");
    let pad_ch = preset(&mut s, "Wide Chorus");
    let pi = mk(&mut s, 2, "Pad", col(5), vec![pad_dev, pad_ch], -3.0, [0.35, 0.0]);
    let keys_dev = preset(&mut s, "Warm Tine Piano");
    let ki = mk(&mut s, 3, "Keys", col(3), vec![keys_dev], -14.0, [0.25, 0.12]);
    let lead_dev = preset(&mut s, "Super Saw Lead");
    let li = mk(&mut s, 4, "Lead", col(6), vec![lead_dev], 0.0, [0.25, 0.3]);
    let arp_dev = preset(&mut s, "Glass Pluck");
    let ai = mk(&mut s, 5, "Arp", col(9), vec![arp_dev], -4.0, [0.2, 0.35]);
    let rise_dev = preset(&mut s, "Noise Riser");
    let ri = mk(&mut s, 6, "Riser", col(10), vec![rise_dev], -6.0, [0.3, 0.0]);

    // main: a gentle glue compressor and a loud master limiter
    let glue = preset(&mut s, "Gentle Glue");
    let loud = preset(&mut s, "Loud Master");
    s.master.devices.extend(glue);
    s.master.devices.extend(loud);

    // ---------------------------------------------------------------- arrangement
    s.tracks[di].arrangement = vec![
        place(&hats, 4.0, 4.0),
        place(&kick, 8.0, 7.0),
        place(&fill, 15.0, 1.0),
        place(&beat, 16.0, 16.0),
        place(&with_crash(&full), 32.0, 4.0),
        place(&full, 36.0, 12.0),
        place(&kick, 56.0, 6.0),
        place(&fill, 62.0, 1.0),
        place(&fill, 63.0, 1.0),
        place(&with_crash(&full), 64.0, 4.0),
        place(&full, 68.0, 12.0),
        place(&with_crash(&beat), 80.0, 4.0),
        place(&beat, 84.0, 4.0),
        place(&hats, 88.0, 4.0),
    ];
    s.tracks[bi].arrangement = vec![place(&pulse, 8.0, 8.0), place(&line, 16.0, 32.0), place(&pulse, 56.0, 8.0), place(&acid, 64.0, 16.0), place(&line, 80.0, 8.0)];
    s.tracks[pi].arrangement = vec![place(&pad, 0.0, 48.0), place(&pad, 48.0, 48.0)];
    s.tracks[ki].arrangement = vec![place(&keys_soft, 0.0, 8.0), place(&keys, 16.0, 32.0), place(&keys_soft, 48.0, 8.0), place(&keys, 64.0, 16.0), place(&keys_soft, 80.0, 16.0)];
    s.tracks[li].arrangement = vec![place(&lead, 32.0, 16.0), place(&lead, 48.0, 8.0), place(&lead, 64.0, 16.0)];
    s.tracks[ai].arrangement = vec![place(&arp, 12.0, 4.0), place(&arp, 24.0, 24.0), place(&arp, 56.0, 24.0)];
    s.tracks[ri].arrangement = vec![place(&rise, 12.0, 4.0), place(&rise, 60.0, 4.0)];

    // automation: the pad opens in through the intro and swells in the breakdown, the lead sits
    // back in the breakdown, and everything fades out over the last eight bars
    s.tracks[pi].auto.push(AutoLane {
        target: AutoTarget::Volume,
        points: vec![
            AutoPoint { beat: 0.0, value: vol(-20.0), curve: 0.0 },
            AutoPoint { beat: 8.0 * BAR, value: vol(-3.0), curve: 0.0 },
            AutoPoint { beat: 48.0 * BAR, value: vol(-3.0), curve: 0.0 },
            AutoPoint { beat: 52.0 * BAR, value: vol(2.0), curve: 0.0 },
            AutoPoint { beat: 56.0 * BAR, value: vol(-3.0), curve: 0.0 },
        ],
        unlinked: 0.0,
    });
    s.tracks[li].auto.push(AutoLane {
        target: AutoTarget::Volume,
        points: vec![AutoPoint { beat: 47.0 * BAR, value: vol(0.0), curve: 0.0 }, AutoPoint { beat: 48.0 * BAR, value: vol(-6.0), curve: 0.0 }, AutoPoint { beat: 63.0 * BAR, value: vol(-6.0), curve: 0.0 }, AutoPoint { beat: 64.0 * BAR, value: vol(0.0), curve: 0.0 }],
        unlinked: 0.0,
    });
    for ti in [pi, ki] {
        let lv = s.tracks[ti].volume_db;
        let lane = AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 88.0 * BAR, value: vol(lv), curve: 0.0 }, AutoPoint { beat: BARS * BAR, value: vol(-70.0), curve: 0.0 }], unlinked: 0.0 };
        match s.tracks[ti].auto.iter_mut().find(|l| l.target == AutoTarget::Volume) {
            Some(l) => l.points.extend(lane.points),
            None => s.tracks[ti].auto.push(lane),
        }
    }

    // ---------------------------------------------------------------- session: one scene a section
    let per_scene: [[Option<&Clip>; 7]; 8] = [
        [None, None, Some(&pad), Some(&keys_soft), None, None, None],
        [Some(&kick), Some(&pulse), Some(&pad), None, None, Some(&arp), Some(&rise)],
        [Some(&beat), Some(&line), Some(&pad), Some(&keys), None, Some(&arp), None],
        [Some(&full), Some(&line), Some(&pad), Some(&keys), Some(&lead), Some(&arp), None],
        [None, None, Some(&pad), Some(&keys_soft), Some(&lead), None, None],
        [Some(&kick), Some(&pulse), Some(&pad), None, None, Some(&arp), Some(&rise)],
        [Some(&full), Some(&acid), Some(&pad), Some(&keys), Some(&lead), Some(&arp), None],
        [Some(&beat), Some(&line), Some(&pad), Some(&keys_soft), None, None, None],
    ];
    let tracks = [di, bi, pi, ki, li, ai, ri];
    for (sc, row) in per_scene.iter().enumerate() {
        s.scenes[sc].name = SECTIONS[sc].1.into();
        for (k, c) in row.iter().enumerate() {
            if let Some(c) = c {
                s.tracks[tracks[k]].slots[sc] = Some((*c).clone());
            }
        }
    }
    s.locators = SECTIONS.iter().map(|(bar, name)| Locator { beat: bar * BAR, name: (*name).into() }).collect();
    s.loop_start = 32.0 * BAR;
    s.loop_len = 16.0 * BAR;
    s.fix();
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No two clips overlap on any track of any built-in demo - the editors keep one clip at a
    /// time on a track (#836: the 3-minute demo stacked Crash on Beat Full and Beat) - and the
    /// crash still opens bars 32, 64 and 80.
    #[test]
    fn no_built_in_demo_stacks_clips() {
        let dir = std::env::temp_dir().join(format!("ablecraft-demo-overlap-{}", std::process::id()));
        for (name, s) in [("3-minute song", song()), ("Feature Showcase", crate::demo::showcase_song(&dir))] {
            for t in &s.tracks {
                let mut a: Vec<&ArrClip> = t.arrangement.iter().collect();
                a.sort_by(|x, y| x.start.total_cmp(&y.start));
                for w in a.windows(2) {
                    assert!(w[0].start + w[0].len <= w[1].start + 1e-9, "{name}, {}: \"{}\" at bar {} overlaps \"{}\" at bar {}", t.name, w[0].clip.name, w[0].start / BAR, w[1].clip.name, w[1].start / BAR);
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        let s = song();
        for bar in [32.0, 64.0, 80.0] {
            let at = bar * BAR;
            let crash = s.tracks.iter().flat_map(|t| t.arrangement.iter()).any(|a| (a.start - at).abs() < 1e-9 && a.clip.notes.iter().any(|x| x.pitch == 49 && (x.start - a.offset).abs() < 1e-9));
            assert!(crash, "the crash opens bar {bar}");
        }
    }

    /// Each placed Fill plays the whole roll and the toms in its one bar (not the first bar of
    /// a longer clip: only kicks).
    #[test]
    fn the_fill_bars_play_the_roll() {
        let s = song();
        let fills: Vec<&ArrClip> = s.tracks.iter().flat_map(|t| t.arrangement.iter()).filter(|a| a.clip.name == "Fill").collect();
        assert_eq!(fills.len(), 3);
        for a in fills {
            let heard: Vec<u8> = a.clip.notes.iter().filter(|x| x.start >= a.offset && x.start < a.offset + a.len).map(|x| x.pitch).collect();
            assert_eq!(heard.iter().filter(|p| **p == 38).count(), 12, "the snare roll at bar {}", a.start / BAR);
            assert!(heard.contains(&50) && heard.contains(&45), "and the toms");
        }
    }

    /// Every sound is found by name, the song is exactly 96 bars (3:00 at 128 BPM), and a
    /// render of it has sound in every section and fades out at the end.
    #[test]
    fn the_three_minute_song_is_complete() {
        let s = song();
        assert_eq!(s.tracks.len(), 7);
        for t in &s.tracks {
            assert!(t.devices.first().is_some_and(|d| d.is_instrument()), "{} has its instrument", t.name);
        }
        assert_eq!(s.master.devices.len(), 2, "glue and limiter found");
        let end = s.arrangement_end();
        assert_eq!(end, BARS * BAR);
        assert!((end * 60.0 / s.tempo - 180.0).abs() < 1e-9, "3:00");
        // a render: 1-second loudness, at 24 kHz to keep the test quick
        let dir = std::env::temp_dir().join(format!("ablecraft-demo3-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("demo3.wav");
        let opts = crate::engine::ExportOpts { sr: 24_000, bits: 32, tail_secs: 0.0, ..Default::default() };
        let (secs, peak) = crate::engine::export_with(&s, &p.to_string_lossy(), &opts).unwrap();
        let a = crate::model::load_audio(&p.to_string_lossy()).unwrap();
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_dir(&dir);
        assert!((secs - 180.0).abs() < 0.01, "{secs} s");
        assert!(peak <= 0.5 && peak > -12.0, "peak {peak} dB");
        let rms = |from: f64, to: f64| {
            let (a0, a1) = ((from * 24_000.0) as usize, (to * 24_000.0) as usize);
            let v = &a.ch()[0][a0..a1.min(a.ch()[0].len())];
            (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
        };
        for (bar, name) in SECTIONS {
            let t = bar * BAR * 60.0 / TEMPO + 1.0;
            assert!(rms(t, t + 2.0) > 0.01, "{name} is silent");
        }
        assert!(rms(178.5, 179.9) < rms(150.0, 152.0) * 0.5, "the end fades out");
    }

    /// The mix: each track soloed through the chorus (bars 33-40, where all but the riser
    /// play) is within 20 dB of the loudest, so none is buried, and the drums and bass lead.
    #[test]
    fn every_track_is_heard_in_the_mix() {
        let base = song();
        let mut levels = vec![];
        for ti in 0..base.tracks.len() {
            let mut s = base.clone();
            s.tracks[ti].solo = true;
            let mut rt = crate::engine::Rt::new_offline(&s, 24_000.0);
            rt.back_to_arrangement();
            rt.beat = 32.0 * BAR;
            rt.playing = true;
            let (mut sum, mut n) = (0.0f64, 0usize);
            for _ in 0..(8.0 * BAR * 60.0 / TEMPO * 24_000.0 / 512.0) as usize {
                rt.render(512);
                sum += rt.out[..1024].iter().map(|x| (*x as f64).powi(2)).sum::<f64>();
                n += 1024;
            }
            levels.push((s.tracks[ti].name.clone(), 10.0 * (sum / n as f64).max(1e-12).log10()));
        }
        let loud = levels.iter().map(|l| l.1).fold(f64::MIN, f64::max);
        if std::env::var_os("ABLECRAFT_MIX_REPORT").is_some() {
            println!("{levels:?}");
        }
        for (name, db) in &levels {
            if name != "Riser" {
                assert!(*db > loud - 20.0, "{name} is buried: {db:.1} dB against {loud:.1}: {levels:?}");
            }
        }
        let of = |n: &str| levels.iter().find(|l| l.0 == n).map(|l| l.1).unwrap_or(f64::MIN);
        assert!(of("Drums").max(of("Bass")) >= loud - 1.0, "drums or bass are the loudest: {levels:?}");
    }
}
