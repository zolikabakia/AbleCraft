//! The granular instruments' panels: the sample view every granular device shares (times, the
//! file's name, length and channels, zoom, the Sample Start / End region, Position with the
//! grain size, the Spray range, and live marks where the grains are playing), and the own
//! layouts of Grain Stream and Grain Studio. Also the one control cell (name, knob or switch,
//! value) every device panel draws its controls with.

use crate::app::App;
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, Id, Painter, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use soundcraft_dsp::Unit;

/// A control cell's size (points).
pub const CELL: [f32; 2] = [58.0, 58.0];

/// Grain Stream's sections: their names and controls, in order.
const STREAM_SECTIONS: [(&str, &[&str]); 8] = [
    ("Grain", &["rate", "rate_key", "rate_random", "rate_lfo", "spread"]),
    ("File Pos", &["position", "pos_key", "pos_lfo"]),
    ("Spray", &["spray", "spray_way", "slope"]),
    ("LFO", &["lfo_cycle", "lfo_shape", "lfo_restart", "lfo_key"]),
    ("Scan", &["scan", "scan_curve", "scan_key", "scan_vel", "scan_dist"]),
    ("Window", &["window", "win_shape", "tilt", "spike", "gap"]),
    ("AM", &["am", "flux", "residual"]),
    ("Output", &["transpose", "root", "attack", "release", "vel", "voices", "hold", "level"]),
];

/// Grain Studio's knob row, in groups (a gap and a line between groups).
const STUDIO_ROW: [&[&str]; 4] = [
    &["mode", "position", "scan", "size", "shape"],
    &["variation"],
    &["transpose", "spread", "lfo_freq", "lfo_amt", "cutoff", "level"],
    &["voices", "mono", "glide", "hold"],
];

/// Grain Studio's modulation view: sections and their controls.
const STUDIO_MOD: [(&str, &[&str]); 4] = [
    ("Envelope 1  Volume", &["a1", "d1", "s1", "r1"]),
    ("Envelope 2", &["a2", "d2", "s2", "r2"]),
    ("LFO", &["lfo_shape", "lfo_sync", "lfo_rate", "lfo_restart"]),
    ("Filter", &["filter", "flt_type", "res", "root"]),
];

/// How wide a granular device with its own panel is.
pub fn panel_width(kind: &str) -> f32 {
    match kind {
        "drum_bus" => crate::drumbusview::DRUM_BUS_W,
        "grain_stream" => {
            let cols: usize = STREAM_SECTIONS.iter().map(|(_, c)| c.len().div_ceil(2)).sum();
            cols as f32 * (CELL[0] + 2.0) + STREAM_SECTIONS.len() as f32 * 8.0 + 12.0
        }
        "grain_studio" => {
            let cells: usize = STUDIO_ROW.iter().map(|g| g.len()).sum();
            56.0 + cells as f32 * (CELL[0] + 2.0) + STUDIO_ROW.len() as f32 * 10.0 + 8.0
        }
        _ => 0.0,
    }
}

fn index_of(d: &Device, id: &str) -> Option<usize> {
    d.info()?.params.iter().position(|p| p.id == id)
}

impl App {
    /// Control `i` of device `d`, drawn at `r`, can be mapped to a key or a controller: called for
    /// each one a panel draws itself (`param_cell` does it for its own - #1485).
    pub(crate) fn param_spot(&mut self, r: Rect, d: &Device, i: usize) {
        // (a mapping and a modulator keep a control by a one-byte number: past the 256th it
        // wrapped round onto another control, so none is offered there - #694)
        if let Ok(k) = u8::try_from(i) {
            self.map_spot(r, MapTarget::DeviceParam(d.uid, k));
        }
    }

