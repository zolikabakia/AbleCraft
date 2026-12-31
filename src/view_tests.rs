//! Tests of what the views show and what a click in them does: the export's length, racks and kits
//! looked around in, the pop-up, colours in the light themes, the browser's list, the crossfader,
//! what can be mapped, and what a controller or MIDI clock does.

use super::picks_tests::{app, clip};
use super::*;
use crate::engine::{ExportRange, Probe};
use crate::model::{AutoLane, AutoPoint, AutoTarget, Chain, MacroMap, SigChange};
use crate::testui::{Harness, button, shown_devices};

/// A Set at 120 BPM whose tempo lane goes to 60 at beat `at`.
fn slower_from(at: f64) -> App {
    let mut app = app();
    app.song.tracks[1].arrangement = vec![ArrClip::new(0.0, 64.0, clip("long", 8.0, true))];
    let points = [(0.0, 120.0, 0.0), (at, 120.0, 0.0), (at, 60.0, 0.0)];
    app.song.master.auto = vec![crate::model::tempo_lane(if at > 0.0 { &points } else { &points[2..] })];
    app.changed();
    app.finish_edit();
    app
}

/// Export Audio's Length row: bars by the signature changes, seconds by the tempo lane (#1414).
#[test]
fn the_export_says_how_long_it_will_be() {
    let length = |app: &mut App| {
        app.show_export = true;
        app.export_opts.tail_secs = 0.0;
        let mut h = Harness::new(900.0, 900.0);
        for _ in 0..3 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.windows(&ui.ctx().clone()));
        }
        h.painted.iter().find(|t| t.contains("with the tail")).cloned().unwrap_or_else(|| panic!("{:?}", h.painted))
    };
    // 32 beats at 120 (16 s) and 32 at 60 (32 s)
    let mut app = slower_from(32.0);
    assert_eq!(length(&mut app), "16 bars, 48.0 s with the tail");
    // the loop, in the slow part; and four bars of 4/4 with four of 3/4 after them
    (app.song.loop_start, app.song.loop_len) = (32.0, 8.0);
    app.export_opts.range = ExportRange::Loop;
    assert_eq!(length(&mut app), "2 bars, 8.0 s with the tail");
    app.song.sig_changes = vec![SigChange { beat: 16.0, num: 3, den: 4 }];
    (app.song.loop_start, app.song.loop_len) = (0.0, 28.0);
    assert_eq!(length(&mut app), "8 bars, 14.0 s with the tail");
}

/// The track status display counts a one-shot's time left at the tempo it plays at (#1415).
#[test]
fn a_one_shots_time_left_is_at_the_playing_tempo() {
    for (playing_at, says) in [(60.0, "0:08"), (120.0, "0:04"), (240.0, "0:02")] {
        let mut app = app();
        app.view = View::Session;
        let mut c = clip("once", 8.0, false);
        c.looping = false;
        app.song.tracks[0].slots[0] = Some(c);
        app.changed();
        app.finish_edit();
        let (uid, id) = (app.song.tracks[0].uid, app.song.tracks[0].slots[0].as_ref().unwrap().id);
        (app.rv.playing, app.rv.tempo, app.rv.clock) = (true, playing_at, 0.0);
        app.rv.tracks.insert(uid, TrackView { playing: Some(crate::engine::PlayState { slot: 0, origin: 0.0, started_at: 0.0, clip: id }), ..Default::default() });
        let mut h = Harness::new(1400.0, 700.0);
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.session_view(ui));
        assert!(h.shows(says), "at {playing_at}: {:?}", h.painted);
    }
}

/// MIDI Continue goes on where playback stopped, from a Song Position sent since, and from the
/// insert marker put somewhere else since (#1468).
#[test]
fn continue_goes_on_where_it_stopped() {
    for (what, position, marker, from) in [("alone", None, None, 32.0), ("Song Position", Some(64u8), None, 16.0), ("Song Position at the marker", Some(0), None, 0.0), ("another marker", None, Some(8.0), 8.0)] {
        let mut app = app();
        app.ext_sync = true;
        for k in 0..50u64 {
            app.follow_clock(0, [0xF8, 0, 0], 1_000_000 + k * 20_833, 1_000_000 + k * 20_833);
        }
        let now = 2_050_000;
        app.follow_clock(0, [0xFA, 0, 0], now, now);
        assert!(app.engine.lock().playing, "Start");
        app.engine.lock().beat = 32.0;
        app.follow_clock(0, [0xFC, 0, 0], now + 1, now + 1);
        assert!(!app.engine.lock().playing, "Stop");
        if let Some(p) = position {
            app.follow_clock(0, [0xF2, p, 0], now + 2, now + 2);
        }
        if let Some(b) = marker {
            app.set_position(b);
        }
        app.follow_clock(0, [0xFB, 0, 0], now + 3, now + 3);
        let rt = app.engine.lock();
        assert_eq!((rt.playing, rt.beat), (true, from), "{what}");
    }
}

