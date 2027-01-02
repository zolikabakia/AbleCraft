//! Tests of Delay Compensation's wait in the engine (src/engine.rs): what is read, sent or recorded
//! goes with the sound that is heard, however long everything is held back - and with no wait nothing
//! changes.

use super::*;
use crate::model::{ArrClip, AutoLane, AutoPoint, AutoTarget};

const SR: f32 = 48_000.0;
/// What a track or return at -100 ms makes everything wait: 75 blocks of 64 frames.
const WAIT: usize = 4_800;
/// What "a slow effect in the group" makes everything wait: 16 blocks.
const SLOW: usize = 1_024;

/// Who plays 100 ms early, and so makes the rest wait: nobody, a track of its own, one inside the
/// group the tone plays in, or a return. Last, an effect with a delay of its own in the group: the
/// tone waits for it before the group's devices.
const EARLY: [&str; 5] = ["nobody", "a track", "a track in the group", "a return", "a slow effect in the group"];

fn tone(beats: usize) -> Clip {
    let data = Arc::new(AudioData::new(SR, vec![vec![0.5; 24_000 * beats], vec![-0.25; 24_000 * beats]]));
    let mut c = Clip::midi("tone", [0, 0, 0], beats as f64);
    c.audio = Some(AudioRef { path: "tone.wav".into(), data: Some(data) });
    c.looping = true;
    c
}

/// A steady tone of 32 beats at 120 BPM on track 1, in group 0, half of it sent to return 0; a silent
/// track in the group, one outside it, and a second return - one of them early. A gain on the group,
/// return 0 and Main each.
fn set(early: &str) -> Song {
    let mut s = Song::empty();
    s.tempo = 120.0;
    s.scenes.resize(3, s.scenes[0].clone());
    for k in 0..4 {
        s.add_track(TrackKind::Audio, k);
    }
    s.returns.clear();
    s.add_return();
    s.add_return();
    // (a group hears its tracks, as one made with Group Tracks does)
    (s.tracks[0].is_group, s.tracks[0].monitor) = (true, 0);
    let g = s.tracks[0].uid;
    (s.tracks[1].group, s.tracks[2].group) = (Some(g), Some(g));
    for k in 0..3 {
        let d = s.device("stereo_utility").unwrap();
        [&mut s.tracks[0].devices, &mut s.returns[0].devices, &mut s.master.devices][k].splice(.., [d]);
    }
    s.returns[1].devices.clear();
    s.fix();
    s.tracks[1].sends[0] = 0.5;
    s.tracks[1].arrangement = vec![ArrClip::new(0.0, 32.0, tone(8))];
    for slot in 0..2 {
        s.tracks[1].slots[slot] = Some(tone(8));
    }
    match early {
        "a track" => s.tracks[3].delay_ms = -100.0,
        "a track in the group" => s.tracks[2].delay_ms = -100.0,
        "a return" => s.returns[1].delay_ms = -100.0,
        "a slow effect in the group" => s.tracks[2].devices = vec![s.device("spectral_blur").unwrap()],
        _ => {}
    }
    s.fix();
    s
}

/// Down in a step at beat 5.3, up again in a slope over 2 beats.
fn lane(target: AutoTarget) -> AutoLane {
    let p = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
    AutoLane { target, points: vec![p(0.0, 0.8), p(5.3, 0.8), p(5.3, 0.2), p(9.0, 0.2), p(11.0, 0.7)], unlinked: 0.0 }
}

