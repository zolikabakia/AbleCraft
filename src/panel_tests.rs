//! Tests of the panels: the Clip Overview, the clip panel's fields, the note editor's Draw Mode and
//! lanes, the browser's filters, the sampler and grain displays, the manual, Settings and what the
//! controls are called.

use super::picks_tests::{app, note, run};
use super::*;
use crate::testui::{Harness, button, shown_devices};
use egui::{Event, Id, pos2, vec2};

/// The wheel turned by `points` in one event, as a touchpad gives it.
fn wheel(points: f32) -> Event {
    Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, points), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }
}

/// The note editor on `c`, the first track's first slot, at a sixteenth's grid.
fn editor(c: Clip) -> (App, Harness) {
    let mut app = app();
    app.song.tracks[0].slots[0] = Some(c);
    app.changed();
    app.finish_edit();
    app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
    app.sel.set_editor(Some(ClipSel::Slot(0, 0)));
    (app.detail, app.show_detail, app.pr_grid) = (DetailMode::Clip, true, 0.25);
    let mut h = Harness::new(1400.0, 1400.0);
    edit(&mut app, &mut h, vec![]);
    edit(&mut app, &mut h, vec![]);
    (app, h)
}

fn edit(app: &mut App, h: &mut Harness, events: Vec<Event>) {
    h.frame(events, &mut |ui: &mut egui::Ui| {
        app.detail_view(ui);
        app.run_later();
    });
}

fn slot(app: &App) -> &Clip {
    app.song.tracks[0].slots[0].as_ref().expect("the clip")
}

/// A clip that plays once past its loop's length is shown whole in the Clip Overview, and its playhead
/// stands at the same place as its notes (#1628).
#[test]
fn the_overview_reaches_a_clips_own_end() {
    let mut app = app();
    let mut c = Clip::midi("long", [200, 90, 40], 4.0);
    (c.looping, c.end_marker) = (false, 16.0);
    c.notes = vec![note(60, 0.0, 1.0), note(64, 12.0, 1.0)];
    let id = c.id;
    app.song.tracks[0].slots[0] = Some(c);
    app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
    let uid = app.song.tracks[0].uid;
    app.rv.playing = true;
    app.rv.clock = 12.0;
    app.rv.tracks.entry(uid).or_default().playing = Some(crate::engine::PlayState { slot: 0, origin: 0.0, started_at: 0.0, clip: id });
    let mut h = Harness::new(1600.0, 30.0);
    let mut view = |ui: &mut egui::Ui| app.status_bar(ui);
    h.frame(vec![], &mut view);
    h.frame(vec![], &mut view);
    let strip = h.rect_of(Id::new("sb_clipview")).expect("the overview").shrink(4.0);
    let want = strip.left() + strip.width() * 0.75;
    let inside: Vec<_> = h.lines.iter().map(|l| l.0).filter(|l| strip.expand(4.0).contains(l[0]) && strip.expand(4.0).contains(l[1])).collect();
    assert!(inside.iter().any(|l| l[0].y == l[1].y && (l[0].x - want).abs() < 1.5), "the note at beat 12 of 16: {want} {inside:?}");
    assert!(inside.iter().any(|l| l[0].x == l[1].x && (l[0].x - want).abs() < 1.5), "the playhead there: {want} {inside:?}");
}

/// A filter group hidden in the browser's options takes its picked tags with it: they went on filtering
/// with nothing to unpick them by (#1629).
#[test]
fn a_hidden_filter_group_filters_nothing() {
    for (row, left) in [("Hide All Filter Groups", 0), ("Format", 1)] {
        let mut app = app();
        app.prefs.hidden_tag_groups.clear();
        app.browser_tags = ["Format:WAV".into(), "Creator:You".into()].into();
        app.browser_tags_on = true;
        let mut h = Harness::new(520.0, 900.0);
        let mut view = |ui: &mut egui::Ui| app.browser(ui);
        h.click_id(Id::new("bmenu"), false, &mut view);
        // (the menu's row, not the filter group's own heading further left)
        let at = h.find_all(row).into_iter().max_by(|a, b| a.left().total_cmp(&b.left())).unwrap_or_else(|| panic!("{row}: {:?}", h.labels()));
        h.click(at.center(), false, &mut view);
        drop(view);
        assert!(app.prefs.hidden_tag_groups.iter().any(|g| g == "Format"), "{row}: hidden");
        assert_eq!(app.browser_tags.len(), left, "{row}: {:?}", app.browser_tags);
    }
}

/// A file's Format tag is its own: a FLAC in the Set's folder is found under FLAC, not under WAV (#1642).
#[test]
fn a_files_format_is_its_own() {
    let dir = crate::test_dir::TestDir::new("formats-1642");
    for f in ["zz1642 a.flac", "zz1642 b.wav"] {
        std::fs::write(dir.join(f), b"x").unwrap();
    }
    for (tag, want) in [("Format:FLAC", "zz1642 a.flac"), ("Format:WAV", "zz1642 b.wav")] {
        let mut app = app();
        app.path = Some(dir.join("set.ablecraft"));
        app.prefs.hidden_tag_groups.clear();
        app.browser_go("place:Current Project");
        app.browser_tags = [tag.into()].into();
        app.browser_tags_on = true;
        let mut h = Harness::new(520.0, 900.0);
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.browser(ui));
        }
        let rows: Vec<&String> = h.painted.iter().filter(|t| t.contains("zz1642")).collect();
        assert_eq!(rows, [want], "{tag}");
    }
}

/// Locate Missing Samples in a Set that misses none says so (#1641).
#[test]
fn nothing_missing_is_said() {
    let dir = crate::test_dir::TestDir::new("relink-1641");
    let mut app = app();
    app.relink_from(dir.to_path_buf());
    let said = app.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default();
    assert_eq!(said, "No samples are missing in this Set.");
}

/// 32 beats cut in sixteenths are more slices than there are keys: the last one kept is as long as the
/// others, and the status line says how many were left out (#1630).
#[test]
fn slices_past_the_last_key_are_named() {
    let mut app = app();
    let data = Arc::new(AudioData::new(8_000.0, vec![vec![0.2; 8_000 * 16]]));
    let mut d = app.song.device("multi_sampler").unwrap();
    d.zones = vec![crate::model::Zone::whole(AudioRef { path: "beat.wav".into(), data: Some(data) }, 60)];
    let mut h = shown_devices(&mut app, 0, vec![d], 420.0);
    let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
    let at = h.find_all("1/16");
    assert_eq!(at.len(), 1, "{:?}", h.labels());
    h.click(at[0].center(), false, &mut view);
    drop(view);
    let z = &app.song.tracks[0].devices[0].zones;
    assert_eq!(z.len(), 92);
    assert!(z.iter().all(|z| (z.end - z.start).abs_diff(1_000) <= 1), "the last: {} to {}", z[91].start, z[91].end);
    assert!(app.status.contains("the last 36 slices had no key left"), "{}", app.status);
}

/// With Start above End the region is the part between them, and a flag nudged moves the end it stands
/// at: the region jumped to the other side of it (#1631).
#[test]
fn a_flag_moves_the_end_it_stands_at() {
    for (kind, tag, start, end) in [("grain_player", "S", 80.0f32, 30.0f32), ("grain_player", "E", 80.0, 30.0), ("grain_player", "S", 30.0, 80.0), ("grain_player", "E", 30.0, 80.0)] {
        let mut app = app();
        let mut d = app.song.device(kind).unwrap();
        d.sample = Some(AudioRef { path: "pad.wav".into(), data: Some(Arc::new(AudioData::new(8_000.0, vec![vec![0.2; 8_000]]))) });
        d.set("region_start", start);
        d.set("region_end", end);
        let uid = d.uid;
        let mut h = shown_devices(&mut app, 0, vec![d], 420.0);
        let at = h.rect_of(Id::new(("grain_flag", uid, tag))).expect("the flag").center();
        h.drag(at, at + vec2(if tag == "S" { 9.0 } else { -9.0 }, 0.0), &mut |ui: &mut egui::Ui| app.detail_view(ui));
        let now = &app.song.tracks[0].devices[0];
        let (s, e) = (now.get("region_start").unwrap(), now.get("region_end").unwrap());
        let (lo, hi) = (s.min(e), s.max(e));
        assert_eq!(s > e, start > end, "{tag} {start} {end}: {s} {e}");
        let (moved, kept) = if tag == "S" { (lo - 30.0, hi - 80.0) } else { (80.0 - hi, lo - 30.0) };
        assert!(kept == 0.0 && moved > 0.2 && moved < 10.0, "{tag} {start} {end}: {s} {e}");
    }
}

/// A Cycle Blend source whose file wasn't found names it, as a kit's pad does (#1632).
#[test]
fn a_blend_names_its_missing_file() {
    for (path, want) in [("lost/Choir C3.wav", true), ("", false)] {
        let mut app = app();
        let mut d = app.song.device("cycle_blend").unwrap();
        d.zones = vec![crate::model::Zone::whole(AudioRef { path: path.into(), data: None }, 60)];
        let h = shown_devices(&mut app, 0, vec![d], 420.0);
        assert_eq!(h.painted.iter().any(|t| t.contains("Choir C3.wav")), want, "{path}: {:?}", h.painted);
    }
}

/// The manual's search finds what only the Device Reference says, and a click on it opens it (#1633).
#[test]
fn the_manuals_search_covers_the_device_reference() {
    let mut app = app();
    app.show_manual = true;
    // (a control's name no chapter has)
    let reference = crate::docs::device_reference();
    let word = reference.lines().filter_map(|l| l.strip_prefix("| ")?.split(" |").next()).find(|w| w.len() > 5 && crate::docs::search(w, "").is_empty()).expect("a word of its own").to_string();
    let mut h = Harness::new(1400.0, 900.0);
    h.ctx.data_mut(|d| d.insert_temp(Id::new("manual_search"), word.clone()));
    let mut view = |ui: &mut egui::Ui| app.help_windows(ui.ctx());
    for _ in 0..3 {
        h.frame(vec![], &mut view);
    }
    assert!(!h.shows("Nothing found"), "{word}");
    // (the one found, on top: the list of all chapters below ends with it too, scrolled out of sight)
    let named = h.find_all("Device Reference");
    assert_eq!(named.len(), 2, "{word}: {:?}", h.labels());
    h.click(named[0].center(), false, &mut view);
    drop(view);
    assert_eq!(app.manual_at, crate::docs::CHAPTERS.len());
}

/// Fit to Scale - the panel's button and the command for a whole clip - leaves no two notes on top of
/// each other, and the notes picked stay the same notes (#1634).
#[test]
fn fitting_to_the_scale_doubles_no_note() {
    // (C sharp goes to C, where there is one; F sharp to F)
    let notes = || vec![note(61, 0.0, 1.0), note(60, 0.0, 1.0), note(61, 2.0, 1.0), note(66, 3.0, 1.0)];
    let c = || {
        let mut c = Clip::midi("c", [200, 90, 40], 4.0);
        c.notes = notes();
        c
    };
    let want = [(60, 0.0), (60, 2.0), (65, 3.0)];
    let got = |app: &App| slot(app).notes.iter().map(|n| (n.pitch, n.start)).collect::<Vec<_>>();
    let picked = |app: &App| app.sel.notes().iter().map(|&i| slot(app).notes[i].start).collect::<Vec<_>>();
    for button in [true, false] {
        let (mut app, mut h) = editor(c());
        (app.song.key, app.song.scale) = (0, 0);
        assert!(!app.song.in_scale(61) && !app.song.in_scale(66) && app.song.in_scale(65));
        app.sel.set_notes(vec![0, 2, 3]);
        if button {
            h.click_id(Id::new("cp_fit"), false, &mut |ui: &mut egui::Ui| {
                app.detail_view(ui);
                app.run_later();
            });
        } else {
            app.snap_notes_to_scale();
        }
        assert_eq!((got(&app), picked(&app)), (want.to_vec(), vec![2.0, 3.0]), "by the button: {button}");
        // (and it says how many went, by the command after how many moved - #1908; nothing when none did)
        assert!(app.status.ends_with("a note landed on another one and was removed"), "{button}: {}", app.status);
        assert!(button || app.status.starts_with("Moved 3 notes onto C"), "{}", app.status);
        app.status.clear();
        app.snap_notes_to_scale();
        assert!(!app.status.contains("removed"), "{}", app.status);
    }
}

