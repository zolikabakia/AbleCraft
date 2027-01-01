//! Tests of the transport in the engine (src/engine.rs): clips start on the bars, in step with
//! other copies and without a gap; the clock, the click and plug-ins stand where the playhead does.

use super::*;
use crate::app::App;
use crate::dsp_common::test_util::largest;
use crate::model::{ArrClip, AutoLane, AutoPoint, AutoTarget, Chain, Device, LaunchMode};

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

/// A `steady` Set whose track has a plug-in, one of its controls driven to 0.9 by an envelope of the
/// clip in its first slot; the engine, the track's id and which control.
fn stand_in_driven() -> (Song, Rt, u64, usize) {
    use crate::plugins::stand_in;
    stand_in::register();
    let mut s = steady(1);
    s.quant = 0.0;
    let mut d = s.device("stereo_utility").unwrap();
    d.kind = stand_in::ID.into();
    let (uid, dev) = (s.tracks[0].uid, d.uid);
    let k = d.params.iter().position(|v| *v == 0.0).unwrap_or(0);
    s.tracks[0].devices = vec![d];
    s.tracks[0].slots[0].as_mut().unwrap().envelopes = vec![AutoLane { target: AutoTarget::Device { dev, param: k as u8 }, points: vec![AutoPoint { beat: 0.0, value: 0.9, curve: 0.0 }], unlinked: 0.0 }];
    s.fix();
    let rt = Rt::new(&s, SR);
    (s, rt, uid, k)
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

/// Every render, and every device put in while it runs, plays from its first sample at the
/// Set's settings: on the track, in a rack, and with Hi-Quality on (#1325).
#[test]
fn devices_start_at_the_sets_settings() {
    // (the device, its settings, what a steady 0.5 comes out as)
    type Case = (&'static str, &'static [(&'static str, f32)], f32);
    let cases: [Case; 4] = [
        ("gain", &[("gain", -96.0)], 0.0),
        ("trim", &[("invert", 1.0)], -0.5),
        ("pitch_shifter", &[("semitones", 12.0), ("mix", 0.0)], 0.5),
        ("channel_eq", &[("output", -12.0)], 0.5 * 0.251_19),
    ];
    for (kind, set, want) in cases {
        for (racked, hq) in [(false, false), (true, false), (false, true)] {
            let mut s = steady(1);
            let mut c = s.tracks[0].slots[0].take().unwrap();
            c.gain_db = 0.0;
            s.tracks[0].arrangement.push(ArrClip::new(0.0, 8.0, c));
            let mut d = s.device(kind).unwrap();
            d.hq = hq;
            for (id, v) in set {
                d.set(id, *v);
            }
            if racked {
                let mut rack = s.device("rack").unwrap();
                rack.chains = vec![Chain { name: "A".into(), devices: vec![d], ..Default::default() }];
                d = rack;
            }
            s.fix();
            let level = |with: &Song, late: bool| {
                let mut rt = Rt::new_offline(if late { &s } else { with }, SR);
                rt.play();
                if late {
                    out(&mut rt, 6_400);
                    rt.sync(with);
                }
                out(&mut rt, 4_800)
            };
            let mut with = s.clone();
            with.tracks[0].devices.push(d);
            for late in [false, true] {
                // (against the same Set without it, which starts with the clip's own ramp; past the
                // wait of an effect that looks ahead)
                let (dry, wet) = (level(&s, late), level(&with, late));
                let wait = wet.iter().position(|v| v.abs() > 1e-4).unwrap_or(0);
                for i in (wait..wait + 1_500).step_by(50) {
                    let settled = dry[i - wait] * want / 0.5;
                    // (Hi-Quality's filters ring for a moment after the step the clip begins with)
                    let near = if hq { 0.1 } else { 0.02 };
                    assert!((wet[i] - settled).abs() < near || (hq && i < wait + 300), "{kind} (in a rack: {racked}, Hi-Quality: {hq}, put in while it plays: {late}): sample {i} is {}, not {settled}", wet[i]);
                }
            }
        }
    }
}

/// The steps shorter than a bar are the arrangement's beats too, also after the playhead was moved
/// or a loop of an odd length has turned (#1326).
#[test]
fn short_launch_steps_are_the_arrangements_beats() {
    for quant in [1.0, 2.0, 0.5, 0.25] {
        for way in ["a clip", "a scene", "a stop", "a clip that repeats"] {
            // (without a loop, and in one of 3.3 beats: at beat 0.5 of it and at 3.1, near its end)
            for (looped, start) in [(false, 7.1), (true, 7.1), (true, 9.7)] {
                let mut s = steady(1);
                s.quant = quant;
                if looped {
                    (s.loop_on, s.loop_start, s.loop_len) = (true, 0.0, 3.3);
                }
                let uid = s.tracks[0].uid;
                if way == "a clip that repeats" {
                    let c = s.tracks[0].slots[0].as_mut().unwrap();
                    (c.launch_mode, c.launch_quant) = (LaunchMode::Repeat, Some(quant));
                }
                let mut rt = Rt::new(&s, SR);
                if way == "a stop" { rt.launch(uid, 0) } else { rt.play() }
                let until = |rt: &mut Rt, clock: f64| while rt.clock < clock {
                    rt.render(16);
                };
                // (the clock 0.6 beats on from the playhead)
                until(&mut rt, start);
                if !looped {
                    rt.locate(3.5 + (rt.clock - 7.1));
                }
                let (at, from) = (rt.beat, rt.clock);
                let mut want = (at / quant).ceil() * quant;
                if looped {
                    want = want.min(3.3);
                }
                match way {
                    "a stop" => rt.stop_track(uid),
                    "a scene" => rt.launch_scene(0),
                    "a clip" => rt.launch(uid, 0),
                    _ => drop(rt.launch_held(uid, 0)),
                }
                let queued = rt.tracks[&uid].queued.expect("it waits").1;
                assert!((queued - from - (want - at)).abs() < 1e-6, "{way}, step {quant} (loop: {looped}): from beat {at} it waits for {}, not {want}", at + queued - from);
                if way == "a clip that repeats" && !looped {
                    until(&mut rt, queued + quant + 0.01);
                    let started = rt.tracks[&uid].playing.unwrap().started_at;
                    assert!((started - queued - quant).abs() < 1e-6, "held, it starts again a step later: {started} after {queued}, step {quant}");
                    // (the playhead moved meanwhile: the next start is on a beat there)
                    rt.locate(rt.beat + 0.13);
                    let past = rt.clock + quant * 1.5;
                    until(&mut rt, past);
                    let at = rt.beat - rt.clock + rt.tracks[&uid].playing.unwrap().started_at;
                    assert!((at / quant - (at / quant).round()).abs() < 1e-6, "it starts again at beat {at}, step {quant}");
                }
            }
        }
    }
}

/// A clip that has played for a while takes its follow action at the end of the round it is in:
/// the action given to it as it plays, or Follow Actions switched on (#1327).
#[test]
fn a_follow_action_given_late_waits_for_the_rounds_end() {
    use crate::model::FollowAction;
    for (way, after) in [("the action given", 1), ("the action given", 2), ("follow actions on", 1)] {
        let mut s = steady(1);
        let uid = s.tracks[0].uid;
        for k in 0..2 {
            s.tracks[0].slots[k].as_mut().unwrap().length = 4.0;
        }
        let one_shot = s.tracks[0].slots[1].as_mut().unwrap();
        one_shot.looping = false;
        let late = |s: &mut Song| {
            let c = s.tracks[0].slots[0].as_mut().unwrap();
            (c.follow_action, c.follow_after) = (FollowAction::Next, after);
        };
        if way == "follow actions on" {
            late(&mut s);
        }
        let mut rt = Rt::new(&s, SR);
        rt.follow_actions = way != "follow actions on";
        rt.launch(uid, 0);
        while rt.clock < 25.0 {
            rt.render(512);
        }
        late(&mut s);
        rt.sync(&s);
        rt.follow_actions = true;
        // (rounds of 4 beats from 0, or of 8)
        let due = if after == 2 { 32.0 } else { 28.0 };
        let mut starts = vec![];
        while rt.clock < due + 3.0 {
            rt.render(64);
            let p = rt.tracks[&uid].playing.expect("the track goes on playing");
            if starts.last() != Some(&(p.slot, p.started_at)) {
                starts.push((p.slot, p.started_at));
            }
        }
        assert_eq!(starts, [(0, 0.0), (1, due)], "{way}, after {after}");
    }
}

/// A silent instrument that takes each note's own expression and writes down the last of each note
/// (its pitch; bend, slide, pressure).
struct PerNote(Bent);
type Bent = Arc<std::sync::Mutex<Vec<(u8, [f32; 3])>>>;
impl Plugin for PerNote {
    stub_basics!(&crate::inst::DUO_INFO);
    fn reset(&mut self) {}
    fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
    fn note_on(&mut self, _: usize, _: u8, _: u8) {}
    fn note_off(&mut self, _: usize, _: u8) {}
    fn per_note_expression(&self) -> bool {
        true
    }
    fn note_expression_id(&mut self, note: u8, _: u32, bend: f32, slide: f32, pressure: f32) {
        let mut l = self.0.lock().unwrap();
        l.retain(|x| x.0 != note);
        l.push((note, [bend, slide, pressure]));
    }
}

/// MPE Control shapes each note's own expression for an instrument that takes it, drawn in a clip
/// or played: on the track, in a rack of MIDI effects before it and in its own chain (#1328).
#[test]
fn mpe_control_shapes_each_notes_expression() {
    for place in ["track", "MIDI rack", "chain", "rack in a chain"] {
        for live in [false, true] {
            let mut s = Song::empty();
            let t = s.add_track(TrackKind::Midi, 0);
            s.tracks[t].monitor = 0;
            let mut mpe = s.device("midi_mpe").unwrap();
            for (id, v) in [("bend_amt", 50.0), ("slide_amt", 0.0), ("press_amt", 100.0), ("press_curve", -100.0)] {
                mpe.set(id, v);
            }
            let synth = s.device("duo_synth").unwrap();
            let mut rack = |devices: Vec<Device>| {
                let mut r = s.device("rack").unwrap();
                r.chains = vec![Chain { name: "A".into(), devices, ..Default::default() }];
                r
            };
            let devices = match place {
                "track" => vec![mpe, synth],
                "MIDI rack" => vec![rack(vec![mpe]), synth],
                "chain" => vec![rack(vec![mpe, synth])],
                _ => {
                    let inner = rack(vec![mpe, synth]);
                    vec![rack(vec![inner])]
                }
            };
            s.tracks[t].devices = devices;
            if !live {
                let mut c = Clip::midi("c", [0, 0, 0], 4.0);
                let mut n = crate::model::Note { pitch: 60, start: 0.0, len: 4.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
                n.expr.n = [1, 1, 1];
                (n.expr.pts[0][0], n.expr.pts[1][0], n.expr.pts[2][0]) = ([0.0, 8.0], [0.0, 0.75], [0.0, 0.5]);
                c.notes = vec![n];
                s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
            }
            s.fix();
            let uid = s.tracks[t].uid;
            let mut rt = Rt::new(&s, SR);
            let heard = Bent::default();
            fn last(ds: &mut [DevRt]) -> &mut DevRt {
                let d = ds.last_mut().unwrap();
                if d.chains.is_empty() { d } else { last(&mut d.chains[0].devs) }
            }
            last(&mut rt.tracks.get_mut(&uid).unwrap().devs).plugin = Box::new(PerNote(heard.clone()));
            if live {
                rt.live.push(LiveEv { track: uid, on: true, pitch: 60, vel: 100, id: 7 });
                for (lane, v) in [(0, 8.0), (1, 0.75), (2, 0.5)] {
                    rt.queue_note_expr((uid, 7, 60, lane, v));
                }
            } else {
                rt.play();
            }
            // (block after block the same: shaped once, not again and again)
            for _ in 0..3 {
                rt.render(64);
            }
            let got = heard.lock().unwrap().clone();
            assert_eq!(got.len(), 1, "{place}, played live: {live}: {got:?}");
            let [bend, slide, press] = got[0].1;
            assert!((bend - 4.0).abs() < 1e-4 && slide == 0.0 && (press - 0.0625).abs() < 1e-4, "{place}, played live: {live}: {got:?}");
        }
    }
}

/// A device control an envelope moved goes back to where it is set once none moves it: the clip
/// stopped, another launched, the envelope's clip in the Arrangement over, playback stopped; on
/// a track (in a rack too), a return and Main. Another control the same clip goes on moving stays
/// with it, and an export's ringing out holds what was (#1329).
#[test]
fn a_control_let_go_by_its_envelope_goes_back() {
    let lane = |dev, param| AutoLane { target: AutoTarget::Device { dev, param }, points: vec![AutoPoint { beat: 0.0, value: 0.1, curve: 0.0 }], unlinked: 0.0 };
    let value = |rt: &Rt, track: u64, dev: u64| {
        fn find(ds: &[DevRt], uid: u64) -> Option<&DevRt> {
            ds.iter().find_map(|d| if d.uid == uid { Some(d) } else { d.chains.iter().find_map(|c| find(&c.devs, uid)) })
        }
        find(&rt.tracks[&track].devs, dev).unwrap().plugin.param("gain").unwrap()
    };
    let gain = |s: &mut Song| {
        let mut d = s.device("gain").unwrap();
        d.set("gain", -3.0);
        d
    };
    let low = crate::fx::info("gain").unwrap().params.iter().find(|p| p.id == "gain").unwrap().from_normalized(0.1);
    let param = crate::fx::info("gain").unwrap().params.iter().position(|p| p.id == "gain").unwrap() as u8;
    assert!(low < -4.0);
    for racked in [false, true] {
        for way in ["the clip stopped", "another launched", "the arrangement clip over", "playback stopped"] {
            let mut s = steady(1);
            s.quant = 0.0;
            let d = gain(&mut s);
            let dev = d.uid;
            s.tracks[0].devices = if racked {
                let mut r = s.device("rack").unwrap();
                r.chains = vec![Chain { name: "A".into(), devices: vec![d], ..Default::default() }];
                vec![r]
            } else {
                vec![d]
            };
            let c = s.tracks[0].slots[0].as_mut().unwrap();
            c.envelopes = vec![lane(dev, param)];
            if way == "the arrangement clip over" || way == "playback stopped" {
                let c = s.tracks[0].slots[0].take().unwrap();
                s.tracks[0].arrangement.push(ArrClip::new(0.0, 2.0, c));
            }
            s.fix();
            let uid = s.tracks[0].uid;
            let mut rt = Rt::new(&s, SR);
            assert_eq!(value(&rt, uid, dev), -3.0);
            if s.tracks[0].arrangement.is_empty() { rt.launch(uid, 0) } else { rt.play() }
            out(&mut rt, 12_800);
            assert!((value(&rt, uid, dev) - low).abs() < 1e-3, "{way} (in a rack: {racked}): the envelope moves it");
            match way {
                "the clip stopped" => rt.stop_track(uid),
                "another launched" => rt.launch(uid, 1),
                "playback stopped" => rt.stop(),
                _ => {
                    out(&mut rt, 48_000);
                }
            }
            out(&mut rt, 640);
            assert_eq!(value(&rt, uid, dev), -3.0, "{way} (in a rack: {racked})");
        }
    }
    // a return's and Main's, with the transport; and an export's tail
    for main in [false, true] {
        let mut s = steady(1);
        let d = gain(&mut s);
        let dev = d.uid;
        if s.returns.is_empty() {
            s.add_return();
        }
        let tr = if main { &mut s.master } else { &mut s.returns[0] };
        tr.devices = vec![d];
        tr.auto = vec![lane(dev, param)];
        let uid = tr.uid;
        s.fix();
        let mut rt = Rt::new(&s, SR);
        rt.play();
        out(&mut rt, 640);
        assert!((value(&rt, uid, dev) - low).abs() < 1e-3);
        let mut tail = Rt::new(&s, SR);
        tail.play();
        out(&mut tail, 640);
        tail.ring_beat = Some(1.0);
        tail.playing = false;
        out(&mut tail, 640);
        assert!((value(&tail, uid, dev) - low).abs() < 1e-3, "held while an export rings out (Main: {main})");
        rt.stop();
        out(&mut rt, 640);
        assert_eq!(value(&rt, uid, dev), -3.0, "Main: {main}");
    }
}

/// A plug-in's control an envelope let go goes back to the value the plug-in had it at (its loaded
/// patch isn't in the Set's values), or to the Set's when its knob was turned meanwhile (#1329).
#[test]
fn a_plug_ins_control_goes_back_to_its_own_value() {
    for turned in [false, true] {
        let (mut s, mut rt, uid, k) = stand_in_driven();
        let pi = &rt.tracks[&uid].devs[0].plugin.info().params[k];
        let (own, knob) = (pi.from_normalized(0.7), pi.from_normalized(0.2));
        // (as its loaded patch has it)
        rt.tracks.get_mut(&uid).unwrap().devs[0].plugin.set_param(pi.id, own);
        rt.launch(uid, 0);
        out(&mut rt, 640);
        if turned {
            s.tracks[0].devices[0].params[k] = knob;
            rt.sync(&s);
            out(&mut rt, 640);
        }
        rt.stop_track(uid);
        out(&mut rt, 640);
        let now = rt.tracks[&uid].devs[0].plugin.param(pi.id).unwrap();
        let want = if turned { knob } else { own };
        assert!((now - want).abs() < 1e-4, "{}: {now}, not {want} (the knob turned: {turned})", pi.id);
    }
}

/// A plug-in given another patch (Reset to Defaults, and its Undo) while an envelope has one of its
/// controls: let go, the control stands where the new patch has it, not where the old one did
/// (#1513).
#[test]
fn a_new_patch_is_where_a_control_goes_back_to() {
    /// Takes a patch, and stands at 0.25 in its first control then.
    struct Patched(Box<dyn Plugin>, &'static str, f32);
    impl Plugin for Patched {
        fn info(&self) -> &'static soundcraft_dsp::PluginInfo {
            self.0.info()
        }
        fn prepare(&mut self, sr: f32, m: usize, c: usize) {
            self.0.prepare(sr, m, c)
        }
        fn reset(&mut self) {}
        fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
        fn set_param(&mut self, id: &str, v: f32) -> bool {
            self.0.set_param(id, v)
        }
        fn param(&self, id: &str) -> Option<f32> {
            self.0.param(id)
        }
        fn load_state(&mut self, _: &[u8]) -> bool {
            self.0.set_param(self.1, self.2)
        }
    }
    let (mut s, mut rt, uid, k) = stand_in_driven();
    let run = &mut rt.tracks.get_mut(&uid).unwrap().devs[0];
    let pi = &run.plugin.info().params[k];
    let (old, new) = (pi.from_normalized(0.7), pi.from_normalized(0.25));
    let inner = std::mem::replace(&mut run.plugin, crate::fx::create("gain").unwrap());
    run.plugin = Box::new(Patched(inner, pi.id, new));
    run.plugin.set_param(pi.id, old);
    rt.launch(uid, 0);
    out(&mut rt, 640);
    let d = &mut s.tracks[0].devices[0];
    (d.patch_no, d.state) = (d.patch_no + 1, Some(vec![1]));
    rt.sync(&s);
    out(&mut rt, 640);
    rt.stop_track(uid);
    out(&mut rt, 640);
    let now = rt.tracks[&uid].devs[0].plugin.param(pi.id).unwrap();
    assert!((now - new).abs() < 1e-4, "{}: {now}, not the new patch's {new} (the old one's was {old})", pi.id);
}

/// A Compressor keyed by a track that is deleted plays as one without a key, not held down for good
/// by that track's last block (#1503).
#[test]
fn a_deleted_key_track_lets_go() {
    for on_return in [false, true] {
        let mut s = steady(2);
        s.quant = 0.0;
        let key = s.tracks[1].uid;
        s.tracks[1].slots[0].as_mut().unwrap().gain_db = 12.0;
        let mut comp = s.device("compressor").unwrap();
        comp.set("threshold", -40.0);
        comp.set("ratio", 20.0);
        comp.sidechain = Some(key);
        if on_return {
            if s.returns.is_empty() {
                s.add_return();
            }
            s.returns[0].devices = vec![comp];
            s.tracks[0].sends = vec![1.0; s.returns.len()];
        } else {
            s.tracks[0].devices = vec![comp];
        }
        s.fix();
        let level = |rt: &mut Rt| largest(out(rt, 48_000 * 2).iter().rev().take(4_800));
        let mut rt = Rt::new(&s, SR);
        rt.launch_scene(0);
        level(&mut rt);
        s.tracks.remove(1);
        s.fix();
        rt.sync(&s);
        let left = level(&mut rt);
        assert!(!rt.sc_bus.contains_key(&key), "its last block isn't kept");
        // (as in the Set opened afresh)
        let mut fresh = Rt::new(&s, SR);
        fresh.launch_scene(0);
        let want = level(&mut fresh);
        assert!((left - want).abs() < want * 0.02, "on a return {on_return}: {left}, not {want}");
    }
}

/// A deactivated clip moves nothing: neither its volume envelope nor its notes' expression reach
/// what is played live over it, in the Arrangement and in the Session (#1508).
#[test]
fn a_deactivated_clips_envelopes_and_expression_do_nothing() {
    for session in [false, true] {
        let level = |active: bool| {
            let mut s = super::cycle14_tests::set(1);
            s.quant = 0.0;
            s.tracks[0].monitor = 0;
            let mut c = super::cycle14_tests::clip("off", &[(30, 0.0, 8.0)], 8.0);
            c.envelopes = vec![AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }], unlinked: 0.0 }];
            c.notes[0].expr.n = [1, 0, 0];
            c.notes[0].expr.pts[0][0] = [0.0, 12.0];
            let uid = s.tracks[0].uid;
            if session {
                s.tracks[0].slots[0] = Some(c);
            } else {
                s.tracks[0].arrangement = vec![ArrClip::new(0.0, 8.0, c)];
            }
            s.fix();
            let mut rt = Rt::new(&s, SR);
            if session {
                rt.launch(uid, 0);
            } else {
                rt.play();
            }
            rt.render(256);
            // (switched off while it plays, as the 0 key does)
            let c = if session { s.tracks[0].slots[0].as_mut().unwrap() } else { &mut s.tracks[0].arrangement[0].clip };
            c.active = active;
            rt.sync(&s);
            rt.live.push(LiveEv { track: uid, on: true, pitch: 60, vel: 110, id: 9 });
            let v = out(&mut rt, 9_600);
            (largest(&v), rt.tracks[&uid].expr_on || !rt.tracks[&uid].note_expr.is_empty())
        };
        let (on, off) = (level(true), level(false));
        assert!(on.0 < 1e-3 && on.1, "switched on, the envelope fades it out and the note bends: {on:?}");
        assert!(off.0 > 0.01 && !off.1, "in the Session {session}: {off:?}");
    }
}

/// What waits to start or stop when the playhead is moved comes on a bar line from there (#1511):
/// a clip, a scene, a group's row, a track's Stop, all clips' Stop, a take.
#[test]
fn moving_the_playhead_keeps_a_launch_on_the_bar() {
    let ways: [RtWay; 6] = [
        ("a clip", |rt, u| rt.launch(u, 1)),
        ("a scene", |rt, _| rt.launch_scene(1)),
        ("a group's row", |rt, u| rt.launch_row(1, &[u])),
        ("a track's Stop", |rt, u| rt.stop_track(u)),
        ("Stop Clips", |rt, _| rt.stop_all_clips()),
        ("a take", |rt, u| rt.begin_slot_rec(u, 2, false)),
    ];
    for (what, go) in ways {
        for (quant, to) in [(4.0, 10.0), (4.0, 7.5), (8.0, 1.25), (1.0, 2.25)] {
            let mut s = steady(1);
            s.quant = quant;
            let uid = s.tracks[0].uid;
            let mut rt = Rt::new(&s, SR);
            rt.launch(uid, 0);
            out(&mut rt, 24_000 + 6_400);
            let from = rt.tracks[&uid].playing.unwrap();
            go(&mut rt, uid);
            rt.locate(to);
            // (where the playhead is when it happens)
            let mut at = None;
            for _ in 0..24_000 * 9 / 64 {
                let (beat, clock) = (rt.beat, rt.clock);
                rt.render(64);
                let now = match what {
                    "a take" => Some(rt.slot_rec_from[&uid]).filter(|f| *f < rt.clock),
                    _ if rt.tracks[&uid].playing != Some(from) => Some(rt.tracks[&uid].playing.map_or(clock, |p| p.started_at)),
                    _ => None,
                };
                if let Some(when) = now {
                    at = Some(beat + when - clock);
                    break;
                }
            }
            let at = at.unwrap_or_else(|| panic!("{what}: it never came"));
            let off = (at / quant).round() * quant - at;
            // (a Stop is seen a block late)
            assert!(off.abs() < 0.004 && at >= to - 1e-6, "{what}, every {quant} beats, moved to {to}: at beat {at}");
        }
    }
}

/// With the metronome off, one bar's count-in clicks four times and not on the recording's first
/// beat; with it on, that beat clicks too (#1512).
#[test]
fn the_count_in_stops_before_the_take() {
    for (metronome, want) in [(false, 4), (true, 5)] {
        for (tempo, block) in [(120.0, 64), (121.0, 64), (97.0, 100)] {
            let mut app = App::for_tests();
            app.song = steady(1);
            app.song.tempo = tempo;
            app.metronome = metronome;
            app.prefs.count_in_bars = 1;
            app.changed();
            app.finish_edit();
            app.play_with_count_in();
            let mut rt = app.engine.lock();
            rt.sr = SR;
            let (mut clicks, mut was) = (0, 0.0);
            while rt.beat < 0.5 {
                rt.render(block);
                clicks += usize::from(rt.click_env > was);
                was = rt.click_env;
            }
            assert_eq!(clicks, want, "metronome {metronome}, {tempo} BPM");
        }
    }
}

/// A tempo that changes while an audio clip plays - a step or a slope of the tempo lane, the Set's
/// tempo turned by hand - doesn't make it jump: a clip that isn't warped plays on at its own speed,
/// a warped one's sound stays whole, live and in an export (#1504).
#[test]
fn a_changing_tempo_leaves_no_jump_in_an_audio_clip() {
    let n = 48_000 * 40;
    // (from 120 up to 140 at beat 30, at once or over six beats)
    let up = |s: &mut Song, over: f64| s.master.auto = vec![crate::model::tempo_lane(&[(0.0, 120.0, 0.0), (30.0, 120.0, 0.0), (30.0 + over, 140.0, 0.0)])];
    for warped in [false, true] {
        // a slow rise (a place in the file is a level) or a low tone
        let ch: Vec<f32> = (0..n).map(|i| if warped { (i as f32 / SR * 80.0 * std::f32::consts::TAU).sin() * 0.5 } else { i as f32 / n as f32 }).collect();
        let data = Arc::new(AudioData::new(SR, vec![ch]));
        let set = || {
            let mut s = steady(1);
            let mut c = Clip::midi("a", [0, 0, 0], 76.0);
            c.audio = Some(AudioRef { path: "a.wav".into(), data: Some(data.clone()) });
            (c.looping, c.warp, c.warp_bpm, c.warp_mode) = (false, warped, 110.0, 1);
            s.tracks[0].slots[0] = Some(c.clone());
            s.tracks[0].arrangement = vec![ArrClip::new(0.0, 76.0, c)];
            s.quant = 0.0;
            s
        };
        // the biggest step from one sample to the next over 14..19 s, the change at 15 s inside
        let worst = |v: &[f32]| {
            let v = &v[14 * 48_000..19 * 48_000];
            assert!(v.iter().any(|x| x.abs() > 0.05), "it is heard");
            largest(v.windows(2).map(|w| w[1] - w[0]))
        };
        let ways = ["steady", "a step", "a slope", "by hand", "by hand, in the Session", "an export"];
        let steps: Vec<f32> = ways.iter().map(|way| {
            let mut s = set();
            match *way {
                "a step" | "an export" => up(&mut s, 0.0),
                "a slope" => up(&mut s, 6.0),
                _ => {}
            }
            if *way == "an export" {
                let dir = crate::test_dir::TestDir::new("tempo-1504");
                let path = dir.join("x.wav");
                (s.loop_start, s.loop_len) = (0.0, 40.0);
                export_with(&s, path.to_str().unwrap(), &ExportOpts { sr: 48_000, bits: 32, tail_secs: 0.0, range: ExportRange::Loop, ..Default::default() }).unwrap();
                let v: Vec<f32> = hound::WavReader::open(&path).unwrap().into_samples::<f32>().map(|x| x.unwrap()).collect();
                return worst(&v.chunks(2).map(|f| f[0]).collect::<Vec<_>>());
            }
            let mut rt = Rt::new_offline(&s, SR);
            if way.ends_with("Session") {
                rt.launch(s.tracks[0].uid, 0);
            } else {
                rt.play();
            }
            let mut v = out(&mut rt, 15 * 48_000);
            if way.starts_with("by hand") {
                s.tempo = 140.0;
                rt.sync(&s);
            }
            v.extend(out(&mut rt, 5 * 48_000));
            if !warped {
                // (still at its own speed: a second of the file each second)
                let rate = (v[18 * 48_000] - v[17 * 48_000]) / (v[2 * 48_000] - v[48_000]);
                assert!((rate - 1.0).abs() < 0.01, "{way}: its speed is {rate}");
            }
            worst(&v)
        }).collect();
        for (way, step) in ways.iter().zip(&steps) {
            assert!(*step <= steps[0] * 1.6 + 1e-6, "warped {warped}, {way}: a jump of {step}, {} with a steady tempo", steps[0]);
        }
    }
}

/// The second half of a clip cut in two goes on where the first one stopped, with the tempo changed
/// before the cut (#1504).
#[test]
fn a_clip_cut_after_a_tempo_change_plays_on() {
    let n = 48_000 * 40;
    let data = Arc::new(AudioData::new(SR, vec![(0..n).map(|i| i as f32 / n as f32).collect()]));
    let play = |cut: bool| {
        let mut s = steady(1);
        let mut c = Clip::midi("a", [0, 0, 0], 76.0);
        c.audio = Some(AudioRef { path: "a.wav".into(), data: Some(data.clone()) });
        c.looping = false;
        let whole = ArrClip::new(0.0, 76.0, c);
        s.tracks[0].arrangement = if cut {
            let (a, b) = whole.split(20.0);
            vec![a, b]
        } else {
            vec![whole]
        };
        let pt = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        s.master.auto = vec![AutoLane { target: AutoTarget::Tempo, points: vec![pt(0.0, 0.3), pt(8.0, 0.3), pt(8.0, 0.5)], unlinked: 0.0 }];
        s.fix();
        let mut rt = Rt::new_offline(&s, SR);
        rt.play();
        let mut v = vec![];
        while rt.beat < 24.0 {
            rt.render(64);
            v.push(rt.out[0]);
        }
        v
    };
    let (whole, cut) = (play(false), play(true));
    // (a hundredth of a second of the file)
    let off = worst_difference(&whole, &cut);
    assert!(off < 480.0 / n as f32 * whole[100] / (100.0 * 64.0 / n as f32), "{off}");
}

type Sent = Vec<(usize, [u8; 3])>;

/// A track (its Monitor on In) that plays a synth on port 1, channel 3: by MIDI To, or through an
/// External Instrument; and what it was sent.
fn outside(inst: bool, s: &mut Song) -> (Rt, u64, std::sync::mpsc::Receiver<crate::midi_out::OutMsg>) {
    let t = s.add_track(TrackKind::Midi, 0);
    s.tracks[t].monitor = 0;
    if inst {
        let mut d = s.device("ext_inst").unwrap();
        d.set("port", 1.0);
        d.set("channel", 2.0);
        s.tracks[t].devices = vec![d];
    } else {
        (s.tracks[t].output, s.tracks[t].out_ch) = ("Synth B".into(), 2);
    }
    s.fix();
    let mut rt = Rt::new(s, SR);
    let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
    rt.midi_out = Some(tx);
    rt.out_ports = vec!["Synth A".into(), "Synth B".into()];
    (rt, s.tracks[t].uid, rx)
}

/// A keyboard's pedal, bend, wheel and pressure reach the hardware synth a track plays, on the
/// track's channel and in their place among its notes; at Stop, and when the track plays another
/// synth, the pedal comes up there (#1330).
#[test]
fn a_hardware_synth_hears_the_keyboards_controllers() {
    for inst in [false, true] {
        let mut s = Song::empty();
        let (mut rt, uid, rx) = outside(inst, &mut s);
        let sent = || rx.try_iter().collect::<Sent>();
        // a key, let go just before the pedal goes down; another, let go just after
        let key = |on, pitch| LiveEv { track: uid, on, pitch, vel: 100, id: pitch as u32 };
        rt.live.extend([key(true, 60), key(true, 64), key(false, 60)]);
        rt.live_midi.push((uid, [0xB0, 64, 127], false, 3));
        rt.live.push(key(false, 64));
        rt.render(64);
        let got = sent();
        let kinds: Vec<[u8; 2]> = got.iter().map(|(p, m)| {
            assert_eq!((*p, m[0] & 0x0F), (1, 2), "port 2, channel 3: {got:?}");
            [m[0] & 0xF0, m[1]]
        }).collect();
        let off = |p| if kinds.contains(&[0x80, p]) { [0x80, p] } else { [0x90, p] };
        let last = |k: [u8; 2]| kinds.iter().rposition(|x| *x == k).unwrap_or_else(|| panic!("{k:?} in {got:?}"));
        assert!(last(off(60)) < last([0xB0, 64]) && last([0xB0, 64]) < last(off(64)), "in their order: {got:?}");
        // the others, sent on another channel by the keyboard
        for m in [[0xE1, 1, 80], [0xB1, 1, 99], [0xD1, 50, 0]] {
            rt.live_midi.push((uid, m, false, 0));
        }
        rt.render(64);
        assert_eq!(sent(), [(1, [0xE2, 1, 80]), (1, [0xB2, 1, 99]), (1, [0xD2, 50, 0])], "through an External Instrument: {inst}");
        rt.render(6_400);
        assert_eq!(sent(), [], "nothing more while nothing moves");
        rt.stop();
        assert!(sent().contains(&(1, [0xB2, 64, 0])), "Stop lets the pedal go, no note sounding");
        // the pedal down, then another synth
        rt.live_midi.push((uid, [0xB0, 64, 127], false, 0));
        rt.render(64);
        sent();
        if inst {
            s.tracks[0].devices[0].set("port", 0.0);
        } else {
            s.tracks[0].output = "Synth A".into();
        }
        rt.sync(&s);
        rt.render(64);
        assert_eq!(sent(), [(1, [0xB2, 64, 0])], "the pedal comes up on the synth left (External Instrument: {inst})");
    }
}

/// A clip note's drawn expression reaches the hardware synth too, said only as it changes, and
/// shaped by MPE Control; the instrument beside it that takes it per note still does (#1330).
#[test]
fn a_hardware_synth_hears_drawn_expression() {
    for beside in [false, true] {
        let mut s = Song::empty();
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        let mut n = crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        // (a bend up 12 semitones over the first half of the note, then held)
        n.expr.n[0] = 2;
        (n.expr.pts[0][0], n.expr.pts[0][1]) = ([0.0, 0.0], [0.5, 12.0]);
        c.notes = vec![n];
        outside(false, &mut s);
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        let mut mpe = s.device("midi_mpe").unwrap();
        mpe.set("bend_amt", 50.0);
        s.tracks[0].devices = vec![mpe];
        if beside {
            let d = s.device("duo_synth").unwrap();
            s.tracks[0].devices.push(d);
        }
        s.fix();
        let mut rt = Rt::new(&s, SR);
        let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
        rt.midi_out = Some(tx);
        rt.out_ports = vec!["Synth A".into(), "Synth B".into()];
        rt.play();
        let mut got: Vec<[u8; 3]> = vec![];
        let mut held = 0;
        while rt.beat < 0.98 {
            rt.render(64);
            let new: Vec<[u8; 3]> = rx.try_iter().map(|(_, m)| m).collect();
            if rt.beat > 0.52 {
                held += new.len();
            }
            got.extend(new);
        }
        let bends: Vec<i32> = got.iter().filter(|m| m[0] == 0xE2).map(|m| (((m[2] as i32) << 7) | m[1] as i32) - 8192).collect();
        assert!(got.contains(&[0xB2, 6, 12]), "the bend range first");
        assert!(bends.len() > 20 && bends.windows(2).all(|w| w[1] > w[0]), "a rise, each step once: {bends:?}");
        assert!((bends[bends.len() - 1] - 4_096).abs() <= 8, "half of it with MPE Control at 50 %: {bends:?}");
        assert_eq!(held, 0, "nothing while the bend is held (an instrument beside it: {beside})");
        rt.render(4_800);
        let end: Vec<[u8; 3]> = rx.try_iter().map(|(_, m)| m).collect();
        assert!(end.contains(&[0xE2, 0, 64]) && end.contains(&[0xB2, 6, 2]), "back at rest after the note: {end:?}");
    }
}

/// A track sent to another synth while it bends a note: the one left is put back at rest with its usual
/// bend range, and the new one told the wide range before its first bend - by MIDI To and by an External
/// Instrument, to another port or channel (#1755). So is the one left when the External Instrument is
/// switched off and when the track is deleted, its note let go.
#[test]
fn a_bent_note_sent_elsewhere_leaves_its_synth_at_rest() {
    for inst in [false, true] {
        for to in ["port", "channel", "nowhere", "deleted"] {
            let mut s = Song::empty();
            let (mut rt, uid, rx) = outside(inst, &mut s);
            s.add_track(TrackKind::Midi, 1);
            let mut n = crate::model::Note { pitch: 60, start: 0.0, len: 4.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
            n.expr.n[0] = 2;
            (n.expr.pts[0][0], n.expr.pts[0][1]) = ([0.0, 2.0], [1.0, 9.0]);
            let mut c = Clip::midi("c", [0, 0, 0], 4.0);
            c.notes = vec![n];
            s.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
            s.fix();
            rt.sync(&s);
            rt.back_to_arrangement();
            rt.play();
            let mut before: Sent = vec![];
            while rt.beat < 1.5 {
                rt.render(64);
                before.extend(rx.try_iter());
            }
            let what = format!("External Instrument {inst}, to {to}");
            assert!(before.contains(&(1, [0xB2, 6, 12])) && before.iter().any(|(p, m)| *p == 1 && m[0] == 0xE2), "{what}: {before:?}");
            let new = match (to, inst) {
                ("port", false) => { s.tracks[0].output = "Synth A".into(); Some((0, 2)) }
                ("port", true) => { s.tracks[0].devices[0].set("port", 0.0); Some((0, 2)) }
                ("channel", false) => { s.tracks[0].out_ch = 5; Some((1, 5)) }
                ("channel", true) => { s.tracks[0].devices[0].set("channel", 5.0); Some((1, 5)) }
                ("nowhere", false) => { s.tracks[0].output.clear(); None }
                ("nowhere", true) => { s.tracks[0].devices[0].on = false; None }
                _ => { s.tracks.remove(0); None }
            };
            rt.sync(&s);
            assert_eq!(rt.tracks.contains_key(&uid), to != "deleted");
            let mut after: Sent = vec![];
            while rt.beat < 2.5 {
                rt.render(64);
                after.extend(rx.try_iter());
            }
            let old: Vec<[u8; 3]> = after.iter().filter(|(p, m)| *p == 1 && m[0] & 0xF == 2).map(|x| x.1).collect();
            let bends = |l: &[[u8; 3]]| l.iter().filter(|m| m[0] & 0xF0 == 0xE0).copied().collect::<Vec<_>>();
            assert_eq!(bends(&old), [[0xE2, 0, 64]], "{what}: back in the middle, and no more: {old:?}");
            assert!(old.contains(&[0xB2, 6, 2]), "{what}: {old:?}");
            // (on another port or channel the note goes on where it began, until it ends)
            let let_go = old.iter().any(|m| (m[0] == 0x82 || (m[0] == 0x92 && m[2] == 0)) && m[1] == 60);
            assert_eq!(let_go, new.is_none(), "{what}: {old:?}");
            if let Some((port, ch)) = new {
                let got: Vec<[u8; 3]> = after.iter().filter(|(p, m)| *p == port && m[0] & 0xF == ch).map(|x| x.1).collect();
                let wide = got.iter().position(|m| *m == [0xB0 | ch, 6, 12]).unwrap_or_else(|| panic!("{what}: {got:?}"));
                let first = got.iter().position(|m| m[0] == 0xE0 | ch).expect("bends");
                assert!(wide < first && bends(&got).len() > 10, "{what}: {got:?}");
                assert!(!got.contains(&[0xB0 | ch, 6, 2]), "{what}: {got:?}");
            }
        }
    }
}

/// Chase MIDI Notes: a long note from before the loop sounds on every pass; one that starts on the
/// loop's first beat starts once a pass (#1331).
#[test]
fn a_note_from_before_the_loop_sounds_on_every_pass() {
    for chase in [true, false] {
        let mut s = super::cycle14_tests::set(1);
        // (a loop whose end doesn't fall on a block's)
        s.tempo = 121.0;
        let c = super::cycle14_tests::clip("c", &[(60, 0.0, 16.0), (64, 4.0, 1.0), (67, 0.0, 4.0)], 16.0);
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 16.0, c)];
        (s.loop_on, s.loop_start, s.loop_len) = (true, 4.0, 4.0);
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new(&s, SR);
        rt.chase = chase;
        let log: Arc<std::sync::Mutex<Vec<(usize, u8)>>> = Default::default();
        rt.tracks.get_mut(&uid).unwrap().devs[0].plugin = Box::new(Times(log.clone(), 0));
        rt.locate(4.0);
        rt.play();
        // (three passes and a half)
        out(&mut rt, (3.5 * 4.0 * 60.0 / 121.0 * 48_000.0) as usize);
        let of = |p: u8| log.lock().unwrap().iter().filter(|e| e.1 == p).count();
        assert_eq!((of(60), of(64), of(67)), (if chase { 4 } else { 0 }, 4, 0), "Chase on: {chase}: {:?}", log.lock().unwrap());
    }
}

/// Playing from inside a note does with its Chance and Velocity Range what playing from its start
/// does (#1332).
#[test]
fn a_chased_note_keeps_its_chance_and_velocity() {
    /// An instrument that writes down the velocities it is given.
    struct Vels(Arc<std::sync::Mutex<Vec<u8>>>);
    impl Plugin for Vels {
        stub_basics!(&crate::inst::DUO_INFO);
        fn reset(&mut self) {}
        fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
        fn note_on(&mut self, _: usize, _: u8, vel: u8) {
            self.0.lock().unwrap().push(vel);
        }
        fn note_off(&mut self, _: usize, _: u8) {}
    }
    let mut heard = [0; 3];
    for (prob, dev) in [(0.0, 0), (0.5, 0), (1.0, 40)] {
        for pitch in 40..60u8 {
            let play = |from: f64| -> Vec<u8> {
                let mut s = super::cycle14_tests::set(1);
                let mut c = Clip::midi("c", [0, 0, 0], 4.0);
                c.notes = vec![crate::model::Note { pitch, start: 0.0, len: 4.0, vel: 60, prob, vel_dev: dev, expr: Default::default(), off: false }];
                s.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
                s.fix();
                let mut rt = Rt::new(&s, SR);
                rt.chase = true;
                let log: Arc<std::sync::Mutex<Vec<u8>>> = Default::default();
                rt.tracks.get_mut(&s.tracks[0].uid).unwrap().devs[0].plugin = Box::new(Vels(log.clone()));
                rt.locate(from);
                rt.play();
                out(&mut rt, 640);
                std::mem::take(&mut *log.lock().unwrap())
            };
            let (start, inside) = (play(0.0), play(1.0));
            assert_eq!(start, inside, "chance {prob}, range {dev}, pitch {pitch}: from its start, and from a beat into it");
            heard[if prob == 0.0 { 0 } else if prob < 1.0 { 1 } else { 2 }] += start.iter().filter(|v| dev == 0 || **v != 60).count();
        }
    }
    assert!(heard[0] == 0 && (1..20).contains(&heard[1]) && heard[2] > 0, "never, sometimes, at other velocities: {heard:?}");
}

/// Hardware on the MIDI clock is told to stop when the output comes back at another rate, when the
/// audio engine is turned off and when its Sync box is unticked; one ticked while it plays is told
/// where the playhead is and goes on in step; ports that come and go leave the others alone
/// (#1333, #1336).
#[test]
fn what_follows_the_clock_is_always_told() {
    let started = |ticked: &[&str]| {
        let mut app = App::for_tests();
        app.song = steady(1);
        app.changed();
        app.finish_edit();
        let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
        app.midi_out_ports = ["A", "B", "C"].map(String::from).to_vec();
        app.prefs.clock_out = ticked.iter().map(|s| s.to_string()).collect();
        {
            let mut rt = app.engine.lock();
            rt.midi_out = Some(tx);
            rt.out_ports = app.midi_out_ports.clone();
        }
        app.apply_clock_ports();
        app.play();
        (app, rx)
    };
    let run = |app: &App, until: f64| {
        let mut rt = app.engine.lock();
        rt.sr = SR;
        while rt.beat < until {
            rt.render(64);
        }
    };
    let words = |rx: &std::sync::mpsc::Receiver<crate::midi_out::OutMsg>| rx.try_iter().filter(|(_, m)| m[0] >= 0xF0).map(|(p, m)| (p, m[0])).collect::<Vec<_>>();
    // another rate; and the engine off, no block played after it
    for off in [false, true] {
        let (mut app, rx) = started(&["B"]);
        run(&app, 1.0);
        words(&rx);
        if off { app.audio_off() } else { app.engine.lock().rebuild_at(44_100.0) }
        assert_eq!(words(&rx), [(1, 0xFC)], "engine off: {off}");
        app.engine.lock().render(64);
        assert_eq!(words(&rx), [], "told once (engine off: {off})");
    }
    // B unticked, then ticked again at beat 2.3: sixteenth 9, and the ticks since
    let (mut app, rx) = started(&["A", "B"]);
    run(&app, 1.0);
    words(&rx);
    app.prefs.clock_out.retain(|p| p != "B");
    app.apply_clock_ports();
    assert_eq!(words(&rx), [(1, 0xFC)]);
    run(&app, 2.3);
    assert!(words(&rx).iter().all(|(p, m)| (*p, *m) == (0, 0xF8)), "only A's ticks");
    app.prefs.clock_out.push("B".into());
    app.apply_clock_ports();
    let all: Vec<_> = rx.try_iter().collect();
    assert_eq!(all[..2], [(1, [0xF2, 9, 0]), (1, [0xFB, 0, 0])], "{all:?}");
    run(&app, 2.5);
    let all: Vec<_> = all.into_iter().chain(rx.try_iter()).collect();
    // (to the tick of beat 2.5 itself, 6 from the sixteenth at 2.25: its own and 6 more)
    let ticks = |p| all.iter().filter(|(q, m)| *q == p && m[0] == 0xF8).count();
    assert!((6..=7).contains(&ticks(1)) && ticks(0) <= 5, "{} on B, {} on A", ticks(1), ticks(0));
    // A gone: B and C move up a place in the list, B still the one with the clock and told nothing
    let (mut app, rx) = started(&["B"]);
    run(&app, 1.0);
    words(&rx);
    app.set_midi_out_ports(vec!["B".into(), "C".into()]);
    assert_eq!(app.engine.lock().clock_ports, [0]);
    assert_eq!(words(&rx), []);
    run(&app, 1.5);
    assert!(words(&rx).iter().all(|w| *w == (0, 0xF8)));
}

/// The setup a sound card is opened with: the default's channels, and a format that can be played
/// and recorded here (#1334, #1335).
#[test]
fn a_sound_card_is_opened_as_it_can_be() {
    use cpal::{SampleFormat::*, SupportedBufferSize::Unknown, SupportedStreamConfigRange as Range};
    let r = |ch, lo, hi, f| Range::new(ch, lo, hi, Unknown, f);
    // (the default; what it offers; the rate wanted; what is opened)
    let stereo = [r(1, 44_100, 44_100, I16), r(2, 44_100, 44_100, I16), r(1, 48_000, 48_000, I32), r(2, 48_000, 48_000, I32)];
    let cases: Vec<(_, Vec<Range>, _, _)> = vec![
        // the finding's: a stereo input at 48 kHz, wanted at 44.1, where it offers 1 or 2 channels
        ((2, 48_000, I32), stereo.to_vec(), Some(44_100), (2, 44_100, I16)),
        // only mono at the wanted rate: stereo, converted
        ((2, 48_000, I32), vec![r(1, 44_100, 44_100, I32), r(2, 48_000, 48_000, I32)], Some(44_100), (2, 48_000, I32)),
        // an 8-bit format before a better one, and one that can't be used at all
        ((2, 48_000, F32), vec![r(2, 44_100, 44_100, DsdU8), r(2, 44_100, 44_100, U8), r(2, 44_100, 44_100, I24)], Some(44_100), (2, 44_100, I24)),
        // the default's own format first
        ((2, 48_000, I16), vec![r(2, 8_000, 96_000, F32), r(2, 8_000, 96_000, I16)], Some(44_100), (2, 44_100, I16)),
        // the default as it is: nothing asked for, or already there
        ((2, 48_000, I24), vec![], None, (2, 48_000, I24)),
        ((1, 44_100, F64), stereo.to_vec(), Some(44_100), (1, 44_100, F64)),
        // a default that can't be used: the best of the others
        ((2, 48_000, I64), vec![r(1, 48_000, 48_000, F32), r(2, 48_000, 48_000, I16), r(2, 48_000, 48_000, I24)], None, (2, 48_000, I24)),
        ((2, 48_000, DsdU32), vec![r(1, 48_000, 48_000, I16)], None, (1, 48_000, I16)),
        ((2, 48_000, DsdU32), vec![r(2, 88_200, 96_000, I16)], None, (2, 88_200, I16)),
    ];
    for ((ch, sr, f), offered, rate, want) in cases {
        let got = stream_config(r(ch, sr, sr, f).with_sample_rate(sr), || offered.clone(), rate);
        assert_eq!((got.channels(), got.sample_rate(), got.sample_format()), want, "{ch} channels of {f} at {sr}, wanted at {rate:?}");
    }
    // each of them is played and recorded: half scale there and back
    for f in FORMATS {
        let back = with_format!(f, T => {
            assert_eq!(<T as cpal::SizedSample>::FORMAT, f);
            let x: T = cpal::Sample::from_sample(0.5f32);
            <f32 as cpal::Sample>::from_sample(x)
        }, other => panic!("{other} isn't opened"));
        assert!((back - 0.5).abs() < 0.01, "{f}: {back}");
    }
}

/// Channel EQ's Low Cut switched on, off and on again while a steady level plays, by its knob or an
/// envelope: no jump, and nothing left over from the last time (#1339).
#[test]
fn low_cut_switches_without_a_click() {
    let mut s = steady(1);
    let mut d = s.device("channel_eq").unwrap();
    d.set("low_cut", 0.0);
    let dev = d.uid;
    s.tracks[0].devices = vec![d];
    let mut c = s.tracks[0].slots[0].take().unwrap();
    c.gain_db = 0.0;
    s.tracks[0].arrangement.push(ArrClip::new(0.0, 8.0, c));
    let mut drawn = s.clone();
    let at = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
    drawn.tracks[0].auto = vec![AutoLane { target: AutoTarget::Device { dev, param: 0 }, points: vec![at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(1.01, 1.0), at(1.01, 0.0), at(2.0, 0.0), at(2.0, 1.0)], unlinked: 0.0 }];
    for by_hand in [true, false] {
        let mut rt = Rt::new(if by_hand { &s } else { &drawn }, SR);
        rt.play();
        let mut v = vec![];
        // (off, on for a moment only so its filter is full of sound, off, on)
        for (on, frames) in [(0.0, 24_000), (1.0, 256), (0.0, 24_000), (1.0, 24_000)] {
            if by_hand {
                s.tracks[0].devices[0].set("low_cut", on);
                rt.sync(&s);
            }
            v.extend(out(&mut rt, frames));
        }
        let jump = (4_000..v.len()).map(|i| (i, (v[i] - v[i - 1]).abs())).fold((0, 0.0), |m, x| if x.1 > m.1 { x } else { m });
        assert!(jump.1 < 0.012, "by hand: {by_hand}: a jump of {} at {}", jump.1, jump.0);
        assert!((v[46_000] - 0.5).abs() < 0.01, "off: the level is through");
        assert!(v[v.len() - 64..].iter().all(|x| x.abs() < 0.01), "on: it is gone");
    }
}

/// Any and Other pick at random: over some bars each clip they can go to follows each other one
/// - Any the one playing too, Other never (#1420).
#[test]
fn any_and_other_go_to_every_clip() {
    for (action, n) in [(FollowAction::Any, 4), (FollowAction::Any, 2), (FollowAction::Other, 3), (FollowAction::Other, 5)] {
        let mut s = Song::empty();
        s.tempo = 960.0;
        s.scenes.resize(n, s.scenes[0].clone());
        let t = s.add_track(TrackKind::Midi, 0);
        s.fix();
        for slot in 0..n {
            let mut c = Clip::midi("c", [0, 0, 0], 4.0);
            (c.looping, c.follow_action) = (true, action);
            s.tracks[t].slots[slot] = Some(c);
        }
        s.fix();
        let uid = s.tracks[t].uid;
        let mut rt = Rt::new_offline(&s, 8_000.0);
        rt.play();
        rt.launch(uid, 0);
        // (a bar is 2,000 frames)
        rt.render(1_000);
        let mut went = std::collections::BTreeSet::new();
        let mut last = rt.tracks[&uid].playing.expect("the first clip").slot;
        for _ in 0..150 {
            rt.render(2_000);
            let now = rt.tracks[&uid].playing.expect("a clip plays").slot;
            went.insert((last, now));
            last = now;
        }
        let all = if action == FollowAction::Any { n * n } else { n * (n - 1) };
        assert_eq!(went.len(), all, "{action:?} with {n} clips: {went:?}");
        assert!(action == FollowAction::Any || went.iter().all(|(a, b)| a != b), "{went:?}");
    }
}

/// Every sound card format gets a sample at full scale and past it as its largest number, on the
/// side it is on: in 24 bits +1 came out as the smallest one (#1422).
#[test]
fn full_scale_stays_on_its_side_in_every_format() {
    assert_eq!((card_sample::<cpal::I24>(1.0).inner(), card_sample::<cpal::I24>(1.7).inner()), (0x7F_FFFF, 0x7F_FFFF));
    assert_eq!((card_sample::<cpal::I24>(-1.0).inner(), card_sample::<cpal::I24>(-3.0).inner()), (-0x80_0000, -0x80_0000));
    assert_eq!((card_sample::<cpal::U24>(1.0).inner(), card_sample::<cpal::U24>(-1.0).inner()), (0xFF_FFFF, 0));
    fn both<T: cpal::Sample + cpal::FromSample<f32>>() -> [f32; 4]
    where
        f32: cpal::FromSample<T>,
    {
        [1.0, 2.5, -1.0, -2.5].map(|v| <f32 as cpal::Sample>::from_sample(card_sample::<T>(v)))
    }
    for f in FORMATS {
        let v: [f32; 4] = with_format!(f, T => both::<T>(), _ => unreachable!());
        assert!(v[0] > 0.98 && v[1] > 0.98 && v[2] < -0.98 && v[3] < -0.98, "{f:?}: {v:?}");
        assert!(v.iter().all(|v| v.abs() <= 1.0), "{f:?}: {v:?}");
    }
    // (and what goes to the card goes through it)
    let engine = crate::test_dir::repo_text("src/engine.rs").expect("the engine");
    assert!(engine.contains(concat!("*smp = card_", "sample(v);")));
}

/// In a 5.1 Set a track monitoring Main (or Resampling) gets the tracks with a Surround Panner too,
/// as the stereo fold-down has them (#1426).
#[test]
fn resampling_hears_the_surround_tracks() {
    for from in ["Resampling", "Main"] {
        for (x, y) in [(-94.0, -34.0), (0.0, 100.0)] {
            let mut s = steady(2);
            s.surround = true;
            for t in &mut s.tracks {
                t.slots.iter_mut().for_each(|c| *c = None);
                t.sends.iter_mut().for_each(|v| *v = 0.0);
            }
            let clip = steady(1).tracks[0].slots[0].clone().unwrap();
            s.tracks[0].arrangement = vec![ArrClip::new(0.0, 16.0, clip)];
            let mut pan = s.device("surround_panner").unwrap();
            pan.set("x", x);
            pan.set("y", y);
            s.tracks[0].devices = vec![pan];
            s.master.volume_db = -6.0;
            // (the monitoring track out of a pair of its own, not into Main again)
            (s.tracks[1].input, s.tracks[1].monitor) = (from.into(), 0);
            (s.tracks[1].output, s.tracks[1].out_ch) = (EXT_OUT.into(), 1);
            s.fix();
            let mut rt = Rt::new(&s, SR);
            rt.play();
            let heard = out(&mut rt, 24_000).last().unwrap().abs();
            let took = rt.ext_out[rt.ext_out.len() - EXT_CH + 2].abs();
            assert!(heard > 0.02, "{from}, {x} {y}: it plays");
            assert!((took - heard).abs() < 0.002, "{from}, {x} {y}: heard {took} of {heard}");
        }
    }
}

/// A group's stem has what the group plays: a track muted inside it, or a whole group in it, stays
/// out; a muted track's own stem has its sound (#1427).
#[test]
fn a_groups_stem_keeps_its_mutes() {
    let mut s = steady(3);
    let clip = s.tracks[0].slots[0].clone().unwrap();
    for t in &mut s.tracks {
        t.arrangement = vec![ArrClip::new(0.0, 4.0, clip.clone())];
    }
    let uids: Vec<u64> = s.tracks.iter().map(|t| t.uid).collect();
    let g = s.group_tracks(&[0, 1, 2]).unwrap();
    let guid = s.tracks[g].uid;
    let at = |s: &Song, u: u64| s.tracks.iter().position(|t| t.uid == u).unwrap();
    let inner = [at(&s, uids[1]), at(&s, uids[2])];
    let inner = s.group_tracks(&inner).unwrap();
    s.fix();
    let level = |s: &Song, of: usize| {
        let mut rt = Rt::new_offline(&stem_song(s, of), SR);
        rt.back_to_arrangement();
        rt.play();
        let v = out(&mut rt, 9_600);
        v[v.len() - 1].abs()
    };
    let group = at(&s, guid);
    let one = level(&s, at(&s, uids[0]));
    assert!(one > 0.1 && (level(&s, group) - 3.0 * one).abs() < 0.01, "all three: {} of {one}", level(&s, group));
    let mut m = s.clone();
    let k = at(&m, uids[0]);
    m.tracks[k].mute = true;
    assert!((level(&m, group) - 2.0 * one).abs() < 0.01, "without the muted one: {}", level(&m, group));
    assert!((level(&m, k) - one).abs() < 0.01, "its own stem: {}", level(&m, k));
    let mut m = s.clone();
    m.tracks[inner].mute = true;
    assert!((level(&m, group) - one).abs() < 0.01, "without the muted group: {}", level(&m, group));
}

/// A synced LFO, a Shaper and the timed MIDI effects - on the track and in a rack - on "1 Bar" keep
/// to the bars of a Set in 3/4, wherever the session clock stands (#1448).
#[test]
fn modulators_and_midi_effects_keep_to_the_bar() {
    for (kind, set) in [("mod_lfo", &[("shape", 4.0), ("sync", 1.0)][..]), ("mod_shaper", &[("shape", 0.0), ("trigger", 0.0)][..])] {
        let mut s = steady(1);
        (s.sig_num, s.sig_den) = (3, 4);
        let mut m = s.device(kind).unwrap();
        for (id, v) in set.iter().chain(&[("sync_rate", 11.0), ("depth", 40.0)]) {
            m.set(id, *v);
        }
        let gain = s.device("stereo_utility").unwrap();
        m.mod_target = Some((gain.uid, 0));
        let c = s.tracks[0].slots[0].take().unwrap();
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 24.0, c)];
        s.tracks[0].devices = vec![m, gain];
        s.fix();
        let played = |clock: f64| {
            let mut rt = Rt::new_offline(&s, SR);
            rt.back_to_arrangement();
            rt.clock = clock;
            rt.beat = 0.0;
            rt.playing = true;
            out(&mut rt, 12 * 24_000)
        };
        // (the playhead moved: the session clock is one beat off it)
        let (y, unmoved) = (played(1.0), played(0.0));
        // the same in every bar, and not in every four beats
        let at = |beat: f64| y[(beat * 24_000.0) as usize + 1_000];
        let places: Vec<f64> = (0..12).map(|k| k as f64 * 0.25).collect();
        let off = |bar: f64| largest(places.iter().map(|p| at(p + bar) - at(*p)));
        assert!(off(3.0) < 0.02 && off(6.0) < 0.02, "{kind}: bars differ by {} and {}", off(3.0), off(6.0));
        assert!(off(4.0) > 0.05, "{kind} moves the level: {}", off(4.0));
        let moved = largest(y.iter().zip(&unmoved).map(|(a, b)| a - b));
        assert!(moved < 1e-6, "{kind} is at another place in the bar once the playhead was moved: {moved}");
    }
    // Note Repeat, a rack's too: a held key again on each bar
    for racked in [false, true] {
        let mut s = super::cycle14_tests::set(1);
        (s.sig_num, s.sig_den) = (3, 4);
        let mut rep = s.device("midi_repeat").unwrap();
        rep.set("rate", 11.0);
        let first = if racked {
            let mut rack = s.device("rack").unwrap();
            rack.chains = vec![Chain { devices: vec![rep], ..Default::default() }];
            rack
        } else {
            rep
        };
        s.tracks[0].devices.insert(0, first);
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 12.0, super::cycle14_tests::clip("held", &[(60, 0.0, 11.0)], 12.0))];
        s.fix();
        let mut rt = Rt::new_offline(&s, SR);
        rt.back_to_arrangement();
        rt.beat = 0.0;
        rt.playing = true;
        let mut starts = vec![];
        while rt.beat < 10.0 {
            let at = rt.beat;
            rt.render(64);
            if rt.tracks.values().any(|t| t.events.iter().any(|e| e.on)) {
                starts.push((at * 10.0).round() / 10.0);
            }
        }
        assert_eq!(starts, [0.0, 3.0, 6.0, 9.0], "in a rack: {racked}");
    }
}