/// A key or controller mapped to a device's control or switch keeps working, and keeps its name in
/// the list, once the device is in a rack; the controls in a rack can be mapped there (#1469).
#[test]
fn mappings_find_a_device_in_a_rack() {
    let mut app = app();
    let gain = app.song.device("gain").unwrap();
    let du = gain.uid;
    let (knob, switch) = (MapTarget::DeviceParam(du, 0), MapTarget::DeviceOn(du));
    let on_its_own = (app.song.tracks[1].devices.push(gain), app.describe_target(knob), app.describe_target(switch));
    app.changed();
    app.finish_edit();
    let mut rack = app.song.device("rack").unwrap();
    rack.chains = vec![Chain { name: "One".into(), devices: std::mem::take(&mut app.song.tracks[1].devices), ..Default::default() }];
    let mut h = shown_devices(&mut app, 1, vec![rack], 400.0);
    app.finish_edit();
    let dev = |app: &App| app.song.tracks[1].devices[0].chains[0].devices[0].clone();
    assert_eq!((app.describe_target(knob), app.describe_target(switch)), (on_its_own.1, on_its_own.2));
    let pi = &dev(&app).info().unwrap().params[0];
    app.set_mapping_value(knob, 0.25);
    assert_eq!(dev(&app).params[0], pi.from_normalized(0.25), "a controller's knob");
    app.run_mapping_in(knob, (0.0, 1.0));
    assert_eq!(dev(&app).params[0], pi.max, "a key flips it");
    app.run_mapping(switch);
    assert!(!dev(&app).on, "a key on its switch");
    app.midi_map_mode = true;
    h.frame(vec![], &mut |ui: &mut egui::Ui| app.detail_view(ui));
    for t in [knob, switch] {
        assert!(app.map_spots.iter().any(|s| s.1 == t), "{t:?} can be mapped in the rack");
    }
}

/// Capture MIDI spaces notes played along with the song by its beats, at whatever tempo it played,
/// round its loop too (#1470).
#[test]
fn capture_spaces_the_notes_as_the_song_went() {
    // (the song's beat at each quarter note; whether the tempo is another one by the time of Capture)
    for (what, looped, changed, beats) in [("a tempo lane", false, false, [8.0, 9.0, 10.0, 11.0]), ("round the loop", true, false, [10.0, 11.0, 8.0, 9.0]), ("the song moved elsewhere", false, false, [8.0, 9.0, 30.0, 31.0]), ("the lane taken out since", false, true, [8.0, 9.0, 10.0, 11.0]), ("round the loop, the lane taken out since", true, true, [10.0, 11.0, 8.0, 9.0])] {
        let mut app = slower_from(0.0);
        (app.song.loop_on, app.song.loop_start, app.song.loop_len) = (looped, 8.0, 4.0);
        app.changed();
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(0));
        app.engine.lock().playing = true;
        for (k, b) in beats.into_iter().enumerate() {
            for (on, more) in [(true, 0.0), (false, 0.5)] {
                app.engine.lock().beat = b + more;
                // (a quarter a second)
                TEST_IDLE_SECS.with(|t| t.set(Some(100.0 + k as f64 + more)));
                app.live_key((5, 0, 60 + k as u8), on, 100, &[]);
            }
        }
        if changed {
            app.song.master.auto.clear();
        }
        app.capture_midi();
        TEST_IDLE_SECS.with(|t| t.set(None));
        let c = app.song.tracks[0].slots.iter().flatten().find(|c| c.name == "Captured").expect("a clip");
        let first = c.notes[0].start;
        let got: Vec<(f64, f64)> = c.notes.iter().map(|n| (n.start - first, n.len)).collect();
        assert!(got.iter().enumerate().all(|(k, g)| (g.0 - k as f64).abs() < 0.01 && (g.1 - 0.5).abs() < 0.01), "{what}: {got:?}");
    }
}

/// A locator set during the count-in at the song's start is at beat 0, where it can be seen and
/// reached (#1473).
#[test]
fn a_locator_in_the_count_in_is_at_the_start() {
    for set in [App::set_or_delete_locator as fn(&mut App), App::add_locator] {
        let mut app = app();
        app.prefs.count_in_bars = 1;
        app.set_position(0.0);
        app.play_with_count_in();
        app.read_engine(0.1);
        assert!(app.rv.playing && app.rv.beat < 0.0, "in the count-in: {}", app.rv.beat);
        set(&mut app);
        assert_eq!(app.song.locators.iter().map(|l| l.beat).collect::<Vec<_>>(), [0.0]);
    }
}

