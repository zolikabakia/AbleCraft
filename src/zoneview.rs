//! The Multi Sampler's zone editor, beside its knobs: a keyboard with every zone as a bar over
//! the keys it plays (its root key marked), click a bar to pick that zone, and the picked
//! zone's keys, velocities, root, tuning, level, pan and loop to edit under it. Samples
//! dropped on the device (or Add Sample...) become new zones.

use crate::app::App;
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// How wide the zone editor is.
pub const ZONE_VIEW_W: f32 = 600.0;

/// The slice choices: (button, beats per slice; 0 = at the hits).
pub const SLICE_BY: [(&str, f64); 4] = [("Slice at Hits", 0.0), ("1/16", 0.25), ("1/8", 0.5), ("1/4", 1.0)];

/// The keys slices go on: from C1 (36) up, one each.
pub const SLICE_KEY: u8 = 36;

/// Slice mode: zone `z` cut into slices - at its hits, or every `beats` (at the tempo the file
/// name gives, else `tempo`) - each a zone over the same sound, one key each from C1 up, at
/// its own pitch, played once; the zone's level, pan, tuning and velocities carry over. With them,
/// how many slices had no key left.
pub fn slice_zone(z: &Zone, beats: f64, tempo: f64) -> (Vec<Zone>, usize) {
    let Some(data) = z.sample.data.as_ref() else { return (vec![], 0) };
    let frames = data.frames();
    let s0 = z.start.min(frames);
    let e0 = if z.end == 0 || z.end > frames { frames } else { z.end };
    if e0 <= s0 + 64 {
        return (vec![], 0);
    }
    let mut cuts: Vec<usize> = if beats <= 0.0 {
        crate::editops::onset_frames(data.ch(), data.sr, s0, e0)
    } else {
        let bpm = z.name_bpm().unwrap_or(tempo).max(1.0);
        let step = ((beats * 60.0 / bpm * data.sr as f64) as usize).max(64);
        (s0..e0).step_by(step).collect()
    };
    cuts.retain(|c| *c >= s0 && *c < e0);
    if cuts.first() != Some(&s0) {
        cuts.insert(0, s0);
    }
    cuts.dedup();
    // (the last one that has a key ends at the next cut like the others: it played all the rest - #1630)
    let n = cuts.len().min((128 - SLICE_KEY) as usize);
    let left = cuts.len() - n;
    cuts.push(e0);
    let parts = (0..n)
        .map(|i| {
            let key = SLICE_KEY + i as u8;
            Zone { key_lo: key, key_hi: key, root: key, start: cuts[i], end: cuts[i + 1], looped: false, warp: false, beats: 0.0, loop_start: 0, ..z.clone() }
        })
        .collect();
    (parts, left)
}

/// Why `slice_zone` made one piece of `z` at the most.
fn unsliced(z: &Zone, beats: f64) -> String {
    let name = crate::missing::file_name(&z.sample.path);
    if z.sample.data.is_none() {
        return format!("Nothing was sliced: {name} isn't there, or couldn't be read");
    }
    match SLICE_BY.iter().find(|s| s.1 == beats && beats > 0.0) {
        Some((by, _)) => format!("Nothing was sliced: this part of {name} is no longer than one {by} slice"),
        None => "Nothing to slice there: no hits found (try 1/16 or 1/8)".into(),
    }
}

/// The key a sample's file name names ("Piano C4 soft.wav" -> 60), if any.
pub fn key_from_name(name: &str) -> Option<u8> {
    let stem = std::path::Path::new(name).file_stem()?.to_string_lossy().to_string();
    stem.split([' ', '_', '-', '.']).filter(|w| w.len() >= 2 && w.len() <= 4).find_map(|w| {
        let first = w.chars().next()?;
        if !"abcdefgABCDEFG".contains(first) || !w.chars().last()?.is_ascii_digit() {
            return None;
        }
        crate::sfz::note_value(w)
    })
}

/// A zone for a newly added sample: the key its name names (that key alone, itself the root),
/// else every key with middle C as the root.
pub fn new_zone(sample: AudioRef) -> Zone {
    match key_from_name(&sample.path) {
        Some(k) => Zone { key_lo: k, key_hi: k, ..Zone::whole(sample, k) },
        None => Zone::whole(sample, 60),
    }
}

