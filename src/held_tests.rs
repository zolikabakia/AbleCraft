//! Tests of what an instrument is told (src/engine.rs), each note by its own id and to the frame: a
//! note that begins ends, a held one sounds on over a cut, and controller messages keep their order.
//! Here too: what an unwarped clip's audio is read at while its pitch moves.

use super::*;
use crate::model::{ArrClip, AutoLane, AutoPoint, AutoTarget, Chain};

const SR: f32 = 48_000.0;
/// Frames a beat at 120 BPM.
const BEAT: f64 = 24_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Told {
    On(u8, u32),
    Off(u8, u32),
    Msg([u8; 3]),
}

type Log = Arc<std::sync::Mutex<Vec<(usize, Told)>>>;

/// A silent instrument that tells notes apart by their ids and writes down all it is told, with the
/// frame.
struct Clerk {
    log: Log,
    at: usize,
}

impl Clerk {
    fn put(&self, offset: usize, t: Told) {
        self.log.lock().unwrap().push((self.at + offset, t));
    }
}

impl Plugin for Clerk {
    stub_basics!(&crate::inst::DUO_INFO);
    fn reset(&mut self) {}
    fn process(&mut self, _: &mut [Vec<f32>], frames: usize) {
        self.at += frames;
    }
    fn note_ids(&self) -> bool {
        true
    }
    fn note_on_id(&mut self, offset: usize, note: u8, _: u8, id: u32) {
        self.put(offset, Told::On(note, id));
    }
    fn note_off_id(&mut self, offset: usize, note: u8, id: u32) {
        self.put(offset, Told::Off(note, id));
    }
    fn midi(&mut self, offset: usize, m: [u8; 3]) {
        self.put(offset, Told::Msg(m));
    }
}

/// A clerk in the place of the last device among `devs`, in its rack's first chain if it is one.
fn clerk(devs: &mut [DevRt]) -> Log {
    let d = devs.last_mut().unwrap();
    if let Some(c) = d.chains.first_mut() {
        return clerk(&mut c.devs);
    }
    let log = Log::new(std::sync::Mutex::new(Vec::with_capacity(10_000)));
    d.plugin = Box::new(Clerk { log: log.clone(), at: 0 });
    log
}

/// A note as it sounded: its pitch, and the beats it began and ended at (infinity: it hangs).
pub(crate) type Sounded = (u8, f64, f64);

fn sounded(log: &Log, from: f64) -> Vec<Sounded> {
    sounded_at(log, from, BEAT)
}

/// `sounded` where a beat is `beat` frames long.
fn sounded_at(log: &Log, from: f64, beat: f64) -> Vec<Sounded> {
    let len = beat;
    let mut v: Vec<(u32, Sounded)> = vec![];
    for (at, t) in log.lock().unwrap().iter() {
        let beat = from + *at as f64 / len;
        match *t {
            Told::On(p, id) => v.push((id, (p, beat, f64::INFINITY))),
            Told::Off(p, id) => {
                // (an instrument knows a note by its id: every one it has of that ends)
                for n in v.iter_mut().filter(|n| n.0 == id && n.1.0 == p && n.1.2.is_infinite()) {
                    n.1.2 = beat;
                }
            }
            Told::Msg(_) => {}
        }
    }
    v.into_iter().map(|n| n.1).collect()
}

/// Whether `pitch` sounds at `beat`.
pub(crate) fn sounds(v: &[Sounded], pitch: u8, beat: f64) -> bool {
    v.iter().any(|n| n.0 == pitch && n.1 <= beat && beat < n.2)
}

fn run(rt: &mut Rt, beats: f64) {
    let mut left = (beats * BEAT) as usize;
    while left > 0 {
        let n = left.min(480);
        rt.render(n);
        left -= n;
    }
}

/// The notes track 0 of `s` gives its instrument at the tempo of `s`, played from the start for `beats`
/// beats - of the session clock, where the song is looped.
pub(crate) fn played_through(s: &Song, beats: f64) -> Vec<Sounded> {
    let beat = 60.0 / s.tempo * SR as f64;
    let mut rt = Rt::new_offline(s, SR);
    let log = clerk(&mut rt.tracks.get_mut(&s.tracks[0].uid).unwrap().devs);
    rt.play();
    run(&mut rt, beats * beat / BEAT);
    sounded_at(&log, 0.0, beat)
}

