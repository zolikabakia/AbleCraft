//! Tests of edits of the whole song: Consolidate and Slice, Paste Time after the Set changed since
//! Copy, the tracks' numbered names, and what a damaged Set file or a Set written elsewhere opens as.

use super::picks_tests::{app, clip, note, run};
use super::*;
use crate::dsp_common::test_util::louder;
use crate::model::{AutoLane, AutoPoint, AutoTarget, MAX_BEATS, SigChange, TakeLane};
use crate::testui::Harness;

pub(super) fn lane(target: AutoTarget, pts: &[(f64, f32)]) -> AutoLane {
    AutoLane { target, points: pts.iter().map(|p| AutoPoint { beat: p.0, value: p.1, curve: 0.0 }).collect(), unlinked: 0.0 }
}

/// Consolidate draws the envelope of a loop no binary fraction gives (triplets) as it was heard: at
/// some of the wraps it took the loop's end value and stayed there (#1455) - and that of an
/// envelope with such a length of its own.
#[test]
fn consolidate_draws_a_triplet_loops_envelope() {
    let third = 4.0 / 3.0;
    for unlinked in [false, true] {
        let mut app = app();
        app.view = View::Arrange;
        let mut c = clip("triplet", if unlinked { 4.0 } else { third }, false);
        c.looping = true;
        c.notes = vec![note(60, 0.0, 0.25)];
        let mut env = lane(AutoTarget::Pan, &[(0.0, 0.0), (third, 1.0)]);
        env.unlinked = if unlinked { third } else { 0.0 };
        c.envelopes = vec![env];
        app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 48.0, c)];
        app.changed();
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Arr(0, 0)));
        run(&mut app, "edit.consolidate");
        let c = &app.song.tracks[0].arrangement[0].clip;
        assert_eq!(c.length, 48.0, "{}", app.status);
        for k in 0..36 {
            for part in [0.02, 0.5, 0.98] {
                let v = c.envelopes[0].value_at((k as f64 + part) * third);
                assert!((v - part as f32).abs() < 0.01, "unlinked {unlinked}, pass {k}, {part} through it: {v}");
            }
        }
    }
}

/// A clip with more slices than the kit has pads still gets one where it loops from: cut away with the
/// rest, every pass of the loop was silent (#1548). What had no pad stays part of the slice before.
#[test]
fn more_slices_than_pads_keep_the_loops_start() {
    let dir = crate::test_dir::TestDir::new("slice-1548");
    for (start, looped) in [(0.0, 24.0), (28.0, 24.0), (0.0, 0.0)] {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        app.view = View::Session;
        let mut c = clip("loop", 32.0, true);
        (c.looping, c.loop_start, c.start_marker) = (true, looped, start);
        app.song.tracks[1].slots[0] = Some(c);
        app.changed();
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(1, 0)));
        app.slice_to_new_midi_track(crate::editops::SLICE_BY.iter().position(|s| s.1 == if looped > 0.0 && start > 0.0 { 0.125 } else { 0.25 }).unwrap_or_else(|| crate::editops::SLICE_BY.iter().position(|s| s.1 == 0.25).unwrap()));
        let t = app.song.tracks.iter().find(|t| t.devices.iter().any(|d| d.kind == "drum_kit")).unwrap_or_else(|| panic!("{}", app.status));
        let m = t.slots[0].as_ref().unwrap();
        let room = crate::fx::KIT_PADS - crate::fx::KIT_FIRST_SHOWN as usize;
        let from = start.min(looped);
        assert!(m.notes.len() <= room);
        for at in [start - from, looped - from] {
            assert!(m.notes.iter().any(|n| (n.start - at).abs() < 1e-6), "start {start}, loop {looped}: a slice at {at}: {:?}", m.notes.iter().map(|n| n.start).collect::<Vec<_>>());
        }
        let last = m.notes.last().unwrap();
        assert!((last.start + last.len - (32.0 - from)).abs() < 1e-6 && m.notes.windows(2).all(|n| (n[0].start + n[0].len - n[1].start).abs() < 1e-6), "all of the sound is there");
        if from == 0.0 {
            assert_eq!((m.notes.len(), app.status.contains(&format!("{} more slices", 128 - room))), (room, true), "{}", app.status);
        }
    }
}

/// Slice to New MIDI Track plays from where the clip starts and on every pass from where it loops:
/// a slice begins at each (#1456).
#[test]
fn slices_begin_where_the_clip_starts_and_loops() {
    let dir = crate::test_dir::TestDir::new("slice-1456");
    for (start, looped) in [(0.0, 2.0), (1.0, 6.0), (5.0, 0.0)] {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        app.view = View::Session;
        let mut c = clip("loop", 8.0, true);
        // (each beat its own level)
        let x: Vec<f32> = (0..8 * 24_000).map(|i| (i / 24_000 + 1) as f32 / 10.0).collect();
        c.audio.as_mut().unwrap().data = Some(Arc::new(AudioData::new(48_000.0, vec![x])));
        (c.looping, c.loop_start, c.start_marker) = (true, looped, start);
        app.song.tracks[1].slots[0] = Some(c);
        app.changed();
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(1, 0)));
        app.slice_to_new_midi_track(crate::editops::SLICE_BY.iter().position(|s| s.0 == "1 Bar").unwrap());
        let t = app.song.tracks.iter().find(|t| t.devices.iter().any(|d| d.kind == "drum_kit")).unwrap_or_else(|| panic!("{}", app.status));
        let m = t.slots[0].as_ref().unwrap();
        // (the region begins at the earlier of the two)
        let from = start.min(looped);
        for at in [start, looped] {
            let n = m.notes.iter().find(|n| (n.start - (at - from)).abs() < 1e-6).unwrap_or_else(|| panic!("start {start}, loop {looped}: a slice at {at}: {:?}", m.notes));
            let pad = t.devices[0].pads[n.pitch as usize].as_ref().and_then(|p| p.data.clone()).unwrap();
            assert!((pad.ch()[0][100] - (at as f32 + 1.0) / 10.0).abs() < 1e-3, "the sound from beat {at}");
        }
        assert!((m.loop_start - (looped - from)).abs() < 1e-6 && (m.start_marker - (start - from)).abs() < 1e-6);
        assert!(m.notes.windows(2).all(|n| (n[0].start + n[0].len - n[1].start).abs() < 1e-6), "one after the other: {:?}", m.notes);
    }
}