impl App {
    pub(crate) fn zone_view(&mut self, ui: &mut egui::Ui, body: Rect, d: &Device, nd: &mut Device, changed: &mut bool) {
        let p = ui.painter().clone();
        let sel_id = Id::new(("zone_sel", d.uid));
        let mut sel: usize = ui.ctx().data(|m| m.get_temp(sel_id)).unwrap_or(0);
        if sel >= nd.zones.len() {
            sel = nd.zones.len().saturating_sub(1);
        }
        let area = body.shrink2(vec2(6.0, 4.0));
        // ---- the keyboard: 128 keys across
        let kb = Rect::from_min_size(area.min, vec2(area.width(), 14.0));
        let kw = kb.width() / 128.0;
        let kx = |k: f32| kb.left() + k * kw;
        for k in 0..128u8 {
            let black = matches!(k % 12, 1 | 3 | 6 | 8 | 10);
            let r = Rect::from_min_max(pos2(kx(k as f32), kb.top()), pos2(kx(k as f32 + 1.0), kb.bottom()));
            p.rect_filled(r, 0.0, if black { crate::theme::g(40) } else { crate::theme::g(150) });
        }
        for c in (0..128).step_by(12) {
            p.text(pos2(kx(c as f32) + 1.0, kb.bottom() + 1.0), Align2::LEFT_TOP, format!("C{}", c / 12 - 2), tiny(), DIM());
        }
        // ---- the zones, one row each
        let zr = Rect::from_min_max(pos2(area.left(), kb.bottom() + 14.0), pos2(area.right(), area.bottom() - 78.0));
        p.rect_filled(zr, crate::theme::rr(2.0), crate::theme::g(28));
        let n = nd.zones.len();
        if n == 0 {
            p.text(zr.center(), Align2::CENTER_CENTER, "Drop samples here, or Add Sample...", tiny(), DIM());
        } else {
            // (rows at least 6 px: more zones than fit scroll with the wheel, and the picked one
            // - < and > below - is kept in view; 1.5 px rows past the bottom were never drawn and
            // couldn't be picked - #790)
            let row = (zr.height() / n as f32).clamp(6.0, 14.0);
            let shown = ((zr.height() / row).floor() as usize).max(1);
            let first = list_first(ui, Id::new(("zone_scroll", d.uid)), zr, n, shown, Some(sel));
            let clip = p.with_clip_rect(zr);
            for (i, z) in nd.zones.iter().enumerate().skip(first).take(shown) {
                let y = zr.top() + (i - first) as f32 * row;
                let (lo, hi) = (z.key_lo.min(z.key_hi) as f32, z.key_hi.max(z.key_lo) as f32 + 1.0);
                let bar = Rect::from_min_max(pos2(kx(lo), y + row * 0.1), pos2(kx(hi), y + row * 0.9));
                // softer zones (lower top velocity) drawn dimmer
                let t = z.vel_hi.max(z.vel_lo) as f32 / 127.0;
                let col = if i == sel { ACCENT() } else { shade(ACCENT(), 0.35 + 0.4 * t) };
                clip.rect_filled(bar, crate::theme::rr(1.0), col);
                let rx = kx(z.root as f32 + 0.5);
                clip.line_segment([pos2(rx, bar.top()), pos2(rx, bar.bottom())], Stroke::new(1.5, Color32::WHITE));
            }
            let resp = crate::craftpress::press_sense(ui, Id::new(("zone_rows", d.uid)), zr, "Zone", Sense::click());
            if let (true, Some(pp)) = (resp.clicked(), resp.interact_pointer_pos()) {
                let i = first + ((pp.y - zr.top()) / row) as usize;
                if i < n {
                    sel = i;
                }
            }
            if let Some(pp) = resp.hover_pos() {
                let i = first + ((pp.y - zr.top()) / row) as usize;
                if let Some(z) = nd.zones.get(i) {
                    let file = std::path::Path::new(&z.sample.path).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                    self.info = Some((format!("Zone {}: {file}", i + 1), format!("Keys {} to {}, root {}, velocities {} to {}. Click to edit it below; the white tick is its root key.", note_name(z.key_lo), note_name(z.key_hi), note_name(z.root), z.vel_lo, z.vel_hi)));
                }
            }
        }
        ui.ctx().data_mut(|m| m.insert_temp(sel_id, sel));
        // ---- the picked zone's settings
        let er = Rect::from_min_max(pos2(area.left(), zr.bottom() + 4.0), area.max);
        // (rows top to bottom, each a line of controls; kept inside the panel)
        let mut eui = ui.new_child(egui::UiBuilder::new().max_rect(er).layout(egui::Layout::top_down(egui::Align::Min)));
        eui.set_clip_rect(er.intersect(ui.clip_rect()));
        eui.spacing_mut().item_spacing = vec2(6.0, 2.0);
        if let Some(z) = nd.zones.get_mut(sel) {
            eui.horizontal(|ui| {
                let mut key = |ui: &mut egui::Ui, label: &str, v: &mut u8| {
                    ui.label(egui::RichText::new(label).size(10.0).color(DIM()));
                    let r = ui.add(egui::DragValue::new(v).range(0..=127).clamp_existing_to_range(false).speed(0.2).custom_formatter(|x, _| note_name(x as u8)));
                    *changed |= r.changed();
                };
                key(ui, "Keys", &mut z.key_lo);
                key(ui, "to", &mut z.key_hi);
                key(ui, "Root", &mut z.root);
                let mut num = |ui: &mut egui::Ui, label: &str, v: &mut u8| {
                    ui.label(egui::RichText::new(label).size(10.0).color(DIM()));
                    *changed |= ui.add(egui::DragValue::new(v).range(1..=127).clamp_existing_to_range(false).speed(0.3)).changed();
                };
                num(ui, "Vel", &mut z.vel_lo);
                num(ui, "to", &mut z.vel_hi);
                // (a dragged value stays in the range; one an import set outside it - a SoundFont
                // zone's tune past a semitone, a zone at -100 dB - is shown as it is, not clamped)
                let mut f = |ui: &mut egui::Ui, label: &str, v: &mut f32, lo: f32, hi: f32, unit: &str| {
                    ui.label(egui::RichText::new(label).size(10.0).color(DIM()));
                    *changed |= ui.add(egui::DragValue::new(v).range(lo..=hi).clamp_existing_to_range(false).speed(0.5).suffix(unit)).changed();
                };
                f(ui, "Tune", &mut z.tune, -100.0, 100.0, " ct");
                f(ui, "Gain", &mut z.gain_db, -36.0, 12.0, " dB");
                let mut pan = z.pan * 50.0;
                ui.label(egui::RichText::new("Pan").size(10.0).color(DIM()));
                if ui.add(egui::DragValue::new(&mut pan).range(-50.0..=50.0).clamp_existing_to_range(false).speed(0.5)).changed() {
                    z.pan = pan / 50.0;
                    *changed = true;
                }
                *changed |= ui.checkbox(&mut z.looped, egui::RichText::new("Loop").size(10.0)).changed();
            });
        }
        let tempo = self.song.tempo;
        let mut slice: Option<f64> = None;
        if let Some(z) = nd.zones.get_mut(sel) {
            let (sr, dur) = z.sample.data.as_ref().map_or((48_000.0, 0.0), |d| (d.sr.max(1.0) as f64, d.seconds()));
            eui.horizontal(|ui| {
                // the part it plays, in seconds (a sample not found has no length to pick a part of:
                // the part is shown, and kept for when it is - as a value drawn clamped to nothing it
                // was wiped - #1283)
                let here = z.sample.data.is_some();
                ui.label(egui::RichText::new("Start").size(10.0).color(DIM()));
                let mut st = z.start as f64 / sr;
                // (Start stays before End and End after Start: crossed, the zone played one
                // frame - #527)
                let end_s = if z.end == 0 { dur } else { z.end as f64 / sr };
                let st_max = (end_s - 1.0 / sr).max(0.0);
                if ui.add_enabled(here, egui::DragValue::new(&mut st).range(0.0..=st_max).clamp_existing_to_range(false).speed(0.002).max_decimals(3).suffix(" s")).changed() {
                    z.start = (st * sr) as usize;
                    *changed = true;
                }
                ui.label(egui::RichText::new("End").size(10.0).color(DIM()));
                let mut en = if z.end == 0 { dur } else { z.end as f64 / sr };
                let en_min = ((z.start + 1) as f64 / sr).min(dur);
                if ui.add_enabled(here, egui::DragValue::new(&mut en).range(en_min..=dur).clamp_existing_to_range(false).speed(0.002).max_decimals(3).suffix(" s")).changed() {
                    // (0 means "to the sample's end": an End dragged to 0 s is kept a frame past
                    // the Start instead of playing the whole sample - #526)
                    z.end = if en >= dur - 1e-6 { 0 } else { ((en * sr) as usize).max(z.start + 1) };
                    *changed = true;
                }
                // Warp: the part keeps its length in beats at the Set's tempo, notes move the pitch
                let was = z.warp;
                if ui.checkbox(&mut z.warp, egui::RichText::new("Warp").size(10.0)).on_hover_text("Plays the part at the Set's tempo whatever note plays it: the note changes only the pitch.").changed() {
                    if z.warp && !was {
                        z.beats = z.warp_beats(tempo);
                        z.looped = true;
                    }
                    *changed = true;
                }
                if z.warp {
                    ui.label(egui::RichText::new("Beats").size(10.0).color(DIM()));
                    *changed |= ui.add(egui::DragValue::new(&mut z.beats).range(0.25..=256.0).clamp_existing_to_range(false).speed(0.05).max_decimals(2)).changed();
                }
                ui.separator();
                for (label, beats) in SLICE_BY {
                    if ui.button(egui::RichText::new(label).size(10.0)).on_hover_text("Slice mode: cuts this zone into slices, each on its own key from C1 up").clicked() {
                        slice = Some(beats);
                    }
                }
            });
        }
        // (the zone as it is in the zones being edited: one an earlier edit in this pass took away
        // is left alone - #860)
        if let Some(beats) = slice
            && let Some(z) = nd.zones.get(sel) {
            let (parts, left) = slice_zone(z, beats, tempo);
            if parts.len() > 1 {
                let n = parts.len();
                nd.zones.splice(sel..=sel, parts);
                let rest = match left {
                    0 => String::new(),
                    1 => "; the last slice had no key left and is not there (try longer slices)".into(),
                    _ => format!("; the last {left} slices had no key left and are not there (try longer slices)"),
                };
                self.status = format!("Sliced into {n} zones, on {} to {}{rest}", note_name(SLICE_KEY), note_name(SLICE_KEY + n as u8 - 1));
                *changed = true;
            } else {
                self.status = unsliced(z, beats);
            }
        }
        // (the count as it is now, after a slice or a removal this frame - #533)
        let zone_name = nd.zones.get(sel).map(|z| format!("Zone {} of {}: {}", sel + 1, nd.zones.len(), std::path::Path::new(&z.sample.path).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()));
        eui.horizontal(|ui| {
            if ui.button("Add Sample...").clicked() {
                // (the new zones go to this Multi Sampler when the files are chosen)
                let uid = d.uid;
                let dialog = craft_dialogs::FileDialog::open_many().filter("Audio files", crate::model::AUDIO_EXTS);
                self.ask_files(dialog, move |app, _, files| {
                    let mut zones = vec![];
                    for f in files {
                        match load_audio(&f.to_string_lossy()) {
                            Ok(data) => zones.push(new_zone(AudioRef { path: f.to_string_lossy().into(), data: Some(data) })),
                            Err(e) => app.status = e,
                        }
                    }
                    if !zones.is_empty() {
                        app.edit_device(uid, |dev| dev.zones.extend(zones));
                    }
                });
            }
            if !nd.zones.is_empty() && ui.button("Delete Zone").clicked() {
                nd.zones.remove(sel.min(nd.zones.len() - 1));
                // (the zone after it - or the last - is picked now, not one past the end)
                let keep = sel.min(nd.zones.len().saturating_sub(1));
                ui.ctx().data_mut(|m| m.insert_temp(sel_id, keep));
                *changed = true;
            }
            // the zone before or after the picked one (the list scrolls to it)
            if nd.zones.len() > 1 {
                let now: usize = ui.ctx().data(|m| m.get_temp(sel_id)).unwrap_or(0);
                if ui.add_enabled(now > 0, egui::Button::new("<")).on_hover_text("Previous zone").clicked() {
                    ui.ctx().data_mut(|m| m.insert_temp(sel_id, now - 1));
                }
                if ui.add_enabled(now + 1 < nd.zones.len(), egui::Button::new(">")).on_hover_text("Next zone").clicked() {
                    ui.ctx().data_mut(|m| m.insert_temp(sel_id, now + 1));
                }
            }
            if let Some(name) = &zone_name {
                ui.label(egui::RichText::new(name).size(11.0).color(TEXT()));
            }
        });
        p.rect_stroke(body, crate::theme::rr(2.0), Stroke::new(1.0, crate::theme::g(52)), StrokeKind::Inside);
    }
}

