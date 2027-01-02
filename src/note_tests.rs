//! Tests of notes in the engine (src/engine.rs): each one that starts ends, when it should - on
//! this track's instrument, on another track's and on gear outside.

use super::*;
use crate::dsp_common::test_util::louder;
use crate::model::{ArrClip, Chain};

const SR: f32 = 48_000.0;
/// The block the tests render in, and how many make a second.
const N: usize = 240;
const SECOND: usize = 200;

/// What an instrument was told: a note on or off, by pitch.
type Heard = Arc<std::sync::Mutex<Vec<(bool, u8)>>>;

/// A silent instrument that writes down its notes and its controllers.
struct Ear(Heard, Arc<std::sync::Mutex<Vec<[u8; 3]>>>);
impl Plugin for Ear {
    stub_basics!(&crate::inst::DUO_INFO);
    fn reset(&mut self) {}
    fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
    fn note_on(&mut self, _: usize, note: u8, _: u8) {
        self.0.lock().unwrap().push((true, note));
    }
    fn note_off(&mut self, _: usize, note: u8) {
        self.0.lock().unwrap().push((false, note));
    }
    fn midi(&mut self, _: usize, m: [u8; 3]) {
        self.1.lock().unwrap().push(m);
    }
}

fn clip(notes: &[(u8, f64, f64)], len: f64) -> Clip {
    super::cycle14_tests::clip("c", notes, len)
}

/// A Set at 120 BPM (half a second a beat) with `n` MIDI tracks, a synth on each, named "1 T"...
fn set(n: usize) -> Song {
    let mut s = super::cycle14_tests::set(n);
    for (k, t) in s.tracks.iter_mut().enumerate() {
        t.name = format!("{} T", k + 1);
    }
    s.fix();
    s
}

/// An ear in the place of track `t`'s instrument (its last device).
fn listen(rt: &mut Rt, s: &Song, t: usize) -> Heard {
    let heard = Heard::default();
    let devs = &mut rt.tracks.get_mut(&s.tracks[t].uid).unwrap().devs;
    devs.last_mut().unwrap().plugin = Box::new(Ear(heard.clone(), Default::default()));
    heard
}

fn told(h: &Heard) -> Vec<(bool, u8)> {
    std::mem::take(&mut *h.lock().unwrap())
}

fn blocks(rt: &mut Rt, k: usize) {
    for _ in 0..k {
        rt.render(N);
    }
}

/// Connects a MIDI port named "Synth A"; what is sent to it.
fn port(rt: &mut Rt) -> std::sync::mpsc::Receiver<crate::midi_out::OutMsg> {
    let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
    rt.midi_out = Some(tx);
    rt.out_ports = vec!["Synth A".into()];
    rx
}

/// What a MIDI port was sent, written down for `k` blocks: each note still on (its pitch and start)
/// and each that ended (its pitch and length), in blocks.
#[derive(Default)]
struct Out {
    now: usize,
    on: Vec<(u8, usize)>,
    done: Vec<(u8, usize)>,
}

impl Out {
    fn run(&mut self, rt: &mut Rt, rx: &std::sync::mpsc::Receiver<crate::midi_out::OutMsg>, k: usize) {
        for _ in 0..k {
            rt.render(N);
            for (_, m) in rx.try_iter() {
                if m[0] & 0xF0 == 0x90 && m[2] > 0 {
                    self.on.push((m[1], self.now));
                } else if matches!(m[0] & 0xF0, 0x80 | 0x90)
                    && let Some(i) = self.on.iter().position(|o| o.0 == m[1]) {
                        let (p, at) = self.on.remove(i);
                        self.done.push((p, self.now - at));
                    }
            }
            self.now += 1;
        }
    }
}

