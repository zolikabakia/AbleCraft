//! Tests of what an edit leaves behind and what a file may bring in: a note's expression when its
//! length changes, pieces of clips however short, tags of ports and tracks, and values and files far
//! out of range.

use super::picks_tests::{app, clip, note, run};
use super::*;
use crate::model::{KeyMapping, MacroMap};
use crate::testui::Harness;

/// A note of `len` beats whose pitch lane has `pts` (place 0..1 through it, semitones).
fn bent(pitch: u8, start: f64, len: f64, pts: &[(f32, f32)]) -> Note {
    let mut n = note(pitch, start, len);
    for &(t, v) in pts {
        n.expr.add(0, t, v);
    }
    n
}

/// The bend of `n`, `at` beats after its start.
fn bend(n: &Note, at: f64) -> f32 {
    n.expr.value(0, (at / n.len) as f32).unwrap()
}

/// An 8-beat clip of `notes`.
fn holding(notes: &[Note]) -> Clip {
    let mut c = Clip::midi("a", [0, 0, 0], 8.0);
    c.notes = notes.to_vec();
    c
}

/// The clip `c` after a click on the button `id` of the clip panel.
fn clicked(app: &mut App, mut c: Clip, id: egui::Id) -> Clip {
    let mut h = Harness::new(320.0, 4_000.0);
    let area = h.area;
    let mut changed = false;
    let mut view = |ui: &mut egui::Ui| app.clip_panel(ui, area, &mut c, &mut changed);
    h.frame(vec![], &mut view);
    h.frame(vec![], &mut view);
    let at = h.rect_of(id).unwrap_or_else(|| panic!("{id:?} is shown")).center();
    h.click(at, false, &mut view);
    drop(view);
    assert!(changed, "{id:?} changed the clip");
    c
}

/// The clip `c` after the clip panel's Transform tool `tool`, set to `vals`.
fn transformed(app: &mut App, mut c: Clip, tool: &str, vals: &[i32]) -> Clip {
    let k = crate::transform::TRANSFORMS.iter().position(|t| t.name == tool).map_or(0, |k| k + 1);
    c.tool_set("tf", vec![k as i32]);
    c.tool_set(&format!("tf:{tool}"), vals.to_vec());
    clicked(app, c, if k == 0 { egui::Id::new("arp_go") } else { egui::Id::new(("toolgo", "tf")) })
}