/// A plain click on one of several Ctrl+clicked clips picks it alone, and Delete takes only it; a
/// drag of one still moves them all (#1474).
#[test]
fn a_plain_click_picks_one_clip() {
    let made = || {
        let mut app = app();
        app.view = View::Arrange;
        app.song.tracks[0].arrangement = (0..3).map(|k| ArrClip::new(k as f64 * 8.0, 4.0, clip(["One", "Two", "Three"][k], 4.0, false))).collect();
        app.song.tracks[1].arrangement.clear();
        app.changed();
        app.finish_edit();
        let mut h = Harness::new(1400.0, 700.0);
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        }
        // (by its title)
        let at: Vec<egui::Pos2> = ["One", "Two", "Three"].iter().map(|n| h.placed.iter().find(|p| p.0 == *n).unwrap_or_else(|| panic!("{n}: {:?}", h.painted)).1.center()).collect();
        let mut click = |at: egui::Pos2, ctrl: bool| {
            h.mods = egui::Modifiers { ctrl, command: ctrl, ..Default::default() };
            h.click(at, false, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
            h.mods = Default::default();
        };
        click(at[0], false);
        click(at[1], true);
        click(at[2], true);
        assert_eq!(app.sel.multi().len(), 3, "three picked");
        (app, h, at)
    };
    let names = |app: &App| app.song.tracks[0].arrangement.iter().map(|c| (c.clip.name.clone(), c.start)).collect::<Vec<_>>();
    let (mut app, mut h, at) = made();
    h.click(at[0], false, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
    app.pr_focus = false;
    app.delete_selected();
    assert_eq!(names(&app).iter().map(|n| n.0.as_str()).collect::<Vec<_>>(), ["Two", "Three"], "only the one clicked");
    let (mut app, mut h, at) = made();
    let was = names(&app);
    h.drag(at[0], at[0] + egui::vec2(200.0, 0.0), &mut |ui: &mut egui::Ui| app.arrange_view(ui));
    let moved: Vec<f64> = names(&app).iter().zip(&was).map(|(n, w)| n.1 - w.1).collect();
    assert!(moved[0] > 0.0 && moved.iter().all(|m| (m - moved[0]).abs() < 1e-6), "a drag moves them all: {moved:?}");
}

/// An instrument put in a rack chain that has devices - by Add Device, or dropped from the browser -
/// takes the place of the one there, before the audio effects; what was aimed at the one replaced
/// goes with it, and the rest stays on its own device (#1475).
#[test]
fn an_instrument_goes_in_its_place_in_a_chain() {
    for dropped in [false, true] {
        let mut app = app();
        let d = |app: &mut App, k: &str| app.song.device(k).unwrap();
        let devices = vec![d(&mut app, "midi_arp"), d(&mut app, "subtractive_synth"), d(&mut app, "room_reverb")];
        let (old, reverb) = (devices[1].uid, devices[2].uid);
        let mut rack = d(&mut app, "rack");
        rack.chains = vec![Chain { name: "One".into(), devices, ..Default::default() }];
        let map = |mac, dev| MacroMap { mac, chain: 0, dev, param: 0, lo: 0.0, hi: 1.0 };
        rack.macro_maps = vec![map(0, 1), map(1, 2)];
        let ru = rack.uid;
        let lane = |dev| AutoLane { target: AutoTarget::Device { dev, param: 0 }, points: vec![AutoPoint { beat: 0.0, value: 0.5, curve: 0.0 }], unlinked: 0.0 };
        app.song.tracks[0].auto = vec![lane(old), lane(reverb)];
        let mut h = shown_devices(&mut app, 0, vec![rack], 400.0);
        let add = h.rect_of(egui::Id::new(("rk_adddev", ru))).expect("Add Device");
        // (one at the top of the menu, in view)
        let name = crate::fx::instruments()[0].name;
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        if dropped {
            let at = add.center() + egui::vec2(0.0, 60.0);
            let i = crate::model::INSTRUMENT_PRESETS.iter().position(|p| p.1 == "sampler").unwrap();
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            h.frame(vec![button(at, true)], &mut view);
            egui::DragAndDrop::set_payload(&h.ctx, BrowserItem::Instrument(i));
            h.frame(vec![egui::Event::PointerMoved(at + egui::vec2(2.0, 0.0))], &mut view);
            h.frame(vec![button(at, false)], &mut view);
        } else {
            h.click(add.center(), false, &mut view);
            assert!(h.click_label(name, &mut view), "{name}: {:?}", h.labels());
        }
        drop(view);
        app.finish_edit();
        let r = &app.song.tracks[0].devices[0];
        let c = &r.chains[0].devices;
        assert_eq!(c.len(), 3, "dropped {dropped}: {:?}", c.iter().map(|d| &d.kind).collect::<Vec<_>>());
        assert!(c[0].kind == "midi_arp" && c[1].is_instrument() && c[1].uid != old && c[2].uid == reverb, "dropped {dropped}: {:?}", c.iter().map(|d| &d.kind).collect::<Vec<_>>());
        assert_eq!(r.macro_maps.iter().map(|m| (m.mac, m.dev)).collect::<Vec<_>>(), [(1, 2)], "the reverb's macro");
        assert_eq!(app.song.tracks[0].auto.iter().map(|l| l.target).collect::<Vec<_>>(), [AutoTarget::Device { dev: reverb, param: 0 }], "the reverb's lane");
        assert_eq!(r.sel_in_chain, 1, "the new one is shown");
    }
}

/// With Auto Select on, the chain list goes to the chain that takes a note as it takes it, and stays
/// on one picked by hand until the next (#1476).
#[test]
fn auto_select_leaves_a_chain_picked_by_hand() {
    let mut app = app();
    let mut rack = app.song.device("rack").unwrap();
    rack.chains = (0..3).map(|k| Chain { name: format!("Chain {k}"), ..Default::default() }).collect();
    rack.auto_select = true;
    let uid = rack.uid;
    let mut h = shown_devices(&mut app, 0, vec![rack], 400.0);
    let sel = |app: &App| app.song.tracks[0].devices[0].sel_chain;
    let mut frames = |app: &mut App, note: Option<(usize, u32)>, click: Option<usize>| {
        if let Some((chain, hits)) = note {
            app.probes.insert(uid, Probe { chain: Some(chain), chain_hits: hits, ..Default::default() });
        }
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        if let Some(k) = click {
            h.click_id(egui::Id::new(("rk_ch", uid, k)), false, &mut view);
        }
        for _ in 0..3 {
            h.frame(vec![], &mut view);
        }
    };
    frames(&mut app, Some((1, 1)), None);
    assert_eq!(sel(&app), 1, "it follows the note");
    frames(&mut app, None, Some(2));
    assert_eq!(sel(&app), 2, "the one clicked stays");
    frames(&mut app, Some((1, 2)), None);
    assert_eq!(sel(&app), 1, "the next note, on the same chain");
}

/// The engine counts the notes each rack's chains take, for Auto Select.
#[test]
fn a_racks_notes_are_counted() {
    let mut app = app();
    let mut rack = app.song.device("rack").unwrap();
    let synth = app.song.device("subtractive_synth").unwrap();
    rack.chains = vec![Chain { name: "One".into(), devices: vec![synth], ..Default::default() }];
    let uid = rack.uid;
    app.song.tracks[0].devices = vec![rack];
    app.changed();
    app.finish_edit();
    let track = app.song.tracks[0].uid;
    let hits = |app: &mut App| {
        app.read_engine(0.1);
        app.probes.get(&uid).map(|p| (p.chain, p.chain_hits))
    };
    (app.show_detail, app.detail) = (true, DetailMode::Devices);
    app.sel.set_track(TrackRef::Track(0));
    for k in 1..=2u32 {
        let mut rt = app.engine.lock();
        rt.live.push(crate::engine::LiveEv { track, on: true, pitch: 60, vel: 100, id: k });
        for _ in 0..4 {
            rt.render(64);
        }
        drop(rt);
        assert_eq!(hits(&mut app), Some((Some(0), k)));
    }
}

/// Looking around in a kit or a rack - another pad, chain or device picked, the pads scrolled, a
/// panel shown, the device folded - is no edit: Redo stays, there is no undo step and the Set isn't
/// changed (#1477). Undo of an edit made after it goes back to that view, not the one before (#1496).
#[test]
fn looking_around_in_a_device_is_no_edit() {
    let mut app = app();
    let mut kit = app.song.device("drum_kit").unwrap();
    kit.pads = vec![None; crate::fx::KIT_PADS];
    for i in [36, 37] {
        kit.pads[i] = Some(AudioRef { path: "hit.wav".into(), data: None });
    }
    let mut rack = app.song.device("rack").unwrap();
    let devices = vec![app.song.device("gain").unwrap(), app.song.device("room_reverb").unwrap()];
    rack.chains = vec![Chain { name: "One".into(), ..Default::default() }, Chain { name: "Two".into(), devices, ..Default::default() }];
    let (ku, ru) = (kit.uid, rack.uid);
    for (what, dev, id) in [
        ("another pad", 0, egui::Id::new(("kitpad", ku, 37usize))),
        ("the Chain List", 0, egui::Id::new(("kitbtn", ku, 0usize))),
        ("a pad's chain", 0, egui::Id::new(("kitchain", ku, 37usize))),
        ("the overview", 0, egui::Id::new(("kitov", ku))),
        ("the wheel over the pads", 0, egui::Id::new(("kitpad", ku, 37usize))),
        ("another chain", 1, egui::Id::new(("rk_ch", ru, 1usize))),
        ("a chain's device", 1, egui::Id::new(("rk_dev", ru, 1usize, 1usize))),
        ("folded", 1, egui::Id::new(("dtitle", ru))),
    ] {
        let mut kit = kit.clone();
        kit.show_chains = what == "a pad's chain";
        let mut rack = rack.clone();
        rack.sel_chain = usize::from(what == "a chain's device");
        let mut h = shown_devices(&mut app, 0, vec![[&kit, &rack][dev].clone()], 500.0);
        app.changed();
        app.finish_edit();
        // (an edit that can be redone)
        app.song.tracks[0].volume_db = -3.0;
        app.changed();
        app.finish_edit();
        app.undo();
        app.modified = false;
        let steps = (app.undo.len(), app.redo.len());
        let was = app.song.tracks[0].devices[0].clone();
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let r = h.rect_of(id).unwrap_or_else(|| panic!("{what}: on screen"));
        let at = if what == "the overview" { r.center_bottom() - egui::vec2(0.0, 6.0) } else { r.center() };
        if what == "the wheel over the pads" {
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            h.frame(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, 1.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }], &mut view);
            for _ in 0..8 {
                h.frame(vec![], &mut view);
            }
        } else {
            h.click(at, false, &mut view);
        }
        if what == "folded" {
            // (a double-click)
            h.click(at, false, &mut view);
        }
        drop(view);
        app.finish_edit();
        assert_ne!(app.song.tracks[0].devices[0], was, "{what}: it shows something else");
        assert_eq!(steps, (app.undo.len(), app.redo.len()), "{what}: undo and redo steps");
        assert!(!app.modified, "{what}: nothing to save");
        let shown = app.song.tracks[0].devices[0].clone();
        app.song.tracks[0].volume_db = -9.0;
        app.changed();
        app.finish_edit();
        app.undo();
        assert_eq!(app.song.tracks[0].volume_db, 0.0, "{what}: undone");
        assert!(app.song.tracks[0].devices[0] == shown, "{what}: Undo of a later edit leaves the view");
    }
}

