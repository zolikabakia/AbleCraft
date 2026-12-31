//! Tests of bars counted as the ruler draws them, past time signature changes too, and of what an
//! Arrangement clip shows against what it plays.

use super::*;
use crate::model::{AutoLane, AutoPoint, AutoTarget, SigChange};
use crate::testui::Harness;
use serde_json::{Value, json};

/// 4/4 with 3/4 from beat 4: bars begin at 0, 4, 7, 10, 13.
fn set(app: &mut App) {
    app.song = Song::empty();
    app.song.sig_changes = vec![SigChange { beat: 4.0, num: 3, den: 4 }];
    app.song.tempo = 120.0;
    app.song.add_track(TrackKind::Midi, 0);
    app.song.fix();
    app.changed();
    app.finish_edit();
}

fn new_app() -> App {
    let mut app = App::for_tests();
    set(&mut app);
    app
}

/// Bars turned into beats and back agree everywhere, before the start too, and past a signature
/// put in the middle of a bar.
#[test]
fn bars_and_beats_turn_into_each_other() {
    let mut s = Song::empty();
    s.sig_changes = vec![SigChange { beat: 4.0, num: 3, den: 4 }, SigChange { beat: 10.0, num: 7, den: 8 }];
    for (beat, bar) in [(-6.0, -1.5), (-4.0, -1.0), (0.0, 0.0), (2.0, 0.5), (4.0, 1.0), (7.0, 2.0), (8.5, 2.5), (10.0, 3.0), (13.5, 4.0)] {
        assert!((s.bar_of(beat) - bar).abs() < 1e-9 && (s.bar_beat(bar) - beat).abs() < 1e-9, "beat {beat}, bar {bar}: {} and {}", s.bar_of(beat), s.bar_beat(bar));
    }
    s.sig_changes = vec![SigChange { beat: 6.0, num: 3, den: 4 }];
    assert_eq!([1.0, 2.0, 3.0].map(|b| s.bar_info(s.bar_beat(b)).0), [1, 2, 3], "a signature inside a bar");
    assert_eq!([1.25, 1.75].map(|b| s.bar_beat(b)), [5.0, 6.0], "a part of a bar cut short ends where the bar does");
    let lines = new_app().song.bar_lines();
    assert_eq!([0.0, 0.1, 4.0, 4.1, 7.0].map(|b| lines.ceil(b)), [4.0, 4.0, 4.0, 7.0, 7.0]);
    // a change less than half a bar after a bar line: the short bar has a number of its own (#1546) -
    // as a change moved there by Insert Silence
    let mut app = new_app();
    app.song.sig_changes = vec![SigChange { beat: 16.0, num: 3, den: 4 }];
    app.song.insert_time(8.0, 1.5);
    let s = &app.song;
    assert_eq!(s.sig_changes[0].beat, 17.5);
    assert_eq!([15.0, 16.0, 16.5, 17.5, 20.5].map(|b| s.bar_info(b).0), [3, 4, 4, 5, 6]);
    for beat in [16.0, 16.5, 17.0, 17.5, 19.0, 20.5] {
        assert!((s.bar_beat(s.bar_of(beat)) - beat).abs() < 1e-9, "beat {beat} is bar {}, which is beat {}", s.bar_of(beat), s.bar_beat(s.bar_of(beat)));
    }
}