type Lanes = (&'static str, fn(&mut Song));

/// Everything the mixer (and an effect behind it) is moved by.
const LANES: [Lanes; 11] = [
    ("the track's volume", |s| s.tracks[1].auto = vec![lane(AutoTarget::Volume)]),
    ("the track's pan", |s| s.tracks[1].auto = vec![lane(AutoTarget::Pan)]),
    ("the track's send", |s| s.tracks[1].auto = vec![lane(AutoTarget::Send(0))]),
    ("the group's volume", |s| s.tracks[0].auto = vec![lane(AutoTarget::Volume)]),
    ("the return's volume", |s| s.returns[0].auto = vec![lane(AutoTarget::Volume)]),
    ("Main's volume", |s| s.master.auto = vec![lane(AutoTarget::Volume)]),
    ("Main's pan", |s| s.master.auto = vec![lane(AutoTarget::Pan)]),
    ("the clips' volume and pan", |s| {
        let (v, p) = (lane(AutoTarget::Volume), lane(AutoTarget::Pan));
        s.tracks[1].arrangement[0].clip.envelopes = vec![v.clone()];
        // (one of the two session clips, so a launch gives one up for the other)
        s.tracks[1].slots[0].as_mut().unwrap().envelopes = vec![v, p];
    }),
    ("the group's effect", |s| gain(s, 0)),
    ("the return's effect", |s| gain(s, 1)),
    ("Main's effect", |s| gain(s, 2)),
];

fn gain(s: &mut Song, k: usize) {
    let t = [&mut s.tracks[0], &mut s.returns[0], &mut s.master].into_iter().nth(k).unwrap();
    t.auto = vec![lane(AutoTarget::Device { dev: t.devices[0].uid, param: 0 })];
}

/// Both channels, played with the playhead moved, a loop, two launches and the arrangement taken up
/// again: each at the same frame in every render.
fn played(s: &Song, frames: usize) -> (Vec<f32>, usize) {
    let mut rt = Rt::new_offline(s, SR);
    let uid = s.tracks[1].uid;
    rt.play();
    let mut v = vec![];
    for block in 0..frames / 64 {
        match block {
            // (beat 12.8 -> 5.0, under the step)
            4_800 => rt.locate(5.0),
            6_000 => rt.launch(uid, 0),
            9_000 => rt.launch(uid, 1),
            11_000 => rt.back_to_arrangement(),
            _ => {}
        }
        rt.render(64);
        v.extend_from_slice(&rt.out);
    }
    (v, rt.pdc_total)
}

/// The blocks of `len` samples where `a` and `b` are more than `by` apart, or one isn't a number - but for
/// one alone at one of `jumps`, where a lane jumps (a loop's end, the playhead moved): a control moves
/// block by block, and which of the two the block on the very edge belongs to is a matter of rounding.
/// More than 12 of those are no matter of rounding: then none is overlooked. (One anywhere else was
/// overlooked too, and so was all that isn't a number - #1827, #1828.)
fn differs(a: &[f32], b: &[f32], len: usize, by: f32, jumps: &[usize]) -> Vec<usize> {
    let same = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by);
    let off: Vec<usize> = a.chunks(len).zip(b.chunks(len)).enumerate().filter(|(_, (a, b))| !same(a, b)).map(|(k, _)| k).collect();
    let alone = |k: usize| off.binary_search(&(k + 1)).is_err() && (k == 0 || off.binary_search(&(k - 1)).is_err());
    let edge = |k: usize| alone(k) && jumps.iter().any(|j| j.abs_diff(k) <= 1);
    let edges = off.iter().filter(|&&k| edge(k)).count();
    off.iter().copied().filter(|&k| edges > 12 || !edge(k)).collect()
}

/// The blocks of `len` samples of `x` (both channels, one after the other) over which the sound jumps:
/// by far more than two blocks before and after (one may jump at its start and its end). A slope or a
/// sweep moves as far in every block, and is none: taken for jumps, hardly a wrong block in them was
/// told (#1828).
fn jumps(x: &[f32], len: usize) -> Vec<usize> {
    let blocks: Vec<&[f32]> = x.chunks_exact(len).collect();
    let step = |k: usize, c: usize| blocks.get(k + 1).map_or(0.0, |next| (blocks[k][c] - next[c]).abs());
    let jumps = |k: usize, c: usize| step(k, c) > 0.004 + 8.0 * step(k + 2, c).max(if k < 2 { 0.0 } else { step(k - 2, c) });
    (0..blocks.len()).filter(|&k| (0..2).any(|c| jumps(k, c))).collect()
}

