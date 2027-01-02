//! The Clip View's left panel (Clip, Launch, Pitch & Time, Transform sections), the editor's
//! top bar (zoom, Fold, Scale, Highlight Scale, Notes/Envelopes/MPE, grid) and the velocity bar.

use crate::app::App;
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, FontId, Id, Rect, Sense, Shape, Stroke, pos2, vec2};

#[allow(non_snake_case)]
fn SEC_BG() -> Color32 {
    crate::theme::g(70)
}
#[allow(non_snake_case)]
fn FLD() -> Color32 {
    crate::theme::g(36)
}
#[allow(non_snake_case)]
fn TXT() -> Color32 {
    crate::theme::g(205)
}
#[allow(non_snake_case)]
fn LBL() -> Color32 {
    crate::theme::g(190)
}

/// A tiny xorshift for Humanize and Randomize.
fn rnd(state: &mut u64) -> f64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    (x % 10_000) as f64 / 10_000.0
}

fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1
}

/// A flat button like the panel's ("Duplicate", "Invert", "Reverse"...).
fn flat_btn(ui: &mut egui::Ui, r: Rect, id: Id, text: &str, on: bool, enabled: bool) -> egui::Response {
    let resp = crate::craftpress::press_sense(ui, id, r, text, if enabled { Sense::CLICK } else { Sense::hover() });
    let p = ui.painter();
    let fill = if on { ACCENT() } else if resp.hovered() && enabled { crate::theme::g(64) } else { FLD() };
    p.rect_filled(r, crate::theme::rr(8.0), fill);
    if !on {
        // the Craft apps' hairline edge, brighter under the pointer
        let edge = crate::theme::g(if resp.hovered() && enabled { 110 } else { 64 });
        p.rect_stroke(r, crate::theme::rr(8.0), Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    }
    let col = if on { crate::theme::btn_text(ACCENT()) } else if enabled { crate::theme::ink(TXT(), fill) } else { crate::theme::ink_dim(crate::theme::g(100), fill) };
    p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), col);
    resp
}

/// The small "Set" button beside a marker's label (right end of its column): it puts the
/// marker where the playing clip is now; greyed while the clip isn't playing.
fn set_btn(ui: &mut egui::Ui, col_x: f32, half: f32, y: f32, id: &str, enabled: bool) -> egui::Response {
    let r = Rect::from_min_size(pos2(col_x + half - 26.0, y + 1.0), vec2(26.0, 13.0));
    let resp = crate::craftpress::press_sense(ui, Id::new(id), r, "Set", if enabled { Sense::CLICK } else { Sense::hover() });
    let p = ui.painter();
    let fill = if resp.hovered() && enabled { crate::theme::g(64) } else { FLD() };
    p.rect_filled(r, crate::theme::rr(6.0), fill);
    let col = if enabled { crate::theme::ink(TXT(), fill) } else { crate::theme::ink_dim(crate::theme::g(100), fill) };
    p.text(r.center(), Align2::CENTER_CENTER, "Set", FontId::proportional(10.5), col);
    resp
}

/// A dark field showing a value; drag up/down to change. Returns the step count.
fn drag_field(ui: &mut egui::Ui, r: Rect, id: Id, text: &str, px: f32) -> (egui::Response, i32) {
    let resp = ui.interact(r, id, Sense::CLICK | Sense::DRAG);
    // (like the control bar's: an endless drag, quicker when the mouse moves quickly)
    let dy = crate::widgets::endless_drag_dy(ui, &resp, id);
    let steps = crate::widgets::drag_step_count(ui, &resp, id.with("acc"), dy * crate::widgets::drag_speed(dy), px);
    let p = ui.painter();
    let fill = if resp.hovered() { crate::theme::g(44) } else { FLD() };
    p.rect_filled(r, crate::theme::rr(2.0), fill);
    p.rect_stroke(r, crate::theme::rr(2.0), Stroke::new(1.0, crate::theme::g(if resp.hovered() { 110 } else { 60 })), egui::StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), crate::theme::ink(TXT(), fill));
    (resp, steps)
}

fn chooser(ui: &mut egui::Ui, r: Rect, id: Id, text: &str, enabled: bool) -> egui::Response {
    let resp = crate::craftpress::press_sense(ui, id, r, text, Sense::CLICK);
    let p = ui.painter();
    let fill = if resp.hovered() && enabled { crate::theme::g(44) } else { FLD() };
    p.rect_filled(r, crate::theme::rr(2.0), fill);
    p.rect_stroke(r, crate::theme::rr(2.0), Stroke::new(1.0, crate::theme::g(if resp.hovered() && enabled { 110 } else { 60 })), egui::StrokeKind::Inside);
    let col = if enabled { crate::theme::ink(TXT(), fill) } else { crate::theme::ink_dim(crate::theme::g(105), fill) };
    // (the text stops short of the chevron: a long name ran under it)
    let text_r = Rect::from_min_max(r.min, pos2((r.right() - 14.0).max(r.left()), r.bottom()));
    p.with_clip_rect(text_r).text(pos2(r.left() + 4.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.0), col);
    // the Craft apps' chevron
    let c = pos2(r.right() - 7.0, r.center().y);
    crate::widgets::chevron(p, c, col, 1.4);
    resp
}

/// One column of the clip panel (a wider panel shows its sections side by side).
pub const CLIP_COL_W: f32 = 214.0;

fn label(p: &egui::Painter, at: egui::Pos2, t: &str) {
    p.text(at, Align2::LEFT_CENTER, t, FontId::proportional(12.0), LBL());
}

/// The clip panel's columns when it is wide: each column's height so far, how many sections are
/// placed, and the column the last one went in.
struct Cols {
    col_y: Vec<f32>,
    sec_i: usize,
    cur: usize,
}

impl Cols {
    /// The next shown section goes in the next column when the panel is wide: the height `y`
    /// reached is kept for the column it was in, and `y` becomes the next column's. Its number.
    fn next(&mut self, y: &mut f32) -> usize {
        self.col_y[self.cur] = *y;
        let c = self.sec_i % self.col_y.len();
        self.sec_i += 1;
        self.cur = c;
        *y = self.col_y[c];
        c
    }
}

impl App {
    /// The root-note menu's items (`names` for C .. B): picking one sets the Set's key.
    pub(crate) fn key_menu_items(&mut self, ui: &mut egui::Ui, names: &[&str]) {
        for (k, name) in names.iter().enumerate() {
            if ui.selectable_label(self.song.key as usize % 12 == k, *name).clicked() {
                self.song.key = k as u8;
                self.changed();
                ui.close();
            }
        }
    }

    /// The note editor's grid menu items: picking one sets the grid.
    fn grid_menu_items(&mut self, ui: &mut egui::Ui) {
        for (lab, g) in GRIDS {
            if ui.selectable_label((self.pr_grid - g).abs() < 1e-9, lab).clicked() {
                self.pr_grid = g;
                ui.close();
            }
        }
    }

    /// The time signature the shown clip `c` counts in: its own, else the one in force where it lies
    /// in the Arrangement, else the Set's. (The panel and the note editor counted a clip past a
    /// signature change in the Set's first one - #1563.)
    pub(crate) fn shown_sig(&self, c: &Clip) -> (u32, u32) {
        c.sig.unwrap_or_else(|| {
            let at = match self.shown_clip() {
                Some(crate::app::ClipSel::Arr(t, i)) => self.song.tracks.get(t).and_then(|t| t.arrangement.get(i)).map(|a| a.start),
                _ => None,
            };
            at.map_or((self.song.sig_num, self.song.sig_den), |at| self.song.sig_at(at))
        })
    }

    /// How long a bar of the shown clip `c` is, in beats (`shown_sig`).
    pub(crate) fn shown_bar_len(&self, c: &Clip) -> f64 {
        let (num, den) = self.shown_sig(c);
        (num.max(1) as f64 * 4.0 / den.max(1) as f64).max(0.0625)
    }

    /// A Transform or Generate tool run on the clip's notes (the selected ones, or all) in the
    /// Set's scale and key, with the settings `vals`: the selection is let go and the status
    /// says what it did.
    fn run_note_tool(&mut self, nc: &mut Clip, tool: &crate::transform::Tool, vals: &[i32], changed: &mut bool) {
        let tgt = self.target_notes(nc);
        let in_scale = |pp: u8| self.song.in_scale(pp);
        let ctx = crate::transform::Ctx { in_scale: &in_scale, root: self.song.key, bar: self.shown_bar_len(nc) };
        let msg = (tool.run)(nc, &tgt, vals, &ctx);
        self.sel.notes_mut().clear();
        self.status = msg;
        *changed = true;
    }

