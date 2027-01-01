//! Tests of what the edit commands leave sounding: notes held across a cut, a clip playing beside a
//! deactivated one, and what each track's own exported file holds.

use super::picks_tests::{clip, note};
use super::*;
use crate::engine::held_tests::{played, played_through, sounds};
use crate::testui::Harness;

/// A synth with `a` in the Arrangement, picked.
fn app_with(a: ArrClip) -> App {
    let mut app = App::for_tests();
    app.view = View::Arrange;
    app.song = Song::empty();
    app.song.tempo = 120.0;
    let t = app.song.add_track(TrackKind::Midi, 0);
    let d = app.song.device("duo_synth").unwrap();
    app.song.tracks[t].devices = vec![d];
    app.song.tracks[t].arrangement = vec![a];
    app.song.fix();
    app.changed();
    app.finish_edit();
    app.sel.set_track(TrackRef::Track(t));
    app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
    app
}

/// The one of `held_clips` with a note its edge cut off.
const TRIMMED: &str = "its edge moved in";

/// Clips with a note held across beat 10 of the Arrangement, and some around it.
fn held_clips() -> Vec<(&'static str, ArrClip)> {
    let plain = |notes: Vec<Note>, len: f64| {
        let mut c = clip("c", len, false);
        c.notes = notes;
        c
    };
    let once = plain(vec![note(60, 0.0, 12.0), note(64, 7.0, 3.5), note(67, 2.0, 1.0), note(62, 10.0, 1.0), note(65, 9.0, 1.0)], 12.0);
    // (the third time round at beat 10: two beats into the loop)
    let mut round = plain(vec![note(60, 0.5, 3.5), note(64, 1.5, 9.0), note(67, 3.0, 0.5), note(62, 0.0, 1.0)], 4.0);
    round.looping = true;
    // (a loop from beat 2 on, begun at beat 1: what starts before the loop is heard the first time only)
    let mut late = plain(vec![note(60, 1.0, 5.0), note(64, 2.0, 3.0), note(67, 1.5, 0.25)], 6.0);
    (late.looping, late.loop_start, late.start_marker) = (true, 2.0, 1.0);
    // (its left edge moved in to beat 3, into a note that is silent from then on, and its piece's)
    let trimmed = ArrClip { start: 3.0, len: 9.0, offset: 3.0, ..ArrClip::new(3.0, 9.0, plain(vec![note(60, 0.0, 12.0), note(64, 7.0, 3.5), note(62, 10.0, 1.0)], 12.0)) };
    vec![(TRIMMED, trimmed), ("played once", ArrClip::new(0.0, 12.0, once)), ("looped", ArrClip::new(0.0, 16.0, round)), ("a loop inside the clip", ArrClip::new(0.0, 16.0, late.clone())), ("moved along", ArrClip::new(6.0, 10.0, late))]
}

