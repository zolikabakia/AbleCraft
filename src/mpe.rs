//! The Clip View's MPE tab: each note's own expression. The upper part shows the clip's notes
//! (click one to pick it; a note with expression carries a small mark and its pitch curve);
//! below are the picked note's three lanes - Pitch (semitones), Slide and Pressure - across
//! the note's length. Click a lane to add a point, drag a point to move it, double-click a
//! point to remove it; Clear empties a lane. Played back, the curves reach the instrument as
//! pitch bend, CC 74 and pressure.

use crate::app::App;
use crate::model::{Clip, EXPR_LANES, EXPR_PTS};
use crate::widgets::*;
use egui::{Align2, Color32, FontId, Id, Rect, Sense, Shape, Stroke, pos2, vec2};

/// How many steps a note's pitch curve is drawn in, for a note `width` points wide: one per two
/// points, at most 16 - none for a note under 6 points, too narrow to show a curve (#448).
fn curve_steps(width: f32) -> usize {
    if width.is_finite() && width >= 6.0 { ((width / 2.0) as usize).min(16) } else { 0 }
}

impl App {
    /// Draws the MPE tab in `r`; true when the clip changed.
    pub fn mpe_editor(&mut self, ui: &mut egui::Ui, r: Rect, nc: &mut Clip) -> bool {
        let mut changed = false;
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, crate::theme::g(40));
        let len = nc.length.max(nc.notes.iter().map(|n| n.start + n.len).fold(0.0, f64::max)).max(0.25);
        let col = rgb(nc.color);

        // ---- the notes
        let top = Rect::from_min_max(r.min + vec2(80.0, 6.0), pos2(r.right() - 8.0, r.top() + (r.height() * 0.38).max(60.0)));
        p.rect_filled(top, crate::theme::rr(2.0), crate::theme::g(30));
        p.text(pos2(r.left() + 8.0, top.top() + 8.0), Align2::LEFT_CENTER, "Notes", FontId::proportional(12.0), TEXT());
        let (lo, hi) = nc.notes.iter().fold((127u8, 0u8), |(a, b), n| (a.min(n.pitch), b.max(n.pitch)));
        let (lo, hi) = if lo > hi { (60, 72) } else { (lo.saturating_sub(1), hi.saturating_add(1).min(127)) };
        let rows = (hi - lo + 1) as f32;
        let row_h = (top.height() / rows).clamp(2.0, 14.0);
        let b2x = |b: f64| top.left() + (b / len) as f32 * top.width();
        let p2y = |pitch: u8| top.bottom() - ((pitch - lo) as f32 + 1.0) * (top.height() / rows);
        let bar = self.song.clip_bar_len(nc).max(1.0 / 16.0);
        // (counted, not summed - a step too small for a huge length never ends - and at most
        // one line per two pixels)
        let lines = (len / bar.max(1e-6)).floor().max(0.0) as usize;
        let every = (lines / (top.width() / 2.0).max(1.0) as usize).max(1);
        for k in (0..=lines).step_by(every) {
            let x = b2x(k as f64 * bar);
            p.line_segment([pos2(x, top.top()), pos2(x, top.bottom())], Stroke::new(1.0, crate::theme::g(46)));
        }
        let picked = self.sel.notes().first().copied().filter(|k| *k < nc.notes.len());
        let tresp = crate::craftpress::press_sense(ui, Id::new("mpe_notes"), top, "Notes", Sense::click());
        for (k, n) in nc.notes.iter().enumerate() {
            let nr = Rect::from_min_size(pos2(b2x(n.start), p2y(n.pitch)), vec2((n.len / len) as f32 * top.width(), row_h.max(3.0) - 1.0));
            let on = picked == Some(k);
            p.rect_filled(nr, crate::theme::rr(1.0), if on { mix(col, Color32::WHITE, 0.35) } else { shade(col, 0.8) });
            if on {
                p.rect_stroke(nr, crate::theme::rr(1.0), Stroke::new(1.0, Color32::WHITE), egui::StrokeKind::Outside);
            }
            // (only the notes in view, and a curve only where it can show: a note too narrow
            // for one gets just its mark - thousands of tiny notes built and drew a 17-point line
            // each, every frame - #448)
            if !n.expr.is_empty() && nr.intersects(top) {
                let steps = curve_steps(nr.width());
                if steps > 0 {
                    // its pitch curve over the bar (within a few pixels of the bar: a full
                    // 12-semitone bend reaches 10 px)
                    let pts: Vec<egui::Pos2> = (0..=steps).map(|i| i as f32 / steps as f32).map(|t| pos2(nr.left() + t * nr.width(), nr.center().y - n.expr.value(0, t).unwrap_or(0.0) / 12.0 * 10.0)).collect();
                    p.add(Shape::line(pts, Stroke::new(1.2, Color32::WHITE)));
                }
                // and a mark at the start
                p.circle_filled(pos2(nr.left() + 2.0, nr.top() + 2.0), 2.0, Color32::WHITE);
            }
        }
        if tresp.clicked()
            && let Some(pp) = tresp.interact_pointer_pos() {
                let hit = nc.notes.iter().enumerate().filter(|(_, n)| {
                    let x0 = b2x(n.start);
                    let x1 = b2x(n.start + n.len).max(x0 + 3.0);
                    let y = p2y(n.pitch);
                    pp.x >= x0 && pp.x <= x1 && pp.y >= y - 1.0 && pp.y <= y + row_h.max(3.0) + 1.0
                }).map(|(k, _)| k).next_back();
                self.sel.set_notes(hit.into_iter().collect());
            }
        self.hint(&tresp, "Notes", "Click a note to draw its expression in the lanes below.");