/// A note made shorter, longer or cut into parts keeps its expression at its own speed: Chop and
/// Arpeggiate played the whole curve in every part, the others squeezed or stretched it (#1369).
#[test]
fn a_notes_curve_keeps_its_speed_when_its_length_changes() {
    let mut app = App::for_tests();
    app.pr_grid = 0.25;
    // (an octave up over two beats)
    let rise = |t: f64| (t * 6.0).clamp(0.0, 12.0) as f32;
    let up = |pitch, start| bent(pitch, start, 2.0, &[(0.0, 0.0), (1.0, 12.0)]);
    // each note of `c` bends as the curve does, from its own start or (`parts`) from beat 0 (every
    // tool that gets it wrong is named, not only the first)
    let (mut wrong, mut why) = (vec![], vec![]);
    let mut check = |what: &'static str, c: &Clip, lens: &[f64], parts: bool| {
        let mut notes = c.notes.clone();
        notes.sort_by(|a, b| a.start.total_cmp(&b.start));
        let got: Vec<f64> = notes.iter().map(|n| n.len).collect();
        assert!(got.len() == lens.len() && got.iter().zip(lens).all(|(a, b)| (a - b).abs() < 1e-6), "{what}: lengths {got:?}, not {lens:?}");
        for n in &notes {
            for k in 0..=20 {
                let at = n.len * k as f64 / 20.0;
                let want = rise(if parts { n.start + at } else { at });
                if (bend(n, at) - want).abs() >= 0.02 && !wrong.contains(&what) {
                    wrong.push(what);
                    why.push(format!("{what}: the note at {} bends {} after {at} beats, not {want}", n.start, bend(n, at)));
                }
            }
        }
    };
    let one = holding(&[up(60, 0.0)]);
    check("Chop", &transformed(&mut app, one.clone(), "Chop", &[4, 100, 0]), &[0.5; 4], true);
    check("Chop with gaps", &transformed(&mut app, one.clone(), "Chop", &[4, 50, 0]), &[0.25; 4], true);
    check("Arpeggiate", &transformed(&mut app, one.clone(), "Arpeggiate", &[0, 1, 12, 1, 100]), &[0.25; 8], true);
    check("Strum", &transformed(&mut app, holding(&[up(60, 0.0), up(64, 0.0), up(67, 0.0)]), "Strum", &[250, 0]), &[2.0, 1.75, 1.5], false);
    check("Span, shorter", &transformed(&mut app, one.clone(), "Span", &[1, 2, 100]), &[0.5], false);
    check("Span, longer", &transformed(&mut app, one.clone(), "Span", &[0, 2, 100]), &[8.0], false);
    let long = bent(60, 0.0, 2.2, &[(0.0, 0.0), (2.0 / 2.2, 12.0), (1.0, 12.0)]);
    check("Quantize ends", &transformed(&mut app, holding(&[long]), "Quantize", &[3, 100, 1]), &[2.0], false);
    check("Glue", &transformed(&mut app, holding(&[up(60, 0.0), note(60, 2.0, 1.0)]), "Glue", &[0]), &[3.0], false);
    let slow = bent(62, 4.0, 4.0, &[(0.0, 0.0), (0.5, 12.0)]);
    check("Recombine's lengths", &transformed(&mut app, holding(&[up(60, 0.0), slow]), "Recombine", &[1, 1, 0]), &[4.0, 2.0], false);
    check("Set Length", &clicked(&mut app, one.clone(), egui::Id::new("cp_setlen")), &[0.25], false);
    check("Legato", &clicked(&mut app, one, egui::Id::new("cp_leg")), &[8.0], false);
    // Crop Clip, on the clip's right-click menu
    let mut app = super::picks_tests::app();
    app.song.tracks[0].slots[0] = Some(holding(&[up(60, 7.0)]));
    app.crop_session_clip(0, 0);
    check("Crop Clip", app.song.tracks[0].slots[0].as_ref().unwrap(), &[1.0], false);
    assert!(wrong.is_empty(), "{}\n{}", wrong.join(", "), why.join("\n"));
}