/// What `differs` overlooks, and what not (#1827, #1828).
#[test]
fn one_wrong_block_is_told() {
    let a: Vec<f32> = (0..40 * 128).map(|i| if i < 20 * 128 { 0.5 } else { 0.2 }).collect();
    assert_eq!(jumps(&a, 128), [19]);
    let with = |k: usize, v: f32| {
        let mut b = a.clone();
        b[k * 128 + 5] = v;
        differs(&a, &b, 128, 1e-4, &jumps(&a, 128))
    };
    assert_eq!((with(7, 0.5), with(7, 0.0), with(0, 0.0), with(7, f32::NAN)), (vec![], vec![7], vec![0], vec![7]));
    assert_eq!((with(19, 0.2), with(20, 0.5), with(22, 0.5)), (vec![], vec![], vec![22]));

    // a sound that sweeps, as an LFO or a lane's slope moves it, with one jump in it: each wrong block
    // but those at the jump is told, and every other one silent
    let wave = |k: usize| 0.5 + 0.3 * (k as f32 * 0.05).sin() + if k < 200 { 0.0 } else { 0.4 };
    let slope = |k: usize| 0.1 + 0.04 * k as f32 + if k < 200 { 0.0 } else { 2.0 };
    for (what, level) in [("a wave", &wave as &dyn Fn(usize) -> f32), ("a slope", &slope)] {
        let a: Vec<f32> = (0..400 * 128).map(|i| level(i / 128)).collect();
        let at = jumps(&a, 128);
        assert_eq!(at, [199], "{what}");
        for k in 0..400 {
            let mut b = a.clone();
            b[k * 128 + 6] = 0.0;
            assert_eq!(differs(&a, &b, 128, 2e-3, &at), if (198..=200).contains(&k) { vec![] } else { vec![k] }, "{what}, block {k}");
        }
        let b: Vec<f32> = a.iter().enumerate().map(|(i, v)| if i / 128 % 2 == 1 { 0.0 } else { *v }).collect();
        assert!(differs(&a, &b, 128, 2e-3, &at).len() >= 199, "{what}");
    }
    // a sound that jumps every 10 blocks: 12 lone blocks at the jumps are overlooked, 13 are not
    let a: Vec<f32> = (0..400 * 128).map(|i| if i / 1_280 % 2 == 0 { 0.5 } else { 0.2 }).collect();
    let at = jumps(&a, 128);
    assert_eq!(at, (1..40).map(|k| k * 10 - 1).collect::<Vec<_>>());
    for n in [12, 13] {
        let mut b = a.clone();
        at[..n].iter().for_each(|k| b[k * 128] = 0.0);
        assert_eq!(differs(&a, &b, 128, 1e-4, &at), if n == 12 { &[] } else { &at[..n] });
    }
}

/// Volume, pan, sends, clip envelopes and the effects on groups, returns and Main move with the sound
/// that is in them, however long Delay Compensation holds it back: the same sound, only later - on past
/// a loop's end, a move of the playhead and a launch too (#1583).
#[test]
fn the_mixer_moves_with_the_sound_it_holds() {
    std::thread::scope(|scope| {
        for looped in [false, true] {
            scope.spawn(move || {
                for (what, set_lane) in LANES {
                    let song = |early: &str| {
                        let mut s = set(early);
                        set_lane(&mut s);
                        (s.loop_on, s.loop_start, s.loop_len, s.quant) = (looped, 4.0, 4.0, 4.0);
                        s.fix();
                        s
                    };
                    let frames = 13_000 * 64;
                    let (now, wait) = played(&song(EARLY[0]), frames);
                    assert_eq!(wait, 0);
                    // (what moves is heard: before the step and after it, away from the clip's ends)
                    let at = |beat: f64| now[(beat * 24_000.0) as usize * 2..][..2].to_vec();
                    let (high, low) = (at(5.1), at(5.6));
                    assert!(high.iter().zip(&low).any(|(a, b)| (a - b).abs() > 0.02), "{what} moves: {high:?} to {low:?}");
                    let jumps = jumps(&now, 128);
                    // (the loop's ends, the lane's steps, the playhead moved, the launches: none of a slope's blocks,
                    // of which there are hundreds - #1828)
                    assert!((4..=16).contains(&jumps.len()), "{what}, looped {looped}, jumps at {jumps:?}");
                    for early in &EARLY[1..] {
                        let (later, wait) = played(&song(early), frames);
                        assert_eq!(wait, if early.starts_with("a slow") { SLOW } else { WAIT }, "{early}");
                        assert_eq!(differs(&now, &later[wait * 2..], 128, 1e-4, &jumps), [0; 0], "{what}, looped {looped}, {early} early: the blocks that differ (of {})", frames / 64);
                    }
                }
            });
        }
    });
}