        // ---- the picked note's lanes
        let lanes_r = Rect::from_min_max(pos2(r.left(), top.bottom() + 8.0), pos2(r.right() - 8.0, r.bottom() - 6.0));
        let Some(k) = self.sel.notes().first().copied().filter(|k| *k < nc.notes.len()) else {
            p.text(lanes_r.center(), Align2::CENTER_CENTER, "Pick a note above to draw its pitch, slide and pressure.", FontId::proportional(12.5), DIM());
            return changed;
        };
        let lane_h = (lanes_r.height() / 3.0).max(30.0);
        let note = nc.notes[k];
        for (l, (name, vlo, vhi)) in EXPR_LANES.iter().enumerate() {
            let row = Rect::from_min_size(pos2(lanes_r.left(), lanes_r.top() + l as f32 * lane_h), vec2(lanes_r.width(), lane_h - 6.0));
            let area = Rect::from_min_max(pos2(row.left() + 80.0, row.top()), row.max);
            p.rect_filled(area, crate::theme::rr(2.0), crate::theme::g(30));
            p.text(pos2(row.left() + 8.0, row.top() + 8.0), Align2::LEFT_CENTER, *name, FontId::proportional(12.0), TEXT());
            // Clear
            let cr = Rect::from_min_size(pos2(row.left() + 8.0, row.top() + 20.0), vec2(48.0, 15.0));
            let cresp = crate::craftpress::press_sense(ui, Id::new(("mpe_clear", l)), cr, "Clear", Sense::click());
            p.rect_filled(cr, crate::theme::rr(6.0), if cresp.hovered() { crate::theme::g(64) } else { FIELD() });
            p.text(cr.center(), Align2::CENTER_CENTER, "Clear", FontId::proportional(10.5), crate::theme::ink(TEXT(), FIELD()));
            if cresp.clicked() && nc.notes[k].expr.n[l] > 0 {
                nc.notes[k].expr.n[l] = 0;
                changed = true;
            }
            // quarter lines, and the resting line (no bend / half slide)
            for q in 1..4 {
                let x = area.left() + area.width() * q as f32 / 4.0;
                p.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.0, crate::theme::g(44)));
            }
            let v2y = |v: f32| area.bottom() - (v - vlo) / (vhi - vlo) * area.height();
            let y2v = |y: f32| (vlo + (area.bottom() - y) / area.height() * (vhi - vlo)).clamp(*vlo, *vhi);
            let rest = if l == 1 { 0.5 } else { 0.0 };
            p.line_segment([pos2(area.left(), v2y(rest)), pos2(area.right(), v2y(rest))], Stroke::new(1.0, crate::theme::g(60)));
            p.text(pos2(area.left() + 3.0, area.top() + 7.0), Align2::LEFT_CENTER, fmt_val(l, *vhi), FontId::proportional(9.5), DIM());
            p.text(pos2(area.left() + 3.0, area.bottom() - 7.0), Align2::LEFT_CENTER, fmt_val(l, *vlo), FontId::proportional(9.5), DIM());
            let t2x = |t: f32| area.left() + t * area.width();
            let x2t = |x: f32| ((x - area.left()) / area.width()).clamp(0.0, 1.0);
            let e = nc.notes[k].expr;
            let pts = e.lane(l);
            if !pts.is_empty() {
                let mut line = vec![pos2(area.left(), v2y(pts[0][1]))];
                line.extend(pts.iter().map(|q| pos2(t2x(q[0]), v2y(q[1]))));
                line.push(pos2(area.right(), v2y(pts[pts.len() - 1][1])));
                p.add(Shape::line(line, Stroke::new(1.6, ACCENT())));
                for q in pts {
                    p.circle_filled(pos2(t2x(q[0]), v2y(q[1])), 3.5, Color32::WHITE);
                }
            }
            // editing: click adds, drag moves, double-click removes
            let resp = ui.interact(area, Id::new(("mpe_lane", l)), Sense::click_and_drag());
            let near = |pp: egui::Pos2| e.lane(l).iter().enumerate().map(|(i, q)| (i, pos2(t2x(q[0]), v2y(q[1])).distance(pp))).filter(|(_, d)| *d < 8.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
            let grab_id = Id::new(("mpe_grab", l));
            if let Some(pp) = resp.interact_pointer_pos() {
                if resp.double_clicked() {
                    if let Some(i) = near(pp) {
                        nc.notes[k].expr.remove(l, i);
                        changed = true;
                    }
                } else if resp.clicked() {
                    if near(pp).is_none() && nc.notes[k].expr.add(l, x2t(pp.x), y2v(pp.y)).is_some() {
                        changed = true;
                    }
                } else if resp.drag_started() {
                    // (the point under the press, not where a quick flick has taken the pointer)
                    let at = ui.input(|i| i.pointer.press_origin()).unwrap_or(pp);
                    let i = near(at).or_else(|| nc.notes[k].expr.add(l, x2t(at.x), y2v(at.y)));
                    // (the grab holds its note too: picked another way mid-drag - an
                    // assistant, an undo - the drag stops instead of moving that note's point)
                    let grab = i.map(|i| (k, note.pitch, note.start.to_bits(), i));
                    ui.ctx().data_mut(|d| d.insert_temp(grab_id, grab));
                    changed |= i.is_some();
                } else if resp.dragged()
                    && let Some((gk, gp, gs, i)) = ui.ctx().data(|d| d.get_temp::<Option<(usize, u8, u64, usize)>>(grab_id)).flatten() {
                        if (gk, gp, gs) == (k, note.pitch, note.start.to_bits()) {
                            nc.notes[k].expr.set(l, i, x2t(pp.x), y2v(pp.y));
                            changed = true;
                        } else {
                            ui.ctx().data_mut(|d| d.insert_temp::<Option<(usize, u8, u64, usize)>>(grab_id, None));
                        }
                    }
            }
            if let Some(pp) = resp.hover_pos() {
                let t = x2t(pp.x);
                let at = note.start + t as f64 * note.len;
                self.info = Some((format!("{name} (MPE)"), format!("{} at {:.0}% through the note (beat {:.2}). Click to add a point (up to {EXPR_PTS}), drag to move one, double-click one to remove it.", fmt_val(l, y2v(pp.y)), t * 100.0, at + 1.0)));
            }
        }
        changed
    }
}

