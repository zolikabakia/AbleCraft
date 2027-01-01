//! Tests of frozen tracks: what Unfreeze brings back - in Sets saved before, and on copies - what
//! Paste Time puts on them, and which renders the clean-up at exit leaves.

use super::picks_tests::{app, clip, run};
use super::song_edit_tests::{lane, pasted};
use super::*;
use crate::model::AutoTarget;

/// The track's lane of the first control of device `dev`.
fn of(dev: u64, pts: &[(f64, f32)]) -> crate::model::AutoLane {
    lane(AutoTarget::Device { dev, param: 0 }, pts)
}

/// A 5.1 Set in `dir`: a Gain and `panners` Surround Panners, each with a lane, on track 1, frozen.
/// The app, the Gain's id and the panners'.
fn frozen_with(dir: &std::path::Path, panners: usize) -> (App, u64, Vec<u64>) {
    let mut app = app();
    app.path = Some(dir.join("Set.ablecraft"));
    app.song.surround = true;
    let gain = app.song.device("gain").unwrap();
    let pans: Vec<Device> = (0..panners).map(|_| app.song.device("surround_panner").unwrap()).collect();
    let (gu, pu) = (gain.uid, pans.iter().map(|d| d.uid).collect::<Vec<_>>());
    app.song.tracks[1].auto = pu.iter().map(|&u| of(u, &[(0.0, 0.2)])).chain([of(gu, &[(0.0, 0.3)])]).collect();
    app.song.tracks[1].devices = [vec![gain], pans].concat();
    app.changed();
    app.finish_edit();
    app.sel.set_track(TrackRef::Track(1));
    run(&mut app, "edit.freeze_track");
    app.finish_edit();
    assert_eq!(app.song.tracks[1].devices.len(), panners, "{}", app.status);
    (app, gu, pu)
}

/// The device `uid` of track 1 deleted, as Delete does with it picked.
fn take_off(app: &mut App, uid: u64) {
    app.sel.set_track(TrackRef::Track(1));
    let k = app.song.tracks[1].devices.iter().position(|d| d.uid == uid).unwrap();
    app.sel.set_device(Some(k));
    (app.show_detail, app.detail, app.dev_focus) = (true, DetailMode::Devices, true);
    run(app, "edit.delete");
}

/// The Set of `app` saved as an AbleCraft that knew no `freeze_rules` saved it, and opened again.
fn reopened_old(mut app: App, dir: &std::path::Path) -> App {
    for t in &mut app.song.tracks {
        t.freeze_rules = 0;
    }
    let set = dir.join("Old.ablecraft");
    let text = app.set_json().unwrap().replace("\"freeze_rules\":0,", "");
    assert!(!text.contains("freeze_rules"));
    std::fs::write(&set, text).unwrap();
    let mut app = App::for_tests();
    app.open_path_now(&set);
    app.sel.set_track(TrackRef::Track(1));
    app
}

/// The first control's value in the lane of `dev`, and how many lanes aim at a device not there.
fn lanes(t: &Track, dev: u64) -> (Option<f32>, usize) {
    let strays = t.auto.iter().filter(|l| matches!(l.target, AutoTarget::Device { dev, .. } if t.device_deep(dev).is_none())).count();
    (t.auto_lane(AutoTarget::Device { dev, param: 0 }).map(|l| l.value_at(0.0)), strays)
}

