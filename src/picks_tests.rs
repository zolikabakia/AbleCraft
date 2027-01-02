//! Tests of what the edit commands take (the notes being edited, the clip on screen), of edits that
//! change nothing, and of what a stem, a freeze and a bounce hold.

use super::*;
use crate::dsp_common::test_util::louder;
use crate::model::{AutoLane, AutoPoint, AutoTarget, Chain};
use crate::testui::Harness;

/// A command, by name.
pub(super) type Way = (&'static str, fn(&mut App));
/// Something done to the program, by name.
pub(super) type Act<'a> = (&'a str, &'a dyn Fn(&mut App));

pub(super) fn note(pitch: u8, start: f64, len: f64) -> Note {
    Note { pitch, start, len, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }
}

/// A clip of notes, or of `beats` beats of a steady 0.5 at 120 BPM.
pub(super) fn clip(name: &str, beats: f64, audio: bool) -> Clip {
    let mut c = Clip::midi(name, [200, 90, 40], beats);
    if audio {
        c.audio = Some(AudioRef { path: "steady.wav".into(), data: Some(Arc::new(AudioData::new(48_000.0, vec![vec![0.5; (beats * 24_000.0) as usize]]))) });
        c.gain_db = 0.0;
    } else {
        c.notes = (0..beats as usize).map(|k| note(60 + k as u8 % 12, k as f64, 0.5)).collect();
    }
    c
}

/// A MIDI track with a clip in its first slot, an audio track with one in the Arrangement.
pub(super) fn app() -> App {
    let mut app = App::for_tests();
    app.song = Song::empty();
    app.song.tempo = 120.0;
    app.song.add_track(TrackKind::Midi, 0);
    app.song.add_track(TrackKind::Audio, 1);
    app.song.fix();
    app.song.tracks[0].slots[0] = Some(clip("slot", 4.0, false));
    app.song.tracks[1].arrangement.push(ArrClip::new(0.0, 8.0, clip("piece", 8.0, true)));
    app.changed();
    app.finish_edit();
    app.keys_on = false;
    app
}

pub(super) fn run(app: &mut App, id: &str) {
    app.run_command(&egui::Context::default(), id);
}

/// The next file dialog of `app`, the `k`th of this test, is answered with `path`.
pub(super) fn answer(app: &mut App, k: u64, path: impl AsRef<std::path::Path>) {
    // (one dialog a frame per place that asks: each is asked in a frame of its own)
    app.frame_count = 100 + k;
    let path = path.as_ref().to_path_buf();
    app.dialogs.set_override(Some(Box::new(move |_| craft_dialogs::Answer::Paths(vec![path.clone()]))));
}

/// Takes the answers the dialogs got.
pub(super) fn answered(app: &mut App) {
    for _ in 0..3 {
        app.dialogs.show_pending(None::<&eframe::Frame>);
        app.file_dialog_answers(&egui::Context::default());
    }
}

/// Device `d` as it plays: a processor of its kind with its settings, ready for blocks of 480.
pub(super) fn plugin_of(d: &Device) -> Box<dyn soundcraft_dsp::Plugin> {
    let mut p = crate::fx::create(&d.kind).unwrap();
    for (pi, v) in d.info().unwrap().params.iter().zip(&d.params) {
        p.set_param(pi.id, *v);
    }
    p.prepare(48_000.0, 480, 2);
    p
}

/// The key `key` pressed and let go, as the window gets it.
fn press(app: &mut App, key: egui::Key) {
    let ev = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
    egui::Context::default().run_ui(egui::RawInput { events: vec![ev(true), ev(false)], focused: true, ..Default::default() }, |ui| app.handle_keys(ui.ctx())).drop_without_applying_deltas();
}

/// A clip pasted in the Arrangement while the song plays somewhere else moves the insert marker past it
/// and leaves the song playing on: it jumped to the marker (#1557). Stopped, the song goes there too.
#[test]
fn pasting_while_it_plays_plays_on() {
    for playing in [true, false] {
        let mut app = app();
        app.view = View::Arrange;
        app.sel.set_clip(Some(ClipSel::Arr(1, 0)));
        run(&mut app, "edit.copy");
        app.set_position(20.0);
        app.sel.set_clip(None);
        app.sel.set_track(TrackRef::Track(1));
        if playing {
            let mut rt = app.engine.lock();
            (rt.playing, rt.beat, rt.clock) = (true, 80.0, 80.0);
        }
        run(&mut app, "edit.paste");
        assert_eq!(app.song.tracks[1].arrangement.iter().map(|a| a.start).collect::<Vec<_>>(), [0.0, 20.0], "{}", app.status);
        assert_eq!((app.start_marker, app.engine.lock().beat), (28.0, if playing { 80.0 } else { 28.0 }), "playing {playing}");
        // (Select Track Content too - #1576)
        app.song.tracks[1].arrangement.remove(0);
        app.finish_edit();
        let mut h = Harness::new(400.0, 1200.0);
        let mut view = |ui: &mut egui::Ui| app.track_menu(ui, TrackRef::Track(1), true);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.click_label("Select Track Content", &mut view), "{:?}", h.labels());
        assert_eq!(app.arr_sel, Some((20.0, 28.0, 1, 1)));
        assert_eq!((app.start_marker, app.engine.lock().beat), (20.0, if playing { 80.0 } else { 20.0 }), "the content selected, playing {playing}");
    }
}

