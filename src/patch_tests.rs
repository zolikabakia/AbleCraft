//! Tests of what a hosted plug-in's sound lives through (src/app.rs, src/engine.rs): the patch it
//! has now - picked in its own window, in no saved file yet - goes with it.

use super::*;
use crate::model::Device;
use crate::plugins::stand_in;

/// An empty Set with an audio track holding a stand-in plug-in, running with the patch "mine"
/// that the Set doesn't know of.
fn with_plugin() -> (App, usize, u64) {
    stand_in::register();
    let mut app = App::for_tests();
    app.song = Song::empty();
    let t = app.song.add_track(TrackKind::Audio, 0);
    let mut d = app.song.device("stereo_utility").unwrap();
    d.kind = stand_in::ID.into();
    let uid = d.uid;
    app.song.tracks[t].devices = vec![d];
    app.changed();
    app.finish_edit();
    app.sel.set_track(TrackRef::Track(t));
    app.sel.set_device(Some(0));
    pick(&app, uid, b"mine");
    (app, t, uid)
}

pub(super) fn pick(app: &App, uid: u64, patch: &[u8]) {
    assert!(app.engine.lock().put_plugin(uid, stand_in::with_patch(patch)), "it runs");
}

/// The patch `uid` runs with.
fn patch(app: &App, uid: u64) -> Option<String> {
    app.engine.lock().hosted_state(uid).map(|p| String::from_utf8(p).unwrap())
}

fn mine(app: &App, uid: u64, what: &str) {
    assert_eq!(patch(app, uid).as_deref(), Some("mine"), "{what}");
}

/// The plug-ins on `devs`, in racks too.
pub(super) fn plugins_of(devs: &[Device]) -> Vec<u64> {
    let mut out = vec![];
    for d in devs {
        d.each_inside(&mut |d| {
            if d.kind == stand_in::ID {
                out.push(d.uid);
            }
        });
    }
    out
}

/// The device panels drawn, and what to draw them again with.
fn panels(app: &mut App) -> (crate::testui::Harness, impl FnMut(&mut egui::Ui)) {
    app.detail = DetailMode::Devices;
    app.show_detail = true;
    let mut h = crate::testui::Harness::new(1400.0, 700.0);
    let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
    h.frame(vec![], &mut view);
    h.frame(vec![], &mut view);
    (h, view)
}

/// The menu of the first chain of the rack that is the track's first device, its entry `entry`
/// clicked.
fn chain_menu(app: &mut App, entry: &str) {
    let rack = app.song.tracks[0].devices[0].uid;
    let (mut h, mut view) = panels(app);
    let row = h.rect_of(egui::Id::new(("rk_ch", rack, 0usize))).expect("the chain's row");
    h.click(row.center(), true, &mut view);
    assert!(h.click_label(entry, &mut view), "{entry} in {:?}", h.labels());
    drop(view);
    app.finish_edit();
}

/// The menu of the device panel at `k`, its entry `entry` clicked.
pub(super) fn device_menu(app: &mut App, entry: &str) {
    let (mut h, mut view) = panels(app);
    let title = h.find("Device Options").or_else(|| h.find("Stand-in")).unwrap_or_else(|| panic!("the panel: {:?}", h.labels()));
    h.click(title.center(), false, &mut view);
    assert!(h.click_label(entry, &mut view), "{entry} in {:?}", h.labels());
    drop(view);
    app.finish_edit();
}

/// Group and Ungroup in the device's menu, and Undo and Redo of them, keep the running plug-in with
/// its patch; so does its move to another track (#1213).
#[test]
fn grouping_keeps_the_running_patch() {
    let (mut app, t, uid) = with_plugin();
    let made = stand_in::made();
    device_menu(&mut app, "Group");
    assert_eq!(stand_in::made(), made, "no second one is loaded beside it");
    assert!(app.song.tracks[t].devices[0].is_rack() && plugins_of(&app.song.tracks[t].devices) == [uid]);
    mine(&app, uid, "Group");
    app.undo();
    assert_eq!(app.song.tracks[t].devices[0].uid, uid);
    mine(&app, uid, "Undo");
    app.redo();
    mine(&app, uid, "Redo");
    app.sel.set_device(Some(0));
    device_menu(&mut app, "Ungroup");
    assert_eq!(app.song.tracks[t].devices[0].uid, uid);
    mine(&app, uid, "Ungroup");
    let b = app.song.add_track(TrackKind::Audio, 1);
    let d = app.song.tracks[t].devices.remove(0);
    app.song.tracks[b].devices.push(d);
    app.changed();
    app.finish_edit();
    mine(&app, uid, "on another track");
}