/// A note that sounds takes the place of a switched-off one it lands on - Fit to Scale by the button and
/// as a command, and Add Interval - and isn't taken away for it; a switched-off one never takes that of
/// one that sounds (#1836).
#[test]
fn a_switched_off_note_makes_way() {
    let off = |pitch: u8, start: f64| Note { off: true, vel: 50, ..note(pitch, start, 1.0) };
    for what in ["the button", "the command", "Add Interval"] {
        let mut c = Clip::midi("c", [200, 90, 40], 4.0);
        // (C and C sharp: the C switched off at 0, the C sharp at 1, both at 2)
        c.notes = if what == "Add Interval" {
            vec![off(72, 0.0), note(60, 0.0, 1.0), note(72, 1.0, 1.0), off(60, 1.0), off(72, 2.0), off(60, 2.0), note(60, 3.0, 1.0)]
        } else {
            vec![off(60, 0.0), note(61, 0.0, 1.0), note(60, 1.0, 1.0), off(61, 1.0), off(60, 2.0), off(61, 2.0), note(61, 3.0, 1.0)]
        };
        let (mut app, mut h) = editor(c);
        (app.song.key, app.song.scale) = (0, 0);
        app.sel.set_notes(vec![1, 3, 5, 6]);
        match what {
            "the button" => h.click_id(Id::new("cp_fit"), false, &mut |ui: &mut egui::Ui| {
                app.detail_view(ui);
                app.run_later();
            }),
            "the command" => app.snap_notes_to_scale(),
            _ => {
                let clip = app.clip_mut(ClipSel::Slot(0, 0)).unwrap();
                crate::clippanel::add_interval(&mut clip.notes, &[1, 3, 5, 6], 12);
            }
        }
        let high = if what == "Add Interval" { 72 } else { 60 };
        let mut got: Vec<(f64, bool)> = slot(&app).notes.iter().filter(|n| n.pitch == high).map(|n| (n.start, n.off)).collect();
        got.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(got, [(0.0, false), (1.0, false), (2.0, true), (3.0, false)], "{what}: {:?}", slot(&app).notes);
        if what != "Add Interval" {
            let picked: Vec<(u8, f64)> = app.sel.notes().iter().map(|&i| (slot(&app).notes[i].pitch, slot(&app).notes[i].start)).collect();
            assert_eq!(picked, [(60, 0.0), (60, 3.0)], "{what}: the picked notes that are left");
        }
    }
}

/// The End field pulled down on a clip shorter than it would let one be leaves it as it is: half a beat
/// became a whole one (#1638).
#[test]
fn a_short_clips_end_never_grows_downwards() {
    for looping in [true, false] {
        let mut c = Clip::midi("short", [200, 90, 40], 0.5);
        c.looping = looping;
        (c.loop_start, c.start_marker) = (0.0, if looping { 0.0 } else { 0.4 });
        c.notes = vec![note(60, 0.0, 0.25)];
        let (mut app, mut h) = editor(c);
        let end = crate::model::clip_end(slot(&app));
        let at = h.rect_of(Id::new("cp_end")).expect("the End field").center();
        h.drag(at, at + vec2(0.0, 40.0), &mut |ui: &mut egui::Ui| app.detail_view(ui));
        assert_eq!(crate::model::clip_end(slot(&app)), end, "down, looping {looping}");
        h.drag(at, at - vec2(0.0, 40.0), &mut |ui: &mut egui::Ui| app.detail_view(ui));
        assert!(crate::model::clip_end(slot(&app)) > end, "and up, looping {looping}");
    }
}

/// A right-click in the velocity lane leaves the notes under it alone; the main button sets them (#1718).
#[test]
fn a_right_click_sets_no_velocity() {
    let mut c = Clip::midi("c", [200, 90, 40], 4.0);
    c.notes = vec![note(60, 1.0, 0.5)];
    for (chance, secondary, set) in [(false, true, false), (false, false, true), (true, true, false), (true, false, true)] {
        let (mut app, mut h) = editor(c.clone());
        app.pr_lane_chance = chance;
        edit(&mut app, &mut h, vec![]);
        let lane = h.rect_of(Id::new("pr_vel")).expect("the lane");
        let at = pos2(h.rect_of(Id::new(("note", 0usize))).expect("the note").left() + 1.0, lane.bottom() - lane.height() * 0.3);
        h.click(at, secondary, &mut |ui: &mut egui::Ui| {
            app.detail_view(ui);
            app.run_later();
        });
        let n = &slot(&app).notes[0];
        assert_eq!((n.vel, n.prob) != (100, 1.0), set, "chance {chance}, right {secondary}: {} {}", n.vel, n.prob);
    }
}

/// Draw Mode painted across a note puts none on top of it - also beside a short one in the same step,
/// and when the note in hand is moved to its row (#1719).
#[test]
fn drawing_over_a_note_doubles_nothing() {
    let mut c = Clip::midi("c", [200, 90, 40], 4.0);
    c.notes = vec![note(60, 1.0, 0.25), note(62, 0.5, 0.25), note(60, 2.0, 0.1), note(62, 2.5, 0.25)];
    let (mut app, mut h) = editor(c);
    app.draw_mode = true;
    edit(&mut app, &mut h, vec![]);
    let (n, above) = (h.rect_of(Id::new(("note", 0usize))).expect("the note"), h.rect_of(Id::new(("note", 1usize))).expect("the other"));
    let step = (n.left() - above.left()) / 2.0;
    let at = |beat: f32, y: f32| pos2(n.left() + (beat - 1.0) * 4.0 * step, y);
    let (row, up) = (n.center().y, above.center().y);
    let mut moves = |app: &mut App, path: &[egui::Pos2]| {
        edit(app, &mut h, vec![Event::PointerMoved(path[0])]);
        edit(app, &mut h, vec![button(path[0], true)]);
        for p in path {
            edit(app, &mut h, vec![Event::PointerMoved(*p)]);
        }
        edit(app, &mut h, vec![button(path[path.len() - 1], false)]);
        edit(app, &mut h, vec![]);
    };
    // painted from 0.5 (up to the other's row and back) across the note to 1.5
    moves(&mut app, &[at(0.6, row), at(0.6, up), at(0.6, row), at(0.9, row), at(1.1, row), at(1.4, row), at(1.6, row)]);
    // and pressed beside the short one, in its step
    moves(&mut app, &[at(2.2, row)]);
    // and one drawn under another, taken up to its row and let go there
    moves(&mut app, &[at(2.6, row), at(2.6, up)]);
    let mut got: Vec<(u8, f64)> = slot(&app).notes.iter().map(|n| (n.pitch, n.start)).collect();
    got.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    assert_eq!(got, [(60, 0.5), (62, 0.5), (60, 0.75), (60, 1.0), (60, 1.25), (60, 1.5), (60, 2.0), (60, 2.5), (62, 2.5)]);
}

/// A double-click in a step that has a note of that pitch adds none on top of it, wherever in the step it is
/// (#1818); in an empty one, or on another row, it does.
#[test]
fn a_double_click_doubles_no_note() {
    let mut c = Clip::midi("c", [200, 90, 40], 4.0);
    c.notes = vec![note(60, 1.0, 0.1), note(62, 0.5, 0.25)];
    let (mut app, mut h) = editor(c);
    let (n, above) = (h.rect_of(Id::new(("note", 0usize))).expect("the note"), h.rect_of(Id::new(("note", 1usize))).expect("the other"));
    // (from beat 1 to the other's 0.5)
    let beat = (n.left() - above.left()) * 2.0;
    let twice = |app: &mut App, h: &mut Harness, at: egui::Pos2| {
        edit(app, h, vec![Event::PointerMoved(at)]);
        for down in [true, false, true, false] {
            edit(app, h, vec![button(at, down)]);
        }
        // (the next pair is a double-click of its own)
        for _ in 0..40 {
            edit(app, h, vec![]);
        }
    };
    let at = |b: f32, y: f32| pos2(n.left() + (b - 1.0) * beat, y);
    twice(&mut app, &mut h, at(1.2, n.center().y));
    assert_eq!(slot(&app).notes.len(), 2, "beside the short one, in its step");
    twice(&mut app, &mut h, at(1.2, above.center().y));
    twice(&mut app, &mut h, at(1.3, n.center().y));
    let got: Vec<(u8, f64)> = slot(&app).notes.iter().map(|n| (n.pitch, n.start)).collect();
    assert_eq!(got, [(60, 1.0), (62, 0.5), (62, 1.0), (60, 1.25)]);
    // the tail of the note before the step, and one switched off in it, don't keep a note out (#1897)
    for draw in [false, true] {
        let mut c = Clip::midi("c", [200, 90, 40], 4.0);
        c.notes = vec![note(60, 1.0, 0.27), note(62, 0.5, 0.25), Note { off: true, ..note(60, 2.0, 0.05) }, note(60, 2.7, 0.35)];
        let (mut app, mut h) = editor(c);
        app.draw_mode = draw;
        let mut want = vec![(60, 2.0), (60, 1.25)];
        for b in [2.15, 1.4] {
            if draw {
                for ev in [Event::PointerMoved(at(b, n.center().y)), button(at(b, n.center().y), true), button(at(b, n.center().y), false)] {
                    edit(&mut app, &mut h, vec![ev]);
                }
            } else {
                twice(&mut app, &mut h, at(b, n.center().y));
            }
        }
        // (drawn back from the step after over the one the last note's tail is in, which has room, to where
        // that note lies)
        if draw {
            for ev in [Event::PointerMoved(at(3.3, n.center().y)), button(at(3.3, n.center().y), true), Event::PointerMoved(at(2.9, n.center().y)), button(at(2.9, n.center().y), false)] {
                edit(&mut app, &mut h, vec![ev]);
            }
            want.extend([(60, 3.25), (60, 3.0)]);
        }
        let got: Vec<(u8, f64)> = slot(&app).notes.iter().skip(4).map(|n| (n.pitch, n.start)).collect();
        assert_eq!(got, want, "drawn: {draw}");
    }
}

/// Automation Mode is off when the only track whose lane showed is deleted - its menu row too - and one
/// press shows the lanes; Undo brings the deleted one's back (#1810).
#[test]
fn a_deleted_tracks_lane_keeps_no_automation_mode() {
    let mut app = app();
    app.view = View::Arrange;
    let uid = app.song.tracks[1].uid;
    app.run_command(&egui::Context::default(), "view.automation_mode");
    assert!(app.automation_mode() && app.song.tracks.iter().all(|t| app.auto_show.contains(&t.uid)));
    app.run_command(&egui::Context::default(), "view.automation_mode");
    assert!(!app.automation_mode());
    app.auto_show.insert(uid);
    assert!(app.automation_mode());
    app.delete_track(TrackRef::Track(1));
    app.finish_edit();
    assert!(!app.automation_mode(), "no lane in sight");
    app.undo();
    assert!(app.automation_mode() && app.auto_show.contains(&uid), "its lane is back with it");
    app.redo();
    app.run_command(&egui::Context::default(), "view.automation_mode");
    assert!(app.song.tracks.iter().all(|t| app.auto_show.contains(&t.uid)), "one press");
}

/// The MIDI Mappings window finds a controller plugged in since with its own button, the Set open (#1640).
#[test]
fn the_mappings_window_looks_again_itself() {
    let mut app = app();
    app.midi_map_mode = true;
    app.midi_held.insert((0, 60));
    let mut h = Harness::new(1400.0, 900.0);
    let mut view = |ui: &mut egui::Ui| app.windows(ui.ctx());
    for _ in 0..3 {
        h.frame(vec![], &mut view);
    }
    assert!(!h.labels().iter().any(|t| t.contains("restart")), "{:?}", h.labels());
    assert!(h.click_label("Rescan MIDI Inputs", &mut view), "{:?}", h.labels());
    drop(view);
    assert!(app.midi_held.is_empty(), "looked again");
}

