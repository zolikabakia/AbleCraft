//! Tests of hosted plug-ins whose latency depends on their settings (src/engine/restart.rs, #1736),
//! with a stand-in plug-in that, like a CLAP one, counts a new latency from its next start.

use super::*;
use crate::model::{ArrClip, AutoLane, AutoPoint, AutoTarget};
use crate::plugins::stand_in::ahead;

const SR: f32 = 48_000.0;
/// A beat, and where in it each click lies.
const BEAT: usize = 24_000;
const AT: usize = 7_200;

/// Eight beats of clicks, one a beat, on two tracks: one of half the level through the plug-in with
/// its look-ahead at `look` (its patch, and not what its control shows), one without.
fn set(look: f32) -> Song {
    ahead::register();
    let mut s = Song::empty();
    s.tempo = 120.0;
    for (k, level) in [0.25, 0.5].into_iter().enumerate() {
        s.add_track(TrackKind::Audio, k);
        let mut wave = vec![0.0; BEAT * 8];
        for b in 0..8 {
            wave[b * BEAT + AT] = level;
        }
        let mut c = Clip::midi("clicks", [0, 0, 0], 8.0);
        c.audio = Some(AudioRef { path: "clicks.wav".into(), data: Some(Arc::new(AudioData::new(SR, vec![wave.clone(), wave]))) });
        s.tracks[k].arrangement = vec![ArrClip::new(0.0, 8.0, c)];
    }
    let mut d = s.device("stereo_utility").unwrap();
    (d.kind, d.params, d.state) = (ahead::ID.into(), vec![0.0], Some(ahead::patch(look)));
    s.tracks[0].devices = vec![d];
    s.fix();
    s
}

/// The clicks of `v`: the frame of each and its level, those that lie together as one.
fn clicks(v: &[f32]) -> Vec<(usize, f32)> {
    v.iter().enumerate().filter(|(_, x)| x.abs() > 0.05).map(|(i, x)| (i, *x)).collect()
}

/// Both tracks' clicks at the same moment, `late` after their place, from beat `from` to beat `to`.
#[track_caller]
fn together(v: &[f32], late: usize, from: usize, to: usize, what: &str) {
    let got: Vec<_> = clicks(v).into_iter().filter(|(i, _)| *i >= from * BEAT && *i < to * BEAT).collect();
    let places: Vec<_> = got.iter().map(|(i, _)| *i).collect();
    assert_eq!(places, (from..to).map(|b| b * BEAT + AT + late).collect::<Vec<_>>(), "{what}");
    let both = got[0].1;
    assert!(both > 0.6 && got.iter().all(|(_, x)| (x - both).abs() < 0.01), "{what}: both tracks in each: {got:?}");
}

fn play(rt: &mut Rt, frames: usize) -> Vec<f32> {
    let mut v = vec![];
    while v.len() < frames {
        let n = (frames - v.len()).min(480);
        rt.render(n);
        v.extend(rt.out.chunks(2).map(|f| f[0]));
    }
    v
}

fn started(mut rt: Rt) -> Rt {
    rt.back_to_arrangement();
    rt.play();
    rt
}

fn uid(s: &Song) -> u64 {
    s.tracks[0].devices[0].uid
}

/// The screen's frame: what it does for the engine, at `now` seconds.
fn frame(engine: &Mutex<Rt>, now: f64) {
    let readout = engine.lock().unwrap().readout.clone();
    answer(engine, &readout, now);
}

