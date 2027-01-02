//! Tests of what the keys, the menus and the panels act on and show: the selection a command takes, a
//! control surface's Undo, a modulator's map, the browser, the pads and the small displays.

use super::picks_tests::{Way, app, clip, note, run};
use super::*;
use crate::dsp_common::test_util::louder;
use crate::model::{AutoLane, AutoPoint, AutoTarget, Chain, MacroMap};
use crate::testui::{Harness, button, shown_devices};
use egui::{pos2, vec2};

/// Loop Selection in the Session View leaves the Arrangement's loop alone, a time selection left there
/// or not; in the Arrangement it takes it (#1611).
#[test]
fn loop_selection_takes_what_is_seen() {
    for (view, want) in [(View::Session, (0.0, 4.0, false)), (View::Arrange, (16.0, 16.0, true))] {
        let mut app = app();
        (app.song.loop_start, app.song.loop_len, app.song.loop_on) = (0.0, 4.0, false);
        app.view = view;
        app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
        app.arr_sel = Some((16.0, 32.0, 0, 1));
        run(&mut app, "edit.loop_selection");
        assert_eq!((app.song.loop_start, app.song.loop_len, app.song.loop_on), want);
    }
}

/// Undo on a control surface while the timeline plays with Automation Arm on writes nothing into a
/// lane, and Redo stays; its fader goes on writing (#1612).
#[test]
fn a_surfaces_undo_is_no_move() {
    use crate::surface::Act;
    let mut app = app();
    app.auto_arm = true;
    app.rv.playing = true;
    app.song.tracks[0].volume_db = -12.0;
    app.song.tracks[0].pan = 0.4;
    app.changed();
    app.finish_edit();
    app.surface_act(Act::Undo);
    app.finish_edit();
    let t = &app.song.tracks[0];
    assert_eq!((t.volume_db == -12.0, t.pan, t.auto.len()), (false, 0.0, 0), "{:?}", t.auto);
    assert!(app.can_redo(), "Redo stays");
    app.surface_act(Act::Volume { strip: 0, db: -5.0 });
    app.finish_edit();
    assert!(app.song.tracks[0].auto_lane(AutoTarget::Volume).is_some(), "the fader writes");
}

/// A take that couldn't be written goes with its Set: after New and Don't Save nothing of it is tried
/// again, and the new Set doesn't ask to be saved (#1613).
#[test]
fn a_take_with_no_file_goes_with_its_set() {
    let dir = crate::test_dir::TestDir::new("takes-1613");
    let mut app = app();
    // (a name no folder can hold, then one that can be written once the other Set is open)
    let at = dir.join("gone\0.wav");
    let sound = Arc::new(AudioData::new(48_000.0, vec![vec![0.1; 480]; 2]));
    let mut c = clip("Take", 1.0, false);
    c.audio = Some(AudioRef { path: at.to_string_lossy().into(), data: Some(sound.clone()) });
    app.song.tracks[0].slots[0] = Some(c);
    app.unsaved_takes = vec![(at, sound)];
    app.take_note = Some("But a recording has no file yet".into());
    app.screenshot = None;
    app.request(Pending2::New);
    assert!(app.pending.take().is_some(), "it asks");
    app.do_action(Pending2::New);
    assert!(app.unsaved_takes.is_empty() && app.take_note.is_none() && !app.modified);
    app.request(Pending2::New);
    assert!(app.pending.is_none(), "the new Set has nothing to save");
}