/// Settings say that a new Autosaves folder is used from the next start, and where autosaves go until
/// then; with nothing changed there is no such line (#1639).
#[test]
fn a_new_autosaves_folder_waits_for_the_next_start() {
    let old = crate::test_dir::TestDir::new("autosaves-1639");
    for (dir, changed) in [(crate::prefs::autosave_dir(), false), (old.to_path_buf(), true)] {
        let store = craft_platform::autosave::RecoveryStore::open(dir).unwrap();
        let mut app = app();
        app.recovery = Some(Arc::new(store));
        (app.show_prefs, app.prefs_tab) = (true, 2);
        let mut h = Harness::new(1400.0, 1200.0);
        for _ in 0..3 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.prefs_window(ui.ctx()));
        }
        let said = h.painted.iter().find(|t| t.contains("from the next start of AbleCraft"));
        // (with nothing changed, no such line at all: the case had no folder to go by - #1832)
        assert_eq!((said.is_some(), said.is_some_and(|t| t.contains(&*old.to_string_lossy()))), (changed, changed), "{said:?} {:?}", h.painted);
    }
}

/// "1 minute ago", "2 hours ago": one of a unit is said as one (#1643).
#[test]
fn one_minute_is_one_minute() {
    for (secs, want) in [(90, "1 minute"), (30, "0 minutes"), (130, "2 minutes"), (3_700, "1 hour"), (7_300, "2 hours"), (86_400 * 2 + 60, "2 days")] {
        let mut app = app();
        let meta = craft_platform::autosave::RecoveryMeta { name: "Song".into(), original: None, extension: "ablecraft".into(), revision: 1, protected: false };
        app.recover = Some(craft_platform::autosave::RecoveryEntry { key: "doc".into(), meta, saved: std::time::SystemTime::now() - std::time::Duration::from_secs(secs), path: "nowhere/doc.ablecraft".into() });
        let mut h = Harness::new(1400.0, 900.0);
        for _ in 0..3 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.windows(ui.ctx()));
        }
        assert!(h.shows(&format!("Autosaved {want} ago.")), "{want}: {:?}", h.painted);
    }
}

/// "MIDI Note Editor" and its two neighbours open the Clip View on their editor, from the menu and by
/// their commands, with the Device View up or the whole panel closed (#1650).
#[test]
fn the_editors_commands_open_the_clip_view() {
    for (tab, id, row) in [(0u8, "view.clip_notes", "MIDI Note Editor"), (1, "view.clip_envelopes", "Envelope Editor"), (2, "view.clip_expression", "Expression Editor")] {
        for (menu, open) in [(false, true), (false, false), (true, true), (true, false)] {
            let mut app = app();
            app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
            (app.detail, app.show_detail, app.clip_tab) = (DetailMode::Devices, open, (tab + 1) % 3);
            if menu {
                let mut h = Harness::new(1400.0, 1000.0);
                let mut view = |ui: &mut egui::Ui| app.menu_bar(ui);
                h.frame(vec![], &mut view);
                h.frame(vec![], &mut view);
                assert!(h.click_label("View", &mut view) && h.click_label(row, &mut view), "{row}: {:?}", h.labels());
            } else {
                run(&mut app, id);
            }
            assert!(app.clip_tab == tab && app.detail == DetailMode::Clip && app.show_detail, "{row}, from the menu: {menu}, panel open: {open}");
        }
    }
}

/// One touchpad swipe of many small steps turns a list as far as it goes: 20 steps of 6 points are
/// three rows, in a rack's chains and in a kit's (#1645).
#[test]
fn a_swipe_scrolls_by_its_length() {
    let rows = |kit: bool| {
        let mut app = app();
        let d = if kit {
            let mut d = app.song.device("drum_kit").unwrap();
            d.pads = (0..40).map(|k| Some(AudioRef { path: format!("pad{k}.wav"), data: None })).collect();
            (d.show_chains, d.sel_pad) = (true, 0);
            d
        } else {
            let mut d = app.song.device("rack").unwrap();
            d.chains = (0..30).map(|k| crate::model::Chain { name: format!("Chain {k}"), ..Default::default() }).collect();
            d
        };
        let id = |uid: u64, k: usize| if kit { Id::new(("kitchain", uid, k)) } else { Id::new(("rk_ch", uid, k)) };
        let uid = d.uid;
        let mut h = shown_devices(&mut app, if kit { 0 } else { 1 }, vec![d], 300.0);
        let first = |h: &Harness| (0..40).find(|&k| h.rect_of(id(uid, k)).is_some());
        assert_eq!(first(&h), Some(0), "kit {kit}");
        let over = h.rect_of(id(uid, 2)).expect("the third row").center();
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.frame(vec![Event::PointerMoved(over)], &mut view);
        for _ in 0..20 {
            h.frame(vec![wheel(-6.0)], &mut view);
        }
        h.frame(vec![], &mut view);
        first(&h)
    };
    assert_eq!((rows(false), rows(true)), (Some(3), Some(3)));
}

/// What a screen reader says of a control is what it shows: a pad by its sound, a chain, a tab, a
/// scene and a track header by their names - not "Pad", "Chain" and "Tab" for each (#1646).
#[test]
fn controls_are_called_what_they_show() {
    let says = |h: &Harness, all: &[&str], what: &str| {
        for l in all {
            assert!(h.labels().iter().any(|x| x.trim() == *l), "{what}: no {l}: {:?}", h.labels());
        }
        // (nor by what each row, track or clip has one of - #1746)
        for l in ["Chain Activator", "Chain Solo", "Section Title", "Section Fold", "Choke", "Fold Group", "Automation Chooser", "Track Stop", "Clip Stop", "Clip Record", "Clip Launch Button", "Track Activator", "Peak Level", "Pan Centre", "Show/Hide Take Lanes", "Chain Mixer Fold Button", "Group Slot Launch Button", "Back to Arrangement:"] {
            assert!(h.find_all(l).is_empty(), "{what}: {} called only {l}", h.find_all(l).len());
        }
        for l in ["Pad", "Pad Button", "Pad Mute or Solo", "Kit", "Device", "Effect", "Effect On", "Tab", "Fold", "Clip Section", "Scene", "Track Header", "Variation"] {
            let n = h.find_all(l).len();
            assert!(n == 0 || (n == 1 && l == "Fold"), "{what}: {n} called only {l}");
        }
    };
    let mut app = app();
    let mut kit = app.song.device("drum_kit").unwrap();
    // (C1 is the 37th key)
    kit.pads = vec![None; 40];
    kit.pads[36] = Some(AudioRef { path: "Deep Kick.wav".into(), data: None });
    (kit.show_chains, kit.sel_pad) = (true, 36);
    let h = shown_devices(&mut app, 0, vec![kit], 420.0);
    says(&h, &["Deep Kick (C1)", "Choke Deep Kick (C1)", "Mute Deep Kick (C1)", "Solo Deep Kick (C1)", "Empty Pad (C#1)"], "the kit");
    let drums = app.song.device("drum_synth").unwrap();
    let h = shown_devices(&mut app, 0, vec![drums], 420.0);
    says(&h, &["Kick", "Snare"], "the drum synth");
    let mut rack = app.song.device("rack").unwrap();
    let mut inner = app.song.device("room_reverb").unwrap();
    inner.preset = "Long Hall".into();
    rack.chains = vec![crate::model::Chain { name: "Wide Pad".into(), devices: vec![inner], ..Default::default() }, crate::model::Chain { name: "Low".into(), ..Default::default() }];
    let h = shown_devices(&mut app, 1, vec![rack], 420.0);
    says(&h, &["Wide Pad", "Long Hall", "Long Hall On", "Chain Activator: Wide Pad", "Chain Solo: Wide Pad", "Chain Activator: Low", "Chain Solo: Low"], "the rack");
    let mut c = Clip::midi("c", [200, 90, 40], 4.0);
    c.notes = vec![note(60, 1.0, 0.5)];
    let (mut app, h) = editor(c);
    says(&h, &["Launch", "Pitch", "Transform", "Generate", "Vel", "Chance", "Fold to Scale"], "the clip view");
    app.song.scenes[1].name = "Chorus".into();
    app.song.tracks[0].name = "Lead".into();
    let g = app.song.group_tracks(&[1]).expect("a group");
    app.song.tracks[g].name = "Band".into();
    app.finish_edit();
    app.show_mixer = true;
    let mut h = Harness::new(1400.0, 800.0);
    for _ in 0..2 {
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.session_view(ui));
    }
    says(&h, &["Scene Chorus", "Launch scene Chorus", "Clip Launch Button: c", "Track Stop: Lead, scene 4", "Clip Stop: Lead", "Track Activator: Lead", "Fold Group: Band"], "the Session View");
    app.auto_show.insert(app.song.tracks[0].uid);
    for _ in 0..2 {
        app.show_mixer = false;
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
    }
    says(&h, &["Automation Chooser: Lead", "Track Header: Lead", "Fold Track: Lead", "Fold Group: Band", "Track Header: Main"], "the Arrangement");
    // with a track armed, a rack of instruments on it, its take lanes, a clip in the group's track, and a
    // track that plays a session clip in place of the arrangement (#1912)
    let member = (0..app.song.tracks.len()).find(|&k| app.song.tracks[k].group.is_some()).expect("the group's track");
    app.song.tracks[member].name = "Bass".into();
    app.song.tracks[member].slots[1] = Some(Clip::midi("c2", [200, 90, 40], 4.0));
    let synth = app.song.device("subtractive_synth").unwrap();
    let mut rack = app.song.device("rack").unwrap();
    rack.chains = vec![crate::model::Chain { name: "Wide".into(), devices: vec![synth], ..Default::default() }];
    app.song.tracks[0].devices = vec![rack];
    app.song.tracks[0].arm = true;
    app.lane_h.insert(app.song.tracks[0].uid, 200.0);
    app.song.tracks[0].arrangement = vec![crate::model::ArrClip::new(0.0, 4.0, Clip::midi("a", [200, 90, 40], 4.0))];
    app.song.tracks[0].new_take_lane();
    app.song.fix();
    app.changed();
    app.finish_edit();
    let lead = app.song.tracks[0].uid;
    app.rv.tracks.insert(lead, crate::app::TrackView { arr_off: true, ..Default::default() });
    let mut h = Harness::new(1800.0, 1200.0);
    for _ in 0..2 {
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.session_view(ui));
    }
    says(&h, &["Clip Record: Lead, scene 4", "Chain Mixer Fold Button: Lead", "Group Slot Launch Button: Band, scene 2"], "the Session View, armed");
    for _ in 0..2 {
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
    }
    says(&h, &["Back to Arrangement: Lead", "Show/Hide Take Lanes: Lead"], "the Arrangement, with takes");
}

/// No two controls of the Session and Arrangement Views share a name, with every part of the mixer shown:
/// what each track, return or chain has one of says whose it is (#1907).
#[test]
fn no_two_controls_of_the_views_share_a_name() {
    let mut app = app();
    while app.song.tracks.len() < 4 {
        let n = app.song.tracks.len();
        app.song.add_track(if n == 3 { crate::model::TrackKind::Audio } else { crate::model::TrackKind::Midi }, n);
    }
    while app.song.returns.len() < 2 {
        app.song.add_return();
    }
    for (t, name) in app.song.tracks.iter_mut().zip(["Lead", "Drums", "Bass", "Voice"]) {
        t.name = name.into();
    }
    let mut rack = app.song.device("rack").unwrap();
    let synth = app.song.device("subtractive_synth").unwrap();
    rack.chains = ["Wide", "Low"].map(|n| crate::model::Chain { name: n.into(), devices: vec![synth.clone()], ..Default::default() }).into();
    rack.show_chains = true;
    app.song.tracks[1].devices = vec![rack];
    app.song.fix();
    app.changed();
    app.finish_edit();
    (app.show_mixer, app.show_xfader, app.show_sends, app.show_io) = (true, true, true, true);
    app.song.tracks[1].chains_open = true;
    app.auto_show.insert(app.song.tracks[0].uid);
    for view in [View::Session, View::Arrange] {
        app.view = view;
        let what = if view == View::Session { "the Session View" } else { "the Arrangement" };
        // (shown under the Arrangement too, the mixer has the same controls of the same tracks a second time)
        app.show_mixer = view == View::Session;
        let mut h = Harness::new(2200.0, 1600.0);
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| if view == View::Session { app.session_view(ui) } else { app.arrange_view(ui) });
        }
        let mut n = std::collections::BTreeMap::new();
        h.labels().iter().for_each(|l| *n.entry(l.trim().to_string()).or_insert(0) += 1);
        let twice: Vec<_> = n.iter().filter(|(_, k)| **k > 1).collect();
        assert!(twice.is_empty(), "{what}: {twice:?}");
        for l in ["Solo: Lead", "Solo: Voice", "Arm: Voice"] {
            assert!(n.contains_key(l), "{what}: no {l}: {n:?}");
        }
        let own: &[&str] = if view == View::Session { &["Volume: Voice", "Level: Voice", "Track Pan: Voice", "Track Stop: Bass, scene 2", "Send A: Voice", "Send B: Voice", "Crossfade A: Bass", "Monitor Auto: Bass", "Chain Volume: Low", "Chain Solo: Wide"] } else { &["Track Activator: Bass", "Automation Lane: Lead", "Level: Voice", "Send A Post"] };
        for l in own {
            assert!(n.contains_key(*l), "{what}: no {l}: {n:?}");
        }
    }
}