/// A plug-in taken away - itself, its track, its return, a rack around it - comes back with Undo
/// as it sounded; one whose adding was undone comes back with Redo, whichever step brings it
/// (#1266).
#[test]
fn undo_brings_a_plug_in_back_with_its_patch() {
    let ways: [Way; 5] = [
        ("Delete on the picked device", |a| a.delete_selected()),
        ("Delete in its menu", |a| device_menu(a, "Delete")),
        ("Cut", |a| a.copy(true)),
        ("Delete Track", |a| a.delete_track(TrackRef::Track(0))),
        ("Delete on the picked track", |a| {
            a.sel.set_device(None);
            a.dev_focus = false;
            a.delete_tracks(&[0]);
        }),
    ];
    for (what, way) in ways {
        let (mut app, _, uid) = with_plugin();
        way(&mut app);
        app.finish_edit();
        assert_eq!(patch(&app, uid), None, "{what}: it is gone");
        app.undo();
        mine(&app, uid, what);
    }
    // its adding undone, several steps back at once, and brought back one step at a time
    let (mut app, t, uid) = with_plugin();
    for db in [-3.0, -6.0] {
        app.song.tracks[t].volume_db = db;
        app.changed();
        app.finish_edit();
    }
    app.history_go(true, 3);
    assert_eq!(patch(&app, uid), None, "undone to before it was added");
    app.redo();
    mine(&app, uid, "the step that added it");
}

/// Duplicate and Copy and Paste - of the device, its chain in a rack, its track, its track's group,
/// its return, and by a script - give a plug-in with the patch of the one copied, and so does a new
/// track from Save as Default Track (#1266).
#[test]
fn copies_of_a_plug_in_have_its_patch() {
    let copy = |app: &App, uid: u64, what: &str| {
        let all: Vec<u64> = app.song.all_tracks().flat_map(|t| plugins_of(&t.devices)).filter(|u| *u != uid).collect();
        assert_eq!(all.len(), 1, "{what}: one copy");
        mine(app, all[0], what);
    };
    let ways: [Way; 10] = [
        ("Duplicate Chain in the rack's menu", |a| {
            device_menu(a, "Group");
            chain_menu(a, "Duplicate Chain");
        }),
        ("Duplicate Chain with the plug-in in a rack in the chain", |a| {
            device_menu(a, "Group");
            let mut outer = a.song.device("rack").unwrap();
            let inner = a.song.tracks[0].devices.remove(0);
            outer.chains = vec![crate::model::Chain { devices: vec![inner], ..Default::default() }];
            a.song.tracks[0].devices.push(outer);
            a.changed();
            a.finish_edit();
            chain_menu(a, "Duplicate Chain");
        }),
        ("Duplicate on the track's group", |a| {
            a.sel.set_device(None);
            let g = a.song.group_tracks(&[0]).expect("a group");
            a.changed();
            a.finish_edit();
            a.duplicate_tracks(&[g]);
        }),
        ("Duplicate by a script", |a| {
            a.mcp.ctx = Some(egui::Context::default());
            a.script.doc.replace("app.select{track = 0}\napp.command('edit.duplicate')\n");
            a.script_start(false, crate::script::Author::Person).expect("it starts");
            for _ in 0..100_000 {
                a.script_slice();
                if a.script.run.is_none() {
                    break;
                }
            }
        }),
        ("Duplicate on the device", |a| a.duplicate_selected()),
        ("Copy in its menu, and Paste", |a| {
            device_menu(a, "Copy");
            a.paste();
        }),
        ("Copy and Paste of the device", |a| {
            a.copy(false);
            a.paste();
        }),
        ("Duplicate on the track", |a| {
            a.sel.set_device(None);
            a.duplicate_tracks(&[0]);
        }),
        ("Copy and Paste of the track", |a| {
            a.sel.set_device(None);
            a.copy_tracks(&[0], false);
            a.paste();
        }),
        ("Save as Default Track", |a| {
            let was = a.prefs.default_audio_track.take();
            let t = a.song.tracks[0].clone();
            a.save_default_track(&t);
            a.insert_track(TrackKind::Audio);
            a.prefs.default_audio_track = was;
        }),
    ];
    for (what, way) in ways {
        let (mut app, _, uid) = with_plugin();
        way(&mut app);
        app.finish_edit();
        copy(&app, uid, what);
        mine(&app, uid, "the one copied");
    }
    let (mut app, t, uid) = with_plugin();
    let d = app.song.tracks[t].devices.remove(0);
    app.song.add_return();
    let r = app.song.returns.len() - 1;
    app.song.returns[r].devices = vec![d];
    app.changed();
    app.finish_edit();
    app.duplicate_return(r);
    app.finish_edit();
    copy(&app, uid, "Duplicate on a return");
}