/// The notes track `t` of `s` (at 120 BPM) gives its instrument: its arrangement from beat `from`, or
/// its clip in `slot`, launched there - for `beats` beats; a launched clip is stopped then, and two
/// more bars follow.
pub(crate) fn played(s: &Song, t: usize, slot: Option<usize>, from: f64, beats: f64) -> Vec<Sounded> {
    let uid = s.tracks[t].uid;
    let mut rt = Rt::new_offline(s, SR);
    let log = clerk(&mut rt.tracks.get_mut(&uid).unwrap().devs);
    rt.locate(from);
    match slot {
        Some(slot) => rt.launch(uid, slot),
        None => rt.play(),
    }
    run(&mut rt, beats);
    if slot.is_some() {
        rt.stop_track(uid);
        run(&mut rt, 8.0);
    }
    sounded(&log, from)
}

fn clip(notes: &[(u8, f64, f64)], len: f64) -> Clip {
    super::cycle14_tests::clip("c", notes, len)
}

fn set() -> Song {
    super::cycle14_tests::set(1)
}

/// Two notes of a pitch that begin on the same frame - written twice, pulled together by a groove, or
/// one going on where the other begins - both end: the first one's note-off came before its note-on,
/// and it hung until Stop (#1580).
#[test]
fn two_notes_on_one_frame_both_end() {
    let straight = crate::library::GrooveFile { format: "ablecraft-groove".into(), version: 1, name: "Straight".into(), grid: 0.25, length: 4.0, timing: vec![0.0; 16], velocity: vec![1.0; 16] };
    for (what, notes, groove, from) in [
        ("written twice", [(48, 1.0, 1.0), (48, 1.0, 2.0)], false, 0.0),
        ("pulled together by a groove", [(48, 1.0, 1.0), (48, 1.06, 1.5)], true, 0.0),
        ("one held, one begun where playing starts", [(48, 0.0, 3.0), (48, 1.5, 1.0)], false, 1.5),
    ] {
        for slot in [None, Some(0)] {
            let mut s = set();
            s.groove_pool.push(crate::model::PoolGroove { quantize: 1.0, ..crate::model::PoolGroove::new(straight.clone()) });
            let mut c = clip(&notes, 4.0);
            c.groove = groove.then_some(0);
            if slot.is_some() {
                c.start_marker = from;
                s.tracks[0].slots[0] = Some(c);
            } else {
                s.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
            }
            s.fix();
            let v = played(&s, 0, slot, if slot.is_some() { 0.0 } else { from }, 6.0);
            let at = if slot.is_some() { 0.0 } else { from };
            assert!(v.iter().all(|n| n.2.is_finite()), "{what}, slot {slot:?}: {v:?}");
            // (the later one is played in the other's place, for its own length: with it left out, the first
            // one would end too - #1831)
            let begun: Vec<_> = v.iter().filter(|n| n.0 == 48 && n.1 < at + 1.1).collect();
            assert!(begun.len() == 1 && (begun[0].2 - begun[0].1 - notes[1].2).abs() < 0.01, "{what}, slot {slot:?}: {v:?}");
            assert!(v.iter().all(|n| n.2 > n.1), "{what}, slot {slot:?}: {v:?}");
        }
    }
}

/// A clip launched on the frame a note of the one before begins on lets that note go, at any tempo
/// (#1580: where a launch shortens what is held).
#[test]
fn a_launch_lets_go_of_a_note_begun_on_its_frame() {
    for tempo in [120.0, 117.3, 93.0, 140.7] {
        let mut s = set();
        s.tempo = tempo;
        // (the loop comes round right where the other clip takes over)
        let mut a = clip(&[(48, 0.0, 4.0), (50, 3.999_99, 1.0)], 4.0);
        a.looping = true;
        s.tracks[0].slots[0] = Some(a);
        s.tracks[0].slots[1] = Some(clip(&[(60, 0.0, 1.0)], 4.0));
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, SR);
        let log = clerk(&mut rt.tracks.get_mut(&uid).unwrap().devs);
        rt.launch(uid, 0);
        run(&mut rt, 5.0);
        rt.launch(uid, 1);
        run(&mut rt, 7.0);
        rt.stop_track(uid);
        run(&mut rt, 8.0);
        let v = sounded(&log, 0.0);
        assert!(v.iter().any(|n| n.0 == 48) && v.iter().any(|n| n.0 == 60), "at {tempo}: {v:?}");
        assert!(v.iter().all(|n| n.2.is_finite()), "at {tempo}: {v:?}");
    }
}