/// A duplicated scene keeps the stop buttons taken out of it, and launched it leaves playing what the
/// scene does (#1555) - on a frozen track too.
#[test]
fn a_duplicated_scene_keeps_its_stop_buttons() {
    for frozen in [false, true] {
        let mut app = app();
        app.view = View::Session;
        app.toggle_stop_button(0, 1);
        if frozen {
            app.song.tracks[0].frozen = Some(Box::new(app.song.tracks[0].clone()));
        }
        app.finish_edit();
        app.duplicate_scene(1);
        app.finish_edit();
        assert_eq!(app.song.tracks.iter().map(|t| t.no_stop[..4].to_vec()).collect::<Vec<_>>(), [[false, true, true, false], [false; 4]], "frozen {frozen}");
        let uid = app.song.tracks[0].uid;
        let mut rt = app.engine.lock();
        rt.sync(&app.song);
        rt.launch(uid, 0);
        rt.render(48_000);
        rt.launch_scene(2);
        rt.render(48_000 * 3);
        assert!(rt.tracks[&uid].playing.is_some(), "frozen {frozen}: it plays on");
    }
}

/// A block of slots picked with Shift stays on the slots picked when a scene comes, goes or moves in or
/// around it, or is let go; Delete then takes the clips picked and no other (#1549).
#[test]
fn a_shift_block_stays_on_its_slots() {
    type Edit = (&'static str, fn(&mut App), &'static [&'static str]);
    let edits: [Edit; 5] = [
        ("a scene put in inside it", |a| { a.song.scenes[0].name = "x".into(); a.insert_scene() }, &["e"]),
        ("a scene deleted inside it", |a| a.delete_scene(2), &["e"]),
        ("the corner's scene deleted", |a| a.delete_scene(3), &["b", "c", "e"]),
        // (its clips were never picked: the block is let go - #1576)
        ("a scene duplicated inside it", |a| a.duplicate_scene(1), &["b", "b", "c", "d", "e"]),
        ("a track put in before it", |a| { a.insert_track_at_end(TrackKind::Midi); }, &["e"]),
    ];
    for (what, edit, left) in edits {
        let mut app = app();
        app.view = View::Session;
        for (s, n) in ["a", "b", "c", "d", "e"].iter().enumerate() {
            app.song.tracks[0].slots[s] = Some(clip(n, 4.0, false));
        }
        app.changed();
        app.finish_edit();
        // row 4 clicked, then row 1 with Shift
        app.sel.set_slot_block((0, 3), (0, 0));
        app.finish_edit();
        app.keep_selection();
        let (clip_was, picks) = (app.sel.clip(), app.sel.clone());
        edit(&mut app);
        // (what an assistant does leaves the selection alone)
        if app.sel.clip() != clip_was {
            app.sel = picks;
        }
        app.finish_edit();
        app.keep_selection();
        run(&mut app, "edit.delete");
        app.finish_edit();
        let names: Vec<&str> = app.song.tracks[0].slots.iter().flatten().map(|c| c.name.as_str()).collect();
        assert_eq!(names, left, "{what}");
    }
}

/// Cut and Copy take the notes of the note editor only while it is what is worked in, as Delete
/// does: with the panel closed, or a click elsewhere since, the picked clip (#1371).
#[test]
fn cut_takes_notes_only_in_the_note_editor() {
    for (open, focus, mode, notes) in [(true, true, DetailMode::Clip, true), (false, true, DetailMode::Clip, false), (true, false, DetailMode::Clip, false), (true, true, DetailMode::Devices, false)] {
        for cut in [true, false] {
            let mut app = app();
            app.view = View::Session;
            app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
            app.sel.set_notes(vec![0, 1]);
            (app.show_detail, app.pr_focus, app.detail) = (open, focus, mode);
            run(&mut app, if cut { "edit.cut" } else { "edit.copy" });
            let left = app.song.tracks[0].slots[0].as_ref().map(|c| c.notes.len());
            let what = format!("open {open}, clicked last {focus}, the Clip View {}, cut {cut}", mode == DetailMode::Clip);
            assert_eq!(matches!(app.clipboard, Some(Clipboard::Notes(_))), notes, "{what}");
            assert_eq!(left, match (cut, notes) {
                (false, _) => Some(4),
                (true, true) => Some(2),
                (true, false) => None,
            }, "{what}");
        }
    }
    // Select All in the Clip View: its notes are what is worked on then
    let mut app = app();
    app.view = View::Session;
    app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
    (app.show_detail, app.pr_focus, app.detail) = (true, false, DetailMode::Clip);
    run(&mut app, "edit.select_all");
    run(&mut app, "edit.cut");
    assert_eq!(app.song.tracks[0].slots[0].as_ref().map(|c| c.notes.len()), Some(0));
}

/// Duplicate in a note's right-click menu, and Ctrl+D while notes are edited, repeat the picked
/// notes right after themselves, and pick the copies; the clip isn't duplicated (#1372).
#[test]
fn duplicate_repeats_the_picked_notes() {
    for menu in [true, false] {
        let mut app = app();
        let scenes = app.song.scenes.len();
        app.view = View::Session;
        app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
        app.sel.set_editor(Some(ClipSel::Slot(0, 0)));
        app.sel.set_notes(vec![1, 2]);
        (app.show_detail, app.pr_focus, app.detail) = (true, true, DetailMode::Clip);
        if menu {
            let mut h = Harness::new(1400.0, 420.0);
            let mut view = |ui: &mut egui::Ui| {
                app.detail_view(ui);
                app.run_later();
            };
            h.click_id(egui::Id::new(("note", 1usize)), true, &mut view);
            let row = format!("Duplicate {}", crate::commands::keys("edit.duplicate"));
            assert!(h.click_label(&row, &mut view), "{:?}", h.labels());
            h.frame(vec![], &mut view);
        } else {
            run(&mut app, "edit.duplicate");
        }
        app.finish_edit();
        let c = app.song.tracks[0].slots[0].as_ref().unwrap();
        // (from beat 1 to 2.5: the copies begin at 2.5)
        assert_eq!(c.notes.iter().map(|n| (n.pitch, n.start)).collect::<Vec<_>>(), [(60, 0.0), (61, 1.0), (62, 2.0), (63, 3.0), (61, 2.5), (62, 3.5)], "menu {menu}");
        assert_eq!(app.sel.notes(), &[4, 5]);
        assert!(app.song.tracks[0].slots[1].is_none() && app.song.scenes.len() == scenes, "no second clip, no new scene");
    }
}

/// The clip commands leave a picked clip alone while the view that shows it isn't up, and say so;
/// there, each of them works (#1383).
#[test]
fn clip_commands_leave_a_clip_that_is_not_shown() {
    let commands: [Way; 8] = [
        ("Split", |a| run(a, "edit.split")),
        ("Bounce to New Track", |a| run(a, "edit.bounce")),
        ("Loop Selection", |a| run(a, "edit.loop_selection")),
        ("Create Fade", |a| run(a, "create.fade")),
        ("0", |a| press(a, egui::Key::Num0)),
        ("Rename", |a| run(a, "edit.rename")),
        ("Consolidate", |a| a.consolidate()),
        ("Slice", |a| a.slice_to_new_midi_track(3)),
    ];
    for (name, command) in commands {
        let dir = crate::test_dir::TestDir::new("picks-1383");
        for shown in [false, true] {
            let mut app = app();
            app.path = Some(dir.join("Set.ablecraft"));
            app.sel.set_track(TrackRef::Track(1));
            app.sel.set_clip(Some(ClipSel::Arr(1, 0)));
            (app.detail, app.start_marker) = (DetailMode::Devices, 4.0);
            app.view = if shown { View::Arrange } else { View::Session };
            command(&mut app);
            app.finish_edit();
            let acted = app.song != *app.undo.last().unwrap_or(&app.song) && app.undo.len() > 1 || matches!(app.renaming, Some((Rename::Clip(_), _)));
            assert_eq!(acted, shown, "{name}, the clip shown: {shown} ({})", app.status);
        }
    }
    // a Session clip while the Arrangement is up: its own commands
    for (name, command) in [("Crop", (|a| run(a, "clip.crop")) as fn(&mut App)), ("0", |a| press(a, egui::Key::Num0)), ("Bounce to New Track", |a| run(a, "edit.bounce")), ("Quantize", |a| run(a, "edit.quantize"))] {
        let dir = crate::test_dir::TestDir::new("picks-1383s");
        for shown in [false, true] {
            let mut app = app();
            app.path = Some(dir.join("Set.ablecraft"));
            let synth = app.song.device("subtractive_synth").unwrap();
            app.song.tracks[0].devices.push(synth);
            let c = app.song.tracks[0].slots[0].as_mut().unwrap();
            (c.length, c.notes[1].start) = (3.0, 1.1);
            app.changed();
            app.finish_edit();
            app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
            app.detail = DetailMode::Devices;
            app.view = if shown { View::Session } else { View::Arrange };
            let steps = app.undo.len();
            command(&mut app);
            app.finish_edit();
            assert_eq!(app.undo.len() > steps, shown, "{name} on a Session clip, shown: {shown} ({})", app.status);
        }
    }
    // the Clip View shows the clip whichever view is up: what it plays can be worked on there
    let mut app = app();
    app.song.tracks[0].slots[0].as_mut().unwrap().notes[1].start = 1.1;
    app.changed();
    app.finish_edit();
    app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
    (app.view, app.detail, app.show_detail) = (View::Arrange, DetailMode::Clip, true);
    run(&mut app, "edit.quantize");
    assert_eq!(app.song.tracks[0].slots[0].as_ref().unwrap().notes[1].start, 1.0);
}

/// An Arrangement clip pasted into a slot plays what it played there: the piece it is, from its
/// cut, over its length - into a picked slot and onto a picked track (#1373).
#[test]
fn a_piece_pasted_into_a_slot_plays_that_piece() {
    // (audio, looping, the clip's loop start, where the piece is cut out of 32 beats, what the slot
    // then plays: from, to, its loop's start)
    for (audio, looping, loop_start, cut, want) in [
        (true, false, 0.0, Some((16.0, 32.0)), (16.0, 32.0, None)),
        (true, true, 0.0, Some((16.0, 32.0)), (16.0, 32.0, Some(16.0))),
        (false, true, 0.0, Some((4.0, 12.0)), (4.0, 12.0, Some(4.0))),
        (false, false, 0.0, Some((4.0, 12.0)), (4.0, 12.0, None)),
        // the whole clip, and one played past its loop's end, keep the clip's own loop
        (true, true, 8.0, None, (0.0, 32.0, Some(8.0))),
        (true, true, 8.0, Some((24.0, 48.0)), (24.0, 32.0, Some(8.0))),
    ] {
        for title in [false, true] {
            let what = format!("audio {audio}, looping {looping}, cut {cut:?}, onto the track {title}");
            let mut app = app();
            let t = if audio { 1 } else { 0 };
            let mut c = clip("whole", 32.0, audio);
            (c.looping, c.loop_start) = (looping, loop_start);
            let len = if cut.is_some_and(|c| c.1 > 32.0) { 48.0 } else { 32.0 };
            app.song.tracks[t].arrangement = vec![ArrClip::new(8.0, len, c)];
            app.song.tracks[t].slots[0] = None;
            app.changed();
            app.finish_edit();
            app.view = View::Arrange;
            app.sel.set_track(TrackRef::Track(t));
            app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
            for at in cut.into_iter().flat_map(|(a, b)| [a, b]).filter(|b| *b < len) {
                let k = app.song.tracks[t].arrangement.iter().position(|a| a.start - 8.0 < at && at < a.start - 8.0 + a.len).unwrap();
                app.sel.set_clip(Some(ClipSel::Arr(t, k)));
                app.start_marker = 8.0 + at;
                run(&mut app, "edit.split");
                app.finish_edit();
            }
            let k = cut.map_or(0, |c| app.song.tracks[t].arrangement.iter().position(|a| a.start - 8.0 == c.0).unwrap());
            app.sel.set_clip(Some(ClipSel::Arr(t, k)));
            run(&mut app, "edit.copy");
            run(&mut app, "view.toggle_main_view");
            assert!(app.view == View::Session);
            app.sel.set_clip((!title).then_some(ClipSel::Slot(t, 0)));
            run(&mut app, "edit.paste");
            app.finish_edit();
            let c = app.song.tracks[t].slots[0].as_ref().unwrap_or_else(|| panic!("{what}: {}", app.status));
            let r = crate::model::played_region(c, None);
            assert_eq!((c.start_marker, r.to, r.loop_at.map(|l| l + r.from)), want, "{what}");
        }
    }
}

/// A track named by the person keeps its name when a sample or an instrument lands on it; one with
/// the name it was made with takes theirs (#1375).
#[test]
fn a_track_keeps_a_name_the_person_gave_it() {
    for (name, kept) in [("2 Audio", false), ("Room Audio", true), ("2 Room Audio", true), ("Audio", true)] {
        let mut app = app();
        app.song.tracks[1].name = name.into();
        app.name_track_after(1, "kick");
        assert_eq!(app.song.tracks[1].name, if kept { name } else { "2 kick" });
    }
    for (name, kept) in [("1 MIDI", false), ("Drums MIDI", true), ("MIDI", true)] {
        let mut app = app();
        app.song.tracks[0].name = name.into();
        let d = app.song.device("subtractive_synth").unwrap();
        let what = format!("1 {}", d.display_name());
        app.place_device(d, DropTarget::Track(TrackRef::Track(0)));
        assert_eq!(app.song.tracks[0].name, if kept { name } else { &what });
    }
}

/// The Envelopes tab offers the devices in a rack, named by it, and shows, edits and clears the
/// envelope of one, leaving the clip's others (#1380).
#[test]
fn an_envelope_on_a_device_in_a_rack_can_be_cleared() {
    let mut app = app();
    let sat = app.song.device("saturator").unwrap();
    let mut rack = app.song.device("rack").unwrap();
    let (uid, sat_name, rack_name) = (sat.uid, sat.display_name(), rack.display_name());
    rack.chains = vec![Chain { name: "One".into(), devices: vec![sat], ..Default::default() }];
    app.song.tracks[0].devices.push(rack);
    let lane = |target| AutoLane { target, points: vec![AutoPoint { beat: 0.0, value: 0.5, curve: 0.0 }], unlinked: 0.0 };
    let inside = AutoTarget::Device { dev: uid, param: 0 };
    app.song.tracks[0].slots[0].as_mut().unwrap().envelopes = vec![lane(AutoTarget::Volume), lane(inside)];
    app.changed();
    app.finish_edit();
    app.view = View::Session;
    app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
    (app.detail, app.show_detail, app.clip_tab) = (DetailMode::Clip, true, 1);
    let mut h = Harness::new(1200.0, 500.0);
    let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
    // picked in the chooser
    h.click_id(egui::Id::new("cenv_dev"), false, &mut view);
    assert!(h.click_label(&format!("{rack_name} \u{203A} {sat_name}"), &mut view), "{:?}", h.labels());
    h.frame(vec![], &mut view);
    assert!(h.shows(&sat_name), "shown as the device: {:?}", h.painted);
    h.click_id(egui::Id::new("cenv_clear"), false, &mut view);
    assert_eq!(app.clip_env_target, inside);
    let left: Vec<AutoTarget> = app.song.tracks[0].slots[0].as_ref().unwrap().envelopes.iter().map(|l| l.target).collect();
    assert_eq!(left, [AutoTarget::Volume]);
}

/// Edits that leave the Set as it was make no undo step, keep Redo and don't mark the Set modified:
/// a controller sending the value already set, the lit Monitor button, the tuning and the time
/// signature already chosen (#1382), Ctrl+L on what is looped (#1392), a quantization picked again.
/// An edit after them still is one.
#[test]
fn an_edit_that_changes_nothing_is_no_step() {
    let monitor = |app: &mut App| {
        app.view = View::Arrange;
        let id = egui::Id::new(("arrmon", app.song.tracks[1].uid, app.song.tracks[1].monitor));
        let mut h = Harness::new(1400.0, 900.0);
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.click_id(id, false, &mut view);
    };
    let signature = |app: &mut App| {
        app.view = View::Arrange;
        let mut h = Harness::new(1400.0, 900.0);
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.click_id(egui::Id::new(("sigchg", 0usize)), true, &mut view);
        assert!(h.click_label("3/4", &mut view), "{:?}", h.labels());
    };
    let tuning = |app: &mut App| {
        let mut h = Harness::new(700.0, 1200.0);
        let mut view = |ui: &mut egui::Ui| app.track_menu(ui, TrackRef::Track(0), false);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.click_label("Track Tuning", &mut view), "{:?}", h.labels());
        h.frame(vec![], &mut view);
        assert!(h.click_label("The Set's Tuning", &mut view), "{:?}", h.labels());
    };
    let acts: [Act; 6] = [
        ("a fader sent again", &|a| {
            let (u, db) = (a.song.tracks[0].uid, a.song.tracks[0].volume_db);
            a.set_mapping_value(MapTarget::Volume(u), crate::model::volume_norm(db));
        }),
        ("Monitor", &monitor),
        ("time signature", &signature),
        ("Track Tuning", &tuning),
        ("Ctrl+L", &|a| {
            a.view = View::Arrange;
            a.sel.set_clip(Some(ClipSel::Arr(1, 0)));
            run(a, "edit.loop_selection");
        }),
        ("Quantization", &|a| run(a, "options.quantization_bar")),
    ];
    for (name, act) in acts {
        let mut app = app();
        app.song.sig_changes = vec![crate::model::SigChange { beat: 8.0, num: 3, den: 4 }];
        app.song.tracks[1].arrangement[0].start = 0.0;
        (app.song.loop_start, app.song.loop_len, app.song.loop_on, app.song.quant) = (0.0, 8.0, true, 4.0);
        app.changed();
        app.finish_edit();
        for name in ["one", "two"] {
            app.song.tracks[0].name = name.into();
            app.changed();
            app.finish_edit();
        }
        app.undo();
        app.undo();
        let steps = app.undo.len();
        let changes = app.changes;
        (app.modified, app.was_modified) = (false, false);
        act(&mut app);
        assert!(app.changes > changes, "{name}: it did reach the Set");
        app.finish_edit();
        assert_eq!((app.undo.len(), app.redo.len(), app.modified), (steps, 2, false), "{name}");
        // and a real one, begun after it, still counts
        app.song.tracks[0].name = "three".into();
        app.changed();
        app.finish_edit();
        assert_eq!((app.undo.len(), app.redo.len(), app.modified), (steps + 1, 0, true), "{name}: then a change");
    }
}

/// "Larger quantization" goes up to 8 Bars, the control bar's longest, and "smaller" down from it
/// one at a time (#1385).
#[test]
fn quantization_steps_reach_eight_bars() {
    let mut app = app();
    app.view = View::Session;
    app.song.quant = 8.0;
    let mut went = vec![];
    for id in ["larger", "larger", "larger", "smaller", "smaller", "smaller"] {
        run(&mut app, &format!("options.{id}_quantization"));
        went.push(app.song.quant);
    }
    assert_eq!(went, [16.0, 32.0, 32.0, 16.0, 8.0, 4.0]);
}

/// Turn audio off in Settings does what Options > Audio Engine On does: a running recording ends in
/// the Set, playback stops, the menu shows it off, and it stays off; Turn audio on switches the
/// menu's entry back on (#1394).
#[test]
fn settings_turn_the_audio_off_as_the_menu_does() {
    let dir = crate::test_dir::TestDir::new("audio-off-1394");
    let mut app = app();
    // (the take is written beside the Set)
    app.path = Some(dir.join("set.ablecraft"));
    app.song.tracks[1].arm = true;
    app.changed();
    app.finish_edit();
    let u = app.song.tracks[1].uid;
    {
        let mut rt = app.engine.lock();
        let sr = rt.sr as usize;
        rt.takes.insert(u, (12.0, crate::engine::Take::from_vec(vec![0.1; 2 * sr])));
        rt.play();
    }
    app.record = true;
    (app.show_prefs, app.prefs_tab) = (true, 1);
    let mut h = Harness::new(1600.0, 1400.0);
    let click = |app: &mut App, h: &mut Harness, label: &str| {
        let mut view = |ui: &mut egui::Ui| app.prefs_window(ui.ctx());
        for _ in 0..3 {
            h.frame(vec![], &mut view);
        }
        // (the button is at the end of the page: scrolled to)
        let over = h.find("Processing threads").or(h.find(label)).expect("the Audio page").center();
        h.frame(vec![egui::Event::PointerMoved(egui::pos2(over.x, h.area.center().y))], &mut view);
        let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, -40.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel };
        h.frame(vec![wheel], &mut view);
        for _ in 0..40 {
            h.frame(vec![], &mut view);
        }
        assert!(h.click_label(label, &mut view), "{label}: {:?}", h.labels());
    };
    click(&mut app, &mut h, "Turn audio off");
    assert!(!app.audio_on, "Options > Audio Engine On is unticked");
    assert!(!app.engine.lock().playing, "stopped");
    assert_eq!(app.song.tracks[1].arrangement.len(), 2, "the take is in the Set");
    // nothing opens it again by itself
    app.engine.error = None;
    (app.audio_retry_at, app.frame_count) = (0.0, 15);
    app.audio_watch(1000.0);
    assert!(app.audio_retry_at == 0.0 && app.engine.error.is_none(), "not tried");
    click(&mut app, &mut h, "Turn audio on");
    assert!(app.audio_on);
}

