//! What a Set refers to but this computer hasn't got: hosted plug-ins that aren't installed (or
//! don't load) and samples whose files aren't found. Each keeps its place and what it was - a
//! missing plug-in stays in its chain as a placeholder with its name, format and saved sound, a
//! clip with no file says so - so the Set can be seen as it was made and saved without loss.

use crate::app::App;
use crate::model::*;
use crate::plugins::Missing;
use crate::widgets::*;
use egui::{Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// The colour of "missing" marks: an amber warning.
pub const MISSING_COL: Color32 = Color32::from_rgb(232, 168, 56);

/// The placeholder's width in the device chain.
pub const PLACEHOLDER_W: f32 = 250.0;

/// How a missing plug-in is named: its saved name and format, or its id when the Set is older
/// than saved names.
pub fn plugin_label(d: &Device) -> String {
    match d.plugin.as_ref().filter(|t| !t.name.is_empty()) {
        Some(t) if !t.format.is_empty() => format!("{} ({})", t.name, t.format),
        Some(t) => t.name.clone(),
        None => d.kind.clone(),
    }
}

/// Every hosted plug-in in the Set that isn't in this computer's plug-in list (by its label,
/// each once), at any depth of racks and kit returns. Uses the list only: no plug-in is loaded.
pub fn plugins_not_installed(song: &Song) -> Vec<String> {
    fn walk(ds: &[Device], out: &mut Vec<String>, known: &[String]) {
        for d in ds {
            if crate::plugins::is_hosted(&d.kind) && !known.contains(&d.kind) {
                let l = plugin_label(d);
                if !out.contains(&l) {
                    out.push(l);
                }
            }
            for c in d.chains.iter().chain(d.kit_returns.iter()) {
                walk(&c.devices, out, known);
            }
        }
    }
    if crate::plugins::hosting_disabled() {
        return vec![];
    }
    let known: Vec<String> = crate::plugins::list().into_iter().map(|e| e.id).collect();
    let mut out = vec![];
    for t in song.all_tracks() {
        walk(&t.devices, &mut out, &known);
    }
    out
}

/// The samples the Set refers to whose files weren't found (each path once).
pub fn samples_missing(song: &Song) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (_, a) in song.audio_refs() {
        if a.data.is_none() && !a.path.is_empty() && !out.contains(&a.path) {
            out.push(a.path.clone());
        }
    }
    out
}

/// A file's name from a path saved on any system (a Windows path read on Linux too).
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// What opening a Set adds to its "Opened ..." note: the plug-ins and samples it uses that
/// this computer hasn't got (empty when it has them all).
pub fn opening_note(song: &Song) -> String {
    let mut s = String::new();
    let plugs = plugins_not_installed(song);
    if !plugs.is_empty() {
        s += &format!(". Not installed here: {} (kept in the Set as placeholders)", plugs.join(", "));
    }
    let samples = samples_missing(song);
    if let Some(first) = samples.first() {
        s += &format!(". {} sample(s) not found (first: {}): File > Locate Missing Samples", samples.len(), file_name(first));
    }
    s
}

/// Draws "missing" over a clip body whose audio file wasn't found (the clip keeps its place
/// and length; it plays nothing until the file is found).
pub fn draw_missing_audio(p: &egui::Painter, body: Rect, path: &str) {
    if body.width() < 12.0 || body.height() < 6.0 {
        return;
    }
    // light diagonal hatching, then the file's name
    let clip = p.with_clip_rect(body.intersect(p.clip_rect()));
    let step = 10.0;
    let mut x = body.left() - body.height();
    let col = Color32::from_rgba_unmultiplied(MISSING_COL.r(), MISSING_COL.g(), MISSING_COL.b(), 60);
    while x < body.right() {
        clip.line_segment([pos2(x, body.bottom()), pos2(x + body.height(), body.top())], Stroke::new(1.0, col));
        x += step;
    }
    let text = format!("Missing: {}", file_name(path));
    clip.text(pos2(body.left() + 4.0, body.center().y), Align2::LEFT_CENTER, text, tiny(), MISSING_COL);
}