/// A note as long as its loop sounds through every pass behind the effects that move notes in time: the
/// late note-off of the pass before ended the new note, which has the same id (#1582).
#[test]
fn a_looped_note_sounds_on_behind_effects_that_move_it() {
    type Fx = (&'static str, &'static [(&'static str, f32)], &'static [(u8, f64, f64)]);
    let held: &[(u8, f64, f64)] = &[(60, 0.0, 4.0), (64, 0.0, 4.0)];
    // (from which pass: Key Up plays a note as it is let go, so the first one in the second)
    let cases: [(Fx, usize); 5] = [
        (("midi_humanize", &[("timing", 60.0), ("velocity", 0.0)], held), 0),
        (("midi_strum", &[("spread", 60.0), ("dir", 2.0)], held), 0),
        (("midi_length", &[("sync", 0.0), ("length", 2_200.0)], held), 0),
        (("midi_length", &[("sync", 0.0), ("length", 2_200.0), ("trigger", 1.0)], held), 1),
        (("midi_echo", &[("sync", 0.0), ("time_ms", 90.0)], held), 0),
    ];
    for ((kind, params, notes), from) in cases {
        for slot in [None, Some(0)] {
            let mut s = set();
            let mut d = s.device(kind).unwrap();
            for (id, v) in params {
                d.set(id, *v);
            }
            s.tracks[0].devices.insert(0, d);
            let mut c = clip(notes, 4.0);
            c.looping = true;
            if slot.is_some() {
                s.tracks[0].slots[0] = Some(c);
            } else {
                s.tracks[0].arrangement = vec![ArrClip::new(0.0, 48.0, c)];
            }
            s.fix();
            // (12 passes, and on until all is let go)
            let v = played(&s, 0, slot, 0.0, if slot.is_some() { 48.0 } else { 54.0 });
            for pass in from..12 {
                for (pitch, beat) in [60, 64].into_iter().flat_map(|p| [0.3, 1.0, 2.0, 3.0, 3.9].map(|b| (p, b))) {
                    assert!(sounds(&v, pitch, pass as f64 * 4.0 + beat), "{kind} {params:?}, slot {slot:?}: {pitch} is silent at beat {beat} of pass {pass}: {v:?}");
                }
            }
            assert!(v.iter().all(|n| n.2.is_finite()), "{kind} {params:?}, slot {slot:?}: {v:?}");
        }
    }
}

/// MIDI Echo's time turned down while an echo still waits for its end: the next pass's echo, the same
/// note, sounds to its own end and not to the old one's (#1582, #1742).
#[test]
fn an_echo_turned_shorter_leaves_the_next_pass_whole() {
    for slot in [None, Some(0)] {
        let mut s = set();
        let mut d = s.device("midi_echo").unwrap();
        for (id, v) in [("sync", 0.0), ("time_ms", 1_000.0), ("repeats", 1.0), ("pitch", 12.0), ("feedback", 90.0)] {
            d.set(id, v);
            assert_eq!(d.get(id), Some(v), "{id}");
        }
        s.tracks[0].devices.insert(0, d);
        let mut c = clip(&[(60, 0.0, 3.9)], 4.0);
        c.looping = true;
        match slot {
            Some(k) => s.tracks[0].slots[k] = Some(c),
            None => s.tracks[0].arrangement = vec![ArrClip::new(0.0, 16.0, c)],
        }
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, SR);
        let log = clerk(&mut rt.tracks.get_mut(&uid).unwrap().devs);
        match slot {
            Some(k) => rt.launch(uid, k),
            None => rt.play(),
        }
        // (the first pass's echo, of beats 2 to 5.9, is turned down in beat 3.95: the next one's is of
        // beats 4.1 to 8)
        run(&mut rt, 3.95);
        s.tracks[0].devices[0].set("time_ms", 50.0);
        rt.sync(&s);
        run(&mut rt, 4.5);
        let v = sounded(&log, 0.0);
        for beat in [2.1, 3.9, 4.2, 5.8, 6.0, 7.0, 7.9] {
            assert!(sounds(&v, 72, beat), "slot {slot:?}: no echo at beat {beat}: {v:?}");
        }
    }
}

/// CC Control in a rack's chain, and in a MIDI effect rack there, says its messages in the order it
/// does on a track (#1680).
#[test]
fn cc_control_in_a_chain_keeps_its_order() {
    let told = |how: &str| {
        let mut s = set();
        let mut cc = s.device("midi_cc").unwrap();
        for (id, v) in [("cc_a", 74.0), ("val_a", 20.0), ("cc_b", 74.0), ("val_b", 100.0), ("modwheel", 5.0), ("bend", 50.0)] {
            cc.set(id, v);
        }
        let synth = s.tracks[0].devices.pop().unwrap();
        let rack = |s: &mut Song, devices: Vec<Device>| {
            let mut r = s.device("rack").unwrap();
            r.chains = vec![Chain { devices, ..Default::default() }];
            r
        };
        s.tracks[0].devices = match how {
            "a track" => vec![cc, synth],
            "a rack" => vec![rack(&mut s, vec![cc, synth])],
            _ => {
                let inner = rack(&mut s, vec![cc]);
                vec![rack(&mut s, vec![inner, synth])]
            }
        };
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, SR);
        let log = clerk(&mut rt.tracks.get_mut(&uid).unwrap().devs);
        rt.play();
        rt.render(256);
        let v: Vec<[u8; 3]> = log.lock().unwrap().iter().filter_map(|(_, t)| if let Told::Msg(m) = t { Some(*m) } else { None }).collect();
        v
    };
    let track = told("a track");
    let a = track.iter().position(|m| m[1..] == [74, 20]).expect("CC A");
    assert!(track[a..].iter().any(|m| m[1..] == [74, 100]), "CC B comes after it: {track:?}");
    assert_eq!(told("a rack"), track);
    assert_eq!(told("a MIDI effect rack in a rack"), track);
}