/// The Set `made` with beats 0-4 copied by Copy Time, changed by `then`, and Paste Time at beat 16.
pub(super) fn pasted(made: &dyn Fn(&mut App), then: &dyn Fn(&mut App)) -> App {
    let mut app = app();
    app.view = View::Arrange;
    made(&mut app);
    app.changed();
    app.finish_edit();
    app.arr_sel = Some((0.0, 4.0, 0, 1));
    app.time_edit("copy");
    app.arr_sel = None;
    then(&mut app);
    app.finish_edit();
    app.start_marker = 16.0;
    run(&mut app, "edit.paste_time");
    app.finish_edit();
    app
}

/// Paste Time of a range copied before its track was frozen and flattened: the audio track it is now
/// gets the mixer's automation, none of the MIDI clips, takes or lanes of the synth it had (#1457);
/// unfrozen instead, it gets them all.
#[test]
fn paste_time_on_a_track_flattened_since() {
    let dir = crate::test_dir::TestDir::new("flattened-1457");
    for flatten in [true, false] {
        let app = pasted(
            &|app| {
                app.path = Some(dir.join("Set.ablecraft"));
                let synth = app.song.device("subtractive_synth").unwrap();
                let t = &mut app.song.tracks[0];
                t.auto = vec![lane(AutoTarget::Device { dev: synth.uid, param: 0 }, &[(1.0, 0.2), (3.0, 0.8)]), lane(AutoTarget::Volume, &[(1.0, 0.3), (3.0, 0.6)])];
                t.devices.push(synth);
                t.arrangement = vec![ArrClip::new(0.0, 4.0, clip("notes", 4.0, false))];
                t.takes = vec![TakeLane { name: "Take 1".into(), clips: t.arrangement.clone(), ..Default::default() }];
            },
            &|app| {
                app.sel.set_track(TrackRef::Track(0));
                run(app, "edit.freeze_track");
                assert!(app.song.tracks[0].frozen.is_some(), "{}", app.status);
                if flatten {
                    app.flatten_track(0);
                } else {
                    run(app, "edit.freeze_track");
                }
                // (a lane of takes made since, for the pasted ones to land in)
                if flatten {
                    app.song.tracks[0].takes = vec![TakeLane { name: "Take 1".into(), ..Default::default() }];
                    app.changed();
                }
            },
        );
        let t = &app.song.tracks[0];
        assert_eq!(t.kind, if flatten { TrackKind::Audio } else { TrackKind::Midi });
        let late = |c: &&ArrClip| c.start >= 16.0;
        assert_eq!(t.arrangement.iter().filter(late).count(), if flatten { 0 } else { 1 }, "flattened {flatten}: the clips");
        assert_eq!(t.takes.iter().flat_map(|l| &l.clips).filter(late).count(), if flatten { 0 } else { 1 }, "flattened {flatten}: the takes");
        let has = |target: &dyn Fn(AutoTarget) -> bool| t.auto.iter().any(|l| target(l.target) && l.points.iter().any(|p| p.beat >= 17.0));
        assert_eq!(has(&|x| matches!(x, AutoTarget::Device { .. })), !flatten, "flattened {flatten}: the synth's lane");
        assert!(has(&|x| x == AutoTarget::Volume), "the fader's");
    }
}

/// A return deleted between Copy Time and Paste Time takes its sends' automation with it, and the
/// other returns' stays theirs - the lanes' and the clips' envelopes (#1458).
#[test]
fn paste_time_finds_the_return_again() {
    let app = pasted(
        &|app| {
            app.song.returns.clear();
            for t in &mut app.song.tracks {
                t.sends.clear();
            }
            app.song.add_return();
            app.song.add_return();
            app.song.fix();
            let both = |a: f32, b: f32| vec![lane(AutoTarget::Send(0), &[(1.0, a), (3.0, a)]), lane(AutoTarget::Send(1), &[(1.0, b), (3.0, b)])];
            app.song.tracks[1].auto = both(0.2, 0.7);
            app.song.tracks[1].arrangement[0].clip.envelopes = both(0.3, 0.6);
        },
        &|app| app.delete_track(TrackRef::Return(0)),
    );
    let t = &app.song.tracks[1];
    assert_eq!(app.song.returns.len(), 1);
    let sends = |v: &[AutoLane]| v.iter().filter(|l| matches!(l.target, AutoTarget::Send(_))).map(|l| (l.target, l.value_at(18.0))).collect::<Vec<_>>();
    assert_eq!(sends(&t.auto), [(AutoTarget::Send(0), 0.7)], "return B's lane alone");
    let c = t.arrangement.iter().find(|c| c.start == 16.0).expect("the pasted clip");
    assert_eq!(sends(&c.clip.envelopes), [(AutoTarget::Send(0), 0.6)], "and its envelope");
}

/// A device deleted between Copy Time and Paste Time gets no lane or envelope back: it would move
/// nothing, or whatever has its id later. One grouped into a rack since keeps them (#1459).
#[test]
fn paste_time_brings_no_lane_of_a_device_that_is_gone() {
    for grouped in [false, true] {
        let app = pasted(
            &|app| {
                let gain = app.song.device("gain").unwrap();
                let moved = lane(AutoTarget::Device { dev: gain.uid, param: 0 }, &[(1.0, 0.2), (3.0, 0.8)]);
                app.song.tracks[1].devices = vec![gain];
                app.song.tracks[1].auto = vec![moved.clone()];
                app.song.tracks[1].arrangement[0].clip.envelopes = vec![moved.clone()];
                app.song.tracks[1].takes = vec![TakeLane { name: "Take 1".into(), clips: app.song.tracks[1].arrangement.clone(), ..Default::default() }];
            },
            &|app| {
                app.sel.set_track(TrackRef::Track(1));
                app.sel.set_clip(None);
                if grouped {
                    let mut rack = app.song.device("rack").unwrap();
                    rack.chains = vec![crate::model::Chain { devices: std::mem::take(&mut app.song.tracks[1].devices), ..Default::default() }];
                    app.song.tracks[1].devices = vec![rack];
                    app.changed();
                } else {
                    (app.show_detail, app.detail) = (true, DetailMode::Devices);
                    app.sel.set_device(Some(0));
                    app.delete_selected();
                    assert!(app.song.tracks[1].devices.is_empty(), "{}", app.status);
                }
            },
        );
        let t = &app.song.tracks[1];
        let of_device = |v: &[AutoLane]| v.iter().filter(|l| matches!(l.target, AutoTarget::Device { .. })).count();
        let n = usize::from(grouped);
        assert_eq!(of_device(&t.auto), n, "grouped {grouped}: the lane");
        let late: Vec<&ArrClip> = t.arrangement.iter().chain(t.takes.iter().flat_map(|l| &l.clips)).filter(|c| c.start == 16.0).collect();
        assert_eq!(late.len(), 2, "the clip and its take");
        assert!(late.iter().all(|c| of_device(&c.clip.envelopes) == n), "grouped {grouped}: the envelopes");
    }
}