/// Whatever way playing goes on after the tempo was changed by hand, an audio clip plays from the
/// place in its sound that belongs to where it goes on, as one started there does: after Stop and
/// Continue it went on where it had stopped at the old tempo, 2 s too early (#1504).
#[test]
fn playing_on_after_a_tempo_change_starts_from_the_right_place() {
    const BEFORE: usize = 48_000 * 2;
    let n = 48_000 * 40;
    /// What happens between playing at 120 BPM and playing on at 60.
    type Way = (&'static str, fn(&mut Rt, &Song, u64));
    let ways: [Way; 9] = [
        ("Stop and Continue at once", |rt, slow, _| {
            let at = rt.beat;
            rt.stop();
            rt.sync(slow);
            rt.beat = at;
            rt.play();
        }),
        ("Stop and Continue later", |rt, slow, _| {
            let at = rt.beat;
            rt.stop();
            rt.sync(slow);
            out(rt, 6_400);
            rt.beat = at;
            rt.play();
        }),
        ("away and back", |rt, slow, _| {
            let at = rt.beat;
            rt.locate(200.0);
            rt.sync(slow);
            out(rt, 6_400);
            rt.locate(at);
        }),
        ("round the loop", |rt, slow, _| {
            let mut s = slow.clone();
            (s.loop_on, s.loop_start, s.loop_len) = (true, 1.0, rt.beat - 1.0);
            rt.sync(&s);
            rt.render(64);
            assert!(rt.beat < 1.1, "{}", rt.beat);
        }),
        ("a Session clip and Back to Arrangement", |rt, slow, uid| {
            rt.launch(uid, 1);
            out(rt, 6_400);
            rt.sync(slow);
            out(rt, 6_400);
            rt.back_to_arrangement();
        }),
        ("the output at another rate", |rt, slow, _| {
            let at = rt.beat;
            rt.rebuild_at(44_100.0);
            rt.sync(slow);
            rt.beat = at;
            rt.play();
        }),
        ("a Legato launch there and back", |rt, slow, uid| {
            // (from beat 4 of the clip to the other, and back to its beat 4 a round later)
            rt.launch(uid, 1);
            rt.render(64);
            rt.sync(slow);
            while rt.clock < 12.0 - 1e-9 {
                rt.render(64);
            }
            rt.launch(uid, 0);
        }),
        ("stopped and launched again", |rt, slow, uid| {
            rt.stop_track(uid);
            out(rt, 6_400);
            rt.sync(slow);
            rt.launch(uid, 0);
        }),
        ("Stop, Play and the clip kept ready", |rt, slow, _| {
            rt.stop();
            rt.sync(slow);
            rt.beat = 0.0;
            rt.play();
        }),
    ];
    for warped in [false, true] {
        let ch: Vec<f32> = (0..n).map(|i| if warped { (i as f32 / SR * 80.0 * std::f32::consts::TAU).sin() * 0.5 } else { i as f32 / n as f32 }).collect();
        let data = Arc::new(AudioData::new(SR, vec![ch]));
        let mut s = steady(1);
        let mut c = Clip::midi("a", [0, 0, 0], 8.0);
        c.audio = Some(AudioRef { path: "a.wav".into(), data: Some(data) });
        (c.looping, c.legato, c.warp, c.warp_bpm, c.warp_mode) = (true, true, warped, 110.0, 1);
        s.tracks[0].slots[0] = Some(c.clone());
        s.tracks[0].slots[1].as_mut().unwrap().legato = true;
        c.looping = false;
        (c.length, c.end_marker) = (64.0, 64.0);
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 64.0, c)];
        s.quant = 0.0;
        s.fix();
        let mut slow = s.clone();
        slow.tempo = 60.0;
        let uid = s.tracks[0].uid;
        for (k, (way, on)) in ways.iter().enumerate() {
            let session = k >= 6;
            let mut rt = Rt::new_offline(&s, SR);
            if session {
                rt.launch(uid, 0);
            } else {
                rt.play();
            }
            out(&mut rt, BEFORE);
            on(&mut rt, &slow, uid);
            // an engine started there at the tempo it is now
            let mut other = Rt::new_offline(&slow, rt.sr);
            (other.beat, other.clock) = (rt.beat, rt.clock);
            if session {
                other.launch(uid, 0);
                rt.render(64);
                other.render(64);
            } else {
                other.play();
            }
            let (got, want) = (out(&mut rt, 24_000), out(&mut other, 24_000));
            assert!(want.iter().any(|v| v.abs() > 1e-3), "{way}: something is heard");
            let off = worst_difference(&got, &want);
            assert!(off < 1e-3, "warped {warped}, {way}: {off} off, {} not {}", got[0], want[0]);
        }
    }
}