/// A flood of controller messages asks for no memory on the audio thread; all of them come, in their
/// order among the notes (#1681).
#[test]
fn a_flood_of_controllers_asks_for_no_memory() {
    let mut s = set();
    s.tracks[0].monitor = 0;
    s.fix();
    let uid = s.tracks[0].uid;
    let mut rt = Rt::new_offline(&s, SR);
    let log = clerk(&mut rt.tracks.get_mut(&uid).unwrap().devs);
    // (its first blocks make room for themselves, and so does the log's lock: on a Mac a lock asks
    // for its memory when it is first taken)
    rt.render(1_024);
    assert!(log.lock().unwrap().is_empty());
    let flood: Vec<[u8; 3]> = (0..1_000).map(|k| [0xB0, 1 + (k / 128) as u8, (k % 128) as u8]).collect();
    // (each message with the count of the live notes before it)
    rt.live_midi.extend(flood.iter().map(|m| (uid, *m, false, 0)));
    rt.live.push(LiveEv { track: uid, on: true, pitch: 60, vel: 100, id: 5 });
    rt.live_midi.push((uid, [0xB0, 64, 127], false, 1));
    rt.live.push(LiveEv { track: uid, on: false, pitch: 60, vel: 0, id: 5 });
    rt.live_midi.push((uid, [0xB0, 64, 0], false, 2));
    let (allocs, frees, ()) = crate::alloc_count::count(|| rt.render(1_024));
    assert_eq!((allocs, frees), (0, 0));
    let got: Vec<Told> = log.lock().unwrap().iter().map(|t| t.1).collect();
    let want: Vec<Told> = flood.into_iter().map(Told::Msg).chain([Told::On(60, 5), Told::Msg([0xB0, 64, 127]), Told::Off(60, 5), Told::Msg([0xB0, 64, 0])]).collect();
    assert!(got == want, "{} messages of {}, the last {:?}", got.len(), want.len(), &got[got.len().saturating_sub(5)..]);
    assert!(rt.live.is_empty() && rt.live_midi.is_empty());
}