    /// Indices of the notes an edit applies to: the selection, or every note.
    pub(crate) fn target_notes(&self, c: &Clip) -> Vec<usize> {
        if self.sel.notes().is_empty() {
            return (0..c.notes.len()).collect();
        }
        // (only notes the clip still has, each once: the tools index the notes directly)
        let mut v: Vec<usize> = self.sel.notes().iter().copied().filter(|i| *i < c.notes.len()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// A tool's settings, two to a row (a label above each field; drag to change, Choice
    /// settings open a list), then its action button. Returns the settings when it is clicked.
    #[allow(clippy::too_many_arguments)]
    fn tool_params(&mut self, ui: &mut egui::Ui, p: &egui::Painter, lx: f32, rx: f32, half: f32, y: &mut f32, key: &str, tool: &crate::transform::Tool, action: &str, nc: &mut Clip, changed: &mut bool) -> Option<Vec<i32>> {
        use crate::transform::{Fmt, fmt_value};
        // each clip keeps its own settings for every tool; a clip that never used this tool
        // starts from the ones used last (anywhere)
        let skey = format!("{key}:{}", tool.name);
        let saved: Option<Vec<i32>> = nc.tool_get(&skey).map(|v| v.to_vec());
        let mut vals: Vec<i32> = vec![];
        let mut shown: Vec<i32> = vec![];
        for (k, prm) in tool.params.iter().enumerate() {
            let id = Id::new(("toolp", key, tool.name, k));
            let last: i32 = ui.ctx().data(|d| d.get_temp(id).unwrap_or(prm.default));
            let mut v: i32 = saved.as_ref().and_then(|s| s.get(k).copied()).unwrap_or(last);
            shown.push(v);
            let col_x = if k % 2 == 0 { lx } else { rx };
            if k % 2 == 0 {
                label(p, pos2(lx, *y + 7.0), prm.name);
                if let Some(next) = tool.params.get(k + 1) {
                    label(p, pos2(rx, *y + 7.0), next.name);
                }
                *y += 15.0;
            }
            let fr = Rect::from_min_size(pos2(col_x, *y), vec2(half, 16.0));
            match prm.fmt {
                Fmt::Choice(items) => {
                    let cresp = chooser(ui, fr, id.with("c"), &fmt_value(prm, v), true);
                    egui::Popup::menu(&cresp).style(crate::menus::themed_popup).show(|ui| {
                        for (i, it) in items.iter().enumerate() {
                            if ui.selectable_label(v == i as i32, *it).clicked() {
                                v = i as i32;
                                ui.close();
                            }
                        }
                    });
                }
                Fmt::Step => {
                    let cresp = chooser(ui, fr, id.with("c"), &fmt_value(prm, v), true);
                    egui::Popup::menu(&cresp).style(crate::menus::themed_popup).show(|ui| {
                        for (i, st) in crate::transform::STEPS.iter().enumerate() {
                            if ui.selectable_label(v == i as i32, st.0).clicked() {
                                v = i as i32;
                                ui.close();
                            }
                        }
                    });
                }
                _ => {
                    let span = (prm.max - prm.min).max(1) as f32;
                    let px = (300.0 / span).clamp(1.0, 10.0);
                    let (fresp, ds) = drag_field(ui, fr, id.with("f"), &fmt_value(prm, v), px);
                    v = (v + ds).clamp(prm.min, prm.max);
                    if fresp.double_clicked() {
                        v = prm.default;
                    }
                }
            }
            ui.ctx().data_mut(|d| d.insert_temp(id, v));
            vals.push(v);
            if k % 2 == 1 || k + 1 == tool.params.len() {
                *y += 20.0;
            }
        }
        // stored on the clip only once they are changed here (just looking changes nothing)
        if vals != shown
            && nc.tool_set(&skey, vals.clone()) {
                *changed = true;
            }
        let br = Rect::from_min_size(pos2(rx, *y), vec2(half, 16.0));
        let b = flat_btn(ui, br, Id::new(("toolgo", key)), action, false, true);
        self.hint(&b, tool.name, tool.help);
        *y += 22.0;
        b.clicked().then_some(vals)
    }

    #[allow(clippy::too_many_arguments)]
    fn section(&mut self, ui: &mut egui::Ui, p: &egui::Painter, x: f32, w: f32, y: &mut f32, key: &str, title: &str) -> bool {
        // like the original: the arrow on the right opens or closes the section (and opening it
        // scrolls it into view); a click on the title only marks it, a double-click also toggles
        let r = Rect::from_min_size(pos2(x, *y), vec2(w, 20.0));
        let id = Id::new(("clipsec", key));
        let ar = Rect::from_min_max(pos2(r.right() - 22.0, r.top()), r.max);
        let resp = crate::craftpress::press_sense(ui, id.with("title"), Rect::from_min_max(r.min, pos2(ar.left(), r.bottom())), title, Sense::CLICK);
        let aresp = crate::craftpress::press_sense(ui, id.with("arrow"), ar, &format!("Fold {title}"), Sense::CLICK);
        let open: bool = ui.ctx().data(|d| d.get_temp(id).unwrap_or(key != "generate"));
        let focus_id = Id::new("clipsec_focus");
        let focused = ui.ctx().data(|d| d.get_temp::<String>(focus_id)).as_deref() == Some(key);
        p.rect_filled(r, 0.0, SEC_BG());
        p.rect_stroke(Rect::from_min_size(pos2(r.left() + 6.0, r.center().y - 4.0), vec2(8.0, 8.0)), crate::theme::rr(1.0), Stroke::new(1.0, LBL()), egui::StrokeKind::Inside);
        p.text(pos2(r.left() + 20.0, r.center().y), Align2::LEFT_CENTER, title, FontId::proportional(12.5), TXT());
        let c = ar.center();
        let tri = if open {
            vec![pos2(c.x - 4.5, c.y - 3.0), pos2(c.x + 4.5, c.y - 3.0), pos2(c.x, c.y + 3.0)]
        } else {
            vec![pos2(c.x + 3.0, c.y - 4.5), pos2(c.x + 3.0, c.y + 4.5), pos2(c.x - 3.0, c.y)]
        };
        p.add(Shape::convex_polygon(tri, if aresp.hovered() { crate::theme::g(255) } else { LBL() }, Stroke::NONE));
        if focused {
            focus_brackets(p, r.shrink(1.0));
        }
        if resp.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(focus_id, key.to_string()));
        }
        if aresp.clicked() || resp.double_clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(id, !open));
            if !open {
                // scroll the panel so the opened section starts at the top
                let origin: f32 = ui.ctx().data(|d| d.get_temp(Id::new("clippanel_origin")).unwrap_or(r.top()));
                ui.ctx().data_mut(|d| d.insert_temp(Id::new("clippanel_scroll_to"), (r.top() - origin).max(0.0)));
            }
        }
        self.hint(&aresp, title, if open { "Click to close this section." } else { "Click to open this section; the panel scrolls to it." });
        self.hint(&resp, title, "A section of the clip's settings. Click the arrow on the right (or double-click here) to open or close it.");
        *y += 24.0;
        open
    }

    /// The clip in the panel was stretched by `k`: where an Arrangement clip starts in it is on the
    /// same beats, so it moves along - a split or trimmed piece played another part of the
    /// recording, or other notes (#1255).
    fn stretch_place(&mut self, k: f64) {
        if let Some(crate::app::ClipSel::Arr(t, i)) = self.sel.clip()
            && let Some(c) = self.song.tracks.get_mut(t).and_then(|t| t.arrangement.get_mut(i))
        {
            c.offset *= k;
            // (and where the clip it was cut from began to play in it - #1737)
            c.chase_from *= k;
        }
    }

    /// The left-hand clip panel. `changed` is set when the clip was edited.
    pub fn clip_panel(&mut self, ui: &mut egui::Ui, r: Rect, nc: &mut Clip, changed: &mut bool) {
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, WIN());
        let midi = nc.audio.is_none();
        let bar = self.shown_bar_len(nc);
        // a wide panel (dragged out by its right edge) lays its sections side by side, one
        // column each, like the original's
        let full_w = r.width() - 4.0;
        let ncols = ((r.width() + 2.0) / CLIP_COL_W).floor().max(1.0) as usize;
        let place = |c: usize| -> (f32, f32, f32, f32, f32) {
            let x = r.left() + 2.0 + c as f32 * CLIP_COL_W;
            let w = if ncols > 1 { CLIP_COL_W - 6.0 } else { full_w };
            let half = (w - 18.0) * 0.5;
            let lx = x + 10.0;
            (x, w, half, lx, lx + half + 6.0)
        };
        let (mut x, mut w, mut half, mut lx, mut rx) = place(0);
        let vis = |ui: &egui::Ui, k: &str| ui.ctx().data(|d| d.get_temp::<bool>(Id::new(("clipsec_vis", k))).unwrap_or(true));
        let scroll_id = Id::new("clippanel_scroll");
        let mut scroll: f32 = ui.ctx().data(|d| d.get_temp(scroll_id).unwrap_or(0.0));
        // a section that was just opened asked to be scrolled to the top
        if let Some(to) = ui.ctx().data_mut(|d| d.remove_temp::<f32>(Id::new("clippanel_scroll_to"))) {
            scroll = to;
        }
        if ui.rect_contains_pointer(r) {
            scroll = (scroll - ui.input(|i| i.smooth_scroll_delta.y)).max(0.0);
        }
        let mut y = r.top() + 2.0 - scroll;
        // where the panel's content starts on screen, so an opened section can scroll itself in
        ui.ctx().data_mut(|d| d.insert_temp(Id::new("clippanel_origin"), y));

        // title strip in the clip's colour, with the clip's name
        let tr = Rect::from_min_size(pos2(x, y), vec2(full_w, 20.0));
        let col = rgb(nc.color);
        p.rect_filled(tr, 0.0, col);
        p.rect_stroke(Rect::from_min_size(pos2(tr.left() + 6.0, tr.center().y - 4.0), vec2(8.0, 8.0)), crate::theme::rr(1.0), Stroke::new(1.0, crate::theme::on_fill(col)), egui::StrokeKind::Inside);
        p.text(pos2(tr.left() + 20.0, tr.center().y), Align2::LEFT_CENTER, &nc.name, FontId::proportional(12.5), crate::theme::on_fill(col));
        let tresp = crate::craftpress::press_sense(ui, Id::new("clipname"), tr.intersect(r), "Clip", Sense::CLICK);
        // a double-click on the clip's name renames it (like Ctrl+R)
        if tresp.double_clicked()
            && let Some(sel) = self.sel.clip() {
                self.renaming = Some((crate::app::Rename::Clip(sel), nc.name.clone()));
            }
        egui::Popup::context_menu(&tresp).style(crate::menus::dark_menu).show(|ui| {
            ui.label("Clip Colour");
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(150.0);
                for c in CLIP_COLORS {
                    let (cr, cresp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::CLICK);
                    ui.painter().rect_filled(cr, crate::theme::rr(1.0), rgb(c));
                    if cresp.clicked() {
                        nc.color = c;
                        *changed = true;
                        ui.close();
                    }
                }
            });
            ui.separator();
            ui.label("Name");
            if ui.text_edit_singleline(&mut nc.name).changed() {
                *changed = true;
            }
        });
        self.hint(&tresp, "Clip", "The selected clip. Double-click to rename it; right-click to rename it or change its colour.");
        y += 24.0;

        // ---- Clip
        // the section buttons: each shows or hides a section of the panel
        {
            let secs: [(&str, &str, bool); 5] = [("clip", "Clip", true), ("launch", "Launch", true), ("pitchtime", "Pitch", midi), ("transform", "Transform", midi), ("generate", "Generate", midi)];
            let bw = full_w / 5.0;
            for (k, (key, label, avail)) in secs.iter().enumerate() {
                let br = Rect::from_min_size(pos2(r.left() + 2.0 + k as f32 * bw, y), vec2(bw - 2.0, 16.0));
                let on = vis(ui, key);
                let resp = crate::craftpress::press_sense(ui, Id::new(("clipsec_btn", *key)), br.intersect(r), label, Sense::CLICK);
                let fill = if on && *avail { crate::theme::g(70) } else if resp.hovered() { crate::theme::g(52) } else { crate::theme::g(40) };
                p.rect_filled(br, crate::theme::rr(2.0), fill);
                p.with_clip_rect(br).text(br.center(), Align2::CENTER_CENTER, *label, FontId::proportional(10.5), if *avail { if on { TXT() } else { LBL() } } else { crate::theme::g(90) });
                if resp.clicked() && *avail {
                    ui.ctx().data_mut(|d| d.insert_temp(Id::new(("clipsec_vis", *key)), !on));
                }
                self.hint(&resp, label, "Shows or hides this section of the clip panel. Drag the panel's right edge to lay the sections side by side.");
            }
            y += 20.0;
        }
        let mut cols = Cols { col_y: vec![y; ncols], sec_i: 0, cur: 0 };
        let shown = vis(ui, "clip");
        if shown {
            let c = cols.next(&mut y);
            (x, w, half, lx, rx) = place(c);
        }
        if shown && self.section(ui, &p, x, w, &mut y, "clip", "Clip") {
            label(&p, pos2(lx, y + 7.0), "Start");
            label(&p, pos2(rx, y + 7.0), "End");
            // where the playing clip is now (on the sixteenth grid), for the Set buttons
            let ph: Option<f64> = self.sel.clip().and_then(|s| self.clip_playhead(s, nc.length.max(nc.end_marker))).map(|b| (b * 4.0).round() / 4.0);
            let set_s = set_btn(ui, lx, half, y, "cp_set_start", ph.is_some());
            let set_e = set_btn(ui, rx, half, y, "cp_set_end", ph.is_some());
            self.hint(&set_s, "Set Start", "While the clip plays, puts its Start marker where it is now.");
            self.hint(&set_e, "Set End", "While the clip plays, puts its End (the loop end with Loop on) where it is now.");
            if let (true, Some(b)) = (set_s.clicked(), ph) {
                nc.start_marker = b.clamp(0.0, (crate::model::clip_end(nc) - 0.25).max(0.0));
                *changed = true;
            }
            if let (true, Some(b)) = (set_e.clicked(), ph) {
                if nc.looping {
                    nc.length = b.max(nc.loop_start + 0.25);
                } else {
                    nc.end_marker = b.max(crate::model::clip_start(nc) + 0.25);
                }
                *changed = true;
            }
            y += 15.0;
            // Start: where playback begins when the clip is launched (bar . beat . sixteenth)
            let st0 = crate::model::clip_start(nc);
            let st_text = {
                // (in whole sixteenths, as the bar counter shows them: never a fifth one)
                let (b, bt, six) = crate::widgets::bbs_parts(st0, bar);
                format!("{}.  {}.  {}", b + 1, bt + 1, six + 1)
            };
            let (sresp, ss) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_start"), &st_text, 6.0);
            if ss != 0 {
                let step = if ui.input(|i| i.modifiers.shift) { 1.0 } else { bar };
                nc.start_marker = (st0 + ss as f64 * step).clamp(0.0, (crate::model::clip_end(nc) - 0.25).max(0.0));
                *changed = true;
            }
            if sresp.double_clicked() {
                nc.start_marker = 0.0;
                *changed = true;
            }
            self.hint(&sresp, "Start", "Where the clip starts playing when launched: bar . beat . sixteenth. Drag up or down (Shift for single beats); double-click to go back to the beginning. After reaching the loop end it repeats from the loop start.");
            // End: with Loop on it is the loop end; with Loop off the clip's own End marker,
            // where a clip that plays once stops (it can lie past the loop)
            let end = crate::model::clip_end(nc);
            let (eresp, es) = drag_field(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_end"), &{
                let (b, bt, six) = crate::widgets::bbs_parts(end, bar);
                format!("{}.  {}.  {}", b + 1, bt + 1, six + 1)
            }, 6.0);
            if es != 0 {
                let step = if ui.input(|i| i.modifiers.shift) { 1.0 } else { bar };
                // (held at the shortest, or where it is when that is shorter: pulled down, a clip of
                // half a beat grew to a whole one - #1638)
                if nc.looping {
                    nc.length = (nc.length + es as f64 * step).max((nc.loop_start + 0.25).max(bar * 0.25).min(nc.length));
                } else {
                    nc.end_marker = (end + es as f64 * step).max((st0 + 0.25).min(end));
                }
                *changed = true;
            }
            if eresp.double_clicked() && !nc.looping {
                nc.end_marker = 0.0;
                *changed = true;
            }
            if nc.looping {
                self.hint(&eresp, "End", "With Loop on, where the loop ends: bar . beat . sixteenth. Drag up or down (Shift for single beats).");
            } else {
                self.hint(&eresp, "End", "Where the clip stops playing (Loop is off): bar . beat . sixteenth. Drag up or down (Shift for single beats); it can lie past the loop. Double-click to put it back at the loop end.");
            }
            y += 20.0;
            if midi {
                let dresp = flat_btn(ui, Rect::from_min_size(pos2(lx, y), vec2(w - 20.0, 16.0)), Id::new("cp_dupl"), "Duplicate", false, true);
                if dresp.clicked() {
                    crate::model::duplicate_loop(nc);
                    *changed = true;
                }
                self.hint(&dresp, "Duplicate Loop", "Doubles the loop and copies its notes into the new half.");
                y += 22.0;
            }
            let lresp = flat_btn(ui, Rect::from_min_size(pos2(lx, y), vec2(w - 20.0, 16.0)), Id::new("cp_loop"), "Loop", nc.looping, true);
            if lresp.clicked() {
                nc.looping = !nc.looping;
                *changed = true;
            }
            self.hint(&lresp, "Loop", "When on (orange), the clip repeats; when off it plays once.");
            y += 22.0;
            label(&p, pos2(lx, y + 7.0), "Position");
            label(&p, pos2(rx, y + 7.0), "Length");
            {
                let ph: Option<f64> = self.sel.clip().and_then(|s| self.clip_playhead(s, nc.length.max(nc.end_marker))).map(|b| (b * 4.0).round() / 4.0);
                let set_p = set_btn(ui, lx, half, y, "cp_set_pos", ph.is_some());
                let set_l = set_btn(ui, rx, half, y, "cp_set_len", ph.is_some());
                self.hint(&set_p, "Set Loop Position", "While the clip plays, moves the loop to start where it is now (keeping its length).");
                self.hint(&set_l, "Set Loop Length", "While the clip plays, ends the loop where it is now.");
                if let (true, Some(b)) = (set_p.clicked(), ph) {
                    let span = nc.length - nc.loop_start.clamp(0.0, nc.length);
                    nc.loop_start = b;
                    nc.length = b + if span > 0.0 { span } else { 0.25 };
                    *changed = true;
                }
                if let (true, Some(b)) = (set_l.clicked(), ph)
                    && b > nc.loop_start + 0.125 {
                        nc.length = b;
                        *changed = true;
                    }
            }
            y += 15.0;
            // Position: where the loop starts (bar . beat . sixteenth); Length: how long it is
            let pos_text = |b: f64| {
                let (bb, bt, six) = crate::widgets::bbs_parts(b, bar);
                format!("{}.  {}.  {}", bb + 1, bt + 1, six + 1)
            };
            let ls0 = nc.loop_start.clamp(0.0, (nc.length - 0.0625).max(0.0));
            let (presp, ps) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_pos"), &pos_text(ls0), 6.0);
            if ps != 0 {
                // the loop moves, keeping its length
                let step = if ui.input(|i| i.modifiers.shift) { 1.0 } else { bar };
                let span = nc.length - ls0;
                let ns = (ls0 + ps as f64 * step).max(0.0);
                nc.loop_start = ns;
                nc.length = ns + span;
                *changed = true;
            }
            self.hint(&presp, "Loop Position", "Where the clip's loop starts: bar . beat . sixteenth. Drag up or down (Shift for single beats); the loop keeps its length. The loop brace on the clip's ruler moves with it.");
            let span = nc.length - ls0;
            let (lresp, ls) = drag_field(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_len"), &loop_len_text(span, bar), 6.0);
            if ls != 0 {
                let step = if ui.input(|i| i.modifiers.shift) { 1.0 } else { bar };
                // (not below a quarter beat; one shorter already isn't made longer by it - #1844)
                nc.length = ls0 + (span + ls as f64 * step).max(0.25_f64.min(span));
                *changed = true;
            }
            self.hint(&lresp, "Loop Length", "Bars . beats . sixteenths. Drag up or down (Shift for single beats).");
            y += 24.0;
            label(&p, pos2(lx, y + 7.0), "Signature");
            label(&p, pos2(rx, y + 7.0), "Groove");
            y += 15.0;
            let sw = (half - 8.0) * 0.5;
            // the clip's own time signature (the Set's where it lies until changed): drag up or down
            let (cn, cd) = self.shown_sig(nc);
            let (nresp, ns) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(sw, 16.0)), Id::new("cp_sn"), &cn.to_string(), 8.0);
            p.text(pos2(lx + sw + 4.0, y + 8.0), Align2::CENTER_CENTER, "/", FontId::proportional(12.0), LBL());
            let (dresp, ds) = drag_field(ui, Rect::from_min_size(pos2(lx + sw + 8.0, y), vec2(sw, 16.0)), Id::new("cp_sd"), &cd.to_string(), 12.0);
            if ns != 0 || ds != 0 {
                // (every denominator a signature may have: 32 and 64 included, not taken for 4)
                let dens = [1u32, 2, 4, 8, 16, 32, 64];
                let di = dens.iter().position(|d| *d == cd).unwrap_or(2) as i32;
                let nn = (cn as i32 + ns).clamp(1, 99) as u32;
                let nd = dens[(di + ds).clamp(0, dens.len() as i32 - 1) as usize];
                nc.sig = Some((nn, nd));
                *changed = true;
            }
            if nresp.double_clicked() || dresp.double_clicked() {
                // back to the Set's signature
                nc.sig = None;
                *changed = true;
            }
            self.hint(&nresp, "Clip Signature", "Beats per bar in this clip (its note editor's bars follow it). Drag up or down; double-click to use the Set's signature again.");
            self.hint(&dresp, "Clip Signature", "The note value of one beat in this clip. Drag up or down; double-click to use the Set's signature again.");
            {
                // the clip's Groove Pool groove (played live; Commit writes it into the notes -
                // MIDI clips only; a warped audio clip follows it as it plays)
                let cw = 44.0;
                let cur = nc.groove.and_then(|g| self.song.groove_pool.get(g)).map(|g| g.groove.name.clone()).unwrap_or_else(|| "None".into());
                let gresp = chooser(ui, Rect::from_min_size(pos2(rx, y), vec2(half - cw - 3.0, 16.0)), Id::new("cp_groove"), &cur, true);
                egui::Popup::menu(&gresp).style(crate::menus::themed_popup).show(|ui| {
                    if ui.button("None").clicked() {
                        nc.groove = None;
                        *changed = true;
                        ui.close();
                    }
                    let pool: Vec<String> = self.song.groove_pool.iter().map(|g| g.groove.name.clone()).collect();
                    if !pool.is_empty() {
                        ui.separator();
                        for (gi, name) in pool.iter().enumerate() {
                            if ui.button(name).clicked() {
                                nc.groove = Some(gi);
                                *changed = true;
                                ui.close();
                            }
                        }
                    }
                    // the library's grooves: picking one adds it to the pool too
                    ui.separator();
                    let mut lib: Vec<crate::library::GrooveFile> = GROOVES.iter().map(|g| crate::model::swing_groove(g.0, g.1, g.2)).collect();
                    // (read once, not every frame the menu is open)
                    lib.extend(crate::library::user_grooves());
                    ui.menu_button("Add from Library", |ui| {
                        for g in lib {
                            if !pool.contains(&g.name) && ui.button(&g.name).clicked() {
                                let gi = self.add_to_groove_pool(g);
                                nc.groove = Some(gi);
                                *changed = true;
                                ui.close();
                            }
                        }
                    });
                    ui.separator();
                    if ui.button("Groove Pool...").clicked() {
                        self.show_groove_pool = true;
                        ui.close();
                    }
                });
                self.hint(&gresp, "Groove", "The groove this clip plays with, from the Set's Groove Pool. The notes stay as written; the groove shifts their timing and loudness as they play. Pick one from the library to add it to the pool.");
                let cr = Rect::from_min_size(pos2(rx + half - cw, y), vec2(cw, 16.0));
                let has = nc.groove.is_some() && midi;
                let cresp = crate::craftpress::press_sense(ui, Id::new("cp_commit"), cr, "Commit Groove", Sense::CLICK);
                let cfill = if has && cresp.hovered() { crate::theme::g(90) } else { FLD() };
                p.rect_filled(cr, crate::theme::rr(2.0), cfill);
                p.text(cr.center(), Align2::CENTER_CENTER, "Commit", FontId::proportional(11.0), if has { crate::theme::ink(crate::theme::g(220), cfill) } else { crate::theme::ink_dim(crate::theme::g(110), cfill) });
                if cresp.clicked() && has {
                    let (pool, amt) = (self.song.groove_pool.clone(), self.song.groove_amount);
                    if let Some(pg) = nc.groove.and_then(|g| pool.get(g)) {
                        nc.notes = crate::model::groove_notes(nc, pg, amt);
                        nc.groove = None;
                        *changed = true;
                    }
                }
                self.hint(&cresp, "Commit Groove", "Writes the groove into the clip's notes for good and takes it off the clip.");
            }
            y += 22.0;
            if midi {
                label(&p, pos2(lx, y + 7.0), "Scale");
                y += 15.0;
                let sr = Rect::from_min_size(pos2(lx, y), vec2(16.0, 16.0));
                let sresp = crate::craftpress::press_sense(ui, Id::new("cp_scale"), sr, "Scale Awareness", Sense::CLICK);
                p.rect_filled(sr, crate::theme::rr(2.0), if self.pr_scale { crate::theme::scale_key() } else { FLD() });
                p.text(sr.center(), Align2::CENTER_CENTER, "\u{266F}", FontId::proportional(11.0), if self.pr_scale { crate::theme::btn_text(crate::theme::scale_key()) } else { LBL() });
                if sresp.clicked() {
                    self.pr_scale = !self.pr_scale;
                }
                self.hint(&sresp, "Scale Awareness", "When on (purple), this clip's editor follows the Set's scale.");
                let kresp = chooser(ui, Rect::from_min_size(pos2(lx + 20.0, y), vec2(half - 20.0, 16.0)), Id::new("cp_root"), &self.song_key_label(), true);
                egui::Popup::menu(&kresp).style(crate::menus::themed_popup).show(|ui| self.key_menu_items(ui, &NOTE_NAMES));
                let scresp = chooser(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_scalename"), self.song.scale_name(), true);
                egui::Popup::menu(&scresp).style(crate::menus::themed_popup).show(|ui| {
                    for (si, s) in SCALES.iter().enumerate() {
                        if ui.selectable_label(self.song.scale as usize == si, s.0).clicked() {
                            self.song.scale = si as u8;
                            self.changed();
                            ui.close();
                        }
                    }
                });
                y += 22.0;
            } else if let Some(a) = &nc.audio {
                label(&p, pos2(lx, y + 7.0), "Gain");
                y += 15.0;
                let (gresp, gs) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_gain"), &format!("{:.1} dB", nc.gain_db), 3.0);
                if gs != 0 {
                    nc.gain_db = (nc.gain_db + gs as f32 * 0.5).clamp(-48.0, 24.0);
                    *changed = true;
                }
                if gresp.double_clicked() {
                    nc.gain_db = 0.0;
                    *changed = true;
                }
                self.hint(&gresp, "Clip Gain", "The audio clip's level. Drag up or down; double-click for 0 dB.");
                let secs = a.data.as_ref().map(|d| d.seconds()).unwrap_or(0.0);
                label(&p, pos2(rx, y + 8.0), &format!("{secs:.2} s"));
                y += 22.0;
                // Warp: the clip follows the Set's tempo, from the tempo its audio was played at
                let wresp = flat_btn(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_warp"), "Warp", nc.warp, true);
                if wresp.clicked() {
                    nc.warp = !nc.warp;
                    if nc.warp && nc.warp_bpm <= 0.0 {
                        nc.warp_bpm = self.song.tempo;
                    }
                    *changed = true;
                }
                self.hint(&wresp, "Warp", "When on, the clip follows the Set's tempo (stretched by the mode below); when off, its audio plays at its own speed whatever the tempo.");
                let modes = crate::model::WARP_MODES;
                let mr = chooser(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_wmode"), modes.get(nc.warp_mode as usize).map(|m| m.0).unwrap_or("Rhythmic"), nc.warp);
                egui::Popup::menu(&mr).style(crate::menus::themed_popup).show(|ui| {
                    for (k, (n, _)) in modes.iter().enumerate() {
                        if ui.selectable_label(nc.warp_mode as usize == k, *n).clicked() {
                            nc.warp_mode = k as u8;
                            *changed = true;
                            ui.close();
                        }
                    }
                });
                self.hint(&mr, "Warp Mode", "How the audio is stretched: Rhythmic (short grains, for drums), Tonal (held notes), Texture (pads and noise), Smooth (a middle way) keep the pitch; Repitch speeds the audio up or down, pitch and all, like tape.");
                y += 22.0;
                label(&p, pos2(lx, y + 7.0), "Seg. BPM");
                y += 15.0;
                let bpm = if nc.warp_bpm > 0.0 { nc.warp_bpm } else { self.song.tempo };
                let (bresp, bs) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_wbpm"), &format!("{bpm:.2}"), 4.0);
                if bs != 0 && nc.warp {
                    let step = if ui.input(|i| i.modifiers.shift) { 0.01 } else { 1.0 };
                    self.stretch_place(crate::model::set_warp_bpm(nc, bpm + bs as f64 * step));
                    *changed = true;
                }
                if bresp.double_clicked() && nc.warp {
                    self.stretch_place(crate::model::set_warp_bpm(nc, self.song.tempo));
                    *changed = true;
                }
                y += 22.0;
                // the clip's pitch
                label(&p, pos2(lx, y + 7.0), "Transpose");
                label(&p, pos2(rx, y + 7.0), "Detune");
                y += 15.0;
                let (tr, ts) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_transp"), &format!("{:+} st", nc.transpose.round() as i32), 6.0);
                if ts != 0 {
                    nc.transpose = (nc.transpose + ts as f32).clamp(-48.0, 48.0);
                    *changed = true;
                }
                if tr.double_clicked() {
                    nc.transpose = 0.0;
                    *changed = true;
                }
                self.hint(&tr, "Transpose", "The clip's pitch in semitones. Warped (except Repitch) the timing stays; unwarped it plays faster or slower, like tape. Double-click for 0.");
                let (dr, ds) = drag_field(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_detune"), &format!("{:+} ct", nc.detune.round() as i32), 3.0);
                if ds != 0 {
                    nc.detune = (nc.detune + ds as f32).clamp(-50.0, 50.0);
                    *changed = true;
                }
                if dr.double_clicked() {
                    nc.detune = 0.0;
                    *changed = true;
                }
                self.hint(&dr, "Detune", "Fine pitch in cents (-50..50). Double-click for 0.");
                self.hint(&bresp, "Segment BPM", "The tempo the audio was played at. Drag up or down (Shift for hundredths); double-click for the Set's tempo. The clip stays the same stretch of audio.");
                let hw = (half - 4.0) * 0.5;
                for (k, (lab, f)) in [(":2", 0.5), ("*2", 2.0)].iter().enumerate() {
                    let br = Rect::from_min_size(pos2(rx + k as f32 * (hw + 4.0), y), vec2(hw, 16.0));
                    let r = flat_btn(ui, br, Id::new(("cp_wbpm_k", k)), lab, false, nc.warp);
                    if r.clicked() && nc.warp {
                        self.stretch_place(crate::model::set_warp_bpm(nc, bpm * f));
                        *changed = true;
                    }
                    self.hint(&r, if k == 0 { "Halve the BPM" } else { "Double the BPM" }, "For a loop read at half or double its tempo.");
                }
                y += 22.0;
            }
        }

        // ---- Launch
        let shown = vis(ui, "launch");
        if shown {
            let c = cols.next(&mut y);
            (x, w, half, lx, rx) = place(c);
        }
        if shown && self.section(ui, &p, x, w, &mut y, "launch", "Launch") {
            label(&p, pos2(lx, y + 7.0), "Launch");
            y += 15.0;
            let modes = [
                (LaunchMode::Trigger, "Trigger"),
                (LaunchMode::Gate, "Gate"),
                (LaunchMode::Toggle, "Toggle"),
                (LaunchMode::Repeat, "Repeat"),
            ];
            let mode_name = modes.iter().find(|(m, _)| *m == nc.launch_mode).map(|(_, n)| *n).unwrap_or("Trigger");
            let mr = chooser(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_lmode"), mode_name, true);
            egui::Popup::menu(&mr).style(crate::menus::themed_popup).show(|ui| {
                for (mode, name) in modes {
                    if ui.selectable_label(nc.launch_mode == mode, name).clicked() {
                        nc.launch_mode = mode;
                        *changed = true;
                        ui.close();
                    }
                }
            });
            self.hint(&mr, "Launch Mode", "Trigger plays until stopped; Gate plays while held; Toggle switches on each click; Repeat retriggers while held.");
            let lr = flat_btn(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_legato"), "Legato", nc.legato, true);
            if lr.clicked() {
                nc.legato = !nc.legato;
                *changed = true;
            }
            self.hint(&lr, "Legato", "Starts at the current loop phase and lets existing notes finish when this clip launches.");
            y += 22.0;
            label(&p, pos2(lx, y + 7.0), "Quantize");
            label(&p, pos2(rx, y + 7.0), "Velocity");
            y += 15.0;
            // (the control bar's own choices: those a Live Set's clip came with and this list
            // lacked read as Global - #1300)
            let quants = std::iter::once(("Global", None)).chain(crate::controlbar::LAUNCH_QUANTS.map(|(n, q, _)| (n, Some(q))));
            let quant_name = nc.launch_quant.map_or("Global".to_string(), crate::controlbar::quant_name);
            let qr = chooser(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_lq"), &quant_name, true);
            egui::Popup::menu(&qr).style(crate::menus::themed_popup).show(|ui| {
                for (name, value) in quants {
                    if ui.selectable_label(value.map(crate::controlbar::quant_name) == nc.launch_quant.map(crate::controlbar::quant_name), name).clicked() {
                        nc.launch_quant = value;
                        *changed = true;
                        ui.close();
                    }
                }
            });
            self.hint(&qr, "Clip Launch Quantization", "Choose the global grid or give this clip its own launch grid.");
            let (vr, vs) = drag_field(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_lvel"), &format!("{:+}%", nc.launch_velocity), 4.0);
            if vs != 0 {
                nc.launch_velocity = (nc.launch_velocity + vs as i16).clamp(-100, 100);
                *changed = true;
            }
            if vr.double_clicked() {
                nc.launch_velocity = 0;
                *changed = true;
            }
            self.hint(&vr, "Velocity", "Scales note velocity when this clip plays. Drag up or down; 0% leaves it unchanged.");
            y += 22.0;
            label(&p, pos2(lx, y + 7.0), "Follow Action");
            y += 15.0;
            let follows = [
                (FollowAction::None, "No Action"), (FollowAction::Stop, "Stop"),
                (FollowAction::PlayAgain, "Play Again"), (FollowAction::Previous, "Previous"),
                (FollowAction::Next, "Next"), (FollowAction::First, "First"),
                (FollowAction::Last, "Last"), (FollowAction::Any, "Any"),
                (FollowAction::Other, "Other"),
            ];
            // (a Jump - made by Create Follow Action Chain - names its row, and stays on offer
            // while it is the clip's)
            let jump = match nc.follow_action {
                FollowAction::Jump(k) => Some((FollowAction::Jump(k), format!("Jump to {}", k + 1))),
                _ => None,
            };
            let follow_name = match &jump {
                Some((_, n)) => n.clone(),
                None => follows.iter().find(|(a, _)| *a == nc.follow_action).map(|(_, n)| *n).unwrap_or("None").to_string(),
            };
            let fr = chooser(ui, Rect::from_min_size(pos2(lx, y), vec2(w - 20.0, 16.0)), Id::new("cp_follow"), &follow_name, true);
            egui::Popup::menu(&fr).style(crate::menus::themed_popup).show(|ui| {
                let offered = follows.iter().map(|(a, n)| (*a, n.to_string())).chain(jump.clone());
                for (action, name) in offered {
                    if ui.selectable_label(nc.follow_action == action, name).clicked() {
                        nc.follow_action = action;
                        *changed = true;
                        ui.close();
                    }
                }
            });
            self.hint(&fr, "Follow Action", "When the clip reaches its loop count, launch another clip on this track or stop.");
            y += 20.0;
            label(&p, pos2(lx, y + 7.0), "After");
            let (ar, steps) = drag_field(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_follow_after"), &format!("{} loops", nc.follow_after.max(1)), 4.0);
            if steps != 0 {
                nc.follow_after = (nc.follow_after as i32 + steps).clamp(1, 16) as u8;
                *changed = true;
            }
            if ar.double_clicked() {
                nc.follow_after = 1;
                *changed = true;
            }
            self.hint(&ar, "Follow After", "How many times the clip loops before its Follow Action runs.");
            y += 24.0;
        }

        // ---- Pitch & Time
        let shown = midi && vis(ui, "pitchtime");
        if shown {
            let c = cols.next(&mut y);
            (x, w, half, lx, rx) = place(c);
        }
        if shown && self.section(ui, &p, x, w, &mut y, "pitchtime", "Pitch & Time") {
            let tgt = self.target_notes(nc);
            // the pitch readout: the selected notes' pitch (or range) in orange, "---" with
            // nothing selected; dragging it up or down transposes them a semitone at a time
            {
                let br = Rect::from_min_size(pos2(lx, y), vec2(half, 38.0));
                let bresp = ui.interact(br, Id::new("cp_pitchbox"), Sense::click_and_drag());
                p.rect_filled(br, crate::theme::rr(2.0), crate::theme::g(24));
                let sel: Vec<u8> = self.sel.notes().iter().filter_map(|&k| nc.notes.get(k).map(|n| n.pitch)).collect();
                // on a drum track one pitch reads as its pad's name (as the original shows it)
                let pads = self.sel.clip().map(|s| match s {
                    crate::app::ClipSel::Slot(t, _) | crate::app::ClipSel::Arr(t, _) => self.drum_names(t),
                }).unwrap_or_default();
                let text = match (sel.iter().min(), sel.iter().max()) {
                    (Some(&a), Some(&b)) if a == b => pads.iter().find(|(p, _)| *p == a).map(|(_, n)| n.clone()).unwrap_or_else(|| note_name(a)),
                    (Some(&a), Some(&b)) => format!("{} - {}", note_name(a), note_name(b)),
                    _ => "---".to_string(),
                };
                let col = if sel.is_empty() { crate::theme::g(150) } else { crate::theme::readable(crate::theme::hot(), crate::theme::g(24), 3.0) };
                p.text(br.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), col);
                // (nothing picked: nothing to move, and nothing added up)
                let dy = if sel.is_empty() { 0.0 } else { bresp.drag_delta().y };
                let steps = crate::widgets::drag_step_count(ui, &bresp, Id::new("cp_pitchbox_acc"), dy, 6.0);
                // (as far as the highest or lowest of them can go: each stopped at the end of the
                // range by itself, and the chord was lost - #1293)
                let (low, high) = crate::transform::pitch_span(tgt.iter().filter_map(|&k| nc.notes.get(k)).map(|n| n.pitch));
                let steps = steps.clamp(-low, 127 - high);
                if steps != 0 {
                    // (each picked note once: the selection can hold one twice, and it moved two
                    // semitones a step - #863)
                    for &k in &tgt {
                        if let Some(n) = nc.notes.get_mut(k) {
                            n.pitch = (n.pitch as i32 + steps).clamp(0, 127) as u8;
                        }
                    }
                    *changed = true;
                }
                if bresp.hovered() || bresp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }
                self.hint(&bresp, "Pitch", "The pitch of the selected notes. Drag up or down to transpose them a semitone at a time.");
            }
            let fit = flat_btn(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_fit"), "Fit to Scale", false, true);
            let fitted = fit.clicked().then(|| fit_to_scale(&mut nc.notes, &tgt, &self.song.key_scale()));
            self.hint(&fit, "Fit to Scale", "Moves the selected notes (or all) onto the Set's scale.");
            let inv = flat_btn(ui, Rect::from_min_size(pos2(rx, y + 20.0), vec2(half, 16.0)), Id::new("cp_inv"), "Invert", false, true);
            let what = if fitted.is_some() { "Fit to Scale" } else { "Invert" };
            if let Some((moved, gone)) = fitted.or_else(|| inv.clicked().then(|| invert(&mut nc.notes, &tgt))) {
                if let Some(said) = gone_text(gone.len()) {
                    self.notify(&format!("{what}: {said}"));
                }
                // (the picked ones stay picked)
                self.sel.notes_mut().retain(|i| !gone.contains(i));
                self.sel.notes_mut().iter_mut().for_each(|i| *i -= gone.iter().filter(|g| **g < *i).count());
                *changed |= moved > 0;
            }
            self.hint(&inv, "Invert", "Flips the selected notes upside down (highest becomes lowest).");
            y += 44.0;
            let iv_id = Id::new("cp_interval");
            let iv: i32 = ui.ctx().data(|d| d.get_temp(iv_id).unwrap_or(12));
            let (ivr, ivs) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), iv_id.with("f"), &format!("{iv:+} st"), 5.0);
            if ivs != 0 {
                ui.ctx().data_mut(|d| d.insert_temp(iv_id, (iv + ivs).clamp(-36, 36)));
            }
            if ivr.double_clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(iv_id, 12i32));
            }
            self.hint(&ivr, "Interval", "The interval Add Interval uses, in semitones. Drag up or down.");
            let add = flat_btn(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_addint"), "Add Interval", false, true);
            if add.clicked() && iv != 0 {
                *changed |= add_interval(&mut nc.notes, &tgt, iv) > 0;
                if nc.notes.len() >= crate::transform::MAX_GEN_NOTES {
                    self.notify(&format!("The clip is at its {} note limit", crate::transform::MAX_GEN_NOTES));
                }
            }
            self.hint(&add, "Add Interval", "Adds a copy of each selected note, the interval above (or below).");
            y += 24.0;
            label(&p, pos2(lx + 14.0, y + 7.0), "Stretch");
            let x2 = flat_btn(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_x2"), "\u{00D7}2", false, true);
            let d2 = flat_btn(ui, Rect::from_min_size(pos2(rx, y + 20.0), vec2(half, 16.0)), Id::new("cp_d2"), "/2", false, true);
            for (resp, k) in [(&x2, 2.0), (&d2, 0.5)] {
                if resp.clicked() {
                    let all = self.sel.notes().is_empty();
                    // (picked notes where they are, from the first of them - #1395)
                    let from = if all { 0.0 } else { tgt.iter().map(|&i| nc.notes[i].start).fold(f64::MAX, f64::min) };
                    for &i in &tgt {
                        nc.notes[i].start = from + (nc.notes[i].start - from) * k;
                        nc.notes[i].len *= k;
                    }
                    if all {
                        // (the whole clip: its loop, markers and envelopes with it)
                        crate::model::scale_clip_time(nc, k);
                        self.stretch_place(k);
                        nc.length = nc.length.max(0.25);
                    }
                    *changed = true;
                }
            }
            self.hint(&x2, "Stretch \u{00D7}2", "Makes the selected notes (or the whole clip) twice as long and slow.");
            self.hint(&d2, "Stretch /2", "Makes the selected notes (or the whole clip) half as long and twice as fast.");
            y += 42.0;
            let sl = flat_btn(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_setlen"), "Set Length", false, true);
            let gresp = chooser(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_grid2"), &grid_name(self.pr_grid), true);
            egui::Popup::menu(&gresp).style(crate::menus::themed_popup).show(|ui| self.grid_menu_items(ui));
            if sl.clicked() {
                for &i in &tgt {
                    nc.notes[i].set_len(self.pr_grid);
                }
                *changed = true;
            }
            self.hint(&sl, "Set Length", "Gives the selected notes (or all) the length of one grid step.");
            y += 22.0;
            let hz_id = Id::new("cp_humanize");
            let hz: i32 = ui.ctx().data(|d| d.get_temp(hz_id).unwrap_or(10));
            let (hzr, hzs) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), hz_id.with("f"), &format!("{hz} %"), 3.0);
            if hzs != 0 {
                ui.ctx().data_mut(|d| d.insert_temp(hz_id, (hz + hzs).clamp(0, 100)));
            }
            if hzr.double_clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(hz_id, 10i32));
            }
            self.hint(&hzr, "Humanize Amount", "How far Humanize may move each note, as a percentage of a grid step.");
            let hb = flat_btn(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_hum"), "Humanize", false, true);
            if hb.clicked() {
                let mut st = seed();
                let amt = hz as f64 / 100.0 * self.pr_grid;
                let span = crate::model::PlaySpan::of(nc);
                for &i in &tgt {
                    let d = (rnd(&mut st) * 2.0 - 1.0) * amt;
                    // (kept in what the clip plays: past its end or before its loop it was silent - #1483)
                    nc.notes[i].start = span.keep(nc.notes[i].start, nc.notes[i].start + d);
                    let dv = ((rnd(&mut st) * 2.0 - 1.0) * 12.0 * hz as f64 / 100.0) as i32;
                    nc.notes[i].vel = (nc.notes[i].vel as i32 + dv).clamp(1, 127) as u8;
                }
                *changed = true;
            }
            self.hint(&hb, "Humanize", "Nudges note timing and velocity a little at random, so it sounds less mechanical.");
            y += 22.0;
            let rv = flat_btn(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("cp_rev"), "Reverse", false, true);
            if rv.clicked() && !tgt.is_empty() {
                let lo = tgt.iter().map(|&k| nc.notes[k].start).fold(f64::INFINITY, f64::min);
                // (a note ringing on past the clip's end is turned round at the end: from where it
                // stops, the others were pushed past the clip's end, silent)
                let span = crate::model::PlaySpan::of(nc);
                let end = |n: &Note| span.until(n.start + n.len).max(n.start);
                let hi = tgt.iter().map(|&k| end(&nc.notes[k])).fold(0.0, f64::max);
                for &i in &tgt {
                    let n = &mut nc.notes[i];
                    n.start = lo + (hi - end(n));
                }
                *changed = true;
            }
            self.hint(&rv, "Reverse", "Plays the selected notes backwards.");
            let lg = flat_btn(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("cp_leg"), "Legato", false, true);
            if lg.clicked() {
                let until = crate::transform::legato_ends(nc);
                for &i in &tgt {
                    let s = nc.notes[i].start;
                    nc.notes[i].set_len((until(s) - s).max(0.0625));
                }
                *changed = true;
            }
            self.hint(&lg, "Legato", "Stretches each note until the next one starts.");
            y += 24.0;
        }

        // ---- Transform: Arpeggiate and the other tools
        let tf_id = Id::new("tf_tool");
        // (pictures: ABLECRAFT_GENERATE=1 shows Strum and opens Generate on Euclidean)
        if std::env::var("ABLECRAFT_GENERATE").is_ok() && !ui.ctx().data(|d| d.get_temp::<bool>(Id::new("gen_pic_done")).unwrap_or(false)) {
            ui.ctx().data_mut(|d| {
                d.insert_temp(tf_id, 1usize);
                d.insert_temp(Id::new("gen_tool"), 1usize);
                d.insert_temp(Id::new(("clipsec", "generate")), true);
                d.insert_temp(Id::new(("clipsec", "pitchtime")), false);
                d.insert_temp(Id::new(("clipsec", "launch")), false);
                d.insert_temp(Id::new("gen_pic_done"), true);
            });
        }
        // the chosen transform is the clip's own (else the one picked last)
        let tf_last: usize = ui.ctx().data(|d| d.get_temp(tf_id).unwrap_or(0));
        let tf_tool: usize = nc.tool_get("tf").and_then(|v| v.first()).map(|&i| i.max(0) as usize).unwrap_or(tf_last).min(crate::transform::TRANSFORMS.len());
        let mut tf_pick: Option<usize> = None;
        let shown = midi && vis(ui, "transform");
        if shown {
            let c = cols.next(&mut y);
            (x, w, half, lx, rx) = place(c);
        }
        let tf_open = shown && self.section(ui, &p, x, w, &mut y, "transform", "Transform");
        if tf_open && tf_tool > 0 {
            let names: Vec<&str> = std::iter::once("Arpeggiate").chain(crate::transform::TRANSFORMS.iter().map(|t| t.name)).collect();
            let tresp = chooser(ui, Rect::from_min_size(pos2(lx, y), vec2(w - 20.0, 16.0)), Id::new("tf_kind"), names[tf_tool], true);
            egui::Popup::menu(&tresp).style(crate::menus::themed_popup).show(|ui| {
                for (k, n) in names.iter().enumerate() {
                    if ui.selectable_label(k == tf_tool, *n).clicked() {
                        tf_pick = Some(k);
                        ui.close();
                    }
                }
            });
            y += 22.0;
            let tool = &crate::transform::TRANSFORMS[tf_tool - 1];
            if let Some(vals) = self.tool_params(ui, &p, lx, rx, half, &mut y, "tf", tool, "Transform", nc, changed) {
                self.run_note_tool(nc, tool, &vals, changed);
            }
            y += 4.0;
        } else if tf_open {
            let style_id = Id::new("arp_style");
            let steps_id = Id::new("arp_steps");
            let dist_id = Id::new("arp_dist");
            let rate_id = Id::new("arp_rate");
            let gate_id = Id::new("arp_gate");
            let (mut style, mut steps, mut dist, mut rate, mut gate): (usize, i32, i32, usize, i32) = ui.ctx().data(|d| {
                (d.get_temp(style_id).unwrap_or(0), d.get_temp(steps_id).unwrap_or(2), d.get_temp(dist_id).unwrap_or(12), d.get_temp(rate_id).unwrap_or(1), d.get_temp(gate_id).unwrap_or(100))
            });
            // the clip's own Arpeggiate settings, when it has them
            if let Some(a) = nc.tool_get("tf:Arpeggiate").filter(|a| a.len() == 5) {
                (style, steps, dist, rate, gate) = ((a[0].clamp(0, 3)) as usize, a[1], a[2], (a[3].clamp(0, 3)) as usize, a[4]);
            }
            let arp_before = (style, steps, dist, rate, gate);
            let styles = ["Up", "Down", "Up-Down", "Random"];
            let rates = [("1/32", 0.125), ("1/16", 0.25), ("1/8", 0.5), ("1/4", 1.0)];
            let names: Vec<&str> = std::iter::once("Arpeggiate").chain(crate::transform::TRANSFORMS.iter().map(|t| t.name)).collect();
            let kresp = chooser(ui, Rect::from_min_size(pos2(lx, y), vec2(w - 20.0, 16.0)), Id::new("arp_kind"), "Arpeggiate", true);
            egui::Popup::menu(&kresp).style(crate::menus::themed_popup).show(|ui| {
                for (k, n) in names.iter().enumerate() {
                    if ui.selectable_label(k == 0, *n).clicked() {
                        tf_pick = Some(k);
                        ui.close();
                    }
                }
            });
            self.hint(&kresp, "Transform Tool", "Picks the transform: Arpeggiate, Strum, Span, Ornament, Recombine, Velocity Shaper or Time Warp. Each works on the selected notes (or all of them).");
            y += 22.0;
            label(&p, pos2(lx, y + 7.0), "Style");
            label(&p, pos2(rx, y + 7.0), "Distance");
            y += 15.0;
            let sresp = chooser(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), Id::new("arp_stylech"), styles[style], true);
            egui::Popup::menu(&sresp).style(crate::menus::themed_popup).show(|ui| {
                for (k, s) in styles.iter().enumerate() {
                    if ui.selectable_label(style == k, *s).clicked() {
                        style = k;
                        ui.close();
                    }
                }
            });
            let (dr, ds) = drag_field(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), dist_id.with("f"), &format!("{dist:+} st"), 5.0);
            dist = if dr.double_clicked() { 12 } else { (dist + ds).clamp(-24, 24) };
            y += 20.0;
            label(&p, pos2(lx, y + 7.0), "Steps");
            label(&p, pos2(rx, y + 7.0), "Rate");
            y += 15.0;
            let (str_, ss) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), steps_id.with("f"), &steps.to_string(), 8.0);
            steps = if str_.double_clicked() { 2 } else { (steps + ss).clamp(1, 8) };
            let rresp = chooser(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("arp_ratech"), rates[rate].0, true);
            egui::Popup::menu(&rresp).style(crate::menus::themed_popup).show(|ui| {
                for (k, rt) in rates.iter().enumerate() {
                    if ui.selectable_label(rate == k, rt.0).clicked() {
                        rate = k;
                        ui.close();
                    }
                }
            });
            y += 20.0;
            label(&p, pos2(lx, y + 7.0), "Gate");
            y += 15.0;
            let (gr, gs) = drag_field(ui, Rect::from_min_size(pos2(lx, y), vec2(half, 16.0)), gate_id.with("f"), &format!("{gate} %"), 3.0);
            gate = if gr.double_clicked() { 100 } else { (gate + gs).clamp(5, 200) };
            let tb = flat_btn(ui, Rect::from_min_size(pos2(rx, y), vec2(half, 16.0)), Id::new("arp_go"), "Transform", false, true);
            ui.ctx().data_mut(|d| {
                d.insert_temp(style_id, style);
                d.insert_temp(steps_id, steps);
                d.insert_temp(dist_id, dist);
                d.insert_temp(rate_id, rate);
                d.insert_temp(gate_id, gate);
            });
            if (style, steps, dist, rate, gate) != arp_before
                && nc.tool_set("tf:Arpeggiate", vec![style as i32, steps, dist, rate as i32, gate]) {
                    *changed = true;
                }
            if tb.clicked() {
                let tgt = self.target_notes(nc);
                let (n, kept) = arpeggiate(nc, &tgt, style, steps, dist, rates[rate].1, gate as f64 / 100.0);
                self.sel.notes_mut().clear();
                self.status = if kept == 0 {
                    format!("Arpeggiated into {n} notes")
                } else {
                    format!("Arpeggiated into {n} notes; {kept} chord{} left as {} (the clip is at its {} note limit)", if kept == 1 { "" } else { "s" }, if kept == 1 { "it was" } else { "they were" }, crate::transform::MAX_GEN_NOTES)
                };
                *changed = true;
            }
            self.hint(&tb, "Arpeggiate", "Turns chords (notes that start together) into arpeggios using the Style, Steps, Distance, Rate and Gate above.");
            y += 24.0;
        }
        if let Some(k) = tf_pick {
            ui.ctx().data_mut(|d| d.insert_temp(tf_id, k));
            if nc.tool_set("tf", vec![k as i32]) {
                *changed = true;
            }
        }
        // ---- Generate: new notes from a few settings
        let shown = midi && vis(ui, "generate");
        if shown {
            let c = cols.next(&mut y);
            (x, w, half, lx, rx) = place(c);
        }
        if shown && self.section(ui, &p, x, w, &mut y, "generate", "Generate") {
            let gen_id = Id::new("gen_tool");
            let gi_last: usize = ui.ctx().data(|d| d.get_temp(gen_id).unwrap_or(0));
            let gens = crate::transform::GENERATORS;
            // (one in the list: an index stored past its end is the last, marked in the menu too - #532)
            let gi: usize = nc.tool_get("gen").and_then(|v| v.first()).map(|&i| i.max(0) as usize).unwrap_or(gi_last).min(gens.len() - 1);
            let mut gen_pick: Option<usize> = None;
            let gresp = chooser(ui, Rect::from_min_size(pos2(lx, y), vec2(w - 20.0, 16.0)), Id::new("gen_kind"), gens[gi.min(gens.len() - 1)].name, true);
            egui::Popup::menu(&gresp).style(crate::menus::themed_popup).show(|ui| {
                for (k, t) in gens.iter().enumerate() {
                    if ui.selectable_label(k == gi, t.name).clicked() {
                        gen_pick = Some(k);
                        ui.close();
                    }
                }
            });
            self.hint(&gresp, "Generator", "Picks the generator: Rhythm, Euclidean, Seed or Stacks. Generate replaces the selected notes (or the whole clip's notes when none are selected).");
            if let Some(k) = gen_pick {
                ui.ctx().data_mut(|d| d.insert_temp(gen_id, k));
                if nc.tool_set("gen", vec![k as i32]) {
                    *changed = true;
                }
            }
            y += 22.0;
            let tool = &gens[gi.min(gens.len() - 1)];
            if let Some(vals) = self.tool_params(ui, &p, lx, rx, half, &mut y, "gen", tool, "Generate", nc, changed) {
                self.run_note_tool(nc, tool, &vals, changed);
            }
            y += 4.0;
        }
        cols.col_y[cols.cur] = y;
        let y = cols.col_y.iter().copied().fold(y, f32::max);
        let total = y + scroll - r.top();
        let max_scroll = (total - r.height() + 10.0).max(0.0);
        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll.min(max_scroll)));
    }

    /// The editor's top bar.
    pub fn clip_toolbar(&mut self, ui: &mut egui::Ui, r: Rect, nc: &Clip) {
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, WIN());
        let mut x = r.left() + 4.0;
        let cy = r.center().y;
        let zr = Rect::from_min_size(pos2(x, cy - 9.0), vec2(26.0, 18.0));
        let zresp = crate::craftpress::press_sense(ui, Id::new("ct_zoom"), zr, "Zoom to Clip", Sense::CLICK);
        p.rect_filled(zr, crate::theme::rr(2.0), FLD());
        p.circle_stroke(pos2(zr.center().x - 1.5, cy - 1.5), 4.0, Stroke::new(1.2, LBL()));
        p.line_segment([pos2(zr.center().x + 1.5, cy + 1.5), pos2(zr.center().x + 5.0, cy + 5.0)], Stroke::new(1.4, LBL()));
        if zresp.clicked() {
            self.pr_zoom = 1.0;
            self.pr_scroll = 0.0;
            let top = nc.notes.iter().map(|n| n.pitch).max().map(|p| p as f32 + 4.0).unwrap_or(78.0);
            self.pr_top = top.clamp(20.0, 127.0);
        }
        self.hint(&zresp, "Zoom to Clip", "Fits the whole clip into the editor.");
        x += 34.0;
        // a drum track (seen on the person's running copy): only Fold; no Scale or Highlight
        // Scale, its rows being the kit's pads
        let drum = self.sel.clip().map(|s| match s {
            crate::app::ClipSel::Slot(t, _) | crate::app::ClipSel::Arr(t, _) => t,
        }).is_some_and(|t| !self.drum_names(t).is_empty());
        let folds: &[(&str, bool, u8)] = if drum { &[("Fold", self.pr_fold == 1, 1u8)] } else { &[("Fold", self.pr_fold == 1, 1u8), ("Scale", self.pr_fold == 2, 2)] };
        for &(lab, on, key) in folds {
            let w = if lab == "Fold" { 40.0 } else { 44.0 };
            let br = Rect::from_min_size(pos2(x, cy - 9.0), vec2(w, 18.0));
            let resp = crate::craftpress::press_sense(ui, Id::new(("ct_fold", key)), br, if key == 1 { "Fold" } else { "Fold to Scale" }, Sense::CLICK);
            p.rect_filled(br, crate::theme::rr(2.0), if on { ACCENT() } else if resp.hovered() { crate::theme::g(64) } else { FLD() });
            p.text(br.center(), Align2::CENTER_CENTER, lab, FontId::proportional(12.0), if on { crate::theme::btn_text(ACCENT()) } else { TXT() });
            if resp.clicked() {
                self.pr_fold = if on { 0 } else { key };
                self.pr_fold_h = None;
                self.sel.set_editor(None);
            }
            self.hint(&resp, if key == 1 { "Fold" } else { "Fold to Scale" }, if key == 1 { "Shows only the pitches this clip uses (F)." } else { "Shows only the pitches of the Set's scale (G)." });
            x += w + 4.0;
        }
        let cr = Rect::from_min_size(pos2(x + 4.0, cy - 7.0), vec2(14.0, 14.0));
        if drum {
            return self.clip_tabs(ui, &p, r, cy, x);
        }
        let cresp = crate::craftpress::press_sense(ui, Id::new("ct_hl"), Rect::from_min_size(cr.min, vec2(120.0, 14.0)), "Highlight Scale", Sense::CLICK);
        p.rect_filled(cr, crate::theme::rr(2.0), if self.highlight_scale { crate::theme::scale_key() } else { FLD() });
        if self.highlight_scale {
            p.add(Shape::line(vec![pos2(cr.left() + 3.0, cy), pos2(cr.left() + 6.0, cy + 3.5), pos2(cr.right() - 3.0, cy - 4.0)], Stroke::new(1.6, crate::theme::btn_text(crate::theme::scale_key()))));
        }
        p.text(pos2(cr.right() + 6.0, cy), Align2::LEFT_CENTER, "Highlight Scale", FontId::proportional(12.0), TXT());
        if cresp.clicked() {
            self.highlight_scale = !self.highlight_scale;
        }
        self.hint(&cresp, "Highlight Scale", "Tints the rows of the Set's scale purple (K).");
        self.clip_tabs(ui, &p, r, cy, x);
    }

    /// The editor bar's right side: the Notes / Envelopes / MPE tabs and the grid chooser.
    fn clip_tabs(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, cy: f32, x: f32) {
        // tabs
        let tabs = ["Notes", "Envelopes", "MPE"];
        let tw = 78.0;
        let tx0 = (r.center().x + r.width() * 0.25 - tw * 1.5).max(x + 140.0);
        for (k, t) in tabs.iter().enumerate() {
            let tr = Rect::from_min_size(pos2(tx0 + k as f32 * tw, r.top()), vec2(tw, r.height()));
            let resp = crate::craftpress::press_sense(ui, Id::new(("ct_tab", k)), tr, t, Sense::CLICK);
            let on = self.clip_tab == k as u8;
            // the selected tab: the original's slate grey in dark looks, the accent in light ones
            // (the person's picture: dark text on the grey didn't read), its label picked to read
            let tab_fill = if crate::theme::is_dark() { Color32::from_rgb(70, 70, 83) } else { ACCENT() };
            if on {
                p.rect_filled(tr, crate::theme::rr(2.0), tab_fill);
            }
            let tab_txt = if on { crate::theme::btn_text(tab_fill) } else { crate::theme::ink_dim(crate::theme::g(150), crate::theme::g(54)) };
            p.text(tr.center(), Align2::CENTER_CENTER, *t, FontId::proportional(12.0), tab_txt);
            if resp.clicked() {
                self.clip_tab = k as u8;
            }
        }
        // grid chooser at the right
        let gr = Rect::from_min_size(pos2(r.right() - 56.0, cy - 9.0), vec2(52.0, 18.0));
        let gresp = crate::craftpress::press_sense(ui, Id::new("ct_grid"), gr, "Grid", Sense::CLICK);
        p.text(pos2(gr.right() - 14.0, cy), Align2::RIGHT_CENTER, grid_name(self.pr_grid), FontId::proportional(12.0), TXT());
        let c = pos2(gr.right() - 6.0, cy);
        crate::widgets::chevron(p, c, TXT(), 1.4);
        egui::Popup::menu(&gresp).style(crate::menus::themed_popup).show(|ui| self.grid_menu_items(ui));
        self.hint(&gresp, "Grid", "The note editor's grid: new notes, drags and Quantize snap to it.");
    }

    /// The bar under the velocity lane: Randomize and Ramp.
    pub fn velocity_bar(&mut self, ui: &mut egui::Ui, r: Rect, nc: &mut Clip, changed: &mut bool) {
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, WIN());
        let cy = r.center().y;
        let mut x = r.left() + 4.0;
        p.rect_filled(Rect::from_min_size(pos2(x, cy - 7.0), vec2(14.0, 14.0)), crate::theme::rr(1.0), ACCENT());
        x += 28.0;
        label(&p, pos2(x, cy), "Velocity");
        x += 56.0;
        let amt_id = Id::new("vb_amt");
        let amt: i32 = ui.ctx().data(|d| d.get_temp(amt_id).unwrap_or(20));
        let rb = flat_btn(ui, Rect::from_min_size(pos2(x, cy - 8.0), vec2(76.0, 16.0)), Id::new("vb_rand"), "Randomize", false, true);
        x += 82.0;
        let (ar, asteps) = drag_field(ui, Rect::from_min_size(pos2(x, cy - 8.0), vec2(44.0, 16.0)), amt_id.with("f"), &amt.to_string(), 4.0);
        if asteps != 0 {
            ui.ctx().data_mut(|d| d.insert_temp(amt_id, (amt + asteps).clamp(0, 127)));
        }
        if ar.double_clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(amt_id, 20i32));
        }
        if rb.clicked() {
            let mut st = seed();
            for k in self.target_notes(nc) {
                let d = ((rnd(&mut st) * 2.0 - 1.0) * amt as f64) as i32;
                nc.notes[k].vel = (nc.notes[k].vel as i32 + d).clamp(1, 127) as u8;
            }
            *changed = true;
        }
        self.hint(&rb, "Randomize Velocity", "Moves each selected note's velocity up or down at random, by up to the amount beside it.");
        self.hint(&ar, "Randomize Amount", "How far Randomize may move velocities. Drag up or down.");
        x += 60.0;
        let ramp = flat_btn(ui, Rect::from_min_size(pos2(x, cy - 8.0), vec2(44.0, 16.0)), Id::new("vb_ramp"), "Ramp", false, true);
        x += 50.0;
        let a_id = Id::new("vb_ra");
        let b_id = Id::new("vb_rb");
        let (ra, rbv): (i32, i32) = ui.ctx().data(|d| (d.get_temp(a_id).unwrap_or(100), d.get_temp(b_id).unwrap_or(127)));
        let (r1, s1) = drag_field(ui, Rect::from_min_size(pos2(x, cy - 8.0), vec2(44.0, 16.0)), a_id.with("f"), &ra.to_string(), 3.0);
        x += 50.0;
        let (r2, s2) = drag_field(ui, Rect::from_min_size(pos2(x, cy - 8.0), vec2(44.0, 16.0)), b_id.with("f"), &rbv.to_string(), 3.0);
        let (na, nb) = (if r1.double_clicked() { 100 } else { (ra + s1).clamp(1, 127) }, if r2.double_clicked() { 127 } else { (rbv + s2).clamp(1, 127) });
        ui.ctx().data_mut(|d| {
            d.insert_temp(a_id, na);
            d.insert_temp(b_id, nb);
        });
        if ramp.clicked() {
            let mut idx = self.target_notes(nc);
            idx.sort_by(|a, b| nc.notes[*a].start.total_cmp(&nc.notes[*b].start));
            let n = idx.len().max(2) - 1;
            for (j, k) in idx.iter().enumerate() {
                // (the values as set this frame, a reset or drag included - #531)
                let v = na as f64 + (nb - na) as f64 * j as f64 / n as f64;
                nc.notes[*k].vel = v.round().clamp(1.0, 127.0) as u8;
            }
            *changed = true;
        }
        self.hint(&ramp, "Velocity Ramp", "Sets the selected notes' velocities in a straight line from the first value to the second.");
        x += 60.0;
        label(&p, pos2(x, cy), "Deviation");
        let dev = Rect::from_min_size(pos2(x + 62.0, cy - 8.0), vec2(70.0, 16.0));
        p.rect_filled(dev, crate::theme::rr(1.0), FLD());
        let vels: Vec<f64> = self.target_notes(nc).iter().map(|&k| nc.notes[k].vel as f64).collect();
        let txt = if vels.len() > 1 {
            let m = vels.iter().sum::<f64>() / vels.len() as f64;
            let sd = (vels.iter().map(|v| (v - m).powi(2)).sum::<f64>() / vels.len() as f64).sqrt();
            format!("{sd:.1}")
        } else {
            "---".into()
        };
        p.text(dev.center(), Align2::CENTER_CENTER, txt, FontId::proportional(12.0), TXT());
        // Velocity Range: how far each selected note's velocity may wander each time it plays
        let x = dev.right() + 14.0;
        label(&p, pos2(x, cy), "Range");
        let tgt = self.target_notes(nc);
        let cur: Option<i8> = tgt.first().map(|&k| nc.notes[k].vel_dev);
        let same = cur.is_some_and(|c| tgt.iter().all(|&k| nc.notes[k].vel_dev == c));
        let shown = match (cur, same) {
            (Some(c), true) => format!("{c:+}"),
            (Some(_), false) => "*".into(),
            _ => "---".into(),
        };
        let (rr, step) = drag_field(ui, Rect::from_min_size(pos2(x + 44.0, cy - 8.0), vec2(48.0, 16.0)), Id::new("vb_range"), &shown, 2.0);
        if !tgt.is_empty() && (step != 0 || rr.double_clicked()) {
            for &k in &tgt {
                let n = &mut nc.notes[k];
                n.vel_dev = if rr.double_clicked() { 0 } else { (n.vel_dev as i32 + step).clamp(-127, 127) as i8 };
            }
            *changed = true;
        }
        self.hint(&rr, "Velocity Range", "Each time a selected note plays, its velocity is picked at random between its own and this much above it (or below, when negative), so repeats don't all hit the same. Drag up or down; double-click for none.");
    }
}