    /// One control of a device in `cell`: its name, a knob (or a switch, or a drop-down) and its
    /// value. A control that does nothing in the device's current mode is dimmed, and the Info
    /// View says why (src/device_modes.rs).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn param_cell(&mut self, ui: &mut egui::Ui, p: &Painter, cell: Rect, d: &Device, nd: &mut Device, i: usize, changed: &mut bool) {
        let Some(info) = d.info() else { return };
        let Some(pi) = info.params.get(i) else { return };
        let key = u8::try_from(i).ok();
        self.param_spot(cell, d, i);
        let name_y = cell.top() + 6.0;
        let idle = crate::device_modes::idle(d, pi.id);
        let name_col = if idle.is_some() { crate::theme::g(96) } else { DIM() };
        p.with_clip_rect(cell).text(pos2(cell.center().x, name_y), Align2::CENTER_CENTER, pi.name, tiny(), name_col);
        if let Some(why) = idle {
            let hr = ui.interact(Rect::from_min_size(cell.min, vec2(cell.width(), 12.0)), Id::new(("didle", d.uid, i)), Sense::HOVER);
            self.hint(&hr, pi.name, &format!("Does nothing right now: {why}"));
        }
        let v = nd.params.get(i).copied().unwrap_or(pi.default);
        match pi.unit {
            Unit::Toggle => {
                let br = Rect::from_center_size(pos2(cell.center().x, cell.top() + 28.0), vec2(40.0, 16.0));
                if toggle_box(ui, Id::new(("dt", d.uid, i)), br, v >= 0.5, if v >= 0.5 { "On" } else { "Off" }, ACCENT()).clicked() {
                    nd.set(pi.id, if v >= 0.5 { 0.0 } else { 1.0 });
                    *changed = true;
                }
            }
            Unit::Choice => {
                let br = Rect::from_center_size(pos2(cell.center().x, cell.top() + 28.0), vec2(cell.width() - 2.0, 18.0));
                let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(br));
                let cur = pi.format(v);
                egui::ComboBox::from_id_salt(("dc", d.uid, i)).width(cell.width() - 24.0).selected_text(egui::RichText::new(cur).size(10.0)).show_ui(&mut cui, |ui| {
                    crate::menus::popup_ui(ui);
                    for (k, lab) in pi.choices.iter().enumerate() {
                        if ui.selectable_label(v as usize == k, *lab).clicked() {
                            nd.set(pi.id, k as f32);
                            *changed = true;
                        }
                    }
                });
            }
            _ => {
                let kr = Rect::from_center_size(pos2(cell.center().x, cell.top() + 29.0), vec2(30.0, 30.0));
                let mut t = pi.to_normalized(v);
                let bip = pi.min < 0.0 && pi.max > 0.0;
                let kcol = if !d.on || idle.is_some() { DIM() } else { ACCENT() };
                let kresp = knob_at(ui, Id::new(("dk", d.uid, i)), pi.name, kr, &mut t, pi.to_normalized(pi.default), kcol, bip);
                if kresp.changed() {
                    nd.set(pi.id, pi.from_normalized(t));
                    *changed = true;
                }
                let now = nd.params.get(i).copied().unwrap_or(pi.default);
                // moved by a modulator (an LFO...): a dot on the knob's ring where the
                // modulation has it now, and the value it has now under the knob
                let aimed = |m: &Device| key.is_some_and(|k| m.on && crate::fx::is_modulator(&m.kind) && m.mod_targets().contains(&(d.uid, k)));
                let moved: f32 = self.song.track(self.sel.track()).map(|t| {
                    t.devices.iter().filter(|m| aimed(m)).filter_map(|m| self.probes.get(&m.uid).map(|pr| pr.modv)).sum()
                }).unwrap_or(0.0);
                let modulated = self.song.track(self.sel.track()).is_some_and(|t| t.devices.iter().any(aimed));
                let shown = if modulated { pi.from_normalized((pi.to_normalized(now) + moved).clamp(0.0, 1.0)) } else { now };
                if modulated {
                    let tn = pi.to_normalized(shown);
                    let a = std::f32::consts::PI * 0.75 + std::f32::consts::PI * 1.5 * tn;
                    let rr = kr.width() * 0.5 - 2.0;
                    let dot = pos2(kr.center().x + a.cos() * rr, kr.center().y + a.sin() * rr);
                    p.circle_filled(dot, 3.0, Color32::WHITE);
                    p.circle_stroke(dot, 3.0, Stroke::new(1.0, Color32::BLACK));
                }
                if kresp.hovered() || kresp.dragged() {
                    let mut note = idle.map(|w| format!(" Does nothing right now: {w}")).unwrap_or_default();
                    if modulated {
                        note.push_str(&format!(" A modulator moves it: now {} (the white dot).", pi.format(shown)));
                    }
                    self.info = Some((format!("{}: {}", d.display_name(), pi.name), format!("{}  (range {} to {}). Drag up/down; Shift for fine steps; double-click resets.{note}", pi.format(now), pi.format(pi.min), pi.format(pi.max))));
                    focus_brackets(p, cell.shrink(2.0));
                }
                p.text(pos2(cell.center().x, cell.top() + 52.0), Align2::CENTER_CENTER, pi.format(shown), tiny(), if idle.is_some() { DIM() } else if modulated { ACCENT() } else { TEXT() });
            }
        }
    }

    /// The cell of control `id` (nothing when the device has no such control).
    #[allow(clippy::too_many_arguments)]
    fn cell_by_id(&mut self, ui: &mut egui::Ui, p: &Painter, cell: Rect, d: &Device, nd: &mut Device, id: &str, changed: &mut bool) {
        if let Some(i) = index_of(d, id) {
            self.param_cell(ui, p, cell, d, nd, i, changed);
        }
    }

    /// The sample view of the granular devices and the One-Shot Sampler, in `wr`.
    pub(crate) fn sample_view(&mut self, ui: &mut egui::Ui, p: &Painter, wr: Rect, d: &Device, nd: &mut Device, changed: &mut bool) {
        p.rect_filled(wr, crate::theme::rr(2.0), crate::theme::g(24));
        let Some(data) = d.sample.as_ref().and_then(|s| s.data.as_ref()) else {
            p.text(wr.center(), Align2::CENTER_CENTER, "Drop Sample Here", egui::FontId::proportional(13.0), DIM());
            let hr = ui.interact(wr, Id::new(("grain_empty", d.uid)), Sense::hover());
            self.hint(&hr, "Sample", "Drop an audio file from the browser or your computer here, or use Load.");
            return;
        };
        let secs = data.seconds().max(0.001) as f32;
        let ds = d.kind == "drum_sampler";
        let pv = |id: &str| d.get(id).unwrap_or(0.0);
        // the zoom: (how many times closer, the middle of what shows), per device
        let zid = Id::new(("grain_zoom", d.uid));
        let (mut zoom, mut mid_f): (f32, f32) = ui.ctx().data(|m| m.get_temp(zid)).unwrap_or((1.0, 0.5));
        let half = 0.5 / zoom;
        mid_f = mid_f.clamp(half, 1.0 - half);
        let (lo_v, hi_v) = (mid_f - half, mid_f + half);
        // the region in use, Position within it, Spray and the grain's length
        let (rs, re) = if ds { (0.0, 1.0) } else { (pv("region_start").min(pv("region_end")) / 100.0, pv("region_start").max(pv("region_end")) / 100.0) };
        let rl = (re - rs).max(0.001);
        let pos_id = if ds { "start" } else { "position" };
        let pos_rel = pv(pos_id) / 100.0;
        let pos = if ds { pos_rel } else { rs + pos_rel * rl };
        let spray = match d.kind.as_str() {
            "grain_studio" => pv("variation") / 100.0 * rl * 0.25,
            _ => pv("spray") * 0.001 / secs,
        };
        let size = match d.kind.as_str() {
            "grain_stream" => pv("gap") / 100.0 / pv("rate").max(0.1) / secs,
            _ => pv("size") * 0.001 / secs,
        };
        let wave = Rect::from_min_max(pos2(wr.left() + 2.0, wr.top() + 16.0), pos2(wr.right() - 2.0, wr.bottom() - 18.0));
        let f2x = |f: f32| wave.left() + ((f - lo_v) / (hi_v - lo_v)) * wave.width();
        let x2f = |x: f32| (lo_v + (x - wave.left()) / wave.width() * (hi_v - lo_v)).clamp(0.0, 1.0);
        let wp = p.with_clip_rect(wave);
        // the played part (spray range, or what a hit plays)
        let (lo_f, hi_f) = if ds { (pos, pos + pv("length") / 100.0) } else { ((pos - spray).max(rs), (pos + spray).min(re)) };
        wp.rect_filled(Rect::from_min_max(pos2(f2x(lo_f), wave.top()), pos2(f2x(hi_f), wave.bottom())), 0.0, Color32::from_rgba_unmultiplied(255, 180, 80, 36));
        // the waveform, both sides drawn over each other when stereo
        let mid = wave.center().y;
        let nps = data.peaks.len().max(1);
        let stereo = data.ch().len() > 1;
        for x in 0..wave.width() as usize {
            let f = lo_v + (x as f32 / wave.width()) * (hi_v - lo_v);
            // (audio with no frames has no peaks: drawn flat, not a crash - #529)
            let (lo, hi) = data.peaks.get(((f * nps as f32) as usize).min(nps - 1)).copied().unwrap_or((0.0, 0.0));
            let xx = wave.left() + x as f32;
            wp.line_segment([pos2(xx, mid - hi * wave.height() * 0.45), pos2(xx, mid - lo * wave.height() * 0.45)], Stroke::new(1.0, shade(ACCENT(), 0.85)));
        }
        // outside the part in use, dimmed
        let (use_lo, use_hi) = if ds { (pos, (pos + pv("length") / 100.0).min(1.0)) } else { (rs, re) };
        wp.rect_filled(Rect::from_min_max(wave.min, pos2(f2x(use_lo), wave.bottom())), 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
        wp.rect_filled(Rect::from_min_max(pos2(f2x(use_hi), wave.top()), wave.max), 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
        // Position: a band one grain long, and its line
        let x = f2x(pos);
        if !ds {
            wp.rect_filled(Rect::from_min_max(pos2(x, wave.top()), pos2(f2x(pos + size).max(x + 3.0), wave.bottom())), 0.0, Color32::from_rgba_unmultiplied(200, 200, 200, 46));
        }
        wp.line_segment([pos2(x, wave.top()), pos2(x, wave.bottom())], Stroke::new(1.5, Color32::WHITE));
        // where the grains are playing now (from the engine), brighter for louder grains
        if let Some(points) = self.probes.get(&d.uid).map(|pr| pr.points.clone()) {
            for c in points.chunks(2) {
                if let [f, lvl] = c {
                    let gx = f2x(*f);
                    let a = (60.0 + lvl * 195.0) as u8;
                    wp.line_segment([pos2(gx, wave.top() + 4.0), pos2(gx, wave.bottom() - 4.0)], Stroke::new(1.5, Color32::from_rgba_unmultiplied(255, 255, 255, a)));
                }
            }
            if !points.is_empty() {
                ui.ctx().request_repaint();
            }
        }
        // the readouts: Position's time and one grain's length, top left; the length and the
        // channels top right; the file's name along the bottom
        let fmt = |s: f32| format!("{:02}:{:06.3}", (s / 60.0) as u32, s % 60.0);
        p.text(wr.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, fmt(pos * secs), tiny(), TEXT());
        if !ds {
            p.text(wr.left_top() + vec2(80.0, 3.0), Align2::LEFT_TOP, format!("grain {:.0} ms", size * secs * 1000.0), tiny(), DIM());
        }
        p.text(wr.right_top() + vec2(-5.0, 3.0), Align2::RIGHT_TOP, format!("{:.1} s  {}", secs, if stereo { "stereo" } else { "mono" }), tiny(), DIM());
        let name = d.sample.as_ref().map(|s| std::path::Path::new(&s.path).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()).unwrap_or_default();
        p.with_clip_rect(Rect::from_min_max(pos2(wr.left(), wave.bottom()), pos2(wr.right() - 145.0, wr.bottom()))).text(pos2(wr.left() + 5.0, wr.bottom() - 9.0), Align2::LEFT_CENTER, name, tiny(), TEXT());
        // zoom: + closer, - further, All the whole sample
        let mut zb = |label: &str, k: usize| -> bool {
            let br = Rect::from_min_size(pos2(wr.right() - 86.0 + k as f32 * 28.0, wr.bottom() - 16.0), vec2(26.0, 14.0));
            toggle_box(ui, Id::new(("grain_zb", d.uid, k)), br, false, label, ACCENT()).clicked()
        };
        if zb("+", 0) {
            zoom = (zoom * 2.0).min(64.0);
            mid_f = pos;
        }
        if zb("-", 1) {
            zoom = (zoom / 2.0).max(1.0);
        }
        if zb("All", 2) {
            zoom = 1.0;
            mid_f = 0.5;
        }
        // a click or drag on the waveform sets Position (Start); registered before the flags,
        // so the flags win where they are
        let resp = ui.interact(wave, Id::new(("grain_wave", d.uid)), Sense::click_and_drag());
        // Ctrl + wheel zooms around the pointer (egui hands a Ctrl + wheel to the zoom, not the
        // scroll: read from the scroll, it never moved - #928), Shift + wheel scrolls
        if resp.hovered() {
            let (wheel, zd) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
            if (zd - 1.0).abs() > 1e-4 {
                if let Some(pp) = resp.hover_pos() {
                    // (what is under the pointer stays there: put in the middle, each step
                    // aimed at the next spot along and the view ran away - #1295)
                    let at = x2f(pp.x);
                    zoom = (zoom * zd).clamp(1.0, 64.0);
                    mid_f = at + (0.5 - (pp.x - wave.left()) / wave.width()) / zoom;
                }
            } else if wheel.x.abs() > 0.1 {
                // (turned with Shift it comes sideways, by the keys it began with, as for `widgets::sideways`:
                // one that only coasts as Shift goes down doesn't turn, and one begun with Shift coasts on
                // as it is let go - #1731)
                mid_f -= wheel.x * 0.002 / zoom;
            }
        }
        ui.ctx().data_mut(|m| m.insert_temp(zid, (zoom, mid_f)));
        let mut grabbed = false;
        let flags: Vec<(&str, f32, Color32, &str)> = if ds {
            vec![("length", use_hi, Color32::from_rgb(230, 110, 100), "E")]
        } else {
            // (each flag moves the control whose value it stands at: with Start above End the two
            // stand the other way round, and a small drag made the region jump - #1631)
            let (lo, hi) = if pv("region_start") > pv("region_end") { ("region_end", "region_start") } else { ("region_start", "region_end") };
            vec![(lo, rs, Color32::from_rgb(120, 210, 120), "S"), (hi, re, Color32::from_rgb(230, 110, 100), "E")]
        };
        for (id, f, col, tag) in flags {
            let fx = f2x(f);
            if fx < wave.left() - 1.0 || fx > wave.right() + 1.0 {
                continue;
            }
            p.line_segment([pos2(fx, wave.top()), pos2(fx, wave.bottom())], Stroke::new(1.2, col));
            let tr = Rect::from_center_size(pos2(fx, wave.top() + 6.0), vec2(12.0, 12.0));
            p.rect_filled(tr, crate::theme::rr(2.0), col);
            p.text(tr.center(), Align2::CENTER_CENTER, tag, tiny(), Color32::BLACK);
            let hit = Rect::from_min_max(pos2(fx - 5.0, wave.top()), pos2(fx + 5.0, wave.bottom()));
            let fr = ui.interact(hit, Id::new(("grain_flag", d.uid, tag)), Sense::click_and_drag());
            if let Some(i) = index_of(d, id) {
                self.param_spot(hit, d, i);
            }
            if fr.hovered() || fr.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if let Some(pp) = crate::widgets::handle_drag(ui, &fr, pos2(fx, wave.top())) {
                let v = x2f(pp.x) * 100.0;
                let v = match tag {
                    _ if ds => (v - pv("start")).max(0.5),
                    "S" => v.min(re * 100.0 - 0.5),
                    _ => v.max(rs * 100.0 + 0.5),
                };
                nd.set(id, v.clamp(0.0, 100.0));
                *changed = true;
                grabbed = true;
            }
            if fr.double_clicked() {
                nd.set(id, if tag == "S" { 0.0 } else { 100.0 });
                *changed = true;
                grabbed = true;
            }
            let what = match id {
                "region_start" => "Sample Start",
                "region_end" => "Sample End",
                _ => "Length",
            };
            self.hint(&fr, what, &format!("{:.1} % into the sample ({:.2} s). Drag to move it; double-click to put it back.", f * 100.0, f * secs));
        }
        if !grabbed
            && let (true, Some(pp)) = (resp.dragged() || resp.clicked(), resp.interact_pointer_pos()) {
                let at = x2f(pp.x);
                let v = if ds { at } else { ((at - rs) / rl).clamp(0.0, 1.0) };
                nd.set(pos_id, v * 100.0);
                *changed = true;
            }
        if ds {
            self.hint(&resp, "Start", &format!("Where each hit starts: {:.1} % into {:.2} s. Click or drag along the sample; the shaded part is what a hit plays - drag its E flag to change Length.", pos * 100.0, secs));
        } else {
            self.hint(&resp, "Position", &format!("Where the grains come from: {:.1} % of the part between S and E ({:.2} s in all). Click or drag along the sample; drag S and E to choose the part. The grey band is one grain, the shaded part the scatter, the white marks the grains playing now. + and - zoom (Ctrl + wheel too), All shows the whole sample.", pos_rel * 100.0, secs));
        }
    }

    /// A small Load button in the top right corner of a sample view.
    fn load_button(&mut self, ui: &mut egui::Ui, wr: Rect, d: &Device) {
        // (bottom right, beside the zoom buttons: the top corner holds the E flag)
        let lr = Rect::from_min_size(pos2(wr.right() - 140.0, wr.bottom() - 16.0), vec2(48.0, 14.0));
        if toggle_box(ui, Id::new(("grain_load", d.uid)), lr, false, "Load", ACCENT()).clicked() {
            self.ask_device_sample(d.uid, crate::model::AUDIO_EXTS);
        }
    }

    /// Grain Stream's panel in `body`: the sample across the top, then its sections side by
    /// side, each named over its controls.
    pub(crate) fn grain_stream_panel(&mut self, ui: &mut egui::Ui, p: &Painter, body: Rect, d: &Device, nd: &mut Device, changed: &mut bool) {
        let rows_h = CELL[1] * 2.0 + 4.0;
        let disp_h = (body.height() - rows_h - 18.0).max(46.0);
        let wr = Rect::from_min_size(body.min + vec2(4.0, 2.0), vec2(body.width() - 8.0, disp_h));
        self.sample_view(ui, p, wr, d, nd, changed);
        self.load_button(ui, wr, d);
        let mut x = body.left() + 6.0;
        let head_y = wr.bottom() + 3.0;
        for (name, ids) in STREAM_SECTIONS {
            let cols = ids.len().div_ceil(2);
            let w = cols as f32 * (CELL[0] + 2.0);
            let hr = Rect::from_min_size(pos2(x, head_y), vec2(w - 2.0, 14.0));
            p.rect_filled(hr, crate::theme::rr(2.0), crate::theme::g(40));
            p.text(hr.center(), Align2::CENTER_CENTER, name, tiny(), TEXT());
            for (k, id) in ids.iter().enumerate() {
                let (c, r) = (k / 2, k % 2);
                let cell = Rect::from_min_size(pos2(x + c as f32 * (CELL[0] + 2.0), hr.bottom() + 2.0 + r as f32 * (CELL[1] + 1.0)), vec2(CELL[0], CELL[1]));
                self.cell_by_id(ui, p, cell, d, nd, id, changed);
            }
            x += w + 8.0;
            p.line_segment([pos2(x - 5.0, head_y), pos2(x - 5.0, body.bottom() - 4.0)], Stroke::new(1.0, crate::theme::g(46)));
        }
    }

    /// Grain Studio's panel in `body`: a view switch on the left (the sample, or the envelopes,
    /// LFO and filter), the view, the modulation row for the picked control, and the knob row.
    pub(crate) fn grain_studio_panel(&mut self, ui: &mut egui::Ui, p: &Painter, body: Rect, d: &Device, nd: &mut Device, changed: &mut bool) {
        let row_top = body.bottom() - CELL[1] - 4.0;
        let strip = Rect::from_min_max(pos2(body.left() + 4.0, row_top - 24.0), pos2(body.right() - 4.0, row_top - 3.0));
        let disp = Rect::from_min_max(pos2(body.left() + 56.0, body.top() + 2.0), pos2(body.right() - 4.0, strip.top() - 3.0));
        // the view switch
        let vid = Id::new(("gs_view", d.uid));
        let mut mod_view: bool = ui.ctx().data(|m| m.get_temp(vid)).unwrap_or(false);
        let b1 = Rect::from_min_size(pos2(body.left() + 4.0, disp.top() + 4.0), vec2(48.0, 22.0));
        let b2 = Rect::from_min_size(pos2(body.left() + 4.0, b1.bottom() + 4.0), vec2(48.0, 22.0));
        let r1 = toggle_box(ui, Id::new(("gs_v1", d.uid)), b1, !mod_view, "Sample", ACCENT());
        let r2 = toggle_box(ui, Id::new(("gs_v2", d.uid)), b2, mod_view, "Mod", ACCENT());
        if r1.clicked() {
            mod_view = false;
        }
        if r2.clicked() {
            mod_view = true;
        }
        self.hint(&r1, "Sample View", "Shows the sample: Position, the grains playing, Sample Start and End, and zoom.");
        self.hint(&r2, "Modulation View", "Shows the two envelopes, the LFO and the filter.");
        ui.ctx().data_mut(|m| m.insert_temp(vid, mod_view));
        if mod_view {
            p.rect_filled(disp, crate::theme::rr(2.0), crate::theme::g(24));
            let sw = disp.width() / STUDIO_MOD.len() as f32;
            for (k, (name, ids)) in STUDIO_MOD.iter().enumerate() {
                let sec = Rect::from_min_size(pos2(disp.left() + k as f32 * sw, disp.top()), vec2(sw, disp.height()));
                if k > 0 {
                    p.line_segment([pos2(sec.left(), sec.top() + 4.0), pos2(sec.left(), sec.bottom() - 4.0)], Stroke::new(1.0, crate::theme::g(46)));
                }
                p.text(sec.left_top() + vec2(8.0, 5.0), Align2::LEFT_TOP, *name, tiny(), DIM());
                let cells_top = sec.bottom() - CELL[1] - 2.0;
                // an envelope's shape, from its four controls
                if k < 2 {
                    let pre = if k == 0 { "1" } else { "2" };
                    let g = |id: &str| d.get(&format!("{id}{pre}")).unwrap_or(0.0);
                    let gr = Rect::from_min_max(pos2(sec.left() + 10.0, sec.top() + 20.0), pos2(sec.right() - 10.0, cells_top - 4.0));
                    if gr.height() > 6.0 {
                        let (a, dd, s, r) = (g("a").max(1.0).ln(), g("d").max(1.0).ln(), g("s") / 100.0, g("r").max(1.0).ln());
                        let total = (a + dd + r + 4.0).max(1.0);
                        let xa = gr.left() + a / total * gr.width();
                        let xd = xa + dd / total * gr.width();
                        let xs = xd + 4.0 / total * gr.width();
                        let y = |v: f32| gr.bottom() - v * gr.height();
                        let col = if k == 0 { ACCENT() } else { Color32::from_rgb(80, 200, 220) };
                        p.add(egui::Shape::line(vec![pos2(gr.left(), y(0.0)), pos2(xa, y(1.0)), pos2(xd, y(s)), pos2(xs, y(s)), pos2(gr.right(), y(0.0))], Stroke::new(1.6, col)));
                    }
                }
                let n = ids.len() as f32;
                let cw = ((sw - 8.0) / n).min(CELL[0] + 2.0);
                for (j, id) in ids.iter().enumerate() {
                    let cell = Rect::from_min_size(pos2(sec.left() + 4.0 + j as f32 * cw, cells_top), vec2(cw - 2.0, CELL[1]));
                    self.cell_by_id(ui, p, cell, d, nd, id, changed);
                }
            }
        } else {
            self.sample_view(ui, p, disp, d, nd, changed);
            self.load_button(ui, disp, d);
        }
        // the knob row; the picked control (its modulation shows in the row above) is marked
        let tid = Id::new(("gs_target", d.uid));
        let mut target: usize = ui.ctx().data(|m| m.get_temp(tid)).unwrap_or(0);
        let mut x = body.left() + 4.0;
        for (gi, group) in STUDIO_ROW.iter().enumerate() {
            if gi > 0 {
                p.line_segment([pos2(x - 5.0, row_top), pos2(x - 5.0, body.bottom() - 4.0)], Stroke::new(1.0, crate::theme::g(46)));
            }
            for id in group.iter() {
                let cell = Rect::from_min_size(pos2(x, row_top), vec2(CELL[0], CELL[1]));
                if let Some(ti) = crate::grain::STUDIO_TARGETS.iter().position(|(t, _)| t == id) {
                    // pressing on a control picks it for the modulation row
                    if ui.input(|i| i.pointer.primary_pressed()) && ui.rect_contains_pointer(cell) {
                        target = ti;
                    }
                    if ti == target {
                        let tc = cell.center_top();
                        p.add(egui::Shape::convex_polygon(vec![tc + vec2(-5.0, -2.0), tc + vec2(5.0, -2.0), tc + vec2(0.0, 3.0)], ACCENT(), Stroke::NONE));
                        p.rect_stroke(cell, crate::theme::rr(3.0), Stroke::new(1.0, shade(ACCENT(), 0.6)), StrokeKind::Inside);
                    }
                }
                self.cell_by_id(ui, p, cell, d, nd, id, changed);
                x += CELL[0] + 2.0;
            }
            x += 10.0;
        }
        ui.ctx().data_mut(|m| m.insert_temp(tid, target));
        // the modulation row: how much each source moves the picked control
        p.rect_filled(strip, crate::theme::rr(2.0), crate::theme::g(30));
        let (tname_id, tname) = crate::grain::STUDIO_TARGETS[target.min(crate::grain::STUDIO_TARGETS.len() - 1)];
        p.text(pos2(strip.left() + 6.0, strip.center().y), Align2::LEFT_CENTER, format!("{tname} from"), tiny(), DIM());
        let sw = (strip.width() - 110.0) / crate::grain::STUDIO_SOURCES.len() as f32;
        for (k, (sid, sname)) in crate::grain::STUDIO_SOURCES.iter().enumerate() {
            let id = crate::grain::mod_id(tname_id, sid);
            let v = d.get(&id).unwrap_or(0.0);
            let cr = Rect::from_min_size(pos2(strip.left() + 104.0 + k as f32 * sw, strip.top()), vec2(sw - 4.0, strip.height()));
            p.text(pos2(cr.left() + 2.0, cr.center().y), Align2::LEFT_CENTER, *sname, tiny(), TEXT());
            let vc = if v.abs() > 0.01 { ACCENT() } else { Color32::from_rgb(80, 200, 220) };
            p.text(pos2(cr.right() - 4.0, cr.center().y), Align2::RIGHT_CENTER, format!("{v:.0}"), tiny(), vc);
            let resp = ui.interact(cr, Id::new(("gs_mod", d.uid, k, target)), Sense::click_and_drag());
            if let Some(i) = index_of(d, &id) {
                self.param_spot(cr, d, i);
            }
            if resp.hovered() || resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                p.rect_stroke(cr, crate::theme::rr(2.0), Stroke::new(1.0, crate::theme::g(90)), StrokeKind::Inside);
            }
            if resp.dragged() {
                let dl = resp.drag_delta();
                let fine = ui.input(|i| i.modifiers.shift);
                let nv = (v + (dl.x - dl.y) * if fine { 0.1 } else { 0.5 }).clamp(-100.0, 100.0);
                nd.set(&id, nv);
                *changed = true;
            }
            if resp.double_clicked() {
                nd.set(&id, 0.0);
                *changed = true;
            }
            self.hint(&resp, &format!("{tname} from {sname}"), &format!("How much {sname} moves {tname}: {v:.0} % (-100 to 100; 100 % with the source at full travels the control's whole range). Drag up or right to raise it, Shift for fine steps; double-click sets 0. Press on a control below to pick it."));
        }
    }
}