/// A stem is heard while a return is soloed, and in Cue mode: the Main mix and each track, exported
/// (#1324).
#[test]
fn stems_are_heard_while_a_return_is_soloed() {
    let dir = crate::test_dir::TestDir::new("stems-1324");
    for (name, cue) in [("solo", false), ("cue", true)] {
        let mut app = app();
        app.song.add_return();
        app.song.fix();
        (app.song.returns[0].solo, app.song.cue_mode) = (true, cue);
        app.changed();
        app.finish_edit();
        let to = dir.join(name);
        std::fs::create_dir_all(&to).unwrap();
        app.export_stems_to(to.clone(), "wav");
        let peak = crate::model::load_audio(&to.join("02 2 Audio.wav").to_string_lossy()).unwrap_or_else(|e| panic!("{e}: {}", app.status)).ch()[0].iter().fold(0f32, louder);
        assert!(peak > 0.1, "{name}: {peak}");
    }
}

/// Export with "Main mix and each track" says which plug-in didn't load, once, by its own name and
/// not its preset's, beside the files it still wrote (#1573, #1575).
#[test]
fn stems_say_which_plug_in_is_missing() {
    let dir = crate::test_dir::TestDir::new("stems-1573");
    let mut app = app();
    app.export_stems_to(dir.to_path_buf(), "wav");
    assert!(app.status.starts_with("Exported ") && !app.status.contains("not all of it"), "{}", app.status);
    let mut d = app.song.device("stereo_utility").unwrap();
    (d.kind, d.preset) = ("clap:test.gone-1573".into(), "Warm Hall".into());
    d.plugin = Some(crate::model::PluginTag { name: "Gone Verb".into(), vendor: String::new(), format: "CLAP".into() });
    app.song.tracks[1].devices = vec![d];
    let name = app.song.tracks[1].name.clone();
    app.changed();
    app.finish_edit();
    app.export_stems_to(dir.to_path_buf(), "wav");
    let said = app.status.clone();
    assert!(said.starts_with("Exported ") && said.contains(&format!("Gone Verb (CLAP) on {name} isn't in it")), "{said}");
    assert!(said.matches("Gone Verb").count() == 1 && !said.contains("Warm Hall"), "{said}");
}

