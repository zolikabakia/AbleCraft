//! The Feature Showcase (Help > Open Feature Showcase, or `ablecraft --make-demo DIR`): one Set
//! that shows most of what AbleCraft does, every track explaining itself in the Info View
//! (hover its name). Built from AbleCraft's own sounds - its instruments, the Core Library's
//! drum hits, and a loop it synthesizes - so it needs nothing else.

use crate::model::*;
use std::path::Path;

fn n(pitch: u8, start: f64, len: f64, vel: u8) -> Note {
    Note { pitch, start, len, vel, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }
}

fn place(c: &Clip, start: f64, len: f64) -> ArrClip {
    ArrClip::new(start, len, c.clone())
}

/// A two-bar drum loop at 120 BPM made from scratch (kick, snare, hats and a shaker), as a
/// 32-bit WAV in `dir`; returns its path.
pub fn make_loop(dir: &Path) -> Option<String> {
    let sr = 48_000u32;
    let beat = 0.5f64;
    let len = (sr as f64 * beat * 8.0) as usize;
    let mut l = vec![0.0f32; len];
    let mut r = crate::dsp_common::Rng(0x1234_5678);
    let mut noise = move || r.bi();
    let at = |b: f64| (b * beat * sr as f64) as usize;
    for k in 0..8 {
        // kick on every beat: a falling sine
        let s0 = at(k as f64);
        for i in 0..(sr as usize / 4) {
            let t = i as f32 / sr as f32;
            let f = 45.0 + 110.0 * (-t * 30.0).exp();
            if s0 + i < len {
                l[s0 + i] += (std::f32::consts::TAU * f * t).sin() * (-t * 9.0).exp() * 0.8;
            }
        }
        // hats on the off-beats
        let h0 = at(k as f64 + 0.5);
        let mut prev = 0.0;
        for i in 0..(sr as usize / 20) {
            let x = noise();
            let hp = x - prev;
            prev = x;
            if h0 + i < len {
                l[h0 + i] += hp * (-(i as f32) / (sr as f32 * 0.012)).exp() * 0.3;
            }
        }
        // snare on 2 and 4
        if k % 2 == 1 {
            for i in 0..(sr as usize / 6) {
                let t = i as f32 / sr as f32;
                if s0 + i < len {
                    l[s0 + i] += (noise() * 0.5 + (std::f32::consts::TAU * 190.0 * t).sin() * 0.4) * (-t * 18.0).exp() * 0.7;
                }
            }
        }
        // a quiet shaker on every sixteenth
        for q in 0..4 {
            let s1 = at(k as f64 + q as f64 * 0.25);
            for i in 0..(sr as usize / 40) {
                if s1 + i < len {
                    l[s1 + i] += noise() * (-(i as f32) / (sr as f32 * 0.006)).exp() * 0.06;
                }
            }
        }
    }
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("Showcase Loop 120bpm.wav").to_string_lossy().to_string();
    let inter: Vec<f32> = l.iter().flat_map(|v| [*v, *v]).collect();
    crate::engine::write_render(&inter, &path, sr).ok()?;
    Some(path)
}