/// A Set file, changed by `damage`, opened.
fn damaged(dir: &std::path::Path, song: Song, damage: &dyn Fn(&mut serde_json::Value)) -> App {
    let mut v = serde_json::to_value(&song).unwrap();
    damage(&mut v);
    let p = dir.join("damaged.ablecraft");
    std::fs::write(&p, v.to_string()).unwrap();
    let mut app = App::for_tests();
    app.open_path_now(&p);
    app.finish_edit();
    assert_eq!(app.song.tracks.len(), song.tracks.len(), "{}", app.status);
    app
}

/// A damaged Set's locators, signature changes and automation far out of any song are brought back
/// into it: Next Locator put the playhead at beat 1e300 (#1460).
#[test]
fn a_damaged_sets_beats_stay_in_the_song() {
    let dir = crate::test_dir::TestDir::new("beats-1460");
    let mut s = app().song.clone();
    s.locators = vec![crate::model::Locator { beat: 4.0, name: "far".into() }];
    s.sig_changes = vec![SigChange { beat: 4.0, num: 3, den: 4 }, SigChange { beat: 7.0, num: 5, den: 4 }];
    s.tracks[0].auto = vec![lane(AutoTarget::Volume, &[(0.0, 0.5), (4.0, 0.6)])];
    let mut app = damaged(&dir, s, &|v| {
        v["locators"][0]["beat"] = 1e300.into();
        v["sig_changes"][0]["beat"] = 1e299.into();
        v["sig_changes"][1]["beat"] = 1e300.into();
        v["tracks"][0]["auto"][0]["points"][1]["beat"] = 1e300.into();
    });
    app.jump_locator(1);
    assert!(app.start_marker > 0.0 && app.start_marker <= MAX_BEATS, "{}", app.start_marker);
    assert!(app.song.sig_changes.iter().all(|c| c.beat <= MAX_BEATS), "{:?}", app.song.sig_changes.iter().map(|c| c.beat).collect::<Vec<_>>());
    assert!(app.song.bar_of(app.start_marker) <= MAX_BEATS);
    assert!(app.song.tracks[0].auto[0].points.iter().all(|p| p.beat <= MAX_BEATS));
}

/// A damaged Set's drum kit with a sample past the 128th pad: every chain the Chain Mixer shows can
/// be soloed (it ended the program - #1464).
#[test]
fn a_damaged_kits_chain_mixer_works() {
    let dir = crate::test_dir::TestDir::new("pads-1464");
    let mut s = app().song.clone();
    let mut kit = s.device("drum_kit").unwrap();
    kit.pads = vec![None; 200];
    kit.pads_by_note = true;
    for i in [40, 150] {
        kit.pads[i] = Some(AudioRef { path: "hit.wav".into(), data: None });
    }
    s.tracks[0].devices = vec![kit];
    s.tracks[0].chains_open = true;
    let mut app = damaged(&dir, s, &|_| {});
    app.view = View::Session;
    let uid = app.song.tracks[0].uid;
    let shown = app.session_cols(&[0]).len() - 1;
    let mut h = Harness::new(1400.0, 900.0);
    for k in 0..shown {
        h.click_id(egui::Id::new(("chainsolo", uid, k)), false, &mut |ui: &mut egui::Ui| app.session_view(ui));
    }
    assert_eq!(shown, 1, "the pad there is");
    assert!(app.song.tracks[0].devices[0].pad_mix[40].solo);
}

/// Tracks named by their place keep the number of the place they have, whatever puts tracks in, takes
/// them out or moves them, and no two get one name (#1461).
#[test]
fn numbered_names_follow_every_move() {
    let mut app = App::for_tests();
    app.song = Song::empty();
    for (i, k) in [TrackKind::Midi, TrackKind::Midi, TrackKind::Audio, TrackKind::Audio].into_iter().enumerate() {
        app.song.add_track(k, i);
    }
    app.song.fix();
    let names = |app: &App| app.song.tracks.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&app), ["1 MIDI", "2 MIDI", "3 Audio", "4 Audio"]);
    // group the first two (Ctrl+G), and put an audio track in after the second
    app.sel.set_track(TrackRef::Track(0));
    app.sel_more = vec![app.song.tracks[1].uid];
    run(&mut app, "edit.group");
    assert_eq!(names(&app), ["1 Group", "2 MIDI", "3 MIDI", "4 Audio", "5 Audio"]);
    app.sel.set_track(TrackRef::Track(2));
    app.sel_more.clear();
    run(&mut app, "create.audio_track");
    assert_eq!(names(&app), ["1 Group", "2 MIDI", "3 MIDI", "4 Audio", "5 Audio", "6 Audio"]);
    let steps: [super::picks_tests::Act; 9] = [
        ("Duplicate Track", &|a| a.duplicate_track(1)),
        ("a track dragged", &|a| a.move_track(6, 0)),
        ("a track out of the group", &|a| {
            let i = a.song.tracks.iter().position(|t| t.group.is_some()).unwrap();
            a.set_track_group(i, None);
        }),
        ("Ungroup", &|a| {
            a.sel.set_track(TrackRef::Track(a.song.tracks.iter().position(|t| t.is_group).unwrap()));
            run(a, "edit.ungroup");
        }),
        ("Delete Track", &|a| a.delete_track(TrackRef::Track(0))),
        ("another group", &|a| {
            a.sel.set_track(TrackRef::Track(1));
            a.sel_more = vec![a.song.tracks[2].uid];
            run(a, "edit.group");
        }),
        ("the group duplicated", &|a| a.duplicate_track(a.song.tracks.iter().position(|t| t.is_group).unwrap())),
        ("the group deleted", &|a| a.delete_track(TrackRef::Track(a.song.tracks.iter().position(|t| t.is_group).unwrap()))),
        ("Copy and Paste of a track", &|a| {
            a.sel.set_track(TrackRef::Track(0));
            a.copy_tracks(&[0], false);
            a.paste();
        }),
    ];
    for (what, step) in steps {
        let was: Vec<u64> = app.song.tracks.iter().map(|t| t.uid).collect();
        step(&mut app);
        app.finish_edit();
        assert_ne!(app.song.tracks.iter().map(|t| t.uid).collect::<Vec<_>>(), was, "{what}: {}", app.status);
        // (a copy is named for its original: "2 MIDI Copy")
        for (i, t) in app.song.tracks.iter().enumerate().filter(|(_, t)| was.contains(&t.uid) && !t.name.ends_with(" Copy")) {
            assert!(t.name.starts_with(&format!("{} ", i + 1)), "{what}: {:?}", names(&app));
        }
        // (a pasted track keeps the name it was copied with)
        let mut n: Vec<&str> = app.song.tracks.iter().filter(|t| was.contains(&t.uid)).map(|t| t.name.as_str()).collect();
        n.sort();
        let all = n.len();
        n.dedup();
        assert_eq!(n.len(), all, "{what}: {:?}", names(&app));
    }
}