/// A time selection dragged in the Arrangement, or carried on with the arrow keys, moves the insert
/// marker and leaves the song playing where it is; stopped, the song goes there (#1614).
#[test]
fn a_time_selection_lets_the_song_play_on() {
    for playing in [true, false] {
        let mut app = app();
        app.view = View::Arrange;
        app.main_focus = true;
        (app.arr_snap, app.arr_fixed, app.arr_zoom) = (true, Some(4.0), 20.0);
        let play = |app: &mut App| {
            let mut rt = app.engine.lock();
            (rt.playing, rt.beat, rt.clock) = (playing, 160.0, 160.0);
        };
        play(&mut app);
        let mut h = Harness::new(1400.0, 700.0);
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let lane = app.drop_zones.iter().find(|(_, t)| matches!(t, DropTarget::ArrLane(0, _))).map(|(r, _)| *r).expect("the lane");
        let at = |b: f32| pos2(lane.left() + (b - app.arr_scroll) * app.arr_zoom + 1.0, lane.center().y);
        let (from, to) = (at(16.0), at(32.0));
        h.drag(from, to, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        assert_eq!(app.arr_sel, Some((16.0, 32.0, 0, 0)));
        let beat = |app: &App| app.engine.lock().beat;
        assert_eq!((app.start_marker, beat(&app)), (16.0, if playing { 160.0 } else { 16.0 }), "dragged, playing {playing}");
        play(&mut app);
        assert!(app.arrow_key(Key::ArrowRight, false));
        assert_eq!((app.start_marker, beat(&app)), (20.0, if playing { 160.0 } else { 20.0 }), "with the arrows, playing {playing}");
    }
}

/// An LFO goes on moving a device put in a rack with Group, as its Map button says and unmaps; a
/// modulator itself stays out of racks (#1615).
#[test]
fn a_modulator_reaches_into_racks() {
    let mut app = app();
    let mut gain = app.song.device("stereo_utility").unwrap();
    let k = gain.info().unwrap().params.iter().position(|p| p.id.contains("gain")).expect("a gain") as u8;
    gain.preset = "Level".into();
    let uid = gain.uid;
    let mut lfo = app.song.device("mod_lfo").unwrap();
    lfo.set("rate", 2.0);
    lfo.set("depth", 20.0);
    lfo.toggle_mod_target((uid, k));
    let lu = lfo.uid;
    let level = |app: &App| {
        let (x, _) = crate::engine::render_track(&app.song, 1, 48_000).unwrap();
        let win: Vec<f32> = x.chunks(4_800).map(|c| c.iter().map(|v| v.abs()).sum::<f32>() / c.len() as f32).take(40).collect();
        (x, win)
    };
    let mut h = shown_devices(&mut app, 1, vec![lfo, gain], 420.0);
    let (_, alone) = level(&app);
    let spread = |w: &[f32]| w.iter().copied().fold(0.0, f32::max) / w.iter().copied().fold(f32::MAX, f32::min);
    assert!(spread(&alone) > 1.2, "the LFO is heard: {alone:?}");
    let group = format!("Group {}", crate::commands::keys("edit.group"));
    let pick = |app: &mut App, h: &mut Harness, id: egui::Id, secondary: bool, row: &str| {
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.click_id(id, secondary, &mut view);
        assert!(h.click_label(row, &mut view), "{row}: {:?}", h.labels());
        h.frame(vec![], &mut view);
        h.painted.clone()
    };
    pick(&mut app, &mut h, egui::Id::new(("dtitle", uid)), true, &group);
    pick(&mut app, &mut h, egui::Id::new(("dtitle", lu)), true, &group);
    app.finish_edit();
    assert_eq!(app.song.tracks[1].devices.iter().map(|d| (d.kind.as_str(), d.chains.len())).collect::<Vec<_>>(), [("mod_lfo", 0), ("rack", 1)]);
    let (_, inside) = level(&app);
    assert!(alone.iter().zip(&inside).all(|(a, b)| (a - b).abs() < 1e-4), "moved as before: {inside:?}");
    let name = format!("{} \u{203A} Level: ", app.song.tracks[1].devices[1].display_name());
    let drawn = pick(&mut app, &mut h, egui::Id::new(("modmap", lu)), false, "Mixer");
    assert!(drawn.iter().any(|t| t.starts_with(&name)), "the Map button names it: {drawn:?}");
    let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
    assert!(h.click_label("Unmap All", &mut view), "{:?}", h.labels());
    h.frame(vec![], &mut view);
    drop(view);
    app.finish_edit();
    let (_, still) = level(&app);
    assert!(spread(&still) < 1.01, "{still:?}");
}

/// A click on a key beside the notes picks every note of its pitch, with the keys heard or silent,
/// pressed and let go in frames of their own (#1617).
#[test]
fn a_click_on_a_key_picks_its_notes() {
    for preview in [true, false] {
        let mut app = app();
        let mut c = clip("piece", 8.0, false);
        c.notes = vec![note(60, 0.0, 1.0), note(62, 1.0, 1.0), note(60, 4.0, 1.0)];
        app.song.tracks[0].arrangement.push(ArrClip::new(0.0, 8.0, c));
        app.sel.set_track(TrackRef::Track(0));
        app.pr_preview = preview;
        let mut h = crate::testui::shown_clip(&mut app, 0, 0);
        let keys = h.rect_of(egui::Id::new("pr_keys")).expect("the keys");
        let at = h.placed.iter().find(|(t, _)| t == "C3").map(|(_, r)| pos2(keys.center().x, r.center().y)).unwrap_or_else(|| panic!("C3 is named: {:?}", h.painted));
        h.click(at, false, &mut |ui: &mut egui::Ui| app.detail_view(ui));
        let mut got = app.sel.notes().to_vec();
        got.sort_unstable();
        assert_eq!(got, [0, 2], "preview {preview}");
    }
}

/// A slot's record button on a stopped transport: the take goes on, though the screen hasn't heard of
/// the playing yet (#1618). Stopped, it ends.
#[test]
fn a_slot_take_outlasts_a_late_screen() {
    let mut app = app();
    app.engine.stand_in_input = Some((Ok(()), 0));
    app.song.tracks[1].arm = true;
    app.finish_edit();
    let uid = app.song.tracks[1].uid;
    app.audio_record_into_slot(1, 2);
    assert!(!app.rv.playing && app.engine.lock().playing, "the screen is a frame behind");
    app.audio_input_tick();
    assert_eq!(app.engine.lock().slot_rec.get(&uid), Some(&2), "{}", app.status);
    app.engine.lock().stop();
    app.rv.playing = true;
    app.audio_input_tick();
    assert!(app.engine.lock().slot_rec.is_empty());
}

/// A device picked with the arrow keys, or by Hot-Swap, is what Delete takes, not the clip picked
/// before it (#1619).
#[test]
fn a_device_picked_by_key_is_what_delete_takes() {
    let ways: [Way; 2] = [
        ("the arrows", |a| {
            a.dev_focus = true;
            assert!(a.arrow_key(Key::ArrowRight, false));
        }),
        ("Hot-Swap", |a| a.start_hot_swap(TrackRef::Track(1), 0)),
    ];
    for (what, way) in ways {
        let mut app = app();
        app.song.tracks[1].devices = ["chorus", "overdrive"].map(|k| app.song.device(k).unwrap()).into();
        app.finish_edit();
        app.view = View::Arrange;
        app.sel.set_track(TrackRef::Track(1));
        app.sel.set_clip(Some(ClipSel::Arr(1, 0)));
        (app.show_detail, app.detail) = (true, DetailMode::Devices);
        way(&mut app);
        run(&mut app, "edit.delete");
        assert_eq!(app.song.tracks[1].arrangement.len(), 1, "{what}: the clip stays");
        assert_eq!(app.song.tracks[1].devices.iter().map(|d| d.kind.as_str()).collect::<Vec<_>>(), ["overdrive"], "{what}");
    }
}

/// Extract Chain takes the Arrangement's automation of the chain's devices along, and names what can't
/// move them any more: the rack's macro, an LFO on the track, a clip's envelope (#1621).
#[test]
fn an_extracted_chain_keeps_its_automation() {
    let mut app = app();
    let (inner, other) = (app.song.device("chorus").unwrap(), app.song.device("chorus").unwrap());
    let (iu, ou) = (inner.uid, other.uid);
    let mut rack = app.song.device("rack").unwrap();
    rack.chains = vec![Chain { name: "Rest".into(), devices: vec![other], ..Default::default() }, Chain { name: "Wet".into(), devices: vec![inner], ..Default::default() }];
    rack.macro_maps = vec![MacroMap { mac: 2, chain: 1, dev: 0, param: 0, lo: 0.0, hi: 1.0 }, MacroMap { mac: 0, chain: 0, dev: 0, param: 0, lo: 0.0, hi: 1.0 }];
    let row = egui::Id::new(("rk_ch", rack.uid, 1usize));
    let mut lfo = app.song.device("mod_lfo").unwrap();
    lfo.preset = "Wobble".into();
    lfo.toggle_mod_target((iu, 1));
    let lane = |dev: u64| AutoLane { target: AutoTarget::Device { dev, param: 0 }, points: vec![AutoPoint { beat: 0.0, value: 0.3, curve: 0.0 }], unlinked: 0.0 };
    let t = &mut app.song.tracks[1];
    t.auto = vec![lane(iu), lane(ou)];
    t.arrangement[0].clip.envelopes = vec![lane(iu), lane(ou)];
    let mut h = shown_devices(&mut app, 1, vec![lfo, rack], 420.0);
    let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
    h.click_id(row, true, &mut view);
    assert!(h.click_label("Extract Chain", &mut view), "{:?}", h.labels());
    drop(view);
    app.finish_edit();
    let (old, new) = (&app.song.tracks[1], &app.song.tracks[2]);
    assert_eq!((&old.auto, &new.auto), (&vec![lane(ou)], &vec![lane(iu)]), "{}", app.status);
    assert_eq!((new.devices[0].uid, old.devices[1].chains.len(), old.devices[1].macro_maps.len()), (iu, 1, 1));
    assert!(old.devices[0].mod_targets().is_empty() && old.arrangement[0].clip.envelopes == [lane(ou)]);
    assert!(app.status.contains("No longer moving its devices: Macro 3, Wobble, the clips' envelopes."), "{}", app.status);
}

/// Edit > Duplicate and Delete in the menu bar act on a scene picked in the Main column, a device on
/// Main and a return track, as their keys do (#1622).
#[test]
fn the_edit_menu_takes_what_its_keys_take() {
    let edit = |app: &mut App, scene: bool, row: &str| {
        app.view = View::Session;
        app.finish_edit();
        let mut h = Harness::new(1400.0, 800.0);
        let mut view = |ui: &mut egui::Ui| {
            let (bar, rest) = ui.max_rect().split_top_bottom_at_y(30.0);
            app.menu_bar(&mut ui.new_child(egui::UiBuilder::new().max_rect(bar)));
            app.session_view(&mut ui.new_child(egui::UiBuilder::new().max_rect(rest)));
        };
        if scene {
            h.click_id(egui::Id::new(("scene", 1usize)), false, &mut view);
        }
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let keys = crate::commands::keys(if row == "Delete" { "edit.delete" } else { "edit.duplicate" });
        for l in ["Edit", &format!("{row} {keys}")] {
            assert!(h.click_label(l, &mut view), "{l}: {:?}", h.labels());
        }
        drop(view);
        app.finish_edit();
    };
    for (row, by) in [("Duplicate", 1i32), ("Delete", -1)] {
        // a scene, with Main selected
        let mut app = app();
        app.sel.set_track(TrackRef::Master);
        let (was, tracks) = (app.song.scenes.len() as i32, app.song.tracks.len());
        edit(&mut app, true, row);
        assert_eq!((app.song.scenes.len() as i32, app.song.tracks.len()), (was + by, tracks), "{row}: the scene");
        // a device on Main
        let d = app.song.device("chorus").unwrap();
        app.song.master.devices = vec![d];
        app.sel.set_track(TrackRef::Master);
        app.sel.set_device(Some(0));
        app.sel_scene = None;
        edit(&mut app, false, row);
        assert_eq!(app.song.master.devices.len() as i32, 1 + by, "{row}: the device");
        // a return track
        app.sel.set_device(None);
        app.song.add_return();
        app.sel.set_track(TrackRef::Return(0));
        app.head_sel_at = Some((TrackRef::Return(0), None));
        let was = app.song.returns.len() as i32;
        edit(&mut app, false, row);
        assert_eq!(app.song.returns.len() as i32, was + by, "{row}: the return track");
    }
}

/// The browser's sidebar scrolls when it is taller than the window: the last folder added can be
/// opened (#1623).
#[test]
fn the_last_place_can_be_reached() {
    let mut app = app();
    app.prefs.places = (0..12).map(|k| format!("nowhere-1623/folder {k}")).collect();
    let mut h = Harness::new(520.0, 360.0);
    let mut view = |ui: &mut egui::Ui| app.browser(ui);
    h.frame(vec![], &mut view);
    h.frame(vec![], &mut view);
    let seen = |h: &Harness, t: &str| h.placed.iter().zip(&h.cut).find(|((s, _), _)| s == t).map(|((_, r), cut)| (*r, cut.contains_rect(*r)));
    assert!(seen(&h, "folder 11").is_none_or(|s| !s.1), "it doesn't fit");
    let wheel = || egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -200.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel };
    h.frame(vec![egui::Event::PointerMoved(pos2(40.0, 200.0))], &mut view);
    for _ in 0..12 {
        h.frame(vec![wheel()], &mut view);
    }
    for _ in 0..20 {
        h.frame(vec![], &mut view);
    }
    let (r, shown) = seen(&h, "folder 11").expect("the last folder is drawn");
    assert!(shown && seen(&h, "Add Folder...").is_some_and(|s| s.1), "{r:?}");
    h.click(r.center(), false, &mut view);
    drop(view);
    assert_eq!(app.browser_cat, "folder:nowhere-1623/folder 11");
}