/// How wide the Cycle Blend's source view is.
pub const BLEND_VIEW_W: f32 = 440.0;

impl App {
    /// The Cycle Blend's sources A and B: each its waveform with the pitch curve (cyan, around
    /// its middle pitch), the amp curve (orange) and the attack (shaded) drawn over it; drop a
    /// sample on the device or Load...; Swap trades them.
    pub(crate) fn blend_view(&mut self, ui: &mut egui::Ui, body: Rect, d: &Device, nd: &mut Device, changed: &mut bool) {
        let p = ui.painter().clone();
        let area = body.shrink2(vec2(6.0, 4.0));
        let row_h = (area.height() - 26.0) / 2.0;
        for k in 0..2usize {
            let r = Rect::from_min_size(pos2(area.left(), area.top() + k as f32 * (row_h + 2.0)), vec2(area.width() - 70.0, row_h));
            p.rect_filled(r, crate::theme::rr(2.0), crate::theme::g(28));
            p.text(r.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, if k == 0 { "A" } else { "B" }, tiny(), ACCENT());
            let zone = nd.zones.get(k).cloned();
            match zone.as_ref().and_then(|z| z.sample.data.clone()) {
                Some(data) => {
                    // the analysis, the one the engine plays: kept with the sample, gone with it
                    // (it was kept by the sample's address, never let go, and a new sample at
                    // an old address showed the old one's - #175)
                    // (made on a thread of its own: the window says so meanwhile, instead of
                    // freezing while a new sample is analysed - #175)
                    let src = data.sample.clone() as std::sync::Arc<dyn soundcraft_dsp::SampleSource>;
                    let ready = crate::cycleblend::analysis_ready(&src);
                    if ready.is_none() {
                        crate::cycleblend::request_analysis(&src);
                        p.text(r.center(), Align2::CENTER_CENTER, "Analysing the sample...", tiny(), DIM());
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                    }
                    if let Some(an) = ready {
                    let secs = data.seconds().max(0.001) as f32;
                    let t2x = |t: f32| r.left() + (t / secs).clamp(0.0, 1.0) * r.width();
                    // the attack, shaded
                    let atk = an.attack.len() as f32 / an.sr.max(1.0);
                    p.rect_filled(Rect::from_min_max(r.min, pos2(t2x(atk), r.bottom())), 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 18));
                    let mid = r.center().y;
                    let nps = data.peaks.len().max(1);
                    for x in 0..r.width() as usize {
                        // (audio with no frames has no peaks: drawn flat, not a crash - #529)
                        let (lo, hi) = data.peaks.get((x * nps / r.width().max(1.0) as usize).min(nps - 1)).copied().unwrap_or((0.0, 0.0));
                        let xx = r.left() + x as f32;
                        p.line_segment([pos2(xx, mid - hi * r.height() * 0.4), pos2(xx, mid - lo * r.height() * 0.4)], Stroke::new(1.0, crate::theme::g(80)));
                    }
                    // the amp curve (orange), the pitch curve (cyan: an octave across the height)
                    let step = (an.cycles() / 300).max(1);
                    let amp_pts: Vec<egui::Pos2> = (0..an.cycles()).step_by(step).map(|c| pos2(t2x(an.times[c]), r.bottom() - 2.0 - an.amp[c] * (r.height() - 4.0))).collect();
                    p.add(egui::Shape::line(amp_pts, Stroke::new(1.2, Color32::from_rgb(255, 165, 60))));
                    let pitch_pts: Vec<egui::Pos2> = (0..an.cycles())
                        .step_by(step)
                        .map(|c| pos2(t2x(an.times[c]), mid - ((an.pitch[c] / an.median.max(1.0)).log2() * r.height()).clamp(-r.height() * 0.5, r.height() * 0.5)))
                        .collect();
                    p.add(egui::Shape::line(pitch_pts, Stroke::new(1.2, Color32::from_rgb(90, 210, 230))));
                    let name = std::path::Path::new(&zone.as_ref().map(|z| z.sample.path.clone()).unwrap_or_default()).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                    p.with_clip_rect(r).text(r.left_top() + vec2(16.0, 3.0), Align2::LEFT_TOP, format!("{name}  -  {} cycles, {:.0} Hz", an.cycles(), an.median), tiny(), TEXT());
                    let resp = ui.interact(r, egui::Id::new(("blend_src", d.uid, k)), Sense::hover());
                    self.hint(&resp, if k == 0 { "Source A" } else { "Source B" }, "The sound cut into its cycles: the cyan line is its pitch curve (around its middle pitch), the orange its amp curve, the shaded start its attack. The knobs choose which source gives the cycles, the pitch, the loudness and the attack.");
                    }
                }
                // (a source whose file wasn't found names it, as a kit's pad does - #1632)
                None if zone.as_ref().is_some_and(|z| !z.sample.path.is_empty()) => crate::missing::draw_missing_audio(&p, r, &zone.as_ref().map(|z| z.sample.path.clone()).unwrap_or_default()),
                None => {
                    p.text(r.center(), Align2::CENTER_CENTER, format!("Drop a sample for source {}", if k == 0 { "A" } else { "B" }), tiny(), DIM());
                }
            }
            let br = Rect::from_min_size(pos2(r.right() + 6.0, r.top()), vec2(62.0, 20.0));
            if ui.put(br, egui::Button::new(egui::RichText::new("Load...").size(10.0))).clicked() {
                // (source A or B of this Cycle Blend is set when the file is chosen)
                let uid = d.uid;
                let dialog = craft_dialogs::FileDialog::open().filter("Audio files", crate::model::AUDIO_EXTS);
                self.ask_file(dialog, move |app, _, f| match load_audio(&f.to_string_lossy()) {
                    Ok(data) => {
                        let z = Zone::whole(AudioRef { path: f.to_string_lossy().into(), data: Some(data) }, 60);
                        app.edit_device(uid, |dev| {
                            if dev.zones.len() <= k {
                                // (B before A: A stays empty - not filled with B's sample)
                                while dev.zones.len() < k {
                                    dev.zones.push(Zone::whole(AudioRef::default(), 60));
                                }
                                dev.zones.push(z);
                            } else {
                                dev.zones[k] = z;
                            }
                        });
                    }
                    Err(e) => app.status = e,
                });
            }
        }
        let sr_ = Rect::from_min_size(pos2(area.left(), area.bottom() - 20.0), vec2(90.0, 20.0));
        if nd.zones.len() == 2 && ui.put(sr_, egui::Button::new(egui::RichText::new("Swap A and B").size(10.0))).clicked() {
            nd.zones.swap(0, 1);
            *changed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slicing_cuts_a_zone_into_keys() {
        // two seconds at 120 BPM in the name: four beats; four clicks, one per beat
        let sr = 48_000usize;
        let mut ch = vec![0.0f32; 2 * sr];
        for b in 0..4 {
            for i in 0..2000 {
                ch[b * sr / 2 + i] = ((i * 7919) % 200) as f32 / 100.0 - 1.0;
            }
        }
        let data = std::sync::Arc::new(AudioData::new(sr as f32, vec![ch]));
        let z = Zone { gain_db: -3.0, ..Zone::whole(AudioRef { path: "Beat 120bpm.wav".into(), data: Some(data) }, 60) };
        // every 1/4: four slices, half a second each, on C1 up, at their own pitch, once
        let (q, left) = slice_zone(&z, 1.0, 100.0);
        assert_eq!(left, 0);
        assert_eq!(q.len(), 4);
        assert_eq!((q[0].key_lo, q[0].root, q[3].key_hi), (36, 36, 39));
        assert_eq!((q[1].start, q[1].end, q[3].end), (sr / 2, sr, 2 * sr));
        assert!(q.iter().all(|s| !s.looped && s.gain_db == -3.0));
        // at the hits: the four clicks
        let (h, _) = slice_zone(&z, 0.0, 120.0);
        assert_eq!(h.len(), 4, "{:?}", h.iter().map(|s| s.start).collect::<Vec<_>>());
        assert!(h.iter().enumerate().all(|(i, s)| s.start.abs_diff(i * sr / 2) < 600));
        // warping: four beats from the name
        assert_eq!(z.warp_beats(90.0), 4.0);
    }

    #[test]
    fn a_sample_named_after_its_note_covers_that_key() {
        assert_eq!(key_from_name("Piano C4 soft.wav"), Some(60));
        assert_eq!(key_from_name("/x/Strings_F#3_loud.flac"), Some(54));
        assert_eq!(key_from_name("kick.wav"), None);
        let z = new_zone(AudioRef { path: "Grand A2.wav".into(), data: None });
        assert_eq!((z.key_lo, z.key_hi, z.root), (45, 45, 45));
        let w = new_zone(AudioRef { path: "pad.wav".into(), data: None });
        assert_eq!((w.key_lo, w.key_hi, w.root), (0, 127, 60));
    }
}

/// The Start and End fields of a Multi Sampler zone, dragged as a person would (#526, #527).
#[cfg(test)]
mod zone_field_tests {
    use super::*;