/// On a Mac every text that names keys names the Mac's: the browser's empty search field, Help's lessons
/// and its list of keys, the assistant's Settings and question, a script's words, and the Info View's text
/// of the control under the pointer. Elsewhere they say Ctrl (#1904, #1911).
#[test]
fn on_a_mac_the_texts_name_its_keys() {
    use crate::commands::as_on_a_mac;
    let texts = |mac: bool| {
        let mut app = app();
        let mut all = vec![];
        let mut draw = |app: &mut App, view: &mut dyn FnMut(&mut App, &mut egui::Ui), at: Option<egui::Pos2>| {
            let mut h = Harness::new(1400.0, 1400.0);
            let mut frames = || {
                for k in 0..40 {
                    // (down to the end of what scrolls, every line read on the way)
                    let ev = if k < 3 || at.is_some() { at.map(Event::PointerMoved) } else if k == 3 { Some(Event::PointerMoved(h.area.center())) } else { Some(wheel(-250.0)) };
                    h.frame(ev.into_iter().collect(), &mut |ui: &mut egui::Ui| view(app, ui));
                    all.extend(h.painted.iter().cloned());
                }
            };
            if mac { as_on_a_mac(frames) } else { frames() }
        };
        draw(&mut app, &mut |app, ui| app.browser(ui), None);
        app.prefs.mcp_level = 2;
        draw(&mut app, &mut |app, ui| { app.mcp_prefs(ui); }, None);
        app.show_shortcuts = true;
        draw(&mut app, &mut |app, ui| app.windows(ui.ctx()), None);
        app.show_shortcuts = false;
        // the Arrangement's lane says how its wheel zooms, in the Info View
        app.view = View::Arrange;
        draw(&mut app, &mut |app, ui| app.arrange_view(ui), None);
        let lane = app.drop_zones.iter().find(|(_, t)| matches!(t, DropTarget::ArrLane(0, _))).expect("the lane").0;
        draw(&mut app, &mut |app, ui| app.arrange_view(ui), Some(pos2(lane.right() - 30.0, lane.center().y)));
        all.push(app.info.clone().expect("the lane's text").1);
        all.join("\n")
    };
    let (mac, here) = (texts(true), texts(false));
    for (ours, theirs) in [("Search (Ctrl + F)", "Search (\u{2318}F)"), ("undone with Ctrl+Z.", "undone with \u{2318}Z."), ("Ctrl+arrows", "\u{2318}arrows"), ("Ctrl+Wheel or Alt+Wheel", "\u{2318}Wheel or \u{2325}Wheel"), ("Ctrl+wheel zooms", "\u{2318}wheel zooms")] {
        assert!(mac.contains(theirs), "no {theirs} in {mac}");
        if !cfg!(target_os = "macos") {
            assert!(here.contains(ours), "no {ours} in {here}");
        }
    }
    assert!(!mac.contains("Ctrl"), "{}", mac.lines().filter(|l| l.contains("Ctrl")).collect::<Vec<_>>().join("\n"));
}

/// The Crossfade buttons of a strip are called by the side each gives the track to (#1723).
#[test]
fn the_crossfade_buttons_say_their_side() {
    let mut app = app();
    (app.view, app.show_xfader, app.show_mixer) = (View::Session, true, true);
    let name = app.song.tracks[0].name.clone();
    let mut h = Harness::new(1400.0, 900.0);
    let mut view = |ui: &mut egui::Ui| app.session_view(ui);
    h.frame(vec![], &mut view);
    h.frame(vec![], &mut view);
    let (a, b) = (h.find_all(&format!("Crossfade A: {name}")), h.find_all(&format!("Crossfade B: {name}")));
    assert!(!a.is_empty() && a.len() == b.len(), "{} {}", a.len(), b.len());
    h.click(b[0].center(), false, &mut view);
    drop(view);
    assert_eq!(app.song.tracks[0].xfade, 2);
}

/// A dynamics device's curve is what it makes of a steady level - with Expand, Limit and the gate's
/// Range as they are set (#1648).
#[test]
fn a_dynamics_curve_is_what_the_device_does() {
    let cases: &[(&str, &[(&str, f32)])] = &[
        ("compressor", &[("threshold", -30.0), ("ratio", 4.0), ("knee", 0.0)]),
        ("compressor", &[("threshold", -30.0), ("ratio", 4.0), ("knee", 12.0)]),
        ("compressor", &[("threshold", -30.0), ("ratio", 2.0), ("knee", 0.0), ("expand", 1.0)]),
        ("compressor", &[("threshold", -30.0), ("ratio", 2.0), ("knee", 0.0), ("limiter", 1.0)]),
        ("compressor", &[("threshold", -30.0), ("ratio", 2.0), ("knee", 0.0), ("limiter", 1.0), ("expand", 1.0)]),
        ("expander_gate", &[("threshold", -20.0), ("ratio", 2.0), ("range", 12.0)]),
        ("expander_gate", &[("threshold", -20.0), ("ratio", 100.0), ("range", 20.0)]),
        ("maximizer", &[("threshold", -20.0), ("ceiling", -6.0)]),
        ("de_esser", &[("freq", 2000.0), ("threshold", -30.0), ("range", 10.0)]),
    ];
    for (kind, set) in cases {
        let mut app = app();
        let mut d = app.song.device(kind).unwrap();
        for (id, v) in *set {
            d.set(id, *v);
        }
        let uid = d.uid;
        let h = shown_devices(&mut app, 1, vec![d.clone()], 420.0);
        let sq = h.rect_of(Id::new(("dynh", uid))).expect("the curve");
        let curve = h.paths.iter().find(|p| p.len() == 61 && p.iter().all(|q| sq.expand(60.0).contains(*q))).expect("its line");
        for level in [-50.0f32, -36.0, -27.0, -12.0, -4.0] {
            let mut p = super::picks_tests::plugin_of(&d);
            // (up and down every sample pair: its peak, its average and what is above Freq are its level)
            let a = soundcraft_dsp::db_to_gain(level);
            let mut out = 0.0f32;
            for k in 0..200 {
                let x: Vec<f32> = (0..480).map(|i| if i / 2 % 2 == 0 { a } else { -a }).collect();
                let mut io = vec![x.clone(), x];
                p.process(&mut io, 480);
                if k >= 190 {
                    out = out.max((io[0].iter().map(|v| v * v).sum::<f32>() / 480.0).sqrt());
                }
            }
            let heard = (20.0 * out.max(1e-9).log10()).max(-60.0);
            let at = curve[(level + 60.0) as usize];
            let drawn = (sq.bottom() - at.y) / sq.height() * 60.0 - 60.0;
            assert!((heard - drawn).abs() < 1.5, "{kind} {set:?}: {level} dB in, {heard} heard, {drawn} drawn");
        }
    }
}

/// The Tempo Echo's picture shows its repeats where they are heard: with Ping Pong one side after the
/// other, each by its own time (#1649).
#[test]
fn the_echos_repeats_are_drawn_where_they_are_heard() {
    for (l, r, pp) in [(200.0f32, 320.0f32, 1.0f32), (200.0, 320.0, 0.0), (300.0, 120.0, 1.0)] {
        let mut app = app();
        let mut d = app.song.device("tempo_echo").unwrap();
        for (id, v) in [("sync", 0.0), ("time_l", l), ("time_r", r), ("link", 0.0), ("feedback", 70.0), ("ping_pong", pp), ("hp", 20.0), ("lp", 20_000.0), ("mod", 0.0), ("width", 100.0), ("mix", 100.0)] {
            d.set(id, v);
        }
        let mut p = super::picks_tests::plugin_of(&d);
        let span = l.max(r) * 6.0;
        // one click, and how loud each 10 ms after it is on each side
        let mut heard = [vec![], vec![]];
        for k in 0..(span / 10.0) as usize {
            let mut io = vec![vec![0.0; 480]; 2];
            if k == 0 {
                (io[0][0], io[1][0]) = (1.0, 1.0);
            }
            p.process(&mut io, 480);
            for s in 0..2 {
                heard[s].push(io[s].iter().map(|v| v * v).sum::<f32>().sqrt());
            }
        }
        let h = shown_devices(&mut app, 1, vec![d], 420.0);
        // (each side's ground line, from the click to the picture's end, and the bars on it)
        let bars = |side: usize| -> Vec<(f32, f32)> {
            let text = ["L", "R"][side];
            let name = h.placed.iter().find(|t| t.0 == text && h.lines.iter().any(|(l, _)| l[0].y == l[1].y && l[0].x - t.1.left() > 5.0 && l[0].x - t.1.left() < 15.0 && l[0].y > t.1.top())).expect("the side").1;
            let ground = h.lines.iter().map(|l| l.0).filter(|l| l[0].y == l[1].y && l[1].x - l[0].x > 60.0 && l[0].x - name.left() > 5.0 && l[0].x - name.left() < 15.0 && l[0].y > name.center().y).min_by(|a, b| a[0].y.total_cmp(&b[0].y)).expect("the ground");
            let wide = ground[1].x - ground[0].x - 2.0;
            let mut v: Vec<(f32, f32)> = h.lines.iter().map(|l| l.0).filter(|l| l[0].x == l[1].x && l[0].y == ground[0].y && l[0].x >= ground[0].x).map(|l| ((l[0].x - ground[0].x) / wide * span, l[0].y - l[1].y)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        };
        let drawn = [bars(0), bars(1)];
        let (top, tall) = (heard.iter().flatten().copied().fold(0.0, f32::max), drawn.iter().flatten().map(|b| b.1).fold(0.0, f32::max));
        for s in 0..2 {
            // the repeats heard (those in two neighbouring 10 ms are one)
            let mut real: Vec<(f32, f32)> = vec![];
            for (k, v) in heard[s].iter().enumerate().filter(|(_, v)| **v > top * 0.05) {
                match real.last_mut().filter(|r| k as f32 * 10.0 - r.0 < 15.0) {
                    Some(r) => r.1 = r.1.max(*v),
                    None => real.push((k as f32 * 10.0, *v)),
                }
            }
            let near: Vec<(f32, f32)> = drawn[s].iter().copied().filter(|b| b.1 > tall * 0.05 && b.0 < span - 15.0).collect();
            let real: Vec<(f32, f32)> = real.into_iter().filter(|b| b.0 < span - 15.0).collect();
            assert_eq!(real.len(), near.len(), "{l} {r} {pp}, side {s}: heard {real:?}, drawn {near:?}");
            for (a, b) in real.iter().zip(&near) {
                assert!((a.0 - b.0).abs() < 16.0 && (a.1 / top - b.1 / tall).abs() < 0.15, "{l} {r} {pp}, side {s}: heard {real:?}, drawn {near:?}");
            }
        }
    }
}

/// Capture MIDI keeps the two notes of one pitch held on two channels, each from its own start to its
/// own end (#1713).
#[test]
fn a_captured_pitch_on_two_channels_is_two_notes() {
    let mut app = app();
    let now = |s: f64| TEST_IDLE_SECS.with(|t| t.set(Some(5_000.0 + s)));
    for (s, ch, on) in [(0.0, 0, true), (0.5, 1, true), (1.0, 0, false), (2.0, 1, false)] {
        now(s);
        app.live_key((0, ch, 60), on, 100 - ch * 20, &[]);
    }
    app.sel.set_track(TrackRef::Track(0));
    run(&mut app, "create.capture_midi");
    TEST_IDLE_SECS.with(|t| t.set(None));
    let Some(ClipSel::Slot(0, s)) = app.sel.clip() else { panic!("{}", app.status) };
    let c = app.song.tracks[0].slots[s].as_ref().unwrap();
    let first = c.notes[0].start;
    let got: Vec<(u8, f64, f64, u8)> = c.notes.iter().map(|n| (n.pitch, ((n.start - first) * 100.0).round() / 100.0, (n.len * 100.0).round() / 100.0, n.vel)).collect();
    assert_eq!(got, [(60, 0.0, 2.0, 100), (60, 1.0, 3.0, 80)]);
}

/// A plug-in added inside a rack opens its window as one on the track does; one gone again by then
/// opens nothing (#1714).
#[test]
fn a_plug_in_in_a_rack_opens_its_window() {
    for (here, want) in [(true, true), (false, false)] {
        let mut app = app();
        let inner = app.song.device("room_reverb").unwrap();
        let uid = inner.uid;
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { devices: if here { vec![inner] } else { vec![] }, ..Default::default() }];
        app.song.tracks[1].devices = vec![rack];
        app.changed();
        app.finish_edit();
        app.toast = None;
        app.plugin_open_queue = vec![(uid, "Inner".into())];
        let mut frame = eframe::Frame::_new_kittest();
        let mut h = Harness::new(1200.0, 800.0);
        let mut said = false;
        for _ in 0..4 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame));
            // (a built-in device has none: that it was looked for is what can be seen here)
            said |= app.toast.as_ref().is_some_and(|t| t.0.starts_with("Inner: this plug-in has no editor"));
        }
        assert!(app.plugin_open_queue.is_empty());
        assert_eq!(said, want, "in the rack: {here}");
    }
}

