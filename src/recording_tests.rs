//! Tests of recording (src/app.rs): what is being recorded is kept when something stops the
//! transport, closes AbleCraft or brings another Set.

use super::*;
use crate::engine::Take;

const NOTE: (usize, u8) = (5, 0);

/// A Set in a folder of its own with an armed MIDI track and an armed audio track, saved, with
/// Record on and the transport running at `beat`.
fn recording(dir: &crate::test_dir::TestDir, beat: f64) -> (App, usize, usize) {
    let mut app = App::for_tests();
    app.song = Song::empty();
    app.song.tempo = 120.0;
    let m = app.song.add_track(TrackKind::Midi, 0);
    let a = app.song.add_track(TrackKind::Audio, 1);
    for t in [m, a] {
        app.song.tracks[t].arm = true;
    }
    app.song.fix();
    app.finish_edit();
    app.path = Some(dir.join("Set.ablecraft"));
    app.prefs.ask_save_on_close = true;
    app.screenshot = None;
    app.record = true;
    at(&mut app, beat);
    app.modified = false;
    (app, m, a)
}

/// The transport running at `beat` (as the audio thread leaves it).
fn at(app: &mut App, beat: f64) {
    let mut rt = app.engine.lock();
    rt.playing = true;
    rt.clock = beat;
    rt.beat = beat;
    drop(rt);
    app.rv.playing = true;
}

fn key(app: &mut App, pitch: u8, on: bool) {
    app.live_key((NOTE.0, NOTE.1, pitch), on, if on { 100 } else { 0 }, &[]);
}

/// A second of sound recorded from beat 4 on track `t`, still going: into the arrangement, or
/// into the session slot `slot`.
fn take(app: &mut App, t: usize, slot: Option<usize>) {
    let uid = app.song.tracks[t].uid;
    let mut rt = app.engine.lock();
    rt.sr = 48_000.0;
    rt.takes.insert(uid, (4.0, Take::of(vec![0.2; 2 * 48_000])));
    match slot {
        Some(s) => {
            rt.slot_rec.insert(uid, s);
        }
        None => rt.rec_on = true,
    }
    drop(rt);
    app.was_rec = slot.is_none();
}