/// In a 5.1 Set a track frozen, or bounced in place, sounds from where its Surround Panner put it,
/// its automation and its clips' envelopes too; the render itself is the plain stereo sound (#1337).
#[test]
fn a_frozen_track_keeps_its_place_in_the_room() {
    let dir = crate::test_dir::TestDir::new("surround-1337");
    let levels = |s: &Song| {
        let mut rt = crate::engine::Rt::new_offline(s, 48_000.0);
        rt.back_to_arrangement();
        rt.sync(s);
        rt.beat = 0.0;
        rt.playing = true;
        // (beats 1 and 6: the panner's automation has moved in between)
        let mut at = |samples: usize| {
            (0..samples / 1_000).for_each(|_| rt.render(1_000));
            let peak = |c: usize| rt.out6.iter().skip(c).step_by(6).take(1_000).fold(0f32, louder);
            [0, 1, 2, 3, 4, 5].map(peak)
        };
        [at(24_000), at(120_000)]
    };
    for keep in [true, false] {
        for envelope in [false, true] {
            let mut app = app();
            app.path = Some(dir.join("Set.ablecraft"));
            app.song.surround = true;
            let mut pan = app.song.device("surround_panner").unwrap();
            pan.set("x", -94.0);
            pan.set("y", -34.0);
            pan.set("spread", 0.0);
            pan.set("lfe", 0.0);
            let y = crate::fx::info("surround_panner").unwrap().params.iter().position(|p| p.id == "y").unwrap() as u8;
            let lane = AutoLane { target: AutoTarget::Device { dev: pan.uid, param: y }, points: [(0.0, 0.2), (3.0, 0.2), (3.0, 1.0)].map(|(beat, value)| AutoPoint { beat, value, curve: 0.0 }).to_vec(), unlinked: 0.0 };
            app.song.tracks[1].devices = vec![app.song.device("gain").unwrap(), pan];
            if envelope {
                app.song.tracks[1].arrangement[0].clip.envelopes = vec![lane];
            } else {
                app.song.tracks[1].auto = vec![lane];
            }
            app.changed();
            app.finish_edit();
            let before = levels(&app.song);
            assert!(before[0][4] > 4.0 * before[0][0] && before[1][4] < before[1][0], "behind, then in front: {before:?}");
            app.freeze_track(1, keep);
            app.finish_edit();
            let t = &app.song.tracks[1];
            assert_eq!(t.frozen.is_some(), keep, "{}", app.status);
            let render = t.arrangement[0].clip.audio.as_ref().and_then(|a| a.data.clone()).unwrap();
            assert!((render.ch()[0][24_000] - render.ch()[1][24_000]).abs() < 1e-3, "the plain sound, the same on both sides");
            let after = levels(&app.song);
            for (a, b) in before.iter().flatten().zip(after.iter().flatten()) {
                assert!((a - b).abs() < 0.02, "keep {keep}, envelope {envelope}: {before:?}, then {after:?}");
            }
        }
    }
}