pub const GRIDS: [(&str, f64); 6] = [("1/4", 1.0), ("1/8", 0.5), ("1/8T", 1.0 / 3.0), ("1/16", 0.25), ("1/16T", 1.0 / 6.0), ("1/32", 0.125)];

pub fn grid_name(g: f64) -> String {
    GRIDS.iter().find(|x| (x.1 - g).abs() < 1e-9).map(|x| x.0.to_string()).unwrap_or_else(|| format!("{g:.3}"))
}

/// Turns each group of notes that start together into an arpeggio. Returns the note count made
/// and how many chords were left as they were (no room under the note limit).
fn arpeggiate(c: &mut Clip, tgt: &[usize], style: usize, steps: i32, dist: i32, rate: f64, gate: f64) -> (usize, usize) {
    if tgt.is_empty() {
        return (0, 0);
    }
    // (start, end, notes as (pitch, velocity))
    type Group = (f64, f64, Vec<(u8, u8, Note)>);
    // (grouped by start through a map, and the targets marked in a list: a clip of 100,000
    // notes is one pass, not a comparison of every note with every other)
    let mut groups: Vec<Group> = vec![];
    let mut at: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
    let mut picked = vec![false; c.notes.len()];
    for &k in tgt {
        // (a switched-off note stays as it is: it made the arpeggio's every so many steps silent - #1699)
        let Some(n) = c.notes.get(k).copied().filter(|n| !n.off) else { continue };
        picked[k] = true;
        let key = (n.start * 1e6).round() as i64;
        match at.get(&key) {
            Some(&g) => {
                groups[g].1 = groups[g].1.max(n.len);
                groups[g].2.push((n.pitch, n.vel, n));
            }
            None => {
                at.insert(key, groups.len());
                groups.push((n.start, n.len, vec![(n.pitch, n.vel, n)]));
            }
        }
    }
    let mut keep: Vec<Note> = c.notes.iter().enumerate().filter(|(i, _)| !picked[*i]).map(|(_, n)| *n).collect();
    let mut made = 0;
    let mut kept = 0;
    let mut st = seed();
    // (room is kept for the chords still to come: one the note limit leaves no room to
    // arpeggiate stays as it was - it was deleted, while the status counted the notes made, #791)
    let mut later: usize = groups.iter().map(|g| g.2.len()).sum();
    for (start, len, mut ps) in groups {
        later -= ps.len();
        let room = crate::transform::MAX_GEN_NOTES.saturating_sub(keep.len() + later);
        // (a length that isn't a number gets no arpeggio)
        let want = if !len.is_finite() || rate.is_nan() || rate <= 0.0 { 0 } else { ((len / rate).round().min(crate::transform::MAX_GEN_NOTES as f64) as usize).max(1) };
        // (all of its arpeggio, or none: one cut short at the limit left the chord a few notes)
        let count = want;
        if count == 0 || count > room {
            keep.extend(ps.iter().map(|p| p.2));
            kept += 1;
            continue;
        }
        ps.sort_by_key(|p| p.0);
        // (each step keeps its source note's probability, velocity range and expression)
        let mut seq: Vec<(u8, u8, Note)> = vec![];
        for s in 0..steps {
            for (p, v, src) in &ps {
                seq.push(((*p as i32 + s * dist).clamp(0, 127) as u8, *v, *src));
            }
        }
        match style {
            1 => seq.reverse(),
            2 => {
                let mut back: Vec<(u8, u8, Note)> = seq.iter().rev().skip(1).cloned().collect();
                back.pop();
                seq.extend(back);
            }
            _ => {}
        }
        for i in 0..count {
            let (p, v, src) = if style == 3 { seq[(rnd(&mut st) * seq.len() as f64) as usize % seq.len()] } else { seq[i % seq.len()] };
            // (with the part of its expression heard there: every step played the whole curve - #1369)
            let part = src.part(i as f64 * rate, (rate * gate).max(0.03));
            keep.push(Note { pitch: p, start: start + i as f64 * rate, vel: v, ..part });
            made += 1;
        }
    }
    c.notes = keep;
    (made, kept)
}