/// A lane value in words: semitones for pitch, percent for slide and pressure.
fn fmt_val(lane: usize, v: f32) -> String {
    if lane == 0 { format!("{v:+.1} st") } else { format!("{:.0}%", v * 100.0) }
}

/// The MPE tab on a clip of a huge length: its bar lines are counted and thinned to one per
/// two pixels, so a frame draws a few hundred of them, not one per bar (#197: with a step of
/// nothing, or a length out of reach, the window froze).
#[cfg(test)]
mod huge_clip_tests {
    use super::*;

    #[test]
    fn a_huge_clip_draws_a_bounded_number_of_lines() {
        let mut app = App::for_tests();
        let mut clip = Clip::midi("long", [0, 0, 0], 1_000_000.0);
        clip.sig = Some((0, 4));
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1200.0, 700.0));
        let ctx = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(area), ..Default::default() };
        let t0 = std::time::Instant::now();
        let mut out = ctx.run_ui(input, |ui| {
            let _ = app.mpe_editor(ui, area, &mut clip);
        });
        out.textures_delta.clear();
        let shapes = out.shapes.len();
        assert!(shapes < 5_000, "a bounded number of shapes: {shapes}");
        assert!(t0.elapsed().as_secs() < 5, "drawn at once");
    }

    /// The points of every line drawn by the MPE tab for `clip` (the pitch curves among them).
    fn curve_points(clip: &mut Clip) -> usize {
        let mut app = App::for_tests();
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1200.0, 700.0));
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| {
            let _ = app.mpe_editor(ui, area, clip);
        });
        out.textures_delta.clear();
        fn count(s: &Shape) -> usize {
            match s {
                Shape::Path(p) if p.points.len() >= 4 => p.points.len(),
                Shape::Vec(v) => v.iter().map(count).sum(),
                _ => 0,
            }
        }
        out.shapes.iter().map(|c| count(&c.shape)).sum()
    }

    /// A clip with thousands of tiny MPE notes draws no curve for notes too narrow to show one
    /// (every note built and drew a 17-point line each frame, #448); a note wide enough still
    /// gets its whole curve.
    #[test]
    fn tiny_mpe_notes_draw_no_curves_and_wide_ones_do() {
        use crate::model::Note;
        let note = |start: f64, len: f64| {
            let mut n = Note { pitch: 60, start, len, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
            n.expr.add(0, 0.5, -1.0);
            n
        };
        let mut tiny = Clip::midi("tiny", [0, 0, 0], 250.0);
        tiny.notes = (0..5_000).map(|k| note(k as f64 * 0.05, 0.04)).collect();
        let points = curve_points(&mut tiny);
        assert!(points < 2_000, "5,000 notes a fraction of a pixel wide: {points} curve points");
        let mut wide = Clip::midi("wide", [0, 0, 0], 4.0);
        wide.notes = vec![note(0.0, 2.0)];
        assert!(curve_points(&mut wide) >= 17, "a wide note keeps its curve");
    }
}

