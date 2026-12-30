//! Tests of the transport in the engine (src/engine.rs): clips start on the bars, in step with
//! other copies and without a gap; the clock, the click and plug-ins stand where the playhead does.

use super::*;
use crate::app::App;
use crate::model::{ArrClip, Chain, Device};

const SR: f32 = 48_000.0;

/// Something done to a track of the engine, by name.
type RtWay = (&'static str, fn(&mut Rt, u64));

/// A Set at 120 BPM (24,000 frames a beat) with `n` audio tracks, each with a steady tone level
/// (its left at 0.5, its right at -0.25) of 8 beats, looping, in its first two slots.
fn steady(n: usize) -> Song {
    let mut s = Song::empty();
    s.tempo = 120.0;
    s.scenes.resize(3, s.scenes[0].clone());
    let data = Arc::new(AudioData::new(SR, vec![vec![0.5; 24_000 * 8], vec![-0.25; 24_000 * 8]]));
    for k in 0..n {
        let t = s.add_track(TrackKind::Audio, k);
        s.fix();
        for slot in 0..2 {
            let mut c = Clip::midi("steady", [0, 0, 0], 8.0);
            c.audio = Some(AudioRef { path: "steady.wav".into(), data: Some(data.clone()) });
            c.looping = true;
            s.tracks[t].slots[slot] = Some(c);
        }
    }
    s
}

/// The left output over `frames`, in blocks of 64.
fn out(rt: &mut Rt, frames: usize) -> Vec<f32> {
    let mut v = vec![];
    for _ in 0..frames / 64 {
        rt.render(64);
        v.extend(rt.out.chunks(2).map(|f| f[0]));
    }
    v
}

/// The first and the last frame of `v` with sound.
fn heard(v: &[f32]) -> Option<(usize, usize)> {
    Some((v.iter().position(|x| x.abs() > 0.01)?, v.iter().rposition(|x| x.abs() > 0.01)?))
}

fn origin(rt: &Rt, uid: u64) -> Option<f64> {
    rt.tracks[&uid].playing.map(|p| p.origin)
}

/// A clip launched during a count-in starts on the bar: the next one's, with 2 Bars the next
/// second one's, never in the middle of the count (#1216).
#[test]
fn a_launch_in_the_count_in_waits_for_the_bar() {
    // (time signature, bars counted in, launch quantization, launched at, starts at)
    for (num, bars, quant, at, starts) in [(4, 1, 4.0, -2.5, 0.0), (4, 2, 4.0, -6.5, -4.0), (4, 3, 8.0, -11.0, -8.0), (4, 3, 8.0, -7.0, 0.0), (3, 2, 4.0, -5.0, -3.0)] {
        let mut app = App::for_tests();
        app.song = steady(1);
        app.song.sig_num = num;
        app.song.quant = quant;
        app.changed();
        app.finish_edit();
        app.prefs.count_in_bars = bars;
        app.play_with_count_in();
        let uid = app.song.tracks[0].uid;
        let mut rt = app.engine.lock();
        rt.sr = SR;
        while rt.beat < at - 1e-9 {
            rt.render(64);
        }
        rt.launch(uid, 0);
        while rt.beat < 1.0 {
            rt.render(64);
        }
        let o = origin(&rt, uid).expect("it plays");
        assert!((o - starts).abs() < 1e-6, "{num}/4, launched at {at}: starts at {o}, not {starts}");
    }
}

/// What starts the transport while other copies play starts with it on their bar line, not at
/// once: a clip, a scene, a group's row, a clip kept ready from the last stop, a take (#1217).
#[test]
fn a_launch_that_starts_the_transport_keeps_step_with_other_copies() {
    let s = steady(2);
    let (uid, b) = (s.tracks[0].uid, s.tracks[1].uid);
    let ways: [RtWay; 5] = [
        ("a clip", |rt, u| rt.launch(u, 0)),
        ("a scene", |rt, _| rt.launch_scene(0)),
        ("a group's row", |rt, u| rt.launch_row(0, &[u])),
        ("a clip kept ready", |rt, u| {
            rt.tracks.get_mut(&u).unwrap().resume = Some(0);
            rt.play();
        }),
        ("a take", |rt, u| {
            rt.play();
            rt.begin_slot_rec(u, 2, true);
        }),
    ];
    for (what, start) in ways {
        // (the others at beat 1.5 of their 4-beat bar: 2.5 beats to wait; and just past their
        // bar line: a little skipped)
        for (phase, wait) in [(1.5, 2.5), (0.1, -0.1)] {
            let mut rt = Rt::new(&s, SR);
            rt.readout.set_session(Some((phase, 1_000, 2.0, 4.0)));
            rt.readout.test_now.store(1_000, Relaxed);
            start(&mut rt, uid);
            rt.readout.set_session(None);
            assert!((rt.clock + wait).abs() < 1e-6, "{what}: the clock waits {wait}: {}", rt.clock);
            if what == "a take" {
                assert_eq!(rt.slot_rec_from[&uid], 0.0, "{what}");
                continue;
            }
            let v = out(&mut rt, 24_000 * 3 + 64);
            assert!(origin(&rt, uid).unwrap().abs() < 1e-6, "{what}: {:?}", origin(&rt, uid));
            let first = heard(&v).expect("it is heard").0 as f64 / 24_000.0;
            assert!((first - f64::max(wait, 0.0)).abs() < 0.01, "{what}: heard after {first} beats");
            // (its clip as far on as the bar is: an audio clip read from its start on)
            assert_eq!(origin(&rt, b).is_some(), what == "a scene", "{what}");
        }
    }
}

/// Plug-ins are told a time that reaches 0 at the Set's start: in a count-in, and while waiting
/// for other copies, it is before that (#1218).
#[test]
fn plug_ins_are_told_the_time_before_the_start() {
    let s = steady(1);
    for sync in [false, true] {
        let mut rt = Rt::new(&s, SR);
        if sync {
            rt.readout.set_session(Some((1.5, 1_000, 2.0, 4.0)));
            rt.readout.test_now.store(1_000, Relaxed);
        } else {
            rt.beat = -2.5;
        }
        rt.play();
        rt.readout.set_session(None);
        rt.render(64);
        assert_eq!(rt.last_transport.0, -60_000, "2.5 beats before the start (sync: {sync})");
        out(&mut rt, 60_000 + 24_000);
        let (samples, secs) = rt.last_transport;
        let want = ((rt.beat * 24_000.0).round() as i64) - 64;
        assert!((samples - want).abs() <= 1 && (secs - want as f64 / SR as f64).abs() < 1e-4, "a beat on: {samples} ({secs} s), the song is at {want} (sync: {sync})");
    }
}

/// A clip replaced, stopped or started over the arrangement in the middle of a block plays on up
/// to that very frame: silence up to 63 samples long clicked there (#1220).
#[test]
fn a_change_in_the_middle_of_a_block_leaves_no_gap() {
    use crate::model::FollowAction;
    // (a bar is 95,999.5... frames at this tempo: the bar line falls 31 or 32 frames into a block)
    let tempo = 60.0 * 48_000.0 * 4.0 / 96_032.0;
    let bar = 96_032usize;
    let ways: [RtWay; 4] = [
        ("another clip launched", |rt, u| rt.launch(u, 1)),
        ("a quantized stop", |rt, u| rt.stop_track(u)),
        ("a follow action", |_, _| {}),
        ("a clip over the arrangement", |rt, u| rt.launch(u, 1)),
    ];
    for (what, change) in ways {
        let mut s = steady(1);
        s.tempo = tempo;
        s.quant = 4.0;
        let uid = s.tracks[0].uid;
        let c = s.tracks[0].slots[0].as_mut().unwrap();
        c.length = 4.0;
        if what == "a follow action" {
            (c.follow_action, c.follow_after) = (FollowAction::Next, 1);
        }
        let arranged = what == "a clip over the arrangement";
        if arranged {
            let mut c = s.tracks[0].slots[0].take().unwrap();
            c.length = 8.0;
            s.tracks[0].arrangement.push(ArrClip::new(0.0, 8.0, c));
        }
        let mut rt = Rt::new(&s, SR);
        if arranged { rt.play() } else { rt.launch(uid, 0) }
        let mut v = out(&mut rt, 64 * 1_400);
        change(&mut rt, uid);
        v.extend(out(&mut rt, 64 * 200));
        // (the start's own ramp aside)
        let quiet: Vec<usize> = (2_000..v.len()).filter(|&i| v[i].abs() < 0.1).collect();
        if what == "a quantized stop" {
            let first = quiet[0];
            assert!(first.abs_diff(bar) <= 2, "{what}: it plays to the bar line, frame {bar}, not {first}");
        } else {
            assert_eq!(quiet, Vec::<usize>::new(), "{what}: silent frames around {bar}");
            assert_eq!(rt.tracks[&uid].playing.map(|p| p.slot), Some(1), "{what}: the other clip plays");
        }
    }
}

/// A silent instrument that writes down when its notes start, in frames since it was made.
struct Times(Arc<std::sync::Mutex<Vec<(usize, u8)>>>, usize);
impl Plugin for Times {
    stub_basics!(&crate::inst::DUO_INFO);
    fn reset(&mut self) {}
    fn process(&mut self, _: &mut [Vec<f32>], n: usize) {
        self.1 += n;
    }
    fn note_on(&mut self, at: usize, note: u8, _: u8) {
        self.0.lock().unwrap().push((self.1 + at, note));
    }
    fn note_off(&mut self, _: usize, _: u8) {}
}

/// The notes of the clip going out are played up to the change too, and a Legato clip coming in
/// starts there, not at the block's start (#1220).
#[test]
fn the_last_notes_before_a_change_are_played() {
    let note = |pitch, start| crate::model::Note { pitch, start, len: 0.25, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
    let mut s = Song::empty();
    s.tempo = 60.0 * 48_000.0 * 4.0 / 96_032.0;
    s.quant = 4.0;
    s.scenes.resize(2, s.scenes[0].clone());
    let t = s.add_track(TrackKind::Midi, 0);
    let d = s.device("duo_synth").unwrap();
    s.tracks[t].devices.push(d);
    s.fix();
    // the bar line is at frame 96,032 (32 into its block): a note 20 frames before it in both
    let late = 4.0 - 20.0 / 24_008.0;
    for (slot, pitch) in [(0, 60), (1, 70)] {
        let mut c = Clip::midi("c", [0, 0, 0], 8.0);
        c.notes = vec![note(pitch, late), note(pitch + 1, 4.0 + 100.0 / 24_008.0)];
        c.legato = slot == 1;
        s.tracks[t].slots[slot] = Some(c);
    }
    let uid = s.tracks[t].uid;
    let mut rt = Rt::new(&s, SR);
    let told = Arc::new(std::sync::Mutex::new(vec![]));
    rt.tracks.get_mut(&uid).unwrap().devs[0].plugin = Box::new(Times(told.clone(), 0));
    rt.launch(uid, 0);
    out(&mut rt, 64 * 1_400);
    rt.launch(uid, 1);
    out(&mut rt, 64 * 200);
    let got = told.lock().unwrap().clone();
    // (the new one plays on from the old one's place: beat 4 of it, so its own late note is past)
    assert_eq!(got.iter().map(|n| n.1).collect::<Vec<_>>(), [60, 71], "{got:?}");
    assert!(got[0].0.abs_diff(96_012) <= 1 && got[1].0.abs_diff(96_132) <= 1, "{got:?}");
}

/// Hardware on MIDI clock gets the first tick with Start or Continue itself: it plays its first
/// step on it (#1222).
#[test]
fn the_first_clock_comes_with_start() {
    let mut s = steady(1);
    (s.loop_on, s.loop_start, s.loop_len) = (true, 4.0, 4.0);
    let mut rt = Rt::new_offline(&s, SR);
    let (tx, rx) = std::sync::mpsc::sync_channel(4096);
    rt.midi_out = Some(tx);
    rt.clock_ports = vec![0];
    let block = |rt: &mut Rt| {
        rt.render(64);
        rx.try_iter().map(|(_, m)| m[0]).collect::<Vec<_>>()
    };
    rt.play();
    assert_eq!(block(&mut rt), [0xFA, 0xF8], "Start and the tick on beat 0");
    // then one every 1,000 frames, on the frame's block
    let mut ticks = vec![0usize];
    for k in 1..376 {
        ticks.extend(block(&mut rt).iter().filter(|m| **m == 0xF8).map(|_| k * 64));
    }
    assert_eq!(ticks.len(), 25, "a beat's 24 and the next beat's own");
    assert!(ticks.iter().enumerate().all(|(i, f)| f.abs_diff(i * 1_000) <= 64), "{ticks:?}");
    // a locate to a sixteenth, then the loop's wrap
    rt.locate(6.0);
    assert_eq!(block(&mut rt), [0xFC, 0xF2, 0xFB, 0xF8], "Continue and its tick");
    let wrap = (0..800).map(|_| block(&mut rt)).find(|m| m.contains(&0xFB)).expect("the loop wraps");
    assert_eq!(wrap, [0xFC, 0xF2, 0xFB, 0xF8]);
}

/// The metronome clicks on the loop's first beat every time round, higher when it is a bar's, and
/// not on the loop's end, which is that beat again (#1223).
#[test]
fn the_click_marks_the_loops_first_beat() {
    // (loop length, rhythm; then a round's clicks: the beat and whether it is accented)
    type Case = (f64, f64, &'static [(f64, bool)]);
    let cases: [Case; 4] = [
        (3.5, 1.0, &[(0.0, true), (1.0, false), (2.0, false), (3.0, false)]),
        (3.0, 1.0, &[(0.0, true), (1.0, false), (2.0, false)]),
        (6.0, -1.0, &[(0.0, true), (4.0, true)]),
        (8.0, -1.0, &[(0.0, true), (4.0, true)]),
    ];
    for (len, div, want) in cases {
        for block in [64, 100] {
            let mut s = steady(1);
            // (a tempo whose beats don't fall on whole blocks)
            s.tempo = 121.0;
            (s.loop_on, s.loop_start, s.loop_len) = (true, 0.0, len);
            let mut rt = Rt::new_offline(&s, SR);
            (rt.metronome, rt.click_div) = (true, div);
            rt.play();
            let mut got: Vec<(f64, bool)> = vec![];
            let mut was = 0.0;
            while rt.clock < 3.0 * len - 0.1 {
                let at = rt.clock;
                // (a frame at a time over the loop's end: a click there, one frame before its
                // start's, would be missed)
                rt.render(if len - rt.beat < 2.0 * block as f64 * s.tempo / 60.0 / SR as f64 { 1 } else { block });
                if rt.click_env > was {
                    got.push((at, rt.click_freq > 1_500.0));
                }
                was = rt.click_env;
            }
            let all: Vec<(f64, bool)> = (0..3).flat_map(|r| want.iter().map(move |w| (w.0 + r as f64 * len, w.1))).collect();
            assert_eq!(got.len(), all.len(), "a loop of {len}, blocks of {block}: {got:?}");
            for (g, w) in got.iter().zip(&all) {
                assert!((g.0 - w.0).abs() < 0.01 && g.1 == w.1, "a loop of {len}: {g:?}, not {w:?}");
            }
        }
    }
}

/// A keyed effect in a drum kit's return waits for its key as long as the kit's slowest pad holds
/// the return's sound up; one in a pad's own chain doesn't (#1224).
#[test]
fn a_kit_returns_key_waits_for_the_slowest_pad() {
    let lags = |slow: bool| {
        let mut s = steady(1);
        let key = s.tracks[0].uid;
        let t = s.add_track(TrackKind::Midi, 1);
        let comp = |s: &mut Song| -> Device {
            let mut c = s.device("compressor").unwrap();
            c.sidechain = Some(key);
            c
        };
        let mut kit = s.device("drum_kit").unwrap();
        let lim = s.device("color_limiter").unwrap();
        let pad = |k: u8, devices| Chain { name: "Pad".into(), key_lo: k, key_hi: k, devices, ..Default::default() };
        kit.chains = vec![pad(40, vec![comp(&mut s)])];
        if slow {
            kit.chains.push(pad(41, vec![lim]));
        }
        kit.kit_returns = vec![Chain { name: "A".into(), devices: vec![comp(&mut s)], ..Default::default() }];
        s.tracks[t].devices = vec![kit];
        s.fix();
        let uid = s.tracks[t].uid;
        let mut rt = Rt::new(&s, SR);
        rt.play();
        rt.render(256);
        let d = &rt.tracks[&uid].devs[0];
        (d.returns[0].devs[0].sc_lag, d.chains[0].devs[0].sc_lag, kit_latency(d, SR).0)
    };
    let ((quick, own, none), (ret, pad, held)) = (lags(false), lags(true));
    assert!(none == 0 && held > 0, "the limiter holds its pad up: {held}");
    assert_eq!((ret, pad), (quick + held, own));
}