impl App {
    /// A hosted plug-in that isn't here, in its place in the chain: its name, format and maker,
    /// why it isn't playing, and - when the same plug-in is installed in another format - a
    /// button to use that one instead. Its saved sound (state) and controls stay in the Set, so
    /// saving here loses nothing. Returns 0 to delete it, as `device_panel` does.
    pub(crate) fn missing_plugin_panel(&mut self, ui: &mut egui::Ui, tr: TrackRef, di: usize, h: f32, d: &Device) -> Option<i32> {
        let why = crate::plugins::missing_without_loading(&d.kind);
        let tag = d.plugin.clone().unwrap_or_default();
        let (r, resp) = ui.allocate_exact_size(vec2(PLACEHOLDER_W, h), Sense::CLICK);
        let p = ui.painter().clone();
        let selected = self.sel.device() == Some(di);
        self.dev_rects.push((di, r));
        p.rect_filled(r, crate::theme::rr(3.0), PANEL2());
        p.rect_stroke(r, crate::theme::rr(3.0), Stroke::new(1.0, if selected { SEL() } else { MISSING_COL }), StrokeKind::Inside);
        if resp.clicked() {
            self.sel.set_device(Some(di));
            self.sel.set_clip(None);
        }
        // the title: its name, and a button to remove it
        let title = Rect::from_min_size(r.min, vec2(r.width(), 20.0));
        p.rect_filled(title, crate::theme::rr(3.0), crate::theme::g(if selected { 78 } else { 56 }));
        let name = if tag.name.is_empty() { "Unknown plug-in".to_string() } else { tag.name.clone() };
        p.with_clip_rect(title.shrink2(vec2(22.0, 0.0))).text(pos2(title.left() + 8.0, title.center().y), Align2::LEFT_CENTER, &name, small(), TEXT());
        let tresp = ui.interact(Rect::from_min_max(title.min, pos2(title.right() - 22.0, title.bottom())), Id::new(("dtitle", d.uid)), Sense::CLICK | Sense::DRAG);
        if tresp.clicked() {
            self.sel.set_device(Some(di));
            self.sel.set_clip(None);
        }
        if tresp.drag_started() {
            self.dev_drag = Some((tr, di));
            self.sel.set_device(Some(di));
        }
        let xr = Rect::from_center_size(pos2(title.right() - 11.0, title.center().y), vec2(16.0, 16.0));
        let xresp = ui.interact(xr, Id::new(("dmissing_x", d.uid)), Sense::CLICK);
        p.text(xr.center(), Align2::CENTER_CENTER, "\u{00D7}", small(), if xresp.hovered() { TEXT() } else { DIM() });
        if xresp.on_hover_text("Remove this plug-in from the chain").clicked() {
            return Some(0);
        }
        // what it was and why it is silent
        let body = Rect::from_min_max(pos2(r.left() + 8.0, title.bottom() + 6.0), pos2(r.right() - 8.0, r.bottom() - 6.0));
        let mut y = body.top();
        let mut line = |text: String, col: Color32, font: egui::FontId| {
            let g = ui.painter().layout(text, font, col, body.width());
            let hgt = g.size().y;
            if y + hgt <= body.bottom() {
                p.galley(pos2(body.left(), y), g, col);
            }
            y += hgt + 4.0;
        };
        let head = match why {
            Missing::NotInstalled => "Plug-in missing",
            Missing::WontLoad => "Plug-in didn't load",
            Missing::HostingOff => "Plug-ins are off",
        };
        line(head.to_string(), MISSING_COL, egui::FontId::proportional(12.5));
        let mut what = String::new();
        if !tag.format.is_empty() {
            what += &format!("{} plug-in", tag.format);
        }
        if !tag.vendor.is_empty() {
            what += &format!("{}by {}", if what.is_empty() { "" } else { " " }, tag.vendor);
        }
        if tag.name.is_empty() {
            what += &format!("{}id {}", if what.is_empty() { "" } else { ", " }, d.kind);
        }
        if !what.is_empty() {
            line(what, TEXT(), tiny());
        }
        let reason = match why {
            Missing::NotInstalled => "Not installed on this computer (or not found by the last plug-in scan). Install it, then Settings > Plug-Ins > Rescan and open the Set again.",
            Missing::WontLoad => "It is installed here but didn't load - the log says why. A newer version of it, or its other format, may load.",
            Missing::HostingOff => "This run of AbleCraft hosts no plug-ins.",
        };
        line(reason.to_string(), DIM(), tiny());
        line("Its sound and settings are kept in the Set: saving here loses nothing.".to_string(), DIM(), tiny());
        // the same plug-in in another format, offered in its place
        let alt = crate::plugins::same_elsewhere(&d.kind, &tag.name, &tag.vendor);
        if let Some(alt) = alt.filter(|_| why != Missing::HostingOff) {
            let br = Rect::from_min_size(pos2(body.left(), y.min(body.bottom() - 22.0)), vec2(body.width(), 22.0));
            let label = format!("Use {} ({}) instead", alt.name, alt.format);
            let b = ui.put(br, egui::Button::new(egui::RichText::new(label).size(11.0)));
            let b = b.on_hover_text("Puts the copy of this plug-in installed here in its place. Its saved sound can't move between formats: the plug-in starts from its own default sound, and automation of its controls is left behind.");
            if b.clicked()
                && let Some(mut nd) = self.song.device(&alt.id)
            {
                nd.on = d.on;
                if let Some(slot) = self.song.track_mut(tr).and_then(|t| t.devices.get_mut(di))
                    && slot.uid == d.uid
                {
                    *slot = nd;
                    self.changed();
                    self.notify(&format!("{} replaced by {} ({})", plugin_label(d), alt.name, alt.format));
                }
            }
        }
        None
    }
}