/// The Tempo Follower hears the input as it came, whatever the sound card's buffer: one that isn't a
/// multiple of 64 frames lost a piece of it each time, and put silence in (#1679).
#[test]
fn the_tempo_follower_hears_all_of_the_input() {
    let input: Vec<[f32; 2]> = (0..96_000usize).map(|i| if i % 24_000 < 3_000 { ((i * 7_919 % 1_000) as f32 / 1_000.0 - 0.5) * (1.0 - (i % 24_000) as f32 / 3_000.0) } else { 0.0 }).map(|v| [v, v]).collect();
    for buffer in [64, 100, 441, 480, 1_024] {
        let mut rt = Rt::new(&set(), SR);
        rt.input_fifo = Some(Arc::new(InputRing::from_frames(&input)));
        rt.set_follow(true);
        let mut at = 0;
        while at + buffer <= input.len() {
            rt.render(buffer);
            at += buffer;
        }
        // (it is fed the block before)
        let fed = at - if buffer % CHUNK == 0 { CHUNK } else { buffer % CHUNK };
        let mut want = crate::follow::TempoFollower::new(SR);
        let mono: Vec<f32> = input[..fed].iter().map(|f| (f[0] + f[1]) * 0.5).collect();
        want.feed(&mono, 120.0);
        assert!(want.heard().iter().any(|v| *v > 1.0));
        assert!(rt.follower.as_ref().unwrap().heard() == want.heard(), "a buffer of {buffer}");
    }
}

/// Where an unwarped clip of 64 beats (32 s) with `lane` on its Transposition is in its audio, in
/// seconds, block by block: played from beat `from`. At each block of `turn` its Transpose knob is set.
fn places(lane: &[(f64, f32)], slot: bool, from: f64, beats: f64, turn: &[(usize, f32)]) -> Vec<f64> {
    // (the sound says where it is)
    let data = Arc::new(AudioData::new(SR, vec![(0..48_000 * 50).map(|i| i as f32 / (48_000.0 * 50.0)).collect()]));
    let mut s = Song::empty();
    s.tempo = 120.0;
    let t = s.add_track(TrackKind::Audio, 0);
    let mut c = Clip::midi("a", [0, 0, 0], 64.0);
    c.audio = Some(AudioRef { path: "a.wav".into(), data: Some(data) });
    if !lane.is_empty() {
        c.envelopes = vec![AutoLane { target: AutoTarget::Transpose, points: lane.iter().map(|&(beat, st)| AutoPoint { beat, value: (st + 48.0) / 96.0, curve: 0.0 }).collect(), unlinked: 0.0 }];
    }
    if slot {
        c.start_marker = from;
        s.tracks[t].slots[0] = Some(c);
    } else {
        s.tracks[t].arrangement = vec![ArrClip::new(0.0, 64.0, c)];
    }
    s.fix();
    let mut rt = Rt::new_offline(&s, SR);
    if slot {
        rt.launch(s.tracks[t].uid, 0);
    } else {
        rt.locate(from);
        rt.play();
    }
    let mut v = vec![];
    for block in 0..(beats * BEAT) as usize / 64 {
        if let Some((_, st)) = turn.iter().find(|x| x.0 == block) {
            let tr = &mut s.tracks[t];
            tr.slots[0].as_mut().into_iter().chain(tr.arrangement.iter_mut().map(|a| &mut a.clip)).for_each(|c| c.transpose = *st);
            rt.sync(&s);
        }
        rt.render(64);
        v.push(rt.out[63 * 2] as f64 * 50.0);
    }
    v
}