/// Stopped and started by the outside clock it follows, its tempo another one meanwhile, a clip goes on
/// from the right place too (#1504).
#[test]
fn an_outside_clock_continues_from_the_right_place() {
    let n = 48_000 * 40;
    let mut app = App::for_tests();
    app.ext_sync = true;
    app.song = steady(1);
    let mut c = Clip::midi("a", [0, 0, 0], 64.0);
    c.audio = Some(AudioRef { path: "a.wav".into(), data: Some(Arc::new(AudioData::new(SR, vec![(0..n).map(|i| i as f32 / n as f32).collect()]))) });
    c.looping = false;
    app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 64.0, c)];
    app.song.fix();
    app.finish_edit();
    app.engine.lock().rebuild_at(SR);
    app.engine.sync_song(&app.song);
    let mut now = 1_000_000u64;
    let mut ticks = |app: &mut App, bpm: f64| {
        for _ in 0..97 {
            now += (60_000_000.0 / bpm / 24.0) as u64;
            app.follow_clock(0, [0xF8, 0, 0], now, now);
        }
        now
    };
    let at = ticks(&mut app, 120.0);
    app.follow_clock(0, [0xFA, 0, 0], at, at);
    assert!(app.engine.lock().playing, "Start plays");
    let before = out(&mut app.engine.lock(), 96_000);
    app.follow_clock(0, [0xFC, 0, 0], at, at);
    let at = ticks(&mut app, 60.0);
    assert!((app.song.tempo - 60.0).abs() < 0.5, "{}", app.song.tempo);
    app.follow_clock(0, [0xFB, 0, 0], at, at);
    let mut rt = app.engine.lock();
    let beat = rt.beat;
    let after = out(&mut rt, 6_400);
    // (2 s in after 4 beats at 120; those 4 beats are 4 s at 60)
    let secs = after[0] / before[48_000];
    assert!((beat - 4.0).abs() < 0.01 && (secs - 4.0).abs() < 0.05, "from beat {beat}: {secs} s into the sound");
}