/// How many samples the Set at `set` uses and those not there, opened as File > Open opens it.
fn samples_of(set: &std::path::Path) -> (usize, Vec<String>) {
    let mut app = App::for_tests();
    app.open_path_now(set);
    let refs = app.song.audio_refs();
    (refs.len(), refs.iter().filter(|a| a.1.data.is_none()).map(|a| a.1.path.clone()).collect())
}

/// The demo Sets that come with AbleCraft play every sample, the Feature Showcase's kit too, from
/// whatever folder theirs is put in (#1500).
#[test]
fn the_demo_sets_bring_their_samples() {
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("demo");
    let dir = crate::test_dir::TestDir::new("demo-1500");
    let to = dir.join("somewhere else");
    let mut sets = vec![];
    let mut left = vec![(from, to)];
    while let Some((from, to)) = left.pop() {
        std::fs::create_dir_all(&to).unwrap();
        for e in std::fs::read_dir(&from).unwrap().flatten() {
            let (p, there) = (e.path(), to.join(e.file_name()));
            if p.is_dir() {
                left.push((p, there));
            } else {
                std::fs::copy(&p, &there).unwrap();
                if there.extension().is_some_and(|e| e == "ablecraft") {
                    sets.push(there);
                }
            }
        }
    }
    assert!(sets.len() >= 2, "{sets:?}");
    for s in sets {
        let (used, gone) = samples_of(&s);
        assert!(gone.is_empty(), "{}: {gone:?}", s.display());
        assert!(used >= 9 || !s.to_string_lossy().contains("Showcase"), "its loop and its kit's hits: {used}");
    }
}

/// No file of the project names a folder of somebody's own (#1500): the Feature Showcase held the
/// paths, and with them the user name, of the computer it was made on.
#[test]
fn no_file_names_a_persons_folder() {
    // (names that stand for anybody, in tests and comments)
    let anybody = ["me", "u", "someone", "you", "user", "name", "runner"];
    let homes = [["Us", "ers"].concat(), ["ho", "me"].concat()];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    // (the project's own: not the libraries, what was built, nor the files kept out of git)
    let git = std::process::Command::new("git").args(["-c", "safe.directory=*", "ls-files", "-z", "--", ".", ":!vendor"]).current_dir(root).output();
    let files: Vec<PathBuf> = match git {
        Ok(o) if o.status.success() && !o.stdout.is_empty() => String::from_utf8_lossy(&o.stdout).split('\0').filter(|f| !f.is_empty()).map(|f| root.join(f)).collect(),
        // (a copy without git: the folders that go with the source)
        _ => {
            let mut left: Vec<PathBuf> = ["src", "demo", "docs", "tools", "assets", "tests"].iter().map(|d| root.join(d)).collect();
            let mut files = vec![];
            while let Some(d) = left.pop() {
                for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                    if e.path().is_dir() { left.push(e.path()) } else { files.push(e.path()) }
                }
            }
            files
        }
    };
    assert!(files.iter().any(|f| f.ends_with("demo/AbleCraft Feature Showcase.ablecraft")), "{} files", files.len());
    let mut found = vec![];
    for f in files {
        let Ok(bytes) = std::fs::read(&f) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        for h in &homes {
            for (at, _) in text.match_indices(h.as_str()) {
                // (a separator before it and after it, written once or - in JSON - twice)
                let sep = |c: char| c == '/' || c == '\\';
                let rest = text[at + h.len()..].trim_start_matches(sep);
                if !text[..at].ends_with(sep) || rest.len() == text[at + h.len()..].len() {
                    continue;
                }
                // (Linux's homes are at the root: `$W/home/…` is a folder inside another one)
                if *h == homes[1] && text[..at].trim_end_matches(sep).ends_with(|c: char| c.is_alphanumeric() || c == '}') {
                    continue;
                }
                let who: String = rest.chars().take_while(|c| c.is_alphanumeric() || " ._-".contains(*c)).collect();
                if rest[who.len()..].starts_with(sep) && !anybody.contains(&who.to_lowercase().as_str()) {
                    found.push(format!("{}: {h}/{who}", f.display()));
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// The Set `--make-demo` writes in a folder named from where it was started opens with its loop and
/// its kit's hits (#1500) from anywhere, its folder moved too. (This test program run again in a
/// folder of its own.)
#[test]
fn the_written_showcase_finds_its_loop() {
    const INSIDE: &str = "ABLECRAFT_TEST_MAKE_DEMO";
    // (not "demo": AbleCraft's own folder, where the tests run, has one with that loop)
    if std::env::var_os(INSIDE).is_some() {
        crate::demo::write_showcase(std::path::Path::new("made-1463")).unwrap();
        return;
    }
    let dir = crate::test_dir::TestDir::new("showcase-1463");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "app::song_edit_tests::the_written_showcase_finds_its_loop"])
        .env(INSIDE, "1")
        .current_dir(&*dir)
        .output()
        .expect("the tests run again");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    std::fs::rename(dir.join("made-1463"), dir.join("moved")).unwrap();
    let set = std::fs::read_dir(dir.join("moved")).unwrap().flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e == "ablecraft")).expect("the Set");
    let (used, gone) = samples_of(&set);
    assert!(used >= 9 && gone.is_empty(), "{used} used, not there: {gone:?}");
    // (none of them named by where it is on this computer - its own library has the kit's too - #1576)
    fn whole_paths(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::String(s) if std::path::Path::new(s).is_absolute() => out.push(s.clone()),
            serde_json::Value::Array(a) => a.iter().for_each(|v| whole_paths(v, out)),
            serde_json::Value::Object(o) => o.values().for_each(|v| whole_paths(v, out)),
            _ => {}
        }
    }
    let mut whole = vec![];
    whole_paths(&serde_json::from_str(&std::fs::read_to_string(&set).unwrap()).unwrap(), &mut whole);
    assert!(whole.is_empty(), "{whole:?}");
}