/// An unwarped clip whose pitch moves - a Transposition envelope, its Transpose knob - glides like tape:
/// it reads on from where it is, at the speed of the pitch. It raced ahead, or ran backwards, by all the
/// time it had played so far (#1581). Begun in the middle it is where it would be by then.
#[test]
fn a_gliding_pitch_reads_on_from_where_it_is() {
    let block = 64.0 / SR as f64;
    // (the place in the sound is read back from its level, so to about a thousandth of the speed over
    // 20 blocks)
    let speeds = |v: &[f64]| -> (f64, f64) {
        let s: Vec<f64> = v[40..].windows(21).map(|w| (w[20] - w[0]) / (20.0 * block)).collect();
        (s.iter().copied().fold(f64::INFINITY, f64::min), s.iter().copied().fold(0.0, f64::max))
    };
    let of = |st: f64| 2f64.powf(st / 12.0);
    for slot in [false, true] {
        let still = places(&[], slot, 0.0, 24.0, &[]);
        let (lo, hi) = speeds(&still);
        let scale = hi;
        assert!((lo / hi - 1.0).abs() < 0.01, "steady without an envelope: {lo} to {hi}");
        for to in [1.0f32, -1.0, 12.0, -12.0] {
            let lane = [(0.0, 0.0), (20.0, 0.0), (21.0, to)];
            let v = places(&lane, slot, 0.0, 24.0, &[]);
            let (lo, hi) = speeds(&v);
            let (a, b) = (of(to.min(0.0) as f64), of(to.max(0.0) as f64));
            assert!((lo / scale - a).abs() < 0.02 && (hi / scale - b).abs() < 0.02, "to {to}, slot {slot}: {} to {} times as fast, not {a} to {b}", lo / scale, hi / scale);
            // begun on the way: where the one played from the start is by then
            let from = 20.5;
            let mid = places(&lane, slot, from, 3.0, &[]);
            let skip = (from * BEAT) as usize / 64;
            for k in [100, 400, 1_000] {
                let (x, y) = (mid[k] / scale, v[skip + k] / scale);
                assert!((x - y).abs() < 0.01, "to {to}, slot {slot}: begun in the middle it is at {x} s, not {y} s");
            }
            // the knob, turned after 10 s: on from there
            let v = places(&[], slot, 0.0, 24.0, &[(7_500, to)]);
            let (lo, hi) = speeds(&v);
            assert!((lo / scale - a).abs() < 0.02 && (hi / scale - b).abs() < 0.02, "the knob to {to}, slot {slot}: {} to {}", lo / scale, hi / scale);
        }
        // a steady pitch is where it always was
        let v = places(&[(0.0, 12.0)], slot, 8.0, 4.0, &[]);
        assert!((v[1_000] / scale - (4.0 + 1_001.0 * block) * 2.0).abs() < 0.01, "{}", v[1_000] / scale);
    }
}

/// An unwarped clip with a Transposition envelope is where it would have been had it played from its
/// start, wherever it begins to play: also where the tempo changes meanwhile, by a step or a slope, with
/// a bent envelope or one of its own length, and in a later pass of the clip's loop (#1739).
#[test]
fn a_pitch_envelope_keeps_its_place_as_the_tempo_changes() {
    let data = Arc::new(AudioData::new(SR, vec![(0..48_000 * 50).map(|i| i as f32 / (48_000.0 * 50.0)).collect()]));
    let p = |beat: f64, st: f32, curve: f32| AutoPoint { beat, value: (st + 48.0) / 96.0, curve };
    let step = vec![(0.0, 240.0, 0.0), (10.0, 240.0, 0.0), (10.0, 60.0, 0.0)];
    let slope = vec![(0.0, 200.0, 0.0), (16.0, 80.0, 0.0)];
    let up = vec![p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), p(10.0, 12.0, 0.0), p(64.0, 12.0, 0.0)];
    let bent = vec![p(0.0, -7.0, 0.6), p(12.0, 9.0, -0.4), p(18.0, 0.0, 0.0)];
    type Case<'a> = (&'a str, Vec<(f64, f64, f32)>, Vec<AutoPoint>, f64, bool);
    let cases: [Case; 6] = [
        ("a step of the tempo", step.clone(), up.clone(), 0.0, false),
        ("a slope of the tempo", slope.clone(), up, 0.0, false),
        ("a bent envelope, one tempo", vec![], bent.clone(), 0.0, false),
        ("a bent envelope on a slope", slope.clone(), bent.clone(), 0.0, false),
        ("an envelope of its own length", step, bent.clone(), 6.0, false),
        ("the clip's loop", slope, bent, 0.0, true),
    ];
    for (what, tempo, lane, unlinked, looped) in cases {
        let mut s = Song::empty();
        s.tempo = 120.0;
        if !tempo.is_empty() {
            s.master.auto = vec![crate::model::tempo_lane(&tempo)];
        }
        let t = s.add_track(TrackKind::Audio, 0);
        let mut c = Clip::midi("a", [0, 0, 0], if looped { 13.0 } else { 64.0 });
        c.audio = Some(AudioRef { path: "a.wav".into(), data: Some(data.clone()) });
        c.envelopes = vec![AutoLane { target: AutoTarget::Transpose, points: lane, unlinked }];
        (c.looping, c.loop_start, c.start_marker) = (looped, if looped { 3.0 } else { 0.0 }, if looped { 1.0 } else { 0.0 });
        s.tracks[t].arrangement = vec![ArrClip::new(0.0, 64.0, c)];
        s.fix();
        // (the place at each beat, by sixteenths)
        let places = |from: f64| {
            let mut rt = Rt::new_offline(&s, SR);
            rt.locate(from);
            rt.play();
            let mut v: HashMap<i64, f64> = HashMap::new();
            while rt.beat < 21.0 {
                rt.render(1);
                if (rt.beat * 16.0).fract() < 0.002 {
                    v.entry((rt.beat * 16.0) as i64).or_insert(rt.out[0] as f64 * 50.0);
                }
                let left = ((rt.beat * 16.0).floor() + 1.0) / 16.0 - rt.beat;
                let skip = (left * 60.0 / 250.0 * SR as f64) as usize;
                if skip > 1 {
                    rt.render(skip.min(480));
                }
            }
            v
        };
        let all = places(0.0);
        for from in [5.3, 10.2, 12.7, 18.5] {
            let mid = places(from);
            let first = (from * 16.0) as i64 + 2;
            assert!(mid.len() > 20, "{what} from {from}: {}", mid.len());
            for k in (first..330).step_by(7) {
                let (Some(a), Some(b)) = (all.get(&k), mid.get(&k)) else { continue };
                assert!((a - b).abs() < 0.012, "{what}: begun at beat {from}, at beat {} it is {b} s into the sound, not {a} s", k as f64 / 16.0);
            }
        }
    }
}