/// Warp switched on while the clip plays: its grains begin there, none from the start of the sound
/// (#1504).
#[test]
fn warp_switched_on_while_it_plays_is_heard_whole() {
    let n = 48_000 * 40;
    let mut s = steady(1);
    let mut c = Clip::midi("a", [0, 0, 0], 64.0);
    c.audio = Some(AudioRef { path: "a.wav".into(), data: Some(Arc::new(AudioData::new(SR, vec![(0..n).map(|i| 0.2 + 0.5 * i as f32 / n as f32).collect()]))) });
    c.looping = false;
    s.tracks[0].arrangement = vec![ArrClip::new(0.0, 64.0, c)];
    s.fix();
    let mut rt = Rt::new_offline(&s, SR);
    rt.play();
    let was = *out(&mut rt, 48_000 * 10).last().unwrap();
    let c = &mut s.tracks[0].arrangement[0].clip;
    (c.warp, c.warp_bpm, c.warp_mode) = (true, 110.0, 1);
    rt.sync(&s);
    let low = out(&mut rt, 9_600).into_iter().fold(f32::MAX, f32::min);
    assert!(low > was * 0.95, "down to {low} from {was}");
}

/// The place that is heard lies Delay Compensation's wait behind the transport, back round the loop
/// and before a jump too, and at the tempo it had there; a count-in is over when its end is heard
/// (#1506, #1572). Without a wait it is the transport's own, to the last bit.
#[test]
fn the_place_heard_is_the_wait_behind() {
    // (a second track 250 ms early: half a beat at 120)
    let set = |early: f32| {
        let mut s = steady(2);
        s.tracks[1].delay_ms = -early;
        s.fix();
        s
    };
    let to = |rt: &mut Rt, clock: f64| {
        while rt.clock < clock - 1e-9 {
            rt.render(64);
        }
        rt.heard()
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.004, "{a}, not {b}");
    let mut rt = Rt::new_offline(&set(0.0), SR);
    rt.play();
    let h = to(&mut rt, 3.3);
    assert_eq!((h.beat, h.clock, h.wait), (rt.beat, rt.clock, 0.0));

    let mut s = set(250.0);
    (s.loop_on, s.loop_start, s.loop_len) = (true, 0.0, 4.0);
    let mut rt = Rt::new_offline(&s, SR);
    rt.play();
    assert_eq!(to(&mut rt, 0.2).beat, 0.0, "nothing heard yet");
    near(to(&mut rt, 2.0).beat, 1.5);
    let h = to(&mut rt, 4.25);
    near(rt.beat, 0.25);
    near(h.beat, 3.75);
    near(h.clock, 3.75);
    near(to(&mut rt, 4.75).beat, 0.25);
    rt.locate(2.0);
    near(to(&mut rt, 5.0).beat, 0.5);
    near(to(&mut rt, 5.5).beat, 2.25);
    // (half as fast from here on: a quarter of a second at each tempo is still to come)
    s.tempo = 60.0;
    rt.sync(&s);
    near(to(&mut rt, 5.625).beat, 2.5);
    rt.stop();
    assert_eq!(rt.heard().beat, rt.beat);

    let mut rt = Rt::new_offline(&set(250.0), SR);
    (rt.beat, rt.count_in_end) = (-4.0, Some(0.0));
    rt.play();
    near(to(&mut rt, -2.0).wait, 2.5);
    let h = to(&mut rt, 0.25);
    assert_eq!(rt.count_in_end, None, "the engine is past it");
    near(h.beat, -0.25);
    near(h.wait, 0.25);
    assert_eq!(to(&mut rt, 0.75).wait, 0.0);
}

/// What is noted for that stays within its room, along a tempo that never stops changing either.
#[test]
fn knowing_what_is_heard_asks_for_no_memory() {
    let mut s = steady(1);
    let pts = (0..64).map(|k| AutoPoint { beat: k as f64, value: if k % 2 == 0 { 0.2 } else { 0.8 }, curve: 0.0 }).collect();
    s.master.auto = vec![AutoLane { target: AutoTarget::Tempo, points: pts, unlinked: 0.0 }];
    s.fix();
    let mut rt = Rt::new_offline(&s, SR);
    rt.play();
    out(&mut rt, 48_000);
    let room = rt.passed.capacity();
    out(&mut rt, 48_000 * 20);
    assert_eq!(rt.passed.capacity(), room, "within its room");
}