/// The samples in a folder the person added are in Samples, as the Sound Libraries window says, each
/// once though the same folder is the sample folder too (#1624).
#[test]
fn added_folders_are_in_samples() {
    let dir = crate::test_dir::TestDir::new("samples-1624");
    for f in ["zz1624 Kick.wav", "zz1624 notes.txt"] {
        std::fs::write(dir.join(f), b"x").unwrap();
    }
    for also in [false, true] {
        let mut app = app();
        app.prefs.places = vec![dir.path().to_string_lossy().into_owned()];
        app.prefs.show_ext = true;
        if also {
            app.set_sample_dir(dir.path().to_path_buf());
        }
        app.browser_go("Samples");
        app.browser_filter = "zz1624".into();
        let mut h = Harness::new(900.0, 700.0);
        let mut view = |ui: &mut egui::Ui| app.browser(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let rows: Vec<&String> = h.painted.iter().filter(|t| t.contains("zz1624 ")).collect();
        assert_eq!(rows, ["zz1624 Kick.wav"], "the sample folder too: {also}");
    }
}

/// A modulator moves a control that a macro has too, around where the macro puts it, standing in front of
/// the rack or after it (#1754).
#[test]
fn a_modulator_moves_what_a_macro_has() {
    use crate::model::{Chain, MacroMap};
    for after in [false, true] {
        for (knob, moved) in [(64.0, true), (20.0, true), (64.0, false)] {
            let play = |by_macro: bool| {
                let mut app = app();
                let mut gain = app.song.device("stereo_utility").unwrap();
                let k = gain.info().unwrap().params.iter().position(|p| p.id.contains("gain")).unwrap();
                let pi = gain.info().unwrap().params[k].clone();
                // (with no macro the control itself stands where the macro puts it)
                gain.set(pi.id, pi.from_normalized(if by_macro { 0.9 } else { 0.3 + 0.4 * knob / 127.0 }));
                let uid = gain.uid;
                let mut rack = app.song.device("rack").unwrap();
                rack.chains = vec![Chain { name: "One".into(), devices: vec![gain], ..Default::default() }];
                rack.set("macro1", knob);
                if by_macro {
                    rack.macro_maps = vec![MacroMap { mac: 0, chain: 0, dev: 0, param: k, lo: 0.3, hi: 0.7 }];
                }
                let mut lfo = app.song.device("mod_lfo").unwrap();
                lfo.set("rate", 2.0);
                lfo.set("depth", 15.0);
                if moved {
                    lfo.toggle_mod_target((uid, k as u8));
                }
                app.song.tracks[1].devices = if after { vec![rack, lfo] } else { vec![lfo, rack] };
                app.song.fix();
                crate::engine::render_track(&app.song, 1, 48_000).unwrap().0
            };
            let (want, got) = (play(false), play(true));
            let level: Vec<f32> = want.chunks(4_800).take(20).map(|c| c.iter().fold(0.0f32, louder)).collect();
            let (low, high) = level.iter().fold((f32::MAX, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
            assert!(low > 0.0 && (high > low * 1.2) == moved, "{level:?}");
            // (from the second block on: the first thing a control does is go where it stands)
            let off = want.iter().zip(&got).skip(20_000).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(off < 1e-3 * high, "after the rack: {after}, macro at {knob}, mapped: {moved}: {off} of {high}");
        }
    }
}

/// Two modulators on one control of a device in a rack, one before the rack and one after it, both move it,
/// with a macro on it or none: only the one before was heard (#1878). One standing after the rack moves it
/// a block later, no more.
#[test]
fn modulators_on_both_sides_of_a_rack_add_up() {
    use crate::model::{Chain, MacroMap};
    // (where the rack stands among the two)
    let play = |rack_at: usize, by_macro: bool, both: bool| {
        let mut app = app();
        let mut gain = app.song.device("stereo_utility").unwrap();
        let k = gain.info().unwrap().params.iter().position(|p| p.id.contains("gain")).unwrap();
        let pi = gain.info().unwrap().params[k].clone();
        gain.set(pi.id, pi.from_normalized(if by_macro { 0.9 } else { 0.5 }));
        let uid = gain.uid;
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![Chain { name: "One".into(), devices: vec![gain], ..Default::default() }];
        rack.set("macro1", 127.0);
        if by_macro {
            rack.macro_maps = vec![MacroMap { mac: 0, chain: 0, dev: 0, param: k, lo: 0.3, hi: 0.5 }];
        }
        let lfo = |app: &mut App, rate: f32, depth: f32| {
            let mut l = app.song.device("mod_lfo").unwrap();
            l.set("rate", rate);
            l.set("depth", depth);
            l.toggle_mod_target((uid, k as u8));
            l
        };
        let mut devices = vec![lfo(&mut app, 2.0, 6.0)];
        if both {
            devices.push(lfo(&mut app, 0.7, 9.0));
        }
        devices.insert(rack_at, rack);
        app.song.tracks[1].devices = devices;
        app.song.fix();
        crate::engine::render_track(&app.song, 1, 48_000).unwrap().0
    };
    let apart = |a: &[f32], b: &[f32]| a.iter().zip(b).skip(2_000).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    let want = play(2, false, true);
    let high = want.iter().fold(0.0f32, louder);
    assert!(apart(&want, &play(1, false, false)) > 0.15 * high, "the second one is heard");
    for by_macro in [false, true] {
        for rack_at in [0, 1, 2] {
            let off = apart(&want, &play(rack_at, by_macro, true));
            assert!(off < 0.04 * high, "the rack at {rack_at}, a macro: {by_macro}: {off} of {high}");
        }
    }
}

/// A file in two of the added folders - one inside the other - is in Samples and Drums once, so the Down
/// arrow goes past it (#1835), and two of a name say where each is (#1839).
#[test]
fn samples_are_listed_once_and_told_apart() {
    let dir = crate::test_dir::TestDir::new("samples-1835");
    let place = dir.join("zzSounds");
    for f in ["808/zz Kick.wav", "909/zz Kick.wav", "909/zz Snare.wav", "zz Hat.wav"] {
        let f = place.join(f);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, b"x").unwrap();
    }
    let sep = std::path::MAIN_SEPARATOR;
    let want = [format!("zzSounds{sep}808{sep}zz Kick"), format!("zzSounds{sep}909{sep}zz Kick"), "zz Hat".into(), "zz Snare".into()];
    for list in ["Samples", "Drums"] {
        for first in [0, 1] {
            let mut app = app();
            let mut places = vec![place.to_string_lossy().into_owned(), place.join("909").to_string_lossy().into_owned()];
            places.rotate_left(first);
            app.prefs.places = places;
            app.browser_go(list);
            app.browser_filter = "zz".into();
            app.main_focus = false;
            let mut h = Harness::new(900.0, 700.0);
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.browser(ui));
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.browser(ui));
            let mut rows: Vec<String> = h.painted.iter().filter(|t| t.contains("zz ")).map(|t| t.trim_end_matches(".wav").to_string()).collect();
            let shown = rows.clone();
            rows.sort();
            let mut sorted = want.to_vec();
            sorted.sort();
            assert_eq!(rows, sorted, "{list}");
            // (from the first to the last, one row a press)
            app.browser_sel = None;
            app.browser_sel_key = None;
            h.click_label(&h.painted.iter().find(|t| t.trim_end_matches(".wav") == shown[0]).unwrap().clone(), &mut |ui: &mut egui::Ui| app.browser(ui));
            let mut went = vec![app.browser_sel.clone().unwrap_or_default().trim_end_matches(".wav").to_string()];
            for _ in 1..shown.len() {
                let key = |pressed| egui::Event::Key { key: Key::ArrowDown, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
                h.frame(vec![key(true), key(false)], &mut |ui: &mut egui::Ui| app.browser(ui));
                went.push(app.browser_sel.clone().unwrap_or_default().trim_end_matches(".wav").to_string());
            }
            assert_eq!(went, shown, "{list}: the arrow key");
        }
    }
}

/// Two added folders of one name, and the Settings sample folder's own files beside them: no two rows of
/// a list read the same (#1839).
#[test]
fn samples_of_folders_with_one_name_are_told_apart() {
    let dir = crate::test_dir::TestDir::new("samples-1839");
    let p = |parts: &str| parts.replace('/', std::path::MAIN_SEPARATOR_STR);
    let file = |f: &str| {
        let f = dir.join(p(f));
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, b"x").unwrap();
        f
    };
    for f in ["A/Drums/zz Kick.wav", "B/Drums/zz Kick.wav", "B/Drums/zz Hat.wav"] {
        file(f);
    }
    let own = [file("Mine/zz Kick.wav"), file("Mine/Drums/zz Kick.wav")];
    for (places, mine, want) in [
        (vec!["A/Drums", "B/Drums"], 0, vec!["A/Drums/zz Kick", "B/Drums/zz Kick", "zz Hat"]),
        (vec!["A/Drums"], 1, vec!["Drums/zz Kick", "zz Kick"]),
        (vec!["A/Drums"], 2, vec!["A/Drums/zz Kick", "Drums/zz Kick", "zz Kick"]),
    ] {
        for list in ["Samples", "Drums"] {
            let mut app = app();
            app.prefs.places = places.iter().map(|f| dir.join(p(f)).to_string_lossy().into_owned()).collect();
            app.sample_dir = Some(dir.join("Mine"));
            app.sample_files = own[..mine].to_vec();
            app.browser_go(list);
            app.browser_filter = "zz".into();
            let mut h = Harness::new(900.0, 700.0);
            (0..2).for_each(|_| h.frame(vec![], &mut |ui: &mut egui::Ui| app.browser(ui)));
            let mut rows: Vec<String> = h.painted.iter().filter(|t| t.contains("zz ")).map(|t| t.trim_end_matches(".wav").to_string()).collect();
            rows.sort();
            // (Drums lists the added folders' alone)
            let want: Vec<String> = if list == "Samples" || mine == 0 { want.iter().map(|w| p(w)).collect() } else { vec!["zz Kick".into()] };
            let ends = |r: &String, w: &String| r == w || r.ends_with(w.as_str()) && mine == 0;
            assert!(rows.len() == want.len() && rows.iter().zip(&want).all(|(r, w)| ends(r, w)), "{list}, {places:?} and {mine}: {rows:?}, not {want:?}");
        }
    }
}