/// A note sent to outside gear lasts as long as it should, whoever plays it: another track, or a
/// MIDI effect going on after the key came up - Latch, Note Length, Echo (#1212).
#[test]
fn notes_to_outside_gear_last_as_long_as_they_should() {
    // a track's 2-beat note, passed on to a track with an External Instrument
    let mut s = set(2);
    s.tracks[0].arrangement = vec![ArrClip::new(0.0, 8.0, clip(&[(60, 0.0, 2.0)], 8.0))];
    s.tracks[1].devices = vec![s.device("ext_inst").unwrap()];
    s.tracks[1].input = "1-T".into();
    s.tracks[1].monitor = 0;
    s.fix();
    let mut rt = Rt::new(&s, SR);
    let rx = port(&mut rt);
    let mut out = Out::default();
    rt.play();
    out.run(&mut rt, &rx, SECOND * 2);
    assert!(out.on.is_empty() && out.done.len() == 1, "{:?} still on, {:?}", out.on, out.done);
    assert!(out.done[0].0 == 60 && out.done[0].1.abs_diff(SECOND) <= 1, "a second long: {:?}", out.done);

    // a key tapped (50 ms) through each MIDI effect, to the External Instrument, and to a port with
    // the transport stopped
    for (kind, how_many) in [("midi_latch", 1), ("midi_length", 1), ("midi_echo", 4)] {
        for to_port in [false, true] {
            let mut s = set(1);
            let mut fx = s.device(kind).unwrap();
            fx.set("length", 300.0);
            s.tracks[0].devices = vec![fx];
            if to_port {
                s.tracks[0].output = "Synth A".into();
            } else {
                let d = s.device("ext_inst").unwrap();
                s.tracks[0].devices.push(d);
            }
            s.tracks[0].monitor = 0;
            s.fix();
            let track = s.tracks[0].uid;
            let mut rt = Rt::new(&s, SR);
            let rx = port(&mut rt);
            let mut out = Out::default();
            let key = |rt: &mut Rt, on, pitch| rt.live.push(LiveEv { track, on, pitch, vel: 100, id: pitch as u32 });
            let what = format!("{kind}, MIDI To: {to_port}");
            key(&mut rt, true, 60);
            out.run(&mut rt, &rx, 10);
            key(&mut rt, false, 60);
            out.run(&mut rt, &rx, SECOND * 2);
            let want = match kind {
                "midi_latch" => {
                    assert_eq!(out.on, [(60, 0)], "{what}: held until the next chord");
                    key(&mut rt, true, 62);
                    out.run(&mut rt, &rx, 2);
                    SECOND * 2 + 10
                }
                "midi_length" => 60,
                _ => 10,
            };
            assert_eq!(out.done.len(), how_many, "{what}: {:?}", out.done);
            assert!(out.done.iter().all(|d| d.1.abs_diff(want) <= 1), "{what}, {want} blocks long: {:?}", out.done);
        }
    }

    // MIDI To taken off the port while a latched note sounds there: nothing plays it any more
    let mut s = set(1);
    s.tracks[0].devices = vec![s.device("midi_latch").unwrap()];
    s.tracks[0].output = "Synth A".into();
    s.tracks[0].monitor = 0;
    s.fix();
    let mut rt = Rt::new(&s, SR);
    let rx = port(&mut rt);
    let mut out = Out::default();
    rt.live.push(LiveEv { track: s.tracks[0].uid, on: true, pitch: 60, vel: 100, id: 1 });
    out.run(&mut rt, &rx, 10);
    assert_eq!(out.on.len(), 1);
    s.tracks[0].output = String::new();
    rt.sync(&s);
    out.run(&mut rt, &rx, 2);
    assert!(out.on.is_empty(), "let go on the port it was sent to");
}

/// Back to Arrangement while playing, for every track or one: a track playing the arrangement
/// plays its long note on; one playing a session clip goes over to the long note of the
/// arrangement it comes back into (#1214).
#[test]
fn back_to_arrangement_leaves_and_starts_the_long_notes() {
    for one in [false, true] {
        let mut s = set(2);
        for (t, pitch) in [(0, 48), (1, 50)] {
            s.tracks[t].arrangement = vec![ArrClip::new(0.0, 32.0, clip(&[(pitch, 0.0, 32.0)], 32.0))];
        }
        s.tracks[0].slots[0] = Some(clip(&[(72, 0.0, 16.0)], 16.0));
        s.fix();
        let mut rt = Rt::new(&s, SR);
        let (a, b) = (listen(&mut rt, &s, 0), listen(&mut rt, &s, 1));
        rt.play();
        rt.launch(s.tracks[0].uid, 0);
        blocks(&mut rt, SECOND * 6);
        assert_eq!(told(&b), [(true, 50)]);
        assert_eq!(told(&a).last(), Some(&(true, 72)), "the session clip plays on the other");
        if one {
            rt.back_to_arrangement_track(s.tracks[1].uid);
            rt.back_to_arrangement_track(s.tracks[0].uid);
        } else {
            rt.back_to_arrangement();
        }
        blocks(&mut rt, SECOND);
        assert_eq!(told(&b), [], "the pad plays on (one track: {one})");
        assert!(told(&a).contains(&(true, 48)), "its long note is heard at once (one track: {one})");
        assert_eq!(rt.tracks[&s.tracks[1].uid].held.len(), 1);
        rt.back_to_arrangement();
        blocks(&mut rt, SECOND);
        assert_eq!((told(&a), told(&b)), (vec![], vec![]), "nothing to hand back: nothing is cut");
    }
}

/// The playhead moved inside one long note: it sounds on from there, to its own end (#1215); a
/// session clip playing on another track keeps its notes.
#[test]
fn moving_inside_a_long_note_keeps_it_sounding() {
    let mut s = set(2);
    s.tracks[0].arrangement = vec![ArrClip::new(0.0, 16.0, clip(&[(48, 0.0, 16.0)], 16.0))];
    s.tracks[1].slots[0] = Some(clip(&[(72, 0.0, 16.0)], 16.0));
    s.quant = 0.0;
    s.fix();
    let mut rt = Rt::new(&s, SR);
    let (a, b) = (listen(&mut rt, &s, 0), listen(&mut rt, &s, 1));
    rt.play();
    rt.launch(s.tracks[1].uid, 0);
    blocks(&mut rt, SECOND * 2);
    assert_eq!((told(&a), told(&b)), (vec![(true, 48)], vec![(true, 72)]));
    rt.locate(10.0);
    blocks(&mut rt, SECOND / 2);
    assert_eq!(told(&a), [(false, 48), (true, 48)], "it starts again where the playhead is");
    assert_eq!(told(&b), [], "the session clip plays on");
    blocks(&mut rt, SECOND * 5 / 2 - 4);
    assert_eq!(told(&a), [], "until beat 16");
    blocks(&mut rt, 8);
    assert_eq!(told(&a), [(false, 48)]);
}