/// Hot-Swap stays on its device when a track before it goes: the next preset still replaces that one,
/// on its track (#1717).
#[test]
fn hot_swap_follows_its_device() {
    for gone in [0usize, 1] {
        let mut app = app();
        app.song.add_track(TrackKind::Audio, 2);
        app.song.tracks[2].name = "Third".into();
        let old = app.song.device("room_reverb").unwrap();
        app.hot_swap = Some(old.uid);
        app.song.tracks[2].devices = vec![old];
        app.changed();
        app.finish_edit();
        app.delete_track(TrackRef::Track(gone));
        app.sel.set_track(TrackRef::Track(0));
        app.add_item(&BrowserItem::Effect("chorus"), DropTarget::Chain);
        let kinds = |t: usize| app.song.tracks[t].devices.iter().map(|d| d.kind.as_str()).collect::<Vec<_>>();
        assert_eq!((kinds(0), kinds(1)), (vec![], vec!["chorus"]), "track {gone} deleted");
        assert_eq!((app.sel.track(), app.hot_swap), (TrackRef::Track(1), Some(app.song.tracks[1].devices[0].uid)));
        // its own track gone, it ends
        app.delete_track(TrackRef::Track(1));
        assert_eq!(app.hot_swap, None);
    }
}

/// Insert Scene puts the new scene after the one picked, as the scene's own menu does, and at the end
/// with none picked (#1720).
#[test]
fn insert_scene_goes_after_the_picked_one() {
    for (pick, want) in [(Some(2), 3), (None, 5)] {
        let mut app = app();
        app.song.scenes = (0..5).map(|k| crate::model::Scene::new(format!("s{k}"))).collect();
        app.song.fix();
        let was: Vec<u64> = app.song.scenes.iter().map(|s| s.id).collect();
        app.sel.set_clip(None);
        app.sel_scene = None;
        if let Some(s) = pick {
            app.pick_scene(s);
        }
        run(&mut app, "create.scene");
        let new = app.song.scenes.iter().position(|s| !was.contains(&s.id));
        assert_eq!((app.song.scenes.len(), new), (6, Some(want)), "{pick:?}");
    }
}

/// A rack of MIDI effects keeps its place before the instrument, as its effects would: it can't be moved
/// behind it, is put before it, and goes on no audio track (#1721).
#[test]
fn a_midi_rack_stays_before_the_instrument() {
    let mut app = app();
    let rack = |app: &mut App| {
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { devices: vec![app.song.device("midi_arp").unwrap()], ..Default::default() }];
        rack
    };
    let (synth, verb) = (app.song.device("subtractive_synth").unwrap(), app.song.device("room_reverb").unwrap());
    app.song.tracks[0].devices = vec![synth, verb];
    let r = rack(&mut app);
    app.place_device(r, DropTarget::Track(TrackRef::Track(0)));
    let kinds = |app: &App| app.song.tracks[0].devices.iter().map(|d| d.kind.clone()).collect::<Vec<_>>();
    assert_eq!(kinds(&app), ["rack", "subtractive_synth", "room_reverb"]);
    assert!(crate::detail::can_move(&app.song.tracks[0].devices, 0, 1).is_err());
    assert!(app.song.tracks[0].move_device(0, 1).is_err() && app.song.tracks[0].move_device(0, 2).is_err());
    assert_eq!(kinds(&app), ["rack", "subtractive_synth", "room_reverb"]);
    let r = rack(&mut app);
    app.place_device(r, DropTarget::Track(TrackRef::Track(1)));
    assert!(app.song.tracks[1].devices.is_empty(), "on the audio track: {}", app.status);
    // (a Set saved with one behind its instrument: the others still move, and it comes back)
    app.song.tracks[0].devices.swap(0, 1);
    let more = app.song.device("chorus").unwrap();
    app.song.tracks[0].devices.push(more);
    assert_eq!(app.song.tracks[0].move_device(3, 2), Ok(2));
    assert_eq!(app.song.tracks[0].move_device(1, 0), Ok(0));
    assert_eq!(kinds(&app), ["rack", "subtractive_synth", "chorus", "room_reverb"]);
}

/// Main's automation chooser lists its own Pan under Mixer, above its devices (#1722).
#[test]
fn mains_pan_is_in_the_mixers_list() {
    let mut app = app();
    let d = app.song.device("room_reverb").unwrap();
    app.song.master.devices = vec![d];
    app.changed();
    app.finish_edit();
    let uid = app.song.master.uid;
    app.view = View::Arrange;
    app.auto_show.insert(uid);
    let mut h = Harness::new(1400.0, 800.0);
    let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
    h.click_id(Id::new(("autochoice", uid)), false, &mut view);
    let y = |t: &str| h.placed.iter().filter(|p| p.0 == t).map(|p| p.1.top()).fold(f32::NAN, f32::max);
    let list = [y("Mixer"), y("Song Tempo"), y("Volume"), y("Pan"), y("Devices")];
    assert!(list.windows(2).all(|w| w[0] < w[1]), "{list:?} {:?}", h.painted);
}

/// The picked track's name plate has the theme's selection colour in the Arrangement too (#1724).
#[test]
fn a_picked_header_has_the_themes_colour() {
    let was = crate::theme::current();
    for i in 0..crate::theme::count() {
        let mut app = app();
        crate::theme::set(i);
        app.view = View::Arrange;
        app.sel.set_track(TrackRef::Track(0));
        app.head_sel_at = Some((app.sel.track(), app.sel.clip()));
        let mut h = Harness::new(1400.0, 700.0);
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        }
        let want = crate::theme::sel_or(egui::Color32::from_rgb(176, 221, 235));
        let head = h.rect_of(Id::new(("arrhead", app.song.tracks[0].uid))).expect("the header");
        let plates: Vec<egui::Color32> = h.rects.iter().filter(|(r, _)| r.width() > 20.0 && head.expand(1.0).contains_rect(*r) && (r.top() - head.top()).abs() < 2.0).map(|r| r.1).collect();
        assert!(plates.contains(&want), "theme {i}: {want:?} not in {plates:?}");
    }
    crate::theme::set(was);
}

/// A drag on a clip's edge or on its fade picks the clip's track, as a drag on the clip does (#1725).
#[test]
fn an_edge_drag_picks_the_clips_track() {
    for what in ["arredge", "fade"] {
        let mut app = app();
        app.view = View::Arrange;
        app.sel.set_track(TrackRef::Track(0));
        let uid = app.song.tracks[1].uid;
        let mut h = Harness::new(1400.0, 700.0);
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let id = if what == "fade" { Id::new(("fade", uid, 0usize, true)) } else { Id::new(("arredge", uid, 0usize)) };
        let at = h.rect_of(id).unwrap_or_else(|| panic!("no {what}")).center();
        h.drag(at, at - vec2(24.0, 0.0), &mut view);
        drop(view);
        assert_eq!(app.sel.track(), TrackRef::Track(1), "{what}");
    }
}

/// `--screenshot` says when its picture wasn't written, which ends the program with 1, and then leaves
/// what was there (#1654).
#[test]
fn a_picture_that_isnt_written_is_said() {
    let dir = crate::test_dir::TestDir::new("shot-1654");
    let dots = [egui::Color32::RED, egui::Color32::BLUE];
    let shot = |f: &str| save_shot([2, 1], &dots, &dir.join(f));
    shot("new folder/a.png").unwrap();
    let back = image::load_from_memory(&std::fs::read(dir.join("new folder/a.png")).unwrap()).unwrap().to_rgba8();
    assert_eq!((back.dimensions(), back.get_pixel(1, 0).0), ((2, 1), egui::Color32::BLUE.to_array()));
    std::fs::write(dir.join("a.jpg"), "mine").unwrap();
    std::fs::create_dir(dir.join("b.png")).unwrap();
    assert!(shot("a.jpg").is_err() && shot("no kind").is_err() && shot("b.png").is_err());
    assert_eq!(std::fs::read_to_string(dir.join("a.jpg")).unwrap(), "mine");
    assert!(!dir.join("no kind").exists());
    assert!(save_shot([2, 2], &dots, &dir.join("c.png")).is_err(), "a picture cut short");
}

/// Hot-Swap ends when its device is put in a rack, and says so: the preset replaced the whole rack
/// (#1817).
#[test]
fn hot_swap_ends_when_its_device_is_grouped() {
    for (kind, item) in [("fm_synth", BrowserItem::Instrument(0)), ("room_reverb", BrowserItem::Effect("chorus"))] {
        let mut app = app();
        let d = app.song.device(kind).unwrap();
        let (uid, title) = (d.uid, d.display_name());
        app.song.tracks[0].devices = vec![d];
        app.changed();
        app.finish_edit();
        app.hot_swap = Some(uid);
        app.sel.set_track(TrackRef::Track(0));
        let d = app.song.tracks[0].devices.clone();
        let mut h = shown_devices(&mut app, 0, d, 420.0);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        let title = h.placed.iter().find(|(t, _)| *t == title).unwrap_or_else(|| panic!("{:?}", h.placed)).1.center();
        h.click(title, true, &mut view);
        // (with its keys: Group to Drum Kit is another)
        let group = format!("Group {}", crate::commands::keys("edit.group"));
        assert!(h.click_label(&group, &mut view), "{:?}", h.labels());
        app.finish_edit();
        let before = serde_json::to_string(&app.song.tracks[0].devices).unwrap();
        assert!(app.song.tracks[0].devices[0].kind == "rack" && app.song.find_device(uid).is_some(), "{kind}: {} {}", app.song.tracks[0].devices[0].kind, app.status);
        app.add_item(&item, DropTarget::Chain);
        assert!(app.status.contains("Nothing was added"), "{}", app.status);
        assert_eq!((serde_json::to_string(&app.song.tracks[0].devices).unwrap(), app.hot_swap), (before, None), "{kind}");
        // (the next one is added as without Hot-Swap)
        app.add_item(&BrowserItem::Effect("chorus"), DropTarget::Chain);
        assert!(app.song.tracks[0].devices.iter().any(|d| d.kind == "chorus"), "{}", app.status);
    }
}