fn recorded(app: &App, t: usize) -> Vec<(u8, f64, f64)> {
    let mut v: Vec<(u8, f64, f64)> = app.song.tracks[t].arrangement.iter().flat_map(|a| a.clip.notes.iter().map(move |n| (n.pitch, a.start + n.start, n.len))).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

/// Stop, the Stop button, Space, Record switched off and the audio engine switched off all
/// record the keys still down, up to there; a key let go later adds nothing (#1263, #1261).
#[test]
fn stopping_records_the_keys_still_down() {
    let ways: [Way; 5] = [
        ("Stop", |a| a.stop()),
        ("the Stop button", |a| a.stop_pressed()),
        ("Space", |a| a.toggle_play()),
        ("Record off", |a| a.toggle_record()),
        ("Audio Engine off", |a| a.toggle_audio_engine()),
    ];
    for (name, stop) in ways {
        let dir = crate::test_dir::TestDir::new("rec-1263");
        let (mut app, m, _) = recording(&dir, 4.0);
        key(&mut app, 60, true);
        at(&mut app, 5.0);
        key(&mut app, 64, true);
        at(&mut app, 7.0);
        stop(&mut app);
        assert_eq!(recorded(&app, m), [(60, 4.0, 3.0), (64, 5.0, 2.0)], "{name}");
        app.finish_edit();
        assert!(app.modified, "{name}: the Set changed");
        key(&mut app, 60, false);
        key(&mut app, 64, false);
        assert_eq!(recorded(&app, m).len(), 2, "{name}: once each");
        assert!(app.rec_notes.is_empty(), "{name}");
    }
}

/// Keys pressed before the punch-in aren't recorded by Stop either, as their release isn't.
#[test]
fn stopping_keeps_to_the_punch_points() {
    let dir = crate::test_dir::TestDir::new("rec-1263p");
    let (mut app, m, _) = recording(&dir, 2.0);
    app.punch_in = true;
    (app.song.loop_start, app.song.loop_len) = (4.0, 4.0);
    key(&mut app, 60, true);
    at(&mut app, 5.0);
    key(&mut app, 64, true);
    at(&mut app, 6.0);
    app.stop();
    assert_eq!(recorded(&app, m), [(64, 5.0, 1.0)]);
}

/// With take lanes showing, the pass after the audio engine was switched off gets a take of its
/// own, and a session slot's take is put in its slot (#1261).
#[test]
fn the_audio_engine_off_ends_the_recording() {
    let dir = crate::test_dir::TestDir::new("rec-1261");
    let (mut app, m, a) = recording(&dir, 4.0);
    app.song.tracks[m].show_takes = true;
    key(&mut app, 60, true);
    at(&mut app, 5.0);
    key(&mut app, 60, false);
    take(&mut app, a, Some(0));
    app.toggle_audio_engine();
    assert!(app.song.tracks[a].slots[0].as_ref().is_some_and(|c| c.is_audio()), "{}", app.status);
    assert!(!app.engine.lock().playing, "nothing started again");
    at(&mut app, 8.0);
    key(&mut app, 62, true);
    at(&mut app, 9.0);
    key(&mut app, 62, false);
    let takes: Vec<usize> = app.song.tracks[m].takes.iter().map(|l| l.clips.iter().map(|c| c.clip.notes.len()).sum()).collect();
    assert_eq!(takes, [1, 1], "a take each");
}

/// Recording into a playing session clip without Overdub keeps every note of a chord and of a
/// legato phrase; what was in the clip before goes, and so does an earlier round (#1262).
#[test]
fn a_chord_recorded_over_a_clip_is_kept_whole() {
    let dir = crate::test_dir::TestDir::new("rec-1262");
    let (mut app, m, _) = recording(&dir, 8.0);
    let uid = app.song.tracks[m].uid;
    let old = Note { pitch: 40, start: 0.0, len: 2.0, vel: 90, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
    let mut c = Clip::midi("loop", [0, 0, 0], 4.0);
    c.notes = vec![old, Note { pitch: 41, start: 3.5, len: 0.25, ..old }];
    app.song.tracks[m].slots[0] = Some(c);
    app.finish_edit();
    let playing = Some(crate::engine::PlayState { slot: 0, origin: 8.0, started_at: 8.0, clip: 0 });
    app.rv.tracks.insert(uid, TrackView { playing, ..Default::default() });
    let pitches = |app: &App| {
        let mut v: Vec<u8> = app.song.tracks[m].slots[0].as_ref().unwrap().notes.iter().map(|n| n.pitch).collect();
        v.sort_unstable();
        v
    };
    // C-E-G down together, let go one by one, then a note begun before the last was let go and
    // one after it
    for p in [60, 64, 67] {
        key(&mut app, p, true);
    }
    for (k, p) in [60, 64, 67].into_iter().enumerate() {
        at(&mut app, 9.0 + k as f64 * 0.01);
        if p == 67 {
            key(&mut app, 72, true);
        }
        key(&mut app, p, false);
    }
    at(&mut app, 9.5);
    key(&mut app, 72, false);
    assert_eq!(pitches(&app), [41, 60, 64, 67, 72], "the old note under them is gone, the one after them isn't");
    // the next round replaces them
    at(&mut app, 12.0);
    key(&mut app, 48, true);
    at(&mut app, 13.9);
    key(&mut app, 48, false);
    assert_eq!(pitches(&app), [41, 48]);
}

/// Notes played with Record on while no track records them are no edit: Redo stays (#1274).
#[test]
fn notes_no_track_records_are_no_edit() {
    let dir = crate::test_dir::TestDir::new("rec-1274");
    let (mut app, m, a) = recording(&dir, 4.0);
    app.song.tracks[m].name = "Keys".into();
    app.changed();
    app.finish_edit();
    app.undo();
    app.modified = false;
    let steps = app.undo_steps();
    assert_eq!(steps.1, 1);
    // (the audio track armed, a MIDI track only heard)
    app.song.tracks[m].arm = false;
    app.song.tracks[m].monitor = 0;
    app.sel.set_track(TrackRef::Track(a));
    key(&mut app, 60, true);
    at(&mut app, 5.0);
    key(&mut app, 60, false);
    app.finish_edit();
    assert!(app.undo_steps() == steps && !app.modified && recorded(&app, m).is_empty());
}

/// File > New and Open, and the window's close button, during a recording put the take in the
/// Set first and then ask to save; none of it reaches the next Set, whose tracks have the same
/// ids (#1264, #1265).
#[test]
fn another_set_or_closing_asks_about_the_recording() {
    let close = |app: &mut App| {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input.viewports.insert(egui::ViewportId::ROOT, egui::ViewportInfo { events: vec![egui::ViewportEvent::Close], ..Default::default() });
        let mut out = ctx.run_ui(input, |ui| app.window_closing(ui.ctx()));
        out.textures_delta.clear();
    };
    for slot in [None, Some(1)] {
        for way in ["new", "quit", "close"] {
            let dir = crate::test_dir::TestDir::new("rec-1265");
            let (mut app, m, a) = recording(&dir, 6.0);
            key(&mut app, 60, true);
            take(&mut app, a, slot);
            at(&mut app, 7.0);
            match way {
                "new" => app.request(Pending2::New),
                "quit" => app.request(Pending2::Quit),
                _ => close(&mut app),
            }
            assert!(app.pending.is_some() && app.modified && !app.allow_close, "{way}: it asks");
            let t = &app.song.tracks[a];
            match slot {
                None => assert_eq!(t.arrangement.iter().map(|c| (c.start, c.clip.is_audio())).collect::<Vec<_>>(), [(4.0, true)], "{way}"),
                Some(s) => assert!(t.slots[s].as_ref().is_some_and(|c| c.is_audio()), "{way}"),
            }
            assert_eq!(recorded(&app, m), [(60, 6.0, 1.0)], "{way}");
            // the answer Don't Save: nothing of it lands in the new Set
            app.do_action(Pending2::Template(1));
            app.audio_input_tick();
            assert!(app.engine.lock().takes.is_empty() && app.engine.lock().slot_rec.is_empty());
        }
    }
    // with nothing being recorded, the transport runs on behind the question
    let dir = crate::test_dir::TestDir::new("rec-1265n");
    let (mut app, _, _) = recording(&dir, 6.0);
    app.modified = true;
    app.request(Pending2::New);
    assert!(app.pending.is_some() && app.engine.lock().playing);
}

/// Another Set brought without a question (an assistant's new_set, the question switched off)
/// takes no recording along: no take lands on its track with the same id, no pass goes on in
/// one of its takes (#1264, #1275). An assistant's leaves the take in the Set Ctrl+Z brings back.
#[test]
fn a_new_set_starts_with_no_recording() {
    let dir = crate::test_dir::TestDir::new("rec-1275");
    let (mut app, m, a) = recording(&dir, 4.0);
    app.song.tracks[m].show_takes = true;
    app.finish_edit();
    let next = app.song.clone();
    key(&mut app, 60, true);
    at(&mut app, 5.0);
    key(&mut app, 60, false);
    key(&mut app, 62, true);
    take(&mut app, a, None);
    let mut next = next;
    next.tracks[m].takes = vec![crate::model::TakeLane { name: "Take 1".into(), ..Default::default() }];
    app.replace_song(next, None);
    app.audio_input_tick();
    assert!(app.song.tracks[a].arrangement.is_empty() && !app.modified, "the take isn't in the next Set");
    at(&mut app, 8.0);
    key(&mut app, 62, false);
    key(&mut app, 64, true);
    at(&mut app, 9.0);
    key(&mut app, 64, false);
    let takes: Vec<usize> = app.song.tracks[m].takes.iter().map(|l| l.clips.iter().map(|c| c.clip.notes.len()).sum()).collect();
    assert_eq!(takes, [0, 1], "a take of its own, with the one note played there");

    // an assistant's new Set
    let (mut app, _, a) = recording(&dir, 4.0);
    app.prefs.mcp_level = 3;
    take(&mut app, a, None);
    let r = app.mcp_handle(&serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "new_set", "arguments": {}}}));
    assert!(!r.unwrap().to_string().contains("\"isError\":true"));
    app.finish_edit();
    app.undo();
    assert_eq!(app.song.tracks[a].arrangement.len(), 1, "the take is in the Set Undo brings back");
}

/// An assistant's open_set, new_set or load_demo that is refused leaves the recording running:
/// a file that isn't there, one that is no Set, a wrong argument (#1340). One that opens a Set
/// ends it, the take kept in the Set before.
#[test]
fn a_set_an_assistant_cannot_open_ends_no_recording() {
    let dir = crate::test_dir::TestDir::new("rec-1340");
    crate::mcp_live::TEST_MCP_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    std::fs::write(dir.join("no-set-1340.ablecraft"), "no Set").unwrap();
    std::fs::write(dir.join("a-set-1340.ablecraft"), serde_json::to_string(&Song::empty()).unwrap()).unwrap();
    let ask = |app: &mut App, name: &str, args: serde_json::Value| app.mcp_handle(&serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})).expect("an answer").to_string();
    let (mut app, _, a) = recording(&dir, 4.0);
    app.prefs.mcp_level = 3;
    take(&mut app, a, None);
    for (name, args) in [("open_set", serde_json::json!({"path": "typo-1340.ablecraft"})), ("open_set", serde_json::json!({"path": "no-set-1340.ablecraft"})), ("open_set", serde_json::json!({})), ("new_set", serde_json::json!({"tempo": "fast"})), ("load_demo", serde_json::json!({"which": "none"}))] {
        let r = ask(&mut app, name, args.clone());
        assert!(r.contains("isError\":true"), "{name} {args}: {r}");
        let rt = app.engine.lock();
        assert!(rt.playing && rt.takes.len() == 1 && app.song.tracks[a].arrangement.is_empty(), "{name} {args} ended the recording");
    }
    let r = ask(&mut app, "open_set", serde_json::json!({"path": "a-set-1340.ablecraft"}));
    crate::mcp_live::TEST_MCP_DIR.with(|d| *d.borrow_mut() = None);
    assert!(!r.contains("\"isError\":true") && app.song.tracks.is_empty() && !app.engine.lock().playing, "{r}");
    app.finish_edit();
    app.undo();
    assert_eq!(app.song.tracks[a].arrangement.len(), 1, "the take is in the Set before");
}