/// A sound made in a plug-in's own window - a control moved there, or a patch its controls don't
/// show, the plug-in in a rack or not - is unsaved work: closing AbleCraft asks (#1278).
#[test]
fn a_change_in_a_plug_ins_window_is_asked_about() {
    struct Window(Vec<(String, f32)>, bool);
    impl soundcraft_dsp::PluginEditor for Window {
        fn open(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn close(&mut self) {}
        fn is_open(&self) -> bool {
            true
        }
        fn idle(&mut self) -> Vec<(String, f32)> {
            std::mem::take(&mut self.0)
        }
        fn state_changed(&mut self) -> bool {
            std::mem::take(&mut self.1)
        }
    }
    for racked in [false, true] {
        let (mut app, t, uid) = with_plugin();
        if racked {
            device_menu(&mut app, "Group");
        }
        app.screenshot = None;
        app.prefs.ask_save_on_close = true;
        let p = &crate::fx::info("stereo_utility").unwrap().params[0];
        let pid = p.id;
        let v = |app: &App| app.song.tracks[t].device_deep(uid).unwrap().get(pid).unwrap();
        let new = if v(&app) == p.max { p.min } else { p.max };
        let same = v(&app);
        for (edits, dirty, asks) in [(vec![], false, false), (vec![(pid.to_string(), same)], false, false), (vec![(pid.to_string(), new)], false, true), (vec![], true, true)] {
            app.modified = false;
            app.pending = None;
            app.plug_editors = vec![(uid, Box::new(Window(edits, dirty)))];
            app.read_engine(1.0);
            assert_eq!(app.plug_editors.len(), 1, "its window stays open (in a rack: {racked})");
            app.request(Pending2::Quit);
            assert_eq!(app.pending.is_some(), asks, "in a rack: {racked}, dirty: {dirty}");
            app.allow_close = false;
        }
        assert_eq!(v(&app), new, "the Set has the control as it was left");
    }
}

/// Reset to Defaults brings back the patch the saved default holds, into the running plug-in, though
/// the controls it shows are where they were; Undo gives it the patch it had, Redo the default's
/// again; with nothing to put back it says so. In a rack or not, its number goes along (#1419).
#[test]
fn reset_brings_back_the_saved_patch() {
    let dir = crate::test_dir::TestDir::new("reset-1419");
    crate::library::TEST_DEFAULTS.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    let (mut app, t, uid) = with_plugin();
    device_menu(&mut app, "Save as Default Preset");
    device_menu(&mut app, "Reset to Defaults");
    assert!(app.status.contains("already"), "{}", app.status);
    assert!(app.undo.is_empty() || app.song.tracks[t].devices[0].patch_no == 0);
    let made = stand_in::made();
    let is = |app: &App, p: &str, what: &str| assert_eq!(patch(app, uid).as_deref(), Some(p), "{what}");
    pick(&app, uid, b"other");
    device_menu(&mut app, "Reset to Defaults");
    is(&app, "mine", "Reset");
    assert!(app.status.contains("your saved default"), "{}", app.status);
    app.undo();
    is(&app, "other", "Undo");
    app.redo();
    is(&app, "mine", "Redo");
    app.undo();
    pick(&app, uid, b"third");
    device_menu(&mut app, "Reset to Defaults");
    is(&app, "mine", "Reset again");
    app.undo();
    is(&app, "third", "the patch picked since");
    assert_eq!(stand_in::made(), made, "always the one running");
    // saved and opened again, it has the patch it runs with
    let mut saved = app.song.clone();
    app.take_hosted_states(&mut saved);
    assert_eq!(saved.tracks[t].devices[0].state.as_deref(), Some(&b"third"[..]));
    // an assistant's reset does the same
    app.mcp.ctx = Some(egui::Context::default());
    (app.prefs.mcp_level, app.prefs.mcp_confirm) = (3, false);
    let call = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "reset_device", "arguments": {"track": t, "device": 0}}});
    let said = app.mcp_handle(&call).unwrap().to_string();
    app.finish_edit();
    is(&app, "mine", &said);
    // (the Set holds that patch now: another picked in the plug-in's window since is put back too)
    pick(&app, uid, b"fourth");
    let said = app.mcp_handle(&call).unwrap().to_string();
    app.finish_edit();
    is(&app, "mine", &said);
    // and a script's: it compared the default with the patch the Set last knew, not the one running,
    // and changed nothing (#1493)
    pick(&app, uid, b"fifth");
    app.script.doc.replace(&format!("app.reset_device{{track = {t}, device = 0}}"));
    app.script_start(false, crate::script::Author::Person).expect("it starts");
    for _ in 0..100_000 {
        if app.script.run.is_none() {
            break;
        }
        app.script_slice();
    }
    app.finish_edit();
    let said = format!("{:?}", app.script.result);
    is(&app, "mine", &said);
    app.undo();
    is(&app, "fifth", "Undo of the script");
    crate::library::TEST_DEFAULTS.with(|d| *d.borrow_mut() = None);
}