/// A note passed on by another track ends when the track playing it stops hearing it - Monitor
/// Off, disarmed, its MIDI From or the other's MIDI To changed, the other track deleted - and when
/// the other track's clip is cut off (#1219).
#[test]
fn a_note_from_another_track_never_hangs() {
    type Change = (&'static str, fn(&mut Song), fn(&mut Rt));
    let ways: [Change; 7] = [
        ("Monitor Off", |s| s.tracks[1].monitor = 2, |_| {}),
        ("disarmed", |s| s.tracks[1].arm = false, |_| {}),
        ("MIDI From changed", |s| s.tracks[1].input = "3-T".into(), |_| {}),
        ("the track deleted", |s| drop(s.tracks.remove(0)), |_| {}),
        ("its clip deleted", |s| s.tracks[0].slots[0] = None, |_| {}),
        ("back to an empty arrangement", |_| {}, |rt| rt.back_to_arrangement()),
        ("Stop, then Play", |_| {}, |rt| {
            rt.stop();
            rt.back_to_arrangement();
            rt.play();
        }),
    ];
    for by_to in [false, true] {
        for (what, edit, act) in ways {
            let mut s = set(3);
            s.tracks[0].slots[0] = Some(clip(&[(60, 0.0, 64.0)], 64.0));
            s.quant = 0.0;
            if by_to {
                // (a track with no instrument passes its notes on)
                s.tracks[0].devices.clear();
                s.tracks[0].output = "2-T".into();
            } else {
                s.tracks[1].input = "1-T".into();
            }
            s.tracks[1].monitor = 1;
            s.tracks[1].arm = true;
            s.fix();
            let mut rt = Rt::new(&s, SR);
            let uid = s.tracks[1].uid;
            let b = listen(&mut rt, &s, 1);
            rt.play();
            rt.launch(s.tracks[0].uid, 0);
            blocks(&mut rt, SECOND);
            assert_eq!(told(&b), [(true, 60)], "{what}: it plays");
            // (for the way that stops the transport, the instrument lets go of everything itself)
            let what = format!("{what} (MIDI To: {by_to})");
            if by_to && what.starts_with("MIDI From") {
                s.tracks[0].output = String::new();
            } else {
                edit(&mut s);
            }
            s.fix();
            rt.sync(&s);
            act(&mut rt);
            blocks(&mut rt, 4);
            if what.starts_with("Stop") {
                assert_eq!(told(&b), [], "{what}");
            } else {
                assert_eq!(told(&b), [(false, 60)], "{what}: it ends");
            }
            assert!(rt.tracks[&uid].routed.is_empty(), "{what}");
        }
    }
}

/// A sine to put on a drum pad.
fn hit() -> Option<crate::model::AudioRef> {
    let ch: Vec<f32> = (0..24_000).map(|i| (i as f32 * 200.0 / SR * std::f32::consts::TAU).sin() * 0.4).collect();
    Some(crate::model::AudioRef { path: "hit.wav".into(), data: Some(Arc::new(crate::model::AudioData::new(SR, vec![ch.clone(), ch]))) })
}

/// A drum kit grouped into a rack sounds as it did on the track: its pads' own effects, their
/// sends and the kit's returns too (#1221).
#[test]
fn a_kit_in_a_rack_keeps_its_pads_effects() {
    let play = |racked: bool, own: bool| -> Vec<f32> {
        let mut s = set(1);
        let mut kit = s.device("drum_kit").unwrap();
        kit.pads = vec![None; crate::fx::KIT_PADS];
        kit.pads[36] = hit();
        kit.pads[38] = hit();
        kit.pad_mix = vec![crate::model::PadMix::default(); crate::fx::KIT_PADS];
        if own {
            let mut quiet = s.device("stereo_utility").unwrap();
            quiet.set("gain", -12.0);
            kit.chains = vec![Chain { name: "fx".into(), key_lo: 36, key_hi: 36, devices: vec![quiet], ..Default::default() }];
            let mut loud = s.device("stereo_utility").unwrap();
            loud.set("gain", 6.0);
            kit.pad_mix[38].sends = [1.0, 0.0];
            kit.kit_returns = vec![Chain { name: "A".into(), devices: vec![loud], ..Default::default() }, Chain { name: "B".into(), ..Default::default() }];
        }
        s.tracks[0].devices = if racked {
            let mut rack = s.device("rack").unwrap();
            rack.chains = vec![Chain { name: "kit".into(), devices: vec![kit], ..Default::default() }];
            vec![rack]
        } else {
            vec![kit]
        };
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, clip(&[(36, 0.0, 0.5), (38, 1.0, 0.5)], 4.0))];
        s.fix();
        let mut rt = Rt::new_offline(&s, SR);
        rt.play();
        // each hit's loudest moment
        [0; 2].map(|_| (0..SECOND / 2).fold(0.0f32, |m, _| {
            rt.render(N);
            rt.out.iter().fold(m, louder)
        }))
        .to_vec()
    };
    let (plain, fx, racked) = (play(false, false), play(false, true), play(true, true));
    assert!(fx[0] < plain[0] * 0.5 && fx[1] > plain[1] * 1.5, "the effects are heard on the track: {plain:?} -> {fx:?}");
    for k in 0..2 {
        assert!((racked[k] - fx[k]).abs() < fx[k] * 0.01, "and in the rack: {fx:?}, {racked:?}");
    }
}