/// A long message in the pop-up is read to its end: in lines, all of it in the window, and longer
/// (#1478).
#[test]
fn a_long_message_stays_in_the_window() {
    let long = format!("Couldn't open /home/someone/Musik/Übungen/{}/Set.ablecraft: the drive was taken out", "ein langer Ordner/".repeat(12));
    for (msg, w) in [("Saved", 1200.0), (long.as_str(), 1200.0), (long.as_str(), 420.0)] {
        let mut app = app();
        app.notify(msg);
        let mut h = Harness::new(w, 700.0);
        let mut now = 100.0;
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.draw_toast(&ui.ctx().clone(), now));
        let (text, r) = h.placed.first().cloned().expect("the message");
        assert_eq!(text, msg);
        assert!(h.area.contains_rect(r), "{w}: {r:?}");
        assert!(h.rects.iter().any(|b| b.0.contains_rect(r) && b.0.width() < r.width() + 40.0 && b.0.height() < r.height() + 20.0), "its box fits it: {:?} for {r:?}", h.rects);
        now += if msg.len() > 200 { 6.0 } else { 1.9 };
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.draw_toast(&ui.ctx().clone(), now));
        assert!(!h.placed.is_empty(), "still there");
    }
}

/// Export Audio, its stems and an assistant's export name the device that crashed in the render; Freeze
/// and Bounce, which put theirs in the place of the clips, leave the track as it was (#1487).
#[test]
fn a_render_says_which_device_crashed() {
    use crate::plugins::stand_in;
    stand_in::register();
    let dir = crate::test_dir::TestDir::new("crash-1487");
    let mut app = app();
    app.path = Some(dir.join("Set.ablecraft"));
    let tone = crate::model::AudioData::new(48_000.0, vec![vec![0.2; 48_000]]);
    let mut c = clip("tone", 2.0, false);
    c.notes.clear();
    c.audio = Some(AudioRef { path: "tone.wav".into(), data: Some(std::sync::Arc::new(tone)) });
    let t = app.song.add_track(TrackKind::Audio, 0);
    app.song.tracks[t].name = "Strings".into();
    app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 2.0, c.clone())];
    app.song.tracks[t].slots[0] = Some(c);
    // (inside a rack)
    let mut d = app.song.device("stereo_utility").unwrap();
    (d.kind, d.state) = (stand_in::ID.into(), Some(stand_in::BREAKS.to_vec()));
    let mut rack = app.song.device("rack").unwrap();
    rack.chains = vec![Chain { name: "One".into(), devices: vec![d], ..Default::default() }];
    app.song.tracks[t].devices = vec![rack];
    app.changed();
    app.finish_edit();
    let named = |app: &App, what: &str| assert!(app.status.contains("on Strings crashed"), "{what}: {}", app.status);
    app.export_to(&dir.join("mix.wav"));
    named(&app, "the mix");
    assert!(app.status.starts_with("Exported") && dir.join("mix.wav").is_file(), "{}", app.status);
    app.export_stems_to(dir.to_path_buf(), "wav");
    named(&app, "the stems");
    assert!(app.status.starts_with("Exported") && app.status.matches("crashed").count() == 1, "{}", app.status);
    let job = crate::mcp::ExportJob { path: dir.join("theirs.wav"), opts: Default::default() };
    assert!(job.run(&app.song).unwrap().contains("on Strings crashed"));
    let was = app.song.clone();
    app.sel.set_track(TrackRef::Track(t));
    app.freeze_track(t, true);
    named(&app, "Freeze");
    assert!(app.song.tracks[t].frozen.is_none() && app.song.tracks[t].arrangement == was.tracks[t].arrangement, "as it was");
    let e = app.bounce_piece(t, &was.tracks[t].arrangement[0].clone()).unwrap_err();
    assert!(e.contains("on Strings crashed"), "{e}");
    // (switched off, it goes on without it)
    app.song.tracks[t].devices[0].chains[0].devices[0].on = false;
    app.changed();
    app.finish_edit();
    app.export_to(&dir.join("mix.wav"));
    assert!(!app.status.contains("crashed"), "{}", app.status);
    assert!(app.bounce_piece(t, &was.tracks[t].arrangement[0].clone()).is_ok());
}