/// Where a note is, for finding two on top of each other: its pitch and its start.
fn note_place(n: &Note) -> (u8, i64) {
    (n.pitch, (n.start * 1e6).round() as i64)
}

/// Moves the notes `tgt` (indexes into `notes`) onto the scale. One that lands on a note already at
/// its start and pitch goes: two at once look like one and need deleting twice (#1634); of a
/// switched-off note and one that sounds, the switched-off one. Returns how many moved, and which went
/// (their indexes before).
pub(crate) fn fit_to_scale(notes: &mut Vec<Note>, tgt: &[usize], scale: &crate::model::KeyScale) -> (usize, std::collections::BTreeSet<usize>) {
    repitch(notes, tgt, |p| scale.snap(p as i32))
}

/// That `n` notes went, as `fit_to_scale` says; none: nothing to say (#1908).
pub(crate) fn gone_text(n: usize) -> Option<String> {
    match n {
        0 => None,
        1 => Some("a note landed on another one and was removed".into()),
        _ => Some(format!("{n} notes landed on others and were removed")),
    }
}

/// Turns the notes `tgt` upside down: the highest becomes the lowest. One that lands on another goes, as
/// for `fit_to_scale` (#1843).
fn invert(notes: &mut Vec<Note>, tgt: &[usize]) -> (usize, std::collections::BTreeSet<usize>) {
    let all = || tgt.iter().filter_map(|&k| notes.get(k)).map(|n| n.pitch as i32);
    let (Some(lo), Some(hi)) = (all().min(), all().max()) else { return Default::default() };
    repitch(notes, tgt, |p| (lo + hi - p as i32).clamp(0, 127) as u8)
}