/// Every place that gives copied devices ids of their own is one known here: either it has taken
/// the plug-ins' patches as they are now, or what it copies comes from elsewhere than the open Set.
/// A new command that copies devices uses `App::own_devices` or `App::own_track` (#1266: the
/// commands had the patch taken one by one, and one was missed).
#[test]
fn every_copy_of_devices_is_made_where_the_patch_is_taken() {
    let known = [
        // taken there
        "app.rs own_devices",
        "app.rs own_track",
        "app.rs duplicate_track",
        // taken when it was copied, saved as the default track, or saved as a preset or a kit
        "app.rs put_device_copy",
        "app.rs paste",
        "app.rs insert_track_as",
        "library.rs device_of_preset",
        "library.rs put_in",
        // a template's track
        "app.rs add_item",
    ];
    let Ok(dir) = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")) else { return };
    let mut seen = std::collections::BTreeSet::new();
    for f in dir.flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        // (the model has the functions themselves, and their tests)
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") || name == "model.rs" {
            continue;
        }
        let mut within = String::new();
        for l in crate::test_dir::repo_text(&format!("src/{name}")).unwrap().lines() {
            let code = l.trim_start();
            if let Some((before, after)) = code.split_once("fn ")
                && before.split(' ').all(|w| w.is_empty() || w.starts_with("pub") || w == "unsafe")
            {
                within = after.split(['(', '<']).next().unwrap().to_string();
            }
            if !code.starts_with("//") && [".renew_device_ids(", ".renew_copy_ids(", ".insert_track_block("].iter().any(|c| code.contains(c)) {
                seen.insert(format!("{name} {within}"));
            }
        }
    }
    assert_eq!(seen, known.iter().map(|k| k.to_string()).collect(), "copies made elsewhere: see this test's comment");
}