/// A saved patch's latency counts from the first block: played, exported, handed over from outside
/// the engine's lock, in a rack, and after the output changed its rate. Each started it once.
#[test]
fn a_saved_latency_counts_when_the_set_opens() {
    let mut s = set(480.0);
    let (n, mut rt) = ahead::starts(|| started(Rt::new(&s, SR)));
    assert_eq!(n, 1, "started once");
    together(&play(&mut rt, 2 * BEAT), 480, 0, 2, "played");
    let (n, mut rt) = ahead::starts(|| started(Rt::new_offline(&s, SR)));
    assert_eq!(n, 1);
    let data = render_until(&mut rt, 4.0, 4 * BEAT, 2, None).unwrap();
    together(&data.chunks(2).map(|f| f[0]).collect::<Vec<_>>(), 0, 0, 4, "exported");
    // the patch the plug-in has now, not the saved one, at the new rate
    let mut rt = Rt::new(&s, 44_100.0);
    assert!(rt.device_mut(uid(&s)).unwrap().plugin.load_state(&ahead::patch(960.0)));
    let (n, ()) = ahead::starts(|| rt.rebuild_at(SR));
    assert_eq!(n, 1);
    let heard = rt.readout.asks.lock().unwrap().clone();
    assert!(heard.len() == 1 && Arc::ptr_eq(&heard[0].1, rt.device_mut(uid(&s)).unwrap().asks.as_ref().unwrap()), "the new one is heard from");
    together(&play(&mut started(rt), 2 * BEAT), 960, 0, 2, "at a new rate");
    // in a rack, added to a Set that plays
    let d = s.tracks[0].devices.remove(0);
    let engine = Mutex::new(Rt::new(&s, SR));
    let mut rack = s.device("rack").unwrap();
    rack.chains = vec![crate::model::Chain { name: "A".into(), devices: vec![d], ..Default::default() }];
    s.tracks[0].devices = vec![rack];
    s.fix();
    let (n, ()) = ahead::starts(|| sync_song(&engine, &s));
    assert_eq!(n, 1);
    let mut rt = started(engine.into_inner().unwrap());
    together(&play(&mut rt, 2 * BEAT), 480, 0, 2, "in a rack");
    assert_eq!(rt.readout.asks.lock().unwrap().len(), 1, "heard from in a rack too");
}

/// The latency changed by a control while the Set plays: the plug-in asks for its restart from inside
/// its playing, gets it from the screen's next frame, and the block after has the waits and the room
/// for them: nothing is asked of the screen again. Down again likewise.
#[test]
fn a_latency_changed_while_playing_is_counted() {
    let mut s = set(0.0);
    let engine = Mutex::new(started(Rt::new(&s, SR)));
    together(&play(&mut engine.lock().unwrap(), BEAT), 0, 0, 1, "at first");
    {
        // (the least room every Set asks for once)
        let mut rt = engine.lock().unwrap();
        let want = rt.readout.lag_want.swap(0, Relaxed);
        rt.reserve_lag_room(want);
    }
    for (k, look) in [480.0, 2_400.0, 96.0].into_iter().enumerate() {
        s.tracks[0].devices[0].params[0] = look;
        sync_song(&engine, &s);
        play(&mut engine.lock().unwrap(), 960);
        let (n, ()) = ahead::starts(|| frame(&engine, k as f64));
        assert_eq!(n, 1, "to {look}");
        let mut rt = engine.lock().unwrap();
        let v = play(&mut rt, BEAT - 960);
        assert_eq!(rt.readout.lag_want.load(Relaxed), 0, "to {look}: the room was there");
        assert!(!rt.readout.pdc_want.load(Relaxed), "to {look}: the waits were there");
        let got = clicks(&v);
        let places: Vec<_> = got.iter().map(|c| c.0).collect();
        assert_eq!(places, [AT - 960 + look as usize], "to {look}: both tracks' clicks at once");
        assert!(got[0].1 > 0.6);
        // and nothing more to do
        drop(rt);
        assert_eq!(ahead::starts(|| (0..5).for_each(|i| frame(&engine, k as f64 + 0.5 + i as f64 * 0.01))).0, 0);
    }
}