/// A Set whose track an older AbleCraft froze, its Surround Panner taken away with the other
/// devices, unfreezes whole; one frozen with its panners left at work keeps what was done to them,
/// and one of two taken off stays off, its automation with it (#1471).
#[test]
fn an_older_sets_frozen_track_unfreezes_whole() {
    let dir = crate::test_dir::TestDir::new("frozen-1471");
    // (before the panner stayed at work)
    let (mut app, gu, pu) = frozen_with(&dir, 1);
    app.song.tracks[1].devices.clear();
    app.song.tracks[1].auto.clear();
    let mut app = reopened_old(app, &dir);
    run(&mut app, "edit.freeze_track");
    let t = &app.song.tracks[1];
    assert!(t.frozen.is_none(), "{}", app.status);
    assert_eq!(t.devices.iter().map(|d| d.uid).collect::<Vec<_>>(), [gu, pu[0]], "both come back");
    assert_eq!((lanes(t, gu), lanes(t, pu[0])), ((Some(0.3), 0), (Some(0.2), 0)), "with their automation");
    // (since, before this was noted in the Set: one moved, the other taken off)
    for old in [true, false] {
        let (mut app, gu, pu) = frozen_with(&dir, 2);
        app.song.tracks[1].devices[1].set("y", -80.0);
        app.song.tracks[1].auto_lane_mut(AutoTarget::Device { dev: pu[1], param: 0 }).unwrap().points[0].value = 0.9;
        take_off(&mut app, pu[0]);
        app.finish_edit();
        assert_eq!(app.song.tracks[1].devices.len(), 1, "taken off");
        let mut app = if old { reopened_old(app, &dir) } else { app };
        app.sel.set_track(TrackRef::Track(1));
        run(&mut app, "edit.freeze_track");
        let t = &app.song.tracks[1];
        assert_eq!(t.devices.iter().map(|d| d.uid).collect::<Vec<_>>(), [gu, pu[1]], "old {old}: the one taken off stays off");
        assert_eq!(t.devices[1].get("y"), Some(-80.0));
        assert_eq!((lanes(t, gu), lanes(t, pu[1])), ((Some(0.3), 0), (Some(0.9), 0)), "old {old}");
    }
    // (the only one taken off, frozen by today's)
    let (mut app, gu, pu) = frozen_with(&dir, 1);
    take_off(&mut app, pu[0]);
    app.finish_edit();
    run(&mut app, "edit.freeze_track");
    let t = &app.song.tracks[1];
    assert_eq!(t.devices.iter().map(|d| d.uid).collect::<Vec<_>>(), [gu]);
    assert_eq!(lanes(t, gu), (Some(0.3), 0), "no lane aims at the panner that is gone");
}

/// A frozen track duplicated, or copied and pasted inside its group, unfreezes with its Surround
/// Panner as it was placed on the copy; so does a copy an older AbleCraft made, whose panner had
/// one id on the track and another in what it kept (#1544).
#[test]
fn a_copied_frozen_tracks_panner_stays() {
    let dir = crate::test_dir::TestDir::new("frozen-1544");
    for way in ["duplicate", "group", "older"] {
        let (mut app, gu, pu) = frozen_with(&dir, 1);
        app.song.tracks[1].devices[0].set("y", 70.0);
        // (an envelope aimed at it in a clip Unfreeze brings back)
        app.song.tracks[1].frozen.as_mut().unwrap().arrangement[0].clip.envelopes = vec![of(pu[0], &[(0.0, 0.4)])];
        app.changed();
        app.finish_edit();
        if way == "group" {
            run(&mut app, "edit.group");
            app.finish_edit();
            assert!(app.song.tracks[1].is_group, "{}", app.status);
            run(&mut app, "edit.copy");
            run(&mut app, "edit.paste");
        } else {
            run(&mut app, "edit.duplicate");
        }
        app.finish_edit();
        let copies: Vec<usize> = (0..app.song.tracks.len()).filter(|&t| app.song.tracks[t].frozen.is_some()).collect();
        assert_eq!(copies.len(), 2, "{way}: {}", app.status);
        let c = *copies.iter().find(|&&t| app.song.tracks[t].devices[0].uid != pu[0]).expect("a copy with a panner of its own");
        if way == "older" {
            // (its two views of the panner under two ids)
            let new = app.song.uid();
            let fz = app.song.tracks[c].frozen.as_mut().unwrap();
            let was = fz.devices[1].uid;
            fz.devices[1].uid = new;
            crate::model::remap_track(fz, &[(was, new)]);
            for t in &mut app.song.tracks {
                t.freeze_rules = 0;
            }
        }
        let live = app.song.tracks[c].devices[0].uid;
        app.song.tracks[c].devices[0].set("y", -80.0);
        app.changed();
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(c));
        run(&mut app, "edit.freeze_track");
        let t = &app.song.tracks[c];
        assert!(t.frozen.is_none(), "{way}: {}", app.status);
        assert_eq!(t.devices.iter().map(|d| d.kind.as_str()).collect::<Vec<_>>(), ["gain", "surround_panner"], "{way}");
        assert_eq!((t.devices[1].uid, t.devices[1].get("y")), (live, Some(-80.0)), "{way}: where it was put on the copy");
        assert_eq!((lanes(t, live), lanes(t, t.devices[0].uid)), ((Some(0.2), 0), (Some(0.3), 0)), "{way}");
        assert!(t.devices[0].uid != gu);
        assert_eq!(t.arrangement[0].clip.envelopes[0].target, AutoTarget::Device { dev: live, param: 0 }, "{way}: its clip's envelope");
    }
}