/// What a delay holds as it stops running - switched off, its chain muted or left out by another's
/// Solo, its rack switched off - is gone when it runs again (#1225).
#[test]
fn a_delay_that_stopped_comes_back_silent() {
    type Edit = fn(&mut Song, bool);
    let ways: [(&str, Edit); 5] = [
        ("the chain muted", |s, off| s.tracks[0].devices[1].chains[0].mute = off),
        ("another chain soloed", |s, off| s.tracks[0].devices[1].chains[1].solo = off),
        ("switched off in the chain", |s, off| s.tracks[0].devices[1].chains[0].devices[0].on = !off),
        ("the rack switched off", |s, off| s.tracks[0].devices[1].on = !off),
        ("on the track, switched off", |s, off| s.tracks[0].devices[1].on = !off),
    ];
    for (what, edit) in ways {
        let on_track = what.starts_with("on the track");
        let mut s = set(1);
        let mut delay = s.device("tempo_echo").unwrap();
        delay.set("feedback", 90.0);
        delay.set("mix", 100.0);
        let fx = if on_track {
            delay
        } else {
            let mut rack = s.device("rack").unwrap();
            let mut dead = s.device("stereo_utility").unwrap();
            dead.set("gain", -100.0);
            rack.chains = vec![Chain { name: "delay".into(), devices: vec![delay], ..Default::default() }, Chain { name: "dead".into(), devices: vec![dead], mute: false, ..Default::default() }];
            rack
        };
        s.tracks[0].devices.push(fx);
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, clip(&[(60, 0.0, 0.25)], 4.0))];
        s.fix();
        let mut rt = Rt::new_offline(&s, SR);
        rt.play();
        let peak = |rt: &mut Rt, k: usize| (0..k).fold(0.0f32, |m, _| {
            rt.render(N);
            rt.out.iter().fold(m, louder)
        });
        peak(&mut rt, SECOND);
        assert!(peak(&mut rt, SECOND) > 0.001, "{what}: it echoes");
        edit(&mut s, true);
        rt.sync(&s);
        // (longer than the synth's own release)
        peak(&mut rt, SECOND * 3);
        edit(&mut s, false);
        rt.sync(&s);
        let old = peak(&mut rt, SECOND);
        assert!(old < 1e-5, "{what}: nothing old comes back: {old}");
    }
}

/// A CC Control and an MPE Control in a chain of a MIDI effect rack that is muted, or left out by
/// another's Solo, change nothing; the chain back, they work again (#1226).
#[test]
fn a_silent_midi_chain_sends_no_controllers() {
    for solo in [false, true] {
        let mut s = set(1);
        let mut rack = s.device("rack").unwrap();
        let mut cc = s.device("midi_cc").unwrap();
        cc.set("modwheel", 127.0);
        let mut mpe = s.device("midi_mpe").unwrap();
        mpe.set("bend_amt", 0.0);
        rack.chains = vec![Chain { name: "plain".into(), devices: vec![s.device("midi_pitch").unwrap()], ..Default::default() }, Chain { name: "controls".into(), devices: vec![cc, mpe], ..Default::default() }];
        s.tracks[0].devices.insert(0, rack);
        s.tracks[0].monitor = 0;
        let silent = |s: &mut Song, y: bool| {
            let c = &mut s.tracks[0].devices[0].chains;
            if solo { c[0].solo = y } else { c[1].mute = y }
        };
        silent(&mut s, true);
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new(&s, SR);
        let ctl = Arc::new(std::sync::Mutex::new(vec![]));
        rt.tracks.get_mut(&uid).unwrap().devs[1].plugin = Box::new(Ear(Default::default(), ctl.clone()));
        let mut heard = |s: &Song| {
            rt.sync(s);
            rt.live_midi.push((uid, [0xE0, 0x7F, 0x7F], false, 0));
            blocks(&mut rt, 4);
            std::mem::take(&mut *ctl.lock().unwrap())
        };
        assert_eq!(heard(&s), [[0xE0, 0x7F, 0x7F]], "only the keyboard's bend, as it is (solo: {solo})");
        // the knob moved while the chain is silent
        s.tracks[0].devices[0].chains[1].devices[0].set("modwheel", 90.0);
        assert_eq!(heard(&s), [[0xE0, 0x7F, 0x7F]], "solo: {solo}");
        silent(&mut s, false);
        let now = heard(&s);
        assert!(now.contains(&[0xB0, 1, 90]) && !now.contains(&[0xE0, 0x7F, 0x7F]), "both work again (solo: {solo}): {now:?}");
        // silent again and back: it says where it stands again
        silent(&mut s, true);
        assert!(!heard(&s).contains(&[0xB0, 1, 90]));
        silent(&mut s, false);
        assert!(heard(&s).contains(&[0xB0, 1, 90]), "solo: {solo}");
    }
}