/// A latency that was long, went, and comes back shorter finds room in the lines of what was added
/// meanwhile - a track, a rack's chain, a device with a sidechain, another return - and in those between
/// two returns: the block after the restart asks for no memory, nor does one where a device's own latency
/// rises without a restart (#1736).
#[test]
fn what_was_added_meanwhile_has_room_for_a_latency_that_comes_back() {
    for (on_return, restart) in [(false, true), (true, true), (false, false)] {
        let what = format!("on a return: {on_return}, by a restart: {restart}");
        let mut s = set(4_000.0);
        let plug = s.tracks[0].devices.remove(0);
        let d = plug.uid;
        fn home(s: &mut Song, on_return: bool) -> &mut Vec<Device> {
            if on_return { &mut s.returns[0].devices } else { &mut s.tracks[0].devices }
        }
        // (the returns' own devices would be heard beside it)
        s.returns.iter_mut().for_each(|r| r.devices.clear());
        home(&mut s, on_return).push(plug);
        s.tracks[1].sends = vec![0.5, 0.0];
        s.fix();
        let mut rt = started(Rt::new(&s, SR));
        rt.threads_here = 1;
        let engine = Mutex::new(rt);
        let mut now = 0.0;
        let mut look = |s: &mut Song, v: f32| {
            home(s, on_return)[0].params[0] = v;
            sync_song(&engine, s);
            play(&mut engine.lock().unwrap(), 960);
            now += 1.0;
            frame(&engine, now);
            let want = engine.lock().unwrap().readout.lag_want.load(Relaxed);
            (want, crate::alloc_count::count(|| engine.lock().unwrap().render(480)).0)
        };
        look(&mut s, 4_000.0);
        look(&mut s, 0.0);
        assert_eq!(engine.lock().unwrap().pdc_total, 0, "{what}: it went");
        // (added with no latency in the Set, and the first return sent on to the second)
        s.returns[0].sends = vec![0.0, 0.5];
        let k = s.tracks.len();
        let t = s.add_track(TrackKind::Audio, k);
        s.tracks[t].arrangement = s.tracks[1].arrangement.clone();
        let (mut rack, mut keyed) = (s.device("rack").unwrap(), s.device("compressor").unwrap());
        rack.chains = vec![crate::model::Chain { devices: vec![s.device("gain").unwrap()], ..Default::default() }, Default::default()];
        keyed.sidechain = Some(s.tracks[1].uid);
        s.tracks[t].devices = vec![rack, keyed];
        s.fix();
        sync_song(&engine, &s);
        play(&mut engine.lock().unwrap(), 2_400);
        let (steady, _, ()) = crate::alloc_count::count(|| engine.lock().unwrap().render(480));
        if restart {
            let (want, allocs) = look(&mut s, 2_400.0);
            assert_eq!((want, allocs), (0, steady), "{what}: the room was there");
        } else {
            // (as an effect's Lookahead: no sync, no restart)
            struct Later(Box<dyn Plugin>, usize);
            impl Plugin for Later {
                fn info(&self) -> &'static soundcraft_dsp::PluginInfo {
                    self.0.info()
                }
                fn prepare(&mut self, _: f32, _: usize, _: usize) {}
                fn reset(&mut self) {}
                fn set_param(&mut self, _: &str, _: f32) -> bool {
                    true
                }
                fn param(&self, id: &str) -> Option<f32> {
                    self.0.param(id)
                }
                fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
                fn latency(&self) -> usize {
                    self.1
                }
            }
            assert!(engine.lock().unwrap().put_plugin(d, Box::new(Later(crate::fx::create("gain").unwrap(), 2_400))));
            let mut rt = engine.lock().unwrap();
            for i in 0..4 {
                let (allocs, _, ()) = crate::alloc_count::count(|| rt.render(480));
                assert_eq!(allocs, steady, "{what}: block {i}");
                // (the screen's frame: `keep_lag_room`)
                rt.serve_pdc();
                let want = rt.readout.lag_want.swap(0, Relaxed);
                if want > rt.lag_room {
                    rt.reserve_lag_room(want);
                }
            }
        }
        assert_eq!(engine.lock().unwrap().pdc_total, 2_400, "{what}: and it counts");
    }
}

/// One that changes nothing of its latency is never started again, whatever it is told.
#[test]
fn a_plug_in_that_asks_for_nothing_is_left_alone() {
    let mut s = set(480.0);
    let engine = Mutex::new(started(Rt::new(&s, SR)));
    let (n, ()) = ahead::starts(|| {
        for k in 0..8u32 {
            let d = &mut s.tracks[0].devices[0];
            d.params[0] = 480.0;
            // (and another patch with the same latency)
            if k == 4 {
                (d.patch_no, d.state) = (d.patch_no + 1, Some(ahead::patch(480.0)));
            }
            s.tracks[1].volume_db = -(k as f32);
            sync_song(&engine, &s);
            play(&mut engine.lock().unwrap(), 480);
            frame(&engine, f64::from(k));
        }
    });
    assert_eq!(n, 0);
    assert_eq!(engine.lock().unwrap().pdc_total, 480);
}