/// A track bounced in place, or frozen and flattened, has no take lanes any more: a take clicked in
/// one put a clip without the devices, or MIDI on an audio track, among the rendered audio. Frozen,
/// it keeps them for Unfreeze (#1374).
#[test]
fn a_rendered_track_lets_go_of_its_takes() {
    let dir = crate::test_dir::TestDir::new("takes-1374");
    let menu = |app: &mut App, row: &str| {
        super::picked_things_tests::click_track_menu(app, 0, row);
        app.finish_edit();
    };
    let new = || {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        let synth = app.song.device("subtractive_synth").unwrap();
        let t = &mut app.song.tracks[0];
        t.devices.push(synth);
        t.arrangement = vec![ArrClip::new(0.0, 4.0, clip("take", 4.0, false))];
        t.takes = vec![crate::model::TakeLane { name: "Take 1".into(), clips: t.arrangement.clone(), ..Default::default() }];
        t.show_takes = true;
        app.changed();
        app.finish_edit();
        app
    };
    let mut app = new();
    menu(&mut app, "Bounce Track in Place");
    let t = &app.song.tracks[0];
    assert!(t.arrangement[0].clip.is_audio() && t.takes.is_empty() && !t.show_takes, "{}", app.status);
    let mut app = new();
    menu(&mut app, "Freeze Track");
    assert_eq!(app.song.tracks[0].takes.len(), 1, "kept for Unfreeze");
    menu(&mut app, "Flatten");
    let t = &app.song.tracks[0];
    assert!(t.frozen.is_none() && t.takes.is_empty() && !t.show_takes, "{}", app.status);
}