/// Moves each of the notes `tgt` to the pitch `to` gives for its own, as `fit_to_scale` says.
fn repitch(notes: &mut Vec<Note>, tgt: &[usize], to: impl Fn(u8) -> u8) -> (usize, std::collections::BTreeSet<usize>) {
    let mut moved: std::collections::BTreeSet<usize> = Default::default();
    for &k in tgt {
        if let Some(n) = notes.get_mut(k) {
            let p = to(n.pitch);
            if p != n.pitch {
                n.pitch = p;
                moved.insert(k);
            }
        }
    }
    // (a switched-off note gives way to one that sounds: it is silent, and took that one's place - #1836)
    let mut there: std::collections::HashMap<(u8, i64), usize> = notes.iter().enumerate().filter(|(k, _)| !moved.contains(k)).map(|(k, n)| (note_place(n), k)).collect();
    for (k, n) in notes.iter().enumerate().filter(|(k, n)| !moved.contains(k) && !n.off) {
        there.insert(note_place(n), k);
    }
    let mut gone: std::collections::BTreeSet<usize> = Default::default();
    for &k in &moved {
        match there.entry(note_place(&notes[k])) {
            std::collections::hash_map::Entry::Occupied(mut e) if notes[*e.get()].off && !notes[k].off => {
                gone.insert(e.insert(k));
            }
            std::collections::hash_map::Entry::Occupied(_) => {
                gone.insert(k);
            }
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(k);
            }
        }
    }
    let mut k = 0;
    notes.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
    (moved.len(), gone)
}