/// With Show File Extensions off, two files of one name and two kinds read alike, so each says where it is;
/// with them shown they don't, and need no folder. Where both lie in one folder each keeps its extension,
/// and says its folder only when another has the name too; in the folder's own list and in Favorites they
/// keep it as well (#1892).
#[test]
fn samples_of_two_kinds_are_told_apart_without_extensions() {
    let dir = crate::test_dir::TestDir::new("samples-1892");
    for f in ["E/zz Snare.wav", "F/zz Snare.aif", "F/zz Hat.wav", "G/zz Clap.wav", "G/zz Clap.aif", "G/zz Kick.wav", "G/zz Kick.aif", "G/zz Kick.flac", "H/zz Kick.wav"] {
        let f = dir.join(f);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, b"x").unwrap();
    }
    let at = |f: &str| dir.join(f).to_string_lossy().into_owned();
    let names = |v: &[&str]| v.iter().map(|s| s.replace('/', std::path::MAIN_SEPARATOR_STR)).collect::<Vec<_>>();
    let apart = names(&["E/zz Snare", "F/zz Snare", "G/zz Kick.aif", "G/zz Kick.flac", "G/zz Kick.wav", "H/zz Kick", "zz Clap.aif", "zz Clap.wav", "zz Hat"]);
    let shown = names(&["G/zz Kick.wav", "H/zz Kick.wav", "zz Clap.aif", "zz Clap.wav", "zz Hat.wav", "zz Kick.aif", "zz Kick.flac", "zz Snare.aif", "zz Snare.wav"]);
    let folder = format!("folder:{}", at("G"));
    for (ext, want) in [(false, apart), (true, shown)] {
        for list in ["Samples", "Drums", &folder, "Favorites"] {
            let mut app = app();
            app.prefs.show_ext = ext;
            app.prefs.places = ["E", "F", "G", "H"].map(at).to_vec();
            if list == "Favorites" {
                // (of folders that aren't in the browser any more)
                app.prefs.places.clear();
                app.prefs.favorites = ["G/zz Clap.wav", "G/zz Clap.aif", "F/zz Hat.wav"].map(|f| format!("file:{}", at(f))).to_vec();
            }
            app.browser_go(list);
            app.browser_filter = "zz".into();
            let mut h = Harness::new(900.0, 700.0);
            (0..2).for_each(|_| h.frame(vec![], &mut |ui: &mut egui::Ui| app.browser(ui)));
            let mut rows: Vec<String> = h.painted.iter().filter(|t| t.contains("zz ")).cloned().collect();
            rows.sort();
            let want = match list {
                "Samples" | "Drums" => want.clone(),
                "Favorites" => names(&["zz Clap.aif", "zz Clap.wav", if ext { "zz Hat.wav" } else { "zz Hat" }]),
                _ => names(&["zz Clap.aif", "zz Clap.wav", "zz Kick.aif", "zz Kick.flac", "zz Kick.wav"]),
            };
            assert_eq!(rows, want, "{list}, extensions shown: {ext}");
        }
    }
}