/// A key held while its MIDI effect rack's chain is edited comes up all the same: its key zone
/// moved off the note, the chain moved in the rack, or one put before it - each edit handed to
/// the engine as the app does (#1421).
#[test]
fn an_edited_rack_chain_still_lets_its_notes_end() {
    type Edit = fn(&mut Vec<Chain>);
    let edits: [(&str, Edit); 3] = [
        ("the zone", |c| c[0].key_lo = 60),
        ("the zone, one put before it", |c| {
            c[0].key_lo = 60;
            c.insert(0, Chain { key_lo: 100, ..c[1].clone() });
            c[0].devices[0].uid = 9_001;
        }),
        ("the zone, moved down", |c| {
            c[0].key_lo = 60;
            c.swap(0, 1);
        }),
    ];
    for (what, edit) in edits {
        let mut s = set(1);
        let mut rack = s.device("rack").unwrap();
        let chain = |s: &mut Song, lo: u8, hi: u8| Chain { devices: vec![s.device("midi_pitch").unwrap()], key_lo: lo, key_hi: hi, ..Default::default() };
        rack.chains = vec![chain(&mut s, 48, 72), chain(&mut s, 100, 110)];
        // (the other chain's Pitch an octave up: a note-off let through there is told apart)
        rack.chains[1].devices[0].params[0] = 12.0;
        s.tracks[0].devices.insert(0, rack);
        s.fix();
        let mut rt = Rt::new(&s, SR);
        let uid = s.tracks[0].uid;
        let ear = listen(&mut rt, &s, 0);
        // (without an id: by its id a note ends whichever chain its note-off came through)
        let key = |rt: &mut Rt, on| rt.live.push(LiveEv { track: uid, on, pitch: 50, vel: 100, id: 0 });
        key(&mut rt, true);
        blocks(&mut rt, 4);
        assert_eq!(told(&ear), [(true, 50)], "{what}");
        edit(&mut s.tracks[0].devices[0].chains);
        rt.sync(&s);
        key(&mut rt, false);
        blocks(&mut rt, 4);
        assert_eq!(told(&ear), [(false, 50)], "{what}: the key came up");
    }
}

/// The notes still sounding after everything `ear` was told so far.
fn down(ear: &Heard) -> Vec<u8> {
    let mut v: Vec<u8> = vec![];
    for &(on, note) in ear.lock().unwrap().iter() {
        if on {
            v.push(note);
        } else if let Some(k) = v.iter().position(|p| *p == note) {
            v.remove(k);
        }
    }
    v.sort_unstable();
    v
}

fn press(rt: &mut Rt, uid: u64, on: bool, pitch: u8) {
    rt.live.push(LiveEv { track: uid, on, pitch, vel: 100, id: pitch as u32 });
}