/// The Feature Showcase Set; `samples` is where its synthesized loop is written.
pub fn showcase_song(samples: &Path) -> Song {
    let mut s = demo_song();
    s.tempo = 120.0;
    let bar = 4.0;
    // the demo's own tracks explain themselves too
    let infos = [
        "Drums from the Drum Synth (each note its own drum) through a Compressor. Its Fill clip is followed by the one above it, the Main beat (Launch > Follow Action).",
        "A Subtractive Synth bass through a Saturator and an Auto Filter whose LFO moves in time; the arrangement's automation opens the filter.",
        "Pad chords on a Subtractive Synth with a Chorus; its volume is automated so it swells into the drop.",
        "A plucked lead through a ping-pong Tempo Echo, sent to both returns.",
        "An audio track playing a loop AbleCraft made itself: warped to the Set's tempo, through a Frequency Shifter and an Auto Wah.",
    ];
    for (t, i) in s.tracks.iter_mut().zip(infos) {
        t.info = i.into();
    }
    // the audio track gets its loop
    if let Some(path) = make_loop(samples)
        && let Ok(data) = load_audio(&path) {
            let mut c = Clip::midi("Drum Loop", CLIP_COLORS[11], 8.0);
            c.audio = Some(AudioRef { path, data: Some(data) });
            c.warp = true;
            c.warp_bpm = 120.0;
            let ai = s.tracks.iter().position(|t| t.kind == TrackKind::Audio).unwrap_or(0);
            let shifter = s.device("freq_shifter").map(|mut d| {
                d.set("shift", 30.0);
                d.set("mix", 35.0);
                d
            });
            let wah = s.device("auto_wah");
            let t = &mut s.tracks[ai];
            t.name = "5 Loop".into();
            t.devices.extend(shifter);
            t.devices.extend(wah);
            t.volume_db = -6.0;
            t.slots[1] = Some(c.clone());
            t.slots[3] = Some(c.clone());
            t.arrangement.push(place(&c, 32.0, 24.0));
        }

    // 6 Rhodes: Electric Piano chords, strummed, with a Chord effect adding a fifth on top
    let ri = s.add_track(TrackKind::Midi, s.tracks.len());
    let strum = s.device("midi_strum").map(|mut d| {
        d.set("spread", 35.0);
        d
    });
    let ep = s.device("epiano");
    let chorus = s.device("chorus");
    let mut rhodes = Clip::midi("Rhodes", CLIP_COLORS[6], bar * 2.0);
    for (i, ch) in [[57u8, 60, 64], [53, 57, 60], [55, 59, 62], [52, 55, 59]].iter().enumerate() {
        for &p in ch {
            rhodes.notes.push(n(p, i as f64 * 2.0, 1.7, 88));
        }
    }
    {
        let t = &mut s.tracks[ri];
        t.name = "6 Rhodes".into();
        t.color = CLIP_COLORS[6];
        t.info = "Electric Piano chords played through the Strum MIDI effect (each chord's notes one after another) and a Chorus. Grouped with the bells in Keys Group.".into();
        t.devices.extend(strum);
        t.devices.extend(ep);
        t.devices.extend(chorus);
        t.sends = vec![0.25, 0.0];
        t.volume_db = -6.0;
        t.slots[2] = Some(rhodes.clone());
        t.slots[3] = Some(rhodes.clone());
        t.arrangement.push(place(&rhodes, 16.0, 32.0));
    }

    // 7 FM Bells: held chords arpeggiated, humanized, bouncing, through a convolution reverb
    let fi = s.add_track(TrackKind::Midi, s.tracks.len());
    let arp = s.device("midi_arp").map(|mut d| {
        d.set("rate", 2.0);
        d.set("octaves", 2.0);
        d
    });
    let hum = s.device("midi_humanize");
    let fm = s.device("fm_synth");
    let conv = s.device("convolution").map(|mut d| {
        d.set("decay", 3.5);
        d.set("mix", 35.0);
        d
    });
    let mut bells = Clip::midi("Bell Chords", CLIP_COLORS[8], bar * 2.0);
    for (i, ch) in [[69u8, 72, 76], [65, 69, 72], [67, 71, 74], [64, 67, 71]].iter().enumerate() {
        for &p in ch {
            bells.notes.push(n(p, i as f64 * 2.0, 2.0, 80));
        }
    }
    {
        let t = &mut s.tracks[fi];
        t.name = "7 FM Bells".into();
        t.color = CLIP_COLORS[8];
        t.info = "Held chords turned into a two-octave Arpeggiator line, loosened by Humanize, played by the FM Synth and placed in a room by the Convolution Reverb (its made room; drop an impulse response on it to change the space).".into();
        t.devices.extend(arp);
        t.devices.extend(hum);
        t.devices.extend(fm);
        t.devices.extend(conv);
        t.volume_db = -9.0;
        t.slots[3] = Some(bells.clone());
        t.arrangement.push(place(&bells, 32.0, 24.0));
    }

    // 8 Layers: an instrument rack of three chains, its Chain Mixer open
    let li = s.add_track(TrackKind::Midi, s.tracks.len());
    let mut rack = s.device("rack");
    if let Some(r) = rack.as_mut() {
        for (name, kind, vol) in [("Keys", "epiano", -3.0), ("Strings", "string_synth", -6.0), ("Glass", "wavetable_synth", -12.0)] {
            if let Some(d) = s.device(kind) {
                r.chains.push(Chain { name: name.into(), devices: vec![d], vol_db: vol, ..Default::default() });
            }
        }
        r.preset = "Three Layers".into();
    }
    let mut pad = Clip::midi("Layered Pad", CLIP_COLORS[4], bar * 4.0);
    for (i, ch) in [[45u8, 57, 60, 64], [41, 53, 57, 60], [43, 55, 59, 62], [40, 52, 55, 59]].iter().enumerate() {
        for &p in ch {
            pad.notes.push(n(p, i as f64 * 4.0, 3.8, 70));
        }
    }
    {
        let t = &mut s.tracks[li];
        t.name = "8 Layers".into();
        t.color = CLIP_COLORS[4];
        t.info = "An instrument rack of three chains (Electric Piano, String Physics, Wavetable). The round button in the track's title opens its Chain Mixer: each chain's own column with volume, pan, on/off and Solo.".into();
        t.devices.extend(rack);
        t.chains_open = true;
        t.volume_db = -10.0;
        t.sends = vec![0.3, 0.0];
        t.slots[0] = Some(pad.clone());
        t.slots[1] = Some(pad.clone());
        t.arrangement.push(place(&pad, 0.0, 16.0));
    }

    // 9 Kit: sampled hits from the Core Library on a drum kit, with Note Chance on its hats
    let ki = s.add_track(TrackKind::Midi, s.tracks.len());
    let kit_file = crate::library::core_index().iter().find(|i| i.is_kit && i.category != crate::library::SFZ_CAT).map(|i| i.path.clone());
    let mut kit = s.device("drum_kit");
    if let (Some(k), Some(f)) = (kit.as_mut(), kit_file)
        && let Ok((name, pads, _)) = crate::library::load_kit(&f) {
            k.pads = pads;
            k.pads_by_note = true;
            k.preset = name;
        }
    let chance = s.device("midi_chance").map(|mut d| {
        d.set("chance", 80.0);
        d.set("keep", 100.0);
        d
    });
    let ts = s.device("transient").map(|mut d| {
        d.set("attack", 40.0);
        d
    });
    let mut beat = Clip::midi("Kit Beat", CLIP_COLORS[1], bar * 2.0);
    for k in 0..32 {
        let st = k as f64 * 0.25;
        if k % 4 == 0 {
            beat.notes.push(n(36, st, 0.25, 115));
        }
        if k % 8 == 4 {
            beat.notes.push(n(38, st, 0.25, 105));
        }
        beat.notes.push(n(42, st, 0.2, if k % 2 == 0 { 70 } else { 95 }));
    }
    {
        let t = &mut s.tracks[ki];
        t.name = "9 Kit".into();
        t.color = CLIP_COLORS[1];
        t.info = "A drum kit of sampled hits (Core Library), its hi-hats thinned by Note Chance (soft ones sometimes drop out, loud ones always play) and sharpened by the Transient Shaper. Open the kit in the Device View to see its pads.".into();
        t.devices.extend(chance);
        t.devices.extend(kit);
        t.devices.extend(ts);
        t.volume_db = -6.0;
        t.slots[2] = Some(beat.clone());
        t.slots[3] = Some(beat.clone());
        t.arrangement.push(place(&beat, 16.0, 40.0));
    }

    // 10 Pump Pad: a wavetable pad ducking in time, through an Auto Filter with a warm circuit
    let pi = s.add_track(TrackKind::Midi, s.tracks.len());
    let wt = s.device("wavetable_synth");
    let flt = s.device("auto_filter").map(|mut d| {
        d.set("freq", 1800.0);
        d.set("circuit", 1.0);
        d.set("drive", 6.0);
        d
    });
    let pump = s.device("pump");
    {
        let t = &mut s.tracks[pi];
        t.name = "10 Pump Pad".into();
        t.color = CLIP_COLORS[9];
        t.info = "A Wavetable pad that breathes with the beat: Pump ducks it at every quarter note; the Auto Filter runs its Warm circuit with a little Drive.".into();
        t.devices.extend(wt);
        t.devices.extend(flt);
        t.devices.extend(pump);
        t.volume_db = -12.0;
        let mut c = pad.clone();
        c.name = "Pumping".into();
        c.color = CLIP_COLORS[9];
        t.slots[3] = Some(c.clone());
        t.arrangement.push(place(&c, 32.0, 16.0));
    }

    // scenes: names, a faster last scene, a follow action on the drum fill
    s.scenes[0].name = "Intro".into();
    s.scenes[1].name = "Build".into();
    s.scenes[2].name = "Main".into();
    s.scenes[3].name = "Peak".into();
    s.scenes[3].tempo = Some(124.0);
    if let Some(Some(c)) = s.tracks.get_mut(0).and_then(|t| t.slots.get_mut(3)) {
        c.follow_action = FollowAction::Previous;
        c.follow_after = 1;
    }

    // the song's tempo: 120, rising to 124 into the peak, easing back at the end
    s.master.auto.push(AutoLane {
        target: AutoTarget::Tempo,
        points: vec![
            AutoPoint { beat: 0.0, value: tempo_to_norm(120.0), curve: 0.0 },
            AutoPoint { beat: 40.0, value: tempo_to_norm(120.0), curve: 0.0 },
            AutoPoint { beat: 48.0, value: tempo_to_norm(124.0), curve: 0.0 },
            AutoPoint { beat: 56.0, value: tempo_to_norm(118.0), curve: 0.0 },
        ],
        unlinked: 0.0,
    });
    s.locators.push(Locator { beat: 32.0, name: "Drop".into() });
    s.locators.sort_by(|a, b| a.beat.partial_cmp(&b.beat).unwrap_or(std::cmp::Ordering::Equal));

    arrange_three_minutes(&mut s);

    // the Rhodes and the bells in one group
    let rh = s.tracks.iter().position(|t| t.name == "6 Rhodes");
    let fb = s.tracks.iter().position(|t| t.name == "7 FM Bells");
    if let (Some(a), Some(b)) = (rh, fb)
        && let Some(g) = s.group_tracks(&[a, b]) {
            s.tracks[g].name = "Keys Group".into();
            s.tracks[g].info = "A group track: the Rhodes and the bells are mixed together here (fold it with its triangle).".into();
        }
    s.fix();
    s
}