/// A pad tuned 36 semitones down, as an imported one can be, goes on from there when its Transpose knob
/// is turned a little: it jumped to 23 down (#1625).
#[test]
fn a_far_tuned_pad_is_nudged_from_where_it_is() {
    for (tune, by) in [(-36.0f32, -4.0f32), (36.0, 4.0)] {
        let mut app = app();
        let t = app.song.tracks[0].uid;
        let mut kit = app.song.device("drum_kit").unwrap();
        kit.pads = vec![Some(crate::model::AudioRef { path: "pad.wav".into(), data: None })];
        kit.pad_mix = vec![crate::model::PadMix { tune, ..Default::default() }];
        kit.sel_pad = 0;
        let d = kit.clone();
        let mut nd = kit;
        let mut h = Harness::new(1400.0, 420.0);
        let body = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let at = h.rect_of(egui::Id::new(("kitknob", d.uid, 0usize, 2usize))).expect("the Transpose knob").center();
        h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
        h.frame(vec![button(at, true)], &mut view);
        h.frame(vec![egui::Event::PointerMoved(at + vec2(0.0, by))], &mut view);
        h.frame(vec![button(at + vec2(0.0, by), false)], &mut view);
        drop(view);
        let now = nd.pad_mix[0].tune;
        assert!(changed && now != tune && (now - tune).abs() <= 6.0, "{tune} to {now}");
    }
}