/// A MIDI effect that goes while it holds notes ends them: deleted, put on another track, into a
/// rack or behind another effect, its rack or its chain deleted; and a key still down ends as it
/// comes up (#1501). Each edit is handed to the engine as the app does.
#[test]
fn a_midi_effect_that_goes_lets_its_notes_go() {
    type Edit = fn(&mut Song);
    let ways: [(&str, Edit); 5] = [
        ("deleted", |s| drop(s.tracks[0].devices.remove(0))),
        ("put on another track", |s| {
            let d = s.tracks[0].devices.remove(0);
            s.tracks[1].devices.insert(0, d);
        }),
        ("put into a rack", |s| {
            let mut rack = s.device("rack").unwrap();
            rack.chains = vec![Chain { devices: vec![s.tracks[0].devices.remove(0)], ..Default::default() }];
            s.tracks[0].devices.insert(0, rack);
        }),
        ("put behind the Pitch", |s| s.tracks[0].devices.swap(0, 1)),
        ("switched off", |s| s.tracks[0].devices[0].on = false),
    ];
    let effects: [(&str, &[(&str, f32)]); 6] = [
        ("midi_latch", &[]),
        ("midi_chord", &[("type", 3.0)]),
        ("midi_echo", &[("sync", 0.0), ("time_ms", 40.0), ("feedback", 90.0), ("repeats", 3.0), ("pitch", 1.0)]),
        ("midi_arp", &[("rate", 8.0), ("gate", 100.0)]),
        ("midi_repeat", &[("rate", 8.0), ("gate", 100.0)]),
        ("midi_length", &[("sync", 0.0), ("length", 2_000.0)]),
    ];
    for (kind, params) in effects {
        for racked in [false, true] {
            for (what, edit) in ways {
                let mut s = set(2);
                let mut fx = s.device(kind).unwrap();
                for (k, v) in params {
                    fx.set(k, *v);
                }
                // (an octave up behind it: its notes end where they sound)
                let mut pitch = s.device("midi_pitch").unwrap();
                pitch.set("semi", 12.0);
                if racked {
                    let mut rack = s.device("rack").unwrap();
                    rack.chains = vec![Chain { devices: vec![fx], ..Default::default() }];
                    fx = rack;
                }
                s.tracks[0].devices.insert(0, pitch);
                s.tracks[0].devices.insert(0, fx);
                s.fix();
                let mut rt = Rt::new(&s, SR);
                let uid = s.tracks[0].uid;
                let ear = listen(&mut rt, &s, 0);
                press(&mut rt, uid, true, 60);
                blocks(&mut rt, SECOND / 4);
                // (Latch and Note Length hold on to a key let go; the others to one held)
                let up = matches!(kind, "midi_latch" | "midi_length");
                if up {
                    press(&mut rt, uid, false, 60);
                    blocks(&mut rt, 4);
                }
                assert!(!down(&ear).is_empty() && down(&ear).iter().all(|p| *p >= 72), "{kind}: it sounds: {:?}", down(&ear));
                edit(&mut s);
                s.fix();
                rt.sync(&s);
                blocks(&mut rt, 4);
                if !up {
                    press(&mut rt, uid, false, 60);
                    blocks(&mut rt, 4);
                }
                assert!(down(&ear).is_empty(), "{kind}, in a rack {racked}, {what}: {:?} hang", down(&ear));
            }
        }
    }
    // a chain of a rack deleted, and the rack's own chain with the synth behind the effect
    for deeper in [false, true] {
        let mut s = set(1);
        let mut rack = s.device("rack").unwrap();
        let (latch, other) = (s.device("midi_latch").unwrap(), s.device("midi_velocity").unwrap());
        rack.chains = if deeper {
            let synth = s.tracks[0].devices.pop().unwrap();
            vec![Chain { devices: vec![latch, synth], ..Default::default() }]
        } else {
            vec![Chain { devices: vec![other], key_lo: 100, ..Default::default() }, Chain { devices: vec![latch], ..Default::default() }]
        };
        s.tracks[0].devices.insert(0, rack);
        s.fix();
        let mut rt = Rt::new(&s, SR);
        let uid = s.tracks[0].uid;
        let ear = Heard::default();
        let devs = &mut rt.tracks.get_mut(&uid).unwrap().devs;
        let synth = if deeper { &mut devs[0].chains[0].devs[1] } else { devs.last_mut().unwrap() };
        synth.plugin = Box::new(Ear(ear.clone(), Default::default()));
        press(&mut rt, uid, true, 60);
        blocks(&mut rt, 4);
        press(&mut rt, uid, false, 60);
        blocks(&mut rt, 4);
        assert_eq!(down(&ear), [60], "latched");
        if deeper {
            s.tracks[0].devices[0].chains[0].devices.remove(0);
        } else {
            s.tracks[0].devices[0].chains.remove(1);
        }
        rt.sync(&s);
        blocks(&mut rt, 4);
        assert!(down(&ear).is_empty(), "with its instrument in the chain {deeper}: {:?}", down(&ear));
    }
}

/// A MIDI effect put in, or switched on, while a key or a clip's note is down lets that note end;
/// so does a rack whose zones leave it out, and a Pitch put in behind an effect that plays notes of
/// its own (#1502).
#[test]
fn a_midi_effect_that_comes_lets_the_notes_down_end() {
    for kind in ["midi_arp", "midi_repeat", "midi_latch", "midi_length", "midi_chance", "midi_bounce", "midi_echo", "midi_strum", "midi_humanize", "midi_random", "rack"] {
        for (clips, switched) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut s = set(1);
            let mut fx = s.device(kind).unwrap();
            fx.set("chance", 0.0);
            if kind == "rack" {
                fx.chains = vec![Chain { devices: vec![s.device("midi_velocity").unwrap()], key_lo: 100, ..Default::default() }];
            }
            fx.on = !switched;
            if switched {
                s.tracks[0].devices.insert(0, fx.clone());
            }
            if clips {
                s.tracks[0].arrangement = vec![ArrClip::new(0.0, 8.0, clip(&[(60, 0.0, 1.0)], 8.0))];
            }
            s.fix();
            let mut rt = Rt::new(&s, SR);
            let uid = s.tracks[0].uid;
            let ear = listen(&mut rt, &s, 0);
            if clips {
                rt.play();
            } else {
                press(&mut rt, uid, true, 60);
            }
            blocks(&mut rt, SECOND / 4);
            assert_eq!(down(&ear), [60], "{kind}: the note is down");
            if switched {
                s.tracks[0].devices[0].on = true;
            } else {
                s.tracks[0].devices.insert(0, fx);
            }
            s.fix();
            rt.sync(&s);
            blocks(&mut rt, 4);
            if !clips {
                press(&mut rt, uid, false, 60);
            }
            blocks(&mut rt, SECOND);
            assert!(down(&ear).is_empty(), "{kind}, the clip's note {clips}, switched on {switched}: {:?} hang", down(&ear));
        }
    }
    for kind in ["midi_arp", "midi_repeat", "midi_bounce"] {
        let mut s = set(1);
        let mut fx = s.device(kind).unwrap();
        fx.set("rate", 8.0);
        fx.set("gate", 100.0);
        s.tracks[0].devices.insert(0, fx);
        s.fix();
        let mut rt = Rt::new(&s, SR);
        let uid = s.tracks[0].uid;
        let ear = listen(&mut rt, &s, 0);
        press(&mut rt, uid, true, 60);
        // (into the first bounce, a beat after the key)
        blocks(&mut rt, SECOND / 2 + 10);
        if kind == "midi_bounce" {
            press(&mut rt, uid, false, 60);
            blocks(&mut rt, 1);
        }
        assert_eq!(down(&ear), [60], "{kind}: its own note");
        let mut pitch = s.device("midi_pitch").unwrap();
        pitch.set("semi", 12.0);
        s.tracks[0].devices.insert(1, pitch);
        s.fix();
        rt.sync(&s);
        press(&mut rt, uid, false, 60);
        blocks(&mut rt, SECOND * 3);
        assert!(down(&ear).is_empty(), "{kind}, a Pitch put in behind it: {:?} hang", down(&ear));
    }
}