/// An export with something early in it is the export without: its end, and what rings out after it,
/// too (#1583).
#[test]
fn an_export_moves_its_mixer_with_the_sound() {
    let dir = crate::test_dir::TestDir::new("wait-1583");
    let file = |early: &str, set_lane: fn(&mut Song), n: usize| {
        let mut s = set(early);
        set_lane(&mut s);
        // (up to beat 10, on the slope; a whole number of blocks, so they lie the same after it)
        (s.loop_start, s.loop_len) = (4.0, 6.0);
        s.fix();
        let path = dir.join(format!("{n}.wav"));
        export_with(&s, path.to_str().unwrap(), &ExportOpts { sr: 48_000, bits: 32, tail_secs: 0.5, range: ExportRange::Loop, ..Default::default() }).unwrap();
        let d = crate::model::load_audio(path.to_str().unwrap()).unwrap();
        d.ch().iter().map(|c| c.to_vec()).collect::<Vec<Vec<f32>>>()
    };
    for (k, (what, set_lane)) in LANES.into_iter().enumerate() {
        let now = file(EARLY[0], set_lane, k * 10);
        assert!(now.len() == 2 && now[0].len() > 48_000 * 3);
        for (e, early) in EARLY[1..].iter().enumerate() {
            let later = file(early, set_lane, k * 10 + e + 1);
            for (a, b) in now.iter().zip(&later) {
                assert_eq!(a.len(), b.len());
                // (the lane's step, at beat 5.3 of a file from beat 4, is the only jump - and a clip's envelopes
                // begin again where it comes round, at beat 8)
                let jumps = [31_200 / 64, 96_000 / 64];
                let jumps = &jumps[..if what.starts_with("the clips'") { 2 } else { 1 }];
                assert_eq!(differs(a, b, 64, 1e-4, jumps), [0; 0], "{what}, {early} early");
            }
        }
    }
}

type Sent = Vec<(usize, (usize, [u8; 3]))>;

/// The block `sent` stops at: a note has just begun (at the loop's start, 35 blocks before).
const STOP: usize = 3_560;

/// What a drum machine on the clock (port 0) and a synth on a track's MIDI To (port 1) are sent, each
/// with the block it came in: the Set played from beat 0 past a loop's end, the playhead moved, stopped
/// and played on, its tempo changed. The `own` Track Delay is the MIDI track's.
fn sent(early: f32, own: f32, inst: bool) -> (Sent, usize) {
    let mut s = Song::empty();
    s.tempo = 120.0;
    let (m, o) = (s.add_track(TrackKind::Midi, 0), s.add_track(TrackKind::Audio, 1));
    if inst {
        let mut d = s.device("ext_inst").unwrap();
        d.set("port", 1.0);
        s.tracks[m].devices = vec![d];
    } else {
        s.tracks[m].devices.clear();
        s.tracks[m].output = "Synth".into();
    }
    (s.tracks[m].delay_ms, s.tracks[o].delay_ms) = (own, early);
    let notes: Vec<(u8, f64, f64)> = (0..16).map(|k| (60 + k as u8 % 3, k as f64 * 0.5, 0.45)).chain([(40, 0.0, 8.0)]).collect();
    s.tracks[m].arrangement = vec![ArrClip::new(0.0, 64.0, { let mut c = super::cycle14_tests::clip("c", &notes, 8.0); c.looping = true; c })];
    (s.loop_on, s.loop_start, s.loop_len) = (true, 0.0, 4.0);
    s.fix();
    let mut rt = Rt::new_offline(&s, SR);
    let (tx, rx) = std::sync::mpsc::sync_channel(100_000);
    rt.midi_out = Some(tx);
    rt.out_ports = vec!["Drums".into(), "Synth".into()];
    rt.set_clock_ports(vec![0]);
    rt.play();
    let mut v = vec![];
    for block in 0..6_000 {
        match block {
            // (a loop round is 1500 blocks)
            2_000 => rt.locate(1.3),
            2_500 => {
                s.tempo = 60.0;
                rt.sync(&s);
            }
            STOP => rt.stop(),
            4_000 => rt.play(),
            _ => {}
        }
        rt.render(64);
        v.extend(rx.try_iter().map(|m| (block, m)));
    }
    rt.stop();
    v.extend(rx.try_iter().map(|m| (6_000, m)));
    (v, rt.pdc_total)
}

/// The notes of `v`: (block, pitch, on).
fn notes(v: &Sent) -> Vec<(usize, u8, bool)> {
    v.iter().filter(|(_, (p, m))| *p == 1 && matches!(m[0] & 0xF0, 0x80 | 0x90)).map(|(b, (_, m))| (*b, m[1], m[0] & 0xF0 == 0x90)).collect()
}