/// The Clip Overview draws the part of the file the clip plays, across the strip: a loud 4 beats at the
/// start of a long quiet recording fill it, and a clip of the quiet rest has none of them (#1626).
#[test]
fn the_clip_overview_shows_the_clips_own_sound() {
    let mut app = app();
    // (4 beats are 2 s)
    let x: Vec<f32> = (0..48_000 * 40).map(|i| if i < 96_000 { 0.8 } else { 0.05 } * if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
    let mut c = clip("part", 4.0, true);
    c.audio = Some(AudioRef { path: "long.wav".into(), data: Some(Arc::new(AudioData::new(48_000.0, vec![x]))) });
    app.song.tracks[1].slots[0] = Some(c);
    app.sel.set_clip(Some(ClipSel::Slot(1, 0)));
    let tall = |app: &mut App| {
        let mut h = Harness::new(1600.0, 30.0);
        let mut view = |ui: &mut egui::Ui| app.status_bar(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let strip = h.rect_of(egui::Id::new("sb_clipview")).expect("the overview");
        let heights = |from: f32, to: f32| -> Vec<f32> {
            let x = |f: f32| strip.left() + f * strip.width();
            h.lines.iter().filter(|(l, _)| l[0].x == l[1].x && l[0].x > x(from) && l[0].x < x(to)).map(|(l, _)| (l[0].y - l[1].y).abs()).collect()
        };
        let mean = |v: Vec<f32>| v.iter().sum::<f32>() / v.len().max(1) as f32;
        (mean(heights(0.1, 0.4)), mean(heights(0.6, 0.9)))
    };
    let (a, b) = tall(&mut app);
    assert!(a > 6.0 && b > 6.0, "loud all the way: {a} {b}");
    // (the same, 8 beats long: loud, then quiet)
    app.song.tracks[1].slots[0].as_mut().unwrap().length = 8.0;
    let (a, b) = tall(&mut app);
    assert!(a > 6.0 && b < 3.0 && b > 0.0, "loud, then quiet: {a} {b}");
}

/// The Auto Pan's display draws the wave its sound follows, for each Waveform choice (#1627).
#[test]
fn the_auto_pans_display_draws_what_is_heard() {
    let mut app = app();
    let choices = app.song.device("auto_pan").unwrap().info().unwrap().params.iter().find(|p| p.id == "waveform").unwrap().max as usize;
    assert_eq!(choices, 6);
    for w in 0..=choices {
        let mut d = app.song.device("auto_pan").unwrap();
        for (id, v) in [("rate", 60.0), ("duration", 2.0), ("link_tempo", 0.0), ("width", 100.0), ("waveform", w as f32)] {
            d.set(id, v);
        }
        let mut p = super::picks_tests::plugin_of(&d);
        // the side it is on, a hundred times a second, over its second cycle (past its start)
        let heard: Vec<f32> = (0..200)
            .map(|_| {
                let mut io = vec![vec![0.5; 480], vec![0.5; 480]];
                p.process(&mut io, 480);
                let of = |c: &[f32]| c.iter().map(|v| v * v).sum::<f32>();
                (of(&io[1]) - of(&io[0])) / (of(&io[0]) + of(&io[1])).max(1e-9)
            })
            .skip(100)
            .collect();
        let h = shown_devices(&mut app, 1, vec![d], 420.0);
        // (two cycles wide: the first of them)
        let line = h.paths.iter().filter(|l| l.len() > 60 && l.windows(2).all(|p| (p[1].x - p[0].x - 1.0).abs() < 1e-3)).max_by_key(|l| l.len()).expect("the wave");
        let n = line.len() as f32 / 2.0;
        let drawn: Vec<f32> = (0..100).map(|k| -line[((k as f32 + 0.5) / 100.0 * n) as usize].y).collect();
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let (ma, mb) = (mean(&heard), mean(&drawn));
        let dot = |f: &dyn Fn(f32, f32) -> f32| heard.iter().zip(&drawn).map(|(a, b)| f(a - ma, b - mb)).sum::<f32>();
        let alike = dot(&|a, b| a * b) / (dot(&|a, _| a * a) * dot(&|_, b| b * b)).sqrt();
        assert!(alike > 0.96, "waveform {w}: {alike}");
    }
}

/// Next and Previous Locator go from what is heard: with Delay Compensation's wait the locator about to
/// be heard was skipped, and Previous went to one not heard yet (#1822). Pressed again before the jump is
/// heard, they go on from there.
#[test]
fn locators_are_counted_from_what_is_heard() {
    let mut app = app();
    app.song.tempo = 120.0;
    app.song.locators = [4.0, 16.0, 24.0, 32.0].map(|beat| crate::model::Locator { beat, name: "L".into() }).into();
    app.song.tracks[1].delay_ms = -200.0;
    app.song.fix();
    app.finish_edit();
    app.engine.lock().rebuild_at(48_000.0);
    app.engine.sync_song(&app.song);
    // (played up to where beat 15.8 is heard: the transport is at 16.2)
    let play = |app: &mut App| {
        app.engine.lock().render(64);
        app.set_position(12.0);
        app.play();
        for _ in 0..(4.2 * 375.0) as usize {
            app.engine.lock().render(64);
        }
        app.engine.lock().publish();
        app.read_engine(1.0);
        assert!((app.rv.heard().0 - 15.8).abs() < 0.02 && (app.rv.beat - 16.2).abs() < 0.02, "{} at {}", app.rv.heard().0, app.rv.beat);
    };
    let at = |app: &App| app.engine.lock().beat;
    app.view = View::Arrange;
    let mut h = Harness::new(1400.0, 700.0);
    h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
    h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
    // (its buttons over the track headers)
    let mut jump = |app: &mut App, which: usize| {
        let b = h.rect_of(egui::Id::new(("loc_jump", which))).expect("the button").center();
        h.click(b, false, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
    };
    let (previous, next) = (0, 1);
    play(&mut app);
    jump(&mut app, next);
    assert_eq!(at(&app), 16.0);
    // (again at once, and a few blocks on, before any of it is heard)
    jump(&mut app, next);
    assert_eq!(at(&app), 24.0);
    for _ in 0..20 {
        app.engine.lock().render(64);
    }
    app.engine.lock().publish();
    app.read_engine(1.1);
    jump(&mut app, next);
    assert_eq!(at(&app), 32.0);
    app.stop();
    app.read_engine(1.2);
    play(&mut app);
    jump(&mut app, previous);
    assert_eq!(at(&app), 4.0);
}