/// A Set that finishes loading while a recording has begun isn't put in its place (#1264).
#[test]
fn a_set_still_loading_does_not_end_a_recording() {
    let dir = crate::test_dir::TestDir::new("rec-1264");
    let (mut app, _, a) = recording(&dir, 4.0);
    let other = dir.join("Other.ablecraft");
    std::fs::write(&other, serde_json::to_string(&Song::empty()).unwrap()).unwrap();
    app.open_path(&other);
    take(&mut app, a, None);
    let ctx = egui::Context::default();
    for _ in 0..1_000 {
        app.poll_opening(&ctx);
        if app.opening.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.song.tracks.len() == 2 && !app.engine.lock().takes.is_empty(), "{}", app.status);
    assert!(app.status.contains("wasn't opened"), "{}", app.status);
}

/// Don't Save leaves the changes marked until another Set is really there: with the file picker
/// cancelled, or a file that won't open, closing asks again (#1284).
#[test]
fn dont_save_then_no_file_keeps_the_changes_marked() {
    let dir = crate::test_dir::TestDir::new("save-1284");
    let (mut app, _, _) = recording(&dir, 0.0);
    app.stop();
    let bad = dir.join("broken.ablecraft");
    std::fs::write(&bad, "not a Set").unwrap();
    for action in [Pending2::Open, Pending2::OpenPath(bad)] {
        app.modified = true;
        app.request(action.clone());
        assert!(app.pending.is_some(), "{action:?}: it asks");
        let mut h = crate::testui::Harness::new(900.0, 600.0);
        let mut view = |ui: &mut egui::Ui| app.windows(&ui.ctx().clone());
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        // (a dialog's top edge follows `ROOM_H`, one for the whole process: another test's window
        // drawn between two frames moves the button from under the click, which is then made again)
        for _ in 0..5 {
            if !h.click_label("Don't Save", &mut view) {
                break;
            }
        }
        assert!(app.pending.is_none(), "{action:?}: answered, {:?}", h.labels());
        let ctx = egui::Context::default();
        while app.opening.is_some() {
            app.poll_opening(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(app.modified, "{action:?}: still unsaved");
        app.request(Pending2::Quit);
        assert!(app.pending.take().is_some(), "{action:?}: Quit asks");
    }
    // a Set that is really brought is unchanged
    app.do_action(Pending2::Template(0));
    assert!(!app.modified);
}

/// Capture MIDI keeps the times of what was played when the tempo changes in the middle, also
/// long after AbleCraft was started (#1272).
#[test]
fn capture_midi_survives_a_tempo_change() {
    let mut app = App::for_tests();
    app.song = Song::empty();
    app.song.add_track(TrackKind::Midi, 0);
    app.sel.set_track(TrackRef::Track(0));
    // (an hour after the start, a second apart, half a second long)
    let at = |s: f64| TEST_IDLE_SECS.with(|t| t.set(Some(3_600.0 + s)));
    app.song.tempo = 120.0;
    at(0.0);
    key(&mut app, 60, true);
    at(0.5);
    key(&mut app, 60, false);
    app.song.tempo = 60.0;
    at(1.0);
    key(&mut app, 64, true);
    at(1.5);
    key(&mut app, 64, false);
    at(2.0);
    app.capture_midi();
    TEST_IDLE_SECS.with(|t| t.set(None));
    let c = app.song.tracks[0].slots.iter().flatten().next().expect("a clip");
    let got: Vec<(u8, f64)> = c.notes.iter().map(|n| (n.pitch, (n.len * 100.0).round() / 100.0)).collect();
    assert_eq!(got, [(60, 0.5), (64, 0.5)]);
    let gap = c.notes[1].start - c.notes[0].start;
    assert!((gap - 1.0).abs() < 0.05, "a second apart at 60 BPM: {gap}");
}

/// A note held under a short one belongs to the phrase that goes on after it: Capture MIDI took the
/// time since the short one for a pause, and left the held one out (#1556).
#[test]
fn capture_midi_keeps_a_note_held_under_a_short_one() {
    for (held_until, notes) in [(16.0, 3), (3.0, 1)] {
        let mut app = App::for_tests();
        app.song = Song::empty();
        app.song.add_track(TrackKind::Midi, 0);
        app.sel.set_track(TrackRef::Track(0));
        app.song.tempo = 60.0;
        let mut on = |s: f64, pitch: u8, down: bool| {
            TEST_IDLE_SECS.with(|t| t.set(Some(3_600.0 + s)));
            key(&mut app, pitch, down);
        };
        // (a beat a second, 4/4: a bass note, a tap over it in bar 1, the next note in bar 4)
        let mut keys = vec![(0.0f64, 36, true), (1.0, 60, true), (1.2, 60, false), (12.5, 64, true), (13.0, 64, false), (held_until, 36, false)];
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (s, p, down) in keys {
            on(s, p, down);
        }
        app.capture_midi();
        TEST_IDLE_SECS.with(|t| t.set(None));
        let c = app.song.tracks[0].slots.iter().flatten().next().expect("a clip");
        assert_eq!(c.notes.len(), notes, "the bass held until {held_until}");
    }
}

/// The clip a take on track `t` became: into the Arrangement, or the Session slot 0.
fn taken(app: &App, t: usize, session: bool) -> Clip {
    let t = &app.song.tracks[t];
    if session { t.slots[0].clone().expect("a clip in the slot") } else { t.arrangement[0].clip.clone() }
}

/// A take on a track with a very long name is written, its file name cut short (#1543), in letters
/// of one byte or three.
#[test]
fn a_take_on_a_track_with_a_long_name_is_written() {
    for name in ["a".repeat(240), "\u{97F3}".repeat(85), format!("a{}", "\u{97F3}".repeat(200))] {
        for session in [false, true] {
            let dir = crate::test_dir::TestDir::new("rec-1543");
            let (mut app, _, a) = recording(&dir, 5.0);
            app.song.tracks[a].name = name.clone();
            take(&mut app, a, session.then_some(0));
            app.finish_recording();
            let path = taken(&app, a, session).audio.expect("audio").path;
            let file = std::path::Path::new(&path).file_name().unwrap().to_string_lossy().to_string();
            assert!(file.len() < 200 && path.starts_with(&*dir.join("Samples").to_string_lossy()), "{path}");
            assert!((crate::model::load_audio(&path).expect("written").seconds() - 1.0).abs() < 0.1);
            assert_eq!(app.song.tracks[a].name, name, "the track keeps its name");
        }
    }
}

/// A take is never lost because its file can't be written (#1553): AbleCraft's own folder gets it when
/// the Set's can't; when that can't either, the clip plays what was recorded, saving and closing say
/// so, and it is written as soon as a folder takes it - undo steps name the file too.
#[test]
fn a_take_whose_file_cannot_be_written_is_kept() {
    let fail = |ends: &[&str]| crate::engine::FAIL_RENDER_WRITE.with(|f| *f.borrow_mut() = ends.iter().map(|s| s.to_string()).collect());
    for session in [false, true] {
        let dir = crate::test_dir::TestDir::new("rec-1553");
        // (a file where the Samples folder would be: nothing can be written there)
        std::fs::write(dir.join("Samples"), b"x").unwrap();
        let loud = |c: &Clip| c.audio.as_ref().and_then(|a| a.data.as_ref()).is_some_and(|d| d.frames() > 40_000 && (d.ch()[0][20_000] - 0.2).abs() < 1e-6);
        let (mut app, _, a) = recording(&dir, 5.0);
        app.song.tracks[a].name = format!("Vocal {}", dir.file_name().unwrap().to_string_lossy());
        take(&mut app, a, session.then_some(0));
        app.finish_recording();
        let c = taken(&app, a, session);
        let path = PathBuf::from(&c.audio.as_ref().unwrap().path);
        assert!(loud(&c) && path.starts_with(crate::prefs::app_dir()) && path.is_file(), "{}", path.display());
        assert!(app.status.contains("couldn't be written beside the Set"), "{}", app.status);
        assert!(app.unsaved_takes.is_empty());
        let _ = std::fs::remove_file(&path);

        // no folder at all
        let (mut app, _, a) = recording(&dir, 5.0);
        fail(&[".wav"]);
        take(&mut app, a, session.then_some(0));
        app.finish_recording();
        app.finish_edit();
        assert!(loud(&taken(&app, a, session)), "kept in its clip");
        assert!(app.status.contains("no file yet"), "{}", app.status);
        let set = dir.join("Set.ablecraft");
        assert!(!app.save_to(set.clone()) && app.modified && set.is_file(), "the Set is saved, not the recording: {}", app.status);
        // (closing asks, also when it is set not to)
        app.prefs.ask_save_on_close = false;
        app.request(Pending2::New);
        assert!(app.pending.take().is_some() && loud(&taken(&app, a, session)));
        app.song.tracks[0].name = "Other".into();
        app.changed();
        app.finish_edit();
        // the disk is back
        fail(&[]);
        app.takes_tick(1e9);
        assert!(app.unsaved_takes.is_empty(), "{}", app.status);
        let back = PathBuf::from(&taken(&app, a, session).audio.unwrap().path);
        assert!(back.is_file() && back.starts_with(crate::prefs::app_dir()));
        app.undo();
        assert_eq!(PathBuf::from(&taken(&app, a, session).audio.unwrap().path), back, "after Undo too");
        assert!(app.save_to(set.clone()) && !app.modified, "{}", app.status);
        let again = load_set(&set).unwrap();
        let t = &again.tracks[a];
        assert!(loud(if session { t.slots[0].as_ref().unwrap() } else { &t.arrangement[0].clip }), "and the Set opened again has it");
        let _ = std::fs::remove_file(&back);
    }
}

/// Notes recorded past a time signature change (at beat 4) go into clips on the bar lines drawn: a
/// new one four bars long from the line before the note, one running on past its clip's end takes
/// the clip to the next line, and record quantization puts them on the beats of their bar (#1282).
#[test]
fn recorded_clips_follow_the_bar_lines() {
    let play = |num: u32, den: u32, quant: f64, from: f64, to: f64, clip: Option<ArrClip>| {
        let dir = crate::test_dir::TestDir::new("rec-1282");
        let (mut app, m, _) = recording(&dir, from);
        app.song.sig_changes = vec![crate::model::SigChange { beat: 4.0, num, den }];
        app.song.tracks[m].show_takes = true;
        app.song.tracks[m].arrangement = clip.into_iter().collect();
        app.prefs.record_quant = quant;
        key(&mut app, 60, true);
        at(&mut app, to);
        key(&mut app, 60, false);
        let t = &app.song.tracks[m];
        let spans = |c: &[ArrClip]| c.iter().map(|a| (a.start, a.len, a.clip.length)).collect::<Vec<_>>();
        (spans(&t.arrangement), spans(&t.takes[0].clips), recorded(&app, m))
    };
    // 3/4: lines at 4, 7, 10, 13, 16, 19
    let four = vec![(7.0, 12.0, 12.0)];
    assert_eq!(play(3, 4, 0.0, 8.0, 8.5, None), (four.clone(), four, vec![(60, 8.0, 0.5)]));
    let mut c = Clip::midi("a", [0, 0, 0], 3.0);
    c.looping = false;
    assert_eq!(play(3, 4, 0.0, 6.5, 8.5, Some(ArrClip::new(4.0, 3.0, c))).0, [(4.0, 6.0, 6.0)]);
    // 7/8: lines at 4, 7.5, 11; the beats of the second bar at 7.5, 8.5, 9.5 and 10.5
    let (clips, _, notes) = play(7, 8, 1.0, 8.25, 9.25, None);
    assert_eq!((clips[0].0, notes[0].1), (7.5, 8.5));
}

/// A note recorded past the End of an Arrangement clip that doesn't loop is heard: the clip ends at
/// the bar line after it, whatever its loop's length; one before the End leaves it (#1466).
#[test]
fn a_note_recorded_past_the_end_marker_is_heard() {
    let dir = crate::test_dir::TestDir::new("end-1466");
    for (length, beat, end) in [(8.0, 6.0, 8.0), (16.0, 6.0, 8.0), (4.0, 9.0, 12.0), (8.0, 2.0, 4.0)] {
        let (mut app, m, _) = recording(&dir, beat);
        let mut c = Clip::midi("c", [0, 0, 0], length);
        (c.looping, c.end_marker) = (false, 4.0);
        app.song.tracks[m].arrangement = vec![ArrClip::new(0.0, 12.0, c)];
        app.finish_edit();
        key(&mut app, 60, true);
        at(&mut app, beat + 0.5);
        key(&mut app, 60, false);
        let a = &app.song.tracks[m].arrangement[0];
        assert_eq!(a.clip.notes.len(), 1, "{}", app.status);
        assert_eq!((crate::model::clip_end(&a.clip), a.clip.length, a.len), (end, length.max(end), 12.0), "a note at {beat}");
        let heard = crate::editops::arr_clip_notes(a);
        assert_eq!(heard.len(), 1, "a note at {beat}: {heard:?}");
        assert!((heard[0].start - beat).abs() < 1e-6);
    }
}

/// A Set saved in `dir` with a MIDI track and an audio track armed, and a third track that makes
/// everything wait: played `delay` ms late (early below 0), or with a device that has latency.
fn played_to_the_click(dir: &crate::test_dir::TestDir, delay: f32, latent: bool) -> (App, usize, usize) {
    let mut app = App::for_tests();
    app.song = Song::empty();
    app.song.tempo = 120.0;
    app.path = Some(dir.join("Set.ablecraft"));
    (app.prefs.driver_comp_ms, app.prefs.record_quant) = (0.0, 0.0);
    let (m, a, o) = (app.song.add_track(TrackKind::Midi, 0), app.song.add_track(TrackKind::Audio, 1), app.song.add_track(TrackKind::Audio, 2));
    for t in [m, a] {
        app.song.tracks[t].arm = true;
        app.song.tracks[t].devices.clear();
        // (the click coming back in isn't heard again)
        app.song.tracks[t].monitor = 2;
    }
    app.song.tracks[m].monitor = 0;
    app.song.tracks[o].delay_ms = delay;
    app.song.tracks[o].devices = if latent { vec![app.song.device("spectral_blur").unwrap()] } else { vec![] };
    (app, m, a)
}

/// Where the clicks in a recording begin, in samples: loud after an eighth of a second of quiet.
fn hits(x: impl IntoIterator<Item = f32>) -> Vec<usize> {
    let mut quiet = usize::MAX / 2;
    x.into_iter().enumerate().filter_map(|(i, v)| {
        let first = v.abs() > 0.02 && quiet > 6_000;
        quiet = if v.abs() > 0.02 { 0 } else { quiet + 1 };
        first.then_some(i)
    }).collect()
}

/// Keys and sound played exactly to the click - and so to the music - land on its beats, whatever makes
/// what is heard wait: a track with a negative Track Delay, a device with latency, both; with neither,
/// or with a positive delay, where they always did. Into the Arrangement and into a slot, round a loop
/// too (#1506, #1572).
#[test]
fn takes_land_where_they_were_played() {
    // (the other track's Track Delay, a device with latency on it)
    for (delay, latent) in [(0.0, false), (50.0, false), (-100.0, false), (0.0, true), (-100.0, true)] {
        for (slot, looped) in [(false, false), (false, true), (true, false)] {
            let what = format!("delay {delay}, latency {latent}, slot {slot}, looped {looped}");
            let dir = crate::test_dir::TestDir::new("rec-1506");
            let (mut app, m, a) = played_to_the_click(&dir, delay, latent);
            (app.song.loop_on, app.song.loop_start, app.song.loop_len) = (looped, 0.0, 4.0);
            app.song.quant = 4.0;
            app.song.fix();
            if slot {
                app.song.tracks[m].slots[0] = Some(Clip::midi("Recording", [0, 0, 0], 16.0));
            }
            app.finish_edit();
            app.engine.lock().rebuild_at(48_000.0);
            app.engine.sync_song(&app.song);
            let (mu, au) = (app.song.tracks[m].uid, app.song.tracks[a].uid);
            let wait = {
                let mut rt = app.engine.lock();
                rt.input_fifo = Some(Arc::new(crate::engine::InputRing::new(4_096)));
                (rt.metronome, rt.click_div) = (true, 1.0);
                if slot {
                    rt.begin_slot_rec(au, 0, false);
                    rt.launch(mu, 0);
                } else {
                    rt.rec_on = true;
                    rt.play();
                }
                rt.render(64);
                rt.pdc_total
            };
            assert_eq!(wait > 1_000, latent || delay < 0.0, "{what}: everything waits {wait} frames");
            app.record = true;
            app.rv.playing = true;
            if slot {
                let ps = app.engine.lock().tracks[&mu].playing;
                app.rv.tracks.entry(mu).or_default().playing = ps;
            }
            // the player: a key down at every click heard, and a microphone that hears the click
            let (mut quiet, mut down, mut pressed) = (0, None, vec![]);
            let mut block = 0;
            while block * 64 < 165_600 + wait {
                let hit = {
                    let mut rt = app.engine.lock();
                    if block > 0 {
                        rt.render(64);
                    }
                    let out = rt.out.clone();
                    let ring = rt.input_fifo.clone().unwrap();
                    out.chunks(2).for_each(|f| assert!(ring.push([f[0], f[0]])));
                    out.iter().any(|v| v.abs() > 0.02)
                };
                if hit && quiet > 100 || hit && pressed.is_empty() {
                    key(&mut app, 60, true);
                    down = Some(block);
                    pressed.push(app.engine.lock().beat);
                }
                quiet = if hit { 0 } else { quiet + 1 };
                if down.is_some_and(|d| block == d + 60) {
                    key(&mut app, 60, false);
                    down = None;
                }
                block += 1;
            }
            assert_eq!(pressed.len(), 7, "{what}: a click a beat: {pressed:?}");
            // the notes: on the beats
            let notes: Vec<f64> = if slot {
                app.song.tracks[m].slots[0].as_ref().unwrap().notes.iter().map(|n| n.start).collect()
            } else {
                recorded(&app, m).iter().map(|n| n.1).collect()
            };
            assert!(notes.len() >= 6, "{what}: {notes:?}");
            let beat = |k: usize| if looped { k % 4 } else { k } as f64;
            for (k, &at) in pressed.iter().enumerate().take(6) {
                assert!(notes.iter().any(|n| (n - beat(k)).abs() < 0.008), "{what}: the note played to beat {k} is at none of {notes:?}");
                if wait == 0 {
                    assert!(notes.iter().any(|n| (n - at).abs() < 1e-9), "{what}: as before, at the transport's own {at}: {notes:?}");
                }
            }
            assert!(notes.iter().all(|n| (n - n.round()).abs() < 0.008), "{what}: {notes:?}");
            // the sound: its clicks on the beats
            app.record = false;
            app.engine.lock().rec_on = false;
            if slot {
                app.finish_slot_take(au);
            } else {
                app.place_running_takes();
            }
            let (from, clip) = if slot {
                (0.0, app.song.tracks[a].slots[0].clone().unwrap_or_else(|| panic!("{what}: {}", app.status)))
            } else {
                let c = &app.song.tracks[a].arrangement[0];
                (c.start, c.clip.clone())
            };
            let data = clip.audio.as_ref().unwrap().data.clone().unwrap();
            let hits: Vec<f64> = hits(data.ch()[0].iter().copied()).into_iter().map(|i| from + i as f64 / 24_000.0).collect();
            assert!(hits.len() >= 6, "{what}: {hits:?}");
            for (k, h) in hits.iter().enumerate() {
                assert!((h - k as f64).abs() < 0.004, "{what}: the click of beat {k} is at {h} in the take: {hits:?}");
            }
        }
    }
}

/// Record pressed while the song already plays: the take and the notes begin with what was played to
/// what is heard then, nothing of it lost, however long Delay Compensation's wait - in the middle, just
/// after Play, a move of the playhead or the loop's wrap, over a change of tempo, and on a track armed
/// while it records. With no wait the take starts where the transport is, as ever (#1506).
#[test]
fn a_take_begun_while_playing_keeps_what_was_played() {
    // (what comes first, by the transport's block of 64; recording from block; the beat it is heard at,
    // and the beats of the clicks heard then)
    type Case = (&'static str, usize, fn(&mut App, usize), usize, f64, &'static [f64]);
    let cases: [Case; 7] = [
        ("in the middle", 0, |_, _| {}, 712, 1.9, &[2.0, 3.0, 4.0, 5.0]),
        ("just after Play", 0, |_, _| {}, 45, 0.0, &[0.0, 1.0, 2.0, 3.0]),
        ("after a move", 712, |a, _| a.engine.lock().locate(8.0), 757, 8.0, &[8.0, 9.0, 10.0]),
        ("after the wrap", 0, |a, _| {
            (a.song.loop_on, a.song.loop_start, a.song.loop_len) = (true, 0.0, 2.0);
            a.engine.sync_song(&a.song);
        }, 795, 0.0, &[0.0, 1.0]),
        ("over a change of tempo", 0, |a, _| {
            let p = |beat: f64, bpm: f32| crate::model::AutoPoint { beat, value: crate::model::tempo_to_norm(bpm as f64), curve: 0.0 };
            a.song.master.auto = vec![crate::model::AutoLane { target: crate::model::AutoTarget::Tempo, points: vec![p(0.0, 120.0), p(1.95, 120.0), p(1.95, 90.0)], unlinked: 0.0 }];
            a.engine.sync_song(&a.song);
        }, 712, 1.9, &[2.0, 3.0, 4.0]),
        // (nothing that was played in the count-in is in it - #1741)
        ("after a count-in", 0, |a, _| a.engine.lock().count_in_end = Some(4.0), 1_545, 4.0, &[4.0, 5.0, 6.0, 7.0]),
        ("armed while it records", 0, |a, au| a.song.tracks[au].arm = false, 712, 1.9, &[2.0, 3.0, 4.0, 5.0]),
    ];
    for (delay, latent) in [(0.0, false), (-100.0, false), (0.0, true)] {
        for (name, first_at, first, press, begins, clicks) in cases {
            let what = format!("{name}, delay {delay}, latency {latent}");
            let dir = crate::test_dir::TestDir::new("rec-1506");
            let (mut app, m, a) = played_to_the_click(&dir, delay, latent);
            app.song.fix();
            app.finish_edit();
            app.engine.lock().rebuild_at(48_000.0);
            app.engine.sync_song(&app.song);
            if first_at == 0 {
                first(&mut app, a);
                app.engine.sync_song(&app.song);
            }
            let ring = Arc::new(crate::engine::InputRing::new(4_096));
            let wait = {
                let mut rt = app.engine.lock();
                rt.input_fifo = Some(ring.clone());
                (rt.metronome, rt.click_div) = (true, 1.0);
                (rt.rec_on, rt.playing) = (name.starts_with("armed"), false);
                rt.render(64);
                rt.play();
                rt.pdc_total
            };
            assert_eq!(wait > 1_000, latent || delay < 0.0, "{what}: everything waits {wait} frames");
            app.rv.playing = true;
            // (as much later as the wait: the same place is heard)
            // (just after Play: before anything is heard)
            let press = match name {
                "just after Play" if wait > 0 => 10,
                n if n.starts_with("just") || n.starts_with("after") => press,
                _ => press + wait.div_ceil(64),
            };
            // (what is heard 45 blocks after a jump: nothing of it yet, or that much of it)
            let begins = if name.starts_with("after") || wait == 0 && name.starts_with("just") { begins + (45.0 - wait as f64 / 64.0).max(0.0) / 375.0 } else { begins };
            let mut started = 0.0;
            let (mut quiet, mut down) = (0, None);
            let mut held_now = 0.0;
            for block in 0..press + 1_300 {
                if block == first_at && block > 0 {
                    first(&mut app, a);
                }
                if block == press {
                    app.song.tracks[a].arm = true;
                    app.engine.sync_song(&app.song);
                    app.record = true;
                    let mut rt = app.engine.lock();
                    rt.rec_on = true;
                    (started, held_now) = (rt.beat, rt.heard().beat);
                }
                let hit = {
                    let mut rt = app.engine.lock();
                    rt.render(64);
                    rt.out.chunks(2).for_each(|f| assert!(ring.push([f[0], f[0]])));
                    rt.out.iter().any(|v| v.abs() > 0.02)
                };
                if hit && (quiet > 100 || down.is_none() && quiet == block) {
                    key(&mut app, 60, true);
                    down = Some(block);
                }
                quiet = if hit { 0 } else { quiet + 1 };
                if down.is_some_and(|d| block == d + 60) {
                    key(&mut app, 60, false);
                }
            }
            app.record = false;
            app.engine.lock().rec_on = false;
            app.place_running_takes();
            let c = &app.song.tracks[a].arrangement[0];
            // (the input's own way in, measured, is taken off as well: under a block or two)
            assert!((c.start - begins).abs() < 0.03, "{what}: it begins at {}, not {begins}", c.start);
            if wait == 0 {
                assert_eq!(c.start, started, "{what}: as before, at the transport's place");
            } else if !name.starts_with("after") {
                assert!((c.start - held_now).abs() < 0.03, "{what}: at what is heard, {held_now}: {}", c.start);
            }
            let data = c.clip.audio.as_ref().unwrap().data.clone().unwrap();
            let hits: Vec<f64> = hits(data.ch()[0].iter().copied()).into_iter().map(|i| crate::model::beat_after(&app.song, c.start, i as f64 / 48_000.0)).collect();
            let notes: Vec<f64> = recorded(&app, m).iter().map(|n| n.1).collect();
            for at in clicks.iter().filter(|at| **at > c.start - 0.03) {
                assert!(hits.iter().any(|h| (h - at).abs() < 0.008), "{what}: the hit on beat {at} is at none of {hits:?}");
                assert!(notes.iter().any(|h| (h - at).abs() < 0.008), "{what}: the note on beat {at} is at none of {notes:?}");
            }
            assert!(hits.iter().all(|h| (h - h.round()).abs() < 0.008), "{what}: {hits:?}");
        }
    }
}

/// Capture MIDI, and the keys still down when it stops, go by the place that is heard: notes played to
/// the click are on its beats, with everything held back 100 ms too (#1579).
#[test]
fn captured_and_held_notes_lie_where_they_were_played() {
    for delay in [0.0, -100.0] {
        for capture in [true, false] {
            let mut app = App::for_tests();
            app.song = Song::empty();
            app.song.tempo = 120.0;
            app.prefs.record_quant = 0.0;
            let (m, o) = (app.song.add_track(TrackKind::Midi, 0), app.song.add_track(TrackKind::Audio, 1));
            (app.song.tracks[m].arm, app.song.tracks[m].monitor) = (true, 0);
            app.song.tracks[o].delay_ms = delay;
            app.song.fix();
            app.sel.set_track(TrackRef::Track(m));
            app.finish_edit();
            app.engine.lock().rebuild_at(48_000.0);
            app.engine.sync_song(&app.song);
            let wait = {
                let mut rt = app.engine.lock();
                rt.render(64);
                rt.play();
                rt.pdc_total / 64
            };
            assert_eq!(wait, if delay < 0.0 { 75 } else { 0 });
            app.rv.playing = true;
            app.record = !capture;
            TEST_IDLE_SECS.with(|t| t.set(Some(3_600.0)));
            // (heard: a key down on beats 1 and 3 - 375 blocks a beat - the first for half a beat, the
            // second still down at beat 4.5, when it ends)
            for block in 0..=(4.5 * 375.0) as usize + wait {
                TEST_IDLE_SECS.with(|t| t.set(Some(3_600.0 + block as f64 * 64.0 / 48_000.0)));
                let at = |beat: f64| block == (beat * 375.0) as usize + wait;
                if at(1.0) || at(3.0) {
                    key(&mut app, 60, true);
                } else if at(1.5) {
                    key(&mut app, 60, false);
                } else if at(4.5) {
                    break;
                }
                app.engine.lock().render(64);
            }
            if capture {
                app.capture_midi();
            } else {
                app.stop();
            }
            TEST_IDLE_SECS.with(|t| t.set(None));
            let what = format!("delay {delay}, captured {capture}: {}", app.status);
            // (captured: a clip in the first free slot, from the bar the notes began in)
            let got: Vec<(f64, f64)> = if capture {
                app.song.tracks[m].slots[0].iter().flat_map(|c| c.notes.iter().map(|n| (n.start, n.len))).collect()
            } else {
                recorded(&app, m).iter().map(|n| (n.1, n.2)).collect()
            };
            assert_eq!(got.len(), 2, "{what}: {got:?}");
            for (n, want) in got.iter().zip([(1.0, 0.5), (3.0, 1.5)]) {
                assert!((n.0 - want.0).abs() < 0.01 && (n.1 - want.1).abs() < 0.01, "{what}: {n:?}, not {want:?}");
            }
        }
    }
}

/// The wait changing while a take is recorded - a track moved early, and back - leaves what comes after
/// on its beats too (#1506, #1572).
#[test]
fn a_wait_that_changes_leaves_the_take_in_step() {
    let mut s = Song::empty();
    s.tempo = 120.0;
    let (a, o) = (s.add_track(TrackKind::Audio, 0), s.add_track(TrackKind::Audio, 1));
    (s.tracks[a].arm, s.tracks[a].monitor) = (true, 2);
    s.fix();
    let uid = s.tracks[a].uid;
    let mut rt = crate::engine::Rt::new_offline(&s, 48_000.0);
    let ring = Arc::new(crate::engine::InputRing::new(4_096));
    rt.input_fifo = Some(ring.clone());
    (rt.metronome, rt.click_div, rt.rec_on) = (true, 1.0, true);
    rt.play();
    for block in 0..8 * 375 {
        // (100 ms early from beat 2.4, a quarter of that from beat 5.4)
        for (at, delay) in [(900, -100.0), (2_025, -25.0)] {
            if block == at {
                s.tracks[o].delay_ms = delay;
                rt.sync(&s);
            }
        }
        rt.render(64);
        rt.out.chunks(2).for_each(|f| assert!(ring.push([f[0], f[0]])));
    }
    let take = rt.takes.remove(&uid).unwrap().1.into_vec();
    // (64 frames is how late the input comes here)
    let hits: Vec<f64> = hits(take.chunks(2).skip(64).map(|f| f[0])).into_iter().map(|i| i as f64 / 24_000.0).collect();
    assert!(hits.len() >= 7 && hits.iter().all(|h| (h - h.round()).abs() < 0.004), "{hits:?}");
}

/// A take going on into the first slot of the armed audio track, its sound come in through the input:
/// half a second of it from beat 0, as the record button in the slot starts it.
fn slot_take_running(dir: &crate::test_dir::TestDir) -> (App, usize, u64) {
    let (mut app, _, a) = recording(dir, 0.0);
    let uid = app.song.tracks[a].uid;
    app.record = false;
    app.engine.stand_in_input = Some((Ok(()), 0));
    app.engine.lock().stop();
    app.rv.playing = false;
    app.engine.lock().rebuild_at(48_000.0);
    app.engine.sync_song(&app.song);
    let ring = Arc::new(crate::engine::InputRing::new(4_096));
    app.engine.lock().input_fifo = Some(ring.clone());
    app.audio_record_into_slot(a, 0);
    for _ in 0..375 {
        for _ in 0..64 {
            ring.push([0.2, 0.2]);
        }
        app.engine.lock().render(64);
    }
    // (the frame so far: the screen has read the transport, which plays, and the take goes on)
    app.rv.playing = true;
    app.audio_input_tick();
    assert!(app.engine.lock().slot_rec.contains_key(&uid) && app.song.tracks[a].slots[0].is_none(), "still recording");
    (app, a, uid)
}

/// A slot's record button in the same frame as Stop, before the screen has read that the song stands,
/// starts the song at the insert marker and records from there: by the screen's word for it, the song
/// went on from where it was stopped (#1813, #1882).
#[test]
fn a_slot_take_begun_just_after_a_stop_starts_the_song() {
    let dir = crate::test_dir::TestDir::new("rec-1882");
    let (mut app, a, uid) = slot_take_running(&dir);
    app.finish_slot_take(uid);
    app.song.tracks[a].slots[0] = None;
    app.engine.sync_song(&app.song);
    app.engine.lock().stop();
    assert!(app.rv.playing, "the screen hasn't seen the stop yet");
    // (from the insert marker, as Play starts it, not from where it was stopped)
    app.start_marker = 8.0;
    app.audio_record_into_slot(a, 0);
    let mut rt = app.engine.lock();
    assert!(rt.playing && rt.slot_rec.get(&uid) == Some(&0));
    assert_eq!(rt.beat, 8.0);
    let ring = rt.input_fifo.clone().unwrap();
    for _ in 0..75 {
        (0..64).for_each(|_| assert!(ring.push([0.2, 0.2])));
        rt.render(64);
    }
    drop(rt);
    app.finish_slot_take(uid);
    let clip = app.song.tracks[a].slots[0].as_ref().unwrap_or_else(|| panic!("{}", app.status));
    assert!(clip.audio.as_ref().and_then(|a| a.data.as_ref()).expect("its sound").seconds() > 0.05);
}

/// Stop while audio is recorded into a session slot stops: the take goes into its slot, and the song
/// stays stopped, whatever stopped it (#1813). A take that ends while the song plays on - the slot's
/// button again, its track disarmed - plays on in its slot; the track's Stop and Stop All Clips leave it
/// there.
#[test]
fn stop_ends_a_slot_take_and_the_song() {
    let ways: [Way; 9] = [
        ("Space", |a| assert!(a.run_command(&egui::Context::default(), "playback.play"))),
        ("the Stop button", |a| a.stop_pressed()),
        ("a mapped key", |a| a.run_mapping(MapTarget::Stop)),
        ("a control surface", |a| a.surface_act(crate::surface::Act::Stop)),
        ("the audio engine off", |a| a.toggle_audio_engine()),
        ("the engine itself", |a| a.engine.lock().stop()),
        ("MIDI clock Stop", |a| {
            a.ext_sync = true;
            for k in 0..50u64 {
                let t = 1_000_000 + k * 20_833;
                a.follow_clock(0, [0xF8, 0, 0], t, t);
            }
            a.follow_clock(0, [0xFC, 0, 0], 2_050_000, 2_050_000);
        }),
        ("Network Sync", |a| {
            a.netsync = Some(crate::netsync::NetSync::start(a.engine.readout(), 0, true));
            (a.prefs.net_sync, a.prefs.net_start_stop) = (true, true);
            a.net_new_session();
            a.net_frame();
            {
                let mut st = a.netsync.as_ref().unwrap().state();
                st.run = false;
                st.run_events += 1;
            }
            a.net_frame();
        }),
        ("another Set asked for", |a| a.request(Pending2::New)),
    ];
    for (what, stop) in ways {
        let dir = crate::test_dir::TestDir::new("rec-1813");
        let (mut app, a, uid) = slot_take_running(&dir);
        stop(&mut app);
        for _ in 0..3 {
            app.audio_input_tick();
            app.engine.lock().render(64);
        }
        let clip = app.song.tracks[a].slots[0].as_ref().unwrap_or_else(|| panic!("{what}: {}", app.status));
        let secs = clip.audio.as_ref().and_then(|a| a.data.as_ref()).expect("its sound").seconds();
        assert!((secs - 0.5).abs() < 0.01, "{what}: {secs} s");
        let rt = app.engine.lock();
        assert!(!rt.playing && rt.slot_rec.is_empty() && rt.tracks[&uid].playing.is_none(), "{what}: the song plays on");
    }
    type End = fn(&mut App, usize, u64);
    let on: [(&str, End, bool); 4] = [
        ("its button again", |a, t, _| a.audio_record_into_slot(t, 0), true),
        ("disarmed", |a, t, _| a.song.tracks[t].arm = false, true),
        ("the track's Stop", |a, _, u| a.stop_track_or_group(u), false),
        ("Stop All Clips", |a, _, _| a.stop_all_clips(), false),
    ];
    for (what, end, plays) in on {
        let dir = crate::test_dir::TestDir::new("rec-1813");
        let (mut app, a, uid) = slot_take_running(&dir);
        app.song.quant = 0.0;
        app.engine.sync_song(&app.song);
        end(&mut app, a, uid);
        app.audio_input_tick();
        app.engine.lock().render(64);
        assert!(app.song.tracks[a].slots[0].is_some(), "{what}: {}", app.status);
        let rt = app.engine.lock();
        assert_eq!((rt.playing, rt.tracks[&uid].playing.is_some()), (true, plays), "{what}");
    }
}

/// A recording no folder took is followed wherever its clip was copied to (#1815): another Set opened,
/// it can be pasted there, and then counts as having no file; once it is written, what is pasted names
/// the file - copied as a clip from a slot or the Arrangement, with its track, or with its time, or used
/// by a script that was running meanwhile.
#[test]
fn a_copied_take_without_a_file_is_not_lost() {
    let fail = |ends: &[&str]| crate::engine::FAIL_RENDER_WRITE.with(|f| *f.borrow_mut() = ends.iter().map(|s| s.to_string()).collect());
    type Copy = fn(&mut App, usize);
    let copies: [(&str, bool, Copy); 5] = [
        ("a slot's clip", true, |a, t| {
            a.view = View::Session;
            a.sel.set_clip(Some(ClipSel::Slot(t, 0)));
            a.copy(false);
        }),
        ("the Arrangement's clip", false, |a, t| {
            a.view = View::Arrange;
            a.sel.set_clip(Some(ClipSel::Arr(t, 0)));
            a.copy(false);
        }),
        ("the track", true, |a, t| a.set_clipboard(Clipboard::Track(a.song.tracks[t].clone()))),
        ("the track in its group", true, |a, t| a.set_clipboard(Clipboard::Tracks(vec![a.song.tracks[t].clone()]))),
        ("the time", false, |a, _| {
            let chunk = a.song.copy_time(0.0, 16.0);
            a.set_clipboard(Clipboard::Time(chunk));
        }),
    ];
    let paths = |app: &App| app.song.audio_refs().iter().map(|(_, a)| a.path.clone()).collect::<Vec<_>>();
    for (what, session, copy) in copies {
        for other_set in [false, true] {
            let what = format!("{what}, another Set {other_set}");
            let dir = crate::test_dir::TestDir::new("rec-1815");
            std::fs::write(dir.join("Samples"), b"x").unwrap();
            let (mut app, _, a) = recording(&dir, 5.0);
            fail(&[".wav"]);
            take(&mut app, a, session.then_some(0));
            app.finish_recording();
            app.finish_edit();
            copy(&mut app, a);
            assert_eq!(app.unsaved_takes.len(), 1, "{what}");
            let lost = app.unsaved_takes[0].0.to_string_lossy().to_string();
            if other_set {
                app.request(Pending2::New);
                assert!(app.pending.take().is_some(), "{what}: it asks");
                app.replace_song(Song::empty(), None);
                assert!(app.take_note.is_none());
                app.request(Pending2::New);
                assert!(app.pending.take().is_none(), "{what}: the new Set has nothing to save");
                app.song.add_track(TrackKind::Audio, 0);
                app.song.fix();
                app.changed();
                app.finish_edit();
                app.view = if session { View::Session } else { View::Arrange };
                app.sel.set_track(TrackRef::Track(0));
                if session {
                    app.sel.set_clip(Some(ClipSel::Slot(0, 1)));
                }
                // (pasted while it has no file: the Set can't be saved whole yet)
                if !what.contains("time") {
                    app.paste();
                    app.finish_edit();
                    assert!(paths(&app).contains(&lost), "{what}: {} {:?}", app.status, paths(&app));
                    let set = dir.join("Other.ablecraft");
                    assert!(!app.save_to(set) && app.status.contains("no file yet"), "{what}: {}", app.status);
                }
            }
            app.script.doc.replace("app.add_track{name = 'AI'}");
            app.script_start(false, crate::script::Author::Person).expect("it starts");
            // the disk is back
            fail(&[]);
            app.takes_tick(1e9);
            assert!(app.unsaved_takes.is_empty(), "{what}: {}", app.status);
            for _ in 0..1000 {
                app.script_slice();
            }
            let mut copied = vec![];
            app.clipboard.as_mut().unwrap().audio_refs_mut(&mut |r| copied.push(r.path.clone()));
            let set: Vec<String> = paths(&app);
            assert!(!copied.is_empty(), "{what}");
            for p in copied.iter().chain(&set) {
                assert!(*p != lost && std::path::Path::new(p).is_file(), "{what}: {p}");
            }
            let _ = std::fs::remove_file(&copied[0]);
        }
    }
}

/// A recording never takes the place of another's file: with its name taken - another window's, made in
/// the same millisecond - it gets a number, and the clip names that file. Two tests running at one
/// moment lost a take this way on GitHub.
#[test]
fn a_recording_never_replaces_another_file() {
    let fail = |ends: &[&str]| crate::engine::FAIL_RENDER_WRITE.with(|f| *f.borrow_mut() = ends.iter().map(|s| s.to_string()).collect());
    for session in [false, true] {
        let dir = crate::test_dir::TestDir::new("rec-same-name");
        let (mut app, _, a) = recording(&dir, 5.0);
        fail(&[".wav"]);
        take(&mut app, a, session.then_some(0));
        app.finish_recording();
        app.finish_edit();
        assert!(app.unsaved_takes.len() == 1 && std::fs::read_dir(dir.join("Samples").join("Recorded")).unwrap().next().is_none(), "nothing half made stays");
        let wanted = app.unsaved_takes[0].0.clone();
        std::fs::write(&wanted, b"another's").unwrap();
        fail(&[]);
        app.takes_tick(1e9);
        let path = PathBuf::from(taken(&app, a, session).audio.unwrap().path);
        assert!(app.unsaved_takes.is_empty() && path != wanted && path.parent() == wanted.parent(), "{}", path.display());
        assert!((crate::model::load_audio(&path.to_string_lossy()).unwrap().seconds() - 1.0).abs() < 0.1);
        assert_eq!(std::fs::read(&wanted).unwrap(), b"another's");
    }
    // many at once, all wanting one name
    let dir = crate::test_dir::TestDir::new("rec-at-once");
    let want = dir.join("Take.wav");
    let mut at: Vec<(usize, PathBuf)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..8).map(|k| (k, s.spawn({ let want = &want; move || write_take(want, &vec![0.1; 2_000 * (k + 1)], 48_000).unwrap() }))).collect();
        all.into_iter().map(|(k, t)| (k, t.join().unwrap())).collect()
    });
    for (k, p) in &at {
        assert_eq!(crate::model::load_audio(&p.to_string_lossy()).unwrap().frames(), 1_000 * (k + 1), "{}", p.display());
    }
    at.sort_by(|x, y| x.1.cmp(&y.1));
    at.dedup_by(|x, y| x.1 == y.1);
    assert_eq!(at.len(), 8);
}