/// Where a long Transposition envelope has brought a clip is added up point by point, each looked at
/// once, and as exactly as a sum of many small steps (#1751).
#[test]
fn a_long_pitch_envelope_is_walked_once() {
    let mut s = Song::empty();
    s.tempo = 120.0;
    let mut c = Clip::midi("a", [0, 0, 0], 64.0);
    let points: Vec<AutoPoint> = (0..1_000).map(|k| AutoPoint { beat: k as f64 * 0.064, value: 0.5 + 0.1 * ((k * 7 % 13) as f32 / 13.0 - 0.5), curve: if k % 5 == 0 { 0.5 } else { 0.0 } }).collect();
    let lane = AutoLane { target: AutoTarget::Transpose, points, unlinked: 0.0 };
    (c.transpose, c.detune, c.envelopes) = (3.0, 20.0, vec![lane.clone()]);
    let along = Along { song: &s, frame: 0, last: Default::default() };
    for local in [0.3, 31.0, 40.0, 63.9, 70.0] {
        TAPE_POINTS.with(|n| n.set(0));
        let (allocs, _, got) = crate::alloc_count::count(|| tape_at(&c, &lane, local, local, None, &along));
        let looked = TAPE_POINTS.with(|n| n.get());
        assert!(allocs == 0 && looked <= 1_000, "{looked} points looked at for beat {local}");
        let n = 200_000;
        let want: f64 = (0..n).map(|k| crate::model::clip_pitch(&c, (k as f64 + 0.5) * local / n as f64, 0.0)).sum::<f64>() * local * 0.5 / n as f64;
        assert!((got / want - 1.0).abs() < 2e-5, "to beat {local}: {got} s, not {want} s");
    }
    // (more wraps of its own length than are followed: on at the mean speed)
    let own = AutoLane { unlinked: 0.0625, points: (0..8).map(|k| AutoPoint { beat: k as f64 * 0.01, value: 0.5 + 0.01 * k as f32, curve: 0.0 }).collect(), ..lane };
    let (got, want) = (tape_at(&c, &own, 4_000.0, 4_000.0, None, &along), 2_000.0);
    assert!(got / want > 1.1 && got / want < 1.5, "{}", got / want);
}