    /// Draws the zone editor for `nd`, feeding `events`; returns the Start and End fields' rects.
    fn frame(app: &mut App, ctx: &egui::Context, k: usize, d: &Device, nd: &mut Device, events: Vec<egui::Event>) -> (Rect, Rect) {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 300.0));
        let input = egui::RawInput { events, time: Some(k as f64 * 0.05), screen_rect: Some(screen), focused: true, ..Default::default() };
        let mut changed = false;
        let mut out = ctx.run_ui(input, |ui| app.zone_view(ui, screen, d, nd, &mut changed));
        out.textures_delta.clear();
        // the second line of the zone's settings starts with Start and End
        let mut rows: Vec<Rect> = ctx.interactive_rects_last_pass().into_iter().filter(|r| r.top() > 300.0 - 4.0 - 78.0).collect();
        rows.sort_by(|a, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
        let first = rows[0].center().y;
        let mut second: Vec<Rect> = rows.into_iter().filter(|r| r.center().y > first + 6.0).collect();
        let y = second[0].center().y;
        second.retain(|r| (r.center().y - y).abs() < 4.0);
        (second[0], second[1])
    }

    fn drag(app: &mut App, ctx: &egui::Context, k: &mut usize, d: &Device, nd: &mut Device, field: usize, dx: f32) {
        let (s, e) = frame(app, ctx, *k, d, nd, vec![]);
        let at = if field == 0 { s.center() } else { e.center() };
        let button = crate::testui::button;
        let steps: Vec<Vec<egui::Event>> = vec![
            vec![egui::Event::PointerMoved(at)],
            vec![button(at, true)],
            vec![egui::Event::PointerMoved(at + vec2(dx * 0.25, 0.0))],
            vec![egui::Event::PointerMoved(at + vec2(dx * 0.5, 0.0))],
            vec![egui::Event::PointerMoved(at + vec2(dx, 0.0))],
            vec![button(at + vec2(dx, 0.0), false)],
        ];
        for ev in steps {
            *k += 1;
            frame(app, ctx, *k, d, nd, ev);
        }
    }