/// A note's start stops at the end of the note before it on its key, as its end stops at the next one
/// (#1819).
#[test]
fn a_notes_start_stops_at_the_note_before() {
    for (pitch, len, want) in [(60, 1.0, 1.0), (62, 1.0, 0.0), (60, 2.5, 2.0)] {
        let mut c = Clip::midi("c", [200, 90, 40], 4.0);
        c.notes = vec![note(pitch, 0.0, len), note(60, 2.0, 1.0)];
        let (mut app, mut h) = editor(c);
        let px = app.pr_view.map(|(g, len, _)| g.width() / len as f32).expect("the editor");
        let at = h.rect_of(Id::new(("note_l", 1usize))).expect("the left edge").center();
        h.drag(at, at - vec2(px * 2.2, 0.0), &mut |ui: &mut egui::Ui| app.detail_view(ui));
        let n = app.song.tracks[0].slots[0].as_ref().unwrap().notes.iter().find(|n| (n.start + n.len - 3.0).abs() < 1e-9).copied().expect("its end stays");
        assert!((n.start - want).abs() < 1e-9, "before it {pitch}, {len} long: {n:?}");
    }
}

/// A quick flick takes what was pressed in the note editor - its selection rectangle and its keys - and
/// on a take lane, where only the last part was comped (#1823).
#[test]
fn a_flick_selects_and_comps_from_where_it_was_pressed() {
    let mut c = Clip::midi("c", [200, 90, 40], 4.0);
    c.notes = vec![note(60, 1.0, 0.5), note(60, 2.0, 0.5), note(64, 3.5, 0.25)];
    let (mut app, mut h) = editor(c);
    let px = app.pr_view.map(|(g, len, _)| g.width() / len as f32).expect("the editor");
    let first = h.rect_of(Id::new(("note_e", 0usize))).expect("a note").center();
    let from = first + vec2(-px * 0.8, 24.0);
    h.flick(from, first + vec2(px * 1.2, -4.0), &mut |ui: &mut egui::Ui| app.detail_view(ui));
    let mut got = app.sel.notes().clone();
    got.sort_unstable();
    assert_eq!(got, [0, 1], "the rectangle");
    app.sel.notes_mut().clear();
    let (key, other) = (h.rect_of(Id::new("pr_keys")).expect("the keys").center().x, h.rect_of(Id::new(("note_e", 2usize))).expect("a note").center().y);
    h.flick(pos2(key, first.y), pos2(key, other), &mut |ui: &mut egui::Ui| app.detail_view(ui));
    let mut got = app.sel.notes().clone();
    got.sort_unstable();
    assert_eq!(got, [0, 1], "the keys");

    let mut app = self::app();
    app.view = View::Arrange;
    (app.arr_scroll, app.arr_snap, app.arr_fixed, app.arr_zoom) = (0.0, true, Some(1.0), 40.0);
    let take = app.song.tracks[1].arrangement[0].clone();
    app.song.tracks[1].new_take_lane();
    app.song.tracks[1].takes[0].clips = vec![take];
    app.changed();
    app.finish_edit();
    let mut h = Harness::new(1400.0, 700.0);
    (0..2).for_each(|_| h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui)));
    let lane = h.rect_of(Id::new(("take_lane", app.song.tracks[1].uid, 0usize))).expect("the take lane");
    let left = app.drop_zones.iter().find(|(_, t)| matches!(t, DropTarget::ArrLane(1, _))).expect("the lane").0.left();
    let at = |b: f32| pos2(left + b * 40.0, lane.center().y);
    h.flick(at(2.0), at(6.0), &mut |ui: &mut egui::Ui| app.arrange_view(ui));
    assert_eq!(app.song.tracks[1].takes[0].comped, [(2.0, 6.0)]);
}