/// Many requests in a row - a look-ahead dragged along - are one restart, and a plug-in that is never
/// content is started again only now and then, not with every frame.
#[test]
fn many_requests_are_one_restart() {
    let mut s = set(0.0);
    let engine = Mutex::new(started(Rt::new(&s, SR)));
    let ask = |s: &mut Song, look: f32| {
        s.tracks[0].devices[0].params[0] = look;
        sync_song(&engine, s);
        play(&mut engine.lock().unwrap(), 480);
    };
    for look in [100.0, 200.0, 300.0] {
        ask(&mut s, look);
    }
    assert_eq!(ahead::starts(|| frame(&engine, 10.0)).0, 1, "three at once");
    let (n, ()) = ahead::starts(|| {
        for k in 1..5 {
            ask(&mut s, 300.0 + k as f32 * 10.0);
            frame(&engine, 10.0 + f64::from(k) * 0.04);
        }
    });
    assert_eq!(n, 0, "too soon: they wait");
    assert_eq!(ahead::starts(|| frame(&engine, 10.3)).0, 1, "and are one restart then");
    play(&mut engine.lock().unwrap(), 480);
    assert_eq!(engine.lock().unwrap().pdc_total, 340, "the last one's");
    ask(&mut s, ahead::NEVER_CONTENT);
    let (n, ()) = ahead::starts(|| {
        for k in 0..100 {
            frame(&engine, 20.0 + f64::from(k) * 0.01);
            play(&mut engine.lock().unwrap(), 64);
        }
    });
    assert!((4..=6).contains(&n), "a second of it: {n}");
}

/// Another patch for a running plug-in - Reset to Defaults, an undo - brings its latency, whichever
/// way the Set is handed over, and the plug-in is started again once, its patch given once.
#[test]
fn another_patch_brings_its_latency() {
    for outside in [true, false] {
        let mut s = set(0.0);
        let engine = Mutex::new(started(Rt::new(&s, SR)));
        play(&mut engine.lock().unwrap(), 960);
        for (no, look) in [(1, 480.0), (2, 1_200.0), (1, 480.0), (0, 0.0)] {
            let d = &mut s.tracks[0].devices[0];
            (d.patch_no, d.state) = (no, Some(ahead::patch(look)));
            let (n, ()) = ahead::starts(|| if outside { sync_song(&engine, &s) } else { engine.lock().unwrap().sync(&s) });
            assert_eq!(n, 1, "patch {no}, outside the lock: {outside}");
            let mut rt = engine.lock().unwrap();
            play(&mut rt, 480);
            assert_eq!((rt.pdc_total, rt.device_mut(uid(&s)).unwrap().plugin.param("look")), (look as usize, Some(look)), "patch {no}, outside the lock: {outside}");
        }
    }
}

/// A patch for a running plug-in is loaded with the engine's lock free, so the sound goes on.
#[test]
fn a_patch_is_loaded_while_the_others_play() {
    let mut s = set(0.0);
    let engine = Arc::new(Mutex::new(started(Rt::new(&s, SR))));
    let heard = Heard::default();
    assert!(engine.lock().unwrap().put_plugin(uid(&s), Box::new(Writes(heard.clone(), 0.0, Arc::downgrade(&engine)))));
    s.tracks[0].devices[0].patch_no += 1;
    sync_song(&engine, &s);
    assert_eq!(*heard.lock().unwrap(), ["load, the lock free: true"]);
}

/// An automated look-ahead in an export: the plug-in is started again along the way, and both tracks
/// stay in their places in the file, before and after, up and down.
#[test]
fn a_request_during_an_export_keeps_the_file_in_place() {
    let mut s = set(0.0);
    let p = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
    s.tracks[0].auto = vec![AutoLane { target: AutoTarget::Device { dev: uid(&s), param: 0 }, points: vec![p(0.0, 0.0), p(2.0, 0.0), p(2.0, 0.5), p(4.0, 0.5), p(4.0, 0.1), p(8.0, 0.1)], unlinked: 0.0 }];
    let mut rt = started(Rt::new_offline(&s, SR));
    let (n, data) = ahead::starts(|| render_until(&mut rt, 6.0, 6 * BEAT, 2, None).unwrap());
    assert_eq!((n, data.len()), (2, 6 * BEAT * 2));
    assert_eq!(rt.pdc_total, 480);
    together(&data.chunks(2).map(|f| f[0]).collect::<Vec<_>>(), 0, 0, 6, "in the file");
}