/// In a Set that begins in 2/4 and goes on in 4/4, the grid 1/2 stays a half note and 1 Bar a bar,
/// though both are two beats long at the start - picked in the lane's menu, for clips dragged and
/// the marker moved with the arrow keys, and drawn so; a recording is pulled onto half notes too (#1550).
#[test]
fn a_half_note_grid_is_not_a_bar() {
    for (pick, note, lines) in [("1/2", true, [2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0]), ("1 Bar", false, [2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 20.0])] {
        let mut app = new_app();
        (app.song.sig_num, app.song.sig_den) = (2, 4);
        app.song.sig_changes = vec![SigChange { beat: 8.0, num: 4, den: 4 }];
        (app.view, app.arr_snap, app.arr_zoom, app.arr_scroll) = (View::Arrange, true, 40.0, 0.0);
        app.changed();
        app.finish_edit();
        let mut h = Harness::new(1400.0, 700.0);
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        }
        let lane = h.rect_of(egui::Id::new(("lane", app.song.tracks[0].uid))).expect("the lane");
        let at = lane.center();
        for ticked in [false, true] {
            h.click(at, true, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
            let on = |h: &Harness, name: &str| h.painted.iter().any(|t| t.starts_with('\u{2713}') && t.ends_with(name));
            if ticked {
                assert!(on(&h, pick) && !on(&h, if note { "1 Bar" } else { "1/2" }), "one of the two is ticked: {:?}", h.painted);
            }
            // (the grid's own row: a volume field may say 1/2 too)
            let row = if ticked { h.find("Snap to Grid") } else { h.find_all(pick).pop() }.unwrap_or_else(|| panic!("{:?}", h.labels()));
            h.click(row.center(), false, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        }
        app.arr_snap = true;
        assert_eq!(app.arr_grid(), 2.0);
        app.start_marker = 0.0;
        app.arr_sel = None;
        app.main_focus = true;
        for want in lines {
            app.arrow_key(egui::Key::ArrowRight, false);
            assert_eq!(app.start_marker, want, "{pick}, by the arrow key");
        }
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        let x = lane.left() + 10.0 * app.arr_zoom;
        let drawn = h.lines.iter().any(|(l, _)| l[0].x == l[1].x && (l[0].x - x).abs() < 0.6 && l[1].y - l[0].y > 200.0);
        assert_eq!(drawn, note, "{pick}: a line at beat 10");
    }
}

/// Past a time signature change, a clip with no signature of its own is counted in the one where it
/// lies: in the panel's fields and its Signature, the note editor's bar lines and its status line (#1563).
#[test]
fn a_clip_past_a_signature_change_counts_in_that_one() {
    for own in [false, true] {
        let mut app = new_app();
        app.song.sig_changes = vec![SigChange { beat: 32.0, num: 3, den: 4 }];
        let mut c = Clip::midi("c", [0, 0, 0], 6.0);
        c.sig = own.then_some((4, 4));
        c.notes = vec![super::picks_tests::note(60, 3.0, 1.0)];
        app.song.tracks[0].arrangement = vec![ArrClip::new(32.0, 6.0, c)];
        app.view = View::Arrange;
        app.pr_grid = 1.0;
        let mut h = crate::testui::shown_clip(&mut app, 0, 0);
        let field = |h: &Harness, id: &str| {
            let r = h.rect_of(egui::Id::new(id)).unwrap_or_else(|| panic!("{id}")).expand(2.0);
            h.placed.iter().filter(|p| r.contains(p.1.center())).map(|p| p.0.replace(' ', "")).collect::<String>()
        };
        let bar = if own { 4.0 } else { 3.0 };
        assert_eq!((field(&h, "cp_sn"), field(&h, "cp_sd")), (if own { "4" } else { "3" }.to_string(), "4".to_string()));
        assert!(field(&h, "cp_len").contains(if own { "1.2.0" } else { "2.0.0" }), "{}", field(&h, "cp_len"));
        // a drag of a whole step up moves Start by a bar of it
        let at = h.rect_of(egui::Id::new("cp_start")).unwrap().center();
        app.sel.set_notes(vec![0]);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        let ruler = h.rect_of(egui::Id::new("pr_bg")).expect("the notes");
        h.frame(vec![egui::Event::PointerMoved(ruler.center())], &mut view);
        h.frame(vec![], &mut view);
        // bar lines are drawn darkest: the first two after the start
        let mut xs: Vec<f32> = h.lines.iter().filter(|(l, c)| *c == crate::theme::g(16) && l[0].x == l[1].x && l[0].x > ruler.left() - 1.0).map(|(l, _)| l[0].x).collect();
        xs.sort_by(f32::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        let end = h.rect_of(egui::Id::new("pr_loop_e")).expect("the loop's end").right() - 3.0;
        let beat = (end - ruler.left()) / 6.0;
        assert!(xs.len() >= 2 && ((xs[1] - xs[0]) / beat - bar).abs() < 0.05, "own {own}: bars {} beats long: {xs:?}", (xs[1] - xs[0]) / beat);
        // (the first six points only make it a drag)
        h.drag(at, at - egui::vec2(0.0, 10.5), &mut view);
        drop(view);
        assert!(app.status.contains(if own { "Time: 1.4.1" } else { "Time: 2.1.1" }), "own {own}: {}", app.status);
        assert_eq!(app.song.tracks[0].arrangement[0].clip.start_marker, bar as f64, "own {own}: Start dragged by a bar");
        // the clip's envelopes and its MPE tab have their bar lines there too (#1576)
        for (tab, area, dark) in [(1, "cenv_area", 62), (2, "mpe_notes", 46)] {
            app.clip_tab = tab;
            let h = crate::testui::shown_clip(&mut app, 0, 0);
            let r = h.rect_of(egui::Id::new(area)).unwrap_or_else(|| panic!("{area}"));
            let mut xs: Vec<f32> = h.lines.iter().filter(|(l, c)| *c == crate::theme::g(dark) && l[0].x == l[1].x && r.expand(1.0).contains(l[0].lerp(l[1], 0.5))).map(|(l, _)| l[0].x).collect();
            xs.sort_by(f32::total_cmp);
            xs.dedup_by(|a, b| (*a - *b).abs() < 0.5);
            // (six beats across)
            let beats: Vec<i32> = xs.iter().map(|x| ((x - r.left()) / r.width() * 60.0).round() as i32).collect();
            assert_eq!(beats, if own { vec![0, 40] } else { vec![0, 30, 60] }, "own {own}, {area}: tenths of a beat");
        }
    }
}

/// The control bar's position and loop start fields show the ruler's bars and take them, typed,
/// dragged and typed whole (#1320).
#[test]
fn the_control_bar_counts_the_rulers_bars() {
    for (id, loop_start) in [("cb_pos", false), ("cb_loopstart", true)] {
        let mut app = new_app();
        let at = |app: &App| if loop_start { app.song.loop_start } else { app.start_marker };
        let mut h = Harness::new(1900.0, 40.0);
        let ctx = h.ctx.clone();
        let part = |h: &Harness, k: usize| h.rect_of(egui::Id::new(id).with(k)).expect("the field").center();
        let shown = |h: &Harness| -> String {
            let (a, b) = (part(h, 0), part(h, 2));
            h.placed.iter().filter(|(_, r)| r.center().x > a.x - 16.0 && r.center().x < b.x + 16.0 && r.center().y > 0.0).map(|(t, _)| t.as_str()).collect()
        };
        if loop_start {
            app.song.loop_start = 7.0;
        } else {
            app.set_position(7.0);
        }
        app.finish_edit();
        let frame = |app: &mut App, h: &mut Harness, ev: Vec<egui::Event>| h.frame(ev, &mut |ui: &mut egui::Ui| app.control_bar(ui, &ctx));
        frame(&mut app, &mut h, vec![]);
        frame(&mut app, &mut h, vec![]);
        assert_eq!(shown(&h), "3.1.1", "{id}");
        // (field, what is typed, where it goes)
        for (k, text, want) in [(0, "4", 10.0), (1, "2", 11.0), (0, "3.2.1", 8.0), (0, "2", 5.0)] {
            let p = part(&h, k);
            for ev in [vec![egui::Event::PointerMoved(p)], vec![crate::testui::button(p, true)], vec![crate::testui::button(p, false)], vec![egui::Event::Text(text[..1].into())]] {
                frame(&mut app, &mut h, ev);
            }
            for c in text[1..].chars() {
                frame(&mut app, &mut h, vec![egui::Event::Text(c.to_string())]);
            }
            let enter = |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
            frame(&mut app, &mut h, vec![enter(true)]);
            frame(&mut app, &mut h, vec![enter(false)]);
            app.finish_edit();
            assert_eq!(at(&app), want, "{id}: {text} typed into part {k}");
        }
        // dragged up by a bar, from beat 2 of bar 2: beat 2 of bar 3
        let p = part(&h, 0);
        h.drag(p, p - egui::vec2(0.0, 7.0), &mut |ui: &mut egui::Ui| app.control_bar(ui, &ctx));
        assert_eq!(at(&app), 8.0, "{id} dragged");
    }
}

/// A tool called as an assistant calls it, and its answer.
fn call(app: &mut App, name: &str, args: Value) -> String {
    let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})).expect("an answer");
    assert!(!r["result"]["isError"].as_bool().unwrap_or(false), "{name}: {r}");
    r["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

/// Assistants (and scripts, by the same tools) give and read the ruler's bars: `transport`,
/// `live_state`, `add_clip`, `set_clip_notes` and `set_info` (#1341).
#[test]
fn an_assistants_bars_are_the_rulers() {
    let mut app = new_app();
    app.prefs.mcp_level = 3;
    call(&mut app, "transport", json!({"action": "stop", "bar": 2}));
    assert_eq!(app.start_marker, 7.0);
    (app.rv.beat, app.song.loop_start, app.song.loop_len) = (11.0, 7.0, 6.0);
    let live = app.live_state();
    assert_eq!((&live["bar"], &live["beat_in_bar"], &live["signature"]), (&json!(3), &json!(2.0), &json!("3/4")), "{live}");
    assert_eq!((&live["loop"]["start_bar"], &live["loop"]["length_bars"]), (&json!(2.0), &json!(2.0)), "{live}");
    call(&mut app, "add_clip", json!({"track": 0, "bar": 2, "bars": 1, "length_bars": 2, "notes": [{"pitch": 60, "start": 0}]}));
    let a = |app: &App| app.song.tracks[0].arrangement.iter().map(|a| (a.start, a.len, a.clip.length)).collect::<Vec<_>>();
    assert_eq!(a(&app), [(7.0, 6.0, 3.0)]);
    let info: Value = serde_json::from_str(&call(&mut app, "set_info", json!({}))).unwrap();
    let c = &info["tracks"][0]["arrangement_clips"][0];
    assert_eq!((&c["bar"], &c["bars"], &info["length_bars"]), (&json!(2.0), &json!(2.0), &json!(4.0)), "{info}");
    assert_eq!(info["signature_changes"], json!([{"bar": 1.0, "signature": "3/4", "beats_per_bar": 3.0}]));
    let said = call(&mut app, "set_clip_notes", json!({"track": 0, "clip": 0, "bars": 3, "notes": [{"pitch": 60, "start": 0}]}));
    assert_eq!(a(&app), [(7.0, 9.0, 9.0)]);
    assert!(said.contains("It plays 3 bars"), "{said}");
}

/// `set_info` and `set_tempo_key` name the Set's scale, whichever it is, and `set_tempo_key` takes
/// it back by that name (#1342).
#[test]
fn an_assistant_is_told_the_scale() {
    let mut app = new_app();
    app.prefs.mcp_level = 3;
    app.prefs.mcp_rate_per_min = 1000;
    app.song.key = 2;
    for (k, (name, _)) in crate::model::SCALES.iter().enumerate() {
        app.song.scale = k as _;
        let info: Value = serde_json::from_str(&call(&mut app, "set_info", json!({}))).unwrap();
        assert_eq!(info["scale"], json!(name.to_lowercase()));
        let said = call(&mut app, "set_tempo_key", json!({"tempo": 100}));
        assert!(said.ends_with(&format!("key D {}.", name.to_lowercase())), "{said}");
        app.song.scale = 0;
        call(&mut app, "set_tempo_key", json!({"scale": info["scale"]}));
        assert_eq!(app.song.scale as usize, k, "{name}");
    }
}

/// A count-in is as long as the bars before the marker are, and its click is high on each bar's
/// first beat: past a signature change (#1376) and before the song's start (#1338).
#[test]
fn a_count_in_counts_the_songs_bars() {
    // (marker, bars, where it starts, the beats with the high click)
    for (marker, bars, from, high) in [(10.0, 1, 7.0, vec![7.0]), (7.0, 2, 0.0, vec![0.0, 4.0]), (4.0, 1, 0.0, vec![0.0]), (0.0, 2, -8.0, vec![-8.0, -4.0]), (4.0, 2, -4.0, vec![-4.0, 0.0])] {
        let mut app = new_app();
        app.prefs.count_in_bars = bars;
        app.set_position(marker);
        app.toggle_record();
        let mut rt = app.engine.lock();
        rt.sr = 48_000.0;
        assert_eq!(rt.beat, from, "{bars} before {marker}");
        let (mut got, mut was) = (vec![], 0.0);
        while rt.beat < marker - 0.01 {
            let at = rt.beat;
            rt.render(64);
            if rt.click_env > was {
                got.push((at.round(), rt.click_freq > 1_500.0));
            }
            was = rt.click_env;
        }
        assert_eq!(got.len() as f64, marker - from, "a click on every beat: {got:?}");
        assert_eq!(got.iter().filter(|g| g.1).map(|g| g.0).collect::<Vec<_>>(), high, "{bars} before {marker}");
    }
}

/// What is played in the count-in isn't recorded, into the timeline or a session clip; a key still
/// down when recording begins is recorded from there. A count-in stopped halfway leaves nothing
/// behind (#1370).
#[test]
fn notes_in_the_count_in_are_not_recorded() {
    for marker in [0.0, 7.0] {
        let mut app = new_app();
        app.song.tracks[0].arm = true;
        app.finish_edit();
        app.prefs.count_in_bars = 1;
        app.set_position(marker);
        let play = |app: &mut App, pitch: u8, from: f64, to: f64| {
            for (b, on) in [(from, true), (to, false)] {
                let mut rt = app.engine.lock();
                (rt.beat, rt.clock) = (marker + b, marker + b);
                drop(rt);
                app.live_key((5, 0, pitch), on, 100, &[]);
            }
        };
        let notes = |app: &App| app.song.tracks[0].arrangement.iter().flat_map(|a| a.clip.notes.iter().map(|n| (n.pitch, a.start + n.start - marker, n.len))).collect::<Vec<_>>();
        app.toggle_record();
        play(&mut app, 50, -2.0, -1.5);
        play(&mut app, 51, -1.0, -0.25);
        assert_eq!(notes(&app), [], "before {marker}");
        play(&mut app, 52, -0.25, 0.75);
        assert_eq!(notes(&app), [(52, 0.0, 0.75)], "held into {marker}");
        // stopped in the count, then played from before its end: recorded as anywhere
        app.stop();
        assert_eq!(app.engine.lock().count_in_end, None);
    }
}

/// Capture MIDI's clip begins on the bar of the song the phrase began in, and its bars are as long
/// as they are there (#1377); after a jump back too, where the engine's clock runs on.
#[test]
fn capture_begins_on_the_songs_bar() {
    for clock in [7.0, 40.5] {
        let mut app = new_app();
        app.sel.set_track(TrackRef::Track(0));
        app.engine.lock().playing = true;
        for (b, on) in [(0.0, true), (0.5, false)] {
            let mut rt = app.engine.lock();
            (rt.beat, rt.clock) = (7.0 + b, clock + b);
            drop(rt);
            TEST_IDLE_SECS.with(|t| t.set(Some(100.0 + b * 0.5)));
            app.live_key((5, 0, 60), on, 100, &[]);
        }
        app.capture_midi();
        TEST_IDLE_SECS.with(|t| t.set(None));
        let c = app.song.tracks[0].slots.iter().flatten().next().expect("a clip");
        assert_eq!((c.notes[0].start, c.length), (0.0, 3.0), "clock at {clock}");
    }
}

/// The time ruler's minutes and seconds go by the tempo lane: at 120 BPM, then 60 from beat 8, 8
/// seconds are reached at beat 12 (#1378).
#[test]
fn the_time_ruler_follows_the_tempo_lane() {
    let places = |lane: bool, scroll: f32| {
        let mut app = new_app();
        app.view = View::Arrange;
        let n = crate::model::tempo_to_norm;
        if lane {
            let p = |beat, value| AutoPoint { beat, value, curve: 0.0 };
            app.song.master.auto = vec![AutoLane { target: AutoTarget::Tempo, points: vec![p(0.0, n(120.0)), p(8.0, n(120.0)), p(8.0, n(60.0))], unlinked: 0.0 }];
        }
        app.finish_edit();
        (app.arr_zoom, app.arr_scroll) = (40.0, scroll);
        let mut h = Harness::new(1400.0, 700.0);
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        }
        let strip = h.rect_of(egui::Id::new("time_ruler")).expect("the ruler");
        let beat = |r: egui::Rect| ((r.left() - 3.0 - strip.left()) / 40.0 + scroll) as f64;
        h.placed.iter().filter(|(t, r)| strip.contains(r.center()) && t.contains(':')).map(|(t, r)| (t.clone(), (beat(*r) * 4.0).round() / 4.0)).collect::<Vec<_>>()
    };
    let at = |v: &[(String, f64)], t: &str| v.iter().find(|p| p.0 == t).map(|p| p.1);
    let plain = places(false, 0.0);
    assert_eq!((at(&plain, "0:04"), at(&plain, "0:08")), (Some(8.0), Some(16.0)), "{plain:?}");
    let slow = places(true, 0.0);
    assert_eq!((at(&slow, "0:04"), at(&slow, "0:08")), (Some(8.0), Some(12.0)), "{slow:?}");
    let further = places(true, 11.0);
    assert_eq!(at(&further, "0:16"), Some(20.0), "scrolled: {further:?}");
}