/// The peak of each side of `app`'s Arrangement from beat `a` to `b`.
fn sides(app: &App, a: f64, b: f64) -> [f32; 2] {
    let mut rt = crate::engine::Rt::new_offline(&app.song, 48_000.0);
    rt.back_to_arrangement();
    rt.sync(&app.song);
    rt.beat = 0.0;
    rt.playing = true;
    let mut most = [0.0f32; 2];
    while rt.beat < b {
        rt.render(64);
        if rt.beat > a {
            for (c, m) in most.iter_mut().enumerate() {
                *m = rt.out.iter().skip(c).step_by(2).fold(*m, louder);
            }
        }
    }
    most
}

/// A clip's Pan envelope stands in the place of the track's pan, and goes on doing so after
/// Consolidate, Freeze and both bounces: baked into the audio, a hard left clip on a track panned
/// hard right went silent (#1608).
#[test]
fn a_pan_envelope_is_not_heard_twice() {
    let dir = crate::test_dir::TestDir::new("pan-1608");
    for left in [0.0, 0.25] {
        pan_kept(&dir, left);
    }
}

/// `a_pan_envelope_is_not_heard_twice`, with the envelope at `at` (0: hard left, 0.5: the middle).
fn pan_kept(dir: &crate::test_dir::TestDir, at: f32) {
    let pan = |v: f32| lane(AutoTarget::Pan, &[(0.0, v), (4.0, v)]);
    let made = |slot: bool| {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        let mut c = clip("tone", 4.0, true);
        c.audio.as_mut().unwrap().data = Some(Arc::new(AudioData::new(48_000.0, vec![(0..96_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()])));
        c.looping = false;
        c.envelopes = vec![pan(at)];
        let t = &mut app.song.tracks[1];
        t.pan = 1.0;
        t.arrangement.clear();
        match slot {
            true => t.slots[0] = Some(c),
            false => t.arrangement.push(ArrClip::new(0.0, 4.0, c)),
        }
        app.view = if slot { View::Session } else { View::Arrange };
        app.changed();
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(1));
        app.sel.set_clip(Some(if slot { ClipSel::Slot(1, 0) } else { ClipSel::Arr(1, 0) }));
        app
    };
    let was = sides(&made(false), 0.5, 3.5);
    assert!(was[0] > 0.1 && was[1] < 0.9 * was[0] && (at > 0.0 || was[1] < 1e-3), "{was:?}");
    let same = |app: &App, what: &str| {
        let got = sides(app, 0.5, 3.5);
        assert!((got[0] - was[0]).abs() < 0.02 * was[0] && (got[1] - was[1]).abs() < 0.02 * was[0], "{what} at {at}: {got:?}, not {was:?} ({})", app.status);
    };
    let mut a = made(false);
    run(&mut a, "edit.consolidate");
    assert!(a.song.tracks[1].arrangement[0].clip.name == "tone" && a.status.contains("Consolidated"), "{}", a.status);
    same(&a, "Consolidate");
    for keep in [true, false] {
        let mut a = made(false);
        a.freeze_track(1, keep);
        same(&a, if keep { "Freeze" } else { "Bounce Track in Place" });
    }
    let mut a = made(false);
    a.bounce_to_new_track();
    a.song.tracks[1].mute = true;
    same(&a, "Bounce to New Track");
    // (a session clip bounced, and pasted as bounced audio on a track panned the other way)
    let mut a = made(true);
    a.bounce_to_new_track();
    let c = a.song.tracks[2].slots[0].take().unwrap_or_else(|| panic!("{}", a.status));
    a.song.tracks[1].slots[0] = None;
    a.song.tracks[2].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
    same(&a, "a session clip bounced");
    // (Split Stereo Pan goes its own way, whatever the envelope says: the bounce has none)
    let mut a = made(false);
    a.song.tracks[1].split_pan = true;
    a.bounce_to_new_track();
    assert!(a.song.tracks[2].arrangement[0].clip.envelopes.is_empty());
}