/// A rack's chain that never got a note isn't told it ended: a clip's soft note going up leaves the
/// loud key of the same pitch sounding in the other velocity zone; nor does a note Velocity's Gate
/// left out end the one that got through (#1510).
#[test]
fn a_note_off_ends_only_its_own_note() {
    let mut s = set(1);
    let synth = s.tracks[0].devices.pop().unwrap();
    let mut rack = s.device("rack").unwrap();
    let mut chain = |lo, hi| {
        let mut d = synth.clone();
        d.uid = s.device("duo_synth").unwrap().uid;
        Chain { devices: vec![d], vel_lo: lo, vel_hi: hi, ..Default::default() }
    };
    rack.chains = vec![chain(1, 63), chain(64, 127)];
    s.tracks[0].devices = vec![rack];
    let mut soft = clip(&[(60, 0.0, 1.0)], 8.0);
    soft.notes[0].vel = 30;
    s.tracks[0].arrangement = vec![ArrClip::new(0.0, 8.0, soft)];
    s.fix();
    let uid = s.tracks[0].uid;
    // (the clip's note ends a beat in: the key let go after it, and before it - #1576)
    for key_first in [false, true] {
        let mut rt = Rt::new(&s, SR);
        let ears = [Heard::default(), Heard::default()];
        for (c, e) in rt.tracks.get_mut(&uid).unwrap().devs[0].chains.iter_mut().zip(&ears) {
            c.devs[0].plugin = Box::new(Ear(e.clone(), Default::default()));
        }
        press(&mut rt, uid, true, 60);
        rt.play();
        blocks(&mut rt, SECOND / 4);
        assert_eq!((down(&ears[0]), down(&ears[1])), (vec![60], vec![60]), "each chain has its own");
        if key_first {
            press(&mut rt, uid, false, 60);
            blocks(&mut rt, 4);
            assert_eq!((down(&ears[0]), down(&ears[1])), (vec![60], vec![]), "the key's ended, the clip's sounds on");
            blocks(&mut rt, SECOND / 2);
            assert!(down(&ears[0]).is_empty(), "and ends a beat in");
        } else {
            blocks(&mut rt, SECOND / 2);
            assert_eq!((down(&ears[0]), down(&ears[1])), (vec![], vec![60]), "the clip's ended, the key sounds on");
            press(&mut rt, uid, false, 60);
            blocks(&mut rt, 4);
            assert!(down(&ears[1]).is_empty(), "and ends as it comes up");
        }
    }

    let mut s = set(1);
    let mut gate = s.device("midi_velocity").unwrap();
    gate.set("mode", 2.0);
    gate.set("in_lo", 64.0);
    gate.set("in_hi", 127.0);
    s.tracks[0].devices.insert(0, gate);
    s.fix();
    let mut rt = Rt::new(&s, SR);
    let uid = s.tracks[0].uid;
    let ear = listen(&mut rt, &s, 0);
    rt.live.push(LiveEv { track: uid, on: true, pitch: 60, vel: 100, id: 5 });
    rt.live.push(LiveEv { track: uid, on: true, pitch: 60, vel: 20, id: 6 });
    blocks(&mut rt, 2);
    rt.live.push(LiveEv { track: uid, on: false, pitch: 60, vel: 0, id: 6 });
    blocks(&mut rt, 2);
    assert_eq!(down(&ear), [60], "the note the Gate left out ends nothing");
}