/// Paste Time of a range copied frozen, after Unfreeze and a change of the devices: the clips of the
/// track itself, not the render, on a MIDI and on an audio track; flattened, still the render (#1545).
#[test]
fn paste_time_knows_an_unfrozen_track_whose_devices_changed() {
    let dir = crate::test_dir::TestDir::new("frozen-1545");
    for t in [0usize, 1] {
        for then in ["added", "one deleted", "into a rack", "flattened"] {
            let app = pasted(
                &|app| {
                    app.path = Some(dir.join("Set.ablecraft"));
                    let synth = app.song.device("subtractive_synth").unwrap();
                    let (gain, verb) = (app.song.device("gain").unwrap(), app.song.device("overdrive").unwrap());
                    let tr = &mut app.song.tracks[t];
                    tr.auto = vec![of(gain.uid, &[(1.0, 0.2), (3.0, 0.8)])];
                    tr.devices = if t == 0 { vec![synth, gain, verb] } else { vec![gain, verb] };
                    tr.arrangement = vec![ArrClip::new(0.0, 4.0, clip("mine", 4.0, t == 1))];
                    app.sel.set_track(TrackRef::Track(t));
                    app.changed();
                    app.finish_edit();
                    run(app, "edit.freeze_track");
                    assert!(app.song.tracks[t].frozen.is_some(), "{}", app.status);
                },
                &|app| {
                    if then == "flattened" {
                        app.flatten_track(t);
                        return;
                    }
                    run(app, "edit.freeze_track");
                    assert!(app.song.tracks[t].frozen.is_none());
                    let eq = app.song.device("eq_three").unwrap();
                    let tr = &mut app.song.tracks[t];
                    match then {
                        "added" => tr.devices.push(eq),
                        "one deleted" => tr.devices.truncate(tr.devices.len() - 1),
                        _ => {
                            let inside = tr.devices.split_off(t ^ 1);
                            let mut rack = app.song.device("rack").unwrap();
                            rack.chains = vec![crate::model::Chain { name: "One".into(), devices: inside, ..Default::default() }];
                            app.song.tracks[t].devices.push(rack);
                        }
                    }
                    app.changed();
                },
            );
            let tr = &app.song.tracks[t];
            let c = tr.arrangement.iter().find(|a| (a.start - 16.0).abs() < 1e-9).unwrap_or_else(|| panic!("{t} {then}: a clip at 16"));
            let render = then == "flattened";
            assert_eq!(c.clip.name == "mine", !render, "{t} {then}: {}", c.clip.name);
            assert_eq!(c.clip.is_audio(), render || t == 1, "{t} {then}");
            let moved = tr.auto.iter().any(|l| matches!(l.target, AutoTarget::Device { .. }) && l.points.iter().any(|p| (16.0..20.0).contains(&p.beat) && p.value > 0.7));
            assert_eq!(moved, !render, "{t} {then}: the Gain's automation");
        }
    }
}

/// Paste Time over a track frozen, or unfrozen, since the copy: a Surround Panner, at work all the
/// while, gets its own automation, what is drawn while frozen too (#1547).
#[test]
fn paste_time_brings_the_panners_automation() {
    let dir = crate::test_dir::TestDir::new("frozen-1547");
    let put = |app: &mut App, end: f32| {
        let pan = app.song.tracks[1].devices.iter().find(|d| d.kind == "surround_panner").unwrap().uid;
        let t = &mut app.song.tracks[1];
        t.auto.retain(|l| !matches!(l.target, AutoTarget::Device { dev, .. } if dev == pan));
        t.auto.push(of(pan, &[(0.0, 0.0), (4.0, end)]));
        app.changed();
        app.finish_edit();
    };
    for frozen_first in [false, true] {
        let mut app = pasted(
            &|app| {
                app.path = Some(dir.join("Set.ablecraft"));
                app.song.surround = true;
                let devices = vec![app.song.device("gain").unwrap(), app.song.device("surround_panner").unwrap()];
                app.song.tracks[1].devices = devices;
                put(app, 1.0);
                if frozen_first {
                    app.sel.set_track(TrackRef::Track(1));
                    run(app, "edit.freeze_track");
                    app.finish_edit();
                    // (drawn while frozen)
                    put(app, 0.5);
                }
            },
            &|app| {
                app.sel.set_track(TrackRef::Track(1));
                run(app, "edit.freeze_track");
                assert_eq!(app.song.tracks[1].frozen.is_some(), !frozen_first, "{}", app.status);
            },
        );
        let end = if frozen_first { 0.5 } else { 1.0 };
        let at = |app: &App| {
            let t = &app.song.tracks[1];
            let pan = t.devices.iter().find(|d| d.kind == "surround_panner").unwrap().uid;
            [17.0, 19.0].map(|b| t.auto_lane(AutoTarget::Device { dev: pan, param: 0 }).unwrap().value_at(b))
        };
        let near = |v: [f32; 2], what: &str| assert!((v[0] - end * 0.25).abs() < 0.02 && (v[1] - end * 0.75).abs() < 0.02, "frozen first {frozen_first}, {what}: {v:?}");
        near(at(&app), "pasted");
        if !frozen_first {
            app.sel.set_track(TrackRef::Track(1));
            run(&mut app, "edit.freeze_track");
            near(at(&app), "and unfrozen");
        }
    }
}