/// A note split exactly on a step in its curve: the right half starts where the step goes to, the
/// left one ends where it came from (#1387). With E and a click in the note editor, and with Chop.
#[test]
fn a_note_split_on_a_step_keeps_the_step() {
    let step = bent(60, 0.0, 4.0, &[(0.0, 0.0), (0.5, 0.0), (0.5, 2.0), (1.0, 2.0)]);
    let halves = |what: &str, c: &Clip| {
        let mut n = c.notes.clone();
        n.sort_by(|a, b| a.start.total_cmp(&b.start));
        assert_eq!(n.iter().map(|n| (n.start, n.len)).collect::<Vec<_>>(), [(0.0, 2.0), (2.0, 2.0)], "{what}");
        for at in [0.0, 0.5, 1.0, 1.99] {
            assert_eq!((bend(&n[0], at), bend(&n[1], at)), (0.0, 2.0), "{what}, {at} beats into each half");
        }
    };
    let mut app = app();
    halves("Chop", &transformed(&mut app, holding(&[step]), "Chop", &[2, 100, 0]));
    app.song.tracks[0].slots[0] = Some(holding(&[step]));
    app.view = View::Session;
    app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
    (app.show_detail, app.detail, app.pr_grid, app.pr_top) = (true, DetailMode::Clip, 1.0, 66.0);
    app.finish_edit();
    let mut h = Harness::new(1_400.0, 500.0);
    let key = egui::Event::Key { key: egui::Key::E, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
    h.frame(vec![], &mut view);
    h.frame(vec![key], &mut view);
    let at = h.rect_of(egui::Id::new(("note", 0usize))).expect("the note").center();
    h.click(at, false, &mut view);
    drop(view);
    halves("E and a click", app.song.tracks[0].slots[0].as_ref().unwrap());
}

/// A piece of a clip shorter than a sixteenth of a beat stays as short as it was cut: stretched to
/// one when the edit was kept, it lay over the piece after it (#1384).
#[test]
fn a_short_piece_of_a_clip_stays_short() {
    for near_end in [false, true] {
        let mut app = app();
        app.view = View::Arrange;
        app.sel.set_clip(Some(ClipSel::Arr(1, 0)));
        app.start_marker = if near_end { 7.98 } else { 0.02 };
        run(&mut app, "edit.split");
        app.finish_edit();
        let a = &app.song.tracks[1].arrangement;
        assert_eq!(a.len(), 2, "{}", app.status);
        let (first, second) = if near_end { (7.98, 0.02) } else { (0.02, 7.98) };
        assert!((a[0].len - first).abs() < 1e-9 && (a[1].len - second).abs() < 1e-9 && a[1].start >= a[0].start + a[0].len - 1e-9, "{near_end}: {:?}", a.iter().map(|a| (a.start, a.len)).collect::<Vec<_>>());
    }
    // (a length that is none at all still gets one)
    let mut s = app().song;
    s.tracks[1].arrangement[0].len = 0.0;
    s.sanitize();
    assert_eq!(s.tracks[1].arrangement[0].len, 1.0 / 16.0);
}

/// A track sent to a MIDI port called \"USB-MIDI\" plays there only: the part after the hyphen was
/// taken for the name of the Set's track \"1 MIDI\" (#1386). A numbered tag still finds its track by
/// name after tracks have moved.
#[test]
fn a_ports_name_is_not_a_tracks() {
    let mut s = Song::empty();
    s.add_track(TrackKind::Midi, 0);
    s.add_track(TrackKind::Midi, 1);
    s.tracks[0].devices = vec![s.device("duo_synth").unwrap()];
    s.tracks[0].name = "1 MIDI".into();
    s.tracks[1].devices.clear();
    for (tag, to) in [("USB-MIDI", None), ("USB-1 MIDI", None), ("MIDI", None), ("1-MIDI", Some(0)), ("7-MIDI", Some(0))] {
        s.tracks[1].output = tag.into();
        assert_eq!(crate::model::routing_plan(&s).midi_to[1], to, "{tag}");
    }
}

/// What a Set file says far out of range is held to what each thing takes as the Set is opened: a
/// note's bend, slide and pressure - the clips a frozen track keeps with the rest (#1388) - and the
/// Min and Max of key, MIDI and macro mappings, which made a volume that is no number (#1389).
#[test]
fn a_files_curves_and_mappings_are_held_to_their_ranges() {
    let dir = crate::test_dir::TestDir::new("ranges-1388");
    let mut s = app().song;
    let mut wild = bent(60, 0.0, 2.0, &[(0.0, 1e30), (1.0, -1e30)]);
    for (l, v) in [(1, 7.0), (2, -3.0)] {
        wild.expr.add(l, 0.0, v);
    }
    s.tracks[0].slots[0].as_mut().unwrap().notes = vec![wild];
    let mut kept = s.tracks[0].clone();
    kept.arrangement.push(ArrClip::new(0.0, 4.0, holding(&[wild])));
    s.tracks[0].frozen = Some(Box::new(kept));
    let vol = MapTarget::Volume(s.tracks[1].uid);
    // (a number past what an f32 holds is refused with the file; from -3e38 to 3e38 is further than
    // one holds)
    s.key_maps.push(KeyMapping { key: "Q".into(), target: vol, lo: Some(-3e38), hi: Some(3e38) });
    s.midi_maps.push(MidiMapping { src: MidiSource::Cc { ch: 0, num: 7 }, target: vol, lo: Some(-3e38), hi: Some(3e38) });
    let mut rack = s.device("rack").unwrap();
    rack.chains = vec![crate::model::Chain { devices: vec![s.device("gain").unwrap()], ..Default::default() }];
    rack.macro_maps = vec![MacroMap { mac: 0, chain: 0, dev: 0, param: 0, lo: -3e38, hi: 3e38 }];
    rack.macro_vars = vec![("one".into(), [3e38; 8])];
    s.tracks[1].devices = vec![rack];
    let p = dir.join("x.ablecraft");
    std::fs::write(&p, serde_json::to_string(&s).unwrap()).unwrap();
    let s = super::load_set(&p).unwrap();
    let frozen = s.tracks[0].frozen.as_ref().expect("still frozen");
    let clips = [s.tracks[0].slots[0].as_ref().unwrap(), frozen.slots[0].as_ref().unwrap(), &frozen.arrangement[0].clip];
    for (k, c) in clips.iter().enumerate() {
        let e = &c.notes[0].expr;
        assert_eq!([e.value(0, 0.0), e.value(0, 1.0), e.value(1, 0.5), e.value(2, 0.5)], [Some(12.0), Some(-12.0), Some(1.0), Some(0.0)], "clip {k}");
    }
    let mut app = App::for_tests();
    let (key, cc) = (s.key_maps[0].range(), s.midi_maps[0].range());
    let d = &s.tracks[1].devices[0];
    let (m, var) = (&d.macro_maps[0], d.macro_vars[0].1);
    assert!((0.0..=1.0).contains(&m.lo) && (0.0..=1.0).contains(&m.hi) && m.lo <= m.hi, "the macro's: {} to {}", m.lo, m.hi);
    assert!(var.iter().all(|v| (0.0..=127.0).contains(v)), "{var:?}");
    app.song = s;
    // the key pressed twice, and the knob turned to 0
    app.run_mapping_in(vol, key);
    assert!(app.song.tracks[1].volume_db.is_finite(), "{key:?}");
    app.run_mapping_in(vol, key);
    app.set_mapping_value(vol, cc.0 + (cc.1 - cc.0) * 0.0);
    assert!(app.song.tracks[1].volume_db.is_finite(), "{cc:?}");
}

/// A file far too big to be a MIDI file is refused before it is read (#1390).
#[test]
fn a_huge_midi_file_is_not_read() {
    let dir = crate::test_dir::TestDir::new("huge-1390");
    let p = dir.join("huge.mid");
    // (a file that is all hole: it takes no room on the disk)
    std::fs::File::create(&p).unwrap().set_len(65 << 20).unwrap();
    let mut app = app();
    let tracks = app.song.tracks.len();
    let (largest, ()) = crate::alloc_count::largest(|| app.import_midi_path(&p));
    assert!(app.status.contains("too big to be a MIDI file") && app.status.contains("huge.mid"), "{}", app.status);
    assert!(largest < 1 << 20, "{largest} bytes taken for it");
    assert_eq!(app.song.tracks.len(), tracks);
}

/// Consolidate and Consolidate Time to New Scene say which frozen tracks they left out, whether
/// anything else was there or not (#1391).
#[test]
fn consolidating_names_the_frozen_tracks_left_out() {
    let dir = crate::test_dir::TestDir::new("frozen-1391");
    for only in [false, true] {
        for scene in [false, true] {
            let mut app = app();
            app.path = Some(dir.join("Set.ablecraft"));
            app.view = View::Arrange;
            app.song.tracks[1].name = "Bass".into();
            app.freeze_track(1, true);
            app.finish_edit();
            assert!(app.song.tracks[1].frozen.is_some(), "{}", app.status);
            if !only {
                app.song.tracks[0].arrangement.push(ArrClip::new(0.0, 8.0, clip("drums", 8.0, false)));
                app.finish_edit();
            }
            let scenes = app.song.scenes.len();
            app.sel.set_clip(None);
            app.arr_sel = Some((0.0, 8.0, 0, 1));
            if scene {
                app.consolidate_time_to_scene();
            } else {
                run(&mut app, "edit.consolidate");
            }
            assert!(app.status.contains("Bass is frozen and was left out"), "only it: {only}, to a scene: {scene}: {}", app.status);
            assert_eq!(app.song.scenes.len() - scenes, (scene && !only) as usize);
            // outside the time it plays in, nothing is said of it
            app.arr_sel = Some((40.0, 44.0, 0, 1));
            app.consolidate_time_to_scene();
            assert!(!app.status.contains("frozen"), "{}", app.status);
        }
    }
}