/// The Showcase's arrangement: a full song of about three minutes - Intro, Groove, Build, Drop,
/// Breakdown, Build 2, Drop 2 and Outro (90 bars) - each track playing its clips where they fit,
/// with the tempo, the bass filter and the keys' volume drawn as automation, and a fade at the
/// end.
pub fn arrange_three_minutes(s: &mut Song) {
    // (name of the track, name of the clip, first bar, bars)
    const PLAN: &[(&str, &str, f64, f64)] = &[
        // Intro
        ("8 Layers", "Layered Pad", 0.0, 16.0),
        ("3 Keys", "Chords", 4.0, 20.0),
        ("6 Rhodes", "Rhodes", 4.0, 20.0),
        // Groove
        ("1 Drums", "Four Floor", 8.0, 8.0),
        ("1 Drums", "Groove", 16.0, 8.0),
        ("2 Bass", "Root Pulse", 8.0, 8.0),
        ("2 Bass", "Bassline", 16.0, 16.0),
        ("4 Pluck", "Arp", 16.0, 8.0),
        // Build
        ("1 Drums", "Groove", 24.0, 6.0),
        ("1 Drums", "Fill", 30.0, 2.0),
        ("9 Kit", "Kit Beat", 24.0, 24.0),
        ("10 Pump Pad", "Pumping", 24.0, 24.0),
        ("3 Keys", "Stabs", 24.0, 8.0),
        ("7 FM Bells", "Bell Chords", 28.0, 20.0),
        // Drop
        ("1 Drums", "Groove", 32.0, 16.0),
        ("2 Bass", "Bassline", 32.0, 16.0),
        ("5 Loop", "Drum Loop", 32.0, 16.0),
        ("4 Pluck", "Arp", 32.0, 16.0),
        ("6 Rhodes", "Rhodes", 32.0, 24.0),
        // Breakdown
        ("8 Layers", "Layered Pad", 48.0, 12.0),
        ("3 Keys", "Chords", 48.0, 8.0),
        ("7 FM Bells", "Bell Chords", 48.0, 8.0),
        // Build 2
        ("1 Drums", "Four Floor", 56.0, 2.0),
        ("1 Drums", "Fill", 58.0, 2.0),
        ("2 Bass", "Root Pulse", 56.0, 4.0),
        ("10 Pump Pad", "Pumping", 56.0, 20.0),
        ("3 Keys", "Stabs", 56.0, 20.0),
        // Drop 2
        ("1 Drums", "Groove", 60.0, 16.0),
        ("9 Kit", "Kit Beat", 60.0, 16.0),
        ("2 Bass", "Bassline", 60.0, 16.0),
        ("5 Loop", "Drum Loop", 60.0, 16.0),
        ("4 Pluck", "Arp", 60.0, 16.0),
        ("7 FM Bells", "Bell Chords", 60.0, 16.0),
        ("6 Rhodes", "Rhodes", 64.0, 12.0),
        // Outro
        ("1 Drums", "Four Floor", 76.0, 8.0),
        ("2 Bass", "Root Pulse", 76.0, 8.0),
        ("8 Layers", "Layered Pad", 76.0, 14.0),
        ("3 Keys", "Chords", 76.0, 14.0),
        ("6 Rhodes", "Rhodes", 82.0, 8.0),
    ];
    let bar = s.bar_len();
    // every track's clips by name (from its slots and its arrangement)
    let mut clips: Vec<(usize, Clip)> = vec![];
    for (ti, t) in s.tracks.iter().enumerate() {
        for c in t.slots.iter().flatten().chain(t.arrangement.iter().map(|a| &a.clip)) {
            if !clips.iter().any(|(i, k)| *i == ti && k.name == c.name) {
                clips.push((ti, c.clone()));
            }
        }
    }
    for t in s.tracks.iter_mut() {
        t.arrangement.clear();
    }
    for &(track, clip, at, bars) in PLAN {
        let Some(ti) = s.tracks.iter().position(|t| t.name == track) else { continue };
        let Some((_, c)) = clips.iter().find(|(i, k)| *i == ti && k.name == clip) else { continue };
        s.tracks[ti].arrangement.push(place(c, at * bar, bars * bar));
    }
    for t in s.tracks.iter_mut() {
        t.sort_lane();
    }
    let b = |bars: f64| bars * bar;
    // sections
    s.locators = [("Intro", 0.0), ("Groove", 8.0), ("Build", 24.0), ("Drop", 32.0), ("Breakdown", 48.0), ("Build 2", 56.0), ("Drop 2", 60.0), ("Outro", 76.0)]
        .iter()
        .map(|(name, at)| Locator { beat: b(*at), name: (*name).into() })
        .collect();
    s.loop_start = b(32.0);
    s.loop_len = b(16.0);
    // the tempo: 120, rising through each build to 124 for the drops, easing to 116 at the end
    s.master.auto.retain(|l| !matches!(l.target, AutoTarget::Tempo | AutoTarget::Volume));
    let tp = |bars: f64, bpm: f64| AutoPoint { beat: b(bars), value: tempo_to_norm(bpm), curve: 0.0 };
    s.master.auto.push(AutoLane {
        target: AutoTarget::Tempo,
        points: vec![tp(0.0, 120.0), tp(24.0, 120.0), tp(32.0, 124.0), tp(47.9, 124.0), tp(48.0, 120.0), tp(56.0, 120.0), tp(60.0, 124.0), tp(76.0, 124.0), tp(90.0, 116.0)],
        unlinked: 0.0,
    });
    // a fade at the end
    s.master.auto.push(AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: volume_norm(0.0), curve: 0.0 }, AutoPoint { beat: b(86.0), value: volume_norm(0.0), curve: 0.0 }, AutoPoint { beat: b(90.0), value: volume_norm(-40.0), curve: 0.0 }], unlinked: 0.0 });
    // the keys swell into each drop and sink back for the breakdown
    if let Some(ki) = s.tracks.iter().position(|t| t.name == "3 Keys") {
        let t = &mut s.tracks[ki];
        t.auto.retain(|l| l.target != AutoTarget::Volume);
        t.auto.push(AutoLane {
            target: AutoTarget::Volume,
            points: [(0.0, -16.0), (16.0, -10.0), (32.0, -4.0), (48.0, -9.0), (56.0, -9.0), (60.0, -4.0), (76.0, -6.0), (90.0, -14.0)].iter().map(|(at, db)| AutoPoint { beat: b(*at), value: volume_norm(*db), curve: 0.0 }).collect(),
            unlinked: 0.0,
        });
    }
    // the bass filter opens through the builds and closes for the breakdown
    if let Some(bi) = s.tracks.iter().position(|t| t.name == "2 Bass") {
        let t = &mut s.tracks[bi];
        let filt = t.devices.iter().find(|d| d.kind == "auto_filter").and_then(|d| {
            let info = d.info()?;
            let k = info.params.iter().position(|p| p.id == "freq")?;
            Some((d.uid, k, &info.params[k]))
        });
        if let Some((uid, k, pi)) = filt {
            let f = |hz: f32| pi.to_normalized(hz);
            let target = AutoTarget::Device { dev: uid, param: k as u8 };
            t.auto.retain(|l| l.target != target);
            t.auto.push(AutoLane {
                target,
                points: [(8.0, 600.0), (24.0, 900.0), (32.0, 2600.0), (48.0, 2600.0), (49.0, 700.0), (56.0, 700.0), (60.0, 2800.0), (76.0, 2800.0), (90.0, 500.0)].iter().map(|(at, hz)| AutoPoint { beat: b(*at), value: f(*hz), curve: 0.0 }).collect(),
                unlinked: 0.0,
            });
        }
    }
}