/// Frozen or bounced in place, a track's Pan, its Send and their automation still work where no clip had an
/// envelope for them, and the clip that had one keeps it, at the same place and with no seam heard (#1814).
#[test]
fn a_frozen_tracks_pan_still_works() {
    let dir = crate::test_dir::TestDir::new("pan-1814");
    for keep in [true, false] {
        for (from, drawn) in [(4.0, false), (4.0, true), (0.0, false), (8.0, false)] {
            let mut app = app();
            app.path = Some(dir.join("Set.ablecraft"));
            // (three clips of a tone, the one at `from` hard left)
            let tone = |envelopes| {
                let mut c = clip("tone", 4.0, true);
                c.audio.as_mut().unwrap().data = Some(Arc::new(AudioData::new(48_000.0, vec![(0..96_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()])));
                c.looping = false;
                c.envelopes = envelopes;
                c
            };
            let t = &mut app.song.tracks[1];
            t.arrangement = [0.0, 4.0, 8.0].map(|b| ArrClip::new(b, 4.0, tone(if b == from { vec![lane(AutoTarget::Pan, &[(0.0, 0.0), (4.0, 0.0)]), lane(AutoTarget::Send(0), &[(0.0, 0.2), (4.0, 0.8)])] } else { vec![] }))).to_vec();
            // (the returns are heard dry)
            app.song.returns.iter_mut().for_each(|r| r.devices.clear());
            app.view = View::Arrange;
            app.changed();
            app.finish_edit();
            let before = [sides(&app, 0.5, 3.5), sides(&app, 4.5, 7.5), sides(&app, 8.5, 11.5)];
            app.freeze_track(1, keep);
            let what = format!("frozen {keep}, the envelope at {from}, drawn {drawn}: {}", app.status);
            let t = &app.song.tracks[1];
            assert_eq!(t.frozen.is_some(), keep, "{what}");
            let has: Vec<(f64, usize)> = t.arrangement.iter().map(|a| (a.start, a.clip.envelopes.len())).collect();
            assert!(has.iter().all(|(b, n)| (*b == from) == (*n == 2) && (*b == from || *n == 0)), "{what}: {has:?}");
            let same = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 0.03;
            for (k, was) in before.iter().enumerate() {
                let now = sides(&app, k as f64 * 4.0 + 0.5, k as f64 * 4.0 + 3.5);
                assert!(same(now, *was), "{what}: part {k}: {now:?}, not {was:?}");
            }
            // now the knob, or its automation, goes hard right
            let t = &mut app.song.tracks[1];
            if drawn {
                t.set_auto_lane(lane(AutoTarget::Pan, &[(0.0, 1.0), (16.0, 1.0)]));
            } else {
                t.pan = 1.0;
            }
            app.changed();
            app.finish_edit();
            for b in [0.0, 4.0, 8.0] {
                let [l, r] = sides(&app, b + 0.5, b + 3.5);
                assert!(if b == from { l > 0.1 && r < 1e-3 } else { r > 0.1 && l < 1e-3 }, "{what}: at {b}: {l} {r}");
            }
        }
    }
    // (no clip with an envelope: one clip, as before; and where there is one the sound runs on through the
    // cuts as through one clip)
    // (under a steady tempo, and where it moves - #1880)
    let render = |envelope: bool, ramp: bool| {
        let mut app = app();
        if ramp {
            let n = crate::model::tempo_to_norm;
            app.song.master.auto = vec![lane(AutoTarget::Tempo, &[(0.0, n(80.0)), (6.0, n(170.0)), (9.0, n(100.0))])];
        }
        app.path = Some(dir.join("Set.ablecraft"));
        let mut c = clip("tone", 12.0, true);
        c.audio.as_mut().unwrap().data = Some(Arc::new(AudioData::new(48_000.0, vec![(0..288_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()])));
        c.looping = false;
        let (a, rest) = ArrClip::new(0.0, 12.0, c).split(3.3);
        let (mut b, c) = rest.split(7.7);
        if envelope {
            b.clip.envelopes = vec![lane(AutoTarget::Pan, &[(0.0, 0.5), (12.0, 0.5)])];
        }
        app.song.tracks[1].arrangement = vec![a, b, c];
        app.view = View::Arrange;
        app.changed();
        app.finish_edit();
        app.freeze_track(1, true);
        assert_eq!(app.song.tracks[1].arrangement.len(), if envelope { 3 } else { 1 }, "{}", app.status);
        let mut rt = crate::engine::Rt::new_offline(&app.song, 48_000.0);
        rt.back_to_arrangement();
        rt.sync(&app.song);
        rt.playing = true;
        let mut out = vec![];
        for _ in 0..4_400 {
            rt.render(64);
            out.extend_from_slice(&rt.out[..128]);
        }
        out
    };
    for ramp in [false, true] {
        let (one, cut) = (render(false, ramp), render(true, ramp));
        let off = one.iter().zip(&cut).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(off < 2e-3, "the tempo moving {ramp}: {off}");
    }
}

/// Slices of a Repitch clip are tuned as the clip is heard: by the tempo it plays at - a marker's
/// stretch of it on its own pads -, not its Transpose, which Repitch has no use for (#1609).
#[test]
fn slices_of_a_repitch_clip_are_at_the_pitch_heard() {
    let dir = crate::test_dir::TestDir::new("slice-1609");
    let quarters = crate::editops::SLICE_BY.iter().position(|s| s.1 == 1.0).unwrap();
    let down = 12.0 * (0.75f32).log2();
    for (mode, tempo, markers, want) in [
        (3, 90.0, vec![], [down; 4]),
        (3, 120.0, vec![[2.0, 1.0], [4.0, 1.75]], [0.0, 0.0, down, down]),
        (0, 90.0, vec![], [12.0; 4]),
    ] {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        app.view = View::Session;
        app.song.tempo = tempo;
        let mut c = clip("loop", 4.0, true);
        c.audio.as_mut().unwrap().data = Some(Arc::new(AudioData::new(48_000.0, vec![(0..96_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()])));
        (c.warp, c.warp_bpm, c.warp_mode, c.transpose, c.warp_markers) = (true, 120.0, mode, 12.0, markers);
        app.song.tracks[1].slots[0] = Some(c);
        app.changed();
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(1, 0)));
        app.slice_to_new_midi_track(quarters);
        let t = app.song.tracks.iter().find(|t| t.devices.iter().any(|d| d.kind == "drum_kit")).unwrap_or_else(|| panic!("{}", app.status));
        let got: Vec<f32> = (0..4).map(|k| crate::fx::kit_pad_mix(&t.devices[0], crate::fx::KIT_FIRST_SHOWN as usize + k).tune).collect();
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.01), "mode {mode} at {tempo}: {got:?}, not {want:?}");
    }
}

/// A loop shorter than a quarter beat is sliced and converted as long as it is, and a piece that short
/// takes in no sound past its end (#1610).
#[test]
fn a_very_short_loop_stays_as_long_as_it_is() {
    let dir = crate::test_dir::TestDir::new("short-1610");
    let quarters = crate::editops::SLICE_BY.iter().position(|s| s.1 == 1.0).unwrap();
    for (slice, looping) in [(true, true), (true, false), (false, true)] {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        app.view = View::Arrange;
        let mut c = clip("stutter", 1.125, true);
        // (a hit where the loop begins; loud past its end)
        let x: Vec<f32> = (0..96_000).map(|i| if i >= 27_000 { 0.9 } else if i >= 24_000 { 0.4 * (1.0 - (i - 24_000) as f32 / 3_000.0) * (i as f32 * 0.06).sin() } else { 0.0 }).collect();
        c.audio.as_mut().unwrap().data = Some(Arc::new(AudioData::new(48_000.0, vec![x])));
        (c.warp, c.warp_bpm, c.looping, c.loop_start, c.start_marker) = (true, 120.0, looping, 1.0, 1.0);
        app.song.tempo = 120.0;
        app.song.tracks[1].arrangement = vec![ArrClip::new(0.0, if looping { 2.0 } else { 0.125 }, c)];
        app.changed();
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Arr(1, 0)));
        match slice {
            true => app.slice_to_new_midi_track(quarters),
            false => app.convert_to_midi("drums"),
        }
        let t = app.song.tracks.get(2).unwrap_or_else(|| panic!("{}", app.status));
        let a = t.arrangement.first().unwrap_or_else(|| panic!("{}", app.status));
        assert_eq!((a.clip.length - a.clip.loop_start, a.clip.looping, a.len), (0.125, looping, if looping { 2.0 } else { 0.125 }), "slice {slice}");
        if slice {
            let pad = t.devices[0].pads.iter().flatten().next().unwrap().data.clone().unwrap();
            assert_eq!((pad.ch()[0].len(), pad.ch()[0].iter().all(|v| v.abs() < 0.5)), (3_000, true), "none of what comes after");
        }
    }
}