/// A plug-in whose latency follows its settings, in the program as it runs: its control moved, Reset
/// to Defaults with a saved default, Undo and Redo each bring the latency that goes with them, with
/// the next look of the window at the engine and no other (#1736).
#[test]
fn a_latency_follows_the_settings() {
    use crate::plugins::stand_in::ahead;
    ahead::register();
    let dir = crate::test_dir::TestDir::new("latency-1736");
    crate::library::TEST_DEFAULTS.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    let (mut app, t, _) = with_plugin();
    let mut d = app.song.device("stereo_utility").unwrap();
    (d.kind, d.params) = (ahead::ID.into(), vec![480.0]);
    let uid = d.uid;
    app.song.tracks[t].devices = vec![d];
    app.changed();
    app.finish_edit();
    // (the sound card's blocks, and the window's frame between them)
    let mut now = 1.0;
    let mut waits = |app: &mut App| {
        app.engine.lock().render(512);
        // (two requests within a fifth of a second wait for each other: as if it had passed)
        app.engine.lock().forget_restarts();
        now += 1.0;
        app.read_engine(now);
        app.engine.lock().render(512);
        app.engine.lock().render(512);
        app.engine.lock().pdc_total
    };
    assert_eq!(waits(&mut app), 480, "as it was added");
    device_menu(&mut app, "Save as Default Preset");
    app.song.tracks[t].devices[0].params[0] = 1_200.0;
    app.changed();
    app.finish_edit();
    assert_eq!(waits(&mut app), 1_200, "its control moved");
    device_menu(&mut app, "Reset to Defaults");
    assert_eq!(waits(&mut app), 480, "{}", app.status);
    app.undo();
    assert_eq!(waits(&mut app), 1_200, "Undo");
    app.redo();
    assert_eq!(waits(&mut app), 480, "Redo");
    app.undo();
    app.undo();
    assert_eq!(waits(&mut app), 480, "before the control moved");
    assert!(app.engine.lock().hosted_state(uid).is_some_and(|p| p == ahead::patch(480.0)));
    crate::library::TEST_DEFAULTS.with(|d| *d.borrow_mut() = None);
}

/// A plug-in that refuses to start again with its settings as they are: a notice names it and its track,
/// once, an export and Freeze say that its part is missing, and it plays again after the next change of
/// its control - by Undo, or moved - and when the Set opens with it so (#1900).
#[test]
fn a_plug_in_that_refuses_to_start_is_named_and_comes_back() {
    use crate::plugins::stand_in::ahead;
    ahead::register();
    let (mut app, t, _) = with_plugin();
    let mut d = app.song.device("stereo_utility").unwrap();
    (d.kind, d.params) = (ahead::ID.into(), vec![480.0]);
    d.plugin = Some(crate::model::PluginTag { name: "Limiter".into(), vendor: String::new(), format: String::new() });
    app.song.tracks[t].devices = vec![d];
    app.song.tracks[t].name = "Drums".into();
    app.song.tracks[t].arrangement = vec![crate::model::ArrClip::new(0.0, 4.0, crate::model::Clip::midi("beat", [0, 0, 0], 4.0))];
    app.changed();
    app.finish_edit();
    let mut now = 1.0;
    // the latency after the window's next look at the engine, and what it said
    let mut looks = |app: &mut App| {
        app.status.clear();
        app.engine.lock().render(512);
        app.engine.lock().forget_restarts();
        now += 1.0;
        app.read_engine(now);
        app.engine.lock().render(512);
        app.engine.lock().render(512);
        (app.engine.lock().pdc_total, app.status.clone())
    };
    assert_eq!(looks(&mut app), (480, String::new()));
    let moved = |app: &mut App, to: f32| {
        app.song.tracks[t].devices[0].params[0] = to;
        app.changed();
        app.finish_edit();
    };
    moved(&mut app, ahead::REFUSES);
    let (wait, said) = looks(&mut app);
    assert!(wait == 0 && said.starts_with("Limiter on Drums didn't start"), "{wait} {said}");
    // (a control alone may not do: a VST3 plug-in in two parts gets none while it is off - #1920)
    assert!(said.ends_with("If that doesn't bring it back, take it out and put it in again"), "{said}");
    assert_eq!(looks(&mut app), (0, String::new()), "said once");
    let dir = crate::test_dir::TestDir::new("refused-1900");
    let made = crate::engine::export_with(&app.song, &dir.join("mix.wav").to_string_lossy(), &Default::default()).unwrap();
    assert!(made.say("Exported").contains("Limiter on Drums didn't start"), "{made:?}");
    let e = crate::engine::render_track(&app.song, t, 44_100).unwrap_err();
    assert!(e.starts_with("Not rendered: Limiter on Drums didn't start"), "{e}");
    app.undo();
    assert_eq!(looks(&mut app).0, 480, "Undo");
    moved(&mut app, ahead::REFUSES);
    assert!(looks(&mut app).1.starts_with("Limiter on Drums didn't start"), "said again the next time");
    moved(&mut app, 960.0);
    assert_eq!(looks(&mut app).0, 960, "moved on");
    // a Set that comes with it refusing
    app.song.tracks[t].devices[0].params[0] = ahead::REFUSES;
    app.song.tracks[t].devices[0].state = Some(ahead::patch(ahead::REFUSES));
    let s = app.song.clone();
    app.replace_song(s, None);
    assert!(looks(&mut app).1.starts_with("Limiter on Drums didn't start"), "as it opens");
}