/// A press on a handle of the note editor's ruler - the loop's ends and its brace, the Start and End
/// flags - that moves nothing changes nothing, wherever it lies off the grid (#1552).
#[test]
fn a_press_on_the_note_rulers_handles_moves_nothing() {
    for looping in [true, false] {
        for id in ["pr_loop_s", "pr_loop_e", "pr_loop_m", "pr_start_mk", "pr_end_mk"] {
            if looping && id == "pr_end_mk" {
                continue;
            }
            for shake in [0.0, 1.0] {
                let mut app = app();
                app.view = View::Arrange;
                app.pr_grid = 1.0;
                let mut c = clip("c", 8.0, false);
                (c.looping, c.loop_start, c.length, c.start_marker, c.end_marker) = (looping, 1.3, 7.6, 0.7, 6.4);
                app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 7.6, c)];
                app.changed();
                app.finish_edit();
                let was = app.song.tracks[0].arrangement.clone();
                let steps = app.undo_steps();
                let mut h = crate::testui::shown_clip(&mut app, 0, 0);
                let r = h.rect_of(egui::Id::new(id)).unwrap_or_else(|| panic!("{id}"));
                let at = r.left_center() + egui::vec2(1.0, 0.0);
                let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
                h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
                h.frame(vec![button(at, true)], &mut view);
                h.frame(vec![egui::Event::PointerMoved(at + egui::vec2(shake, 0.0))], &mut view);
                h.frame(vec![], &mut view);
                h.frame(vec![button(at + egui::vec2(shake, 0.0), false)], &mut view);
                h.frame(vec![], &mut view);
                drop(view);
                app.finish_edit();
                assert_eq!((app.song.tracks[0].arrangement == was, app.undo_steps()), (true, steps), "{id}, Loop {looping}, moved by {shake}");
                // (and it is the handle: dragged, it does move)
                h.drag(at, at + egui::vec2(-60.0, 0.0), &mut |ui: &mut egui::Ui| app.detail_view(ui));
                assert!(app.song.tracks[0].arrangement != was, "{id}, Loop {looping}: dragged");
            }
        }
    }
}