    fn sampler(app: &mut App, secs: usize) -> Device {
        let mut d = app.song.device("sampler").expect("a sampler");
        let sr = 48_000usize;
        let data = std::sync::Arc::new(AudioData::new(sr as f32, vec![vec![0.1f32; secs * sr]]));
        d.zones = vec![Zone::whole(AudioRef { path: "pad.wav".into(), data: Some(data) }, 60)];
        d
    }

    #[test]
    fn an_end_dragged_to_zero_keeps_a_short_part() {
        let mut app = App::for_tests();
        let ctx = egui::Context::default();
        let d = sampler(&mut app, 2);
        let mut nd = d.clone();
        let mut k = 0;
        drag(&mut app, &ctx, &mut k, &d, &mut nd, 1, -1500.0);
        let z = &nd.zones[0];
        assert!(z.end != 0 && z.end <= z.start + 48, "End at 0 s keeps a frame past Start, not the whole sample: start {} end {}", z.start, z.end);
    }

    #[test]
    fn start_and_end_never_cross() {
        let mut app = App::for_tests();
        let ctx = egui::Context::default();
        let d = sampler(&mut app, 2);
        let mut nd = d.clone();
        nd.zones[0].end = 24_000;
        let mut k = 0;
        drag(&mut app, &ctx, &mut k, &d, &mut nd, 0, 1500.0);
        let z = &nd.zones[0];
        assert!(z.start < z.end, "Start dragged far right stays before End: start {} end {}", z.start, z.end);
        nd.zones[0].start = 12_000;
        drag(&mut app, &ctx, &mut k, &d, &mut nd, 1, -1500.0);
        let z = &nd.zones[0];
        assert!(z.end > z.start, "End dragged far left stays after Start: start {} end {}", z.start, z.end);
    }
}