/// How long the arrangement plays, in seconds, following the song's tempo lane.
#[cfg(test)]
pub fn arrangement_seconds(s: &Song) -> f64 {
    let end = s.tracks.iter().flat_map(|t| t.arrangement.iter().map(|a| a.start + a.len)).fold(0.0f64, f64::max);
    let step = 0.25;
    let mut secs = 0.0;
    let mut beat = 0.0;
    while beat < end {
        let bpm = tempo_at(s, beat).unwrap_or(s.tempo);
        secs += step * 60.0 / bpm.max(1.0);
        beat += step;
    }
    secs
}

/// `ablecraft --make-demo DIR`: writes the Showcase as a Set file, its loop and its kit's hits in
/// DIR/Samples. The Set names them by their place beside it: the folder plays the same on any
/// computer, and no path of this one is in it (#1500).
pub fn write_showcase(dir: &Path) -> Result<std::path::PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // (the whole path: a folder as typed is another one for AbleCraft started somewhere else, and
    // the Set opened without its loop - #1463)
    let dir = &std::path::absolute(dir).map_err(|e| e.to_string())?;
    let mut song = showcase_song(&dir.join("Samples"));
    let got = crate::app::collect_samples(&mut song, dir, &dir.join("Samples"));
    if let Some(name) = got.missing.iter().chain(&got.failed).next() {
        return Err(format!("couldn't put its sample {name} beside it"));
    }
    song.name_beside(dir);
    let path = dir.join("AbleCraft Feature Showcase.ablecraft");
    let text = serde_json::to_string(&song).map_err(|e| e.to_string())?;
    crate::files::write_atomic(&path, text)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_showcase_builds_and_plays() {
        let dir = crate::test_dir::TestDir::new("showcase");
        let s = showcase_song(&dir);
        assert!(s.tracks.len() >= 10, "{}", s.tracks.len());
        assert!(s.tracks.iter().any(|t| t.chains_open));
        assert!(s.tracks.iter().any(|t| t.is_group));
        assert!(s.master.auto_lane(AutoTarget::Tempo).is_some());
        assert!(s.tracks.iter().any(|t| t.arrangement.iter().any(|a| a.clip.is_audio())));
        // about three minutes, following its tempo lane
        let secs = arrangement_seconds(&s);
        assert!((170.0..=190.0).contains(&secs), "{secs:.1} s");
        assert_eq!(s.locators.len(), 8);
        // it makes sound
        let mut rt = crate::engine::Rt::new_offline(&s, 48_000.0);
        rt.back_to_arrangement();
        rt.beat = 32.0;
        rt.playing = true;
        let mut peak = 0.0f32;
        for _ in 0..40 {
            rt.render(512);
            peak = rt.out[..1024].iter().fold(peak, |m, v| m.max(v.abs()));
        }
        assert!(peak > 1e-3 && peak.is_finite(), "{peak}");
    }
}