/// The Start flag on the note editor's ruler stays before the End, and goes past the loop's length
/// when the End lies there (#1484, #1497).
#[test]
fn the_start_flag_stops_at_the_end_not_at_the_loop() {
    for (length, end) in [(16.0, 6.0), (4.0, 12.0)] {
        let mut app = app();
        app.view = View::Arrange;
        app.pr_grid = 1.0;
        let mut c = clip("c", 4.0, false);
        (c.looping, c.length, c.end_marker) = (false, length, end);
        c.notes = vec![super::picks_tests::note(60, 0.0, 12.0)];
        app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 16.0, c)];
        app.changed();
        app.finish_edit();
        let mut h = crate::testui::shown_clip(&mut app, 0, 0);
        // (zoomed out: the view is as wide as the loop, and the End may lie past it)
        app.pr_zoom = 0.25;
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.detail_view(ui));
        let at = h.rect_of(egui::Id::new("pr_start_mk")).expect("the flag").center();
        h.drag(at, egui::pos2(h.area.right() - 20.0, at.y), &mut |ui: &mut egui::Ui| app.detail_view(ui));
        let start = app.song.tracks[0].arrangement[0].clip.start_marker;
        assert!(start <= end - 1.0 && start > length.min(end - 1.5), "length {length}, end {end}: {start}");
    }
}

/// A quick flick from a point of a clip envelope moves that point, and with Alt bends the line
/// pressed: the pointer is far off by the time the drag is known, and a new point was put there (#1558).
#[test]
fn a_quick_flick_takes_the_envelope_point_pressed() {
    for alt in [false, true] {
        let mut app = app();
        app.view = View::Arrange;
        let mut c = clip("c", 4.0, false);
        let points = [(0.0, 0.2), (2.0, 0.75), (4.0, 0.2)].map(|p| AutoPoint { beat: p.0, value: p.1, curve: 0.0 });
        c.envelopes = vec![AutoLane { target: AutoTarget::Volume, points: points.into(), unlinked: 0.0 }];
        app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        (app.clip_tab, app.clip_env_target) = (1, AutoTarget::Volume);
        app.changed();
        app.finish_edit();
        let mut h = crate::testui::shown_clip(&mut app, 0, 0);
        let area = h.rect_of(egui::Id::new("cenv_area")).expect("the envelope");
        let at = if alt { egui::pos2(area.left() + area.width() * 0.45, area.bottom() - 10.0) } else { egui::pos2(area.left() + area.width() * 0.5, area.bottom() - 0.75 * area.height()) };
        let to = at + egui::vec2(area.width() * 0.15, -30.0);
        if alt {
            h.mods = egui::Modifiers::ALT;
        }
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        for ev in [vec![egui::Event::PointerMoved(at)], vec![button(at, true)], vec![egui::Event::PointerMoved(to)], vec![], vec![button(to, false)], vec![]] {
            h.frame(ev, &mut view);
        }
        drop(view);
        let ps = &app.song.tracks[0].arrangement[0].clip.envelopes[0].points;
        assert_eq!(ps.len(), 3, "Alt {alt}: no new point: {ps:?}");
        if alt {
            assert!(ps[0].curve != 0.0 && ps[1].curve == 0.0, "{ps:?}");
        } else {
            assert!(ps[1].beat > 2.3 && ps[1].value > 0.75, "{ps:?}");
        }
    }
}

/// A sample or a device let go over a pad or a chain that is scrolled out of sight, under the browser,
/// is not put there (#1561).
#[test]
fn nothing_is_dropped_on_a_pad_or_chain_out_of_sight() {
    let dir = crate::test_dir::TestDir::new("drop-1561");
    let wav = dir.join("new.wav");
    crate::engine::write_render(&[0.5; 9_600], &wav.to_string_lossy(), 48_000).unwrap();
    for kit in [true, false] {
        for hidden in [false, true] {
            let mut app = app();
            let mut d = app.song.device(if kit { "drum_kit" } else { "rack" }).unwrap();
            if !kit {
                d.chains = vec![Chain { name: "One".into(), ..Default::default() }];
            }
            let mut h = shown_devices(&mut app, 0, vec![d.clone()], 400.0);
            let d = app.song.tracks[0].devices[0].clone();
            let target = if kit { h.rect_of(egui::Id::new(("kitpad", d.uid, d.pad_view as usize))) } else { h.rect_of(egui::Id::new(("rk_adddev", d.uid))) }.expect("it is shown");
            let at = if kit { target.center() } else { target.center() + egui::vec2(0.0, 60.0) };
            // (what is left of the pointer is under the browser)
            let mut view = |ui: &mut egui::Ui| {
                if hidden {
                    ui.set_clip_rect(egui::Rect::from_min_max(egui::pos2(at.x + 20.0, 0.0), ui.clip_rect().max));
                }
                app.detail_view(ui);
            };
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            h.frame(vec![button(at, true)], &mut view);
            let item = if kit { BrowserItem::Sample(wav.clone()) } else { BrowserItem::Effect("midi_chord") };
            egui::DragAndDrop::set_payload(&h.ctx, item);
            h.frame(vec![egui::Event::PointerMoved(at + egui::vec2(2.0, 0.0))], &mut view);
            h.frame(vec![button(at, false)], &mut view);
            drop(view);
            app.finish_edit();
            let now = &app.song.tracks[0].devices[0];
            let took = if kit { now.pads.iter().flatten().any(|p| p.path.ends_with("new.wav")) } else { !now.chains[0].devices.is_empty() };
            assert_eq!(took, !hidden, "{}, out of sight: {hidden}: {}", d.kind, app.status);
        }
    }
}