/// An autosave folder that can't be opened (a drive not plugged in) gives way to AbleCraft's own
/// and says so; with neither, the autosave says it failed instead of nothing (#1349).
#[test]
fn autosave_says_when_its_folder_is_gone() {
    let dir = crate::test_dir::TestDir::new("autosave-1349");
    // (a folder inside a file can't be made on any system)
    let file = dir.join("drive");
    std::fs::write(&file, b"x").unwrap();
    let (gone, own) = (file.join("Autosave"), dir.join("own"));
    let (store, said) = crate::prefs::open_recovery_in(Some(gone.clone()), own.clone());
    assert_eq!(store.as_ref().map(|s| s.dir().to_path_buf()), Some(own.clone()));
    let said = said.expect("a notice");
    assert!(said.contains(&own.display().to_string()) && said.contains(&gone.display().to_string()), "{said}");
    let mut app = app();
    app.recovery = store;
    app.write_autosave().expect("written");
    assert!(app.autosave_file().is_some_and(|f| f.starts_with(&own)));
    // the chosen one there: no notice
    let (store, said) = crate::prefs::open_recovery_in(Some(dir.join("mine")), own);
    assert!(said.is_none() && store.is_some_and(|s| s.dir().ends_with("mine")));
    // neither
    let (store, said) = crate::prefs::open_recovery_in(Some(gone.clone()), gone);
    assert!(store.is_none() && said.is_some_and(|s| s.starts_with("Autosave is off")));
    app.recovery = None;
    app.screenshot = None;
    (app.modified, app.prefs.autosave, app.last_autosave) = (true, true, 0.0);
    app.autosave_tick(1.0e6);
    assert!(app.toast.as_ref().is_some_and(|t| t.0.starts_with("Autosave failed")), "{:?}", app.toast);
}