/// MPE point drags through the real editor (headless, pointer events): a quick flick moves the
/// point under the press instead of adding one where the flick ended (#443), and a drag stops
/// when another note is picked meanwhile instead of moving that note's point (#499).
#[cfg(test)]
mod point_drag_tests {
    use super::*;
    use crate::model::Note;

    const AREA: Rect = Rect { min: egui::Pos2 { x: 0.0, y: 0.0 }, max: egui::Pos2 { x: 1200.0, y: 700.0 } };

    /// Where lane `l`'s drawing area is (as `mpe_editor` lays it out in `AREA`).
    fn lane_area(l: usize) -> Rect {
        let top_bottom = AREA.top() + (AREA.height() * 0.38).max(60.0);
        let lanes = Rect::from_min_max(pos2(AREA.left(), top_bottom + 8.0), pos2(AREA.right() - 8.0, AREA.bottom() - 6.0));
        let lane_h = (lanes.height() / 3.0).max(30.0);
        let row = Rect::from_min_size(pos2(lanes.left(), lanes.top() + l as f32 * lane_h), vec2(lanes.width(), lane_h - 6.0));
        Rect::from_min_max(pos2(row.left() + 80.0, row.top()), row.max)
    }

    fn clip_with(points: &[(f32, f32)]) -> Clip {
        let mut c = Clip::midi("mpe", [0, 0, 0], 4.0);
        for pitch in [60u8, 64] {
            let mut n = Note { pitch, start: 0.0, len: 4.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
            for &(t, v) in points {
                n.expr.add(1, t, v);
            }
            c.notes.push(n);
        }
        c
    }

    fn run(app: &mut App, ctx: &egui::Context, clip: &mut Clip, k: usize, events: Vec<egui::Event>, between: impl FnOnce(&mut App)) {
        between(app);
        let input = egui::RawInput { events, time: Some(k as f64 * 0.05), screen_rect: Some(AREA), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let _ = app.mpe_editor(ui, AREA, clip);
        });
        out.textures_delta.clear();
    }

    fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    #[test]
    fn a_quick_flick_moves_the_point_it_began_on() {
        let mut app = App::for_tests();
        app.sel.set_notes(vec![0]);
        let mut clip = clip_with(&[(0.5, 0.5)]);
        let ctx = egui::Context::default();
        let a = lane_area(1);
        let at = pos2(a.left() + a.width() * 0.5, a.bottom() - 0.5 * a.height());
        run(&mut app, &ctx, &mut clip, 0, vec![egui::Event::PointerMoved(at)], |_| {});
        run(&mut app, &ctx, &mut clip, 1, vec![button(at, true)], |_| {});
        // one frame later the pointer is already far off (a flick)
        let far = pos2(at.x + 80.0, at.y - 30.0);
        run(&mut app, &ctx, &mut clip, 2, vec![egui::Event::PointerMoved(far)], |_| {});
        let farther = pos2(far.x + 10.0, far.y);
        run(&mut app, &ctx, &mut clip, 3, vec![egui::Event::PointerMoved(farther)], |_| {});
        run(&mut app, &ctx, &mut clip, 4, vec![button(farther, false)], |_| {});
        let lane = clip.notes[0].expr.lane(1);
        assert_eq!(lane.len(), 1, "no point added: {lane:?}");
        assert!(lane[0][0] > 0.52, "the point moved along: {lane:?}");
    }

    #[test]
    fn a_drag_stops_when_another_note_is_picked() {
        let mut app = App::for_tests();
        app.sel.set_notes(vec![0]);
        let mut clip = clip_with(&[(0.5, 0.5)]);
        let ctx = egui::Context::default();
        let a = lane_area(1);
        let at = pos2(a.left() + a.width() * 0.5, a.bottom() - 0.5 * a.height());
        run(&mut app, &ctx, &mut clip, 0, vec![egui::Event::PointerMoved(at)], |_| {});
        run(&mut app, &ctx, &mut clip, 1, vec![button(at, true)], |_| {});
        for s in 1..=3 {
            run(&mut app, &ctx, &mut clip, 1 + s, vec![egui::Event::PointerMoved(pos2(at.x + s as f32 * 10.0, at.y))], |_| {});
        }
        // the other note picked mid-drag (an assistant, an undo...)
        let before = clip.notes[1].expr.lane(1).to_vec();
        for s in 4..=8 {
            run(&mut app, &ctx, &mut clip, 1 + s, vec![egui::Event::PointerMoved(pos2(at.x + s as f32 * 10.0, at.y - s as f32 * 4.0))], |app| app.sel.set_notes(vec![1]));
        }
        run(&mut app, &ctx, &mut clip, 20, vec![button(at, false)], |_| {});
        assert_eq!(clip.notes[1].expr.lane(1), &before[..], "the other note's point stays put");
    }
}