/// Slicing a zone: the zone line under the editor counts the slices on the frame they are made,
/// not the zones from before (#533).
#[cfg(test)]
mod slice_count_tests {
    use super::*;

    #[test]
    fn the_zone_line_counts_the_slices_at_once() {
        let mut app = App::for_tests();
        app.song.tempo = 120.0;
        let mut d = app.song.device("multi_sampler").expect("a multi sampler");
        let data = std::sync::Arc::new(AudioData::new(48_000.0, vec![vec![0.1f32; 96_000]]));
        d.zones = vec![Zone::whole(AudioRef { path: "loop.wav".into(), data: Some(data) }, 60)];
        let mut nd = d.clone();
        let mut h = crate::testui::Harness::new(900.0, 300.0);
        let body = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.zone_view(ui, body, &d, &mut nd, &mut changed);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.click_label("1/4", &mut view), "the slice buttons: {:?}", h.labels());
        let line = h.labels().iter().chain(h.painted.iter().map(|s| s.as_str()).collect::<Vec<_>>().iter()).find(|l| l.starts_with("Zone ")).map(|l| l.to_string());
        drop(view);
        assert_eq!(nd.zones.len(), 4, "sliced in four");
        assert!(line.as_deref().is_some_and(|l| l.starts_with("Zone 1 of 4")), "the line counts them: {line:?}");
    }
}