/// A Set opened while one with the same device ids is open - its own file again, a copy under another
/// name, the recovery copy, an assistant's open_set - plays with the patch in the file, not the one
/// the plug-in had, in a rack or not, with a patch saved or none, and saves that; the plug-in's window
/// closes with it. Undo of the assistant's brings the earlier patch back, Redo the file's (#1898).
#[test]
fn a_set_opened_again_has_the_patch_in_its_file() {
    struct Window(std::sync::Arc<std::sync::atomic::AtomicBool>);
    impl soundcraft_dsp::PluginEditor for Window {
        fn open(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn close(&mut self) {
            self.0.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        fn is_open(&self) -> bool {
            true
        }
        fn idle(&mut self) -> Vec<(String, f32)> {
            vec![]
        }
    }
    let dir = crate::test_dir::TestDir::new("again-1898");
    let file = dir.join("mine.ablecraft");
    let wait = |app: &mut App| {
        let ctx = egui::Context::default();
        let start = std::time::Instant::now();
        while app.opening.is_some() {
            app.poll_opening(&ctx);
            assert!(start.elapsed().as_secs() < 60, "it opens");
            std::thread::yield_now();
        }
    };
    type Open = fn(&mut App, &std::path::Path);
    let ways: [(&str, Open); 4] = [
        ("Open", |a, p| a.open_path(p)),
        ("Open, here and now", |a, p| a.open_path_now(p)),
        ("a copy under another name", |a, p| {
            let copy = p.with_file_name("copy.ablecraft");
            std::fs::copy(p, &copy).unwrap();
            a.open_path(&copy);
        }),
        ("another Set with the same ids (New, the demos, Recover)", |a, p| {
            let s = load_set(p).unwrap();
            a.replace_song(s, None);
        }),
    ];
    for racked in [false, true] {
        for (what, way) in ways {
            let what = format!("{what}, in a rack: {racked}");
            let (mut app, t, uid) = with_plugin();
            if racked {
                device_menu(&mut app, "Group");
                app.finish_edit();
            }
            assert!(app.save_to(file.clone()), "{}", app.status);
            pick(&app, uid, b"another sound");
            let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            app.plug_editors = vec![(uid, Box::new(Window(closed.clone())))];
            way(&mut app, &file);
            wait(&mut app);
            mine(&app, uid, &what);
            assert!(closed.load(std::sync::atomic::Ordering::Relaxed) && app.plug_editors.is_empty(), "{what}: the window of the one that went");
            assert!(app.save_to(file.clone()), "{}", app.status);
            let saved = load_set(&file).unwrap();
            assert_eq!(saved.tracks[t].device_deep(uid).unwrap().state.as_deref(), Some(&b"mine"[..]), "{what}: saved");
            // (an edit, and its Undo, leave it as it is)
            app.song.tracks[t].volume_db = -3.0;
            app.changed();
            app.finish_edit();
            app.undo();
            mine(&app, uid, &what);
        }
    }

    // one saved without a patch starts as a new one
    let (mut app, t, uid) = with_plugin();
    let mut s = app.song.clone();
    s.tracks[t].devices[0].state = None;
    let made = stand_in::made();
    app.replace_song(s, None);
    assert_eq!((stand_in::made() - made, patch(&app, uid)), (1, Some(format!("patch {}", made + 1))));

    // an assistant's: the Set before stays a step
    crate::mcp_live::TEST_MCP_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    for frozen in [false, true] {
        let (mut app, t, uid) = with_plugin();
        assert!(app.save_to(file.clone()), "{}", app.status);
        if frozen {
            // (the file has it on a frozen track: it runs once that is unfrozen)
            let mut s = load_set(&file).unwrap();
            let kept = s.tracks[t].clone();
            s.tracks[t].devices.clear();
            s.tracks[t].frozen = Some(Box::new(kept));
            std::fs::write(&file, serde_json::to_string(&s).unwrap()).unwrap();
        }
        pick(&app, uid, b"another sound");
        app.prefs.mcp_level = 3;
        let open = |app: &mut App| {
            let call = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "open_set", "arguments": {"path": "mine.ablecraft"}}});
            let r = app.mcp_handle(&call).unwrap().to_string();
            assert!(!r.contains("\"isError\":true"), "{r}");
            app.finish_edit();
            if app.song.tracks[t].frozen.is_some() {
                app.unfreeze_track(t);
                app.finish_edit();
            }
        };
        open(&mut app);
        mine(&app, uid, "an assistant's open_set");
        pick(&app, uid, b"a third");
        open(&mut app);
        mine(&app, uid, "and once more");
        // (two steps each when the track had to be unfrozen)
        let steps = if frozen { 2 } else { 1 };
        let is = |app: &App, p: &str, what: &str| assert_eq!(patch(app, uid).as_deref(), Some(p), "{what}, frozen: {frozen}");
        app.history_go(true, steps);
        is(&app, "a third", "Undo");
        app.history_go(true, steps);
        is(&app, "another sound", "Undo twice");
        app.history_go(false, steps);
        is(&app, "a third", "Redo");
        app.history_go(false, steps);
        is(&app, "mine", "Redo twice");
    }
    // the person's own Set with a patch that was reset before it was saved: a reset in the assistant's Set
    // is no other patch of the person's, which comes back with Undo and is saved
    crate::library::TEST_DEFAULTS.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    let (mut app, t, uid) = with_plugin();
    app.prefs.mcp_level = 3;
    let is = |app: &App, p: &str, what: &str| assert_eq!(patch(app, uid).as_deref(), Some(p), "{what}");
    let reset = |app: &mut App| {
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_device(Some(0));
        device_menu(app, "Reset to Defaults");
        app.finish_edit();
        is(app, "mine", "reset");
    };
    device_menu(&mut app, "Save as Default Preset");
    pick(&app, uid, b"other");
    reset(&mut app);
    assert!(app.save_to(file.clone()), "{}", app.status);
    app.open_path_now(&file);
    assert!(app.song.tracks[t].devices[0].patch_no > 0, "the file's patch has a number of its own");
    pick(&app, uid, b"the person's");
    let call = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "open_set", "arguments": {"path": "mine.ablecraft"}}});
    let r = app.mcp_handle(&call).unwrap().to_string();
    assert!(!r.contains("\"isError\":true"), "{r}");
    app.finish_edit();
    for other in [&b"a fourth"[..], b"a fifth"] {
        pick(&app, uid, other);
        reset(&mut app);
    }
    app.history_go(true, 2);
    is(&app, "a fourth", "Undo of the resets, in the assistant's Set");
    app.history_go(true, 1);
    is(&app, "the person's", "Undo of the assistant's Set");
    assert!(app.save_to(file.clone()), "{}", app.status);
    assert_eq!(load_set(&file).unwrap().tracks[t].devices[0].state.as_deref(), Some(&b"the person's"[..]), "saved");
    crate::library::TEST_DEFAULTS.with(|d| *d.borrow_mut() = None);
    crate::mcp_live::TEST_MCP_DIR.with(|d| *d.borrow_mut() = None);
}