/// The same with AbleCraft's own devices, whose latency is a control and needs no restart: the Lookahead of
/// a Saturating Limiter, automated on and off, in the mix, in a track's own file, on a return and beside
/// a plug-in that is started again. The sound starts where it did, and the file is as long (#1899).
#[test]
fn a_latency_that_moves_during_an_export_keeps_the_file_in_place() {
    let p = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
    let steps = |v: [f32; 4]| vec![p(0.0, v[0]), p(1.0, v[0]), p(1.0, v[1]), p(3.0, v[1]), p(3.0, v[2]), p(4.0, v[2]), p(4.0, v[3]), p(8.0, v[3])];
    for (what, on_return, plug) in [("on a track", false, false), ("on a return", true, false), ("beside a plug-in", false, true)] {
        for v in [[0.0, 1.0, 0.0, 1.0], [1.0, 0.0, 1.0, 0.0]] {
            let mut s = set(0.0);
            let mut lim = s.device("color_limiter").unwrap();
            // (it only passes the clicks on, in time or late)
            lim.set("ceiling", 0.0);
            let look = lim.info().unwrap().params.iter().position(|p| p.id == "lookahead").unwrap();
            let lane = AutoLane { target: AutoTarget::Device { dev: lim.uid, param: look as u8 }, points: steps(v), unlinked: 0.0 };
            let d = uid(&s);
            s.returns.iter_mut().for_each(|r| r.devices.clear());
            if on_return {
                s.returns[0].devices.push(lim);
                s.returns[0].auto = vec![lane];
                s.tracks[0].sends = vec![1.0, 0.0];
            } else {
                s.tracks[1].devices.push(lim);
                s.tracks[1].auto = vec![lane];
            }
            if plug {
                s.tracks[0].auto = vec![AutoLane { target: AutoTarget::Device { dev: d, param: 0 }, points: vec![p(0.0, 0.0), p(2.0, 0.0), p(2.0, 0.5), p(8.0, 0.5)], unlinked: 0.0 }];
            } else {
                s.tracks[0].devices.clear();
            }
            s.fix();
            let one = if on_return { 0 } else { 1 };
            for (file, s) in [("the mix", s.clone()), ("its own file", stem_song(&s, one))] {
                let data = render_until(&mut started(Rt::new_offline(&s, SR)), 6.0, 6 * BEAT, 2, None).unwrap();
                assert_eq!(data.len(), 6 * BEAT * 2);
                let places: Vec<usize> = clicks(&data.chunks(2).map(|f| f[0]).collect::<Vec<_>>()).into_iter().map(|c| c.0).collect();
                assert_eq!(places, (0..6).map(|b| b * BEAT + AT).collect::<Vec<_>>(), "{what}, {v:?}, {file}");
            }
        }
    }
}

/// The same on a worker thread, as an export of each track renders, with a plug-in that asks for a call on
/// the main thread first: it gets it there, and is started again (#1893).
#[test]
fn an_export_on_another_thread_starts_it_again() {
    for calls in [false, true] {
        let mut s = set(0.0);
        s.tracks[0].devices[0].state = Some(if calls { ahead::patch_that_calls(0.0) } else { ahead::patch(0.0) });
        let p = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        s.tracks[0].auto = vec![AutoLane { target: AutoTarget::Device { dev: uid(&s), param: 0 }, points: vec![p(0.0, 0.0), p(2.0, 0.0), p(2.0, 0.5), p(8.0, 0.5)], unlinked: 0.0 }];
        let files = crate::par::map(&[s.clone(), stem_song(&s, 0)], |s| ahead::starts(|| render_until(&mut started(Rt::new_offline(s, SR)), 6.0, 6 * BEAT, 2, None).unwrap()));
        for (f, (starts, file)) in files.iter().enumerate() {
            // (once as it is made, once as it asks: left alone it goes on as it was, in time too)
            assert_eq!(*starts, 2, "file {f}, by a call: {calls}");
            let places: Vec<usize> = clicks(&file.chunks(2).map(|f| f[0]).collect::<Vec<_>>()).into_iter().map(|c| c.0).collect();
            assert_eq!(places, (0..6).map(|b| b * BEAT + AT).collect::<Vec<_>>(), "file {f}, by a call: {calls}");
        }
    }
}