/// A zone's settings are only shown, not edited, until the person changes one: one whose sample
/// isn't found keeps its Start and End, and values an import left outside a control's range stay
/// (#1283).
#[cfg(test)]
mod shown_zone_tests {
    use super::*;
    use crate::app::DetailMode;

    #[test]
    fn showing_a_zone_changes_nothing() {
        for (found, end) in [(false, 57_600), (false, 0), (true, 57_600)] {
            let mut app = App::for_tests();
            let mut d = app.song.device("multi_sampler").unwrap();
            let data = std::sync::Arc::new(AudioData::new(48_000.0, vec![vec![0.1f32; 96_000]]));
            let mut z = Zone::whole(AudioRef { path: "gone.wav".into(), data: found.then_some(data) }, 60);
            (z.start, z.end, z.loop_start) = (24_000, end, 100);
            (z.vel_lo, z.warp, z.beats) = (0, true, 0.1);
            d.zones = vec![z];
            app.song.tracks[0].devices = vec![d];
            app.changed();
            app.finish_edit();
            let before = serde_json::to_string(&app.song.tracks[0].devices[0]).unwrap();
            assert!(before.contains("24000"), "{before}");
            app.sel.set_track(TrackRef::Track(0));
            app.sel.set_device(Some(0));
            (app.detail, app.show_detail) = (DetailMode::Devices, true);
            let steps = app.undo_steps();
            let mut h = crate::testui::Harness::new(1400.0, 500.0);
            for _ in 0..4 {
                h.frame(vec![], &mut |ui| app.detail_view(ui));
                app.finish_edit();
            }
            assert!(h.painted.iter().any(|l| l == "0.500"), "the Start is shown: {:?}", h.painted);
            assert!(end == 0 || h.painted.iter().any(|l| l.starts_with("1.2")), "the End is shown: {:?}", h.painted);
            let now = &app.song.tracks[0].devices[0];
            assert_eq!(serde_json::to_string(now).unwrap(), before, "sample found: {found}, end {end}");
            assert_eq!(app.undo_steps(), steps, "no undo step");
        }
    }
}