/// Hardware on the MIDI clock and a synth on MIDI To play with the music that waits, not ahead of it
/// (#1584): the same messages, as much later as everything else, and at Stop all goes silent at once.
/// A track that is itself to play early does, and an External Instrument is sent its notes at once, as
/// its way back is lined up already.
#[test]
fn hardware_waits_with_the_music() {
    let blocks = WAIT / 64;
    let (now, wait) = sent(0.0, 0.0, false);
    assert_eq!(wait, 0);
    assert!(notes(&now).len() > 30 && now.iter().filter(|m| m.1.1[0] == 0xF8).count() > 200, "{now:?}");
    let (later, wait) = sent(-100.0, 0.0, false);
    assert_eq!(wait, WAIT);
    // (up to the Stop and after it: what was still to come when it stopped is not played)
    for (from, to) in [(0, STOP), (4_000, 6_000)] {
        let of = |v: &Sent, a: usize, b: usize| v.iter().filter(|m| (a..b).contains(&m.0)).map(|(b, m)| (*b, *m)).collect::<Sent>();
        let (a, b) = (of(&now, from, to - blocks), of(&later, from, to));
        assert_eq!(a.len(), b.len(), "from block {from}");
        for (x, y) in a.iter().zip(&b) {
            assert_eq!((x.0 + blocks, x.1), *y, "from block {from}");
        }
    }
    let stop = |v: &Sent| v.iter().filter(|m| (STOP..4_000).contains(&m.0) && m.1.0 == 0).map(|m| (m.0, m.1.1[0])).collect::<Vec<_>>();
    assert_eq!(stop(&later), [(STOP, 0xFC)], "one Stop, at once, and no tick after it");
    assert_eq!(stop(&now), stop(&later));
    // (the notes that still waited for the music when it stopped don't begin any more)
    let begun = |v: &Sent, a: usize, b: usize| notes(v).iter().filter(|n| n.2 && (a..b).contains(&n.0)).count();
    assert!(begun(&now, STOP - blocks, STOP) > 0, "none waited: nothing is tested");
    assert_eq!(begun(&later, STOP, 4_000), 0, "a note begun at the Stop");
    // no note left on, begun twice or ended before it began, in any of them
    // (a track set to play late too: its notes leave that much later - #1752)
    for (early, own, inst) in [(0.0, 0.0, false), (-100.0, 0.0, false), (0.0, -100.0, false), (-100.0, -50.0, false), (0.0, 0.0, true), (-100.0, 0.0, true), (0.0, 100.0, false), (-100.0, 40.0, false)] {
        let what = format!("another track at {early}, this one at {own}, External Instrument {inst}");
        let (v, _) = sent(early, own, inst);
        let mut on: Vec<u8> = vec![];
        for (b, p, down) in notes(&v) {
            if down {
                assert!(!on.contains(&p), "{what}: {p} begun twice at block {b}");
                on.push(p);
            } else {
                on.retain(|x| *x != p);
            }
        }
        assert!(on.is_empty(), "{what}: left on: {on:?}");
        assert!(!notes(&v).iter().any(|n| (STOP + 1..4_000).contains(&n.0)), "{what}: nothing while it is stopped");
        // how much later the first notes come than without a wait
        let first = |v: &Sent| notes(v).iter().filter(|n| n.2).map(|n| n.0).take(8).collect::<Vec<_>>();
        let late = if inst { 0 } else { ((-early).max(-own) + own) as usize * 48 / 64 };
        assert_eq!(first(&v), first(&now).iter().map(|b| b + late).collect::<Vec<_>>(), "{what}");
    }
}