/// What the engine told the plug-in, in the order it came.
type Heard = Arc<Mutex<Vec<String>>>;

/// A plug-in that writes down what it is told, with its control's value, and the engine it is in.
struct Writes(Heard, f32, std::sync::Weak<Mutex<Rt>>);
impl Writes {
    fn note(&self, s: String) {
        self.0.lock().unwrap().push(s);
    }
}
impl Plugin for Writes {
    fn info(&self) -> &'static soundcraft_dsp::PluginInfo {
        crate::plugins::STAND_IN.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|i| i.id == ahead::ID).unwrap()
    }
    fn prepare(&mut self, _: f32, _: usize, _: usize) {
        self.note("prepare".into());
    }
    fn reset(&mut self) {
        self.note("reset".into());
    }
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        self.1 = v;
        self.note(format!("{id} {v}"));
        true
    }
    fn param(&self, _: &str) -> Option<f32> {
        Some(self.1)
    }
    fn process(&mut self, io: &mut [Vec<f32>], _: usize) {
        io.iter_mut().for_each(|c| c.fill(1.0));
    }
    fn latency(&self) -> usize {
        480
    }
    fn note_on(&mut self, _: usize, n: u8, v: u8) {
        let cents = soundcraft_dsp::tune_cents(n);
        self.note(format!("on {n} {v}{}", if cents == 0.0 { String::new() } else { format!(", {cents:+.0} cents") }));
    }
    fn note_off(&mut self, _: usize, n: u8) {
        self.note(format!("off {n}"));
    }
    fn midi(&mut self, _: usize, m: [u8; 3]) {
        self.note(format!("midi {m:?}"));
    }
    fn load_state(&mut self, _: &[u8]) -> bool {
        self.note(format!("load, the lock free: {}", self.2.upgrade().is_some_and(|e| e.try_lock().is_ok())));
        true
    }
    fn all_notes_off(&mut self) {
        self.note("all off".into());
    }
}

/// While a plug-in is worked on the engine's lock is free and the other tracks play on in time; its
/// own part is silent, costs the audio no memory, and what it is told meanwhile reaches it after: the
/// controls, the pedal, the notes that ended and those that still sound - not those that came and
/// went.
#[test]
fn what_comes_while_a_plug_in_is_away_reaches_it_after() {
    let s = set(480.0);
    let d = uid(&s);
    let mut rt = started(Rt::new(&s, SR));
    let heard = Heard::default();
    assert!(rt.put_plugin(d, Box::new(Writes(heard.clone(), 4.0, Default::default()))));
    rt.threads_here = 1;
    play(&mut rt, 480);
    let (steady, _, _) = crate::alloc_count::count(|| rt.render(480));
    let engine = Mutex::new(rt);
    heard.lock().unwrap().clear();
    let away = |p: &mut dyn Plugin| {
        let mut rt = engine.try_lock().expect("the lock is free");
        let r = rt.device_mut(d).unwrap();
        let told = crate::alloc_count::count(|| {
            let q = &mut r.plugin;
            q.note_off(0, 60);
            q.note_on(0, 64, 100);
            q.note_on(5, 65, 90);
            q.note_off(9, 65);
            q.midi(0, [0xB0, 64, 127]);
            q.midi(0, [0xB0, 64, 20]);
            q.set_param("look", 7.0);
            q.set_param("look", 9.0);
        });
        assert_eq!(told.0, 0);
        assert_eq!(r.plugin.param("look"), Some(9.0));
        let mut v = vec![];
        let (allocs, _, ()) = crate::alloc_count::count(|| rt.render(480));
        assert_eq!(allocs, steady, "it costs no memory");
        v.extend(rt.out.iter().copied());
        v.extend(play(&mut rt, BEAT));
        let got = clicks(&v);
        assert!(got.len() == 1 && got[0].1 < 0.6, "the other track's click alone: {got:?}");
        assert!(rt.pdc_total == 480 && !rt.readout.pdc_want.load(Relaxed), "in time as before");
        p.prepare(SR, CHUNK, 2);
        true
    };
    work_on(&engine, d, away, |_, ok| assert!(ok));
    assert_eq!(*heard.lock().unwrap(), ["prepare", "look 9", "midi [176, 64, 20]", "off 60", "on 64 100", "off 65"]);
    // Stop, and an envelope that took its control and let it go again
    heard.lock().unwrap().clear();
    let stop = |_: &mut dyn Plugin| {
        let mut rt = engine.lock().unwrap();
        let r = rt.device_mut(d).unwrap();
        r.plugin.note_on(0, 70, 100);
        r.plugin.all_notes_off();
        r.plugin.reset();
        let own = r.plugin.param("look").unwrap();
        r.rest[0] = (own, None);
        r.plugin.set_param("look", 2.0);
        r.plugin.set_param("look", own);
        true
    };
    work_on(&engine, d, stop, |_, _| ());
    assert_eq!(*heard.lock().unwrap(), ["all off", "reset"], "its control stays where the plug-in had it");
    assert_eq!(engine.lock().unwrap().device_mut(d).unwrap().rest[0].0, 9.0, "and the envelope knows where that is");
}