/// What is dragged in the Arrangement stays where it was when the pointer leaves the window: it went to
/// the start of the song (#1821).
#[test]
fn a_drag_out_of_the_window_stays_where_it_was() {
    for what in ["a clip", "a time selection", "a locator", "the loop brace"] {
        let mut app = app();
        app.view = View::Arrange;
        (app.arr_scroll, app.arr_snap, app.arr_fixed, app.arr_zoom) = (0.0, true, Some(1.0), 40.0);
        app.song.tracks[1].arrangement[0].start = 12.0;
        app.song.locators = vec![crate::model::Locator { beat: 12.0, name: "Here".into() }];
        (app.song.loop_on, app.song.loop_start, app.song.loop_len) = (true, 12.0, 4.0);
        app.changed();
        app.finish_edit();
        let mut h = Harness::new(1400.0, 700.0);
        let mut show = |app: &mut App, ev: Vec<Event>| h.frame(ev, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        (0..2).for_each(|_| show(&mut app, vec![]));
        let (flag, brace) = (h.rect_of(Id::new(("loc", 0usize))), h.rect_of(Id::new("loopbrace")));
        let mut show = |app: &mut App, ev: Vec<Event>| h.frame(ev, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        let lane = app.drop_zones.iter().find(|(_, t)| matches!(t, DropTarget::ArrLane(1, _))).expect("the lane").0;
        let y = match what {
            "a locator" => flag.expect("its flag").center().y,
            "the loop brace" => brace.expect("the brace").center().y,
            _ => lane.top() + 7.0,
        };
        let at = |b: f32| pos2(lane.left() + b * 40.0, y);
        let from = match what {
            "a clip" => 13.0,
            "a time selection" => 4.0,
            "a locator" => 12.1,
            _ => 14.0,
        };
        for ev in [Event::PointerMoved(at(from)), button(at(from), true), Event::PointerMoved(at(from + 1.0)), Event::PointerMoved(at(from + 3.0)), Event::PointerMoved(at(from + 4.0))] {
            show(&mut app, vec![ev]);
        }
        let look = |app: &App| (app.song.tracks[1].arrangement[0].start, app.arr_sel.map(|s| (s.0, s.1)), app.song.locators[0].beat, app.song.loop_start);
        let there = look(&app);
        let want = match what {
            "a clip" => (16.0, None, 12.0, 12.0),
            "a time selection" => (12.0, Some((4.0, 8.0)), 12.0, 12.0),
            "a locator" => (12.0, None, 16.0, 12.0),
            _ => (12.0, None, 12.0, 16.0),
        };
        assert_eq!(there, want, "{what}");
        // (egui forgets the place with the next frame, not with the one that says the pointer went)
        for ev in [vec![Event::PointerGone], vec![], vec![]] {
            show(&mut app, ev);
            assert_eq!(look(&app), there, "{what}, outside");
        }
        show(&mut app, vec![button(at(from + 4.0), false)]);
        show(&mut app, vec![]);
        assert_eq!(look(&app), there, "{what}, let go");
    }
}

/// A time selection dragged over two tracks and on out of the window keeps both, also when the button is
/// let go there; and the selection, dragged a track down and on out, lands there (#1913).
#[test]
fn a_time_selection_over_two_tracks_stays_so_outside_the_window() {
    let mut app = app();
    app.view = View::Arrange;
    (app.arr_scroll, app.arr_snap, app.arr_fixed, app.arr_zoom) = (0.0, true, Some(1.0), 40.0);
    app.song.tracks.iter_mut().for_each(|t| t.arrangement.clear());
    app.song.tracks[0].arrangement = vec![crate::model::ArrClip::new(4.0, 4.0, crate::model::Clip::midi("mine", [0, 0, 0], 4.0))];
    while app.song.tracks.len() < 3 {
        let n = app.song.tracks.len();
        app.song.add_track(crate::model::TrackKind::Midi, n);
    }
    let kind = app.song.tracks[0].kind;
    app.song.tracks.iter_mut().for_each(|t| t.kind = kind);
    app.changed();
    app.finish_edit();
    let mut h = Harness::new(1400.0, 700.0);
    // (gives back the see-through outlines drawn)
    let mut show = |app: &mut App, ev: Vec<Event>| {
        h.frame(ev, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        h.rects.iter().filter(|r| r.1.a() == 70).map(|r| r.0).collect::<Vec<_>>()
    };
    for _ in 0..2 {
        show(&mut app, vec![]);
    }
    let lane = |app: &App, k: usize| app.drop_zones.iter().find(|(_, t)| matches!(t, DropTarget::ArrLane(i, _) if *i == k)).expect("the lane").0;
    let (one, two) = (lane(&app, 0), lane(&app, 1));
    let at = |r: egui::Rect, b: f32| pos2(r.left() + b * 40.0, r.bottom() - 4.0);
    let mut drag = |app: &mut App, from: egui::Pos2, to: egui::Pos2| {
        for ev in [Event::PointerMoved(from), button(from, true), Event::PointerMoved(from.lerp(to, 0.5)), Event::PointerMoved(to)] {
            show(app, vec![ev]);
        }
        let (there, drawn) = (app.arr_sel, show(app, vec![]));
        for ev in [vec![Event::PointerGone], vec![], vec![]] {
            // (and where a moved one will land is still drawn)
            assert_eq!(show(app, ev), drawn, "outside");
            assert_eq!(app.arr_sel, there, "outside");
        }
        show(app, vec![button(to, false)]);
        show(app, vec![]);
    };
    drag(&mut app, at(one, 9.0), at(two, 2.0));
    assert_eq!(app.arr_sel, Some((2.0, 9.0, 0, 1)), "let go outside");
    // up over the time ruler, and down over the automation lane of the track below
    drag(&mut app, at(two, 9.0), pos2(at(one, 2.0).x, one.top() - 12.0));
    assert_eq!(app.arr_sel, Some((2.0, 9.0, 0, 1)), "above the first track");
    app.auto_show.insert(app.song.tracks[1].uid);
    let third = {
        app.drop_zones.clear();
        drag(&mut app, at(one, 9.0), at(one, 9.0));
        lane(&app, 2)
    };
    assert!(third.top() > two.bottom() + 20.0, "the automation lane is between");
    drag(&mut app, at(one, 9.0), pos2(at(one, 2.0).x, third.top() - 8.0));
    assert_eq!(app.arr_sel, Some((2.0, 9.0, 0, 1)), "over the second track's automation");
    app.auto_show.clear();
    drag(&mut app, at(one, 9.0), at(one, 9.0));
    // the selection itself, a track down and a beat on
    app.arr_sel = Some((4.0, 8.0, 0, 0));
    let head = pos2(one.left() + 5.0 * 40.0, one.top() + 7.0);
    drag(&mut app, head, pos2(head.x + 40.0, two.center().y));
    let starts = |app: &App, k: usize| app.song.tracks[k].arrangement.iter().map(|a| a.start).collect::<Vec<_>>();
    assert_eq!((starts(&app, 0), starts(&app, 1)), (vec![], vec![5.0]), "{:?}", app.arr_sel);
}

/// A light swipe on a touchpad moves the control bar's numbers by the notches it is worth, not by one
/// for each of its events (#1842).
#[test]
fn a_swipe_over_the_tempo_moves_it_by_notches() {
    let mut app = app();
    let mut h = Harness::new(1600.0, 120.0);
    let show = |app: &mut App, h: &mut Harness, ev: Vec<Event>| h.frame(ev, &mut |ui: &mut egui::Ui| { let ctx = ui.ctx().clone(); app.control_bar(ui, &ctx) });
    (0..2).for_each(|_| show(&mut app, &mut h, vec![]));
    let at = h.rect_of(Id::new("cb_tempo").with("int")).expect("the tempo").center();
    show(&mut app, &mut h, vec![Event::PointerMoved(at)]);
    for _ in 0..30 {
        show(&mut app, &mut h, vec![wheel(4.0)]);
    }
    assert_eq!(app.song.tempo, 123.0);
    let notch = Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, -1.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel };
    show(&mut app, &mut h, vec![notch]);
    assert_eq!(app.song.tempo, 122.0, "a notch of a wheel");
}

/// The folder open in the browser taken off Places: another section opens, and Back doesn't lead to it
/// (#1845).
#[test]
fn a_removed_place_isnt_left_open() {
    for (way, open) in [("browser", true), ("libraries", true), ("browser", false)] {
        let mut app = app();
        app.prefs.places = vec!["nowhere-1845/drums".into()];
        app.browser_go("Audio Effects");
        app.browser_go("folder:nowhere-1845/drums");
        if !open {
            app.browser_go("Drums");
        }
        let mut h = Harness::new(900.0, 900.0);
        if way == "browser" {
            let mut view = |ui: &mut egui::Ui| app.browser(ui);
            (0..2).for_each(|_| h.frame(vec![], &mut view));
            h.click_id(Id::new(("bside", "folder:nowhere-1845/drums")), true, &mut view);
            assert!(h.click_label("Remove from Places", &mut view));
        } else {
            app.show_libraries = true;
            let mut view = |ui: &mut egui::Ui| { let ctx = ui.ctx().clone(); app.libraries_window(&ctx) };
            (0..3).for_each(|_| h.frame(vec![], &mut view));
            h.frame(vec![Event::PointerMoved(pos2(450.0, 450.0))], &mut view);
            (0..12).for_each(|_| h.frame(vec![wheel(-400.0)], &mut view));
            (0..20).for_each(|_| h.frame(vec![], &mut view));
            assert!(h.click_label("Remove", &mut view), "{:?}", h.labels());
        }
        assert!(app.prefs.places.is_empty(), "{way}");
        assert_eq!(app.browser_cat, if open { "Samples" } else { "Drums" }, "{way}");
        assert!(!app.browser_hist.iter().any(|l| l.starts_with("folder:")));
        assert_eq!(app.browser_hist[app.browser_hist_i], app.browser_cat);
    }
    // the same section before and after it: one press of Back leads on, not to where one is (#1891)
    let folder = "nowhere-1845/drums";
    let place = format!("folder:{folder}");
    for (went, back, hist, at) in [
        (vec!["Audio Effects", "Drums", &place, "Drums"], 0, vec!["Audio Effects", "Drums"], 1),
        (vec!["Audio Effects", "Drums", &place, "Drums"], 1, vec!["Audio Effects", "Drums", "Samples"], 2),
        (vec!["Audio Effects", "Samples", &place], 0, vec!["Audio Effects", "Samples"], 1),
        (vec!["Audio Effects", "Drums", &place, "Drums", "Clips"], 3, vec!["Audio Effects", "Drums", "Clips"], 1),
    ] {
        let mut app = app();
        app.prefs.places = vec![folder.into()];
        (app.browser_hist, app.browser_hist_i, app.browser_cat) = (vec!["Audio Effects".into()], 0, "Audio Effects".into());
        went.iter().for_each(|l| app.browser_go(l));
        (0..back).for_each(|_| app.browser_back(-1));
        app.remove_place(folder);
        if back == 3 {
            assert_eq!((app.browser_hist.clone(), app.browser_cat.as_str()), (hist.iter().map(|s| s.to_string()).collect(), "Drums"), "{went:?}");
        } else {
            assert_eq!(app.browser_hist, hist, "{went:?}, {back} back");
        }
        assert_eq!(app.browser_hist_i, at, "{went:?}, {back} back");
        let here = app.browser_cat.clone();
        app.browser_back(-1);
        assert_ne!(app.browser_cat, here, "{went:?}, {back} back: one press");
    }
}

/// A handle grabbed beside its middle moves as far as the pointer does: it jumped under the pointer
/// first (#1846).
#[test]
fn a_handle_moves_as_far_as_the_pointer() {
    for (kind, id, params) in [("eq_7band", "eqh", ["mid_freq", "mid_gain"]), ("auto_filter", "afh", ["freq", "res"]), ("grain_player", "grain_flag", ["region_start", "region_end"])] {
        let moved = |grab: f32| {
            let mut app = app();
            let mut d = app.song.device(kind).unwrap();
            if kind == "grain_player" {
                d.sample = Some(AudioRef { path: "pad.wav".into(), data: Some(Arc::new(AudioData::new(8_000.0, vec![vec![0.2; 8_000]]))) });
                d.set("region_start", 30.0);
                d.set("region_end", 80.0);
            }
            let uid = d.uid;
            let mut h = shown_devices(&mut app, 0, vec![d], 420.0);
            let wid = match id {
                "eqh" => Id::new((id, uid, "mid_freq")),
                "afh" => Id::new((id, uid)),
                _ => Id::new((id, uid, "S")),
            };
            let at = h.rect_of(wid).unwrap_or_else(|| panic!("{kind}")).center() + vec2(grab, 0.0);
            let was = params.map(|p| app.song.tracks[0].devices[0].get(p).unwrap());
            h.drag(at, at + vec2(12.0, -12.0), &mut |ui: &mut egui::Ui| app.detail_view(ui));
            let now = params.map(|p| app.song.tracks[0].devices[0].get(p).unwrap());
            assert!(now != was, "{kind} moved");
            now
        };
        let (a, b) = (moved(0.0), moved(4.0));
        assert!((a[0] / b[0] - 1.0).abs() < 1e-3 && (a[1] - b[1]).abs() < 0.05, "{kind}: {a:?}, grabbed beside its middle {b:?}");
    }
}

/// Session Record from a stopped song begins in step with the other copies of AbleCraft, the song with
/// its clips (#1820).
#[test]
fn session_record_starts_in_step() {
    for (phase, marker, want) in [(Some(1.5), 0.0, -2.5), (None, 8.0, 8.0)] {
        let mut app = app();
        app.sel.set_track(TrackRef::Track(0));
        app.set_position(marker);
        {
            let rt = app.engine.lock();
            rt.readout.set_session(phase.map(|p| (p, 1_000, 2.0, 4.0)));
            rt.readout.test_now.store(1_000, std::sync::atomic::Ordering::Relaxed);
        }
        run(&mut app, "playback.record_session");
        let rt = app.engine.lock();
        assert_eq!((rt.playing, rt.beat, rt.clock), (true, want, want), "{}", app.status);
        drop(rt);
        assert!(app.record);
    }
}

/// A trackpad's scroll goes on as it began while it coasts, whichever key goes down then: Alt stopped it
/// dead and Shift turned it sideways, in the Arrangement, the Session View and the note editor (#1731). One
/// begun with Shift goes sideways, and one begun with Alt over the Arrangement makes the track taller.
#[test]
fn a_coasting_scroll_heeds_no_key() {
    use egui::{Modifiers, MouseWheelSource as By, TouchPhase as Phase};
    // (the keys held while the fingers move, and while it coasts)
    let scrolled = |view: &str, first: Modifiers, then: Modifiers| {
        let (mut app, mut h) = if view == "the note editor" {
            let mut c = Clip::midi("c", [200, 90, 40], 64.0);
            c.notes = vec![note(60, 1.0, 0.5)];
            let (mut app, mut h) = editor(c);
            (app.pr_zoom, app.pr_scroll, app.pr_row_h) = (4.0, 20.0, 40.0);
            edit(&mut app, &mut h, vec![]);
            (app, h)
        } else {
            let mut app = app();
            app.song = Song::empty();
            for k in 0..30 {
                app.song.add_track(TrackKind::Audio, k);
            }
            while app.song.scenes.len() < 60 {
                app.insert_scene();
            }
            app.finish_edit();
            app.view = if view == "the Session View" { View::Session } else { View::Arrange };
            app.show_mixer = false;
            (app, Harness::new(1000.0, 600.0))
        };
        let draw = |app: &mut App, h: &mut Harness, e: Vec<Event>| {
            h.frame(e, &mut |ui: &mut egui::Ui| match view {
                "the Session View" => app.session_view(ui),
                "the Arrangement" => app.arrange_view(ui),
                _ => app.detail_view(ui),
            })
        };
        let at = if view == "the note editor" { h.rect_of(Id::new(("note", 0usize))).map_or(pos2(900.0, 700.0), |r| r.center() + vec2(60.0, 0.0)) } else { pos2(400.0, 300.0) };
        for _ in 0..3 {
            draw(&mut app, &mut h, vec![Event::PointerMoved(at)]);
        }
        let place = |app: &App| match view {
            "the Session View" => vec![app.session_scroll_x, app.session_scroll_y],
            "the Arrangement" => vec![app.arr_scroll, app.arr_scroll_y, app.arr_zoom, app.lane_h.values().sum()],
            _ => vec![app.pr_scroll, app.pr_top, app.pr_zoom, app.pr_row_h],
        };
        let was = place(&app);
        let turn = |app: &mut App, h: &mut Harness, by: By, phase: Phase, points: f32, mods: Modifiers| {
            h.mods = mods;
            draw(app, h, vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, points), modifiers: mods, phase, source: by }]);
        };
        turn(&mut app, &mut h, By::Trackpad, Phase::Start, 0.0, first);
        for _ in 0..4 {
            turn(&mut app, &mut h, By::Trackpad, Phase::Move, -6.0, first);
        }
        turn(&mut app, &mut h, By::Trackpad, Phase::End, 0.0, first);
        turn(&mut app, &mut h, By::Momentum, Phase::Start, 0.0, then);
        for _ in 0..8 {
            turn(&mut app, &mut h, By::Momentum, Phase::Move, -6.0, then);
        }
        turn(&mut app, &mut h, By::Momentum, Phase::End, 0.0, then);
        let moved: Vec<f32> = place(&app).iter().zip(&was).map(|(a, b)| a - b).collect();
        moved
    };
    let none = Modifiers::NONE;
    for view in ["the Arrangement", "the Session View", "the note editor"] {
        let plain = scrolled(view, none, none);
        assert!(plain[0] == 0.0 && plain[1].abs() > 0.5, "{view} scrolls up and down: {plain:?}");
        for key in [Modifiers::ALT, Modifiers::SHIFT, Modifiers::COMMAND | Modifiers::CTRL] {
            assert_eq!(scrolled(view, none, key), plain, "{view}: {key:?} while it coasts");
        }
        let side = scrolled(view, Modifiers::SHIFT, none);
        assert!(side[0].abs() > 0.1 && side[1] == 0.0, "{view}, begun with Shift: {side:?}");
        assert_eq!(scrolled(view, Modifiers::SHIFT, Modifiers::SHIFT), side, "{view}: Shift held on");
    }
    let tall = scrolled("the Arrangement", Modifiers::ALT, none);
    assert!(tall[..3] == [0.0; 3] && tall[3].abs() > 1.0, "begun with Alt: {tall:?}");
}

/// Invert leaves no note on top of another: one that lands on an unpicked one goes, and the others stay
/// picked (#1843).
#[test]
fn inverting_doubles_no_note() {
    let mut c = Clip::midi("c", [200, 90, 40], 4.0);
    // (C, E and G at once and another C; the first C and the E picked, then a C and E with no other there)
    c.notes = vec![note(60, 0.0, 1.0), note(60, 0.5, 1.0), note(64, 0.5, 1.0), note(67, 0.5, 1.0), note(64, 2.0, 1.0)];
    let (mut app, mut h) = editor(c);
    app.sel.set_notes(vec![0, 2, 4]);
    h.click_id(Id::new("cp_inv"), false, &mut |ui: &mut egui::Ui| {
        app.detail_view(ui);
        app.run_later();
    });
    let got: Vec<(u8, f64)> = slot(&app).notes.iter().map(|n| (n.pitch, n.start)).collect();
    assert_eq!(got, [(64, 0.0), (60, 0.5), (67, 0.5), (60, 2.0)]);
    assert_eq!(app.sel.notes(), &[0, 3]);
    // (and it says so - #1908)
    assert_eq!(app.status, "Invert: a note landed on another one and was removed");
}