/// Ctrl + wheel over the sample of a Grain Stream (and Grain Studio, Drum Sampler: the same
/// view) zooms in: egui puts a Ctrl + wheel into the zoom, and the view read the scroll (#928).
#[cfg(test)]
mod wheel_zoom_tests {
    use crate::app::App;
    use egui::{Event, Id, MouseWheelUnit, Rect, pos2, vec2};

    #[test]
    fn ctrl_and_the_wheel_zoom_the_sample_view() {
        let mut app = App::for_tests();
        let mut d = app.song.device("grain_stream").expect("a Grain Stream");
        let ch: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        d.sample = Some(crate::model::AudioRef { path: "tone.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(48_000.0, vec![ch.clone(), ch]))) });
        let uid = d.uid;
        let mut h = crate::testui::Harness::new(800.0, 400.0);
        let wr = Rect::from_min_size(pos2(20.0, 20.0), vec2(600.0, 200.0));
        let mut view = |ui: &mut egui::Ui| {
            let p = ui.painter().clone();
            let mut nd = d.clone();
            let mut changed = false;
            app.sample_view(ui, &p, wr, &d, &mut nd, &mut changed);
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let zoom = |h: &crate::testui::Harness| h.ctx.data(|m| m.get_temp::<(f32, f32)>(Id::new(("grain_zoom", uid)))).map_or(1.0, |z| z.0);
        let before = zoom(&h);
        let at = h.rect_of(Id::new(("grain_wave", uid))).expect("the waveform").center();
        h.mods = egui::Modifiers::CTRL;
        h.frame(vec![Event::PointerMoved(at)], &mut view);
        h.frame(vec![Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, 1.0), modifiers: egui::Modifiers::CTRL, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }], &mut view);
        for _ in 0..4 {
            h.frame(vec![], &mut view);
        }
        let after = zoom(&h);
        drop(view);
        assert!(after > before, "zoomed in: {before} -> {after}");
    }

    /// What lies under the pointer stays under it, step after step (#1295).
    #[test]
    fn ctrl_and_the_wheel_zoom_around_the_pointer() {
        for frac in [0.2f32, 0.5, 0.8] {
            let mut app = App::for_tests();
            let mut d = app.song.device("grain_stream").expect("a Grain Stream");
            d.sample = Some(crate::model::AudioRef { path: "tone.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(48_000.0, vec![vec![0.1; 48_000]]))) });
            let mut h = crate::testui::Harness::new(800.0, 400.0);
            let wr = Rect::from_min_size(pos2(20.0, 20.0), vec2(600.0, 200.0));
            let mut view = |ui: &mut egui::Ui| {
                let p = ui.painter().clone();
                app.sample_view(ui, &p, wr, &d, &mut d.clone(), &mut false);
            };
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            let wave = h.rect_of(Id::new(("grain_wave", d.uid))).expect("the waveform");
            let at = pos2(wave.left() + wave.width() * frac, wave.center().y);
            h.mods = egui::Modifiers::CTRL;
            h.frame(vec![Event::PointerMoved(at)], &mut view);
            let mut zoom = 1.0;
            for _ in 0..6 {
                h.frame(vec![Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, 1.0), modifiers: egui::Modifiers::CTRL, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }], &mut view);
                h.frame(vec![], &mut view);
                let (z, mid) = h.ctx.data(|m| m.get_temp::<(f32, f32)>(Id::new(("grain_zoom", d.uid)))).unwrap();
                let under = mid + (frac - 0.5) / z;
                assert!((under - frac).abs() < 0.002, "zoom {z}: {under} under the pointer, not {frac}");
                assert!(z > zoom, "it zooms");
                zoom = z;
            }
        }
    }

    /// Shift with the wheel moves the view along; Shift pressed while a trackpad's scroll coasts doesn't, and
    /// one begun with Shift goes as far whether Shift is held on or let go meanwhile (#1731).
    #[test]
    fn a_coasting_scroll_doesnt_move_the_view() {
        use egui::{Modifiers, MouseWheelSource as By, TouchPhase as Phase};
        let mut ends = vec![];
        for (first, then, moves) in [(Modifiers::NONE, Modifiers::SHIFT, false), (Modifiers::SHIFT, Modifiers::NONE, true), (Modifiers::SHIFT, Modifiers::SHIFT, true)] {
            let mut app = App::for_tests();
            let mut d = app.song.device("grain_stream").expect("a Grain Stream");
            d.sample = Some(crate::model::AudioRef { path: "tone.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(48_000.0, vec![vec![0.1; 48_000]]))) });
            let mut h = crate::testui::Harness::new(800.0, 400.0);
            let id = Id::new(("grain_zoom", d.uid));
            h.ctx.data_mut(|m| m.insert_temp(id, (4.0f32, 0.5f32)));
            let wr = Rect::from_min_size(pos2(20.0, 20.0), vec2(600.0, 200.0));
            let mut view = |ui: &mut egui::Ui| {
                let p = ui.painter().clone();
                app.sample_view(ui, &p, wr, &d, &mut d.clone(), &mut false);
            };
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            let at = h.rect_of(Id::new(("grain_wave", d.uid))).expect("the waveform").center();
            h.frame(vec![Event::PointerMoved(at)], &mut view);
            for (source, mods) in [(By::Trackpad, first), (By::Momentum, then)] {
                h.mods = mods;
                for (phase, by) in [(Phase::Start, 0.0), (Phase::Move, -20.0), (Phase::Move, -20.0), (Phase::End, 0.0)] {
                    h.frame(vec![Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, by), modifiers: mods, phase, source }], &mut view);
                }
            }
            let (z, mid) = h.ctx.data(|m| m.get_temp::<(f32, f32)>(id)).unwrap();
            assert!(z == 4.0 && (mid != 0.5) == moves, "begun with {first:?}, coasting with {then:?}: {z} {mid}");
            ends.extend(moves.then_some(mid));
        }
        assert!((ends[0] - ends[1]).abs() < 1e-4, "Shift let go as it coasts, and held on: {ends:?}");
    }
}