/// The loudness of clip `c`'s sound `beats` in, at the rate it was rendered at (120 BPM).
fn level_at(c: &Clip, beats: f64) -> f32 {
    let a = c.audio.as_ref().expect("audio").data.clone().expect("loaded");
    let k = (beats * 0.5 * a.sr as f64) as usize;
    a.ch()[0][k.saturating_sub(200)..(k + 200).min(a.frames())].iter().fold(0.0, louder)
}

/// Freeze and Bounce in Place render a deactivated clip with its sound, and it stays switched off
/// (#1423); a session clip that doesn't loop is rendered to its End marker, before its loop's end
/// or past it (#1424).
#[test]
fn a_render_has_the_whole_clip_on_or_off() {
    let dir = crate::test_dir::TestDir::new("whole-1423");
    for keep in [true, false] {
        for (active, start, end) in [(false, 0.0, 0.0), (true, 0.0, 8.0), (true, 1.0, 2.0), (true, 6.0, 8.0)] {
            let mut app = app();
            app.path = Some(dir.join("Set.ablecraft"));
            let mut c = clip("one", 8.0, true);
            (c.length, c.looping, c.active, c.start_marker, c.end_marker) = (4.0, false, active, start, end);
            app.song.tracks[1].slots[0] = Some(c.clone());
            app.song.tracks[1].arrangement.clear();
            app.changed();
            app.finish_edit();
            app.freeze_track(1, keep);
            app.finish_edit();
            let what = format!("keep {keep}, {start} to {end}: {}", app.status);
            let got = app.song.tracks[1].slots[0].clone().expect("the render");
            assert_eq!(got.active, active, "{what}");
            let plays = crate::model::once_len(&c);
            assert!((plays - if end > 0.0 { end - start } else { 4.0 }).abs() < 1e-9, "{what}");
            assert!(level_at(&got, 0.5) > 0.4 && level_at(&got, plays - 0.2) > 0.4, "{what}: sound to its end");
            assert!(level_at(&got, plays + 0.3) < 0.01, "{what}: and no further");
        }
    }
    // the same clip off in the Arrangement, bounced to a new track
    let mut app = app();
    app.path = Some(dir.join("Set.ablecraft"));
    app.view = View::Arrange;
    app.song.tracks[1].arrangement[0].clip.active = false;
    app.changed();
    app.finish_edit();
    app.sel.set_clip(Some(ClipSel::Arr(1, 0)));
    app.bounce_to_new_track();
    let c = &app.song.tracks[2].arrangement[0].clip;
    assert!(!c.active && level_at(c, 4.0) > 0.4, "{}", app.status);
}

/// A MIDI track with Monitor on In is no open microphone once it is frozen or bounced; Unfreeze
/// puts its Monitor back, an audio track's stays (#1467).
#[test]
fn a_rendered_midi_track_opens_no_input() {
    let dir = crate::test_dir::TestDir::new("monitor-1467");
    for keep in [true, false] {
        for track in [0, 1] {
            let mut app = app();
            app.path = Some(dir.join("Set.ablecraft"));
            let synth = app.song.device("duo_synth").unwrap();
            app.song.tracks[0].devices = vec![synth];
            app.song.tracks[track].monitor = 0;
            app.changed();
            app.finish_edit();
            app.freeze_track(track, keep);
            app.finish_edit();
            assert_eq!(app.song.tracks[track].kind, TrackKind::Audio, "{}", app.status);
            // (what the sound card brings in, as the engine mixes it)
            let mut rt = crate::engine::Rt::new(&app.song, 48_000.0);
            rt.input_fifo = Some(Arc::new(crate::engine::InputRing::from_frames(&[[0.5f32, 0.5]; 4096])));
            rt.render(512);
            let heard = rt.out.iter().fold(0.0f32, louder) > 0.01;
            assert_eq!(heard, track == 1, "track {track}, keep {keep}");
            if keep {
                app.unfreeze_track(track);
                assert_eq!(app.song.tracks[track].monitor, 0, "track {track}: as before");
            }
        }
    }
}