/// Holding messages back asks for no memory on the audio thread, however many there are, and none of
/// them is lost when there is no more room: the oldest go early (#1584).
#[test]
fn what_waits_for_the_music_has_its_room() {
    let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE * 4);
    let mut later = std::collections::VecDeque::with_capacity(LATER_ROOM);
    let (allocs, frees, ()) = crate::alloc_count::count(|| {
        for k in 0..LATER_ROOM + 100 {
            Out { tx: Some(&tx), later: &mut later, now: k as u64, track: 1 }.to(1_000_000, 0, [0x90, (k % 128) as u8, 1 + (k / 128) as u8]);
        }
        Out { tx: Some(&tx), later: &mut later, now: 0, track: 1 }.due(u64::MAX);
    });
    assert_eq!((allocs, frees, later.len()), (0, 0, 0));
    let got: Vec<usize> = rx.try_iter().map(|(_, m)| m[1] as usize + (m[2] as usize - 1) * 128).collect();
    assert_eq!(got, (0..LATER_ROOM + 100).collect::<Vec<_>>(), "all of them, in their order");
    // a wait that gets shorter doesn't let a note-off past its note
    let mut out = Out { tx: Some(&tx), later: &mut later, now: 0, track: 1 };
    out.to(4_800, 0, [0x90, 60, 100]);
    out.to(0, 0, [0x80, 60, 0]);
    out.to(0, 0, [0x81, 60, 0]);
    out.due(1);
    assert_eq!(rx.try_iter().map(|m| m.1[0]).collect::<Vec<_>>(), [0x81], "another channel waits for nothing");
    out.due(4_801);
    assert_eq!(rx.try_iter().map(|m| m.1[0]).collect::<Vec<_>>(), [0x90, 0x80]);
}

/// Tracks on one hardware synth's channel each keep their own time: one set to play early comes early,
/// and an External Instrument at once, whatever another track still has waiting there (#1750). Every
/// note-off still comes after its note.
#[test]
fn tracks_on_one_channel_keep_their_own_time() {
    let song = |others: bool, inst: bool| {
        let mut s = Song::empty();
        s.tempo = 120.0;
        for k in 0..3 {
            s.add_track(TrackKind::Midi, k);
        }
        for (k, pitch) in [(0, 60), (1, 40)] {
            // (the second track always has notes waiting)
            let step = if k == 0 { 0.5 } else { 0.125 };
            let notes: Vec<(u8, f64, f64)> = (0..(8.0 / step) as usize).map(|i| (pitch + i as u8 % 3, i as f64 * step, step * 0.9)).collect();
            s.tracks[k].arrangement = vec![ArrClip::new(0.0, 8.0, super::cycle14_tests::clip("c", &notes, 8.0))];
            s.tracks[k].devices.clear();
            if k == 0 && inst {
                let mut d = s.device("ext_inst").unwrap();
                d.set("port", 0.0);
                s.tracks[k].devices = vec![d];
            } else if k == 0 || others {
                s.tracks[k].output = "Synth".into();
            }
        }
        if inst { s.tracks[2].delay_ms = -100.0 } else { s.tracks[0].delay_ms = -100.0 }
        s.fix();
        let mut rt = Rt::new_offline(&s, SR);
        let (tx, rx) = std::sync::mpsc::sync_channel(100_000);
        rt.midi_out = Some(tx);
        rt.out_ports = vec!["Synth".into()];
        rt.play();
        let mut v: Vec<(usize, u8, bool)> = vec![];
        for block in 0..3_200 {
            rt.render(64);
            v.extend(rx.try_iter().filter(|(_, m)| matches!(m[0] & 0xF0, 0x80 | 0x90)).map(|(_, m)| (block, m[1], m[0] & 0xF0 == 0x90)));
        }
        assert_eq!(rt.pdc_total, WAIT);
        v
    };
    for inst in [false, true] {
        let of = |v: &[(usize, u8, bool)], from: u8| v.iter().filter(|n| (from..from + 3).contains(&n.1)).copied().collect::<Vec<_>>();
        let (alone, both) = (song(false, inst), song(true, inst));
        assert!(of(&alone, 60).len() > 30 && of(&both, 40).len() > 100);
        assert_eq!(of(&alone, 60), of(&both, 60), "External Instrument {inst}: the early one, with the other beside it");
        // (on its beats: 187.5 blocks for half a beat)
        for (k, n) in of(&both, 60).iter().filter(|n| n.2).enumerate() {
            assert!(n.0.abs_diff((k as f64 * 187.5) as usize) <= 1, "External Instrument {inst}: note {k}");
        }
        for (k, n) in of(&both, 40).iter().filter(|n| n.2).enumerate() {
            assert!(n.0.abs_diff((k as f64 * 46.875) as usize + WAIT / 64) <= 1, "External Instrument {inst}: the other track's note {k}");
        }
        // each note begins, then ends
        for from in [60, 40] {
            let mut on: Vec<u8> = vec![];
            for (b, p, down) in of(&both, from) {
                assert_eq!(down, !on.contains(&p), "External Instrument {inst}: {p} at block {b}");
                if down { on.push(p) } else { on.retain(|x| *x != p) }
            }
        }
    }
}