/// The Arrangement with `placed` on `track` - in a new take lane of it when `take` - drawn at 40 pixels
/// a beat, and the ruler's left edge.
fn drawn_clip(app: &mut App, track: usize, placed: ArrClip, take: bool) -> (Harness, f32) {
    let t = &mut app.song.tracks[track];
    if take {
        let k = t.new_take_lane();
        t.takes[k].clips = vec![placed];
    } else {
        t.arrangement = vec![placed];
    }
    app.finish_edit();
    (app.view, app.arr_zoom, app.arr_scroll) = (View::Arrange, 40.0, 0.0);
    let mut h = Harness::new(1400.0, 700.0);
    for _ in 0..2 {
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
    }
    let left = h.rect_of(egui::Id::new("time_ruler")).expect("the ruler").left();
    (h, left)
}

/// The picture of an Arrangement clip, and of one in a take lane, shows what plays there: from its
/// Start marker and offset, then round its loop, the seams where it goes round (#1379). Checked
/// against `clip_pos`, which the engine plays by.
#[test]
fn an_arrangement_clip_is_drawn_as_it_plays() {
    // (loop start, start marker, end marker, looping, offset, length placed)
    let cases = [(4.0, 0.0, 0.0, true, 0.0, 16.0), (2.0, 3.0, 0.0, true, 0.0, 14.0), (4.0, 0.0, 0.0, true, 5.0, 12.0), (0.0, 0.0, 0.0, true, 3.0, 12.0), (0.0, 2.0, 6.0, false, 1.0, 8.0), (0.0, 0.0, 0.0, false, 0.0, 8.0)];
    for (loop_start, start_marker, end_marker, looping, offset, len) in cases {
        for take in [false, true] {
            let mut app = new_app();
            let ink = [200u8, 40, 40];
            let mut c = Clip::midi("c", ink, 8.0);
            // (one note a beat, each on its own pitch, so a note's height tells which it is)
            c.notes = (0..8).map(|k| Note { pitch: 60 + k as u8, start: k as f64, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
            (c.loop_start, c.start_marker, c.end_marker, c.looping) = (loop_start, start_marker, end_marker, looping);
            let placed = ArrClip { offset, ..ArrClip::new(0.0, len, c.clone()) };
            app.song.tracks[0].show_takes = take;
            let (h, left) = drawn_clip(&mut app, 0, placed, take);
            // (the notes: half a beat wide, 2 to 5 pixels high)
            let mut got: Vec<(f64, f32)> = h.rects.iter().filter(|(r, _)| (r.width() - 20.0).abs() < 1.0 && r.height() < 5.5 && r.height() >= 1.4).map(|(r, _)| (((r.left() - left) as f64 / 40.0).round(), r.center().y)).collect();
            got.sort_by(|a, b| a.0.total_cmp(&b.0));
            let end = crate::model::clip_end(&c);
            let want: Vec<(f64, usize)> = (0..len as usize).map(|b| (b as f64, crate::model::clip_pos(&c, offset + b as f64))).filter(|(_, p)| *p < end).map(|(b, p)| (b, p as usize)).collect();
            let what = format!("loop {loop_start}, start {start_marker}, end {end_marker}, looping {looping}, offset {offset}, in a take lane {take}");
            assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), want.iter().map(|w| w.0).collect::<Vec<_>>(), "{what}");
            for (a, wa) in got.iter().zip(&want) {
                for (b, wb) in got.iter().zip(&want) {
                    assert_eq!(a.1 < b.1 - 0.5, wa.1 > wb.1, "{what}: at {} the note {}, at {} the note {}", a.0, wa.1, b.0, wb.1);
                }
            }
            if !take {
                let lane = app.drop_zones.iter().find(|(_, t)| matches!(t, DropTarget::ArrLane(0, _))).map(|z| z.0).expect("the lane");
                let col = crate::arrange::seam_colour(ink);
                let mut seams: Vec<f64> = h.lines.iter().filter(|(l, c)| *c == col && l[0].x == l[1].x && lane.y_range().contains(l[1].y - 3.0)).map(|(l, _)| ((l[0].x - left) as f64 / 40.0).round()).collect();
                seams.dedup();
                let round: Vec<f64> = if looping { (1..len as usize).map(|b| b as f64).filter(|b| crate::model::clip_pos(&c, offset + b) == loop_start && crate::model::clip_pos(&c, offset + b - 0.5) > loop_start).collect() } else { vec![] };
                assert_eq!(seams, round, "{what}: the seams");
            }
        }
    }
}