/// What is done to a Surround Panner while its track is frozen stays after Unfreeze: its settings,
/// its automation, and taking it off; the other devices come back as they were (#1471).
#[test]
fn a_panner_moved_while_frozen_stays_moved() {
    let dir = crate::test_dir::TestDir::new("panner-1471");
    for off in [false, true] {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        app.song.surround = true;
        let pan = app.song.device("surround_panner").unwrap();
        let mut gain = app.song.device("gain").unwrap();
        gain.set("gain", -3.0);
        let lane = |dev: u64, value: f32| AutoLane { target: AutoTarget::Device { dev, param: 0 }, points: vec![AutoPoint { beat: 0.0, value, curve: 0.0 }], unlinked: 0.0 };
        app.song.tracks[1].auto = vec![lane(gain.uid, 0.3), lane(pan.uid, 0.2)];
        app.song.tracks[1].devices = vec![gain.clone(), pan.clone()];
        app.changed();
        app.finish_edit();
        app.freeze_track(1, true);
        app.finish_edit();
        let t = &mut app.song.tracks[1];
        assert_eq!(t.devices.len(), 1, "{}", app.status);
        if off {
            t.devices.clear();
        } else {
            t.devices[0].set("y", -80.0);
            t.auto.iter_mut().find(|l| l.target == lane(pan.uid, 0.0).target).expect("its lane").points[0].value = 0.9;
        }
        app.changed();
        app.finish_edit();
        app.unfreeze_track(1);
        let t = &app.song.tracks[1];
        assert_eq!(t.devices[0], gain);
        assert!(t.auto.contains(&lane(gain.uid, 0.3)));
        if off {
            assert_eq!(t.devices.len(), 1, "taken off for good");
        } else {
            assert_eq!(t.devices[1].get("y"), Some(-80.0));
            assert!(t.auto.contains(&lane(pan.uid, 0.9)) && t.auto.len() == 2, "{:?}", t.auto);
        }
    }
}

/// Paste Bounced Audio plays a clip copied before its track was frozen through the devices it had,
/// a clip of the freeze itself as it is, and a MIDI clip whose track is audio for good not at all
/// - and says so (#1472).
#[test]
fn a_copied_clip_is_bounced_through_the_devices_it_had() {
    let dir = crate::test_dir::TestDir::new("paste-1472");
    for (arrangement, flatten) in [(false, false), (true, false), (true, true)] {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        let synth = app.song.device("duo_synth").unwrap();
        app.song.tracks[0].devices = vec![synth];
        app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, clip("notes", 4.0, false))];
        app.view = if arrangement { View::Arrange } else { View::Session };
        app.changed();
        app.finish_edit();
        app.sel.set_clip(Some(if arrangement { ClipSel::Arr(0, 0) } else { ClipSel::Slot(0, 0) }));
        app.copy(false);
        app.freeze_track(0, true);
        if flatten {
            app.flatten_track(0);
        }
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(1));
        let paste = |app: &mut App| {
            app.sel.set_clip(None);
            app.song.tracks[1].arrangement.clear();
            app.sel.set_track(TrackRef::Track(1));
            app.song.tracks[1].slots.iter_mut().for_each(|s| *s = None);
            app.set_position(0.0);
            run(app, "edit.paste_bounced");
            let t = &app.song.tracks[1];
            if arrangement { t.arrangement.first().map(|a| a.clip.clone()) } else { t.slots.iter().flatten().next().cloned() }
        };
        let got = paste(&mut app);
        if flatten {
            assert!(got.is_none() && app.status.contains("no instrument"), "{}", app.status);
            continue;
        }
        let got = got.unwrap_or_else(|| panic!("arrangement {arrangement}: {}", app.status));
        let loud = level_at(&got, 0.2);
        assert!(loud > 0.02, "arrangement {arrangement}: {loud}");
        // the frozen clip, copied from the frozen track: once through the devices, not twice
        let quiet = app.song.device("gain").map(|mut d| {
            d.set("gain", -12.0);
            d
        });
        app.song.tracks[0].frozen.as_mut().unwrap().devices.extend(quiet);
        app.sel.set_track(TrackRef::Track(0));
        app.sel.set_clip(Some(if arrangement { ClipSel::Arr(0, 0) } else { ClipSel::Slot(0, 0) }));
        app.copy(false);
        let again = paste(&mut app).expect("pasted");
        assert!((level_at(&again, 0.2) - loud).abs() < loud * 0.1, "arrangement {arrangement}: {} for {loud}", level_at(&again, 0.2));
    }
}

/// Bounce to New Track gives the new track a copy of the clip's Surround Panner, moved as it was by
/// its automation or the clip's envelope; Paste Bounced Audio says it stayed behind (#1416).
#[test]
fn a_bounce_keeps_its_place_in_the_room() {
    let dir = crate::test_dir::TestDir::new("room-1416");
    for envelope in [false, true] {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        (app.view, app.song.surround) = (View::Arrange, true);
        let mut pan = app.song.device("surround_panner").unwrap();
        pan.set("y", -80.0);
        let lane = AutoLane { target: AutoTarget::Device { dev: pan.uid, param: 1 }, points: vec![AutoPoint { beat: 1.0, value: 0.1, curve: 0.0 }], unlinked: 0.0 };
        if envelope {
            app.song.tracks[1].arrangement[0].clip.envelopes = vec![lane.clone()];
        } else {
            app.song.tracks[1].auto = vec![lane.clone()];
        }
        let gain = app.song.device("gain").unwrap();
        app.song.tracks[1].devices = vec![gain, pan.clone()];
        app.changed();
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Arr(1, 0)));
        app.copy(false);
        app.bounce_to_new_track();
        app.finish_edit();
        let new = &app.song.tracks[2];
        assert_eq!(new.devices.len(), 1, "{}", app.status);
        let d = &new.devices[0];
        assert!(d.kind == "surround_panner" && d.uid != pan.uid && d.get("y") == Some(-80.0));
        let lanes = if envelope { &new.arrangement[0].clip.envelopes } else { &new.auto };
        assert_eq!(lanes.len(), 1, "envelope {envelope}");
        assert_eq!(lanes[0].target, AutoTarget::Device { dev: d.uid, param: 1 }, "it moves the copy");
        assert!((lanes[0].value_at(2.0) - 0.1).abs() < 1e-6);
        app.song.tracks[1].arrangement.clear();
        app.sel.set_track(TrackRef::Track(1));
        app.paste_bounced_audio();
        assert!(app.status.contains("without the Surround Panner"), "{}", app.status);
    }
}