/// A MIDI track frozen by an older AbleCraft with Monitor In, opened: the audio track it is while
/// frozen no longer plays the sound card's input; Unfreeze brings In back. Set to In by hand
/// since, it stays (#1495).
#[test]
fn an_older_sets_frozen_midi_track_is_not_monitored() {
    let dir = crate::test_dir::TestDir::new("frozen-1495");
    let mut app = app();
    app.path = Some(dir.join("Set.ablecraft"));
    let synth = app.song.device("subtractive_synth").unwrap();
    app.song.tracks[0].devices.push(synth);
    app.song.tracks[0].monitor = 0;
    app.changed();
    app.finish_edit();
    app.sel.set_track(TrackRef::Track(0));
    run(&mut app, "edit.freeze_track");
    assert!(app.song.tracks[0].frozen.is_some(), "{}", app.status);
    app.song.tracks[0].monitor = 0;
    // (an audio track's In is for its input: left alone)
    app.sel.set_track(TrackRef::Track(1));
    run(&mut app, "edit.freeze_track");
    app.song.tracks[1].monitor = 0;
    let mut app = reopened_old(app, &dir);
    assert_eq!((app.song.tracks[0].monitor, app.song.tracks[1].monitor), (1, 0));
    // (In by hand, saved and opened again)
    app.song.tracks[0].monitor = 0;
    let again = dir.join("Again.ablecraft");
    app.write_set(&again).unwrap();
    app.open_path_now(&again);
    assert_eq!(app.song.tracks[0].monitor, 0, "as it was set");
    app.song.tracks[0].monitor = 1;
    app.sel.set_track(TrackRef::Track(0));
    run(&mut app, "edit.freeze_track");
    assert_eq!((app.song.tracks[0].kind, app.song.tracks[0].monitor), (TrackKind::Midi, 0), "{}", app.status);
}

/// A file that goes when the test is done with it, or fails: a render of a Set that was never saved goes
/// into the folder every run of the tests shares, and three stayed there each time (#1655).
struct Gone(String);

impl Drop for Gone {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Quitting leaves every render of this run while a Set file written in it can't be read (on a stick
/// pulled out): it may use them (#1554). With all of them there, only what none uses goes.
#[test]
fn a_set_that_cant_be_read_keeps_the_renders() {
    let dir = crate::test_dir::TestDir::new("frozen-1554");
    for pulled in [true, false] {
        let mut app = app();
        app.sel.set_track(TrackRef::Track(1));
        let stick = dir.join(format!("stick {pulled}"));
        std::fs::create_dir_all(&stick).unwrap();
        // (one Set on this computer, one on the stick; the track is frozen in the second)
        app.write_set(&dir.join("Here.ablecraft")).unwrap();
        run(&mut app, "edit.freeze_track");
        app.finish_edit();
        let render = Gone(app.song.tracks[1].arrangement[0].clip.audio.as_ref().unwrap().path.clone());
        app.write_set(&stick.join("Set.ablecraft")).unwrap();
        // (and a render nothing uses)
        run(&mut app, "edit.freeze_track");
        run(&mut app, "edit.freeze_track");
        let spare = Gone(app.song.tracks[1].arrangement[0].clip.audio.as_ref().unwrap().path.clone());
        assert_ne!(render.0, spare.0);
        app.new_set();
        if pulled {
            std::fs::rename(&stick, dir.join("away")).unwrap();
        }
        assert_eq!(app.sweep_renders(), usize::from(!pulled));
        let there = |p: &str| std::path::Path::new(p).is_file();
        assert_eq!((there(&render.0), there(&spare.0)), (true, pulled), "pulled out {pulled}");
    }
}