/// Length dragged down on a loop shorter than a quarter beat leaves it as short, and Position's Set keeps
/// its length (#1844).
#[test]
fn a_very_short_loop_stays_short() {
    for (len, down, want) in [(0.125, 30.0, 0.125), (2.0, 200.0, 0.25), (0.125, -10.0, 4.125)] {
        let mut c = Clip::midi("c", [200, 90, 40], 1.0 + len);
        (c.loop_start, c.looping) = (1.0, true);
        let (mut app, mut h) = editor(c);
        let at = h.rect_of(Id::new("cp_len")).expect("Length").center();
        let mut view = |ui: &mut egui::Ui| {
            app.detail_view(ui);
            app.run_later();
        };
        h.drag(at, at + vec2(0.0, down), &mut view);
        drop(view);
        let c = slot(&app);
        assert!((c.length - c.loop_start - want).abs() < 1e-9, "{len} dragged by {down}: {} to {}", c.loop_start, c.length);
    }
    // Position's Set moves it to where the clip is, as long as it was (a clip kept ready for Play stands at 0)
    let mut c = Clip::midi("c", [200, 90, 40], 1.125);
    (c.loop_start, c.looping) = (1.0, true);
    let (mut app, mut h) = editor(c);
    let uid = app.song.tracks[0].uid;
    app.rv.tracks.insert(uid, TrackView { resume: Some(0), ..Default::default() });
    h.click_id(Id::new("cp_set_pos"), false, &mut |ui: &mut egui::Ui| {
        app.detail_view(ui);
        app.run_later();
    });
    let c = slot(&app);
    assert_eq!((c.loop_start, c.length), (0.0, 0.125));
}

/// New gives a variation the first number free (#1847).
#[test]
fn a_new_variation_has_a_name_of_its_own() {
    let mut app = app();
    let mut rack = app.song.device("rack").unwrap();
    let uid = rack.uid;
    rack.macro_vars = vec![("Variation 2".into(), [0.0; 8]), ("Bright".into(), [0.0; 8])];
    let mut h = shown_devices(&mut app, 1, vec![rack], 420.0);
    for _ in 0..2 {
        h.click_id(Id::new(("rk_var_new", uid)), false, &mut |ui: &mut egui::Ui| {
            app.detail_view(ui);
            app.run_later();
        });
    }
    let names: Vec<&str> = app.song.tracks[1].devices[0].macro_vars.iter().map(|v| v.0.as_str()).collect();
    assert_eq!(names, ["Variation 2", "Bright", "Variation 1", "Variation 3"]);
}

/// The Chorus' sweep goes on from where it is when Rate is turned, and stays there as the sound stops,
/// however long AbleCraft has been open (#1848).
#[test]
fn the_chorus_sweep_moves_smoothly() {
    let mut song = crate::model::demo_song();
    let mut d = song.device("chorus").unwrap_or_else(|| panic!("a Chorus"));
    let mut h = Harness::new(600.0, 300.0);
    // (607 s in: the 600 s of before are a whole number of turns at both Rates, and a picture that went by the
    // time alone passed - #1909)
    for _ in 0..12_140 {
        h.frame(vec![], &mut |_| {});
    }
    let mut shown = |d: &crate::model::Device, loud: bool| {
        let probe = crate::engine::Probe { peak: if loud { 0.5 } else { 0.0 }, ..Default::default() };
        h.frame(vec![], &mut |ui: &mut egui::Ui| {
            crate::devview::device_display(ui, egui::Rect::from_min_size(pos2(10.0, 10.0), vec2(300.0, 120.0)), d, Some(&probe), 48_000.0, (120.0, 4.0), &mut vec![]);
        });
        h.paths.iter().max_by_key(|p| p.len()).expect("the sweep").clone()
    };
    let apart = |a: &[egui::Pos2], b: &[egui::Pos2]| a.iter().zip(b).map(|(a, b)| (a.y - b.y).abs()).fold(0.0, f32::max);
    d.set("rate", 0.3);
    shown(&d, true);
    let (a, b) = (shown(&d, true), shown(&d, true));
    let step = apart(&a, &b);
    assert!(step > 0.1, "it moves: {step}");
    d.set("rate", 0.33);
    let c = shown(&d, true);
    assert!(apart(&b, &c) < step * 1.5, "turned: {} against {step}", apart(&b, &c));
    let e = shown(&d, false);
    assert!(apart(&c, &e) < 1e-3, "stopped: {}", apart(&c, &e));
}

/// Slice says why it did nothing - the sample isn't there, the part is no longer than a slice, no hits - and
/// one slice left over is one (#1849, #1856).
#[test]
fn slice_says_what_stopped_it() {
    let tone = |secs: f64| Some(Arc::new(AudioData::new(8_000.0, vec![vec![0.2; (8_000.0 * secs) as usize]])));
    for (button, data, want) in [
        ("1/16", None, "Kick.wav isn't there"),
        ("Slice at Hits", None, "Kick.wav isn't there"),
        ("1/4", tone(0.25), "no longer than one 1/4 slice"),
        ("Slice at Hits", tone(2.0), "no hits found"),
        ("1/16", tone(0.125 * 93.0), "the last slice had no key left and is not there"),
        ("1/16", tone(0.125 * 94.0), "the last 2 slices had no key left and are not there"),
    ] {
        let mut app = app();
        let mut d = app.song.device("multi_sampler").unwrap();
        d.zones = vec![crate::model::Zone::whole(AudioRef { path: "drums/Kick.wav".into(), data }, 60)];
        let mut h = shown_devices(&mut app, 0, vec![d], 420.0);
        let at = h.find_all(button)[0].center();
        h.click(at, false, &mut |ui: &mut egui::Ui| app.detail_view(ui));
        assert!(app.status.contains(want), "{button}: {}", app.status);
    }
}

/// Edit > Solo Track solos a picked return, as its key does (#1850).
#[test]
fn the_menu_solos_a_return() {
    let mut app = app();
    app.song.add_return();
    app.finish_edit();
    for (pick, can) in [(TrackRef::Return(0), true), (TrackRef::Track(0), true), (TrackRef::Master, false)] {
        app.sel.set_track(pick);
        let mut h = Harness::new(600.0, 1400.0);
        let mut view = |ui: &mut egui::Ui| app.menu_entries(ui, "Edit");
        h.frame(vec![], &mut view);
        h.click_label("Solo Track", &mut view);
        drop(view);
        assert_eq!(app.song.track(pick).unwrap().solo, can, "{pick:?}");
    }
}

/// Settings don't call the Autosaves folder new when it is the one that couldn't be opened at the start
/// (#1852).
#[test]
fn a_lost_autosaves_folder_isnt_new() {
    let own = crate::test_dir::TestDir::new("autosaves-1852");
    for (lost, want) in [(Some(crate::prefs::autosave_dir()), "couldn't be opened when AbleCraft started"), (Some("elsewhere".into()), "The new Autosaves folder"), (None, "The new Autosaves folder")] {
        let mut app = app();
        app.recovery = craft_platform::autosave::RecoveryStore::open(own.to_path_buf()).ok().map(Arc::new);
        app.autosaves_lost = lost.clone();
        (app.show_prefs, app.prefs_tab) = (true, 2);
        let mut h = Harness::new(1400.0, 1200.0);
        for _ in 0..3 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.prefs_window(ui.ctx()));
        }
        let said: Vec<&String> = h.painted.iter().filter(|t| t.contains(&*own.to_string_lossy()) && t.contains("AbleCraft")).collect();
        assert!(said.len() == 1 && said[0].contains(want), "{lost:?}: {said:?}");
    }
}

/// A start with a chosen Autosaves folder that can't be opened keeps which one it was, for Settings, and
/// autosaves into AbleCraft's own (#1852, #1910). (This test program run again, in a home of its own.)
#[test]
fn a_start_notes_the_autosaves_folder_it_lost() {
    const INSIDE: &str = "ABLECRAFT_TEST_LOST_AUTOSAVES";
    if let Some(chosen) = std::env::var_os(INSIDE).map(std::path::PathBuf::from) {
        let home = crate::prefs::app_dir();
        assert_eq!(Some(home.as_path()), chosen.parent().and_then(|p| p.parent()), "not in the person's folder");
        crate::prefs::Prefs { autosave_dir: Some(chosen.to_string_lossy().into_owned()), ..Default::default() }.save();
        let app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()), None, None, false);
        assert_eq!(app.autosaves_lost, Some(chosen.clone()));
        assert!(app.status.contains(&*chosen.to_string_lossy()), "{}", app.status);
        assert!(app.recovery.as_ref().is_some_and(|r| r.dir().starts_with(&home)), "autosaves go into AbleCraft's own");
        return;
    }
    let home = crate::test_dir::TestDir::new("lost-1910");
    // (a folder can't be made inside a file)
    std::fs::write(home.join("a file"), b"x").unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "app::panel_tests::a_start_notes_the_autosaves_folder_it_lost"])
        .env(INSIDE, home.join("a file").join("Autosaves"))
        .envs(["ABLECRAFT_HOME", "HOME", "USERPROFILE", "APPDATA", "XDG_CONFIG_HOME"].map(|k| (k, home.as_os_str())))
        .output()
        .expect("the tests run again");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && said.contains("1 passed"), "{said}");
}

/// A list with nothing in it asks for audio files, not only WAV (#1853).
#[test]
fn the_browser_asks_for_audio_files() {
    let empty = crate::test_dir::TestDir::new("empty-1853");
    let mut app = app();
    (app.sample_files, app.prefs.places) = (vec![], vec![empty.to_string_lossy().into_owned()]);
    let note = app.listed(&format!("folder:{}", empty.display())).1.expect("a note");
    assert!(note.contains("audio files"), "{note}");
    for f in ["src/browser.rs", "src/dialogs.rs"] {
        let Some(text) = crate::test_dir::repo_text(f) else { return };
        for l in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
            assert!(!l.contains(concat!("WAV", " files")), "{f}: {l}");
        }
    }
}

/// Export says a loop shorter than a bar as a part of one (#1855).
#[test]
fn a_short_loop_isnt_no_bars() {
    for (beats, want) in [(1.0, "0.25 bars,"), (0.0625, "0.02 bars,"), (4.0, "1 bar,"), (12.0, "3 bars,"), (6.0, "1.5 bars,")] {
        let mut app = app();
        (app.song.loop_start, app.song.loop_len) = (8.0, beats);
        app.export_opts.range = crate::engine::ExportRange::Loop;
        app.show_export = true;
        let mut h = Harness::new(1000.0, 800.0);
        for _ in 0..3 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.windows(ui.ctx()));
        }
        assert!(h.painted.iter().any(|t| t.starts_with(want)), "{beats} beats: {:?}", h.painted);
    }
}

/// The X beside a mapped control says it unmaps a control, and beside a key, a key (#1857).
#[test]
fn unmap_says_what_it_unmaps() {
    for midi in [true, false] {
        let mut app = app();
        let target = crate::app::MapTarget::Pan(app.song.tracks[0].uid);
        if midi {
            app.midi_map_mode = true;
            app.song.midi_maps.push(crate::model::MidiMapping { src: crate::model::MidiSource::Cc { ch: 0, num: 21 }, target, lo: None, hi: None });
        } else {
            app.key_map_mode = true;
            app.song.key_maps.push(crate::model::KeyMapping::new("1", target));
        }
        let mut h = Harness::new(1400.0, 900.0);
        let mut view = |ui: &mut egui::Ui| app.windows(ui.ctx());
        for _ in 0..3 {
            h.frame(vec![], &mut view);
        }
        let x = h.find_all("\u{2715}")[0].center();
        h.frame(vec![Event::PointerMoved(x)], &mut view);
        for _ in 0..30 {
            h.frame(vec![], &mut view);
        }
        assert!(h.shows(if midi { "Unmap this control" } else { "Unmap this key" }), "{midi}: {:?}", h.painted);
    }
}

/// The control bar's menus show each command's keys as the main menus do, and have none written in, which
/// on a Mac are others (#1854).
#[test]
fn the_control_bar_shows_the_commands_keys() {
    for (_, _, id) in crate::controlbar::LAUNCH_QUANTS {
        assert!(id.is_empty() || !crate::commands::keys(id).is_empty(), "{id}");
    }
    let Some(text) = crate::test_dir::repo_text("src/controlbar.rs") else { return };
    for l in text.lines().filter(|l| l.contains("Ctrl+")) {
        assert!(l.contains("self.hint("), "only in the help texts, which are turned into the computer's own: {l}");
    }
}