/// The track status display counts a loop's own rounds, and a one-shot down to its End (#1381).
#[test]
fn the_status_display_counts_the_loop() {
    let shown = |change: &dyn Fn(&mut Clip), clock: f64| {
        let mut app = new_app();
        app.view = View::Session;
        let mut c = Clip::midi("c", [200, 40, 40], 8.0);
        change(&mut c);
        app.song.tracks[0].slots = vec![Some(c.clone())];
        app.song.fix();
        app.finish_edit();
        let id = app.song.tracks[0].slots[0].as_ref().unwrap().id;
        let uid = app.song.tracks[0].uid;
        app.rv.playing = true;
        app.rv.tracks.insert(uid, TrackView { playing: Some(crate::engine::PlayState { slot: 0, origin: 0.0, started_at: 0.0, clip: id }), ..Default::default() });
        app.rv.clock = clock;
        let mut h = Harness::new(1400.0, 700.0);
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.session_view(ui));
        h.painted.clone()
    };
    let has = |v: &[String], t: &str| v.iter().any(|x| x == t);
    // 0-8 once, then 4-8 over and over: at beat 101 the 25th pass (numbers no scene shows)
    let v = shown(&|c| (c.looping, c.loop_start) = (true, 4.0), 101.0);
    assert!(has(&v, "25") && has(&v, "4"), "{v:?}");
    let v = shown(&|c| (c.looping, c.loop_start) = (true, 5.0), 102.0);
    assert!(has(&v, "33") && has(&v, "3"), "the 33rd pass, a loop of 3: {v:?}");
    // a one-shot from 2 to 6: 4 beats, 2 seconds; after one beat 1.5 are left
    let v = shown(&|c| (c.looping, c.start_marker, c.end_marker) = (false, 2.0, 6.0), 1.0);
    assert!(has(&v, "0:01"), "{v:?}");
}