/// In every theme: a missing sample's name on its clip, a frozen track's missing plug-ins and what is
/// typed into the control bar read on their ground (#1494, #1562); a missing plug-in's whole name is
/// drawn, from its first letter (#1525).
#[test]
fn what_is_missing_and_typed_reads_in_every_theme() {
    let was = crate::theme::current();
    for i in 0..crate::theme::count() {
        let mut app = app();
        // (after the app is made: making one sets its own preferences' theme)
        crate::theme::set(i);
        let name = crate::theme::full_name(i);
        let reads = |h: &Harness, text: &str, ground: egui::Color32| {
            let ink = h.inks.iter().find(|t| t.0.contains(text)).unwrap_or_else(|| panic!("{name}: {text} in {:?}", h.painted)).1;
            assert!(crate::theme::contrast(ink, ground) >= 4.49, "{name}: {text}: {ink:?} on {ground:?}");
        };
        app.song.tracks[1].arrangement[0].clip.audio = Some(crate::model::AudioRef { path: "gone away.wav".into(), data: None });
        app.changed();
        app.finish_edit();
        app.view = View::Arrange;
        let mut h = Harness::new(1400.0, 700.0);
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        }
        reads(&h, "Missing: gone away.wav", crate::theme::g(30));
        let r = h.placed.iter().find(|p| p.0.starts_with("Missing: gone")).unwrap().1;
        assert!(h.rects.iter().any(|b| b.1 == crate::theme::g(30) && b.0.contains_rect(r)), "{name}: on a ground of its own");
        // a missing plug-in, and the track frozen with it
        let mut gone = app.song.device("gain").unwrap();
        gone.kind = "vst3:0123456789ABCDEF0123456789ABCDEF".into();
        gone.plugin = Some(crate::model::PluginTag { name: "Valhalla Room".into(), ..Default::default() });
        let h = shown_devices(&mut app, 1, vec![gone], 400.0);
        let k = h.placed.iter().position(|p| p.0 == "Valhalla Room").unwrap_or_else(|| panic!("{:?}", h.painted));
        assert!(h.cut[k].contains_rect(h.placed[k].1), "{name}: {:?} drawn in {:?}", h.placed[k].1, h.cut[k]);
        let mut t = app.song.tracks[1].clone();
        t.frozen = None;
        app.song.tracks[1].frozen = Some(Box::new(t));
        let h = shown_devices(&mut app, 1, vec![], 400.0);
        reads(&h, "not installed here", crate::widgets::PANEL2());
        // typed into the control bar
        let mut h = Harness::new(1900.0, 40.0);
        let ctx = h.ctx.clone();
        let mut view = |ui: &mut egui::Ui| app.control_bar(ui, &ctx);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let at = h.rect_of(egui::Id::new("cb_pos").with(0usize)).expect("the position").center();
        for ev in [vec![egui::Event::PointerMoved(at)], vec![button(at, true)], vec![button(at, false)], vec![egui::Event::Text("777".into())], vec![]] {
            h.frame(ev, &mut view);
        }
        reads(&h, "777", crate::theme::g(20));
    }
    crate::theme::set(was);
}

/// In every theme, the words on a rack's missing plug-in read on their ground (#1480).
#[test]
fn a_missing_plug_in_is_named_readably() {
    let was = crate::theme::current();
    for i in 0..crate::theme::count() {
        let mut app = app();
        // (after the app is made: making one sets its own preferences' theme)
        crate::theme::set(i);
        assert_eq!(crate::theme::is_dark(), crate::theme::dark_at(i));
        let mut gone = app.song.device("gain").unwrap();
        gone.kind = "vst3:0123456789ABCDEF0123456789ABCDEF".into();
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![Chain { name: "One".into(), devices: vec![gone], ..Default::default() }];
        let h = shown_devices(&mut app, 1, vec![rack], 400.0);
        let name = crate::theme::full_name(i);
        let warn = h.inks.iter().find(|t| t.0.starts_with("Plug-in missing:")).unwrap_or_else(|| panic!("{:?}", h.painted));
        assert!(crate::theme::contrast(warn.1, crate::theme::g(30)) >= 4.5, "{name}: the warning");
        let tab = h.inks.iter().filter(|t| !t.0.starts_with("Plug-in missing:") && (t.0.contains("vst3:") || t.0.contains("0123456789"))).find(|t| crate::theme::contrast(t.1, crate::theme::g(70)) < 4.5);
        assert!(tab.is_none(), "{name}: the tab {tab:?}");
    }
    crate::theme::set(was);
}