/// An audio clip's own time signature stays with what is made of it: consolidated, sliced and
/// converted (#1710).
#[test]
fn an_audio_clips_signature_is_kept() {
    let dir = crate::test_dir::TestDir::new("sig-1710");
    for what in ["consolidate", "slice", "drums"] {
        let mut app = app();
        app.path = Some(dir.join("Set.ablecraft"));
        app.view = View::Arrange;
        let mut c = clip("waltz", 6.0, true);
        let x: Vec<f32> = (0..144_000).map(|i| (1.0 - (i % 24_000) as f32 / 4_000.0).max(0.0) * (i as f32 * 0.01).sin()).collect();
        c.audio.as_mut().unwrap().data = Some(Arc::new(AudioData::new(48_000.0, vec![x])));
        c.sig = Some((3, 4));
        app.song.tracks[1].arrangement = vec![ArrClip::new(0.0, 6.0, c)];
        app.changed();
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Arr(1, 0)));
        let at = match what {
            "consolidate" => {
                run(&mut app, "edit.consolidate");
                1
            }
            "slice" => {
                app.slice_to_new_midi_track(crate::editops::SLICE_BY.iter().position(|s| s.1 == 1.0).unwrap());
                2
            }
            _ => {
                app.convert_to_midi(what);
                2
            }
        };
        let c = app.song.tracks.get(at).and_then(|t| t.arrangement.first()).unwrap_or_else(|| panic!("{what}: {}", app.status));
        assert_eq!(c.clip.sig, Some((3, 4)), "{what}: {}", app.status);
        assert!(c.clip.name != "waltz" || what != "drums");
    }
}

/// A new take lane's name is one no lane on the track has, also after another was deleted (#1711).
#[test]
fn a_new_take_lane_has_a_name_of_its_own() {
    let mut app = app();
    let t = &mut app.song.tracks[0];
    for _ in 0..3 {
        t.new_take_lane();
    }
    t.takes[1].name = "Best".into();
    t.takes.remove(0);
    let k = t.new_take_lane();
    assert_eq!(t.takes.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Best", "Take 3", "Take 4"]);
    assert_eq!(k, 2);
}

/// A piece cut from a clip and pasted into a slot goes on with its unlinked envelope from where it was,
/// its bends and jumps as they were: it began the envelope anew (#1803).
#[test]
fn a_piece_in_a_slot_keeps_its_unlinked_envelopes_place() {
    let mut app = app();
    app.view = View::Arrange;
    let mut c = clip("c", 16.0, false);
    let mut env = lane(AutoTarget::Pan, &[(0.0, 0.1), (3.0, 0.9), (3.0, 0.2), (8.0, 1.0)]);
    (env.unlinked, env.points[0].curve, env.points[2].curve) = (8.0, 0.6, -0.5);
    c.envelopes = vec![env.clone()];
    app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 16.0, c)];
    app.changed();
    app.finish_edit();
    for at in [6.0, 9.5] {
        app.view = View::Arrange;
        app.sel.set_clip(Some(ClipSel::Arr(0, app.song.tracks[0].arrangement.len() - 1)));
        app.set_position(at);
        app.split_at_marker();
        app.sel.set_clip(Some(ClipSel::Arr(0, app.song.tracks[0].arrangement.len() - 1)));
        assert_eq!(app.song.tracks[0].arrangement.last().unwrap().start, at, "{}", app.status);
        run(&mut app, "edit.copy");
        app.view = View::Session;
        app.sel.set_track(TrackRef::Track(0));
        app.sel.set_clip(Some(ClipSel::Slot(0, 1)));
        run(&mut app, "edit.paste");
        let got = &app.song.tracks[0].slots[1].as_ref().expect("pasted").envelopes[0];
        for k in 0..200 {
            let t = k as f64 * 0.0997 + 0.01;
            let (a, b) = (got.value_in_clip(0.0, t), env.value_in_clip(0.0, at + t));
            assert!((a - b).abs() < 0.03, "cut at {at}, {t} beats on: {a}, not {b}");
        }
    }
}

/// What is copied goes on to the returns, tracks and scenes it named, wherever they have gone by the
/// time it is pasted, and back again after an undo; in another Set it goes by its numbers as before
/// (#1804, #1805, #1806).
#[test]
fn a_copy_follows_what_it_names() {
    let set = || {
        let mut app = app();
        app.song.add_track(TrackKind::Audio, 2);
        app.song.returns.clear();
        (0..3).for_each(|_| app.song.add_return());
        app.song.scenes = (0..6).map(|k| crate::model::Scene::new(format!("s{k}"))).collect();
        app.song.fix();
        app.view = View::Arrange;
        app.changed();
        app.finish_edit();
        app
    };
    // a clip's Send envelope and its Jump
    let paste = |app: &mut App| {
        app.sel.set_track(TrackRef::Track(0));
        app.sel.set_clip(Some(ClipSel::Slot(0, 5)));
        app.view = View::Session;
        run(app, "edit.paste");
        let c = app.song.tracks[0].slots[5].take().expect("pasted");
        (c.envelopes.iter().map(|l| l.target).collect::<Vec<_>>(), c.follow_action)
    };
    for arr in [false, true] {
        let mut app = set();
        let mut c = clip("c", 4.0, false);
        c.envelopes = vec![lane(AutoTarget::Send(0), &[(0.0, 0.5)]), lane(AutoTarget::Send(1), &[(0.0, 0.5)])];
        c.follow_action = crate::model::FollowAction::Jump(2);
        app.song.tracks[0].slots[0] = Some(c.clone());
        app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        app.changed();
        app.finish_edit();
        app.view = if arr { View::Arrange } else { View::Session };
        app.sel.set_track(TrackRef::Track(0));
        app.sel.set_clip(Some(if arr { ClipSel::Arr(0, 0) } else { ClipSel::Slot(0, 0) }));
        run(&mut app, "edit.copy");
        app.delete_track(TrackRef::Return(0));
        app.finish_edit();
        app.insert_scene_at(1);
        app.changed();
        app.finish_edit();
        assert_eq!(app.song.tracks[0].arrangement[0].clip.follow_action, crate::model::FollowAction::Jump(3), "the Arrangement's own");
        assert_eq!(paste(&mut app), (vec![AutoTarget::Send(0)], crate::model::FollowAction::Jump(3)), "Arrangement {arr}");
        app.song.delete_scene(3);
        assert_eq!(paste(&mut app).1, crate::model::FollowAction::None);
        app.song.add_return();
        let other = app.song.clone();
        app.replace_song(other, None);
        assert_eq!(paste(&mut app), (vec![AutoTarget::Send(0), AutoTarget::Send(1)], crate::model::FollowAction::Jump(2)), "another Set");
    }
    // after an undo
    let mut app = set();
    app.song.tracks[0].slots[0].as_mut().unwrap().envelopes = vec![lane(AutoTarget::Send(1), &[(0.0, 0.5)])];
    app.changed();
    app.finish_edit();
    app.view = View::Session;
    app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
    run(&mut app, "edit.copy");
    app.delete_track(TrackRef::Return(0));
    app.finish_edit();
    run(&mut app, "edit.undo");
    assert_eq!((app.song.returns.len(), paste(&mut app).0), (3, vec![AutoTarget::Send(1)]));

    // a track's sends, and the track it hears
    let tag = |app: &App, uid: u64| crate::model::route_tags(&app.song).into_iter().find(|t| t.0 == uid).unwrap().1;
    for (gone, undo) in [(false, false), (true, false), (false, true)] {
        let mut app = set();
        let heard = app.song.tracks[1].uid;
        app.song.tracks[2].input = tag(&app, heard);
        app.song.tracks[2].sends = vec![0.1, 0.5, 0.3];
        app.song.tracks[2].auto = vec![lane(AutoTarget::Send(2), &[(0.0, 0.5)])];
        app.changed();
        app.finish_edit();
        app.copy_tracks(&[2], false);
        app.delete_track(TrackRef::Return(0));
        app.finish_edit();
        if gone {
            app.delete_track(TrackRef::Track(1));
        } else {
            app.sel.set_track(TrackRef::Track(0));
            app.insert_track(TrackKind::Audio);
        }
        app.finish_edit();
        if undo {
            run(&mut app, "edit.undo");
        }
        let last = app.song.tracks.len() - 1;
        app.sel.set_track(TrackRef::Track(last));
        run(&mut app, "edit.paste");
        app.finish_edit();
        let t = &app.song.tracks[last + 1];
        assert_eq!(t.input, if gone { String::new() } else { tag(&app, heard) }, "gone {gone}, undo {undo}: {}", app.status);
        assert_eq!(t.input, app.song.tracks[last].input, "as the one it was copied from");
        assert_eq!((t.sends.clone(), t.auto[0].target), (vec![0.5, 0.3], AutoTarget::Send(1)));
    }
    // two tracks cut together, one hearing the other
    let mut app = set();
    let heard = app.song.tracks[1].uid;
    app.song.tracks[2].input = tag(&app, heard);
    app.changed();
    app.finish_edit();
    app.copy_tracks(&[1, 2], true);
    app.finish_edit();
    app.sel.set_track(TrackRef::Track(0));
    run(&mut app, "edit.paste");
    app.finish_edit();
    assert_eq!(app.song.tracks.len(), 3, "{}", app.status);
    assert_eq!(app.song.tracks[2].input, tag(&app, app.song.tracks[1].uid));
}