/// Add Interval: a copy of each of the notes `tgt` (indexes into `notes`), `iv` semitones
/// above or below. A copy that would leave the note range, or land on a note already at that
/// start and pitch, is left out: clamped, it doubled a note - two at once, the stacked one hard
/// to see or pick (#759). A switched-off note there gives way to a copy that sounds (#1836), which takes
/// its place. Returns how many were added: up to the note limit every tool keeps to,
/// each looked up once - comparing each with every note froze the window on a clip of 100,000
/// (#1299).
pub(crate) fn add_interval(notes: &mut Vec<Note>, tgt: &[usize], iv: i32) -> usize {
    let mut there: std::collections::HashSet<(u8, i64)> = notes.iter().filter(|n| !n.off).map(note_place).collect();
    let mut silent: std::collections::HashMap<(u8, i64), usize> = notes.iter().enumerate().filter(|(_, n)| n.off).map(|(k, n)| (note_place(n), k)).collect();
    let room = crate::transform::MAX_GEN_NOTES.saturating_sub(notes.len());
    let extra: Vec<Note> = tgt
        .iter()
        .filter_map(|&k| notes.get(k))
        .filter_map(|n| {
            let p = n.pitch as i32 + iv;
            (0..=127).contains(&p).then_some(Note { pitch: p.clamp(0, 127) as u8, ..*n })
        })
        .filter(|n| !(n.off && silent.contains_key(&note_place(n))) && there.insert(note_place(n)))
        .take(room)
        .collect();
    let added = extra.len();
    for n in extra {
        match silent.remove(&note_place(&n)) {
            Some(k) => notes[k] = n,
            None => notes.push(n),
        }
    }
    added
}

/// The Loop Length field's text: bars . beats . sixteenths of `span` beats, counted from 0, by
/// the same rule as Start, End and Position (`bbs_parts`) - its own rounding of the sixteenths
/// could reach 4 and showed a loop of 3.9 beats as 0. 3. 4 (#862).
fn loop_len_text(span: f64, bar: f64) -> String {
    let (b, bt, six) = crate::widgets::bbs_parts(span, bar);
    format!("{b}.  {bt}.  {six}")
}

/// The clip panel's tempo and stretch buttons on a piece of a split Arrangement clip.
#[cfg(test)]
mod stretch_tests {
    use crate::app::App;
    use crate::model::{ArrClip, AudioData, AudioRef, Clip, Note, Song, TrackKind};