/// The sustain pedal down as an instrument stops running is up when it runs again, as the pedal
/// coming up meanwhile never reached it: a key played then ends as it is let go (#1526). Every
/// instrument, switched off and on, on the track and in a rack's chain muted and back.
#[test]
fn a_pedal_down_doesnt_outlast_the_instrument_stopping() {
    let kinds: Vec<&str> = ["subtractive_synth", "sampler"].iter().chain(crate::model::OWN_INSTRUMENT_KINDS).copied().filter(|k| !matches!(*k, "ext_inst" | "drum_kit")).collect();
    assert!(kinds.len() > 10 && kinds.contains(&"multi_sampler") && kinds.contains(&"fm_synth"), "{kinds:?}");
    let tone = Arc::new(crate::model::AudioData::new(SR, vec![(0..48_000 * 12).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()]));
    let mut held_by_the_pedal = 0;
    for kind in kinds {
        for racked in [false, true] {
            let end = |pedal: bool, stop: bool| -> f32 {
                let mut s = set(1);
                let mut d = s.device(kind).unwrap();
                d.set("release", 5.0);
                let audio = crate::model::AudioRef { path: "tone.wav".into(), data: Some(tone.clone()) };
                match kind {
                    "multi_sampler" | "cycle_blend" => d.zones = vec![crate::model::Zone::whole(audio, 60)],
                    _ => d.sample = Some(audio),
                }
                if racked {
                    let mut rack = s.device("rack").unwrap();
                    rack.chains = vec![Chain { devices: vec![d], ..Default::default() }];
                    d = rack;
                }
                s.tracks[0].devices = vec![d];
                s.fix();
                let mut rt = Rt::new_offline(&s, SR);
                let uid = s.tracks[0].uid;
                let pedal_to = |rt: &mut Rt, v| rt.live_midi.push((uid, [0xB0, 64, v], false, 0));
                if pedal {
                    pedal_to(&mut rt, 127);
                }
                blocks(&mut rt, 2);
                if stop {
                    let run = |s: &mut Song, on: bool| if racked { s.tracks[0].devices[0].chains[0].mute = !on } else { s.tracks[0].devices[0].on = on };
                    run(&mut s, false);
                    rt.sync(&s);
                    if !racked {
                        pedal_to(&mut rt, 0);
                    }
                    blocks(&mut rt, 2);
                    run(&mut s, true);
                    rt.sync(&s);
                }
                press(&mut rt, uid, true, 60);
                blocks(&mut rt, SECOND / 8);
                press(&mut rt, uid, false, 60);
                blocks(&mut rt, SECOND);
                rt.tracks.get_mut(&uid).unwrap().peak = [0.0; 2];
                blocks(&mut rt, SECOND / 8);
                rt.tracks[&uid].peak[0]
            };
            let (plain, held, stopped) = (end(false, false), end(true, false), end(true, true));
            held_by_the_pedal += usize::from(held > plain * 2.0 + 1e-3);
            assert!(stopped <= plain * 1.1 + 1e-4, "{kind}, in a rack {racked}: {stopped} sounds on, {plain} without the pedal");
        }
    }
    assert!(held_by_the_pedal > 8, "the pedal holds notes at all: {held_by_the_pedal}");
}

/// A hosted instrument in a rack lets go of a held note when it stops running - the rack or the
/// device switched off, its chain muted or left out by another's Solo - as its note-off won't
/// reach it (#1425).
#[test]
fn a_hosted_instrument_in_a_rack_lets_go_when_it_stops() {
    /// Counts the notes it holds.
    struct Holds(Arc<std::sync::atomic::AtomicI32>);
    impl Plugin for Holds {
        stub_basics!(&crate::inst::DUO_INFO);
        fn reset(&mut self) {}
        fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
        fn note_on(&mut self, _: usize, _: u8, _: u8) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        fn all_notes_off(&mut self) {
            self.0.store(0, std::sync::atomic::Ordering::Relaxed);
        }
    }
    type Edit = fn(&mut crate::model::Device);
    let edits: [(&str, Edit); 5] = [
        ("rack off", |r| r.on = false),
        ("device off", |r| r.chains[0].devices[0].on = false),
        ("chain muted", |r| r.chains[0].mute = true),
        ("another chain's Solo", |r| r.chains[1].solo = true),
        ("still on", |r| r.chains[0].vol_db = -3.0),
    ];
    crate::plugins::stand_in::register();
    for (what, edit) in edits {
        let mut s = set(1);
        let mut rack = s.device("rack").unwrap();
        let mut synth = s.device("duo_synth").unwrap();
        synth.kind = crate::plugins::stand_in::ID.into();
        rack.chains = vec![Chain { devices: vec![synth], ..Default::default() }, Chain::default()];
        s.tracks[0].devices = vec![rack];
        s.fix();
        let mut rt = Rt::new(&s, SR);
        let uid = s.tracks[0].uid;
        let held = Arc::new(std::sync::atomic::AtomicI32::new(0));
        let rack = &mut rt.tracks.get_mut(&uid).unwrap().devs[0];
        rack.instrument = true;
        let d = &mut rack.chains[0].devs[0];
        (d.plugin, d.instrument) = (Box::new(Holds(held.clone())), true);
        rt.live.push(LiveEv { track: uid, on: true, pitch: 50, vel: 100, id: 5 });
        blocks(&mut rt, 4);
        assert_eq!(held.load(std::sync::atomic::Ordering::Relaxed), 1, "{what}: the note is on");
        edit(&mut s.tracks[0].devices[0]);
        rt.sync(&s);
        assert_eq!(held.load(std::sync::atomic::Ordering::Relaxed), i32::from(what == "still on"), "{what}");
    }
}