/// Cycle Blend's source B loaded before A (Load... answered with a file): A stays empty, not
/// filled with B's sample (#176).
#[cfg(test)]
mod blend_load_tests {
    use super::*;

    #[test]
    fn loading_b_first_leaves_a_empty() {
        let dir = crate::test_dir::TestDir::new("blend-b");
        let wav = dir.join("b.wav");
        let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&wav, spec).unwrap();
        for i in 0..24_000 {
            w.write_sample(((i as f32 * 0.05).sin() * 8000.0) as i16).unwrap();
        }
        w.finalize().unwrap();
        let mut app = App::for_tests();
        let mut dev = app.song.device("cycle_blend").unwrap();
        dev.zones.clear();
        let uid = dev.uid;
        app.song.tracks[0].devices.push(dev);
        app.finish_edit();
        let d = app.song.tracks[0].devices.iter().find(|x| x.uid == uid).unwrap().clone();
        let mut nd = d.clone();
        let mut h = crate::testui::Harness::new(900.0, 400.0);
        let body = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.blend_view(ui, body, &d, &mut nd, &mut changed);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let loads = h.find_all("Load...");
        assert_eq!(loads.len(), 2, "Load buttons for A and B: {:?}", h.labels());
        h.click(loads[1].center(), false, &mut view);
        drop(view);
        let answer = wav.clone();
        app.dialogs.set_override(Some(Box::new(move |_| craft_dialogs::Answer::Paths(vec![answer.clone()]))));
        let frame = eframe::Frame::_new_kittest();
        for _ in 0..3 {
            app.file_dialogs_frame(&h.ctx, &frame);
        }
        let z = &app.song.tracks[0].devices.iter().find(|x| x.uid == uid).unwrap().zones;
        assert_eq!(z.len(), 2, "A and B");
        assert!(z[0].sample.data.is_none() && z[0].sample.path.is_empty(), "A stays empty: {}", z[0].sample.path);
        assert!(z[1].sample.data.is_some(), "B has the sample");
    }
}