    /// `:2`, `*2`, a drag and a double-click on Seg. BPM, and Stretch x2 and /2 on a MIDI clip: a
    /// piece that starts inside its clip goes on starting at the same second of the audio, or the
    /// same note (#1255).
    #[test]
    fn a_split_piece_plays_the_same_part_after_a_stretch() {
        for (what, audio) in [("half", true), ("double", true), ("drag", true), ("double-click", true), ("x2", false), ("/2", false)] {
            let mut app = App::for_tests();
            app.song = Song::empty();
            app.song.tempo = 90.0;
            let t = app.song.add_track(if audio { TrackKind::Audio } else { TrackKind::Midi }, 0);
            let mut c = Clip::midi("loop", [0, 0, 0], 16.0);
            if audio {
                c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(8_000.0, vec![vec![0.1; 64_000]]))) });
                c.warp = true;
                c.warp_bpm = 120.0;
            } else {
                c.notes = (0..16).map(|k| Note { pitch: 40 + k, start: k as f64, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
            }
            // (split at beat 9: the right piece is the one in the panel, the left stays as it is)
            let mut right = ArrClip::new(9.0, 7.0, c.clone());
            right.offset = 9.0;
            app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 9.0, c), right];
            app.song.fix();
            let mut h = crate::testui::shown_clip(&mut app, t, 1);
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            let id = match what {
                "half" => egui::Id::new(("cp_wbpm_k", 0usize)),
                "double" => egui::Id::new(("cp_wbpm_k", 1usize)),
                "x2" => egui::Id::new("cp_x2"),
                "/2" => egui::Id::new("cp_d2"),
                _ => egui::Id::new("cp_wbpm"),
            };
            let at = h.rect_of(id).unwrap_or_else(|| panic!("{what}: not shown")).center();
            let button = |pressed| crate::testui::button(at, pressed);
            if what == "drag" {
                h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
                h.frame(vec![button(true)], &mut view);
                for k in 1..12 {
                    h.frame(vec![egui::Event::PointerMoved(at - egui::vec2(0.0, 6.0 * k as f32))], &mut view);
                }
                h.frame(vec![button(false)], &mut view);
            } else {
                h.click(at, false, &mut view);
                if what == "double-click" {
                    h.click(at, false, &mut view);
                }
            }
            drop(view);
            let a = &app.song.tracks[t].arrangement;
            let now = &a[1];
            if audio {
                assert!((now.clip.warp_bpm - 120.0).abs() > 1.0, "{what}: the tempo changed: {}", now.clip.warp_bpm);
                assert!((now.offset * 60.0 / now.clip.warp_bpm - 4.5).abs() < 1e-6, "{what}: starts {} s into the audio, 4.5 before", now.offset * 60.0 / now.clip.warp_bpm);
            } else {
                assert_ne!(now.clip.notes[9].start, 9.0, "{what}: stretched");
                assert!((now.offset - now.clip.notes[9].start).abs() < 1e-9, "{what}: starts at beat {}, its first note is at {}", now.offset, now.clip.notes[9].start);
            }
            assert_eq!((now.start, now.len, a[0].offset), (9.0, 7.0, 0.0), "{what}: its place in the Arrangement stays, and the other piece");
        }
    }
}

#[cfg(test)]
mod launch_quant_tests {
    use crate::app::App;
    use crate::model::Clip;

    /// The Quantize list says what a clip's own launch quantization is, whichever it came with,
    /// and offers the control bar's (#1300).
    #[test]
    fn the_quantize_list_names_every_launch_quantization() {
        let mut app = App::for_tests();
        let mut h = crate::testui::Harness::new(320.0, 4_000.0);
        let mut show = |clip: &mut Clip, h: &mut crate::testui::Harness, pick: Option<&str>| {
            let area = h.area;
            let mut changed = false;
            let mut view = |ui: &mut egui::Ui| app.clip_panel(ui, area, clip, &mut changed);
            h.frame(vec![], &mut view);
            if let Some(pick) = pick {
                h.click_id(egui::Id::new("cp_lq"), false, &mut view);
                assert!(h.click_label(pick, &mut view), "{pick}: {:?}", h.labels());
            }
        };
        let imported = (1..=14).filter_map(crate::als::quant_beats).map(Some).chain([None, Some(3.0)]);
        for (q, name) in imported.zip(["None", "8 Bars", "4 Bars", "2 Bars", "1 Bar", "1/2", "1/2T", "1/4", "1/4T", "1/8", "1/8T", "1/16", "1/16T", "1/32", "Global", "3 beats"]) {
            let mut clip = Clip::midi("a", [0, 0, 0], 4.0);
            clip.launch_quant = q;
            show(&mut clip, &mut h, None);
            assert!(h.painted.iter().any(|t| t == name), "{q:?} is {name}: {:?}", h.painted);
        }
        let mut clip = Clip::midi("a", [0, 0, 0], 4.0);
        for (pick, q) in [("8 Bars", Some(32.0)), ("1/4T", Some(2.0 / 3.0)), ("Global", None)] {
            show(&mut clip, &mut h, Some(pick));
            assert_eq!(clip.launch_quant, q, "{pick}");
        }
    }
}

#[cfg(test)]
mod loop_len_tests {
    /// No sixteenth of 4: 3.9 beats in 4/4 read 0. 3. 3 (as Start and End count), a hair under
    /// 4 beats reads a whole bar, 1. 0. 0 (it showed 0. 3. 4, #862).
    #[test]
    fn the_loop_length_never_shows_a_fourth_sixteenth() {
        assert_eq!(super::loop_len_text(3.9, 4.0), "0.  3.  3");
        assert_eq!(super::loop_len_text(3.999_999_9, 4.0), "1.  0.  0");
        assert_eq!(super::loop_len_text(4.0, 4.0), "1.  0.  0");
        for k in 0..2_000 {
            let t = super::loop_len_text(k as f64 * 0.013, 4.0);
            let six: i64 = t.rsplit(' ').next().unwrap().parse().unwrap();
            assert!((0..4).contains(&six), "{t}");
        }
    }
}

#[cfg(test)]
mod arp_tests {
    use super::*;