/// A note begun while its plug-in is away is struck in its track's own tuning (#1895), and the controllers
/// come in the order they were moved last: a pedal pressed again after Reset All Controllers is down (#1894).
#[test]
fn a_note_begun_meanwhile_is_in_tune() {
    let mut s = set(480.0);
    s.tracks[0].tuning = "Just Intonation".into();
    let want = crate::model::track_tuning_table(&s, &s.tracks[0]).unwrap()[64];
    assert!(want.abs() > 5.0);
    let d = uid(&s);
    let mut rt = Rt::new(&s, SR);
    let heard = Heard::default();
    assert!(rt.put_plugin(d, Box::new(Writes(heard.clone(), 4.0, Default::default()))));
    let engine = Mutex::new(rt);
    heard.lock().unwrap().clear();
    let away = |_: &mut dyn Plugin| {
        let mut rt = engine.lock().unwrap();
        let p = &mut rt.device_mut(d).unwrap().plugin;
        p.note_on(0, 64, 100);
        for m in [[0xB0, 64, 127], [0xB0, 121, 0], [0xB0, 64, 90]] {
            p.midi(0, m);
        }
        true
    };
    work_on(&engine, d, away, |_, _| ());
    assert_eq!(*heard.lock().unwrap(), ["midi [176, 121, 0]".to_string(), "midi [176, 64, 90]".into(), format!("on 64 100, {want:+.0} cents")]);
}

/// A Set closed, or the plug-in's device taken out, while it asks: nothing waits, nothing is started;
/// and one whose code fails as it is started is switched off, as when it fails playing.
#[test]
fn a_set_that_closes_and_a_plug_in_that_fails_are_no_trouble() {
    let mut s = set(0.0);
    let engine = Mutex::new(started(Rt::new(&s, SR)));
    s.tracks[0].devices[0].params[0] = 480.0;
    sync_song(&engine, &s);
    play(&mut engine.lock().unwrap(), 480);
    let readout = engine.lock().unwrap().readout.clone();
    let before = readout.asks.lock().unwrap().clone();
    assert!(before[0].1.restart_wanted());
    let d = uid(&s);
    // its device goes while it is worked on
    let gone = |_: &mut dyn Plugin| {
        sync_song(&engine, &Song::empty());
        true
    };
    work_on(&engine, d, gone, |_, _| panic!("there is none any more"));
    assert!(readout.asks.lock().unwrap().is_empty());
    *readout.asks.lock().unwrap() = before;
    assert_eq!(ahead::starts(|| answer(&engine, &readout, 1.0)).0, 0);
    // one that fails
    sync_song(&engine, &s);
    work_on(&engine, d, |_| panic!("a plug-in made to break by a test"), |_, ok| assert!(!ok));
    let mut rt = engine.lock().unwrap();
    assert!(rt.device_mut(d).unwrap().faulted);
    rt.render(480);
}