/// A step or a loop's end is never nearer than a sixteenth: past a signature change that leaves a
/// last step shorter than that, the line after it is taken (#1323).
#[test]
fn a_last_short_step_is_passed_over() {
    let mut s = Song::empty();
    // (bars of 7/16 = 1.75 beats on a grid of 1/2 beat: the last step of each is 0.25; 13/32 =
    // 1.625: 0.125, too near)
    s.sig_changes = vec![SigChange { beat: 4.0, num: 13, den: 32 }];
    let lines = s.grid_lines(0.5);
    assert_eq!((lines.step(5.5, true), lines.apart(5.5, true)), (5.625, 6.125), "right");
    assert_eq!((lines.step(5.625, false), lines.apart(5.625, false)), (5.5, 5.0), "left");
    // dragged as near as they go, the loop's ends stay a sixteenth apart or more
    let mut app = new_app();
    app.song.sig_changes = s.sig_changes.clone();
    app.view = View::Arrange;
    (app.arr_snap, app.arr_fixed, app.arr_zoom, app.arr_scroll) = (true, Some(0.5), 80.0, 0.0);
    (app.song.loop_start, app.song.loop_len) = (5.5, 1.625);
    app.finish_edit();
    let mut h = Harness::new(1400.0, 700.0);
    let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
    h.frame(vec![], &mut view);
    h.frame(vec![], &mut view);
    let e = h.rect_of(egui::Id::new("loop_e")).expect("the loop's end").center();
    h.drag(e, e - egui::vec2(160.0, 0.0), &mut view);
    assert_eq!((app.song.loop_start, app.song.loop_len), (5.5, 0.625));
}