/// The tempo in a sample's name is read past a dot that belongs to the name (#1807).
#[test]
fn a_tempo_after_a_dot_is_read() {
    for (name, want) in [("Drum.Loop.128bpm", Some(128.0)), ("Kit 01.128bpm", Some(128.0)), ("Loop 120.5bpm", Some(120.5)), ("v2.120.5 BPM", Some(120.5)), ("a...90bpm", Some(90.0)), ("x.5bpm", None), ("bpm", None), (".bpm", None)] {
        assert_eq!(crate::model::bpm_from_name(name), want, "{name}");
    }
}

/// Consolidate takes every clip picked with Ctrl+click: only the last one was (#1808).
#[test]
fn consolidate_joins_the_clips_picked() {
    let mut app = app();
    app.view = View::Arrange;
    app.song.add_track(TrackKind::Midi, 2);
    for t in [0, 2] {
        app.song.tracks[t].arrangement = [0.0, 4.0, 8.0].map(|b| ArrClip::new(b, 4.0, clip("c", 4.0, false))).to_vec();
    }
    app.changed();
    app.finish_edit();
    app.sel.set_track(TrackRef::Track(2));
    app.sel.set_clip(Some(ClipSel::Arr(2, 1)));
    *app.sel.multi_mut() = vec![(0, 0), (2, 1)];
    run(&mut app, "edit.consolidate");
    for t in [0, 2] {
        let got: Vec<(f64, f64, usize)> = app.song.tracks[t].arrangement.iter().map(|a| (a.start, a.len, a.clip.notes.len())).collect();
        assert_eq!(got, [(0.0, 8.0, 8), (8.0, 4.0, 4)], "track {t}: {}", app.status);
    }
}

/// Copied time puts each take back on the lane it came from, renamed or not, and on a new one of that
/// name when it was deleted (#1809).
#[test]
fn pasted_time_finds_its_take_lanes() {
    let cases = [("delete", vec!["Take 2: b b", "Take 1: a"]), ("rename", vec!["Best: a a", "Take 2: b b"]), ("as it was", vec!["Take 1: a a", "Take 2: b b"]), ("two of a name", vec!["Take 1: b b", "Take 1: a"])];
    for ((what, want), opened) in cases.into_iter().flat_map(|c| [(c.clone(), false), (c, true)]) {
        let what = format!("{what}, opened from a file: {opened}");
        let mut app = app();
        app.view = View::Arrange;
        for (k, name) in ["a", "b"].iter().enumerate() {
            app.song.tracks[0].new_take_lane();
            app.song.tracks[0].takes[k].clips = vec![ArrClip::new(0.0, 4.0, clip(name, 4.0, false))];
        }
        if what.starts_with("two of a name") {
            app.song.tracks[0].takes[1].name = "Take 1".into();
        }
        app.changed();
        app.finish_edit();
        if opened {
            let dir = crate::test_dir::TestDir::new("takes-1809");
            let file = dir.join("Set.ablecraft");
            assert!(app.save_to(file.clone()), "{}", app.status);
            app.open_path_now(&file);
            app.view = View::Arrange;
        }
        let chunk = app.song.copy_time(0.0, 4.0);
        app.set_clipboard(Clipboard::Time(chunk));
        match what.split(',').next().unwrap() {
            "delete" | "two of a name" => drop(app.song.tracks[0].takes.remove(0)),
            "rename" => app.song.tracks[0].takes[0].name = "Best".into(),
            _ => {}
        }
        app.changed();
        app.finish_edit();
        app.set_position(8.0);
        run(&mut app, "edit.paste_time");
        let got: Vec<String> = app.song.tracks[0].takes.iter().map(|l| format!("{}: {}", l.name, l.clips.iter().map(|c| c.clip.name.as_str()).collect::<Vec<_>>().join(" "))).collect();
        assert_eq!(got, want, "{what}");
    }
}