    /// Add Interval leaves out a copy past the note range or on a note already there (#759).
    #[test]
    fn add_interval_makes_no_doubled_notes() {
        let n = |pitch: u8, start: f64| Note { pitch, start, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        // 127 can't go up; 60 +12 lands on the 72 already there; 50 +12 is new
        let mut notes = vec![n(127, 0.0), n(60, 1.0), n(72, 1.0), n(50, 2.0)];
        let added = add_interval(&mut notes, &[0, 1, 3], 12);
        assert_eq!(added, 1, "only 50 + 12");
        let at = |p: u8, s: f64| notes.iter().filter(|x| x.pitch == p && (x.start - s).abs() < 1e-9).count();
        assert_eq!((at(127, 0.0), at(72, 1.0), at(62, 2.0)), (1, 1, 1), "no note doubled: {notes:?}");
        // and down past 0
        let mut low = vec![n(5, 0.0)];
        assert_eq!(add_interval(&mut low, &[0], -12), 0);
        assert_eq!(low.len(), 1);
    }

    /// The Pitch box dragged past the highest or lowest note moves a chord as far as all of it can
    /// go, as it stands; at the end it is no edit (#1293).
    #[test]
    fn the_pitch_box_keeps_a_chord_at_the_ends_of_the_range() {
        use crate::app::App;
        for (dy, want) in [(-300.0, [127, 124, 120]), (300.0, [7, 4, 0])] {
            let mut app = App::for_tests();
            app.song = crate::model::Song::empty();
            let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
            let up = if dy < 0.0 { 60 } else { 0 };
            let n = |pitch: u8| Note { pitch, start: 1.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
            let mut c = Clip::midi("chord", [0, 0, 0], 4.0);
            c.notes = vec![n(62 + up), n(59 + up), n(55 + up)];
            app.song.tracks[t].arrangement = vec![crate::model::ArrClip::new(0.0, 4.0, c)];
            let mut h = crate::testui::shown_clip(&mut app, t, 0);
            let frame = |app: &mut App, h: &mut crate::testui::Harness, ev: Vec<egui::Event>| h.frame(ev, &mut |ui: &mut egui::Ui| app.detail_view(ui));
            app.sel.set_notes(vec![0, 1, 2]);
            frame(&mut app, &mut h, vec![]);
            let at = h.rect_of(egui::Id::new("cp_pitchbox")).expect("the Pitch box").center();
            let button = crate::testui::button;
            frame(&mut app, &mut h, vec![egui::Event::PointerMoved(at)]);
            frame(&mut app, &mut h, vec![button(at, true)]);
            for k in 1..=6 {
                frame(&mut app, &mut h, vec![egui::Event::PointerMoved(at + egui::vec2(0.0, dy * k as f32 / 6.0))]);
            }
            let at = at + egui::vec2(0.0, dy);
            let pitches = |app: &App| app.song.tracks[t].arrangement[0].clip.notes.iter().map(|n| n.pitch).collect::<Vec<_>>();
            for _ in 0..8 {
                frame(&mut app, &mut h, vec![egui::Event::PointerMoved(at + egui::vec2(0.0, dy))]);
                frame(&mut app, &mut h, vec![egui::Event::PointerMoved(at + egui::vec2(0.0, dy * 2.0))]);
            }
            assert_eq!(pitches(&app), want, "dragged {dy}");
            let edits = app.changes;
            frame(&mut app, &mut h, vec![egui::Event::PointerMoved(at + egui::vec2(0.0, dy * 3.0))]);
            assert_eq!(app.changes, edits, "nothing left to move is no edit");
            frame(&mut app, &mut h, vec![button(at + egui::vec2(0.0, dy * 3.0), false)]);
            assert_eq!(pitches(&app), want);
        }
    }

    /// Add Interval on a clip of 60,000 notes is done at once and stops at the note limit, saying
    /// so (#1299).
    #[test]
    fn add_interval_on_a_big_clip_is_quick_and_bounded() {
        use crate::app::App;
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        let mut c = Clip::midi("big", [0, 0, 0], 30_000.0);
        c.notes = (0..60_000).map(|k| Note { pitch: 40 + (k % 12) as u8, start: k as f64 * 0.5, len: 0.25, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
        app.song.tracks[t].arrangement = vec![crate::model::ArrClip::new(0.0, 30_000.0, c)];
        let mut h = crate::testui::shown_clip(&mut app, t, 0);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        let at = h.rect_of(egui::Id::new("cp_addint")).expect("Add Interval").center();
        let from = std::time::Instant::now();
        h.click(at, false, &mut view);
        drop(view);
        assert_eq!(app.song.tracks[t].arrangement[0].clip.notes.len(), crate::transform::MAX_GEN_NOTES);
        assert!(app.status.contains("note limit"), "{}", app.status);
        // (comparing every pair took over a minute in a test build)
        assert!(from.elapsed().as_secs_f32() < 20.0, "{:?}", from.elapsed());
    }

    /// Arpeggiate keeps each note's probability, velocity range and expression (#292).
    #[test]
    fn arpeggiate_keeps_a_notes_settings() {
        let mut c = Clip::midi("a", [0, 0, 0], 4.0);
        let mut src = Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 0.5, vel_dev: 20, expr: Default::default(), off: false };
        src.expr.n[1] = 1;
        src.expr.pts[1][0] = [0.0, 0.7];
        c.notes.push(src);
        arpeggiate(&mut c, &[0], 0, 1, 12, 0.25, 0.5);
        assert!(c.notes.len() >= 4);
        assert!(c.notes.iter().all(|x| x.prob == 0.5 && x.vel_dev == 20 && [0.0, 0.5, 1.0].iter().all(|&t| x.expr.value(1, t) == Some(0.7)) && x.expr.n[0] == 0 && x.expr.n[2] == 0));
    }

    /// Arpeggiate on a note a billion beats long stops at the tools' limit (#169), and on a clip
    /// of 100,000 notes it is one pass, not a comparison of every pair (#291).
    #[test]
    fn arpeggiate_is_bounded() {
        let mut c = Clip::midi("a", [0, 0, 0], 4.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 1e9, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        let (made, _) = arpeggiate(&mut c, &[0], 0, 1, 12, 1.0 / 32.0, 0.5);
        assert!(made <= crate::transform::MAX_GEN_NOTES && c.notes.len() <= crate::transform::MAX_GEN_NOTES, "{made}");
        let mut c = Clip::midi("b", [0, 0, 0], 4.0);
        for k in 0..100_000 {
            c.notes.push(Note { pitch: 60 + (k % 3) as u8, start: (k / 3) as f64 * 0.25, len: 0.25, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        let tgt: Vec<usize> = (0..c.notes.len()).collect();
        // (a bound only a comparison of every pair - 5 billion of them - could miss: 0.5 s
        // measured the shared CI runner, not the code, and failed the Build at 548 ms - #904)
        let t0 = std::time::Instant::now();
        arpeggiate(&mut c, &tgt, 0, 1, 12, 0.25, 0.5);
        assert!(t0.elapsed().as_secs_f64() < 5.0, "{:?}", t0.elapsed());
    }

    /// A long pad and later chords at 1/32 in a clip near the note limit: the chords that fit
    /// are arpeggiated, and those the limit leaves no room for stay as they were instead of
    /// being deleted (#791).
    #[test]
    fn arpeggiate_past_the_limit_keeps_the_chords_it_cant_do() {
        let note = |pitch: u8, start: f64, len: f64| Note { pitch, start, len, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        let mut c = Clip::midi("a", [0, 0, 0], 4.0);
        let max = crate::transform::MAX_GEN_NOTES;
        // untouched notes leave room for one chord's 32 steps and a few more
        c.notes = (0..max - 40).map(|k| note(90, 100.0 + k as f64, 0.5)).collect();
        let n0 = c.notes.len();
        c.notes.extend([note(40, 0.0, 1.0), note(44, 0.0, 1.0), note(47, 0.0, 1.0), note(41, 4.0, 1.0), note(45, 4.0, 1.0), note(48, 4.0, 1.0), note(60, 8.0, 1e9)]);
        let tgt: Vec<usize> = (n0..c.notes.len()).collect();
        let (made, kept) = arpeggiate(&mut c, &tgt, 0, 1, 12, 1.0 / 32.0, 0.5);
        assert_eq!(made, 32, "the first chord arpeggiated");
        assert_eq!(kept, 2, "the second chord and the pad left as they were");
        assert!(c.notes.len() <= max, "{}", c.notes.len());
        for p in [41, 45, 48] {
            assert!(c.notes.iter().any(|n| n.pitch == p && n.start == 4.0 && n.len == 1.0), "the second chord's {p} is kept");
        }
        assert!(c.notes.iter().any(|n| n.pitch == 60 && n.start == 8.0 && n.len == 1e9), "the pad is kept");
        assert_eq!(c.notes.len(), n0 + 32 + 4);
    }
}

/// A greyed-out button (the Set button while the clip isn't playing) takes no click and is
/// disabled for screen readers; enabled, it clicks (#818: the hover-only sense of a greyed
/// button became a click target, named as an enabled button).
#[cfg(test)]
mod greyed_button_tests {
    use egui::{Event, pos2};

    /// Clicks the Set button drawn with `enabled` and returns (clicked, disabled in the tree).
    fn click_set(enabled: bool) -> (bool, bool) {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::craftui::install(&ctx);
        let area = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(300.0, 100.0));
        let (mut clicked, mut disabled) = (false, false);
        let at = pos2(20.0 + 50.0 - 13.0, 10.0 + 7.5);
        let b = |pressed| crate::testui::button(at, pressed);
        let frames = [vec![], vec![Event::PointerMoved(at)], vec![b(true)], vec![b(false)], vec![]];
        for (k, events) in frames.into_iter().enumerate() {
            crate::craftui::root_input(&ctx);
            let input = egui::RawInput { events, time: Some(k as f64 * 0.05), screen_rect: Some(area), focused: true, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| clicked |= super::set_btn(ui, 20.0, 50.0, 10.0, "set_start", enabled).clicked());
            out.textures_delta.clear();
            if let Some(u) = out.platform_output.accesskit_update {
                for (_, n) in u.nodes {
                    if n.label() == Some("Set") {
                        disabled = n.is_disabled();
                    }
                }
            }
        }
        (clicked, disabled)
    }

    #[test]
    fn a_greyed_out_button_takes_no_click_and_reads_disabled() {
        assert_eq!(click_set(true), (true, false), "enabled: it clicks and reads enabled");
        assert_eq!(click_set(false), (false, true), "greyed out: no click, and disabled in the tree");
    }
}

/// The tools that move notes keep each one in what the clip plays (`crate::model::PlaySpan`).
#[cfg(test)]
mod edge_tests {
    use crate::app::App;
    use crate::model::{ArrClip, Clip, Note, PoolGroove, TrackKind, clip_end, clip_start, once_len};
    use egui::Id;

    fn note(pitch: u8, start: f64, len: f64) -> Note {
        Note { pitch, start, len, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }
    }

    /// An eight-beat clip on the Arrangement, looped from beat 4 or not at all, with these notes.
    fn with(looping: bool, notes: &[(u8, f64, f64)]) -> (App, usize) {
        let mut c = Clip::midi("c", [0, 0, 0], 8.0);
        (c.looping, c.loop_start) = (looping, if looping { 4.0 } else { 0.0 });
        c.notes = notes.iter().map(|n| note(n.0, n.1, n.2)).collect();
        let (mut app, t) = placed(c, 16.0);
        (app.pr_grid, app.view) = (0.25, crate::app::View::Arrange);
        (app, t)
    }

    /// A Set whose one track has clip `c` at the start of the Arrangement, `len` beats long there.
    fn placed(c: Clip, len: f64) -> (App, usize) {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        let t = app.song.add_track(TrackKind::Midi, 0);
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, len, c)];
        app.song.fix();
        (app, t)
    }

    /// `placed`, 64 beats of a clip `length` long with its End marker at `end`.
    fn ending(length: f64, end: f64, looping: bool) -> (App, usize) {
        let mut c = Clip::midi("c", [0, 0, 0], length);
        (c.looping, c.end_marker) = (looping, end);
        placed(c, 64.0)
    }

    /// Track `t` played on a synth at 120 BPM and 8,000 Hz: the loudest between two frames.
    fn played(app: &mut App, t: usize) -> impl Fn(usize, usize) -> f32 + use<> {
        app.song.tempo = 120.0;
        let synth = app.song.device("duo_synth").unwrap();
        app.song.tracks[t].devices = vec![synth];
        app.song.fix();
        let (data, _) = crate::engine::render_track(&app.song, t, 8_000).unwrap();
        move |from, to| data[from * 2..to * 2].iter().fold(0.0f32, |m, v| m.max(v.abs()))
    }

    /// The panel's Legato goes by the same end: the last note plays up to the End marker, not to the
    /// loop's length, before which it even began (#1559).
    #[test]
    fn legato_goes_to_the_end_marker() {
        for (end, looping, starts, lens) in [(8.0, false, [0.0, 2.0, 5.0, 7.0], [2.0, 3.0, 2.0, 1.0]), (8.0, false, [0.0, 1.0, 2.0, 3.0], [1.0, 1.0, 1.0, 5.0]), (8.0, true, [0.0, 1.0, 2.0, 3.0], [1.0, 1.0, 1.0, 1.0])] {
            let (mut app, t) = ending(4.0, end, looping);
            app.song.tracks[t].arrangement[0].clip.notes = starts.map(|start| note(60, start, 0.5)).into();
            let mut h = crate::testui::shown_clip(&mut app, t, 0);
            h.click_id(egui::Id::new("cp_leg"), false, &mut |ui: &mut egui::Ui| app.detail_view(ui));
            let got: Vec<f64> = app.song.tracks[t].arrangement[0].clip.notes.iter().map(|n| n.len).collect();
            assert_eq!(got, lens, "loop {looping}, from {starts:?}");
        }
    }

    /// Start and End with Loop off: Start stays before the clip's End, and can go past the loop's length
    /// when the End lies there - dragged, or with Set Start while it plays (#1484).
    #[test]
    fn start_stays_before_the_end_and_can_pass_the_loop() {
        // (dragged up far: a bar for each 6 points)
        for (length, end, looping, most) in [(16.0, 4.0, false, 3.75), (4.0, 32.0, false, 31.75), (16.0, 0.0, false, 15.75), (8.0, 32.0, true, 7.75)] {
            let (mut app, t) = ending(length, end, looping);
            let mut h = crate::testui::shown_clip(&mut app, t, 0);
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            let at = h.rect_of(egui::Id::new("cp_start")).expect("Start").center();
            h.drag(at, at - egui::vec2(0.0, 90.0), &mut view);
            drop(view);
            let c = &app.song.tracks[t].arrangement[0].clip;
            assert_eq!((clip_start(c), c.start_marker), (most, most), "length {length}, end {end}, loop {looping}");
            assert_eq!(once_len(c), if looping { length } else { clip_end(c) - most });
        }
        // Set Start at beat 24, with the End at 32
        let (mut app, t) = ending(16.0, 32.0, false);
        app.rv.playing = true;
        app.rv.beat = 24.0;
        let mut h = crate::testui::shown_clip(&mut app, t, 0);
        let at = h.rect_of(egui::Id::new("cp_set_start")).expect("Set").center();
        h.click(at, false, &mut |ui: &mut egui::Ui| app.detail_view(ui));
        let a = &app.song.tracks[t].arrangement[0];
        assert_eq!(a.clip.start_marker, 24.0);
        // and the engine plays from there to the End: the note at 25 is one beat in
        let mut a = a.clone();
        a.clip.notes = vec![note(60, 25.0, 1.0)];
        assert_eq!(crate::editops::arr_clip_notes(&a)[0].start, 1.0);
        app.song.tracks[t].arrangement = vec![a];
        let peak = played(&mut app, t);
        assert!(peak(0, 3_900) < 1e-4 && peak(4_000, 8_000) > 0.01, "silent for a beat, then the note");
    }

    /// Button `id` of the clip panel, clicked.
    fn click(app: &mut App, t: usize, id: Id) {
        let mut h = crate::testui::shown_clip(app, t, 0);
        h.ctx.data_mut(|d| d.insert_temp(Id::new(("clipsec", "transform")), true));
        h.click_id(id, false, &mut |ui: &mut egui::Ui| app.detail_view(ui));
        app.finish_edit();
    }

    /// Transform tool `name` with the settings `vals`, by its button.
    fn transform(app: &mut App, t: usize, name: &str, vals: &[i32]) {
        let k = crate::transform::TRANSFORMS.iter().position(|x| x.name == name).unwrap() as i32;
        let c = &mut app.song.tracks[t].arrangement[0].clip;
        c.tool_set("tf", vec![k + 1]);
        c.tool_set(&format!("tf:{name}"), vals.to_vec());
        click(app, t, Id::new(("toolgo", "tf")));
    }

    fn clip(app: &App, t: usize) -> &Clip {
        &app.song.tracks[t].arrangement[0].clip
    }

    fn starts(app: &App, t: usize) -> Vec<f64> {
        clip(app, t).notes.iter().map(|n| (n.start * 1000.0).round() / 1000.0).collect()
    }

    /// Quantize - the tool and the command - with a downbeat played early, and Strum with a chord
    /// near the end: every note still plays, on the loop's next pass, or in a clip played once just
    /// before its end (#1445).
    #[test]
    fn quantize_and_strum_keep_every_note_playing() {
        let last = 8.0 - 1.0 / 32.0;
        for looping in [true, false] {
            for tool in [true, false] {
                let (mut app, t) = with(looping, &[(60, 7.95, 0.2), (62, 5.05, 0.2)]);
                if tool {
                    transform(&mut app, t, "Quantize", &[1, 100, 0]);
                } else {
                    app.sel.set_clip(Some(crate::app::ClipSel::Arr(t, 0)));
                    app.quantize_selected();
                }
                assert_eq!(starts(&app, t), [if looping { 4.0 } else { (last * 1000.0f64).round() / 1000.0 }, 5.0], "loop {looping}, the tool {tool}");
            }
            let (mut app, t) = with(looping, &[(60, 7.75, 1.0), (64, 7.75, 1.0), (67, 7.75, 1.0), (71, 7.75, 1.0)]);
            transform(&mut app, t, "Strum", &[250, 0]);
            if looping {
                assert_eq!(starts(&app, t), [7.75, 4.0, 4.25, 4.5]);
            }
            let heard = crate::editops::arr_clip_notes(&app.song.tracks[t].arrangement[0]);
            assert_eq!([60, 64, 67, 71].map(|p| heard.iter().any(|n| n.pitch == p)), [true; 4], "loop {looping}: the chord's notes");
        }
        // a note that wasn't heard - in the clip's start, cut off by Start - goes where it is sent
        let (mut app, t) = with(false, &[(60, 1.05, 0.2)]);
        app.song.tracks[t].arrangement[0].clip.start_marker = 2.0;
        transform(&mut app, t, "Quantize", &[1, 100, 0]);
        assert_eq!(starts(&app, t), [1.0]);
        // and Ornament puts no grace note before the first beat of the loop, where it never plays
        let (mut app, t) = with(true, &[(60, 4.0, 0.5), (62, 5.0, 0.5)]);
        transform(&mut app, t, "Ornament", &[60, 0, 60]);
        assert_eq!(starts(&app, t).len(), 3, "a grace note for beat 5 alone: {:?}", starts(&app, t));
    }

    /// Duplicate Loop's button: the clip sounds as it did. A note held past the loop's end was cut
    /// there on every pass, but rang on over the second half (#1462).
    #[test]
    fn duplicate_loop_leaves_the_sound_as_it_was() {
        let (mut app, t) = with(true, &[(62, 4.0, 0.5), (60, 7.5, 2.0)]);
        let heard = |app: &App| {
            let mut v: Vec<(u8, i64, i64)> = crate::editops::arr_clip_notes(&app.song.tracks[t].arrangement[0]).iter().map(|n| (n.pitch, (n.start * 1000.0).round() as i64, (n.len * 1000.0).round() as i64)).collect();
            v.sort_by_key(|n| (n.1, n.0));
            v
        };
        let before = heard(&app);
        assert_eq!(before[1], (60, 7500, 500), "cut at the loop's end");
        click(&mut app, t, Id::new("cp_dupl"));
        assert_eq!(clip(&app, t).length, 12.0);
        assert_eq!(heard(&app), before);
    }

    /// Stacks writes a chord a bar: the bar of the clip's own signature, else of the one in force
    /// where it lies (#1448).
    #[test]
    fn stacks_writes_a_chord_a_bar() {
        for (own, changed, want) in [(None, false, vec![0.0, 3.0, 6.0]), (Some((5, 4)), false, vec![0.0, 5.0]), (None, true, vec![0.0, 2.0, 4.0, 6.0])] {
            let (mut app, t) = with(false, &[]);
            (app.song.sig_num, app.song.sig_den) = (3, 4);
            if changed {
                app.song.sig_changes = vec![crate::model::SigChange { beat: 0.0, num: 2, den: 4 }];
            }
            let c = &mut app.song.tracks[t].arrangement[0].clip;
            c.sig = own;
            let k = crate::transform::GENERATORS.iter().position(|g| g.name == "Stacks").unwrap() as i32;
            c.tool_set("gen", vec![k]);
            let mut h = crate::testui::shown_clip(&mut app, t, 0);
            h.ctx.data_mut(|d| d.insert_temp(Id::new(("clipsec", "generate")), true));
            h.click_id(Id::new(("toolgo", "gen")), false, &mut |ui: &mut egui::Ui| app.detail_view(ui));
            let mut s = starts(&app, t);
            s.dedup();
            assert_eq!(s, want, "own signature {own:?}, changed {changed}");
        }
    }

    /// A groove, as the clip plays and written in with Commit (#1454).
    #[test]
    fn a_groove_keeps_every_note_playing() {
        let straight = || crate::library::groove_from_notes("Straight 8ths", &[], 0.5);
        let mut pg = PoolGroove { groove: crate::library::GrooveFile { timing: vec![0.0], grid: 0.5, ..straight() }, base: 0.5, quantize: 0.0, timing: 1.0, random: 0.0, velocity: 0.0 };
        // one played early for the loop's next downbeat
        let (mut app, t) = with(true, &[(60, 7.9, 0.4)]);
        app.song.groove_amount = 1.0;
        app.song.groove_pool = vec![pg.clone()];
        app.song.tracks[t].arrangement[0].clip.groove = Some(0);
        // (half a second a beat; the pass from beat 8 starts with it)
        let peak = played(&mut app, t);
        assert!(peak(8 * 4_000 + 200, 8 * 4_000 + 1_600) > 0.01, "the grooved note sounds on the next pass");
        click(&mut app, t, Id::new("cp_commit"));
        assert_eq!((starts(&app, t), clip(&app, t).groove), (vec![4.0], None));
        // the loop's first note, moved by Random: never before the loop
        pg.random = 1.0;
        pg.timing = 0.0;
        let mut moved = false;
        for k in 0..12 {
            let (mut app, t) = with(true, &[(60 + k, 4.0, 0.4), (48, 7.99, 0.4)]);
            app.song.groove_amount = 1.0;
            app.song.groove_pool = vec![pg.clone()];
            app.song.tracks[t].arrangement[0].clip.groove = Some(0);
            click(&mut app, t, Id::new("cp_commit"));
            let s = starts(&app, t);
            assert!(clip(&app, t).notes.iter().all(|n| (4.0..8.0).contains(&n.start)), "{s:?}");
            moved |= s[0] != 4.0;
        }
        assert!(moved, "Random moved some");
    }

    /// Humanize, and Reverse with a note ringing past the end (#1483).
    #[test]
    fn humanize_and_reverse_keep_every_note_playing() {
        for looping in [true, false] {
            let (mut app, t) = with(looping, &(0..24).map(|k| (60 + k, if k % 2 == 0 { 7.99 } else { 4.0 }, 0.2)).collect::<Vec<_>>());
            app.pr_grid = 4.0;
            click(&mut app, t, Id::new("cp_hum"));
            let s = starts(&app, t);
            let from = if looping { 4.0 } else { 0.0 };
            // (not `s`, rounded: 7.9996 is in the clip)
            assert!(clip(&app, t).notes.iter().all(|n| (from..8.0).contains(&n.start)), "loop {looping}: {s:?}");
            assert!(s.iter().any(|s| ![4.0, 7.99].contains(s)), "it moved them");
        }
        let (mut app, t) = with(false, &[(60, 0.0, 0.5), (62, 7.0, 3.0)]);
        click(&mut app, t, Id::new("cp_rev"));
        assert_eq!(starts(&app, t), [7.5, 0.0]);
    }
}