/// A note held across a cut sounds on after it, and nothing that wasn't heard begins there: Split,
/// Insert Silence, Consolidate and Consolidate Time to New Scene left the rest of it silent (#1606,
/// #1607), and so did the piece pasted into a slot. Played from the start or from after the cut, the
/// same is heard.
#[test]
fn a_note_held_across_a_cut_sounds_on() {
    const CUT: f64 = 10.0;
    let pitches = [60, 62, 64, 65, 67];
    // (where each way puts what was heard from the cut on: in the Arrangement so many beats later, or in
    // a slot from its first beat)
    type Way = (&'static str, fn(&mut App), Result<f64, usize>);
    let ways: [Way; 6] = [
        ("Split", |app| {
            app.start_marker = CUT;
            app.split_at_marker();
        }, Ok(0.0)),
        ("Insert Silence", |app| {
            app.arr_sel = Some((CUT, CUT + 2.0, 0, 0));
            app.insert_silence();
        }, Ok(2.0)),
        ("Consolidate", |app| {
            app.arr_sel = Some((CUT, CUT + 2.0, 0, 0));
            app.consolidate();
        }, Ok(0.0)),
        ("Split twice", |app| {
            for at in [CUT, CUT + 0.25] {
                app.start_marker = at;
                let k = app.song.tracks[0].arrangement.iter().position(|a| a.start < at && a.start + a.len > at).unwrap();
                app.sel.set_clip(Some(ClipSel::Arr(0, k)));
                app.split_at_marker();
            }
        }, Ok(0.0)),
        ("Consolidate Time to New Scene", |app| {
            app.arr_sel = Some((CUT, CUT + 2.0, 0, 0));
            app.consolidate_time_to_scene();
        }, Err(1)),
        ("the piece pasted into a slot", |app| {
            app.start_marker = CUT;
            app.split_at_marker();
            // (within one pass of its loop: a longer piece keeps the loop, and only that)
            app.start_marker = CUT + 0.9;
            app.sel.set_clip(Some(ClipSel::Arr(0, 1)));
            app.split_at_marker();
            app.sel.set_clip(Some(ClipSel::Arr(0, 1)));
            app.copy(false);
            app.view = View::Session;
            app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
            app.paste();
        }, Err(0)),
    ];
    for (what, a) in held_clips() {
        let before = played(&app_with(a.clone()).song, 0, None, 0.0, 18.0);
        assert!(pitches.iter().any(|p| before.iter().any(|n| n.0 == *p && n.1 < CUT - 0.1 && n.2 > CUT + 0.3)), "{what}: held across beat 10: {before:?}");
        for (way, act, to) in &ways {
            let mut app = app_with(a.clone());
            app.song.scenes.truncate(1);
            app.song.tracks[0].slots.truncate(1);
            act(&mut app);
            app.finish_edit();
            app.song.fix();
            // (saved and opened again it is the same)
            let s: Song = serde_json::from_str(&serde_json::to_string(&app.song).unwrap()).unwrap();
            assert_eq!(s.tracks[0].arrangement.iter().map(|a| a.chase).collect::<Vec<_>>(), app.song.tracks[0].arrangement.iter().map(|a| a.chase).collect::<Vec<_>>());
            let steps = |to: f64| (0..(to / 0.1) as usize).map(|k| k as f64 * 0.1 + 0.05);
            let check = |from: f64| {
                let after = match to {
                    Ok(_) => played(&app.song, 0, None, from, 20.0),
                    Err(slot) => played(&app.song, 0, Some(*slot), 0.0, 0.85),
                };
                assert!(after.iter().all(|n| n.2.is_finite()), "{what}, {way}: {after:?}");
                for pitch in pitches {
                    match to {
                        Ok(later) => {
                            for b in steps(18.0).filter(|b| *b + later > from) {
                                let here = if b < CUT { b } else { b + later };
                                assert_eq!(sounds(&after, pitch, here), sounds(&before, pitch, b), "{what}, {way}, played from {from}: {pitch} at beat {b}: {after:?}");
                            }
                        }
                        Err(_) => {
                            for b in steps(0.8) {
                                assert_eq!(sounds(&after, pitch, b), sounds(&before, pitch, CUT + b), "{what}, {way}: {pitch}, {b} beats in: {after:?}");
                            }
                        }
                    }
                }
            };
            check(0.0);
            // (played from within a clip, the notes its edge cut off sound by Chase MIDI Notes, as ever)
            if let (Ok(later), true) = (to, what != TRIMMED) {
                // (played from the cut itself, and from after it)
                check(CUT + later);
                check(CUT + later + 0.2);
            }
        }
    }
}

/// A note held across a cut sounds on wherever the cut is - at each quarter beat, at tempos whose beats
/// aren't a whole number of frames too - and with the song looped over it (#1607: at a few of them the
/// left piece's note still counted as sounding, and the right one's was left out).
#[test]
fn a_held_note_sounds_on_at_every_cut() {
    std::thread::scope(|scope| {
        for tempo in [100.0, 120.0, 128.0, 173.3] {
            scope.spawn(move || {
                let mut c = clip("c", 8.0, false);
                c.notes = vec![note(60, 0.0, 8.0), note(64, 0.1, 7.8)];
                let mut app = app_with(ArrClip::new(0.0, 8.0, c));
                app.song.tempo = tempo;
                for (looped, before) in [(false, 0.0), (true, 8.0)] {
                    (app.song.loop_on, app.song.loop_start, app.song.loop_len) = (looped, 0.0, 8.0);
                    for q in 1..32 {
                        let cut = q as f64 * 0.25;
                        let mut s = app.song.clone();
                        let whole = s.tracks[0].arrangement.remove(0);
                        let (l, r) = whole.split(cut);
                        s.tracks[0].arrangement = vec![l, r];
                        let v = played_through(&s, before + cut + 0.15);
                        for pitch in [60, 64] {
                            for (at, want) in [(before + cut - 0.01, true), (before + cut + 0.01, true), (before + cut + 0.1, true)] {
                                assert_eq!(sounds(&v, pitch, at), want, "{tempo} BPM, looped {looped}, cut at {cut}: {pitch} at {at}: {v:?}");
                            }
                        }
                    }
                }
            });
        }
    });
}

/// A piece made shorter by its edge, as in Sets saved before, still leaves out a note that began before
/// it.
#[test]
fn a_clip_cut_short_by_its_edge_begins_as_it_did() {
    let (_, mut a) = held_clips().remove(0);
    (a.start, a.len, a.offset) = (10.0, 2.0, 10.0);
    assert!(!serde_json::to_string(&a).unwrap().contains("chase"), "nothing new in the file");
    let v = played(&app_with(a).song, 0, None, 8.0, 6.0);
    assert_eq!(v.iter().map(|n| n.0).collect::<Vec<_>>(), [62]);
}

/// The launch button of a deactivated Gate or Repeat clip does nothing, let go too: what plays on the
/// track plays on (#1585). An active one plays while it is held.
#[test]
fn a_deactivated_gate_clips_button_stops_nothing() {
    use crate::model::LaunchMode;
    for mode in [LaunchMode::Gate, LaunchMode::Repeat] {
        for active in [false, true] {
            let mut app = App::for_tests();
            app.view = View::Session;
            app.song = Song::empty();
            (app.song.tempo, app.song.quant) = (120.0, 0.0);
            let t = app.song.add_track(TrackKind::Midi, 0);
            app.song.fix();
            app.song.scenes.resize(2, app.song.scenes[0].clone());
            for slot in 0..2 {
                let mut c = clip("c", 4.0, false);
                c.looping = true;
                if slot == 1 {
                    (c.launch_mode, c.active, c.launch_quant) = (mode, active, Some(0.0));
                }
                app.song.tracks[t].slots[slot] = Some(c);
            }
            app.song.fix();
            app.changed();
            app.finish_edit();
            let uid = app.song.tracks[t].uid;
            let mut h = Harness::new(1400.0, 800.0);
            let mut view = |ui: &mut egui::Ui| {
                app.session_view(ui);
                app.finish_clip_hold(ui.ctx());
            };
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            let at = |h: &Harness, slot: usize| h.rect_of(egui::Id::new(("slotplay", uid, slot))).expect("its launch button").center();
            let (first, second) = (at(&h, 0), at(&h, 1));
            h.click(first, false, &mut view);
            drop(view);
            let plays = |app: &App| {
                let mut rt = app.engine.lock();
                rt.render(4_800);
                rt.tracks[&uid].playing.map(|p| p.slot)
            };
            assert_eq!(plays(&app), Some(0));
            let mut view = |ui: &mut egui::Ui| {
                app.session_view(ui);
                app.finish_clip_hold(ui.ctx());
            };
            h.frame(vec![egui::Event::PointerMoved(second)], &mut view);
            h.frame(vec![crate::testui::button(second, true)], &mut view);
            h.frame(vec![], &mut view);
            drop(view);
            assert_eq!(plays(&app), Some(active as usize), "{mode:?}, active {active}: held");
            let mut view = |ui: &mut egui::Ui| {
                app.session_view(ui);
                app.finish_clip_hold(ui.ctx());
            };
            h.frame(vec![crate::testui::button(second, false)], &mut view);
            h.frame(vec![], &mut view);
            drop(view);
            assert_eq!(plays(&app), (!active).then_some(0), "{mode:?}, active {active}: let go");
        }
    }
}

/// "Main mix and each track": a bus has the sound of the tracks that play into it by Audio To, and a
/// track that goes to Ext. Out or the returns alone its own (#1586). What is muted in the Set stays out
/// of a bus.
#[test]
fn each_tracks_file_has_its_sound_wherever_it_goes() {
    let dir = crate::test_dir::TestDir::new("stems-1586");
    let mut app = App::for_tests();
    app.song = Song::empty();
    app.song.tempo = 120.0;
    for k in 0..8 {
        app.song.add_track(TrackKind::Audio, k);
    }
    app.song.add_return();
    app.song.fix();
    for (k, level) in [(0, 0.5), (1, 0.25), (3, 0.4), (4, 0.3), (5, 0.2)] {
        let mut c = clip("steady", 4.0, true);
        c.audio.as_mut().unwrap().data = Some(Arc::new(AudioData::new(48_000.0, vec![vec![level; 96_000]; 2])));
        app.song.tracks[k].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
    }
    let tag = |app: &App, k: usize| crate::model::track_tag(k, &app.song.tracks[k]);
    // 0 and 1 (muted) into the bus 2; 3 to the sound card, 4 to the returns; 5 through 6, which goes to
    // the sound card; 7 is a group with nothing in it
    for k in [2, 6, 7] {
        app.song.tracks[k].monitor = 0;
    }
    (app.song.tracks[0].output, app.song.tracks[1].output, app.song.tracks[1].mute) = (tag(&app, 2), tag(&app, 2), true);
    app.song.tracks[3].output = crate::engine::EXT_OUT.into();
    app.song.tracks[4].output = "Sends Only".into();
    (app.song.tracks[5].output, app.song.tracks[6].output) = (tag(&app, 6), crate::engine::EXT_OUT.into());
    app.song.tracks[7].is_group = true;
    app.song.fix();
    app.changed();
    app.finish_edit();
    app.export_stems_to(dir.to_path_buf(), "wav");
    let level = |k: usize| {
        let of = std::fs::read_dir(&*dir).unwrap().flatten().find(|f| f.file_name().to_string_lossy().starts_with(&format!("{:02} ", k + 1))).unwrap_or_else(|| panic!("track {k}'s file: {}", app.status));
        crate::model::load_audio(&of.path().to_string_lossy()).unwrap().ch()[0][48_000]
    };
    let one = level(0) / 0.5;
    assert!(one > 0.3, "{one}");
    for (k, want) in [(1, 0.25), (2, 0.5), (3, 0.4), (4, 0.3), (5, 0.2), (6, 0.2), (7, 0.0)] {
        assert!((level(k) / one - want).abs() < 0.01, "track {k}: {}, not {want}", level(k) / one);
    }
}

/// Stretch x2 and /2 on a split piece of a trimmed clip: what was silent there stays silent, and what was
/// held across the cut sounds on (#1737).
#[test]
fn a_stretched_piece_keeps_what_it_holds() {
    for (button, k) in [("cp_x2", 2.0), ("cp_d2", 0.5)] {
        let mut c = clip("c", 12.0, false);
        c.notes = vec![note(60, 2.0, 8.0), note(62, 3.5, 6.0)];
        // (trimmed to its beat 3, split at its beat 5)
        let mut app = app_with(ArrClip { offset: 3.0, ..ArrClip::new(0.0, 9.0, c) });
        app.start_marker = 2.0;
        app.split_at_marker();
        app.finish_edit();
        let heard = |app: &App| {
            // (from before the cut: played from the cut itself, Chase MIDI Notes brings in both)
            let v = played(&app.song, 0, None, 0.0, 4.0);
            [60, 62].map(|p| sounds(&v, p, 2.3))
        };
        assert_eq!(heard(&app), [false, true], "before");
        let k_right = app.song.tracks[0].arrangement.iter().position(|a| a.start == 2.0).expect("the right piece");
        let mut h = crate::testui::shown_clip(&mut app, 0, k_right);
        h.click_id(egui::Id::new(button), false, &mut |ui: &mut egui::Ui| app.detail_view(ui));
        app.finish_edit();
        let a = &app.song.tracks[0].arrangement[k_right];
        assert!((a.offset - 5.0 * k).abs() < 1e-9 && a.clip.notes[0].start == 2.0 * k, "stretched: {a:?}");
        assert_eq!(heard(&app), [false, true], "{button}");
    }
}
