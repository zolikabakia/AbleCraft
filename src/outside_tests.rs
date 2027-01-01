//! Tests of what goes between AbleCraft and the world outside: MIDI files, an external clock, and what
//! an assistant is told of the commands it runs.

use super::picks_tests::{note, run};
use super::*;
use crate::test_dir::TestDir;
use craft_dialogs::Answer;

/// The file the dialogs of `app`, the `k`th of this test, are answered with from now on.
fn answer(app: &mut App, k: u64, path: PathBuf) {
    // (one dialog a frame per place that asks: each is asked in a frame of its own)
    app.frame_count = 100 + k;
    app.dialogs.set_override(Some(Box::new(move |_| Answer::Paths(vec![path.clone()]))));
}

/// Takes the answers the dialogs got.
fn answered(app: &mut App) {
    for _ in 0..3 {
        app.dialogs.show_pending(None::<&eframe::Frame>);
        app.file_dialog_answers(&egui::Context::default());
    }
}

/// An imported MIDI file's message says that part of it is missing when it was cut off half way
/// (#1682), and names its time signature beside its tempo where the Set's are others (#1683).
#[test]
fn a_midi_import_says_what_it_leaves_out() {
    let dir = TestDir::new("midi-1682");
    let mut c = Clip::midi("waltz", [0, 0, 0], 12.0);
    c.notes = (0..12).map(|k| note(60 + k as u8, k as f64, 1.0)).collect();
    let whole = crate::midifile::write(&c, 90.0, (3, 4)).unwrap();
    for (k, (name, bytes, set, says, not)) in [
        ("whole", &whole[..], (4, 4), &["tempo is 90.00", "time signature is 3/4"][..], &["missing"][..]),
        ("same", &whole[..], (3, 4), &["tempo is 90.00"][..], &["missing", "signature"][..]),
        ("cut", &whole[..whole.len() * 2 / 3], (4, 4), &["Part of the file is missing", "3/4"][..], &[][..]),
    ].into_iter().enumerate() {
        let mut app = App::for_tests();
        app.song = Song::empty();
        (app.song.tempo, app.song.sig_num, app.song.sig_den) = (120.0, set.0, set.1);
        app.song.fix();
        app.finish_edit();
        let path = dir.join(format!("{name}.mid"));
        std::fs::write(&path, bytes).unwrap();
        answer(&mut app, k as u64, path);
        app.import_midi_file();
        answered(&mut app);
        for s in says {
            assert!(app.status.contains(s), "{name}: {} ({s})", app.status);
        }
        for s in not {
            assert!(!app.status.contains(s), "{name}: {} ({s})", app.status);
        }
        let notes = app.song.tracks[0].slots.iter().flatten().chain(app.song.tracks[0].arrangement.iter().map(|a| &a.clip)).map(|c| c.notes.len()).sum::<usize>();
        assert!(if name == "cut" { (1..12).contains(&notes) } else { notes == 12 }, "{name}: {notes} notes");
    }
    // (one cut off before its first note says so too)
    let mut app = App::for_tests();
    std::fs::write(dir.join("none.mid"), &whole[..30]).unwrap();
    app.import_midi_path(&dir.join("none.mid"));
    assert!(app.status.contains("no notes that could be read") || app.status.contains("not a MIDI file"), "{}", app.status);
}