/// Back to Arrangement, for one track or for all, just after another track's Track Delay made the wait
/// shorter: a session clip's notes that still wait for their outside synth are ended after they begin. The
/// note-offs went out first, and the notes hung (#1750).
#[test]
fn back_to_arrangement_leaves_no_outside_note_on() {
    let song = |early: f32| {
        let mut s = Song::empty();
        s.tempo = 120.0;
        s.add_track(TrackKind::Midi, 0);
        s.add_track(TrackKind::Audio, 1);
        let notes: Vec<(u8, f64, f64)> = (0..32).map(|i| (60 + i as u8 % 5, i as f64 * 0.125, 0.3)).collect();
        s.tracks[0].slots[0] = Some(super::cycle14_tests::clip("c", &notes, 4.0));
        s.tracks[0].devices.clear();
        s.tracks[0].output = "Synth".into();
        s.tracks[1].delay_ms = early;
        s.fix();
        // (the same tracks in both)
        (s.tracks[0].uid, s.tracks[1].uid) = (71, 72);
        s
    };
    let (long, short) = (song(-500.0), song(0.0));
    for one in [false, true] {
        for blocks in 0..40 {
            let mut rt = Rt::new_offline(&long, SR);
            let (tx, rx) = std::sync::mpsc::sync_channel(100_000);
            rt.midi_out = Some(tx);
            rt.out_ports = vec!["Synth".into()];
            rt.launch(71, 0);
            (0..800 + blocks * 3).for_each(|_| rt.render(64));
            rt.sync_with(&short, Arc::new(crate::model::grooved(&short)));
            (0..blocks * 9).for_each(|_| rt.render(64));
            if one { rt.back_to_arrangement_track(71) } else { rt.back_to_arrangement() }
            (0..1_500).for_each(|_| rt.render(64));
            let mut on: Vec<u8> = vec![];
            let mut heard = 0;
            for (_, m) in rx.try_iter() {
                match m[0] & 0xF0 {
                    0x90 => {
                        heard += 1;
                        on.push(m[1]);
                    }
                    0x80 => on.retain(|p| *p != m[1]),
                    _ => {}
                }
            }
            assert!(heard > 10 && on.is_empty(), "one track {one}, {} blocks after: {on:?} of {heard} left on", blocks * 9);
        }
    }
}

/// Effects and modulators that follow the song's position work on the sound they are given, however long
/// it has waited: on a group, a return, Main and a track that takes another's sound, with one thread and
/// with several, in an export too (#1753).
#[test]
fn synced_effects_follow_the_sound_they_get() {
    type Put = fn(&mut Song, Vec<Device>);
    let places: [(&str, Put); 4] = [
        ("the group", |s, d| s.tracks[0].devices = d),
        ("the return", |s, d| s.returns[0].devices = d),
        ("Main", |s, d| s.master.devices = d),
        ("a track that takes the group's sound", |s, d| {
            s.tracks[3].input = crate::model::track_tag(0, &s.tracks[0]);
            s.tracks[3].monitor = 0;
            s.tracks[3].devices = d;
        }),
    ];
    std::thread::scope(|scope| {
        for (place, put) in places {
            scope.spawn(move || {
                for what in ["pump", "mod_lfo"] {
                    let song = |early: &str| {
                        let mut s = set(early);
                        for d in [&mut s.tracks[0].devices, &mut s.returns[0].devices, &mut s.master.devices] {
                            d.clear();
                        }
                        let mut d = vec![s.device(what).unwrap()];
                        if what == "mod_lfo" {
                            let g = s.device("stereo_utility").unwrap();
                            d[0].set("sync", 1.0);
                            d[0].mod_target = Some((g.uid, 0));
                            d.push(g);
                        }
                        put(&mut s, d);
                        s.tracks[1].arrangement[0].clip.name = what.into();
                        (s.loop_on, s.loop_start, s.loop_len, s.quant) = (true, 4.0, 4.0, 4.0);
                        s.fix();
                        s
                    };
                    let frames = 7_000 * 64;
                    let (now, wait) = played(&song(EARLY[0]), frames);
                    assert_eq!(wait, 0);
                    let beat = &now[24_000 * 2 * 2..24_000 * 2 * 3];
                    let (lo, hi) = beat.iter().step_by(2).fold((1e9f32, -1e9f32), |(a, b), v| (a.min(*v), b.max(*v)));
                    assert!(hi - lo > 0.05, "{what} on {place} moves: {lo} to {hi}");
                    for early in ["a track in the group", "a return", "a track"] {
                        // (track 3 is the one that takes the sound here)
                        if early == "a track" && place.starts_with("a track") {
                            continue;
                        }
                        let (later, wait) = played(&song(early), frames);
                        assert_eq!(wait, WAIT, "{early}");
                        // (from where the sound has begun: what swells from nothing swells once)
                        // (no block is overlooked: what moves here sweeps, and in `now` and `later` alike - #1828)
                        let skip = 9_600 * 2;
                        assert_eq!(differs(&now[skip..], &later[wait * 2 + skip..], 128, 2e-3, &[]), [0; 0], "{what} on {place}, {early} early: the blocks that differ");
                    }
                }
            });
        }
    });
}