/// The browser's list scrolls along with the row the Up and Down keys pick (#1481).
#[test]
fn the_browser_scrolls_to_the_row_picked_by_key() {
    let mut app = app();
    app.show_browser = true;
    app.browser_cat = "Audio Effects".into();
    let mut h = Harness::new(420.0, 460.0);
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    let mut frame = |app: &mut App, ev: Vec<egui::Event>| {
        h.frame(ev, &mut |ui: &mut egui::Ui| app.browser(ui));
        app.browser_sel.clone().and_then(|s| h.placed.iter().find(|p| p.0 == s).map(|p| p.1)).map(|r| r.center().y)
    };
    frame(&mut app, vec![egui::Event::PointerMoved(egui::pos2(300.0, 250.0))]);
    let mut seen = std::collections::BTreeSet::new();
    let mut rows = |app: &mut App, k: egui::Key, n: usize| {
        for step in 0..n {
            frame(app, vec![key(k)]);
            let mut y = None;
            // (the scroll glides)
            for _ in 0..12 {
                y = frame(app, vec![]);
            }
            let y = y.unwrap_or_else(|| panic!("{:?} isn't drawn", app.browser_sel));
            assert!((60.0..440.0).contains(&y), "{k:?} {step}: {:?} at {y}", app.browser_sel);
            seen.insert(app.browser_sel.clone());
        }
    };
    rows(&mut app, egui::Key::ArrowDown, 40);
    rows(&mut app, egui::Key::ArrowUp, 40);
    assert!(seen.len() > 30, "more rows than fit: {}", seen.len());
}

/// The crossfader stays where it is when its handle is pressed, follows from where it was taken
/// hold of, and comes to a press beside it by its middle (#1482).
#[test]
fn the_crossfader_stays_under_the_pointer() {
    let mut app = app();
    app.show_xfader = true;
    let mut h = Harness::new(1400.0, 60.0);
    let id = egui::Id::new("xfader");
    let mut view = |ui: &mut egui::Ui| app.status_bar(ui);
    h.frame(vec![], &mut view);
    h.frame(vec![], &mut view);
    let r = h.rect_of(id).expect("the crossfader").shrink2(egui::vec2(2.0, 5.0));
    drop(view);
    let travel = r.width() - 14.0;
    let handle = |app: &App| egui::pos2(r.left() + app.song.xfader * travel + 7.0, r.center().y);
    assert_eq!(app.song.xfader, 0.5);
    for off in [0.0, -5.0, 5.0] {
        let at = handle(&app) + egui::vec2(off, 0.0);
        h.click(at, false, &mut |ui: &mut egui::Ui| app.status_bar(ui));
        assert_eq!(app.song.xfader, 0.5, "pressed {off} from its middle");
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.status_bar(ui));
    }
    let at = handle(&app) + egui::vec2(-5.0, 0.0);
    h.drag(at, at + egui::vec2(travel * 0.25, 0.0), &mut |ui: &mut egui::Ui| app.status_bar(ui));
    assert!((app.song.xfader - 0.75).abs() < 0.01, "dragged a quarter: {}", app.song.xfader);
    let beside = egui::pos2(r.left() + 7.0 + travel * 0.2, r.center().y);
    h.click(beside, false, &mut |ui: &mut egui::Ui| app.status_bar(ui));
    assert!((app.song.xfader - 0.2).abs() < 0.01, "a press beside it: {}", app.song.xfader);
}

/// Every control of every device can be mapped to a key or a controller, those its own panel draws
/// too: the Drum Bus's Trim, Output, Dry/Wet, Drive Type and Comp couldn't (#1485).
#[test]
fn every_devices_controls_can_be_mapped() {
    let mut left = vec![];
    let all: Vec<_> = crate::fx::effects().into_iter().chain(crate::fx::midi_effects()).chain(crate::fx::instruments()).collect();
    assert!(all.iter().any(|i| i.id == "drum_bus") && all.iter().any(|i| i.id == "drum_kit") && all.len() > 60, "{}", all.len());
    for info in all {
        let mut app = app();
        let Some(mut d) = app.song.device(info.id) else { continue };
        if info.id.starts_with("grain_") {
            let tone = crate::model::AudioData::new(48_000.0, vec![vec![0.2; 48_000]; 2]);
            d.sample = Some(crate::model::AudioRef { path: "tone.wav".into(), data: Some(std::sync::Arc::new(tone)) });
        }
        let uid = d.uid;
        let mut h = shown_devices(&mut app, 0, vec![d], 900.0);
        app.midi_map_mode = true;
        // (Grain Studio shows its controls a page at a time: its two views, and the amounts of
        // the control picked in its knob row)
        let pages = if info.id == "grain_studio" { crate::grain::STUDIO_TARGETS.len() } else { 1 };
        let mut seen = vec![];
        for page in 0..pages {
            h.ctx.data_mut(|m| {
                m.insert_temp(egui::Id::new(("gs_view", uid)), page % 2 == 1);
                m.insert_temp(egui::Id::new(("gs_target", uid)), page);
            });
            app.map_spots.clear();
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.detail_view(ui));
            seen.extend(app.map_spots.iter().map(|s| s.1));
        }
        let spot = |i: usize| u8::try_from(i).is_ok_and(|k| seen.contains(&MapTarget::DeviceParam(uid, k)));
        let none: Vec<&str> = info.params.iter().enumerate().filter(|(i, _)| !spot(*i)).map(|(_, p)| p.name).collect();
        if !none.is_empty() {
            left.push(format!("{}: {none:?}", info.id));
        }
    }
    assert!(left.is_empty(), "{}", left.join("\n"));
}