/// A note held over a cut sounds on after it on each pass of a loop, also where the wrap is to a slower
/// tempo: the first pass's notes ended a hair past the loop's end, which at the new tempo was frames, and
/// the next piece's was taken for one still sounding and left out (#1876).
#[test]
fn a_note_across_a_cut_sounds_on_where_the_loop_slows_down() {
    std::thread::scope(|scope| {
        for part in 0..4usize {
            scope.spawn(move || {
                for k in 0..40usize {
                    let cut = 0.25 + ((part * 40 + k) as f64 * 0.618_034).fract() * 3.4;
                    // (the loop from the note's start, or from inside it: brought in by Chase there)
                    let start = if part % 2 == 1 { cut * 0.5 } else { 0.0 };
                    let (from, to) = [(60.0, 180.0), (180.0, 60.0), (90.0, 300.0), (120.0, 120.0)][k % 4];
                    let mut s = set();
                    let (l, r) = ArrClip::new(0.0, 8.0, clip(&[(60, 0.0, 8.0)], 8.0)).split(cut);
                    s.tracks[0].arrangement = vec![l, r];
                    let p = |beat: f64, bpm: f64| AutoPoint { beat, value: crate::model::tempo_to_norm(bpm), curve: 0.0 };
                    s.master.auto = vec![AutoLane { target: AutoTarget::Tempo, points: vec![p(start, from), p(4.0, to)], unlinked: 0.0 }];
                    (s.loop_on, s.loop_start, s.loop_len) = (true, start, 4.0 - start);
                    let mut rt = Rt::new_offline(&s, SR);
                    let log = clerk(&mut rt.tracks.get_mut(&s.tracks[0].uid).unwrap().devs);
                    rt.play();
                    let (mut pass, mut last) = (0, 0.0);
                    while pass < 3 {
                        rt.render(64);
                        pass += usize::from(rt.beat < last);
                        last = rt.beat;
                        // (away from the cut and the wrap by more than a block's worth)
                        if [0.0, start, cut, 4.0].iter().any(|b| (b - last).abs() < 0.03) {
                            continue;
                        }
                        let on = sounded(&log, 0.0).iter().filter(|n| n.2.is_infinite()).count();
                        assert_eq!(on, 1, "{from} to {to} BPM, cut at {cut}, looped from {start}, pass {pass}, beat {last}");
                    }
                }
            });
        }
    });
}

/// A lane's value is found by halving, and is the one found going through it from its start - on a point,
/// on a step of two, at its ends. A clip begun far into long tempo and Transposition lanes looks at a
/// fraction of the points it did (#1877).
#[test]
fn a_long_tempo_lane_isnt_gone_through_for_each_piece() {
    let searched = |l: &AutoLane, beat: f64| {
        let (first, last) = (l.points[0], l.points[l.points.len() - 1]);
        if beat <= first.beat {
            return first.value;
        }
        if beat >= last.beat {
            return last.value;
        }
        let w = l.points.windows(2).find(|w| beat >= w[0].beat && beat <= w[1].beat).unwrap();
        w[0].value + (w[1].value - w[0].value) * crate::model::curved((beat - w[0].beat) / (w[1].beat - w[0].beat).max(1e-9), w[0].curve) as f32
    };
    let lane = |target, n: usize, by: f64| AutoLane {
        target,
        // (every seventh stands on the one before it: a step)
        points: (0..n).map(|k| AutoPoint { beat: (k - usize::from(k % 7 == 6)) as f64 * by, value: 0.3 + 0.1 * (k * 7 % 13) as f32 / 13.0, curve: if k % 5 == 0 { 0.5 } else { 0.0 } }).collect(),
        unlinked: 0.0,
    };
    for n in [1, 2, 3, 20, 1_000] {
        let l = lane(AutoTarget::Volume, n, 0.5);
        for q in -4..(n as i32 * 8 + 8) {
            let beat = q as f64 / 16.0;
            assert_eq!(l.value_at(beat), searched(&l, beat), "{n} points, beat {beat}");
        }
    }
    let mut s = Song::empty();
    s.master.auto = vec![lane(AutoTarget::Tempo, 1_000, 0.4)];
    let mut c = Clip::midi("a", [0, 0, 0], 400.0);
    let bend = lane(AutoTarget::Transpose, 1_000, 0.4);
    c.envelopes = vec![bend.clone()];
    let along = Along { song: &s, frame: 0, last: Default::default() };
    crate::model::LANE_POINTS.with(|n| n.set(0));
    crate::model::TEMPO_LOOKUPS.with(|n| n.set(0));
    let got = tape_at(&c, &bend, 399.0, 399.0, Some(399.0), &along);
    let (looked, asked) = (crate::model::LANE_POINTS.with(|n| n.get()), crate::model::TEMPO_LOOKUPS.with(|n| n.get()));
    assert!(got > 0.0 && asked > 1_000 && looked < asked * 12, "{looked} points for {asked} places on the lane");
}
