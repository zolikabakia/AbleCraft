//! The Drum Bus's own panel: three columns of controls - Drive (its curve, Trim and Comp),
//! Crunch / Damp / Transients, and Boom / its pitch / its decay - and a dark meter panel with
//! the Boom's level (Bass), the output left and right (Out, red above full scale) with an arrow
//! that sets the output gain, and Dry/Wet. Laid out the way the person's picture of the original
//! arranges it, drawn with AbleCraft's own controls (the person asked for the feedback to show
//! on the device itself).

use crate::app::App;
use crate::model::Device;
use crate::widgets::{ACCENT, DIM, tiny, toggle_box};
use egui::{Align2, Color32, Id, Painter, Rect, Sense, Stroke, pos2, vec2};

/// How wide the Drum Bus panel is (its controls and the meter panel).
pub const DRUM_BUS_W: f32 = 3.0 * 66.0 + 132.0 + 16.0;

fn idx(d: &Device, id: &str) -> Option<usize> {
    d.info()?.params.iter().position(|p| p.id == id)
}

impl App {
    /// The Drum Bus panel in `body` (below the title).
    pub(crate) fn drum_bus_panel(&mut self, ui: &mut egui::Ui, p: &Painter, body: Rect, d: &Device, nd: &mut Device, changed: &mut bool) {
        let col_w = 66.0;
        let cell = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(col_w - 8.0, 58.0));
        let x0 = body.left() + 4.0;
        let row = ((body.height() - 4.0) / 3.0).clamp(52.0, 64.0);
        // column 1: Drive, its curve, Trim and Comp
        if let Some(i) = idx(d, "drive") {
            self.param_cell(ui, p, cell(x0, body.top()), d, nd, i, changed);
        }
        if let Some(i) = idx(d, "drive_type") {
            let cur = nd.params.get(i).copied().unwrap_or(0.0).round() as usize;
            for (k, name) in crate::fx2::DRUMBUS_DRIVE_TYPES.iter().enumerate() {
                let br = Rect::from_min_size(pos2(x0 + 4.0, body.top() + row - 2.0 + k as f32 * 15.0), vec2(col_w - 16.0, 13.0));
                if toggle_box(ui, Id::new(("dbtype", d.uid, k)), br, cur == k, name, ACCENT()).on_hover_text("The drive's curve: Soft rounds gently, Medium pushes harder, Hard all but clips.").clicked() {
                    nd.set("drive_type", k as f32);
                    *changed = true;
                }
            }
        }
        // (below the three curve buttons: Trim's name, its field, then Comp)
        let trim_y = body.top() + row - 2.0 + 3.0 * 15.0 + 6.0;
        if let Some(i) = idx(d, "trim") {
            p.text(pos2(x0 + 4.0, trim_y), Align2::LEFT_CENTER, "Trim", tiny(), DIM());
            self.value_box(ui, Rect::from_min_size(pos2(x0 + 4.0, trim_y + 6.0), vec2(col_w - 16.0, 14.0)), d, nd, i, changed);
        }
        if let Some(i) = idx(d, "comp") {
            let on = nd.params.get(i).copied().unwrap_or(0.0) >= 0.5;
            let br = Rect::from_min_size(pos2(x0 + 4.0, (trim_y + 25.0).min(body.bottom() - 15.0)), vec2(col_w - 16.0, 14.0));
            if toggle_box(ui, Id::new(("dbcomp", d.uid)), br, on, "Comp", ACCENT()).on_hover_text("A fixed bus compressor before the drive, for drums that sit tighter.").clicked() {
                nd.set("comp", if on { 0.0 } else { 1.0 });
                *changed = true;
            }
        }
        // columns 2 and 3
        for (c, ids) in [(1.0, ["crunch", "damp", "transients"]), (2.0, ["boom", "boom_freq", "boom_decay"])] {
            for (k, id) in ids.iter().enumerate() {
                if let Some(i) = idx(d, id) {
                    self.param_cell(ui, p, cell(x0 + c * col_w, body.top() + k as f32 * row), d, nd, i, changed);
                }
            }
        }
        // the dividing lines between the columns
        for c in 1..3 {
            let x = x0 + c as f32 * col_w - 5.0;
            p.line_segment([pos2(x, body.top() + 4.0), pos2(x, body.bottom() - 4.0)], Stroke::new(1.0, crate::theme::g(60)));
        }
        // the meter panel
        let mp = Rect::from_min_max(pos2(x0 + 3.0 * col_w, body.top() + 2.0), pos2(body.right() - 2.0, body.bottom() - 2.0));
        p.rect_filled(mp, crate::theme::rr(3.0), crate::theme::g(28));
        let foot = 22.0;
        let meters = Rect::from_min_max(pos2(mp.left() + 8.0, mp.top() + 16.0), pos2(mp.right() - 8.0, mp.bottom() - foot - 14.0));
        let half = meters.width() * 0.5;
        let bass_r = Rect::from_min_max(pos2(meters.left() + half * 0.5 - 7.0, meters.top()), pos2(meters.left() + half * 0.5 + 7.0, meters.bottom()));
        let out_r = Rect::from_min_max(pos2(meters.left() + half * 1.5 - 9.0, meters.top()), pos2(meters.left() + half * 1.5 + 9.0, meters.bottom()));
        p.text(pos2(bass_r.center().x, mp.top() + 8.0), Align2::CENTER_CENTER, "Bass", tiny(), DIM());
        p.text(pos2(out_r.center().x, mp.top() + 8.0), Align2::CENTER_CENTER, "Out", tiny(), DIM());
        // Bass: how loud the Boom is now (orange)
        let probe = self.probes.get(&d.uid);
        let bass = probe.and_then(|pr| pr.points.first().copied()).unwrap_or(0.0);
        p.rect_filled(bass_r, crate::theme::rr(1.0), crate::theme::g(18));
        let bh = bass_r.height() * bass.clamp(0.0, 1.0).sqrt();
        if bh > 0.5 && d.on {
            // (rounded like its well and like the other meters' bars)
            let fill = Rect::from_min_max(pos2(bass_r.left() + 2.0, bass_r.bottom() - bh), pos2(bass_r.right() - 2.0, bass_r.bottom()));
            p.rect_filled(fill, crate::theme::rr(crate::widgets::meter_round(fill.width()).min(bh * 0.5)), Color32::from_rgb(240, 150, 40));
        }
        let boom = idx(d, "boom").and_then(|i| nd.params.get(i).copied()).unwrap_or(0.0);
        p.text(pos2(bass_r.center().x, meters.bottom() + 8.0), Align2::CENTER_CENTER, format!("{boom:.1} %"), tiny(), DIM());
        // Out: the output, left and right (red above 0 dB)
        let peaks = probe.filter(|_| d.on).map(|pr| pr.peak_lr).unwrap_or([0.0; 2]);
        self.device_meter(ui, p, out_r, d.uid, peaks);
        // the output gain: an arrow beside the Out meter, dragged up or down
        if let Some(i) = idx(d, "output")
            && let Some(pi) = d.info().and_then(|inf| inf.params.get(i)) {
                let v = nd.params.get(i).copied().unwrap_or(pi.default);
                let t = pi.to_normalized(v);
                let ay = out_r.bottom() - t * out_r.height();
                let ax = out_r.right() + 3.0;
                let tri = vec![pos2(ax, ay), pos2(ax + 9.0, ay - 5.0), pos2(ax + 9.0, ay + 5.0)];
                let ar = Rect::from_min_max(pos2(ax - 1.0, out_r.top() - 4.0), pos2(ax + 12.0, out_r.bottom() + 4.0));
                let resp = ui.interact(ar, Id::new(("dbout", d.uid)), Sense::CLICK | Sense::DRAG);
                p.add(egui::Shape::convex_polygon(tri, if resp.hovered() || resp.dragged() { Color32::WHITE } else { crate::theme::g(190) }, Stroke::NONE));
                if resp.dragged() {
                    let nt = (t - resp.drag_delta().y / out_r.height()).clamp(0.0, 1.0);
                    nd.set(pi.id, pi.clamp(pi.from_normalized(nt)));
                    *changed = true;
                }
                if resp.double_clicked() {
                    nd.set(pi.id, pi.default);
                    *changed = true;
                }
                if resp.hovered() || resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }
                self.hint(&resp, "Output", &format!("{}. Drag the arrow up or down to set the output gain; double-click resets it.", pi.format(v)));
                p.text(pos2(out_r.center().x, meters.bottom() + 8.0), Align2::CENTER_CENTER, pi.format(v), tiny(), ACCENT());
            }
        // Dry/Wet along the bottom
        if let Some(i) = idx(d, "mix") {
            let fy = mp.bottom() - foot + 4.0;
            p.text(pos2(mp.left() + 8.0, fy + 7.0), Align2::LEFT_CENTER, "Dry/Wet", tiny(), DIM());
            self.value_box(ui, Rect::from_min_max(pos2(mp.right() - 52.0, fy), pos2(mp.right() - 6.0, fy + 15.0)), d, nd, i, changed);
        }
    }

    /// A value field (Trim, Dry/Wet): its value on a lit field; drag up or down to change it,
    /// Shift for fine steps, double-click to reset.
    pub(crate) fn value_box(&mut self, ui: &mut egui::Ui, r: Rect, d: &Device, nd: &mut Device, i: usize, changed: &mut bool) {
        let p = ui.painter().clone();
        let Some(pi) = d.info().and_then(|inf| inf.params.get(i)) else { return };
        let v = nd.params.get(i).copied().unwrap_or(pi.default);
        let resp = ui.interact(r, Id::new(("dvbox", d.uid, i)), Sense::CLICK | Sense::DRAG);
        let fill = if d.on { crate::theme::lerp(ACCENT(), crate::theme::g(40), 0.15) } else { crate::theme::g(60) };
        p.rect_filled(r, crate::theme::rr(2.0), fill);
        p.text(r.center(), Align2::CENTER_CENTER, pi.format(v), tiny(), crate::theme::on_fill(fill));
        if resp.dragged() {
            let fine = ui.input(|i| i.modifiers.shift);
            let k = if fine { 0.001 } else { 0.005 };
            let nt = (pi.to_normalized(v) - resp.drag_delta().y * k).clamp(0.0, 1.0);
            nd.set(pi.id, pi.clamp(pi.from_normalized(nt)));
            *changed = true;
        }
        if resp.double_clicked() {
            nd.set(pi.id, pi.default);
            *changed = true;
        }
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        self.hint(&resp, pi.name, &format!("{}  (range {} to {}). Drag up or down; Shift for fine steps; double-click resets.", pi.format(v), pi.format(pi.min), pi.format(pi.max)));
    }
}