/// What a return sends on to a later return comes through that one in time with the rest, whichever of
/// them holds the sound up (#1740): the same as with nothing held up, only later.
#[test]
fn a_return_sends_on_in_time() {
    let song = |slow: [f32; 3], late: f32| {
        let mut s = Song::empty();
        s.tempo = 120.0;
        s.add_track(TrackKind::Audio, 0);
        s.returns.clear();
        for _ in 0..3 {
            s.add_return();
            s.returns.last_mut().unwrap().devices.clear();
        }
        s.fix();
        // (a click a beat, to return 0 alone, which goes on to 1 and 2, and 1 to 2; what comes straight
        // is the track's)
        let mut x = vec![0.0f32; 24_000];
        x[..32].fill(0.5);
        let mut c = Clip::midi("click", [0, 0, 0], 1.0);
        c.audio = Some(AudioRef { path: "click.wav".into(), data: Some(Arc::new(AudioData::new(SR, vec![x.clone(), x]))) });
        c.looping = true;
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 32.0, c)];
        s.tracks[0].sends[0] = 0.5;
        (s.returns[0].sends[1], s.returns[0].sends[2], s.returns[1].sends[2]) = (0.5, 0.25, 0.3);
        s.returns[0].delay_ms = late;
        for (k, ms) in slow.into_iter().enumerate() {
            // (all dry: it holds the sound up, and no more)
            if ms > 0.0 {
                let mut d = s.device("spectral_blur").unwrap();
                d.set("mix", 0.0);
                s.returns[k].devices = vec![d];
            }
        }
        s.fix();
        s
    };
    let render = |s: &Song| {
        let mut rt = Rt::new_offline(s, SR);
        rt.play();
        let mut v = vec![];
        for _ in 0..1_200 {
            rt.render(64);
            v.extend(rt.out.chunks(2).map(|f| f[0]));
        }
        (v, rt.pdc_total)
    };
    for late in [0.0, 30.0] {
        let (now, wait) = render(&song([0.0; 3], late));
        assert_eq!(wait, 0);
        for (slow, want) in [([1.0, 0.0, 0.0], 1), ([0.0, 1.0, 0.0], 1), ([0.0, 0.0, 1.0], 1), ([1.0, 1.0, 0.0], 2), ([0.0, 1.0, 1.0], 2), ([1.0, 1.0, 1.0], 3)] {
            let (later, wait) = render(&song(slow, late));
            assert_eq!(wait, want * SLOW, "{slow:?}");
            for (i, (a, b)) in now.iter().zip(&later[wait..]).enumerate() {
                assert!((a - b).abs() < 2e-3, "{slow:?}, return 0 {late} ms late: {b}, not {a}, at frame {i}");
            }
        }
    }
    // a return set to play early does, for what it sends on too: nothing else moves
    let mut s = song([0.0; 3], 0.0);
    s.returns[2].delay_ms = -100.0;
    let (now, _) = render(&song([0.0; 3], 0.0));
    s.returns[2].mute = true;
    let mut quiet = song([0.0; 3], 0.0);
    quiet.returns[2].mute = true;
    let (a, (b, wait)) = (render(&quiet).0, render(&s));
    assert_eq!(wait, WAIT);
    assert!(a.iter().zip(&b[wait..]).all(|(a, b)| (a - b).abs() < 1e-5) && now != a, "the others with an early return beside them");
}