/// Export MIDI Clip writes the time signature the clip's bars have: its own, else the Set's where the
/// clip is (#1692).
#[test]
fn an_exported_midi_clip_has_its_time_signature() {
    let dir = TestDir::new("midi-1692");
    for (k, (own, place, want)) in [(None, None, (3, 4)), (Some((7, 8)), None, (7, 8)), (None, Some(0.0), (3, 4)), (None, Some(12.0), (5, 4)), (Some((6, 8)), Some(12.0), (6, 8))].into_iter().enumerate() {
        let mut app = App::for_tests();
        app.song = Song::empty();
        (app.song.sig_num, app.song.sig_den) = (3, 4);
        app.song.add_track(TrackKind::Midi, 0);
        app.song.sig_changes = vec![crate::model::SigChange { beat: 12.0, num: 5, den: 4 }];
        app.song.fix();
        let mut c = Clip::midi("c", [0, 0, 0], 3.0);
        (c.notes, c.sig) = (vec![note(60, 0.0, 1.0)], own);
        app.sel.set_track(TrackRef::Track(0));
        match place {
            Some(at) => {
                app.view = View::Arrange;
                app.song.tracks[0].arrangement = vec![ArrClip::new(at, 3.0, c)];
                app.finish_edit();
                app.sel.set_clip(Some(ClipSel::Arr(0, 0)));
            }
            None => {
                app.view = View::Session;
                app.song.tracks[0].slots[0] = Some(c);
                app.finish_edit();
                app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
            }
        }
        let path = dir.join(format!("{k}.mid"));
        answer(&mut app, k as u64, path.clone());
        app.export_midi_clip();
        answered(&mut app);
        let f = crate::midifile::parse(&std::fs::read(&path).unwrap_or_else(|e| panic!("{e}: {}", app.status))).unwrap();
        assert_eq!(f.sig, Some(want), "{own:?} at {place:?}");
    }
}

/// A clock whose ticks come in bunches, as from a program that sends them once per audio buffer, is
/// followed: every two close together started the count again (#1589). A steady one is as it was, and
/// one that stops and starts again begins anew.
#[test]
fn a_clock_in_bunches_is_followed() {
    for (bpm, buffer) in [(140.0, 1_024.0), (140.0, 2_048.0), (93.0, 1_024.0), (174.0, 4_096.0), (128.0, 1.0)] {
        let mut app = App::for_tests();
        app.ext_sync = true;
        app.song.tempo = 120.0;
        app.finish_edit();
        let tick = 60_000_000.0 / bpm / 24.0;
        let buffer = buffer / 44_100.0 * 1_000_000.0;
        let (mut first, mut worst) = (None, 0.0f64);
        let (mut nth, mut sent) = (0, 0);
        for k in 0..600 {
            // (the ticks of a buffer all go out at its start, a few microseconds apart)
            let t = 1_000_000 + ((k as f64 * tick / buffer).floor() * buffer) as u64;
            nth = if t == sent { nth + 1 } else { 0 };
            sent = t;
            let t = t + nth * 3;
            app.follow_clock(0, [0xF8, 0, 0], t, t);
            if app.song.tempo != 120.0 && first.is_none() {
                first = Some(k);
            }
            if k > 150 {
                worst = worst.max((app.song.tempo - bpm).abs());
            }
        }
        assert!(first.is_some_and(|k| k < 60), "{bpm} BPM, {buffer:.0} us: followed from tick {first:?}");
        assert!(worst < bpm * 0.01, "{bpm} BPM, {buffer:.0} us: {worst} off");
        // (stopped for a second, then at another tempo: nothing of the old one in it)
        let later = 1_000_000 + (600.0 * tick) as u64 + 1_000_000;
        for k in 0..30u64 {
            let t = later + k * 25_000;
            app.follow_clock(0, [0xF8, 0, 0], t, t);
        }
        assert!((app.song.tempo - 100.0).abs() < 0.2, "after a pause: {}", app.song.tempo);
    }
}

/// Crop Clip, Create Follow Action Chain and the Arrangement's Zoom Back say that they did nothing
/// when there is nothing to act on (#1690), and that they did when there is.
#[test]
fn commands_with_nothing_to_act_on_say_so() {
    let ctx = egui::Context::default();
    let mut app = super::picks_tests::app();
    app.view = View::Session;
    app.sel.set_track(TrackRef::Track(0));
    for (slot, there) in [(1, false), (0, true)] {
        app.song.scenes.resize(2, app.song.scenes[0].clone());
        app.song.fix();
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(0, slot)));
        for id in ["clip.crop", "clip.follow_chain"] {
            assert_eq!(app.run_command(&ctx, id), there, "{id} in slot {slot}");
        }
    }
    app.view = View::Arrange;
    app.arr_zoom_back = None;
    assert!(!app.run_command(&ctx, "arrange.zoom_back"), "no zoom to go back to");
    app.arr_zoom_back = Some((app.arr_zoom * 2.0, 0.0));
    assert!(app.run_command(&ctx, "arrange.zoom_back"));
    run(&mut app, "arrange.zoom_back");
}