/// An audio clip's waveform in the Arrangement is what it plays, in the track's lane and in a take
/// lane: past the loop's end from the loop's start again, from its offset and its Start marker, and
/// nothing after its End (#1379).
#[test]
fn a_waveform_is_drawn_as_it_plays() {
    // (loop start, start marker, end marker, looping, offset, length)
    let cases = [(4.0, 0.0, 0.0, true, 0.0, 16.0), (2.0, 3.0, 0.0, true, 0.0, 14.0), (4.0, 0.0, 0.0, true, 5.0, 12.0), (0.0, 2.0, 6.0, false, 1.0, 8.0), (0.0, 0.0, 0.0, true, 3.0, 12.0)];
    for (loop_start, start_marker, end_marker, looping, offset, len) in cases {
        for take in [false, true] {
            let mut app = new_app();
            let i = app.song.add_track(TrackKind::Audio, 1);
            let mut c = Clip::midi("a", [200, 40, 40], 8.0);
            // (beat k at the level 0.1 (k + 1))
            let x: Vec<f32> = (0..32_000).map(|n| 0.1 * (n / 4_000 + 1) as f32 * if n % 2 == 0 { 1.0 } else { -1.0 }).collect();
            c.audio = Some(AudioRef { path: "x.wav".into(), data: Some(Arc::new(AudioData::new(8_000.0, vec![x]))) });
            c.gain_db = 0.0;
            (c.loop_start, c.start_marker, c.end_marker, c.looping) = (loop_start, start_marker, end_marker, looping);
            let placed = ArrClip { offset, ..ArrClip::new(0.0, len, c.clone()) };
            let (h, left) = drawn_clip(&mut app, i, placed, take);
            // each beat's level as it plays, and as drawn (the waveform's upright lines, one a pixel)
            let beats: Vec<(f64, f32)> = (0..len as usize)
                .map(|b| {
                    let x = left + (b as f32 + 0.5) * 40.0;
                    let drawn = h.lines.iter().filter(|(l, _)| l[0].x == l[1].x && (l[0].x - x).abs() < 4.0).map(|(l, _)| (l[1].y - l[0].y).abs()).fold(0.0f32, f32::max);
                    let p = crate::model::clip_pos(&c, offset + b as f64);
                    (if p < crate::model::clip_end(&c) { p + 1.0 } else { 0.0 }, drawn)
                })
                .collect();
            for a in &beats {
                for b in beats.iter().filter(|b| a.0 > b.0) {
                    assert!(a.1 > b.1 + 0.2, "loop from {loop_start} ({looping}), start {start_marker}, end {end_marker}, offset {offset}, take lane {take}: {a:?} above {b:?} in {beats:?}");
                }
            }
        }
    }
}
