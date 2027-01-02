//! Detail view: the selected track's device chain, or the selected clip's note/audio editor.

use crate::app::{App, BrowserItem, ClipSel, DetailMode, DropTarget};
use crate::arrange::Drag;
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use soundcraft_dsp::Unit;

const KEYS_W: f32 = 70.0;
/// A drum track's pad rows (as seen on the person's running copy): at most this high - they
/// don't stretch to fill a tall editor - and shrinking the editor squeezes them down to
/// DRUM_ROW_MIN, below which they scroll.
const DRUM_ROW_H: f32 = 24.0;
const DRUM_ROW_MIN: f32 = 11.0;

/// A device control column's narrowest and widest width (points): wider when a name, value or
/// choice needs it, so neighbours never overlap.
const CTRL_COL_W: f32 = 60.0;
const CTRL_COL_MAX: f32 = 120.0;

/// `y` moved to the nearest whole screen pixel (`ppp` screen pixels per point).
pub(crate) fn snap_px(y: f32, ppp: f32) -> f32 {
    (y * ppp).round() / ppp
}

/// The height of a drum track's pad rows in an editor `avail` high, before any zoom.
pub(crate) fn drum_row_h(avail: f32, rows: usize) -> f32 {
    (avail / rows.max(1) as f32).clamp(DRUM_ROW_MIN, DRUM_ROW_H)
}

/// The drum synth's sounds by note (its General-MIDI-style map).
const DRUM_SYNTH_NOTES: &[(u8, &str)] = &[
    (35, "Kick 2"), (36, "Kick"), (37, "Clap 2"), (38, "Snare"), (39, "Clap"), (40, "Snare 2"), (41, "Floor Tom"), (42, "Closed Hat"), (43, "Floor Tom 2"), (44, "Pedal Hat"),
    (45, "Low Tom"), (46, "Open Hat"), (47, "Mid Tom"), (48, "Mid Tom 2"), (49, "Crash"), (50, "High Tom"), (51, "Ride"), (57, "Crash 2"), (59, "Ride 2"),
];
/// height of the piano roll's header: the bar ruler plus the strip that holds
/// the listen button above the keys
const PR_HEAD: f32 = 34.0;
const VEL_H: f32 = 38.0;

/// Vertical zoom math for the note editor: returns the new row height and top
/// row so the pitch lane under `anchor_y` stays at the same screen position.
/// Rows stay between 5 and 240 px, the range measured from the person's
/// minimum/maximum zoom screenshots of the original.
pub(crate) fn v_zoom_at(row_h: f32, top: f32, grid_top: f32, anchor_y: f32, f: f32, max_top: f32) -> (f32, f32) {
    let old_h = row_h.clamp(5.0, 240.0);
    let new_h = (row_h * f).clamp(5.0, 240.0);
    let at = top - (anchor_y - grid_top) / old_h;
    let new_top = (at + (anchor_y - grid_top) / new_h).clamp(0.0, max_top);
    (new_h, new_top)
}

/// Horizontal zoom math for the note editor: returns the new zoom and scroll so
/// the beat under `anchor_x` stays at the same screen position. Only the time
/// axis moves; the row height is untouched.
pub(crate) fn h_zoom_at(zoom: f32, scroll: f32, grid_left: f32, grid_w: f64, len: f64, anchor_x: f32, f: f32) -> (f32, f32) {
    let old_z = zoom;
    let new_z = (zoom * f).clamp(0.05, 64.0);
    let ppb = grid_w / ((len.max(1.0) / old_z as f64).max(0.25));
    let beat = scroll as f64 + (anchor_x - grid_left) as f64 / ppb;
    let new_ppb = ppb * (new_z / old_z) as f64;
    let new_scroll = ((beat - (anchor_x - grid_left) as f64 / new_ppb) as f32).max(0.0);
    (new_z, new_scroll)
}

/// The note editor's beat lines across a view `width` pixels wide from beat `scroll` at `ppb`
/// pixels a beat: the grid's step when its lines are 8 pixels apart or more, else beats, else
/// bars - and zoomed further out, bars doubled until lines are 4 pixels apart. Counted, not
/// summed: zoomed far out on a long clip they were drawn one per bar, fractions of a pixel apart
/// (hundreds of thousands a frame), and far into a huge clip a bar added to the position stopped
/// changing it, so the loop never ended (#67). Bar numbers every `label_every` bars, about 30
/// pixels apart at least.
pub(crate) struct BeatLines {
    pub first: f64,
    pub step: f64,
    pub count: usize,
    pub label_every: i64,
}

pub(crate) fn beat_lines(scroll: f64, ppb: f64, width: f64, grid: f64, bar: f64) -> BeatLines {
    let none = BeatLines { first: 0.0, step: 1.0, count: 0, label_every: 1 };
    if !(ppb.is_finite() && ppb > 0.0 && width.is_finite() && width > 0.0 && bar.is_finite() && bar > 0.0) {
        return none;
    }
    let mut step = if ppb * grid >= 8.0 { grid } else if ppb >= 8.0 { 1.0 } else { bar };
    while ppb * step < 4.0 && step.is_finite() {
        step *= 2.0;
    }
    // (lines more than a thousand million million bars apart: nothing to draw)
    if !step.is_finite() || step > bar * 1e15 {
        return none;
    }
    let first = (scroll / step).floor() * step;
    // (the first line can sit left of the view: one more line covers the right edge)
    let count = ((width / (ppb * step)).ceil() as usize + 2).min(4096);
    // (a power of two at least the lines' own bars, so every number falls on a line drawn)
    let need = ((30.0 / (ppb * bar)).ceil().clamp(1.0, 1e15) as u64).next_power_of_two();
    let line_bars = ((step / bar).round().max(1.0) as u64).next_power_of_two();
    let label_every = need.max(line_bars).min(1 << 50) as i64;
    BeatLines { first, step, count, label_every }
}

/// The controls of a device that a modulator or a clip envelope can be aimed at, with the
/// one-byte number each is kept by: the first 256 only - past them the number wrapped round onto
/// another control, so an LFO mapped to control 300 moved control 44 (#364).
pub(crate) fn mappable_controls(params: &[soundcraft_dsp::ParamInfo]) -> impl Iterator<Item = (u8, &soundcraft_dsp::ParamInfo)> {
    params.iter().enumerate().take(256).map(|(k, p)| (k as u8, p))
}

/// Where E+click splits a note from `start`, `len` beats long, clicked at beat `click` with grid
/// lines every `g` beats: the grid line inside the note nearest the click, or the click itself
/// when none falls inside. Only the lines near the click are looked at: a very long note has
/// billions, and looking at every one froze the editor (#67).
pub(crate) fn split_point(start: f64, len: f64, g: f64, click: f64) -> f64 {
    let near = (click / g).round() as i64;
    let first = (((start + 1e-6) / g).ceil() as i64).max(near - 2);
    let last = (((start + len - 1e-6) / g).floor() as i64).min(near + 2);
    (first..=last)
        .map(|k| k as f64 * g)
        .filter(|b| *b > start + 1e-6 && *b < start + len - 1e-6)
        .min_by(|a, b| (a - click).abs().total_cmp(&(b - click).abs()))
        .unwrap_or(click)
}

/// Splits one zoom-gesture wheel step into its two zoom steps: the vertical
/// component feeds the row height, the horizontal component (or the whole step
/// when Shift is held) feeds the time width. One scroll direction, one axis.
pub(crate) fn split_wheel_zoom(delta: egui::Vec2, shift: bool) -> (f32, f32) {
    if shift || (delta.y == 0.0 && delta.x != 0.0) {
        (0.0, delta.y + delta.x)
    } else {
        (delta.y, delta.x)
    }
}

/// The piano roll's rows when folded to the clip's notes: its pitches, lowest first, each once.
fn clip_pitches(clip: &Clip) -> Vec<u8> {
    let mut ps: Vec<u8> = clip.notes.iter().map(|n| n.pitch).collect();
    ps.sort_unstable();
    ps.dedup();
    ps
}

/// The piano roll's rows when folded to the scale: the pitches in it (`has`) from 13 below the
/// clip's lowest note to 13 above its highest (41..89 for an empty clip).
fn scale_fold_pitches(clip: &Clip, has: impl Fn(u8) -> bool) -> Vec<u8> {
    let (lo, hi) = match (clip.notes.iter().map(|n| n.pitch).min(), clip.notes.iter().map(|n| n.pitch).max()) {
        (Some(a), Some(b)) => (a.saturating_sub(13), (b + 13).min(127)),
        _ => (41u8, 89u8),
    };
    (lo..=hi).filter(|&p| has(p)).collect()
}

impl App {
    pub fn detail_view(&mut self, ui: &mut egui::Ui) {
        self.detail_view_mode(ui, self.detail);
    }

    /// One of the two bottom panels: the Clip View or the Device View.
    pub fn detail_view_mode(&mut self, ui: &mut egui::Ui, mode: DetailMode) {
        let full = ui.max_rect();
        if mode == DetailMode::Devices {
            self.drop_zones.push((full, DropTarget::Chain));
        }
        ui.painter().rect_filled(full, crate::theme::rr(4.0), WIN());
        let body = full;
        match mode {
            DetailMode::Devices => {
                let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(4.0)).layout(egui::Layout::left_to_right(egui::Align::Min)));
                self.device_chain(&mut bui);
            }
            DetailMode::Clip => {
                let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(4.0)).layout(egui::Layout::left_to_right(egui::Align::Min)));
                self.clip_view(&mut bui);
            }
        }
        // (no outline around the panel: the gap is its edge)
        crate::widgets::mask_corners(ui.painter(), full, crate::theme::rr(4.0) + 0.5, crate::widgets::PANEL());
    }

    // ------------------------------------------------------------ devices

    pub(crate) fn device_chain(&mut self, ui: &mut egui::Ui) {
        // a click here makes the arrow keys pick devices
        if let Some(pp) = self.pressed_in_views(ui) {
            self.dev_focus = ui.max_rect().contains(pp);
        }
        let tr = self.sel.track();
        let Some(t) = self.song.track(tr) else { return };
        let n = t.devices.len();
        let kind = t.kind;
        let h = ui.available_height();
        egui::ScrollArea::horizontal().id_salt("chain").auto_shrink([false, false]).show(ui, |ui| {
            // a middle-button drag slides the chain sideways
            if let Some(d) = crate::widgets::middle_drag(ui, ui.clip_rect()) {
                ui.scroll_with_delta(vec2(d.x, 0.0));
            }
            ui.horizontal_top(|ui| {
                let mut action: Option<(usize, i32)> = None;
                self.dev_rects.clear();
                // a frozen track: what it had, read-only (it plays its rendered sound)
                self.frozen_chain_view(ui, tr, h - 14.0);
                for di in 0..n {
                    if let Some(a) = self.device_panel(ui, tr, di, h - 14.0) {
                        action = Some((di, a));
                    }
                }
                self.device_drag_frame(ui, tr);
                if let Some((di, a)) = action {
                    // a new rack for Group (made before the track is borrowed)
                    let rack = match a {
                        2 => self.song.device("rack"),
                        4 => self.song.device("drum_kit"),
                        _ => None,
                    };
                    let mut said: Option<String> = None;
                    if let Some(t) = self.song.track_mut(tr) {
                        match a {
                            0 => {
                                // (its lanes, envelopes and the modulators aimed at it go too)
                                let gone = crate::model::device_uids_deep(&t.devices.remove(di));
                                crate::model::forget_devices(t, &gone);
                            }
                            // Group: the device goes into a new rack, in its one chain
                            2 if !crate::fx::chain_ok(&t.devices[di].kind) => {
                                said = Some(format!("{} works only on the track itself: it stays out of racks.", t.devices[di].display_name()));
                            }
                            2 => {
                                if let Some(mut rk) = rack {
                                    let dv = t.devices.remove(di);
                                    rk.chains = vec![crate::model::Chain { name: dv.display_name(), devices: vec![dv], ..Default::default() }];
                                    t.devices.insert(di, rk);
                                }
                            }
                            // Group to Drum Kit: a drum kit in its place, its sample on the first pad
                            // (an instrument only: see `can_group_to_kit`)
                            4 if !can_group_to_kit(&t.devices[di]) => {
                                said = Some(format!("{} isn't an instrument playing a sample: it can't become a drum kit.", t.devices[di].display_name()));
                            }
                            4 => {
                                if let Some(mut kit) = rack {
                                    let dv = t.devices.remove(di);
                                    // (the lanes, clip envelopes and modulators aimed at the device
                                    // replaced go with it - left aimed at it, they were kept and
                                    // saved - and its own settings don't come along: said - #721)
                                    let gone = crate::model::device_uids_deep(&dv);
                                    crate::model::forget_devices(t, &gone);
                                    let mut pads = vec![None; crate::fx::KIT_PADS];
                                    pads[crate::fx::KIT_FIRST_SHOWN as usize] = dv.sample.clone();
                                    kit.pads = pads;
                                    kit.preset = dv.display_name();
                                    said = Some(format!("{} is now a drum kit, its sample on the first pad (C1); its own settings - tuning, envelope, filter - and its automation stay behind.", dv.display_name()));
                                    t.devices.insert(di, kit);
                                }
                            }
                            // Ungroup: the rack's devices come out in its place, chain after chain
                            // (only when the result keeps the chain rules: one instrument at
                            // most, and instruments or MIDI effects only on a MIDI track; the
                            // chains' mix and the macros don't survive, which is said)
                            3 => {
                                said = match t.ungroup_rack(di) {
                                    Ok(note) => note,
                                    Err(why) => Some(why),
                                };
                            }
                            // (only where the chain's order allows it - MIDI effects, then the
                            // instrument, then audio effects - and only when there is a place to
                            // go: an effect before the instrument heard silence, and a move at an
                            // end added an empty undo step - #541)
                            -1 | 1 => match can_move(&t.devices, di, a) {
                                Ok(to) => t.devices.swap(di, to),
                                Err(why) => said = Some(why.to_string()),
                            },
                            _ => {}
                        }
                    }
                    // (a refused Ungroup or move changed nothing: no undo step)
                    let refused = said.as_deref().is_some_and(|s| s.ends_with("the rack stays.") || s.ends_with("it stays out of racks.") || s.ends_with("it can't become a drum kit.") || s.starts_with(MOVE_REFUSED));
                    if let Some(s) = said {
                        self.notify(&s);
                    }
                    if !refused {
                        self.sel.set_device(None);
                        self.changed();
                    }
                }
                // the rest of the panel is a drop area with a centred hint, like the original;
                // right-click it to add a device from a menu
                // (the person's report: when the devices fill the panel, scrolling to the right
                // brought the hint back in a strip of its own; now a full chain ends in a narrow,
                // silent drop strip and the hint only shows in space that is free anyway)
                let free = ui.available_width();
                let roomy = free >= 220.0;
                let w = if roomy { free } else { 48.0 };
                let (r, dresp) = ui.allocate_exact_size(vec2(w, h - 6.0), Sense::CLICK);
                let has_inst = self.song.track(tr).map(|t| t.devices.iter().any(|d| d.is_instrument())).unwrap_or(false);
                let hint = if kind == TrackKind::Midi && !has_inst { "Drop an Instrument or Sample Here" } else { "Drop Audio Effects Here" };
                if roomy {
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, hint, egui::FontId::proportional(12.5), crate::theme::g(176));
                }
                self.hint(&dresp, "Device Chain", "Drag instruments and effects from the browser here, or right-click for a list.");
                egui::Popup::context_menu(&dresp).style(crate::menus::dark_menu).show(|ui| {
                    if kind == TrackKind::Midi {
                        ui.label(egui::RichText::new("Instruments").color(DIM()));
                        for (i, p) in INSTRUMENT_PRESETS.iter().enumerate() {
                            if ui.button(p.0).clicked() {
                                self.add_item(&BrowserItem::Instrument(i), DropTarget::Chain);
                                ui.close();
                            }
                        }
                        for (i, p) in DRUM_PRESETS.iter().enumerate() {
                            if ui.button(p.0).clicked() {
                                self.add_item(&BrowserItem::Drum(i), DropTarget::Chain);
                                ui.close();
                            }
                        }
                        ui.separator();
                    }
                    ui.label(egui::RichText::new("Audio Effects").color(DIM()));
                    for info in crate::fx::effects() {
                        if ui.button(device_title(info.id)).clicked() {
                            self.add_item(&BrowserItem::Effect(info.id), DropTarget::Chain);
                            ui.close();
                        }
                    }
                });
            });
        });
    }

    /// One device; returns 0 = delete, -1/1 = move.
    fn device_panel(&mut self, ui: &mut egui::Ui, tr: TrackRef, di: usize, h: f32) -> Option<i32> {
        let mut d = self.song.track(tr)?.devices.get(di)?.clone();
        d.fill_params();
        let d = d;
        // a plug-in that isn't here (not installed, or it didn't load) keeps its place as a
        // placeholder that says what it was
        let Some(info) = d.info() else {
            return if crate::plugins::is_hosted(&d.kind) { self.missing_plugin_panel(ui, tr, di, h, &d) } else { None };
        };
        // a hosted plug-in shows only the controls picked with Configure (its own window has
        // them all), under a row with its window and Configure buttons - like the original
        let hosted_dev = crate::plugins::is_hosted(&d.kind);
        // Grain Stream and Grain Studio lay out their own panels (src/grainview.rs)
        let own_panel = crate::grain::has_own_panel(&d.kind) && !d.folded;
        let idxs: Vec<usize> = if own_panel {
            vec![]
        } else if hosted_dev {
            d.shown_params.iter().map(|&k| k as usize).filter(|k| *k < info.params.len()).collect()
        } else if crate::grain::is_grain(&d.kind) {
            // the granular devices: Sample Start and End (added last, so older Sets load) sit
            // beside Position, where the part of the sample they pick belongs
            let at = |id: &str| info.params.iter().position(|p| p.id == id);
            let region: Vec<usize> = ["region_start", "region_end"].iter().filter_map(|id| at(id)).collect();
            let mut v: Vec<usize> = (0..info.params.len()).filter(|k| !region.contains(k)).collect();
            let after = at("position").map(|p| p + 1).unwrap_or(0).min(v.len());
            v.splice(after..after, region);
            v
        } else {
            (0..info.params.len()).collect()
        };
        let disp = crate::devview::has_display(&d.kind) && !d.folded;
        // like the original's devices, the controls use the panel's whole height: a device's
        // display sits on the left, full height, and its knobs fill rows beside it (instead of
        // the display across the top and every knob squeezed into one row along the bottom)
        let disp_w = if disp { crate::devview::display_width(&d.kind) } else { 0.0 };
        let knobs_x = if disp { disp_w + 6.0 } else { 0.0 };
        let disp_h = if hosted_dev && !d.folded { 30.0 } else { 0.0 };
        let rows = ((h - 30.0 - disp_h) / 58.0).floor().max(1.0) as usize;
        let nparams = idxs.len();
        // devices built from repeated groups lay each group out on its own row (like the
        // original's filter delay: one row per line), when there is room for the rows
        let avail_h = h - 26.0 - disp_h;
        let group = row_group(&d.kind).filter(|g| (nparams / g) as f32 * 52.0 <= avail_h);
        // grouped rows may be a little shorter than usual so every group gets its own row
        let row_h = match group {
            Some(g) => (avail_h / (nparams / g).max(1) as f32).min(62.0),
            None => ((avail_h - 4.0) / rows as f32).clamp(52.0, 62.0),
        };
        let cols = match group {
            Some(g) => g + usize::from(!nparams.is_multiple_of(g)),
            None => nparams.div_ceil(rows).max(1),
        };
        // where each control sits (column, row), and each column as wide as its widest name,
        // value or drop-down - a fixed 60-point column let long names ("Closed Hat Decay") and
        // wide choices ("Left to Right") run into the next column
        let place = |slot: usize| -> (usize, usize) {
            match group {
                // the leftovers after the last whole group go in one extra column, bottom up
                Some(g) if slot >= nparams / g * g => (g, (nparams / g).saturating_sub(1 + (slot - nparams / g * g))),
                Some(g) => (slot % g, slot / g),
                None => (slot / rows, slot % rows),
            }
        };
        let measure = |t: &str| ui.painter().layout_no_wrap(t.to_owned(), tiny(), TEXT()).size().x;
        let mut col_ws = vec![CTRL_COL_W; cols.max(1) + 1];
        if !d.folded {
            for (slot, &i) in idxs.iter().enumerate() {
                let pi = &info.params[i];
                let (c, _) = place(slot);
                let v = d.params.get(i).copied().unwrap_or(pi.default);
                let mut need = measure(pi.name) + 10.0;
                need = need.max(match pi.unit {
                    // (the drop-down's text is 10 points, the measure 9.5; plus its arrow and padding)
                    Unit::Choice => pi.choices.iter().map(|c| measure(c)).fold(0.0, f32::max) * (10.0 / 9.5) + 44.0,
                    Unit::Toggle => 44.0,
                    _ => [pi.format(v), pi.format(pi.min), pi.format(pi.max)].iter().map(|t| measure(t)).fold(0.0, f32::max) + 10.0,
                });
                if let Some(w) = col_ws.get_mut(c) {
                    *w = w.max(need.min(CTRL_COL_MAX).ceil());
                }
            }
        }
        col_ws.truncate(cols.max(1));
        let col_x: Vec<f32> = col_ws.iter().scan(0.0, |x, w| {
            let at = *x;
            *x += w;
            Some(at)
        }).collect();
        let cols_total = col_ws.iter().sum::<f32>() + 8.0;
        let min_w = if hosted_dev { 190.0 } else { 150.0 };
        let extra_w = match d.kind.as_str() {
            "sampler" => 330.0,
            "convolution" => 200.0,
            "grain_player" | "grain_cloud" | "drum_sampler" => 330.0,
            "drum_kit" => crate::kitview::kit_width(&d),
            "multi_sampler" => crate::zoneview::ZONE_VIEW_W,
            "cycle_blend" => crate::zoneview::BLEND_VIEW_W,
            "rack" => crate::rackview::RACK_VIEW_W,
            _ => 0.0,
        };
        let w = if d.folded {
            26.0
        } else if own_panel {
            crate::grainview::panel_width(&d.kind)
        } else {
            // at least as wide as its name and the title's buttons (a narrow device cut its
            // name off under them)
            let n_buttons = 3.0 + if crate::library::can_reset(&d) { 1.0 } else { 0.0 } + if hosted_dev { 1.0 } else { 0.0 };
            let buttons_w = n_buttons * 18.0 + 4.0 + if Device::takes_sidechain(&d.kind) { 26.0 } else { 0.0 };
            let shown = if d.show_preset_name { d.display_name() } else { device_title(&d.kind) };
            let name_need = ui.painter().layout_no_wrap(shown, small(), TEXT()).size().x + 20.0 + buttons_w + 8.0;
            (knobs_x + cols_total.max(if disp { 0.0 } else { min_w }) + extra_w).max(name_need)
        };
        let track_uid = self.song.track(tr).map(|t| t.uid).unwrap_or(0);
        // every device that sounds shows its output, left and right, in a strip at its right
        // edge - red above full scale - so what it does to the level is seen on the device itself
        // (the Drum Bus has its own Out meter in its panel)
        let metered = !d.folded && !crate::fx::is_midi_fx(&d.kind) && !crate::fx::is_modulator(&d.kind) && d.kind != "drum_bus";
        let meter_w = if metered { METER_STRIP_W } else { 0.0 };
        let w = w + meter_w;
        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::CLICK);
        let p = ui.painter().clone();
        let selected = self.sel.device() == Some(di);
        p.rect_filled(r, crate::theme::rr(3.0), PANEL2());
        p.rect_stroke(r, crate::theme::rr(3.0), Stroke::new(1.0, if selected { SEL() } else { LINE() }), StrokeKind::Inside);
        self.dev_rects.push((di, r));
        if metered {
            let mr = Rect::from_min_max(pos2(r.right() - meter_w + 2.0, r.top() + 24.0), pos2(r.right() - 4.0, r.bottom() - 6.0));
            let peaks = self.probes.get(&d.uid).filter(|_| d.on).map(|pr| pr.peak_lr).unwrap_or([0.0; 2]);
            self.device_meter(ui, &p, mr, d.uid, peaks);
        }
        // (the controls keep to the left of the meter strip)
        let r = Rect::from_min_max(r.min, pos2(r.right() - meter_w, r.bottom()));
        if resp.clicked() {
            self.pick_device(di);
        }
        let title = Rect::from_min_size(r.min, vec2(w, 20.0));
        // the selected device's title bar is lit, like the original
        let title_bg = match (d.on, selected) {
            (true, true) => crate::theme::sel_row_or(Color32::from_rgb(96, 116, 126)),
            (true, false) => crate::theme::g(70),
            (false, true) => crate::theme::lerp(crate::theme::sel_row_or(Color32::from_rgb(96, 116, 126)), crate::theme::g(48), 0.5),
            (false, false) => crate::theme::g(48),
        };
        p.rect_filled(title, crate::theme::rr(3.0), title_bg);
        let mut out = None;
        let mut nd = d.clone();
        // (a device saved before a control was added: the missing values get their defaults)
        nd.fill_params();
        let mut changed = false;
        // clicking the title selects the device; double-clicking it folds or unfolds it
        // (folded, the whole slim strip below the power button is its title: it used to be
        // only an 8-pixel sliver there, so a double-click mostly missed it)
        let title_hit = if d.folded {
            Rect::from_min_max(pos2(r.left(), title.bottom()), r.max)
        } else {
            Rect::from_min_max(title.min + vec2(18.0, 0.0), title.max - vec2(58.0, 0.0))
        };
        let tresp = ui.interact(title_hit, Id::new(("dtitle", d.uid)), Sense::CLICK | Sense::DRAG);
        if tresp.clicked() {
            self.pick_device(di);
        }
        // dragging the title moves the device left or right along the chain
        if tresp.drag_started() {
            self.dev_drag = Some((tr, di));
            self.pick_device(di);
        }
        if tresp.hovered() && self.dev_drag.is_none() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if tresp.double_clicked() {
            nd.folded = !nd.folded;
            self.show_in_device(d.uid, |x| x.folded = nd.folded);
        }
        if d.info.is_empty() {
            // what the device does (src/device_about.rs), then how to handle it
            let how = "Click to select it (Delete removes it); double-click to fold it. The \u{22EF} button has more.";
            let text = match crate::device_about::about(&d.kind) {
                Some(a) => format!("{a} {how}"),
                None => how.to_string(),
            };
            self.hint(&tresp, &d.display_name(), &text);
        } else {
            self.hint(&tresp, &d.display_name(), &d.info.clone());
        }
        // power
        let pr = Rect::from_min_size(title.min + vec2(4.0, 4.0), vec2(12.0, 12.0));
        let presp = crate::craftpress::press_sense(ui, Id::new(("dpow", d.uid)), pr, "Device on/off", Sense::CLICK);
        self.map_spot(pr.expand(2.0), MapTarget::DeviceOn(d.uid));
        p.circle_filled(pr.center(), 5.0, if d.on { ACCENT() } else { crate::theme::g(90) });
        if presp.on_hover_text("Device on/off").clicked() {
            nd.on = !nd.on;
            changed = true;
        }
        if d.folded {
            // the folded strip: the device's name runs down it, like the original's
            let fr = Rect::from_min_max(pos2(r.left(), title.bottom()), r.max);
            let name = if d.show_preset_name { d.display_name() } else { device_title(&d.kind) };
            let galley = ui.painter().layout_no_wrap(name, small(), if d.on { TEXT() } else { DIM() });
            let at = pos2(fr.center().x - galley.size().y * 0.5, fr.top() + 6.0);
            p.with_clip_rect(fr).add(egui::epaint::TextShape::new(at + vec2(galley.size().y, 0.0), galley, TEXT()).with_angle(std::f32::consts::FRAC_PI_2));
        } else {
            let tcol = if d.on { TEXT() } else { DIM() };
            let hosted = crate::plugins::is_hosted(&d.kind);
            let sc_dev = Device::takes_sidechain(&d.kind);
            // (room for the round buttons: reset (when there is something to reset), hot-swap,
            // save, options, and a plug-in's window)
            let n_buttons = 3.0 + if crate::library::can_reset(&d) { 1.0 } else { 0.0 } + if hosted { 1.0 } else { 0.0 };
            let name_w = n_buttons * 18.0 + 4.0 + if sc_dev { 26.0 } else { 0.0 };
            let shown_name = if d.show_preset_name { d.display_name() } else { device_title(&d.kind) };
            let name_clip = Rect::from_min_max(title.min, pos2(title.right() - name_w, title.bottom()));
            p.with_clip_rect(name_clip).text(pos2(title.left() + 20.0, title.center().y), Align2::LEFT_CENTER, shown_name, small(), tcol);
            // Sidechain: a small SC button left of the round buttons; lit when the device listens
            // to another track, and its menu picks that track
            if sc_dev {
                let sb = Rect::from_center_size(pos2(title.right() - 11.0 - n_buttons * 18.0 - 4.0, title.center().y), vec2(24.0, 14.0));
                let sresp = crate::craftpress::press_sense(ui, Id::new(("dsc", d.uid)), sb, "Sidechain", Sense::CLICK);
                let lit = d.sidechain.is_some();
                let fill = if lit { ACCENT() } else if sresp.hovered() { crate::theme::g(48) } else { crate::theme::g(30) };
                p.rect_filled(sb, crate::theme::rr(2.0), fill);
                p.text(sb.center(), Align2::CENTER_CENTER, "SC", egui::FontId::proportional(9.5), if lit { crate::theme::btn_text(fill) } else { DIM() });
                let src_name = d.sidechain.and_then(|u| self.song.tracks.iter().chain(self.song.returns.iter()).find(|t| t.uid == u)).map(|t| t.name.clone());
                self.hint(&sresp, &format!("Sidechain: {}", src_name.unwrap_or_else(|| "off".into())), "Lets another track's sound drive this device instead of its own input - a kick pushing a bass down through a compressor, a drum opening a gate, a beat moving a filter. Click to pick the track.");
                let options: Vec<(u64, String)> = self.song.tracks.iter().chain(self.song.returns.iter()).filter(|t| t.uid != track_uid).map(|t| (t.uid, t.name.clone())).collect();
                egui::Popup::menu(&sresp).style(crate::menus::themed_popup).show(|ui| {
                    ui.label(egui::RichText::new("Sidechain: listen to").small());
                    if ui.selectable_label(nd.sidechain.is_none(), "No Input (its own sound)").clicked() {
                        nd.sidechain = None;
                        changed = true;
                    }
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (u, name) in &options {
                            if ui.selectable_label(nd.sidechain == Some(*u), name).clicked() {
                                nd.sidechain = Some(*u);
                                changed = true;
                            }
                        }
                    });
                });
            }
            // three round buttons on the right of the title, like the original's: hot-swap,
            // save preset, and the options menu (the same menu as right-clicking the title)
            let cy = title.center().y;
            let swapping = self.hot_swap == Some(d.uid);
            let mut act = DevAct::None;
            // Craft-style icon buttons: a small rounded tile, lit in the accent when on
            let mut round_btn = |idx: usize, key: &str, lit: bool, icon: &crate::icons::Def| -> egui::Response {
                let c = pos2(title.right() - 11.0 - idx as f32 * 18.0, cy);
                let br = Rect::from_center_size(c, vec2(16.0, 16.0));
                let name = match key { "dmore" => "Device Options", "dsave" => "Save Preset", "dswap" => "Hot-Swap", "dreset" => "Reset Device", "dplug" => "Plug-In Window", _ => "" };
                let resp = crate::craftpress::press_sense(ui, Id::new((key, d.uid)), br, name, Sense::CLICK);
                let fill = if lit { ACCENT() } else if resp.hovered() { crate::theme::g(48) } else { crate::theme::g(30) };
                p.rect_filled(br, crate::theme::rr(3.0), fill);
                let gc = if lit { crate::theme::g(24) } else if resp.hovered() { crate::theme::g(255) } else { crate::theme::g(205) };
                crate::icons::draw(&p, Rect::from_center_size(c, vec2(11.0, 11.0)), icon, gc);
                resp
            };
            let more = round_btn(0, "dmore", false, &crate::icons::MORE);
            let save = round_btn(1, "dsave", false, &crate::icons::SAVE);
            let swap = round_btn(2, "dswap", swapping, &crate::icons::SWAP);
            // (only for a device with controls to put back: a plug-in that isn't installed has none)
            if crate::library::can_reset(&d) {
                let reset = round_btn(3, "dreset", false, &crate::icons::RESET);
                self.hint(&reset, "Reset to Defaults", "Puts every control of this device back where a new one starts: your settings from Save as Default Preset if you made some, otherwise its own defaults. Its sample, pads and mappings stay. Ctrl+Z undoes it.");
                if reset.clicked() {
                    act = DevAct::Reset;
                }
            }
            self.hint(&swap, "Hot-Swap", "Turn on, then double-click (or press Enter on) a device or preset in the browser: it takes this device's place. Stays on so you can try several; click again (or press Esc) to stop.");
            self.hint(&save, "Save Preset", "Saves this device's settings as a preset in the User Library (Presets), named after the device. It appears in the browser right away.");
            self.hint(&more, "Device Options", "Opens this device's menu: cut, copy, rename, delete, fold, preset name and default settings. Right-clicking the title opens it too.");
            // a hosted plug-in gets a fourth round button: its own editor window
            if hosted {
                let plug = round_btn(if crate::library::can_reset(&d) { 4 } else { 3 }, "dplug", false, &crate::icons::WINDOW);
                self.hint(&plug, "Plug-in Window", "Opens this plug-in's own editor window. Its knobs keep working here while it is open.");
                if plug.clicked() {
                    // like the original: the button shows or hides the plug-in's own window
                    self.toggle_plugin_window(d.uid, &d.display_name());
                }
            }
            if swap.clicked() {
                if swapping {
                    self.hot_swap = None;
                } else {
                    self.start_hot_swap(tr, di);
                }
            }
            if save.clicked() {
                // (a plug-in's patch as it is now, not of the last save - #1090)
                self.keep_hosted_states();
                let now = self.song.track(tr).and_then(|t| t.devices.get(di)).unwrap_or(&d).clone();
                match crate::library::save_device_preset(&now) {
                    Ok(path) => {
                        crate::browser::refresh_folders();
                        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        self.notify(&format!("Saved preset \"{name}\" in User Library > Presets"));
                    }
                    Err(e) => self.notify(&e),
                }
            }
            let moves = self.song.track(tr).map_or((false, false), |t| (can_move(&t.devices, di, -1).is_ok(), can_move(&t.devices, di, 1).is_ok()));
            egui::Popup::menu(&more).style(crate::menus::dark_menu).show(|ui| act = device_menu(ui, &d, moves));
            egui::Popup::context_menu(&tresp).style(crate::menus::dark_menu).show(|ui| act = device_menu(ui, &d, moves));
            match act {
                DevAct::None => {}
                DevAct::Cut | DevAct::Copy => {
                    self.set_clipboard(crate::app::Clipboard::Device(d.clone()));
                    self.notify(&format!("Copied {}", d.display_name()));
                    if act == DevAct::Cut {
                        out = Some(0);
                    }
                }
                DevAct::Rename => self.renaming = Some((crate::app::Rename::Device(tr, d.uid), d.display_name())),
                DevAct::InfoText => self.renaming = Some((crate::app::Rename::DeviceInfo(tr, d.uid), d.info.clone())),
                DevAct::Delete => out = Some(0),
                DevAct::Group => out = Some(2),
                DevAct::GroupKit => out = Some(4),
                DevAct::Ungroup => out = Some(3),
                DevAct::Fold => {
                    nd.folded = true;
                    self.show_in_device(d.uid, |x| x.folded = true);
                }
                DevAct::PresetName => {
                    nd.show_preset_name = !nd.show_preset_name;
                    changed = true;
                }
                DevAct::HiQuality => {
                    nd.hq = !nd.hq;
                    self.status = format!("{}: Hi-Quality {}", device_title(&d.kind), if nd.hq { "on - it runs at twice the sample rate" } else { "off" });
                    changed = true;
                }
                DevAct::Reset => {
                    self.take_patches(std::iter::once(&mut nd));
                    match crate::library::reset_device(&mut nd) {
                        crate::library::Reset::Done { saved } => {
                            changed = true;
                            self.notify(&format!("{} reset to {}", d.display_name(), if saved { "your saved default" } else { "its defaults" }));
                        }
                        crate::library::Reset::Already => self.status = format!("{} is at its defaults already", d.display_name()),
                        crate::library::Reset::Nothing => self.notify(&format!("{} has no controls to reset", d.display_name())),
                    }
                }
                DevAct::SaveDefault => {
                    let mut now = d.clone();
                    self.take_patches(std::iter::once(&mut now));
                    match crate::library::save_default_preset(&now) {
                        Ok(()) => self.notify(&format!("New {} devices will start with these settings", device_title(&d.kind))),
                        Err(e) => self.notify(&e),
                    }
                }
                DevAct::MoveLeft => out = Some(-1),
                DevAct::MoveRight => out = Some(1),
                DevAct::LoadKit => {
                    // (the kit goes into this device when it is chosen, found again by its id)
                    let uid = d.uid;
                    let dialog = craft_dialogs::FileDialog::open().filter("AbleCraft Kit", &[crate::library::KIT_EXT]).directory(crate::library::library_dir().join("Kits"));
                    self.ask_file(dialog, move |app, _, f| match crate::library::load_kit(&f) {
                        Ok(kit) => app.put_kit(uid, kit),
                        Err(e) => app.status = e,
                    });
                }
                DevAct::SaveKit => {
                    // (the kit as it is now is what gets saved)
                    let start = if d.preset.is_empty() { "My Kit".to_string() } else { d.preset.clone() };
                    let mut kit = d.clone();
                    self.take_patches(std::iter::once(&mut kit));
                    let dialog = craft_dialogs::FileDialog::save().filter("AbleCraft Kit", &[crate::library::KIT_EXT]).file_name(format!("{start}.{}", crate::library::KIT_EXT));
                    self.ask_file_any_set(dialog, move |app, _, f| {
                        let name = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(start);
                        match crate::library::save_kit(&f, &name, kit) {
                            Ok(()) => {
                                crate::browser::refresh_folders();
                                app.status = format!("Saved kit {}", f.display());
                            }
                            Err(e) => app.status = e,
                        }
                    });
                }
            }
            // activity light
            let level = self.probes.get(&d.uid).map(|p| p.peak).unwrap_or(0.0);
            if level > 0.0005 && d.on {
                let a = (soundcraft_dsp::gain_to_db(level).max(-60.0) + 60.0) / 60.0;
                p.circle_filled(pos2(title.left() + 22.0 + 0.0, title.bottom() - 3.0), 0.0, GREEN);
                p.rect_filled(Rect::from_min_size(pos2(title.left() + 2.0, title.bottom() - 2.0), vec2((w - 4.0) * a, 2.0)), 0.0, shade(GREEN, 0.8));
            }
            // graphic display
            if disp {
                let dr = Rect::from_min_max(pos2(r.left() + 4.0, title.bottom() + 4.0), pos2(r.left() + 4.0 + disp_w, r.bottom() - 4.0));
                let sr = self.engine.lock().sr;
                let mut live = vec![];
                // (the tempo and the bar's length where the song is)
                let tempo = self.tempo_now();
                let time = (tempo, self.song.bar_info(self.rv.beat).2);
                let edits = crate::devview::device_display(ui, dr, &nd, self.probes.get(&d.uid), sr, time, &mut live);
                for (k, v) in edits {
                    if let (Some(slot), Some(pi)) = (nd.params.get_mut(k), info.params.get(k)) {
                        *slot = pi.clamp(v);
                        changed = true;
                    }
                }
                if crate::fx::is_modulator(&nd.kind) {
                    // Map: which control of which device on this track the modulator moves - those
                    // inside its racks too, each named with the rack it is in (one put in a rack
                    // lost its mapping here - #1615)
                    let mut tdevs: Vec<(u64, String, &'static [soundcraft_dsp::ParamInfo])> = vec![];
                    for td in self.song.all_tracks().find(|t| t.uid == track_uid).iter().flat_map(|t| &t.devices) {
                        td.each_named("", &mut |x, name| {
                            if let Some(i) = x.info().filter(|_| !crate::fx::is_modulator(&x.kind)) {
                                tdevs.push((x.uid, name.to_string(), i.params));
                            }
                        });
                    }
                    // a target with the track's own id is its mixer (0 = volume, 1 = pan)
                    let name_of = |(du, k): (u64, u8)| -> Option<String> {
                        if du == track_uid {
                            return Some(if k == 0 { "Track Volume".into() } else { "Track Panning".into() });
                        }
                        let (_, name, params) = tdevs.iter().find(|x| x.0 == du)?;
                        Some(format!("{name}: {}", params.get(k as usize)?.name))
                    };
                    let targets = nd.mod_targets();
                    let named: Vec<String> = targets.iter().filter_map(|t| name_of(*t)).collect();
                    let cur = named.first().map(|n0| if named.len() > 1 { format!("{n0}  +{}", named.len() - 1) } else { n0.clone() });
                    let mr = Rect::from_min_size(pos2(dr.left() + 4.0, dr.top() + 4.0), vec2((dr.width() - 8.0).min(200.0), 16.0));
                    let mapped = cur.is_some();
                    let mresp = crate::craftpress::press_sense(ui, Id::new(("modmap", d.uid)), mr, "Map", Sense::CLICK);
                    let fill = if mapped { shade(ACCENT(), 0.85) } else { crate::theme::g(if mresp.hovered() { 70 } else { 52 }) };
                    p.rect_filled(mr, crate::theme::rr(2.0), fill);
                    p.with_clip_rect(mr).text(pos2(mr.left() + 6.0, mr.center().y), Align2::LEFT_CENTER, cur.unwrap_or_else(|| "Map".into()), tiny(), if mapped { crate::theme::on_fill(fill) } else { TEXT() });
                    egui::Popup::menu(&mresp).style(crate::menus::themed_popup).show(|ui| {
                        if mapped && ui.button("Unmap All").clicked() {
                            nd.mod_target = None;
                            nd.mod_more.clear();
                            changed = true;
                            ui.close();
                        }
                        // ticked entries are mapped; clicking one maps or unmaps it
                        ui.menu_button("Mixer", |ui| {
                            for (k, n) in [(0u8, "Track Volume"), (1, "Track Panning")] {
                                if ui.selectable_label(targets.contains(&(track_uid, k)), n).clicked() {
                                    nd.toggle_mod_target((track_uid, k));
                                    changed = true;
                                    ui.close();
                                }
                            }
                        });
                        for (uid, name, params) in &tdevs {
                            ui.menu_button(name.as_str(), |ui| {
                                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                                    for (k, pi) in mappable_controls(params) {
                                        if ui.selectable_label(targets.contains(&(*uid, k)), pi.name).clicked() {
                                            nd.toggle_mod_target((*uid, k));
                                            changed = true;
                                            ui.close();
                                        }
                                    }
                                });
                            });
                        }
                    });
                    let tip = if named.len() > 1 { named.join(", ") } else { "Picks the controls this modulator moves: the track's volume or panning, or any control of another device on this track (several at once; click a ticked one to unmap it). Each swings around its own setting by Depth.".to_string() };
                    self.hint(&mresp, "Map", &tip);
                }
                if !live.is_empty() {
                    let mut rt = self.engine.lock();
                    for (note, on) in live {
                        rt.live.push(crate::engine::LiveEv { track: track_uid, on, pitch: note, vel: if on { 110 } else { 0 }, id: 0 });
                    }
                }
            }
            // a plug-in: its window and Configure, and a word when nothing is picked yet
            if hosted_dev {
                let by = title.bottom() + 6.0;
                let wb = Rect::from_min_size(pos2(r.left() + 6.0, by), vec2(84.0, 18.0));
                let wr = crate::craftpress::press_sense(ui, Id::new(("plugwin", d.uid)), wb, "Plug-in Window", Sense::click());
                p.rect_filled(wb, crate::theme::rr(4.0), if wr.hovered() { crate::theme::g(70) } else { crate::theme::g(52) });
                p.text(wb.center(), Align2::CENTER_CENTER, "Plug-in", small(), TEXT());
                if wr.clicked() {
                    self.toggle_plugin_window(d.uid, &d.display_name());
                }
                self.hint(&wr, "Plug-in Window", "Shows or hides the plug-in's own window, with all of its controls.");
                let cb = Rect::from_min_size(pos2(wb.right() + 6.0, by), vec2(84.0, 18.0));
                let cr = crate::craftpress::press_sense(ui, Id::new(("plugcfg", d.uid)), cb, "Configure", Sense::click());
                p.rect_filled(cb, crate::theme::rr(4.0), if cr.hovered() { crate::theme::g(70) } else { crate::theme::g(52) });
                p.text(cb.center(), Align2::CENTER_CENTER, "Configure", small(), TEXT());
                self.hint(&cr, "Configure", "Picks which of the plug-in's controls show here (to turn, map to MIDI or keys, and automate) - its own window has them all.");
                egui::Popup::menu(&cr).style(crate::menus::themed_popup).show(|ui| {
                    ui.label(egui::RichText::new("Show on the device").small());
                    egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                        for (k, pi) in info.params.iter().enumerate() {
                            let on = nd.shown_params.contains(&(k as u32));
                            if ui.selectable_label(on, pi.name).clicked() {
                                if on {
                                    nd.shown_params.retain(|x| *x != k as u32);
                                } else {
                                    nd.shown_params.push(k as u32);
                                }
                                changed = true;
                            }
                        }
                    });
                });
                if idxs.is_empty() {
                    p.text(pos2(r.left() + 8.0, by + 40.0), Align2::LEFT_CENTER, "Configure picks the controls", tiny(), DIM());
                    p.text(pos2(r.left() + 8.0, by + 54.0), Align2::LEFT_CENTER, "shown here.", tiny(), DIM());
                }
            }
            // parameters
            for (slot, &i) in idxs.iter().enumerate() {
                let (c, rr) = place(slot);
                let (cx, cw) = (col_x.get(c).copied().unwrap_or(0.0), col_ws.get(c).copied().unwrap_or(CTRL_COL_W));
                let cell = Rect::from_min_size(pos2(r.left() + 4.0 + knobs_x + cx, title.bottom() + 4.0 + disp_h + rr as f32 * row_h), vec2(cw - 2.0, row_h - 2.0));
                self.param_cell(ui, &p, cell, &d, &mut nd, i, &mut changed);
            }
            if d.kind == "drum_kit" {
                // the kit's rack view: pads, chain list and the selected pad's panel
                let cols_w = cols_total;
                let body = Rect::from_min_max(pos2(r.left() + cols_w, title.bottom() + 2.0), pos2(r.right() - 2.0, r.bottom() - 4.0));
                self.kit_rack(ui, body, &d, &mut nd, &mut changed, track_uid);
            }
            if d.kind == "cycle_blend" {
                // the Cycle Blend's two sources, each with its curves
                let cols_w = cols_total;
                let body = Rect::from_min_max(pos2(r.left() + cols_w, title.bottom() + 2.0), pos2(r.right() - 2.0, r.bottom() - 4.0));
                self.blend_view(ui, body, &d, &mut nd, &mut changed);
            }
            if d.kind == "multi_sampler" {
                // the Multi Sampler's zones, beside its knobs
                let cols_w = cols_total;
                let body = Rect::from_min_max(pos2(r.left() + cols_w, title.bottom() + 2.0), pos2(r.right() - 2.0, r.bottom() - 4.0));
                self.zone_view(ui, body, &d, &mut nd, &mut changed);
            }
            if d.kind == "rack" {
                // a rack: its chains and the devices in them, beside the macro knobs
                let cols_w = cols_total;
                let body = Rect::from_min_max(pos2(r.left() + cols_w, title.bottom() + 2.0), pos2(r.right() - 2.0, r.bottom() - 4.0));
                self.rack_view(ui, body, &d, &mut nd, &mut changed);
            }
            if own_panel {
                let body = Rect::from_min_max(pos2(r.left() + 2.0, title.bottom() + 2.0), pos2(r.right() - 2.0, r.bottom() - 4.0));
                if d.kind == "drum_bus" {
                    self.drum_bus_panel(ui, &p, body, &d, &mut nd, &mut changed);
                } else if d.kind == "grain_stream" {
                    self.grain_stream_panel(ui, &p, body, &d, &mut nd, &mut changed);
                } else {
                    self.grain_studio_panel(ui, &p, body, &d, &mut nd, &mut changed);
                }
            } else if crate::grain::shows_sample(&d.kind) && !d.folded {
                // the Grain Player and Cloud and the One-Shot Sampler: the sample beside the knobs
                let wr = Rect::from_min_max(pos2(r.right() - 330.0, title.bottom() + 6.0), pos2(r.right() - 6.0, r.bottom() - 30.0));
                self.sample_view(ui, &p, wr, &d, &mut nd, &mut changed);
                let lr = Rect::from_center_size(pos2(wr.right() - 48.0, wr.bottom() + 13.0), vec2(90.0, 18.0));
                let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(lr));
                if lui.button("Load WAV...").clicked() {
                    self.ask_device_sample(d.uid, crate::model::AUDIO_EXTS);
                }
            }
            if d.kind == "convolution" {
                // the impulse response: a file dropped on the device (or loaded), else the room
                // it makes from Decay
                let ir = Rect::from_min_max(pos2(r.right() - 200.0, title.bottom() + 6.0), pos2(r.right() - 6.0, r.bottom() - 30.0));
                p.rect_filled(ir, crate::theme::rr(2.0), crate::theme::g(28));
                let (name, file) = match d.sample.as_ref() {
                    Some(s) => (std::path::Path::new(&s.path).file_stem().map(|f| f.to_string_lossy().to_string()).unwrap_or_default(), true),
                    None => ("Made Room (from Decay)".to_string(), false),
                };
                p.text(ir.center() - vec2(0.0, 10.0), Align2::CENTER_CENTER, "Impulse Response", tiny(), DIM());
                p.with_clip_rect(ir).text(ir.center() + vec2(0.0, 6.0), Align2::CENTER_CENTER, name, egui::FontId::proportional(12.0), TEXT());
                let hr = ui.interact(ir, Id::new(("conv_ir", d.uid)), Sense::hover());
                self.hint(&hr, "Impulse Response", "The space (or device) the sound is played through. Drop an audio file of a recorded response here, or Load; with none, the reverb makes a room from Decay. Low Cut, High Cut and Predelay shape either.");
                let lr = Rect::from_min_size(pos2(ir.left(), ir.bottom() + 4.0), vec2(90.0, 18.0));
                let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(lr));
                if lui.button("Load IR...").clicked() {
                    self.ask_device_sample(d.uid, &["wav", "wave", "flac", "aiff", "aif", "ogg", "mp3"]);
                }
                if file {
                    let cr = Rect::from_min_size(pos2(ir.left() + 96.0, ir.bottom() + 4.0), vec2(90.0, 18.0));
                    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(cr));
                    if cui.button("Made Room").clicked() {
                        nd.sample = None;
                        changed = true;
                    }
                }
            }
            if d.kind == "sampler" {
                let sr = Rect::from_min_max(pos2(r.right() - 330.0, title.bottom() + 6.0), pos2(r.right() - 6.0, r.bottom() - 30.0));
                p.rect_filled(sr, crate::theme::rr(2.0), crate::theme::g(28));
                if let Some(data) = d.sample.as_ref().and_then(|s| s.data.as_ref()) {
                    // the part that plays: Sample Start to Sample End (drag across the waveform
                    // to pick it, or drag the S and E flags); with a loop on, the loop region
                    // between its brackets (drag them)
                    let pv = |id: &str| d.get(id).unwrap_or(0.0);
                    let (st, en) = (pv("start") / 100.0, pv("end").max(pv("start")) / 100.0);
                    let looped = pv("loop_mode") >= 0.5;
                    let (ls, le) = (pv("loop_start") / 100.0, pv("loop_end") / 100.0);
                    let wave = Rect::from_min_max(pos2(sr.left(), sr.top() + 14.0), sr.max);
                    let f2x = |f: f32| wave.left() + f.clamp(0.0, 1.0) * wave.width();
                    let x2f = |x: f32| ((x - wave.left()) / wave.width()).clamp(0.0, 1.0);
                    let mid = wave.center().y;
                    let n = data.peaks.len().max(1);
                    for x in 0..wave.width() as usize {
                        // (audio with no frames has no peaks: drawn flat, not a crash - #529)
                        let (lo, hi) = data.peaks.get((x * n / wave.width() as usize).min(n - 1)).copied().unwrap_or((0.0, 0.0));
                        let xx = wave.left() + x as f32;
                        let f = x as f32 / wave.width();
                        let inside = f >= st && f <= en;
                        let col = if inside { ACCENT() } else { shade(ACCENT(), 0.4) };
                        p.line_segment([pos2(xx, mid - hi * wave.height() * 0.42), pos2(xx, mid - lo * wave.height() * 0.42)], Stroke::new(1.0, col));
                    }
                    // outside the played part, dimmed
                    p.rect_filled(Rect::from_min_max(wave.min, pos2(f2x(st), wave.bottom())), 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 90));
                    p.rect_filled(Rect::from_min_max(pos2(f2x(en), wave.top()), wave.max), 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 90));
                    if looped {
                        let lr = Rect::from_min_max(pos2(f2x(ls), wave.top()), pos2(f2x(le), wave.top() + 4.0));
                        p.rect_filled(lr, 0.0, Color32::from_rgb(236, 200, 60));
                    }
                    let name = d.sample.as_ref().map(|s| std::path::Path::new(&s.path).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()).unwrap_or_default();
                    p.with_clip_rect(sr).text(sr.left_bottom() + vec2(4.0, -3.0), Align2::LEFT_BOTTOM, name, tiny(), TEXT());
                    // the flags: S(tart), E(nd), and the loop's two brackets
                    let mut flags: Vec<(&str, f32, Color32)> = vec![("start", st, Color32::from_rgb(120, 210, 120)), ("end", en, Color32::from_rgb(230, 110, 100))];
                    if looped {
                        flags.push(("loop_start", ls, Color32::from_rgb(236, 200, 60)));
                        flags.push(("loop_end", le, Color32::from_rgb(236, 200, 60)));
                    }
                    let mut grabbed = false;
                    for (id, f, col) in flags {
                        let x = f2x(f);
                        p.line_segment([pos2(x, wave.top()), pos2(x, wave.bottom())], Stroke::new(1.2, col));
                        let tag = match id { "start" => "S", "end" => "E", "loop_start" => "[", _ => "]" };
                        let tr = Rect::from_center_size(pos2(x, sr.top() + 7.0), vec2(12.0, 12.0));
                        p.rect_filled(tr, crate::theme::rr(2.0), col);
                        p.text(tr.center(), Align2::CENTER_CENTER, tag, tiny(), Color32::BLACK);
                        let hit = Rect::from_min_max(pos2(x - 5.0, sr.top()), pos2(x + 5.0, wave.bottom()));
                        let fr = ui.interact(hit, Id::new(("smp_flag", d.uid, id)), Sense::click_and_drag());
                        if fr.hovered() || fr.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        if let (true, Some(pp)) = (fr.dragged(), fr.interact_pointer_pos()) {
                            let v = x2f(pp.x) * 100.0;
                            let v = match id {
                                "start" => v.min(pv("end") - 0.1),
                                "end" => v.max(pv("start") + 0.1),
                                "loop_start" => v.min(pv("loop_end") - 0.1),
                                _ => v.max(pv("loop_start") + 0.1),
                            };
                            nd.set(id, v.clamp(0.0, 100.0));
                            changed = true;
                            grabbed = true;
                        }
                        if fr.double_clicked() {
                            nd.set(id, if id.ends_with("end") { 100.0 } else { 0.0 });
                            changed = true;
                            grabbed = true;
                        }
                        let what = match id { "start" => "Sample Start", "end" => "Sample End", "loop_start" => "Loop Start", _ => "Loop End" };
                        self.hint(&fr, what, &format!("{:.1} % into the sample. Drag to move it; double-click to put it back.", f * 100.0));
                    }
                    // a drag across the waveform picks the part that plays
                    let wr = ui.interact(wave, Id::new(("smp_wave", d.uid)), Sense::click_and_drag());
                    let anchor = Id::new(("smp_anchor", d.uid));
                    if !grabbed {
                        if wr.drag_started()
                            && let Some(pp) = wr.interact_pointer_pos() {
                                ui.ctx().data_mut(|dd| dd.insert_temp(anchor, x2f(pp.x)));
                            }
                        if let (true, Some(pp)) = (wr.dragged(), wr.interact_pointer_pos()) {
                            let a: f32 = ui.ctx().data(|dd| dd.get_temp(anchor)).unwrap_or(0.0);
                            let b = x2f(pp.x);
                            if (a - b).abs() > 0.002 {
                                nd.set("start", a.min(b) * 100.0);
                                nd.set("end", a.max(b) * 100.0);
                                changed = true;
                            }
                        }
                        if wr.double_clicked() {
                            nd.set("start", 0.0);
                            nd.set("end", 100.0);
                            changed = true;
                        }
                    }
                    let secs = data.seconds() as f32;
                    self.hint(&wr, "Sample", &format!("Plays {:.2} s to {:.2} s of {:.2} s. Drag across the waveform to pick the part that plays; double-click for all of it. Turn Loop on to loop between the yellow brackets.", st * secs, en * secs, secs));
                } else if let Some(a) = d.sample.as_ref().filter(|a| !a.path.is_empty()) {
                    // a sample whose file wasn't found: named, so it can be found again
                    crate::missing::draw_missing_audio(&p, sr.shrink(2.0), &a.path);
                } else {
                    p.text(sr.center() - vec2(0.0, 12.0), Align2::CENTER_CENTER, "Drop a sample", tiny(), DIM());
                }
                let lr = Rect::from_center_size(pos2(sr.right() - 48.0, sr.bottom() + 13.0), vec2(90.0, 18.0));
                let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(lr));
                if lui.button("Load WAV...").clicked() {
                    self.ask_device_sample(d.uid, crate::model::AUDIO_EXTS);
                }
            }
        }
        if changed {
            if let Some(t) = self.song.track_mut(tr).filter(|t| di < t.devices.len()) {
                // (a device taken out of a rack or a kit, or replaced there: its lanes, envelopes
                // and the modulators aimed at it go too, as one of the track's own - #721)
                let now = crate::model::device_uids_deep(&nd);
                let gone: Vec<u64> = crate::model::device_uids_deep(&t.devices[di]).into_iter().filter(|u| !now.contains(u)).collect();
                t.devices[di] = nd;
                if !gone.is_empty() {
                    crate::model::forget_devices(t, &gone);
                }
            }
            self.changed();
        }
        out
    }

    // ------------------------------------------------------------ clip editor

    fn clip_view(&mut self, ui: &mut egui::Ui) {
        let Some(sel) = self.sel.clip() else {
            // like the original: one centred line
            ui.painter().text(ui.max_rect().center(), Align2::CENTER_CENTER, "No clip selected.", egui::FontId::proportional(12.5), crate::theme::g(176));
            return;
        };
        let Some(clip) = self.clip_ref(sel).cloned() else {
            ui.painter().text(ui.max_rect().center(), Align2::CENTER_CENTER, "No clip selected.", egui::FontId::proportional(12.5), crate::theme::g(176));
            return;
        };
        if self.sel.editor() != Some(sel) {
            self.sel.set_editor(Some(sel));
            self.pr_fold_h = None;
            self.sel.notes_mut().clear();
            self.pr_scroll = 0.0;
            self.pr_zoom = 1.0;
            if self.pr_fold == 2 {
                let ks = self.song.key_scale(); // (the key and scale only: not a copy of the whole Set)
                let n = scale_fold_pitches(&clip, |p| ks.has(p)).len();
                self.pr_top = if n == 0 { 78.0 } else { (n - 1) as f32 };
            } else if self.pr_fold == 1 {
                let n = clip_pitches(&clip).len();
                self.pr_top = if n == 0 { 78.0 } else { (n - 1) as f32 };
            } else {
                let top = clip.notes.iter().map(|n| n.pitch).max().map(|p| p as f32 + 4.0).unwrap_or(78.0);
                self.pr_top = top.clamp(20.0, 127.0);
            }
        }
        let mut nc = clip;
        let mut changed = false;
        // the left panel (Clip, Launch, Pitch & Time, Transform), then the editor with its top bar
        let full = ui.max_rect();
        // the clip panel: one column, or more when dragged wider by its right edge (it snaps to
        // whole columns, and leaves the editor at least a third of the width)
        let cols = ((self.prefs.clip_panel_w / crate::clippanel::CLIP_COL_W).round().max(1.0)).min(((full.width() * 0.66) / crate::clippanel::CLIP_COL_W).floor().max(1.0));
        let panel = Rect::from_min_max(full.min, pos2(full.left() + cols * crate::clippanel::CLIP_COL_W, full.bottom()));
        let edge = Rect::from_center_size(pos2(panel.right() + 2.0, panel.center().y), vec2(6.0, panel.height()));
        let d = self.splitter(ui, "clippanel_w", edge, true);
        if d != 0.0 {
            self.prefs.clip_panel_w = (self.prefs.clip_panel_w + d).clamp(crate::clippanel::CLIP_COL_W, crate::clippanel::CLIP_COL_W * 5.0);
            self.prefs_dirty = true;
        }
        self.clip_panel(ui, panel, &mut nc, &mut changed);
        let area = Rect::from_min_max(pos2(panel.right() + 4.0, full.top()), full.max);
        let tb = Rect::from_min_size(area.min, vec2(area.width(), 22.0));
        self.clip_toolbar(ui, tb, &nc);
        let notes_tab = nc.audio.is_none() && self.clip_tab == 0;
        let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - 22.0), area.max);
        let editor = Rect::from_min_max(pos2(area.left(), tb.bottom() + 2.0), pos2(area.right(), if notes_tab { foot.top() - 2.0 } else { area.bottom() }));
        if notes_tab {
            self.velocity_bar(ui, foot, &mut nc, &mut changed);
        }
        if self.clip_tab == 1 {
            // Envelopes: the clip's own envelopes (audio and MIDI clips alike)
            if self.clip_envelopes(ui, editor, &mut nc, sel) {
                changed = true;
            }
        } else if nc.audio.is_none() && self.clip_tab != 0 {
            // MPE: each note's pitch, slide and pressure
            if self.mpe_editor(ui, editor, &mut nc) {
                changed = true;
            }
        } else if nc.audio.is_some() {
            if self.audio_editor(ui, editor, &mut nc, sel) {
                changed = true;
            }
        } else if self.piano_roll(ui, editor, &mut nc, sel) {
            changed = true;
        }
        if changed {
            if let Some(dst) = self.clip_mut(sel) {
                *dst = nc;
            }
            self.changed();
        }
    }

    /// The Envelopes tab: a Device chooser (Mixer or one of the track's devices) and a Control
    /// chooser above the clip's timeline, and the chosen control's line drawn over the clip
    /// (its notes or waveform faintly behind). Click to add a point, drag one to move it,
    /// double-click it to take it away; right-click for Clear Envelope. The line loops with the clip.
    /// Whether the clip's envelopes changed: decided by what they are now, not by the gesture
    /// (a click on a point, a bend that didn't move, a drag back to where it was is no change and
    /// no undo step - #982, as #541). Everything the editor changes is `nc.envelopes`.
    fn clip_envelopes(&mut self, ui: &mut egui::Ui, r: Rect, nc: &mut Clip, sel: ClipSel) -> bool {
        let before = nc.envelopes.clone();
        let _ = self.clip_envelopes_edit(ui, r, nc, sel);
        nc.envelopes != before
    }

    /// The Envelopes tab itself (`clip_envelopes`).
    fn clip_envelopes_edit(&mut self, ui: &mut egui::Ui, r: Rect, nc: &mut Clip, sel: ClipSel) -> bool {
        let ti = match sel {
            ClipSel::Slot(t, _) | ClipSel::Arr(t, _) => t,
        };
        let Some(t) = self.song.tracks.get(ti).cloned() else { return false };
        let mut changed = false;
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, crate::theme::g(34));
        // the two choosers
        let bar_r = Rect::from_min_size(r.min, vec2(r.width(), 24.0));
        p.rect_filled(bar_r, 0.0, crate::theme::g(42));
        // (a control this clip can't have - another track's device, an audio clip's Transposition
        // on a MIDI clip, a send that isn't there - goes back to Clip Volume: picked on one clip,
        // it carried over to the next and its envelope worked on nothing - #679)
        let fits = match self.clip_env_target {
            AutoTarget::Device { dev, .. } => t.device_deep(dev).is_some(),
            AutoTarget::Transpose | AutoTarget::SampleOffset => nc.audio.is_some(),
            AutoTarget::Send(i) => i < t.sends.len(),
            _ => true,
        };
        if !fits {
            self.clip_env_target = AutoTarget::Volume;
        }
        let target = self.clip_env_target;
        let dev_of = |tg: AutoTarget| match tg {
            AutoTarget::Device { dev, .. } => Some(dev),
            _ => None,
        };
        let dev_name = dev_of(target).and_then(|u| t.device_deep(u)).map(|d| d.display_name()).unwrap_or_else(|| "Mixer".into());
        let ctl_name = match target {
            AutoTarget::Volume => "Clip Volume".to_string(),
            other => other.name(&t),
        };
        let ctl_name = ctl_name.split_once(": ").map(|(_, b)| b.to_string()).unwrap_or(ctl_name);
        let c1 = Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 4.0), vec2(150.0, 16.0));
        let c2 = Rect::from_min_size(pos2(c1.right() + 6.0, c1.top()), vec2(170.0, 16.0));
        for (cr, text) in [(c1, &dev_name), (c2, &ctl_name)] {
            p.rect_filled(cr, crate::theme::rr(2.0), crate::theme::g(28));
            p.with_clip_rect(cr.shrink(1.0)).text(pos2(cr.left() + 6.0, cr.center().y), Align2::LEFT_CENTER, text, egui::FontId::proportional(12.0), TEXT());
            let c = pos2(cr.right() - 8.0, cr.center().y);
            crate::widgets::chevron(&p, c, TEXT(), 1.3);
        }
        let r1 = crate::craftpress::press_sense(ui, Id::new("cenv_dev"), c1, "Device Chooser", Sense::CLICK);
        egui::Popup::menu(&r1).style(crate::menus::themed_popup).show(|ui| {
            if ui.selectable_label(dev_of(target).is_none(), "Mixer").clicked() {
                self.clip_env_target = AutoTarget::Volume;
                ui.close();
            }
            // (those in racks too, which the engine plays envelopes on - #1380)
            for d in &t.devices {
                d.each_named("", &mut |d, name| {
                    if d.info().is_some_and(|i| !i.params.is_empty()) && ui.selectable_label(dev_of(target) == Some(d.uid), name).clicked() {
                        self.clip_env_target = AutoTarget::Device { dev: d.uid, param: 0 };
                        ui.close();
                    }
                });
            }
        });
        self.hint(&r1, "Device Chooser", "Picks what the envelope works on: the Mixer (clip volume, pan, sends) or one of the track's devices.");
        let r2 = crate::craftpress::press_sense(ui, Id::new("cenv_ctl"), c2, "Control Chooser", Sense::CLICK);
        egui::Popup::menu(&r2).style(crate::menus::themed_popup).show(|ui| {
            let mut choices: Vec<(AutoTarget, String)> = vec![];
            match dev_of(target) {
                None => {
                    choices.push((AutoTarget::Volume, "Clip Volume".into()));
                    // an audio clip's pitch over time (+-48 semitones, added to Transpose)
                    if nc.audio.is_some() {
                        choices.push((AutoTarget::Transpose, "Transposition".into()));
                        choices.push((AutoTarget::SampleOffset, "Sample Offset".into()));
                    }
                    choices.push((AutoTarget::Pan, "Track Panning".into()));
                    for i in 0..t.sends.len() {
                        choices.push((AutoTarget::Send(i), format!("Send {}", crate::model::return_letter(i))));
                    }
                }
                Some(u) => {
                    if let Some(info) = t.device_deep(u).and_then(|d| d.info()) {
                        for (pi, pinfo) in mappable_controls(info.params) {
                            choices.push((AutoTarget::Device { dev: u, param: pi }, pinfo.name.to_string()));
                        }
                    }
                }
            }
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (tg, name) in choices {
                    let has = nc.envelopes.iter().any(|l| l.target == tg);
                    let label = if has { format!("{name}  \u{25CF}") } else { name };
                    if ui.selectable_label(tg == target, label).clicked() {
                        self.clip_env_target = tg;
                        ui.close();
                    }
                }
            });
        });
        self.hint(&r2, "Control Chooser", "Picks the control whose envelope is shown; a dot marks controls that already have one in this clip.");
        // Clear Envelope button
        let has_lane = nc.envelopes.iter().any(|l| l.target == target);
        let clr = Rect::from_min_size(pos2(c2.right() + 10.0, c1.top()), vec2(96.0, 16.0));
        let cresp = crate::craftpress::press_sense(ui, Id::new("cenv_clear"), clr, "Clear Envelope", Sense::CLICK);
        let cfill = crate::theme::g(if has_lane && cresp.hovered() { 70 } else { 52 });
        p.rect_filled(clr, crate::theme::rr(2.0), cfill);
        p.text(clr.center(), Align2::CENTER_CENTER, "Clear Envelope", egui::FontId::proportional(11.5), if has_lane { crate::theme::ink(TEXT(), cfill) } else { crate::theme::ink_dim(crate::theme::g(110), cfill) });
        if cresp.clicked() && has_lane {
            nc.envelopes.retain(|l| l.target != target);
            changed = true;
        }
        self.hint(&cresp, "Clear Envelope", "Takes this control's envelope out of the clip.");
        // Linked / Unlinked: an unlinked envelope loops over its own length, from when the clip
        // started, whatever the clip's own loop does
        let li0 = nc.envelopes.iter().position(|l| l.target == target);
        let unl = li0.map(|i| nc.envelopes[i].unlinked).unwrap_or(0.0);
        let lk = Rect::from_min_size(pos2(clr.right() + 10.0, c1.top()), vec2(72.0, 16.0));
        let lresp = crate::craftpress::press_sense(ui, Id::new("cenv_link"), lk, "Linked / Unlinked", Sense::CLICK);
        let lfill = if unl > 0.0 { crate::widgets::ACCENT() } else { crate::theme::g(if lresp.hovered() && li0.is_some() { 70 } else { 52 }) };
        p.rect_filled(lk, crate::theme::rr(2.0), lfill);
        let ltxt = if unl > 0.0 { crate::theme::btn_text(lfill) } else if li0.is_some() { crate::theme::ink(TEXT(), lfill) } else { crate::theme::ink_dim(crate::theme::g(110), lfill) };
        p.text(lk.center(), Align2::CENTER_CENTER, if unl > 0.0 { "Unlinked" } else { "Linked" }, egui::FontId::proportional(11.5), ltxt);
        if lresp.clicked()
            && let Some(i) = li0 {
                nc.envelopes[i].unlinked = if unl > 0.0 { 0.0 } else { nc.length.max(0.25) };
                changed = true;
            }
        self.hint(&lresp, "Linked / Unlinked", "Linked, the envelope follows the clip's position and loop. Unlinked (lit), it runs from when the clip started and loops over its own length - drag the length beside it.");
        if unl > 0.0 {
            let lr = Rect::from_min_size(pos2(lk.right() + 6.0, c1.top()), vec2(80.0, 16.0));
            let rr = ui.interact(lr, Id::new("cenv_ulen"), Sense::click_and_drag());
            p.rect_filled(lr, crate::theme::rr(2.0), crate::theme::g(28));
            let bar = self.song.bar_len();
            p.text(lr.center(), Align2::CENTER_CENTER, format!("{} bars {} beats", (unl / bar).floor() as i64, (unl - (unl / bar).floor() * bar).round() as i64), egui::FontId::proportional(11.0), TEXT());
            let steps = crate::widgets::drag_step_count(ui, &rr, Id::new("cenv_ulen_acc"), rr.drag_delta().y, 6.0);
            if steps != 0
                && let Some(i) = li0 {
                    nc.envelopes[i].unlinked = (unl + steps as f64).clamp(1.0, 256.0);
                    changed = true;
                }
            if rr.double_clicked()
                && let Some(i) = li0 {
                    nc.envelopes[i].unlinked = nc.length.max(0.25);
                    changed = true;
                }
            self.hint(&rr, "Envelope Length", "How long the unlinked envelope is before it loops: drag up or down by beats; double-click for the clip's length.");
        }

        // the timeline: one clip length across (an unlinked envelope: its own length)
        let area = Rect::from_min_max(pos2(r.left() + 8.0, bar_r.bottom() + 18.0), pos2(r.right() - 8.0, r.bottom() - 10.0));
        if area.width() < 20.0 || area.height() < 20.0 {
            return changed;
        }
        let len = if unl > 0.0 { unl } else { nc.length.max(0.25) };
        let b2x = |b: f64| area.left() + (b / len) as f32 * area.width();
        let x2b = |x: f32| ((x - area.left()) / area.width()) as f64 * len;
        let v2y = |v: f32| area.bottom() - v.clamp(0.0, 1.0) * area.height();
        let y2v = |y: f32| ((area.bottom() - y) / area.height()).clamp(0.0, 1.0);
        p.rect_filled(area, 0.0, crate::theme::g(30));
        // grid: beats and bars, with bar numbers above
        let bar = self.shown_bar_len(nc);
        // (counted, not summed - a step too small for a huge length never ends - and at most
        // one line per two pixels: beats, or bars when beats would be closer)
        let step = if len > (area.width() / 2.0) as f64 { bar.max(1.0) } else { 1.0 };
        let lines = (len / step).floor().max(0.0) as usize;
        let every = (lines / (area.width() / 2.0).max(1.0) as usize).max(1);
        for k in (0..=lines).step_by(every) {
            let b = k as f64 * step;
            let x = b2x(b);
            let is_bar = (b / bar - (b / bar).round()).abs() < 1e-9;
            p.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.0, crate::theme::g(if is_bar { 62 } else { 42 })));
            if is_bar {
                p.text(pos2(x + 3.0, area.top() - 9.0), Align2::LEFT_CENTER, format!("{}", (b / bar).round() as i64 + 1), egui::FontId::proportional(11.0), crate::theme::g(150));
            }
        }
        // the clip's notes or waveform, faint
        crate::arrange::draw_clip_body(&p, area.shrink2(vec2(0.0, 6.0)), nc, len, self.song.tempo, Color32::from_rgba_unmultiplied(200, 200, 210, 40));
        // the line
        let col = rgb(t.color);
        let li = nc.envelopes.iter().position(|l| l.target == target);
        let base_v = match target {
            AutoTarget::Volume => 1.0,
            other => other.current_norm(&t).unwrap_or(0.5),
        };
        let pts: Vec<AutoPoint> = li.map(|i| nc.envelopes[i].points.clone()).unwrap_or_default();
        if pts.is_empty() {
            // no envelope yet: the control's own value as a dashed line
            let y = v2y(base_v);
            let mut x = area.left();
            while x < area.right() {
                p.line_segment([pos2(x, y), pos2((x + 6.0).min(area.right()), y)], Stroke::new(1.2, shade(col, 0.8)));
                x += 11.0;
            }
            p.text(pos2(area.center().x, area.top() + 14.0), Align2::CENTER_CENTER, "Click to draw an envelope for this control", egui::FontId::proportional(12.0), crate::theme::g(150));
        } else {
            let mut line: Vec<egui::Pos2> = vec![pos2(area.left(), v2y(pts[0].value))];
            // (a bent segment through steps along its curve)
            for (k, q) in pts.iter().enumerate() {
                line.push(pos2(b2x(q.beat), v2y(q.value)));
                if let Some(nx) = pts.get(k + 1)
                    && q.curve.abs() > 1e-4 {
                        for s in 1..16 {
                            let t = s as f64 / 16.0;
                            let v = q.value + (nx.value - q.value) * crate::model::curved(t, q.curve) as f32;
                            line.push(pos2(b2x(q.beat + (nx.beat - q.beat) * t), v2y(v)));
                        }
                    }
            }
            line.push(pos2(area.right(), v2y(pts[pts.len() - 1].value)));
            p.add(egui::Shape::line(line, Stroke::new(1.8, col)));
            for q in &pts {
                p.circle_filled(pos2(b2x(q.beat), v2y(q.value)), 3.5, col);
                p.circle_stroke(pos2(b2x(q.beat), v2y(q.value)), 3.5, Stroke::new(1.0, crate::theme::g(20)));
            }
        }
        // the playhead
        // (an unlinked envelope's own: it loops by itself from when the clip started, as the
        // engine plays it - #1145)
        let ph = if unl > 0.0 { self.clip_elapsed(sel).map(|el| el.rem_euclid(unl)) } else { self.clip_playhead(sel, len) };
        if let Some(ph) = ph {
            let x = b2x(ph);
            p.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.0, crate::theme::g(255)));
        }
        let resp = ui.interact(area, Id::new("cenv_area"), Sense::click_and_drag());
        let grid = self.pr_grid.max(1.0 / 32.0);
        let snap = |b: f64| ((b / grid).round() * grid).clamp(0.0, len);
        let near = |pos: egui::Pos2| pts.iter().position(|q| (pos2(b2x(q.beat), v2y(q.value)) - pos).length() < 7.0);
        let drag_id = Id::new("cenv_drag");
        // Alt+drag between two points bends the line into a curve; Alt+double-click straightens it
        let alt = ui.input(|i| i.modifiers.alt);
        let seg_at = |x: f32| -> Option<usize> {
            let b = x2b(x);
            pts.windows(2).position(|w| b >= w[0].beat && b < w[1].beat)
        };
        let curve_id = Id::new("cenv_curve");
        if let Some(pos) = resp.hover_pos() {
            ui.ctx().set_cursor_icon(if near(pos).is_some() {
                if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab }
            } else if alt && li.is_some() {
                egui::CursorIcon::ResizeVertical
            } else {
                egui::CursorIcon::Crosshair
            });
        }
        let alt_edit = alt && li.is_some();
        // a drag stays what it was when it began: bending a line, or moving a point - with Alt let
        // go first, the point dragged last, somewhere else, jumped to the pointer (#1144)
        // (what is under the press, not where a quick flick has taken the pointer - #1558)
        let pressed = ui.input(|i| i.pointer.press_origin()).filter(|_| resp.drag_started()).or(resp.interact_pointer_pos());
        if resp.drag_started() {
            let seg = pressed.filter(|_| alt_edit).map(|pos| seg_at(pos.x));
            ui.ctx().data_mut(|d| match seg {
                Some(k) => {
                    d.insert_temp(curve_id, k);
                    d.remove::<usize>(drag_id);
                }
                None => d.remove::<Option<usize>>(curve_id),
            });
        }
        let bending = ui.ctx().data(|d| d.get_temp::<Option<usize>>(curve_id));
        if resp.dragged()
            && let (Some(i), Some(Some(k))) = (li, bending)
                && k + 1 < nc.envelopes[i].points.len() {
                    let ps = &mut nc.envelopes[i].points;
                    let rising = ps[k + 1].value >= ps[k].value;
                    let d = resp.drag_delta().y / 80.0 * if rising { 1.0 } else { -1.0 };
                    ps[k].curve = (ps[k].curve + d).clamp(-1.0, 1.0);
                    changed = true;
                }
        if alt_edit
            && resp.double_clicked()
                && let (Some(i), Some(pos)) = (li, resp.interact_pointer_pos())
                    && let Some(k) = seg_at(pos.x)
                        && let Some(q) = nc.envelopes[i].points.get_mut(k) {
                            q.curve = 0.0;
                            changed = true;
                        }
        // the value under the pointer
        if let Some(pos) = resp.hover_pos() {
            let v = y2v(pos.y);
            let shown = match target {
                AutoTarget::Volume => format!("{:.0} %", v * 100.0),
                other => other.denorm(&t, v).map(|x| format!("{x:.2}")).unwrap_or_else(|| format!("{:.0} %", v * 100.0)),
            };
            p.text(pos + vec2(10.0, -10.0), Align2::LEFT_BOTTOM, shown, egui::FontId::proportional(11.0), TEXT());
        }
        if alt_edit || bending.is_some() {
            // (bending, above: no point is added or moved)
        } else if resp.double_clicked() {
            if let (Some(pos), Some(i)) = (resp.interact_pointer_pos(), li)
                && let Some(k) = near(pos) {
                    nc.envelopes[i].points.remove(k);
                    if nc.envelopes[i].points.is_empty() {
                        nc.envelopes.remove(i);
                    }
                    changed = true;
                }
        } else if (resp.drag_started() || resp.clicked())
            && let Some(pos) = pressed {
                let i = match nc.envelopes.iter().position(|l| l.target == target) {
                    Some(i) => i,
                    None => {
                        nc.envelopes.push(AutoLane { target, points: vec![], unlinked: 0.0 });
                        nc.envelopes.len() - 1
                    }
                };
                let k = match near(pos) {
                    Some(k) => k,
                    None => {
                        // a new point (a first one also pins the start at the control's value)
                        let (nb, nv) = (snap(x2b(pos.x)), y2v(pos.y));
                        let ps = &mut nc.envelopes[i].points;
                        if ps.is_empty() && nb > 0.0 {
                            ps.push(AutoPoint { beat: 0.0, value: base_v, curve: 0.0 });
                        }
                        ps.push(AutoPoint { beat: nb, value: nv, curve: 0.0 });
                        ps.sort_by(|a, b| a.beat.total_cmp(&b.beat));
                        ps.iter().position(|q| (q.beat - nb).abs() < 1e-9 && (q.value - nv).abs() < 1e-6).unwrap_or(0)
                    }
                };
                ui.ctx().data_mut(|d| d.insert_temp(drag_id, k));
                changed = true;
            }
        if resp.dragged() && bending.is_none() {
            let k = ui.ctx().data(|d| d.get_temp::<usize>(drag_id));
            let i = nc.envelopes.iter().position(|l| l.target == target);
            if let (Some(pos), Some(k), Some(i)) = (resp.interact_pointer_pos(), k, i) {
                let fine = ui.input(|inp| inp.modifiers.shift);
                let ps = &mut nc.envelopes[i].points;
                if k < ps.len() {
                    // a point stays between its neighbours
                    let lo = if k > 0 { ps[k - 1].beat } else { 0.0 };
                    let hi = if k + 1 < ps.len() { ps[k + 1].beat } else { len };
                    // (`max`/`min`, not `clamp`: neighbours out of order - a point past a shortened
                    // envelope's end - can't panic)
                    let b = if fine { x2b(pos.x) } else { snap(x2b(pos.x)) };
                    ps[k].beat = b.max(lo).min(hi.max(lo));
                    ps[k].value = y2v(pos.y);
                    changed = true;
                }
            }
        }
        if resp.drag_stopped() {
            ui.ctx().data_mut(|d| {
                d.remove::<Option<usize>>(curve_id);
                d.remove::<usize>(drag_id);
            });
        }
        egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
            if crate::menus::ctx_item(ui, "Clear Envelope", "", li.is_some()) {
                nc.envelopes.retain(|l| l.target != target);
                changed = true;
            }
            if crate::menus::ctx_item(ui, "Clear All Envelopes", "", !nc.envelopes.is_empty()) {
                nc.envelopes.clear();
                changed = true;
            }
        });
        self.hint(&resp, "Clip Envelope", "Click to add a point, drag a point to move it (Shift: off the grid), double-click a point to take it away. Alt+drag between two points bends the line into a curve; Alt+double-click straightens it. The envelope loops with the clip; Clip Volume is a share of the track's volume.");
        changed
    }

    /// Where the selected clip is playing now, in clip-local beats.
    pub(crate) fn clip_playhead(&self, sel: ClipSel, len: f64) -> Option<f64> {
        if !self.rv.playing {
            // stopped: a session clip kept ready for the next Play shows its playhead back at
            // the clip's start (where it will begin)
            if let ClipSel::Slot(t, s) = sel {
                let uid = self.song.tracks.get(t)?.uid;
                if self.rv.tracks.get(&uid)?.resume == Some(s) {
                    return Some(0.0);
                }
            }
            return None;
        }
        let el = self.clip_elapsed(sel)?;
        self.clip_ref(sel).map(|c| crate::model::clip_pos(c, el).min(len.max(0.25)))
    }

    /// How long the selected clip has played since it started (from its beginning, for a piece
    /// in the Arrangement), in beats: the engine's own count (`engine::clip_env_at`).
    fn clip_elapsed(&self, sel: ClipSel) -> Option<f64> {
        if !self.rv.playing {
            return None;
        }
        match sel {
            ClipSel::Slot(t, s) => {
                let uid = self.song.tracks.get(t)?.uid;
                let ps = self.rv.tracks.get(&uid)?.playing?;
                (ps.slot == s).then(|| (self.rv.clock - ps.origin).max(0.0))
            }
            ClipSel::Arr(t, i) => {
                let tr = self.song.tracks.get(t)?;
                if self.rv.tracks.get(&tr.uid).map(|v| v.arr_off).unwrap_or(false) {
                    return None;
                }
                let a = tr.arrangement.get(i)?;
                (self.rv.beat >= a.start && self.rv.beat < a.start + a.len).then_some(self.rv.beat - a.start + a.offset)
            }
        }
    }

    /// The rows a drum track's instrument names: a drum kit's filled pads (by their samples'
    /// names) or the drum synth's sounds. Empty for other tracks.
    pub fn drum_names(&self, ti: usize) -> Vec<(u8, String)> {
        let Some(t) = self.song.tracks.get(ti) else { return vec![] };
        for d in &t.devices {
            if d.kind == "drum_kit" {
                return (0..crate::fx::KIT_PADS)
                    .filter_map(|i| d.pads.get(i).and_then(|p| p.as_ref()).map(|a| (crate::fx::KIT_BASE_NOTE + i as u8, std::path::Path::new(&a.path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())))
                    .collect();
            }
            if d.kind == "drum_synth" {
                return DRUM_SYNTH_NOTES.iter().map(|(p, n)| (*p, n.to_string())).collect();
            }
        }
        vec![]
    }

    /// The audio clip's waveform with its warp markers: double-click the waveform to add a
    /// marker (it pins the audio playing there), drag a marker sideways to move that moment of
    /// the audio to another beat, double-click a marker to remove it. Returns true when the
    /// clip changed.
    fn audio_editor(&mut self, ui: &mut egui::Ui, r: Rect, clip: &mut Clip, sel: ClipSel) -> bool {
        let mut changed = false;
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, crate::theme::g(30));
        let len = clip.length.max(0.25);
        let tempo = self.song.tempo;
        crate::arrange::draw_clip_body(&p, r.shrink2(vec2(0.0, 10.0)), clip, len, tempo, mix(rgb(clip.color), Color32::WHITE, 0.2));
        let b2x = |b: f64| r.left() + (b / len) as f32 * r.width();
        let x2b = |x: f32| ((x - r.left()) / r.width()) as f64 * len;
        if clip.warp {
            // (put in before the markers, which lie on top of it: after them it took their
            // double-clicks, and a second marker came instead of the one going - #1143)
            let bg = crate::craftpress::press_sense(ui, Id::new("warp_bg"), r, "Audio Clip", Sense::click());
            // the markers: a yellow tab along the top and a line through the waveform
            let marker_col = Color32::from_rgb(236, 200, 60);
            let mut grabbed: Option<(usize, egui::Response)> = None;
            for (k, m) in clip.warp_markers.clone().iter().enumerate() {
                let x = b2x(m[0]);
                p.line_segment([pos2(x, r.top() + 10.0), pos2(x, r.bottom())], Stroke::new(1.0, shade(marker_col, 0.8)));
                let tab = Rect::from_center_size(pos2(x, r.top() + 5.0), vec2(9.0, 10.0));
                p.add(egui::Shape::convex_polygon(vec![tab.left_top(), tab.right_top(), pos2(tab.right(), tab.bottom() - 3.0), pos2(x, tab.bottom()), pos2(tab.left(), tab.bottom() - 3.0)], marker_col, Stroke::NONE));
                let hit = Rect::from_center_size(pos2(x, r.center().y), vec2(9.0, r.height()));
                let resp = ui.interact(hit, Id::new(("warpmk", k)), Sense::click_and_drag());
                if resp.hovered() || resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                self.hint(&resp, "Warp Marker", &format!("Pins {:.3} s of the audio to beat {:.2}. Drag sideways to move it (Shift: off the grid); double-click to remove it.", m[1], m[0] + 1.0));
                if grabbed.is_none() && (resp.double_clicked() || resp.dragged()) {
                    grabbed = Some((k, resp));
                }
            }
            if let Some((k, resp)) = grabbed {
                if resp.double_clicked() {
                    clip.warp_markers.remove(k);
                    changed = true;
                } else if let Some(pp) = resp.interact_pointer_pos() {
                    let free = ui.input(|i| i.modifiers.shift);
                    let b = x2b(pp.x);
                    let b = if free { b } else { (b * 4.0).round() / 4.0 };
                    let was = clip.warp_markers.clone();
                    crate::model::move_warp_marker(clip, k, b);
                    changed |= clip.warp_markers != was;
                }
            }
            // a double-click elsewhere adds one (on the sixteenth grid unless Shift is held)
            if bg.double_clicked() && !changed
                && let Some(pp) = bg.interact_pointer_pos() {
                    let free = ui.input(|i| i.modifiers.shift);
                    let b = x2b(pp.x).clamp(0.0, len);
                    let b = if free { b } else { (b * 4.0).round() / 4.0 };
                    if !clip.warp_markers.iter().any(|m| (m[0] - b).abs() < 1e-6) {
                        crate::model::add_warp_marker(clip, b, tempo);
                        changed = true;
                    }
                }
            if let Some(pp) = bg.hover_pos() {
                // the tempo of the stretch under the pointer
                let b = x2b(pp.x);
                let ds = crate::model::audio_secs(clip, b + 0.01, tempo) - crate::model::audio_secs(clip, b, tempo);
                let seg_bpm = if ds > 1e-9 { 60.0 * 0.01 / ds } else { 0.0 };
                self.info = Some(("Warp".into(), format!("Beat {:.2}: the audio here plays as if at {seg_bpm:.2} BPM. Double-click to add a warp marker.", b + 1.0)));
            }
        } else {
            let bg = ui.interact(r, Id::new("warp_bg"), Sense::hover());
            self.hint(&bg, "Audio Clip", "Turn Warp on in the clip panel to make the clip follow the Set's tempo and to place warp markers.");
        }
        if let Some(ph) = self.clip_playhead(sel, len) {
            let x = b2x(ph);
            p.line_segment([pos2(x, r.top()), pos2(x, r.bottom())], Stroke::new(1.0, crate::theme::g(255)));
        }
        changed
    }

    /// The note editor's insert mark, in beats, when it was set in the clip with this id: one left
    /// in a longer clip put notes past another clip's end (#1206).
    pub(crate) fn insert_mark(&self, clip: u64) -> Option<f64> {
        self.pr_insert.filter(|m| m.0 == clip).map(|m| m.1)
    }

    /// Applies a vertical zoom to the note editor (row height only), keeping the
    /// lane under the anchor at the same screen position. Rows stay between 5
    /// and 240 px, the range measured from the person's minimum/maximum zoom
    /// screenshots of the original.
    pub fn pr_zoom_v_at(&mut self, f: f32, anchor: egui::Pos2) {
        let Some((grid_r, _len, max_top)) = self.pr_view else { return };
        if self.pr_eff_folded {
            // folded (a drum track's pads, say): the folded rows get their own height
            let (new_h, new_top) = v_zoom_at(self.pr_eff_h, self.pr_top, grid_r.top(), anchor.y, f, max_top);
            self.pr_fold_h = Some(new_h);
            self.pr_top = new_top;
            return;
        }
        let (new_h, new_top) = v_zoom_at(self.pr_row_h, self.pr_top, grid_r.top(), anchor.y, f, max_top);
        self.pr_row_h = new_h;
        self.pr_top = new_top;
        self.prefs.piano_row_h = new_h;
        self.prefs_dirty = true;
    }

    /// Applies a horizontal zoom to the note editor (time only), keeping the
    /// beat under the anchor at the same screen position: the rows grow longer
    /// or shorter, never higher.
    pub fn pr_zoom_h_at(&mut self, f: f32, anchor: egui::Pos2) {
        let Some((grid_r, len, _)) = self.pr_view else { return };
        let (new_z, new_scroll) =
            h_zoom_at(self.pr_zoom, self.pr_scroll, grid_r.left(), grid_r.width() as f64, len, anchor.x, f);
        self.pr_zoom = new_z;
        self.pr_scroll = new_scroll;
    }

    /// The note editor's right-click menu on its empty grid (`grid`: with Paste and Select All)
    /// or on its keys: the fold views.
    fn pr_view_menu(&mut self, ui: &mut egui::Ui, grid: bool) {
        use crate::menus::{ctx_check as check, ctx_item as item};
        let keys = crate::commands::keys;
        if grid {
            if item(ui, "Paste", &keys("edit.paste"), self.clipboard.is_some()) {
                self.after_frame(|a| a.paste());
            }
            if item(ui, "Select All", &keys("edit.select_all"), true) {
                self.after_frame(|a| a.select_all());
            }
            ui.separator();
        }
        if check(ui, self.pr_fold == 1, "Fold", &keys("view.fold_notes")) {
            self.pr_fold = if self.pr_fold == 1 { 0 } else { 1 };
            self.pr_fold_h = None;
        }
        if check(ui, self.pr_fold == 2, "Fold to Scale", &keys("view.fold_scale")) {
            self.pr_fold = if self.pr_fold == 2 { 0 } else { 2 };
            self.pr_fold_h = None;
        }
    }

    /// The note editor. Returns true when notes changed.
    fn piano_roll(&mut self, ui: &mut egui::Ui, r: Rect, clip: &mut Clip, sel: ClipSel) -> bool {
        let mut changed = false;
        let row_h = self.pr_row_h.clamp(5.0, 240.0);
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, crate::theme::g(24));
        // a drum track: its pads (or the drum synth's sounds) name their rows, and the key column
        // is wide enough to read them
        let drum_map = self.drum_names(sel_track(sel));
        let keys_w = if drum_map.is_empty() { KEYS_W } else { 128.0 };
        let keys = Rect::from_min_max(pos2(r.left(), r.top() + PR_HEAD), pos2(r.left() + keys_w, r.bottom() - VEL_H));
        let grid_r = Rect::from_min_max(pos2(keys.right(), r.top() + PR_HEAD), pos2(r.right(), r.bottom() - VEL_H));
        let ruler = Rect::from_min_max(pos2(keys.right(), r.top()), pos2(r.right(), r.top() + 14.0));
        p.rect_filled(ruler, 0.0, crate::theme::g(57));
        // the bar ruler zooms the time like the Arrangement's: drag up or down to zoom in or
        // out around the point grabbed, sideways to scroll (the loop brace and the markers on
        // it are registered later, so they win where they are)
        let rz = ui.interact(ruler, Id::new("pr_beat_ruler"), Sense::click_and_drag());
        if rz.hovered() || rz.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if rz.dragged()
            && let (Some((g, len, _)), Some(origin)) = (self.pr_view, ui.input(|i| i.pointer.press_origin())) {
                let dl = rz.drag_delta();
                if dl.y.abs() > 0.0 {
                    self.pr_zoom_h_at((dl.y * 0.012).exp(), pos2(origin.x, g.center().y));
                }
                if dl.x.abs() > 0.0 {
                    let ppb = g.width() as f64 / (len / self.pr_zoom as f64).max(0.25);
                    self.pr_scroll = (self.pr_scroll as f64 - dl.x as f64 / ppb).max(0.0) as f32;
                }
            }
        self.hint(&rz, "Beat Ruler", "Drag down to zoom in on the time (the columns), up to zoom out, sideways to scroll. The loop brace and the start and end markers on it drag as before.");
        // the strip between the ruler and the notes, and the listen button
        // above the keys: when it is pushed in, the keys you click and the
        // notes you draw are played on the track's instrument
        let strip = Rect::from_min_max(pos2(keys.right(), ruler.bottom()), pos2(r.right(), keys.top()));
        p.rect_filled(strip, 0.0, crate::theme::g(46));
        p.line_segment([pos2(r.left(), keys.top() - 0.5), pos2(r.right(), keys.top() - 0.5)], Stroke::new(1.0, crate::theme::g(30)));
        let lb = Rect::from_center_size(pos2(keys.right() - 15.0, keys.top() - 10.0), vec2(22.0, 15.0));
        let on = self.pr_preview;
        let lresp = crate::widgets::preview_toggle(ui, Id::new("pr_listen"), lb, on);
        if lresp.clicked() {
            self.pr_preview = !on;
        }
        self.hint(
            &lresp,
            "Preview",
            if on { "Listening: the keys you click and the notes you draw are played. Click to edit silently." } else { "Silent: click to hear the keys you click and the notes you draw." },
        );
        let vel_r = Rect::from_min_max(pos2(keys.right(), r.bottom() - VEL_H + 2.0), r.max);
        let len = clip.length.max(0.25);
        let view_beats = (len.max(1.0) / self.pr_zoom as f64).max(0.25);
        let ppb = grid_r.width() as f64 / view_beats;
        // fold: mode 1 shows only the clip's own pitches, mode 2 only the scale's
        let fold_rows: Vec<u8> = match self.pr_fold {
            // a drum track always shows its pads (and any other pitch the clip uses), Fold or not
            _ if !drum_map.is_empty() => {
                let mut ps: Vec<u8> = clip.notes.iter().map(|n| n.pitch).chain(drum_map.iter().map(|(p, _)| *p)).collect();
                ps.sort_unstable();
                ps.dedup();
                ps
            }
            // Fold: the clip's pitches
            1 => clip_pitches(clip),
            2 => {
                let ks = self.song.key_scale(); // (the key and scale only: not a copy of the whole Set)
                scale_fold_pitches(clip, |p| ks.has(p))
            }
            _ => vec![],
        };
        let drum = !drum_map.is_empty();
        let folded = (self.pr_fold != 0 || drum) && !fold_rows.is_empty();
        let max_top = if folded { (fold_rows.len().saturating_sub(1)) as f32 } else { 127.0 };
        // like the original: folded rows that don't fill the editor are stretched to fill it
        // (all of them showing) - until the person zooms, which sets the folded rows' own
        // height (in or out; they then scroll like any rows). The unfolded row height is kept,
        // so unfolding brings it back.
        let fit_h = if folded { grid_r.height() / fold_rows.len() as f32 } else { 0.0 };
        let row_h = if folded && drum {
            // pads: from the top pad down, at most DRUM_ROW_H high and squeezed (down to
            // DRUM_ROW_MIN) when the editor is short; a zoom sets their own height
            let h = self.pr_fold_h.map(|h| h.clamp(5.0, 240.0)).unwrap_or_else(|| drum_row_h(grid_r.height(), fold_rows.len()));
            let lo = (grid_r.height() / h - 1.0).floor().clamp(0.0, max_top);
            if self.pr_top > max_top || (self.pr_fold_h.is_none() && fold_rows.len() as f32 * h <= grid_r.height() + 0.5) {
                self.pr_top = max_top;
            } else if self.pr_top < lo {
                self.pr_top = lo;
            }
            h
        } else if folded {
            match self.pr_fold_h {
                Some(h) => h.clamp(5.0, 240.0),
                None if fit_h > row_h => {
                    self.pr_top = max_top;
                    fit_h.min(240.0)
                }
                None => row_h,
            }
        } else {
            row_h
        };
        self.pr_eff_h = row_h;
        // the lowest row never rises above the grid's bottom edge: the top pitch goes no lower
        // than the rows that fit (a tall editor scrolled down showed an empty black band under
        // C-2, the lowest note)
        let rows_lo = (grid_r.height() / row_h - 1.0).floor().clamp(0.0, max_top);
        if !folded && self.pr_top < rows_lo {
            self.pr_top = rows_lo;
        }
        self.pr_eff_folded = folded;
        // remember the grid so keyboard zoom (+/-) can anchor like the wheel
        self.pr_view = Some((grid_r, len.max(1.0), max_top));
        // wheel: the zoom gesture (Ctrl or Alt + wheel, a pinch) is split by
        // direction, like the original: its vertical step makes the rows higher,
        // its horizontal step (Shift, a tilted wheel or a sideways swipe) makes
        // the rows longer - one axis at a time, never both. Plain wheel scrolls
        // the view. The ticks come from the raw events, so nothing else
        // (smoothed deltas, scroll areas, other panels) can re-interpret the
        // same notch and make the zoom jump back.
        if let Some(hp) = ui.input(|i| i.pointer.hover_pos())
            && ui.rect_contains_pointer(r) {
                let mut v_step = 0.0f32;
                let mut h_step = 0.0f32;
                let mut pinch = 1.0f32;
                ui.input_mut(|i| {
                    let mut consumed = false;
                    i.raw.events.retain(|e| match e {
                        egui::Event::MouseWheel { delta, modifiers, .. }
                            if modifiers.alt || modifiers.ctrl || modifiers.command || modifiers.mac_cmd =>
                        {
                            let (v, h) = split_wheel_zoom(*delta, modifiers.shift);
                            v_step += v;
                            h_step += h;
                            consumed = true;
                            false
                        }
                        egui::Event::Zoom(z) => {
                            pinch *= *z;
                            consumed = true;
                            false
                        }
                        _ => true,
                    });
                    if consumed {
                        // this notch belongs to the zoom alone
                        i.smooth_scroll_delta = egui::Vec2::ZERO;
                    }
                });
                // a touchscreen pinch reports its own factors, per axis
                let mt = ui.input(|i| i.multi_touch().map(|m| m.zoom_delta_2d).unwrap_or(egui::Vec2::splat(1.0)));
                let mut v_done = false;
                let mut h_done = false;
                if (pinch - 1.0).abs() > 1e-4 {
                    // a trackpad pinch has no direction of its own: it acts like
                    // the vertical wheel step and makes the rows higher
                    self.pr_zoom_v_at(pinch, hp);
                    v_done = true;
                }
                if (mt.y - 1.0).abs() > 1e-4 {
                    self.pr_zoom_v_at(mt.y, hp);
                    v_done = true;
                }
                if (mt.x - 1.0).abs() > 1e-4 {
                    self.pr_zoom_h_at(mt.x, hp);
                    h_done = true;
                }
                if v_step.abs() > 1e-3 {
                    self.pr_zoom_v_at((0.10 * v_step).exp(), hp);
                    v_done = true;
                }
                if h_step.abs() > 1e-3 {
                    self.pr_zoom_h_at((0.10 * h_step).exp(), hp);
                    h_done = true;
                }
                if v_done || h_done {
                    if let Some((g, len, _)) = self.pr_view {
                        let ppb_now = g.width() as f64 / ((len / self.pr_zoom as f64).max(0.25));
                        self.status = match (v_done, h_done) {
                            (true, true) => {
                                format!("Clip zoom: {:.0} px per row, {:.0} px per beat", self.pr_row_h, ppb_now)
                            }
                            (true, false) => format!("Clip zoom: {:.0} px per row", self.pr_row_h),
                            _ => format!("Clip zoom: {:.0} px per beat", ppb_now),
                        };
                    }
                } else {
                    // (a wheel turned with Shift comes sideways, by the keys its scroll began with - #1731)
                    let d = ui.input(|i| i.smooth_scroll_delta);
                    self.pr_scroll = (self.pr_scroll - d.x / ppb as f32).max(0.0);
                    self.pr_top = (self.pr_top + d.y / row_h).clamp(rows_lo, max_top);
                }
            }
        // a middle-button drag pans the notes: sideways in time, up and down in pitch
        if let Some(d) = crate::widgets::middle_drag(ui, r) {
            self.pr_scroll = (self.pr_scroll - d.x / ppb as f32).max(0.0);
            self.pr_top = (self.pr_top + d.y / row_h).clamp(rows_lo, max_top);
        }
        let scroll = self.pr_scroll as f64;
        let top = self.pr_top;
        let b2x = |b: f64| grid_r.left() + ((b - scroll) * ppb) as f32;
        let x2b = |x: f32| (x - grid_r.left()) as f64 / ppb + scroll;
        // every row edge lands on a whole screen pixel (on a scaled screen a row's top is
        // often between two pixels), so the grid's rows, the name column, the key squares and
        // the notes all change colour on the very same pixel line
        let ppp = ui.ctx().pixels_per_point();
        let snap = move |y: f32| snap_px(y, ppp);
        let p2y = |pitch: f32| -> f32 {
            if folded {
                match fold_rows.iter().position(|&x| x as f32 == pitch) {
                    Some(i) => snap(grid_r.top() + (top - i as f32) * row_h),
                    None => f32::NAN,
                }
            } else {
                snap(grid_r.top() + (top - pitch) * row_h)
            }
        };
        // a row's bottom edge (the next row's top), on the same pixel grid
        let row_end = |y: f32| -> f32 { snap(y + row_h) };
        let y2p = |y: f32| -> f32 {
            if folded {
                let idx = (top - (y - grid_r.top()) / row_h).ceil().clamp(0.0, fold_rows.len().saturating_sub(1) as f32) as usize;
                fold_rows[idx] as f32
            } else {
                (top - (y - grid_r.top()) / row_h).ceil()
            }
        };
        // rows
        let gp = p.with_clip_rect(grid_r);
        let kp = p.with_clip_rect(keys);
        let rows_draw: Vec<(u8, f32)> = if folded {
            fold_rows.iter().enumerate().map(|(i, &pi)| (pi, snap(grid_r.top() + (top - i as f32) * row_h))).collect()
        } else {
            let lo_pitch = (top - grid_r.height() / row_h).floor().max(0.0) as i32;
            (lo_pitch..=(top.ceil() as i32).min(127)).map(|pi| (pi as u8, p2y(pi as f32))).collect()
        };
        // the keys being played right now (a MIDI keyboard or the computer keyboard) light up
        let played = self.played_pitches();
        for (pitch, y) in rows_draw {
            let y1 = row_end(y);
            let row = Rect::from_min_max(pos2(grid_r.left(), y), pos2(grid_r.right(), y1));
            // the dividing line is the row's own last pixel (not a line straddling two rows)
            let px = 1.0 / ppp;
            let sep = |l: f32, r: f32| Rect::from_min_max(pos2(l, y1 - px), pos2(r, y1));
            let black = is_black(pitch);
            // (a drum track's rows aren't tinted for the scale; they alternate plainly)
            let aware = !drum && self.song.scale_on && self.pr_scale && self.highlight_scale;
            let in_scale = aware && self.song.in_scale(pitch);
            // the scale's rows are tinted purple (the scale-awareness colour)
            let row_col = if in_scale {
                crate::theme::scale_row(crate::theme::g(60))
            } else if aware {
                crate::theme::g(57)
            } else if black {
                crate::theme::g(50)
            } else {
                crate::theme::g(60)
            };
            gp.rect_filled(row, 0.0, row_col);
            gp.rect_filled(sep(grid_r.left(), grid_r.right()), 0.0, crate::theme::g(44));
            let kr = Rect::from_min_max(pos2(keys.left(), y), pos2(keys.right(), y1));
            kp.rect_filled(kr, 0.0, crate::theme::g(40));
            let is_played = played.contains(&pitch);
            let key_col = if is_played {
                ACCENT()
            } else if in_scale {
                crate::theme::scale_key()
            } else if black {
                crate::theme::g(70)
            } else {
                crate::theme::g(134)
            };
            if is_played {
                // and a clear band along its row, to see where it lands among the notes
                let a = ACCENT();
                gp.rect_filled(row, 0.0, Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), 90));
            }
            // the key's square fills its whole row, edge to edge with the grid row beside it
            let strip = Rect::from_min_max(pos2(kr.right() - 30.0, y), pos2(kr.right(), y1));
            kp.rect_filled(strip, 0.0, key_col);
            if is_played {
                // a pressed key stands out in every theme: the whole key column lit, the key in
                // the accent colour with a contrasting edge, pushed in a little like a real key
                let a = ACCENT();
                kp.rect_filled(Rect::from_min_max(kr.min, pos2(strip.left(), y1)), 0.0, Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), 150));
                let edge = crate::theme::btn_text(a);
                kp.rect_filled(strip, 0.0, a);
                kp.rect_stroke(strip.shrink(0.5), 0.0, Stroke::new(1.5, edge), StrokeKind::Inside);
                kp.rect_filled(Rect::from_min_max(pos2(strip.left(), y), pos2(strip.left() + 4.0, y1)), 0.0, edge);
            }
            if let Some((_, name)) = drum_map.iter().find(|(p, _)| *p == pitch) {
                // a pad's row: its sound's name, and the key's square beside it (light for a
                // white key, dark for a black one, as the original draws a drum kit's rows);
                // the name column has a dark line under each pad, as the original's does
                kp.rect_filled(Rect::from_min_max(pos2(kr.left(), y), pos2(kr.right() - 30.0, y1)), 0.0, crate::theme::g(54));
                kp.rect_filled(sep(kr.left(), kr.right() - 30.0), 0.0, crate::theme::g(36));
                kp.with_clip_rect(Rect::from_min_max(kr.min, pos2(kr.right() - 32.0, kr.bottom())).intersect(keys)).text(pos2(kr.left() + 3.0, kr.center().y), Align2::LEFT_CENTER, name, tiny(), crate::theme::g(225));
                // (no note name: the original shows only the pad's name)
            } else if pitch % 12 == 0 || folded {
                kp.text(pos2(kr.left() + 3.0, kr.center().y), Align2::LEFT_CENTER, note_name(pitch), tiny(), crate::theme::g(200));
            }
        }
        // below a drum track's last pad: the original keeps the grid's light shade (the beat
        // lines run on through it) and an empty name column - not a dark gap
        if drum && folded {
            let below = grid_r.top() + (top + 1.0) * row_h;
            if below < grid_r.bottom() {
                gp.rect_filled(Rect::from_min_max(pos2(grid_r.left(), below), grid_r.right_bottom()), 0.0, crate::theme::g(60));
                kp.rect_filled(Rect::from_min_max(pos2(keys.left(), below), keys.right_bottom()), 0.0, crate::theme::g(54));
            }
        }
        // beat lines (the clip's own time signature)
        let bar = self.shown_bar_len(clip);
        let lines = beat_lines(scroll, ppb, grid_r.width() as f64, self.pr_grid, bar);
        for k in 0..lines.count {
            let b = lines.first + k as f64 * lines.step;
            let x = b2x(b);
            let col = if (b / bar).fract().abs() < 1e-9 {
                crate::theme::g(16)
            } else if b.fract().abs() < 1e-9 {
                crate::theme::g(26)
            } else {
                crate::theme::g(36)
            };
            gp.line_segment([pos2(x, grid_r.top()), pos2(x, grid_r.bottom())], Stroke::new(1.0, col));
            if (b / bar).fract().abs() < 1e-9 && ((b / bar).round() as i64).rem_euclid(lines.label_every) == 0 {
                p.with_clip_rect(ruler).text(pos2(x + 2.0, ruler.top() + 6.0), Align2::LEFT_CENTER, format!("{}", (b / bar) as i64 + 1), tiny(), crate::theme::g(200));
            }
        }
        // outside the loop (a clip that doesn't loop: past its End marker)
        let le = b2x(len);
        let pe = if clip.looping { le } else { b2x(crate::model::clip_end(clip)) };
        if pe < grid_r.right() {
            gp.rect_filled(Rect::from_min_max(pos2(pe, grid_r.top()), grid_r.max), 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
            gp.line_segment([pos2(pe, grid_r.top()), pos2(pe, grid_r.bottom())], Stroke::new(1.5, ACCENT()));
        }
        // the loop brace on the ruler: from the loop start to the loop end. Drag its middle to
        // move the loop, either end to set where the loop starts or ends (on the grid; Shift:
        // free); the clip panel's Position and Length follow
        let ls0 = clip.loop_start.clamp(0.0, (len - 0.0625).max(0.0));
        let lbr = Rect::from_min_max(pos2(b2x(ls0), ruler.bottom() - 7.0), pos2(le, ruler.bottom() - 1.0));
        let lb = lbr.intersect(ruler);
        p.rect_filled(lb, 0.0, if clip.looping { rgb(clip.color) } else { crate::theme::g(110) });
        let hs = Rect::from_min_max(pos2(lbr.left() - 3.0, lbr.top() - 3.0), pos2(lbr.left() + 6.0, lbr.bottom())).intersect(ruler);
        let he = Rect::from_min_max(pos2(lbr.right() - 6.0, lbr.top() - 3.0), pos2(lbr.right() + 3.0, lbr.bottom())).intersect(ruler);
        let mid = Rect::from_min_max(pos2(hs.right(), lbr.top() - 3.0), pos2(he.left().max(hs.right()), lbr.bottom())).intersect(ruler);
        for r in [hs, he] {
            if r.width() > 0.0 {
                p.rect_filled(Rect::from_center_size(pos2(r.center().x, lbr.center().y), vec2(3.0, lbr.height() + 2.0)), 0.0, crate::theme::g(220));
            }
        }
        let r_s = ui.interact(hs, Id::new("pr_loop_s"), Sense::DRAG);
        let r_e = ui.interact(he, Id::new("pr_loop_e"), Sense::DRAG);
        let r_m = ui.interact(mid, Id::new("pr_loop_m"), Sense::DRAG);
        if r_s.hovered() || r_e.hovered() || r_s.dragged() || r_e.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        self.hint(&r_s, "Loop Start", "Drag to set where the clip's loop starts (Shift: off the grid).");
        self.hint(&r_e, "Loop End", "Drag to set where the clip's loop ends (Shift: off the grid).");
        self.hint(&r_m, "Loop Brace", "Drag to move the clip's loop, keeping its length.");
        let free = ui.input(|i| i.modifiers.shift);
        let pg = self.pr_grid.max(1.0 / 32.0);
        let snapb = |b: f64| if free { (b * 64.0).round() / 64.0 } else { (b / pg).round() * pg };
        // (a press alone moves none of them, nor the flags below - #1552)
        let grabbed = |r: &egui::Response, at: f64| if r.dragged() { crate::widgets::grabbed(ui, r.id, at, x2b) } else { None };
        if let Some(b) = grabbed(&r_s, ls0) {
            let to = snapb(b).clamp(0.0, clip.length - pg.min(clip.length * 0.5));
            changed |= crate::model::moved(&mut clip.loop_start, to);
        }
        if let Some(b) = grabbed(&r_e, len) {
            let to = snapb(b).max(clip.loop_start + pg.min(1.0));
            changed |= crate::model::moved(&mut clip.length, to);
        }
        if let Some(b) = grabbed(&r_m, clip.loop_start) {
            let span = clip.length - clip.loop_start;
            let ns = snapb(b).max(0.0);
            if crate::model::moved(&mut clip.loop_start, ns) {
                clip.length = ns + span;
                changed = true;
            }
        }
        // the start marker: a small flag on the ruler's upper half showing where launching
        // the clip begins playback; drag it along the ruler
        let st0 = crate::model::clip_start(clip);
        let sx = b2x(st0);
        if sx >= ruler.left() - 1.0 && sx <= ruler.right() {
            let ty = ruler.top() + 1.0;
            let flag = vec![pos2(sx, ty), pos2(sx + 7.0, ty + 4.0), pos2(sx, ty + 8.0)];
            p.with_clip_rect(ruler).add(egui::Shape::convex_polygon(flag, crate::theme::g(220), Stroke::NONE));
            p.with_clip_rect(ruler).line_segment([pos2(sx, ty), pos2(sx, ruler.bottom() - 8.0)], Stroke::new(1.0, crate::theme::g(220)));
            let fr = Rect::from_min_max(pos2(sx - 2.0, ty), pos2(sx + 8.0, ty + 9.0)).intersect(ruler);
            let r_st = ui.interact(fr, Id::new("pr_start_mk"), Sense::DRAG);
            if r_st.hovered() || r_st.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            self.hint(&r_st, "Start Marker", "Where the clip starts playing when it is launched. Drag along the ruler (Shift: off the grid); the clip panel's Start follows.");
            if let Some(b) = grabbed(&r_st, st0) {
                let end = crate::model::clip_end(clip);
                let to = snapb(b).clamp(0.0, (end - pg.min(end * 0.5)).max(0.0));
                changed |= crate::model::moved(&mut clip.start_marker, to);
            }
        }
        // the End marker (Loop off): a flag pointing left where the clip stops playing
        if !clip.looping {
            let ex = b2x(crate::model::clip_end(clip));
            if ex >= ruler.left() && ex <= ruler.right() + 1.0 {
                let ty = ruler.top() + 1.0;
                let flag = vec![pos2(ex, ty), pos2(ex, ty + 8.0), pos2(ex - 7.0, ty + 4.0)];
                p.with_clip_rect(ruler).add(egui::Shape::convex_polygon(flag, crate::theme::g(220), Stroke::NONE));
                p.with_clip_rect(ruler).line_segment([pos2(ex, ty), pos2(ex, ruler.bottom() - 8.0)], Stroke::new(1.0, crate::theme::g(220)));
                let fr = Rect::from_min_max(pos2(ex - 8.0, ty), pos2(ex + 2.0, ty + 9.0)).intersect(ruler);
                let r_en = ui.interact(fr, Id::new("pr_end_mk"), Sense::DRAG);
                if r_en.hovered() || r_en.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                self.hint(&r_en, "End Marker", "Where the clip stops playing while Loop is off. Drag along the ruler (Shift: off the grid); the clip panel's End follows.");
                if let Some(b) = grabbed(&r_en, crate::model::clip_end(clip)) {
                    let to = snapb(b).max(st0 + pg.min(1.0));
                    changed |= crate::model::moved(&mut clip.end_marker, to);
                }
            }
        }

        // background interaction: clicks (and in Draw Mode, drags that paint notes)
        let draw = self.draw_mode;
        let g = self.pr_grid;
        let uid = self.song.tracks.get(sel_track(sel)).map(|t| t.uid);
        let now_t = ui.input(|i| i.time);
        let bresp = ui.interact(grid_r, Id::new("pr_bg"), Sense::click_and_drag());
        // right-click on the empty grid: paste, select all, and the fold views
        if bresp.secondary_clicked() {
            self.pr_focus = true;
        }
        egui::Popup::context_menu(&bresp).style(crate::menus::dark_menu).show(|ui| self.pr_view_menu(ui, true));
        // a row position that survives scrolling: rows counted down from the top row
        let y2row = |y: f32| top - (y - grid_r.top()) / row_h;
        let row2y = |rw: f32| grid_r.top() + (top - rw) * row_h;
        if bresp.clicked() && !draw {
            // a click on empty grid clears the selection and sets the insert mark
            // on the nearest grid line
            self.sel.notes_mut().clear();
            if let Some(pp) = bresp.interact_pointer_pos() {
                self.pr_insert = Some((clip.id, ((x2b(pp.x) / g).round() * g).max(0.0)));
            }
        }
        // pressing on empty grid and dragging draws a selection rectangle; the notes
        // it touches are selected as you go (Shift or Ctrl adds to the selection)
        // (from where the mouse went down, not where a quick flick has taken it - #1823)
        if !draw && bresp.drag_started()
            && let Some(pp) = ui.input(|i| i.pointer.press_origin()).or(bresp.interact_pointer_pos()) {
                let add = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                let base = if add { self.sel.notes().clone() } else { Vec::new() };
                self.pr_marquee = Some((x2b(pp.x), y2row(pp.y), base));
                self.pr_insert = None;
            }
        if let Some((b0, r0, base)) = self.pr_marquee.clone() {
            match ui.input(|i| i.pointer.interact_pos()) {
                Some(pp) if ui.input(|i| i.pointer.primary_down()) => {
                    let a = pos2(b2x(b0), row2y(r0));
                    let rect = Rect::from_two_pos(a, pp);
                    let mut sel = base;
                    for (i, n) in clip.notes.iter().enumerate() {
                        let y = p2y(n.pitch as f32);
                        if y.is_nan() {
                            continue;
                        }
                        let nr = Rect::from_min_max(pos2(b2x(n.start), y), pos2(b2x(n.start + n.len).max(b2x(n.start) + 3.0), y + row_h));
                        if nr.intersects(rect) && !sel.contains(&i) {
                            sel.push(i);
                        }
                    }
                    self.sel.set_notes(sel);
                    let dash = Stroke::new(1.0, crate::theme::g(200));
                    let r2 = rect.intersect(grid_r);
                    let pts = [r2.left_top(), r2.right_top(), r2.right_bottom(), r2.left_bottom(), r2.left_top()];
                    for w in pts.windows(2) {
                        p.extend(egui::Shape::dashed_line(&[w[0], w[1]], dash, 4.0, 3.0));
                    }
                }
                _ => self.pr_marquee = None,
            }
        }
        if bresp.double_clicked() && !draw
            && let Some(pp) = bresp.interact_pointer_pos() {
                // the scale only tints rows: a note goes exactly where it is placed
                let pitch = y2p(pp.y).clamp(0.0, 127.0) as u8;
                let start = (x2b(pp.x) / g).floor() * g;
                // (none on top of one of that pitch in the step: it played doubled - #1818)
                if start >= 0.0 && !note_in_step(&clip.notes, pitch, (start, g), x2b(pp.x), None) {
                    clip.notes.push(Note { pitch, start, len: g, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
                    self.sel.set_notes(vec![clip.notes.len() - 1]);
                    changed = true;
                    if let Some(u) = uid {
                        self.pr_hear(u, pitch, now_t);
                    }
                }
            }
        // Draw Mode: pressing on an empty part of the grid starts painting notes
        if draw && bresp.hovered() && ui.input(|i| i.pointer.primary_pressed()) && !matches!(self.drag, Some(Drag::NoteDraw { .. }))
            && let Some(pp) = ui.input(|i| i.pointer.interact_pos()) {
                let col = (x2b(pp.x) / g).floor() as i64;
                let pitch = y2p(pp.y).clamp(0.0, 127.0) as u8;
                if col >= 0 && note_in_step(&clip.notes, pitch, (col as f64 * g, g), x2b(pp.x), None) {
                    self.drag = Some(Drag::NoteDraw { cols: vec![(col, NO_NOTE)] });
                } else if col >= 0 {
                    clip.notes.push(Note { pitch, start: col as f64 * g, len: g, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
                    let idx = clip.notes.len() - 1;
                    self.sel.set_notes(vec![idx]);
                    self.drag = Some(Drag::NoteDraw { cols: vec![(col, idx)] });
                    changed = true;
                    if let Some(u) = uid {
                        self.pr_hear(u, pitch, now_t);
                    }
                }
            }
        // the octave-label strip left of the keys works like a ruler for pitch, as measured on the
        // person's running copy of the original: a plain magnifier under the pointer; held down
        // the pointer hides, up/down moves the notes with the pointer (about 0.75 rows per pixel:
        // down brings higher notes into view) and left/right zooms the rows (they double or halve
        // about every 22 pixels), both at once when moved diagonally
        let label_col = Rect::from_min_max(keys.min, pos2(keys.right() - 30.0, keys.bottom()));
        let lresp = ui.interact(label_col, Id::new("pr_note_ruler"), Sense::CLICK | Sense::DRAG);
        if lresp.dragged() || lresp.is_pointer_button_down_on() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        } else if let Some(hp) = lresp.hover_pos() {
            crate::widgets::magnifier_cursor(ui.ctx(), hp);
        }
        // the spot grabbed is the origin of the zoom: the pitch under it stays under it while
        // the rows grow or shrink around it, and vertical movement scrolls from there. Every
        // frame works from where the drag began (not from the last frame), so it never jitters.
        let grab_id = Id::new("pr_note_ruler_grab");
        if lresp.drag_started()
            && let (Some(pp), Some((grid, _, _))) = (lresp.interact_pointer_pos(), self.pr_view) {
                // (folded rows - a drum track's pads - start from the height they are drawn at)
                let h0 = if self.pr_eff_folded { self.pr_eff_h } else { self.pr_row_h }.clamp(5.0, 240.0);
                // (pr_top is the pitch at the grid's top edge; pitches fall down the screen)
                let pitch0 = self.pr_top - (pp.y - grid.top()) / h0;
                ui.ctx().data_mut(|d| d.insert_temp(grab_id, (pp, h0, pitch0)));
            }
        if lresp.dragged() {
            let grab: Option<(egui::Pos2, f32, f32)> = ui.ctx().data(|d| d.get_temp(grab_id));
            if let (Some((p0, h0, pitch0)), Some(now), Some((grid, _, max_top))) = (grab, lresp.interact_pointer_pos(), self.pr_view) {
                let dx = now.x - p0.x;
                // rows double (right) or halve (left) about every 22 pixels
                let h = (h0 * 2f32.powf(dx / 22.0)).clamp(5.0, 240.0);
                // like the beat ruler: the pitch grabbed stays exactly under the pointer, so the
                // rows grow or shrink around it and up/down carries it along one to one (down
                // brings higher notes into view). Nothing depends on the row height, so a small
                // wobble of the hand never makes the view jump, however tall the rows are.
                let rows_visible = grid.height() / h;
                let lo = (rows_visible - 1.0).clamp(0.0, max_top);
                if self.pr_eff_folded {
                    self.pr_fold_h = Some(h);
                } else {
                    self.pr_row_h = h;
                    self.prefs.piano_row_h = h;
                    self.prefs_dirty = true;
                }
                self.pr_top = (pitch0 + (now.y - grid.top()) / h).clamp(lo, max_top);
            }
        }
        if lresp.double_clicked() {
            // back to the row height the editor starts with
            // (folded: back to the rows filling the editor)
            if self.pr_eff_folded {
                self.pr_fold_h = None;
            } else {
                let dflt = crate::prefs::Prefs::default().piano_row_h;
                let f = dflt / self.pr_row_h.max(1.0);
                self.pr_zoom_v_at(f, label_col.center());
            }
        }
        self.hint(&lresp, "Note Ruler", "Drag up or down to scroll through the notes; drag left or right to make the rows shorter or taller (both at once when you drag diagonally). Double-click for the usual row height.");
        // keyboard: click to hear
        let keys_play = Rect::from_min_max(pos2(keys.right() - 30.0, keys.top()), keys.max);
        let kresp = ui.interact(keys_play, Id::new("pr_keys"), Sense::CLICK | Sense::DRAG);
        // right-click on the keys: the fold views
        egui::Popup::context_menu(&kresp).style(crate::menus::dark_menu).show(|ui| self.pr_view_menu(ui, false));
        // the key under the pointer lights up (and the one being played lights more), so it is
        // clear the keys can be played: with the listen button in, a click plays that pitch on
        // the track's instrument without putting a note down
        let held_key = self.pr_key.map(|(_, p)| p);
        // (a new press on the keys: nothing of it has sounded yet)
        if kresp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            self.pr_key_heard = false;
        }
        // (a click whose press already sounded while held: the release doesn't play it again)
        let quick_click = kresp.clicked() && held_key.is_none() && !self.pr_key_heard;
        if let Some(hp) = kresp.hover_pos() {
            let pitch = y2p(hp.y).clamp(0.0, 127.0) as u8;
            let y = p2y(pitch as f32);
            if !y.is_nan() {
                let strip = Rect::from_min_max(pos2(keys.right() - 30.0, y + 0.5), pos2(keys.right(), y + row_h - 0.5));
                let lit = if held_key == Some(pitch) { Color32::from_rgba_unmultiplied(255, 255, 255, 120) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 50) };
                kp.rect_filled(strip, 0.0, lit);
            }
        }
        // pressing a key also selects every note of that pitch, like the original (Shift adds
        // them to the notes already selected)
        // (a drag from its first key, a click from wherever it was let go: one whose press had sounded
        // already selected nothing - #1617)
        if (kresp.drag_started() || kresp.clicked())
            && let Some(pp) = ui.input(|i| i.pointer.press_origin()).filter(|_| kresp.drag_started()).or(kresp.interact_pointer_pos()) {
                let pitch = y2p(pp.y).clamp(0.0, 127.0) as u8;
                let of_pitch: Vec<usize> = clip.notes.iter().enumerate().filter(|(_, n)| n.pitch == pitch).map(|(i, _)| i).collect();
                if !ui.input(|i| i.modifiers.shift) {
                    self.sel.notes_mut().clear();
                }
                for i in of_pitch {
                    if !self.sel.notes().contains(&i) {
                        self.sel.notes_mut().push(i);
                    }
                }
            }
        if quick_click {
            // a click too quick to be seen held still plays a short note
            if let (Some(pp), Some(uid)) = (kresp.interact_pointer_pos(), uid) {
                let pitch = y2p(pp.y).clamp(0.0, 127.0) as u8;
                self.pr_hear(uid, pitch, now_t);
            }
        }
        self.hint(&kresp, "Piano Keys", if self.pr_preview { "Click or drag along the keys to hear the pitches on this track's instrument without adding notes." } else { "The listen button above the keys is off, so the keys are silent. Click it to hear them." });
        // (only the main button plays the keys, and only while the window has the focus: the
        // other buttons, or a press held while the window was left, restarted the note every
        // frame once the held-note check let it go)
        let playing_key = kresp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down() && i.focused);
        if playing_key {
            if let (Some(pp), Some(uid)) = (kresp.interact_pointer_pos(), uid) {
                let pitch = y2p(pp.y).clamp(0.0, 127.0) as u8;
                if self.pr_key != Some((uid, pitch)) {
                    let mut rt = self.engine.lock();
                    if let Some((ou, old)) = self.pr_key {
                        rt.live.push(crate::engine::LiveEv { track: ou, on: false, pitch: old, vel: 0, id: 0 });
                    }
                    if self.pr_preview {
                        rt.live.push(crate::engine::LiveEv { track: uid, on: true, pitch, vel: 100, id: 0 });
                    }
                    self.pr_key = Some((uid, pitch));
                    self.pr_key_heard = true;
                }
            }
        } else if let Some((ou, old)) = self.pr_key.take() {
            self.engine.lock().live.push(crate::engine::LiveEv { track: ou, on: false, pitch: old, vel: 0, id: 0 });
        }
        // (a note pressed sounds until the mouse is let go; others for a quarter second: ended in
        // `release_stuck_notes`, whatever is on screen by then)

        // multi-clip editing: the other picked arrangement clips' notes, greyed, where they fall
        // against this clip in the song; a click on one brings its clip into focus
        let mut focus_other: Option<(usize, usize)> = None;
        if let ClipSel::Arr(ft, fi) = sel {
            let focus = self.song.tracks.get(ft).and_then(|t| t.arrangement.get(fi)).map(|a| a.start - a.offset);
            if let (Some(origin), false) = (focus, self.sel.multi().is_empty()) {
                // (a click the empty grid itself got: one on the piano keys, the clip panel, a
                // menu or this clip's own note, over a long grey note, switched clips - #1146)
                let click = bresp.interact_pointer_pos().filter(|_| bresp.clicked());
                for &(ot, oi) in self.sel.multi() {
                    if (ot, oi) == (ft, fi) {
                        continue;
                    }
                    let Some(oa) = self.song.tracks.get(ot).and_then(|t| t.arrangement.get(oi)) else { continue };
                    if oa.clip.is_audio() {
                        continue;
                    }
                    // the other clip's time against this one's (both measured from the song)
                    let shift = (oa.start - oa.offset) - origin;
                    let ghost = shade(rgb(oa.clip.color), 0.45);
                    for n in &oa.clip.notes {
                        if n.start + n.len <= oa.offset || n.start >= oa.offset + oa.len {
                            continue;
                        }
                        let y = p2y(n.pitch as f32);
                        if y.is_nan() {
                            continue;
                        }
                        let b = n.start + shift;
                        let nr = Rect::from_min_max(pos2(b2x(b), y), pos2(b2x(b + n.len).max(b2x(b) + 3.0), row_end(y) - 1.0 / ppp));
                        if !nr.intersects(grid_r) {
                            continue;
                        }
                        gp.rect_filled(nr, crate::theme::rr(1.0), Color32::from_rgba_unmultiplied(ghost.r(), ghost.g(), ghost.b(), 150));
                        gp.rect_stroke(nr, crate::theme::rr(1.0), Stroke::new(1.0, crate::theme::g(110)), StrokeKind::Inside);
                        if click.is_some_and(|c| nr.contains(c)) {
                            focus_other = Some((ot, oi));
                        }
                    }
                }
            }
        }
        if let (Some(o), ClipSel::Arr(ft, fi)) = (focus_other, sel) {
            // the clicked note's clip comes into focus; this one stays picked
            if !self.sel.multi().contains(&(ft, fi)) {
                self.sel.multi_mut().push((ft, fi));
            }
            self.sel.set_clip(Some(ClipSel::Arr(o.0, o.1)));
            self.sel.set_track(crate::model::TrackRef::Track(o.0));
            self.sel.notes_mut().clear();
            return changed;
        }

        // notes: drawn in the clip's colour, named when the rows are tall enough
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let editing = matches!(self.drag, Some(Drag::Note { .. } | Drag::NoteResize { .. } | Drag::NoteStart { .. } | Drag::NoteVel { .. }));
        // 0 = pencil, 1 = left bracket, 2 = right bracket
        let mut cursor: Option<u8> = match self.drag {
            Some(Drag::NoteResize { .. }) => Some(2),
            Some(Drag::NoteStart { .. }) => Some(1),
            _ => None,
        };
        let cc = rgb(clip.color);
        let mut remove: Option<usize> = None;
        for i in 0..clip.notes.len() {
            let n = clip.notes[i];
            let y = p2y(n.pitch as f32);
            if y.is_nan() {
                continue;
            }
            let nr = Rect::from_min_max(pos2(b2x(n.start), y), pos2(b2x(n.start + n.len).max(b2x(n.start) + 3.0), row_end(y) - 1.0 / ppp));
            if !nr.intersects(grid_r) {
                continue;
            }
            let selected = self.sel.notes().contains(&i);
            // (a switched-off note is grey: kept, not played)
            let fill = if n.off { crate::theme::g(105) } else { shade(cc, 0.52 + 0.33 * n.vel as f32 / 127.0) };
            gp.rect_filled(nr, crate::theme::rr(1.0), fill);
            if selected && !editing {
                gp.rect_stroke(nr, crate::theme::rr(1.0), Stroke::new(1.0, NOTE_SEL()), StrokeKind::Inside);
                gp.rect_stroke(nr.shrink(1.0), crate::theme::rr(1.0), Stroke::new(1.0, shade(fill, 0.35)), StrokeKind::Inside);
            } else {
                gp.rect_stroke(nr, crate::theme::rr(1.0), Stroke::new(1.0, shade(fill, 0.4)), StrokeKind::Inside);
            }
            // (a pad's name only fits a full-height pad row: squeezed rows show plain notes)
            if row_h >= if drum { 18.0 } else { 11.0 } && nr.width() >= 22.0 {
                gp.with_clip_rect(nr.intersect(grid_r).shrink(1.0)).text(
                    pos2(nr.left() + 4.0, nr.center().y),
                    Align2::LEFT_CENTER,
                    // on a drum track a note says which pad it plays (like the original's)
                    drum_map.iter().find(|(p, _)| *p == n.pitch).map(|(_, name)| name.clone()).unwrap_or_else(|| note_name(n.pitch)),
                    egui::FontId::proportional((row_h * 0.55).clamp(9.0, 12.0)),
                    crate::theme::on_fill(fill),
                );
            }
            let vis = nr.intersect(grid_r);
            let resp = ui.interact(vis, Id::new(("note", i)), Sense::CLICK | Sense::DRAG);
            // right-click: the note is picked (with the others when it already was), then its
            // menu - what the edit commands do to the picked notes, and switching them off or on
            if resp.secondary_clicked() {
                if !self.sel.notes().contains(&i) {
                    self.sel.set_notes(vec![i]);
                }
                self.pr_focus = true;
            }
            egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
                use crate::menus::ctx_item as item;
                let keys = crate::commands::keys;
                if item(ui, "Cut", &keys("edit.cut"), true) {
                    self.after_frame(|a| a.copy(true));
                }
                if item(ui, "Copy", &keys("edit.copy"), true) {
                    self.after_frame(|a| a.copy(false));
                }
                if item(ui, "Paste", &keys("edit.paste"), self.clipboard.is_some()) {
                    self.after_frame(|a| a.paste());
                }
                if item(ui, "Duplicate", &keys("edit.duplicate"), true) {
                    self.after_frame(|a| a.duplicate_selected());
                }
                if item(ui, "Delete", &keys("edit.delete"), true) {
                    self.after_frame(|a| {
                        a.delete_selected_notes();
                    });
                }
                ui.separator();
                let all_off = self.sel.notes().iter().all(|&k| clip.notes.get(k).is_some_and(|x| x.off));
                if item(ui, if all_off { "Activate Note(s)" } else { "Deactivate Note(s)" }, &keys("notes.toggle_active"), true) {
                    self.after_frame(|a| {
                        a.toggle_notes_active();
                    });
                }
                ui.separator();
                if item(ui, "Quantize", &keys("edit.quantize"), true) {
                    self.after_frame(|a| a.quantize_selected());
                }
                if item(ui, "Select All", &keys("edit.select_all"), true) {
                    self.after_frame(|a| a.select_all());
                }
            });
            // the edges: a few pixels at each end change the note's length
            let wide = nr.width() > 12.0;
            let er = Rect::from_min_max(pos2(nr.right() - if wide { 4.0 } else { 2.0 }, nr.top()), pos2(nr.right() + 3.0, nr.bottom())).intersect(grid_r);
            let eresp = ui.interact(er, Id::new(("note_e", i)), Sense::DRAG);
            let lresp = if wide {
                let lr = Rect::from_min_max(pos2(nr.left() - 1.0, nr.top()), pos2(nr.left() + 4.0, nr.bottom())).intersect(grid_r);
                Some(ui.interact(lr, Id::new(("note_l", i)), Sense::DRAG))
            } else {
                None
            };
            let l_hot = lresp.as_ref().is_some_and(|r| r.hovered() || r.dragged());
            let l_start = lresp.as_ref().is_some_and(|r| r.drag_started());
            if eresp.hovered() || eresp.dragged() {
                cursor = Some(2);
            } else if l_hot {
                cursor = Some(1);
            }
            if draw && resp.clicked() {
                // in Draw Mode a click on a note takes it away
                remove = Some(i);
                continue;
            }
            // E held + click splits the note at the grid line nearest the click (or right
            // at the click when no grid line falls inside the note)
            if resp.clicked() && ui.input(|i| i.key_down(egui::Key::E)) {
                if let Some(pp) = pointer {
                    // the grid line inside the note nearest the click
                    let at = split_point(n.start, n.len, g, x2b(pp.x));
                    if at > n.start + MIN_NOTE_LEN && at < n.start + n.len - MIN_NOTE_LEN {
                        // each half keeps its own part of the note's expression curves
                        let (left, right) = n.expr.split(((at - n.start) / n.len) as f32);
                        clip.notes[i].len = at - n.start;
                        clip.notes[i].expr = left;
                        clip.notes.push(Note { start: at, len: n.start + n.len - at, expr: right, ..n });
                        self.sel.set_notes(vec![i, clip.notes.len() - 1]);
                        changed = true;
                    }
                }
                continue;
            }
            if resp.clicked() || resp.drag_started() || eresp.drag_started() || l_start {
                self.pr_insert = None;
                let add = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                if !self.sel.notes().contains(&i) {
                    if !add {
                        self.sel.notes_mut().clear();
                    }
                    self.sel.notes_mut().push(i);
                } else if add && resp.clicked() {
                    self.sel.notes_mut().retain(|x| *x != i);
                }
            }
            // the note sounds from the press until the mouse is let go (as a key does), not
            // when the click ends: the release never plays it a second time
            if !draw && resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed() && !(i.modifiers.shift || i.modifiers.command))
                && let Some(u) = uid {
                    self.pr_hear(u, n.pitch, now_t);
                    self.pr_audition_held = self.pr_audition.is_some();
                }
            if resp.double_clicked() && !draw {
                remove = Some(i);
            }
            if let Some(pp) = pointer {
                if resp.drag_started() {
                    let (alt, ctrl) = ui.input(|i| (i.modifiers.alt, i.modifiers.command));
                    if alt {
                        // Alt+drag: up or down changes the selected notes' velocity
                        let orig = self.sel.notes().iter().filter_map(|&k| clip.notes.get(k).map(|n| (k, n.vel))).collect();
                        self.drag = Some(Drag::NoteVel { grab_y: pp.y, orig });
                    } else {
                        let (mut copies, mut from) = (0, vec![]);
                        if ctrl {
                            // Ctrl+drag: copies of the selected notes stay behind, the
                            // dragged ones are the copies
                            from = self.sel.notes().clone();
                            let made: Vec<Note> = from.iter().filter_map(|&k| clip.notes.get(k).copied()).collect();
                            let base = clip.notes.len();
                            copies = made.len();
                            clip.notes.extend(made.iter().copied());
                            self.sel.set_notes((base..base + copies).collect());
                            changed = true;
                        }
                        let orig = self.sel.notes().iter().filter_map(|&k| clip.notes.get(k).map(|n| (k, n.start, n.pitch))).collect();
                        self.drag = Some(Drag::Note { grab_beat: x2b(pp.x), grab_pitch: y2p(pp.y) as i32, orig, copies, from });
                    }
                }
                if eresp.drag_started() {
                    let orig = self.sel.notes().iter().filter_map(|&k| clip.notes.get(k).map(|n| (k, n.len))).collect();
                    self.drag = Some(Drag::NoteResize { grab: x2b(pp.x), orig });
                }
                if l_start {
                    let orig = self.sel.notes().iter().filter_map(|&k| clip.notes.get(k).map(|n| (k, n.start, n.len))).collect();
                    self.drag = Some(Drag::NoteStart { grab: x2b(pp.x), orig });
                }
            }
        }
        if let Some(i) = remove {
            clip.notes.remove(i);
            self.sel.notes_mut().clear();
            changed = true;
        }
        // note drags
        if let (Some(d), Some(pp)) = (self.drag.clone(), pointer) {
            let down = ui.input(|i| i.pointer.primary_down());
            match d {
                Drag::Note { grab_beat, grab_pitch, orig, .. } if down => {
                    let db = ((x2b(pp.x) - grab_beat) / g).round() * g;
                    let dp = y2p(pp.y) as i32 - grab_pitch;
                    // (one step for all of them, as far as the first can go: each stopped at the edge
                    // by itself, which flattened the chord or phrase once let go there - #1147 did
                    // this for the arrow keys only, #1279)
                    let first = orig.iter().map(|o| o.1).fold(f64::MAX, f64::min);
                    let (low, high) = crate::transform::pitch_span(orig.iter().map(|o| o.2));
                    let (db, dp) = (db.max(-first), dp.clamp(-low, 127 - high));
                    let mut new_pitch = None;
                    for (k, s, pi) in orig {
                        if let Some(n) = clip.notes.get_mut(k) {
                            let ns = (s + db).max(0.0);
                            // the scale only tints rows: any pitch can be used
                            let np = (pi as i32 + dp).clamp(0, 127) as u8;
                            if (n.start - ns).abs() > 1e-9 || n.pitch != np {
                                if n.pitch != np {
                                    new_pitch = Some(np);
                                }
                                n.start = ns;
                                n.pitch = np;
                                changed = true;
                            }
                        }
                    }
                    // moving a note to another row lets you hear its new pitch
                    if let (Some(np), Some(u)) = (new_pitch, uid) {
                        self.pr_hear(u, np, now_t);
                    }
                }
                Drag::NoteResize { grab, orig } if down => {
                    let d = x2b(pp.x) - grab;
                    for (k, l) in orig {
                        let Some(n) = clip.notes.get(k).copied() else { continue };
                        let end = snap_edge(n.start + l, n.start + l + d, g);
                        let mut nl = (end - n.start).max(MIN_NOTE_LEN);
                        // a note never runs into the next note of the same pitch
                        if let Some(next) = clip.notes.iter().filter(|o| o.pitch == n.pitch && o.start > n.start + 1e-9).map(|o| o.start).reduce(f64::min) {
                            nl = nl.min(next - n.start).max(MIN_NOTE_LEN);
                        }
                        if let Some(n) = clip.notes.get_mut(k)
                            && (n.len - nl).abs() > 1e-9 {
                                n.len = nl;
                                changed = true;
                            }
                    }
                }
                Drag::NoteStart { grab, orig } if down => {
                    let d = x2b(pp.x) - grab;
                    for (k, s, l) in orig {
                        // (it stops at the end of the one before it on its key, as an end stops at the next
                        // one; one they overlapped by already stays - #1819)
                        let Some(pitch) = clip.notes.get(k).map(|n| n.pitch) else { continue };
                        let free = clip.notes.iter().enumerate().filter(|(i, o)| *i != k && o.pitch == pitch && o.start < s - 1e-9).map(|(_, o)| o.start + o.len).fold(0.0, f64::max).min(s);
                        if let Some(n) = clip.notes.get_mut(k) {
                            let end = s + l;
                            let ns = snap_edge(s, s + d, g).max(free).min(end - MIN_NOTE_LEN);
                            if (n.start - ns).abs() > 1e-9 {
                                n.start = ns;
                                n.len = end - ns;
                                changed = true;
                            }
                        }
                    }
                }
                Drag::NoteDraw { mut cols } if down => {
                    let col = (x2b(pp.x) / g).floor() as i64;
                    let pitch = y2p(pp.y).clamp(0.0, 127.0) as u8;
                    if col >= 0 {
                        if let Some(&(_, idx)) = cols.iter().find(|(c, _)| *c == col) {
                            // the step already has its note: it follows the pointer's row
                            let taken = note_in_step(&clip.notes, pitch, (col as f64 * g, g), x2b(pp.x), Some(idx));
                            if let Some(n) = clip.notes.get_mut(idx)
                                && n.pitch != pitch && !taken {
                                    n.pitch = pitch;
                                    changed = true;
                                    if let Some(u) = uid {
                                        self.pr_hear(u, pitch, now_t);
                                    }
                                }
                        } else {
                            // one note for every step the pointer crossed since the last one
                            let last = cols.last().map(|c| c.0).unwrap_or(col);
                            let (a, b) = if col > last { (last + 1, col) } else { (col, last - 1) };
                            let drawn = clip.notes.len();
                            for c in a..=b {
                                if c < 0 || cols.iter().any(|(x, _)| *x == c) {
                                    continue;
                                }
                                // (a note of that pitch is there already: a second one on top of it
                                // played doubled, and deleting one left the other - #1719)
                                if note_in_step(&clip.notes, pitch, (c as f64 * g, g), if c == col { x2b(pp.x) } else { (c as f64 + 0.5) * g }, None) {
                                    cols.push((c, NO_NOTE));
                                    continue;
                                }
                                clip.notes.push(Note { pitch, start: c as f64 * g, len: g, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
                                let idx = clip.notes.len() - 1;
                                cols.push((c, idx));
                                self.sel.notes_mut().push(idx);
                                changed = true;
                            }
                            if let Some(u) = uid.filter(|_| clip.notes.len() > drawn) {
                                self.pr_hear(u, pitch, now_t);
                            }
                        }
                    }
                    self.drag = Some(Drag::NoteDraw { cols });
                }
                Drag::NoteVel { grab_y, orig } if down => {
                    // half a velocity step per pixel, up is louder
                    let dv = ((grab_y - pp.y) * 0.5).round() as i32;
                    for (k, v) in orig {
                        if let Some(n) = clip.notes.get_mut(k) {
                            let nv = (v as i32 + dv).clamp(1, 127) as u8;
                            if n.vel != nv {
                                n.vel = nv;
                                changed = true;
                            }
                        }
                    }
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }
                Drag::Note { orig, copies, from, .. } if copies > 0 => {
                    // a copying drag let go where it began: no copy on top of each note
                    if orig.iter().all(|(k, s, p)| clip.notes.get(*k).is_some_and(|n| (n.start - s).abs() < 1e-9 && n.pitch == *p)) {
                        crate::app::undo_note_copies(clip, copies);
                        self.sel.set_notes(from);
                        changed = true;
                    }
                    self.drag = None;
                }
                Drag::Note { .. } | Drag::NoteResize { .. } | Drag::NoteStart { .. } | Drag::NoteDraw { .. } | Drag::NoteVel { .. } => self.drag = None,
                _ => {}
            }
        }
        // the arrow keys work on the selected notes while the note editor was the last
        // place clicked: Up/Down a semitone (Shift: an octave), Left/Right a grid step
        // (Shift: shorter or longer by a grid step)
        // (a click on the menu bar or in an open menu - a popup, above the views - leaves it as
        // it was: choosing Edit > Delete there acts on what was being worked on)
        if let Some(pp) = self.pressed_in_views(ui) {
            self.pr_focus = r.contains(pp);
        }
        if self.pr_focus && !self.sel.notes().is_empty() && self.drag.is_none() && !ui.ctx().text_edit_focused() {
            let (up, dn, lf, rt, sh, ctrl, alt) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::ArrowRight),
                    i.modifiers.shift,
                    i.modifiers.command,
                    i.modifiers.alt,
                )
            });
            // (as on the person's running copy of the original) Alt+Up/Down: the selected notes'
            // velocity one step; Alt+Left/Right do nothing; Ctrl+Up/Down pick the next / previous
            // note in time (a chord from its lowest note), Ctrl+Left/Right the next / previous
            // note of the same pitch
            let (up, dn, lf, rt) = if alt {
                if up || dn {
                    let d: i32 = if up { 1 } else { -1 };
                    for k in self.sel.notes().clone() {
                        if let Some(n) = clip.notes.get_mut(k) {
                            let v = (n.vel as i32 + d).clamp(1, 127) as u8;
                            changed |= v != n.vel;
                            n.vel = v;
                        }
                    }
                }
                (false, false, false, false)
            } else if ctrl {
                if up || dn || lf || rt {
                    let fwd = up || rt;
                    let order = |k: &usize| clip.notes.get(*k).map(|n| (n.start, n.pitch));
                    let pick = if fwd {
                        self.sel.notes().iter().copied().max_by(|a, b| order(a).partial_cmp(&order(b)).unwrap_or(std::cmp::Ordering::Equal))
                    } else {
                        self.sel.notes().iter().copied().min_by(|a, b| order(a).partial_cmp(&order(b)).unwrap_or(std::cmp::Ordering::Equal))
                    };
                    if let Some(to) = pick.and_then(|from| crate::model::step_note(&clip.notes, from, fwd, lf || rt)) {
                        self.sel.set_notes(vec![to]);
                        if let Some(u) = uid {
                            let pch = clip.notes[to].pitch;
                            self.pr_hear(u, pch, now_t);
                        }
                    }
                }
                (false, false, false, false)
            } else {
                (up, dn, lf, rt)
            };
            // (one step for all of them, short enough for the first to reach its limit: each
            // stopped there by itself, which flattened a chord or a phrase for good - #1147. An
            // octave that doesn't fit isn't taken: part of one would change the notes' names)
            let picked = || self.sel.notes().iter().filter_map(|&k| clip.notes.get(k));
            let (low, high) = crate::transform::pitch_span(picked().map(|n| n.pitch));
            let dp = (if up { 1 } else if dn { -1 } else { 0 }) * if sh { 12 } else { 1 };
            let dp = if low + dp < 0 || high + dp > 127 { 0 } else { dp };
            let dt = if rt { g } else if lf { -g } else { 0.0 };
            let room = picked().map(|n| if sh { n.len - MIN_NOTE_LEN } else { n.start }).fold(f64::MAX, f64::min).max(0.0);
            let dt = if dt < 0.0 { dt.max(-room) } else { dt };
            if dp != 0 || dt.abs() > 1e-9 {
                let mut heard = None;
                for k in self.sel.notes().clone() {
                    if let Some(n) = clip.notes.get_mut(k) {
                        if dp != 0 {
                            n.pitch = (n.pitch as i32 + dp).clamp(0, 127) as u8;
                            heard.get_or_insert(n.pitch);
                        }
                        if dt != 0.0 {
                            if sh {
                                n.len = (n.len + dt).max(MIN_NOTE_LEN);
                            } else {
                                n.start = (n.start + dt).max(0.0);
                            }
                        }
                    }
                }
                changed = true;
                if let (Some(pch), Some(u)) = (heard, uid) {
                    self.pr_hear(u, pch, now_t);
                }
            }
        }
        // with no notes selected, Left/Right move the insert marker by a grid step
        if self.pr_focus && self.sel.notes().is_empty() && self.drag.is_none() && !ui.ctx().text_edit_focused() {
            let (lf, rt) = ui.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
            if lf || rt {
                let cur = self.insert_mark(clip.id).unwrap_or(0.0);
                let nb = ((cur / g).round() * g + if rt { g } else { -g }).max(0.0);
                self.pr_insert = Some((clip.id, nb));
            }
        }
        // the selection's time range, as a bar above the notes
        let sel_range = self
            .sel
            .notes()
            .iter()
            .filter_map(|&k| clip.notes.get(k))
            .fold(None, |acc: Option<(f64, f64, u8, u8, u8, u8)>, n| {
                let (s, e, lo, hi, vlo, vhi) = acc.unwrap_or((n.start, n.start + n.len, n.pitch, n.pitch, n.vel, n.vel));
                Some((s.min(n.start), e.max(n.start + n.len), lo.min(n.pitch), hi.max(n.pitch), vlo.min(n.vel), vhi.max(n.vel)))
            });
        if let Some((s, e, lo, hi, vlo, vhi)) = sel_range {
            let sp = p.with_clip_rect(strip);
            let (x0, x1) = (b2x(s), b2x(e));
            sp.rect_filled(Rect::from_min_max(pos2(x0, strip.bottom() - 5.0), pos2(x1, strip.bottom() - 2.0)), 0.0, NOTE_SEL());
            for (x, d) in [(x0, 1.0f32), (x1, -1.0)] {
                sp.add(egui::Shape::convex_polygon(
                    vec![pos2(x, strip.bottom() - 5.0), pos2(x + 4.0 * d, strip.bottom() - 5.0), pos2(x, strip.bottom() - 1.0)],
                    NOTE_SEL(),
                    Stroke::NONE,
                ));
            }
            // the status line describes the selection while you work on it
            let busy = editing || matches!(self.drag, Some(Drag::NoteDraw { .. }));
            if busy || pointer.is_some_and(|pp| r.contains(pp)) {
                let bl = self.shown_bar_len(clip);
                let pitch = if lo == hi { format!("{} ({lo})", note_name(lo)) } else { format!("{} - {} ({lo} - {hi})", note_name(lo), note_name(hi)) };
                let vel = if vlo == vhi { format!("{vlo}") } else { format!("{vlo} - {vhi}") };
                let probs: Vec<i32> = self.sel.notes().iter().filter_map(|&k| clip.notes.get(k)).map(|n| (n.prob * 100.0).round() as i32).collect();
                let (plo, phi) = (probs.iter().copied().min().unwrap_or(100), probs.iter().copied().max().unwrap_or(100));
                let chance = if plo == phi { format!("{plo}%") } else { format!("{plo}% - {phi}%") };
                self.status = format!(
                    "Note Selection    Time: {} - {} ({})    Pitch: {pitch}    Velocity: {vel}    Probability: {chance}",
                    bbs_plus(s, bl, false),
                    bbs_plus(e, bl, false),
                    bbs_plus(e - s, bl, true),
                );
            }
        }
        // the insert mark: a light blue line through the notes and velocities, with a
        // small marker at the top
        if self.sel.notes().is_empty() && self.drag.is_none()
            && let Some(b) = self.insert_mark(clip.id) {
                let x = b2x(b);
                if x >= grid_r.left() && x <= grid_r.right() {
                    p.line_segment([pos2(x, strip.top()), pos2(x, r.bottom())], Stroke::new(1.0, NOTE_SEL()));
                    p.add(egui::Shape::convex_polygon(
                        vec![pos2(x - 4.0, strip.top() + 1.0), pos2(x + 4.0, strip.top() + 1.0), pos2(x, strip.top() + 5.0)],
                        NOTE_SEL(),
                        Stroke::NONE,
                    ));
                }
            }
        // a thin guide line at the edge being moved, down through the velocity lane
        let guide = match &self.drag {
            Some(Drag::Note { orig, .. }) => orig.iter().filter_map(|(k, ..)| clip.notes.get(*k)).map(|n| n.start).reduce(f64::min),
            Some(Drag::NoteStart { orig, .. }) => orig.iter().filter_map(|(k, ..)| clip.notes.get(*k)).map(|n| n.start).reduce(f64::min),
            Some(Drag::NoteResize { orig, .. }) => orig.iter().filter_map(|(k, _)| clip.notes.get(*k)).map(|n| n.start + n.len).reduce(f64::max),
            _ => None,
        };
        if let Some(b) = guide {
            let x = b2x(b);
            if x >= grid_r.left() && x <= grid_r.right() {
                p.line_segment([pos2(x, strip.top()), pos2(x, r.bottom())], Stroke::new(1.0, crate::theme::g(205)));
            }
        }
        // the row under the pointer is named beside the keys
        if let Some(pp) = pointer {
            if grid_r.contains(pp) || keys.contains(pp) {
                let pitch = y2p(pp.y).clamp(0.0, 127.0) as u8;
                let y = p2y(pitch as f32);
                // (a drum pad's row already shows its name and note)
                if !y.is_nan() && (!pitch.is_multiple_of(12) || folded) && !drum_map.iter().any(|(p, _)| *p == pitch) {
                    kp.text(pos2(keys.left() + 3.0, y + row_h * 0.5), Align2::LEFT_CENTER, note_name(pitch), tiny(), crate::theme::g(235));
                }
            }
            if draw && cursor.is_none() && (grid_r.contains(pp) || vel_r.contains(pp)) {
                cursor = Some(0);
            }
        }
        if let (Some(kind), Some(pp)) = (cursor, pointer) {
            pr_cursor(ui, kind, pp);
        }
        // the lane under the notes: each note's velocity, or its chance of playing
        p.rect_filled(vel_r, 0.0, crate::theme::g(26));
        let chance = self.pr_lane_chance;
        for (k, (lab, on)) in [("Vel", !chance), ("Chance", chance)].into_iter().enumerate() {
            let tr = Rect::from_min_size(pos2(r.left() + 2.0, vel_r.top() + 2.0 + k as f32 * 15.0), vec2(KEYS_W - 6.0, 14.0));
            let tresp = crate::craftpress::press_sense(ui, Id::new(("pr_lane_tab", k)), tr, lab, Sense::CLICK);
            if on {
                p.rect_filled(tr, crate::theme::rr(2.0), crate::theme::g(64));
            }
            p.text(tr.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, lab, tiny(), if on { TEXT() } else { DIM() });
            if tresp.clicked() {
                self.pr_lane_chance = k == 1;
            }
            self.hint(
                &tresp,
                lab,
                if k == 0 { "Shows and edits how hard each note is played." } else { "Shows and edits the chance that each note plays when it comes round (100% plays every time)." },
            );
        }
        let vp = p.with_clip_rect(vel_r);
        let value = |n: &Note| if chance { n.prob.clamp(0.0, 1.0) } else { n.vel as f32 / 127.0 };
        // a dot at each note's start and a line along its length
        for (i, n) in clip.notes.iter().enumerate() {
            let x = b2x(n.start);
            let x1 = b2x(n.start + n.len).max(x + 2.0);
            let h = (vel_r.height() - 6.0) * value(n);
            let y = vel_r.bottom() - 3.0 - h;
            let c = if self.sel.notes().contains(&i) { NOTE_SEL() } else { mix(cc, Color32::WHITE, 0.1) };
            vp.line_segment([pos2(x, y), pos2(x1, y)], Stroke::new(1.0, shade(c, 0.8)));
            vp.circle_filled(pos2(x, y), 2.5, c);
        }
        let vresp = ui.interact(vel_r, Id::new("pr_vel"), Sense::CLICK | Sense::DRAG);
        // (the main button: a right-click moved the notes under it - #1718)
        if vresp.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_down())
            && let Some(pp) = vresp.interact_pointer_pos() {
                let f = ((vel_r.bottom() - 3.0 - pp.y) / (vel_r.height() - 6.0)).clamp(0.0, 1.0);
                let best = clip.notes.iter().enumerate().filter(|(_, n)| (b2x(n.start) - pp.x).abs() < 5.0).map(|(i, _)| i).collect::<Vec<_>>();
                for i in best {
                    if self.sel.notes().is_empty() || self.sel.notes().contains(&i) {
                        let n = &mut clip.notes[i];
                        if chance {
                            // whole percents, like the readout
                            let pr = (f * 100.0).round() / 100.0;
                            if (n.prob - pr).abs() > 1e-4 {
                                n.prob = pr;
                                changed = true;
                            }
                        } else {
                            let v = (f * 127.0).round().clamp(1.0, 127.0) as u8;
                            if n.vel != v {
                                n.vel = v;
                                changed = true;
                            }
                        }
                    }
                }
            }
        // playhead
        if let Some(ph) = self.clip_playhead(sel, len) {
            let x = b2x(ph);
            gp.line_segment([pos2(x, grid_r.top()), pos2(x, grid_r.bottom())], Stroke::new(1.0, crate::theme::g(255)));
        }
        changed
    }
}

/// A step painted over in Draw Mode that got no note of its own.
const NO_NOTE: usize = usize::MAX;

/// Whether a note of `pitch` (not the one at `but`) begins in the step at beat `at`, `g` beats long, or
/// lies under `there`, the place pointed at. The tail of the one before it, or a note switched off, leaves
/// the step free: nothing happened there, and nothing said why (#1897).
fn note_in_step(notes: &[Note], pitch: u8, (at, g): (f64, f64), there: f64, but: Option<usize>) -> bool {
    let takes = |n: &Note| (n.start > at - 1e-6 && n.start < at + g - 1e-6) || (n.start <= there && n.start + n.len > there);
    notes.iter().enumerate().any(|(i, n)| Some(i) != but && n.pitch == pitch && !n.off && takes(n))
}

/// The shortest a note can be made by dragging its edges (in beats); about what
/// the original leaves when a note's end is pulled past its start.
pub(crate) const MIN_NOTE_LEN: f64 = 1.0 / 96.0;

/// Where a dragged note edge lands, as measured in the original: it follows the
/// pointer freely (so notes can be shortened or lengthened by any amount) until
/// it crosses a grid line; from then on it sticks to the nearest grid line.
pub(crate) fn snap_edge(orig: f64, target: f64, g: f64) -> f64 {
    let eps = 1e-9;
    let crossed = if target > orig { (target / g + eps).floor() * g > orig + eps } else { (target / g - eps).ceil() * g < orig - eps };
    if crossed { (target / g).round() * g } else { target }
}

/// A bars.beats.sixteenths position with a "+" when it lies between sixteenths,
/// the way the status line marks notes that are off the grid.
fn bbs_plus(beat: f64, bl: f64, length: bool) -> String {
    let q = beat * 4.0;
    let off = (q - q.round()).abs() > 1e-6;
    // a value just under a sixteenth line still reads as the step it is in
    let base = crate::controlbar::bbs_text(if off { beat } else { q.round() / 4.0 }, bl, length);
    if off { format!("{base}+") } else { base }
}

/// Devices whose controls come in repeated groups: how many controls make one row.
fn row_group(kind: &str) -> Option<usize> {
    match kind {
        "filter_delay" => Some(9),
        _ => None,
    }
}

/// How wide the stereo meter strip at a device's right edge is.
pub const METER_STRIP_W: f32 = 16.0;

/// A device meter's state between frames: the levels shown (falling back slowly) and the peak
/// held a moment, for its hint (the drawn hold lines and clip lights are `stereo_meter`'s).
#[derive(Clone, Copy, Default)]
pub struct MeterState {
    level: [f32; 2],
    hold: [f32; 2],
    hold_at: [f64; 2],
}

impl App {
    /// A device dragged by its title: a line where it would land, between the panels under the
    /// pointer; let go, it moves there - by the same steps as Move Left / Right, so it never
    /// lands where the chain's order forbids (an effect before the instrument...).
    fn device_drag_frame(&mut self, ui: &mut egui::Ui, tr: TrackRef) {
        let Some((dtr, from)) = self.dev_drag else { return };
        if dtr != tr || self.dev_rects.is_empty() {
            self.dev_drag = None;
            return;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let (down, at) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
        let Some(p) = at else { return };
        // the gap the pointer is nearest: before the first panel whose middle is right of it
        let gap = self.dev_rects.iter().filter(|(_, r)| r.center().x < p.x).count();
        // (as a place in the chain: the device the gap is before, by the index kept with its
        // panel - a device with no panel (an unknown kind) made the count one off, #784)
        let at = match self.dev_rects.get(gap) {
            Some((di, _)) => *di,
            None => self.dev_rects.last().map_or(0, |(di, _)| di + 1),
        };
        let target = if at > from { at - 1 } else { at };
        if down {
            if target != from {
                let x = match gap {
                    0 => self.dev_rects[0].1.left() - 2.0,
                    g => self.dev_rects[(g - 1).min(self.dev_rects.len() - 1)].1.right() + 2.0,
                };
                let r0 = self.dev_rects[0].1;
                let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("devdrop")));
                lp.line_segment([pos2(x, r0.top()), pos2(x, r0.bottom())], Stroke::new(3.0, ACCENT()));
            }
            return;
        }
        self.dev_drag = None;
        if target == from {
            return;
        }
        let step = if target > from { 1 } else { -1 };
        let mut cur = from;
        let mut said = None;
        if let Some(t) = self.song.track_mut(tr) {
            while cur != target {
                match can_move(&t.devices, cur, step) {
                    Ok(to) => {
                        t.devices.swap(cur, to);
                        cur = to;
                    }
                    Err(why) => {
                        said = Some(why.to_string());
                        break;
                    }
                }
            }
        }
        if cur != from {
            self.sel.set_device(Some(cur));
            self.changed();
        }
        if let Some(why) = said {
            self.notify(&why);
        }
    }

    /// A stereo meter (left and right bars) of what a device puts out: green, yellow near full
    /// scale and red above it, a held peak line, and a red light on each side that stays lit for
    /// a while after it went over (a click puts the lights out).
    pub(crate) fn device_meter(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, uid: u64, peaks: [f32; 2]) {
        // (a device switched off shows nothing: its caller hands no peaks)
        let now = ui.input(|i| i.time);
        let on = true;
        let st = self.dev_meters.entry(uid).or_default();
        for k in 0..2 {
            let v = if on { peaks[k] } else { 0.0 };
            st.level[k] = v.max(st.level[k] * 0.86);
            if v >= st.hold[k] || now - st.hold_at[k] > 1.5 {
                st.hold[k] = v;
                st.hold_at[k] = now;
            }
        }
        let st = *st;
        // drawn by the same meter as the mixer and the Arrangement headers (`stereo_meter`): two
        // bars of exactly the same width, each in its own rounded well, idle or playing, the
        // gradient, peak-hold lines and the clip lights above them (in the top 4 points of `r`)
        let db = |x: f32| soundcraft_dsp::gain_to_db(x.max(1e-6));
        let bars = Rect::from_min_max(pos2(r.left(), r.top() + 5.0), r.max);
        let mid = Id::new(("devmeter", uid)).with("bars");
        crate::widgets::stereo_meter(ui, p.clip_rect(), "Output Meter", mid, bars, st.level, None, true);
        // the 0 dB line, across both bars
        let y0 = (bars.bottom() - crate::widgets::meter_t(0.0) * bars.height()).round();
        p.line_segment([pos2(bars.left(), y0), pos2(bars.right(), y0)], Stroke::new(1.0, crate::theme::g(120)));
        let resp = crate::craftpress::press_sense(ui, Id::new(("devmeter", uid)), r, "Output Meter", Sense::CLICK);
        if resp.clicked() {
            crate::widgets::stereo_meter_clear_clips(ui.ctx(), mid);
        }
        let peak_txt = |x: f32| if x > 1e-6 { format!("{:.1} dB", db(x)) } else { "-inf dB".into() };
        self.hint(&resp, "Output Meter", &format!("What the device puts out, left and right (red above 0 dB, where it clips). Held peaks: L {}, R {}. The lights at the top stay red a while after a side went over; click to put them out.", peak_txt(st.hold[0]), peak_txt(st.hold[1])));
        if on && (st.level[0] > 1e-4 || st.level[1] > 1e-4) {
            ui.ctx().request_repaint();
        }
    }
}

/// The light blue of a selected note's outline and its velocity marker.
#[allow(non_snake_case)]
fn NOTE_SEL() -> Color32 {
    crate::theme::sel_or(Color32::from_rgb(176, 221, 235))
}

impl App {
    /// Plays a short preview of a note on the track (when the listen button is on).
    fn pr_hear(&mut self, track: u64, pitch: u8, now: f64) {
        if !self.pr_preview {
            return;
        }
        let mut rt = self.engine.lock();
        if let Some((u, old, _)) = self.pr_audition.take() {
            rt.live.push(crate::engine::LiveEv { track: u, on: false, pitch: old, vel: 0, id: 0 });
        }
        rt.live.push(crate::engine::LiveEv { track, on: true, pitch, vel: 100, id: 0 });
        self.pr_audition = Some((track, pitch, now));
    }
}

/// Draws the note editor's own pointers in place of the system one:
/// 0 = pencil (Draw Mode), 1 = "[" (a note's start), 2 = "]" (a note's end).
fn pr_cursor(ui: &egui::Ui, kind: u8, at: egui::Pos2) {
    ui.ctx().set_cursor_icon(egui::CursorIcon::None);
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("pr_cursor")));
    let black = Stroke::new(3.0, Color32::BLACK);
    let white = Stroke::new(1.4, Color32::WHITE);
    match kind {
        0 => {
            // a pencil whose tip is the hot spot
            let tip = at;
            let dir = vec2(1.0, -1.0).normalized();
            let a = tip + dir * 4.0;
            let b = tip + dir * 15.0;
            p.line_segment([a, b], Stroke::new(5.5, Color32::BLACK));
            p.line_segment([a, b], Stroke::new(3.2, Color32::WHITE));
            p.line_segment([tip, a], Stroke::new(2.4, Color32::BLACK));
            p.line_segment([tip + dir * 1.0, a], Stroke::new(1.0, Color32::WHITE));
        }
        _ => {
            let d = if kind == 1 { 1.0 } else { -1.0 };
            let pts = vec![pos2(at.x + 3.0 * d, at.y - 7.0), pos2(at.x, at.y - 7.0), pos2(at.x, at.y + 7.0), pos2(at.x + 3.0 * d, at.y + 7.0)];
            p.add(egui::Shape::line(pts.clone(), black));
            p.add(egui::Shape::line(pts, white));
        }
    }
}

fn sel_track(s: ClipSel) -> usize {
    match s {
        ClipSel::Slot(t, _) | ClipSel::Arr(t, _) => t,
    }
}

#[cfg(test)]
mod zoom_tests {
    use super::*;

    #[test]
    fn a_vertical_zoom_only_changes_the_row_height() {
        let (row_h, top, grid_top) = (20.0f32, 60.0f32, 100.0f32);
        let anchor_y = grid_top + 3.5 * row_h;
        let (new_h, new_top) = v_zoom_at(row_h, top, grid_top, anchor_y, 2.0, 127.0);
        assert!((new_h - 40.0).abs() < 1e-3, "rows get higher");
        // the lane under the anchor keeps its screen position
        let lane_before = top - (anchor_y - grid_top) / row_h;
        let lane_after = new_top - (anchor_y - grid_top) / new_h;
        assert!((lane_before - lane_after).abs() < 1e-3, "the anchored lane stays put");
    }

    #[test]
    fn a_horizontal_zoom_only_changes_the_time_scale() {
        let (zoom, scroll) = (1.0f32, 4.0f32);
        let (grid_left, grid_w, len) = (60.0f32, 1000.0f64, 16.0f64);
        let anchor_x = grid_left + 250.0;
        let (new_z, new_scroll) = h_zoom_at(zoom, scroll, grid_left, grid_w, len, anchor_x, 2.0);
        assert!((new_z - 2.0).abs() < 1e-4, "the clip zooms in on time only");
        // the beat under the anchor keeps its screen position
        let beat_before = scroll as f64 + (anchor_x - grid_left) as f64 / grid_w * (len / zoom as f64);
        let beat_after = new_scroll as f64 + (anchor_x - grid_left) as f64 / grid_w * (len / new_z as f64);
        assert!((beat_before - beat_after).abs() < 1e-6, "the anchored beat stays put");
    }

    #[test]
    fn each_zoom_stays_within_the_measured_reference_range() {
        // rows 5..240 px, like the person's minimum/maximum zoom screenshots
        let (h, _) = v_zoom_at(6.0, 60.0, 0.0, 50.0, 0.001, 127.0);
        assert!((h - 5.0).abs() < 1e-3);
        let (h, _) = v_zoom_at(238.0, 60.0, 0.0, 50.0, 100.0, 127.0);
        assert!((h - 240.0).abs() < 1e-3);
        // time zoom 0.05..64
        let (z, _) = h_zoom_at(63.0, 0.0, 0.0, 1000.0, 16.0, 500.0, 10.0);
        assert!((z - 64.0).abs() < 1e-4);
        let (z, _) = h_zoom_at(0.06, 0.0, 0.0, 1000.0, 16.0, 500.0, 0.1);
        assert!((z - 0.05).abs() < 1e-4);
    }

    #[test]
    fn one_wheel_step_feeds_only_one_zoom_at_a_time() {
        // a vertical notch makes the rows higher, nothing else
        assert_eq!(split_wheel_zoom(egui::vec2(0.0, 1.0), false), (1.0, 0.0));
        // a sideways step (tilt or swipe) makes the rows longer, nothing else
        assert_eq!(split_wheel_zoom(egui::vec2(-1.0, 0.0), false), (0.0, -1.0));
        // Shift turns the vertical wheel into the time zoom
        assert_eq!(split_wheel_zoom(egui::vec2(0.0, 1.0), true), (0.0, 1.0));
        // a diagonal swipe feeds each axis of the swipe to its own zoom
        assert_eq!(split_wheel_zoom(egui::vec2(2.0, -3.0), false), (-3.0, 2.0));
        assert_eq!(split_wheel_zoom(egui::vec2(2.0, -3.0), true), (0.0, -1.0));
    }

    /// The note editor's beat lines stay a bounded few at any zoom and any place in any clip -
    /// a 4-beat bar zoomed out over 20 million beats drew 5 million lines a frame, and far into
    /// a huge clip the loop never ended (#67) - and at an ordinary zoom are what they were: the
    /// grid's step, starting at the line at or left of the view.
    #[test]
    fn the_note_editors_beat_lines_are_bounded() {
        let ordinary = beat_lines(8.1, 40.0, 1200.0, 0.25, 4.0);
        assert_eq!((ordinary.step, ordinary.first, ordinary.label_every), (0.25, 8.0, 1));
        assert!(ordinary.count >= 120 && ordinary.count <= 124, "{}", ordinary.count);
        for (scroll, ppb) in [(0.0, 1200.0 / 2e7), (1e15, 1200.0 / 2e7), (1e17, 1e-9), (0.0, 1e-300)] {
            let l = beat_lines(scroll, ppb, 1200.0, 0.25, 4.0);
            assert!(l.count <= 4096, "{scroll} {ppb}: {} lines", l.count);
            assert!(l.count == 0 || ppb * l.step >= 4.0, "lines at least 4 px apart");
            assert!(l.count == 0 || l.first + l.step > l.first, "{scroll}: each line moves on");
            assert!(l.count == 0 || l.label_every % (l.step / 4.0).round().max(1.0) as i64 == 0, "numbers fall on lines");
        }
    }

    /// The Device View's modulator and envelope menus list a plug-in's controls by the one-byte
    /// number each is kept by: on a plug-in with 300 controls, every control listed is the one its
    /// number points back to - none past the 256th, whose number would wrap onto another (#364).
    #[test]
    fn the_menus_list_only_controls_a_byte_can_name() {
        let base = crate::fx::info("stereo_utility").unwrap();
        let params: Vec<soundcraft_dsp::ParamInfo> = (1..=300).map(|i| soundcraft_dsp::ParamInfo { id: Box::leak(format!("p{i}").into_boxed_str()), ..base.params[0].clone() }).collect();
        let listed: Vec<(u8, &soundcraft_dsp::ParamInfo)> = mappable_controls(&params).collect();
        assert_eq!(listed.len(), 256);
        for (k, p) in &listed {
            assert_eq!(params[*k as usize].id, p.id, "{} is listed as control {k}", p.id);
        }
    }

    /// E+click splits at the grid line nearest the click - on a short note, and at once on a
    /// note a trillion beats long (looking at every grid line inside it froze the editor, #67;
    /// run on a thread of its own, so a hang fails the test instead of stopping it).
    #[test]
    fn e_click_splits_at_the_nearest_line_even_on_a_huge_note() {
        assert_eq!(split_point(0.0, 4.0, 1.0, 1.4), 1.0);
        assert_eq!(split_point(0.0, 4.0, 1.0, 2.6), 3.0);
        assert_eq!(split_point(0.2, 0.5, 1.0, 0.5), 0.5, "no line inside: at the click");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(split_point(0.0, 1e12, 0.25, 5_000.1));
        });
        let at = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("answered at once");
        assert_eq!(at, 5_000.0);
    }

    #[test]
    fn a_clamped_zoom_keeps_the_view_still() {
        // at the row-height maximum, zooming in must not move the view
        let (h, top) = v_zoom_at(240.0, 60.0, 0.0, 50.0, 2.0, 127.0);
        assert!((h - 240.0).abs() < 1e-3);
        assert!((top - 60.0).abs() < 1e-3);
        // at the time-zoom maximum the beat under the anchor stays put
        let (z, s) = h_zoom_at(64.0, 4.0, 0.0, 1000.0, 16.0, 250.0, 2.0);
        assert!((z - 64.0).abs() < 1e-4);
        assert!((s - 4.0).abs() < 1e-4);
    }
    #[test]
    fn a_note_edge_moves_freely_until_it_crosses_a_grid_line() {
        let g = 0.25;
        // shortening a one-step note by a tenth stays a tenth shorter (no snap back)
        assert!((snap_edge(0.25, 0.225, g) - 0.225).abs() < 1e-9);
        // lengthening an on-grid end by 0.3 of a step, short of the next line: free
        assert!((snap_edge(1.25, 1.325, g) - 1.325).abs() < 1e-9);
        // once the next line is crossed the edge sits on a grid line
        assert!((snap_edge(1.32, 1.52, g) - 1.5).abs() < 1e-9);
        assert!((snap_edge(1.32, 1.65, g) - 1.75).abs() < 1e-9);
        // the same going left
        assert!((snap_edge(1.32, 1.2, g) - 1.25).abs() < 1e-9);
    }
    #[test]
    fn notes_saved_before_chance_existed_play_every_time() {
        let n: Note = serde_json::from_str(r#"{"pitch":60,"start":0.0,"len":0.25,"vel":100}"#).unwrap();
        assert_eq!(n.prob, 1.0);
    }

    #[test]
    fn a_note_with_thirty_percent_chance_plays_about_thirty_percent_of_the_time() {
        let plays = (0..10_000).filter(|k| crate::engine::chance_roll(*k as f64 * 0.25, 60) < 0.3).count();
        assert!((2_700..=3_300).contains(&plays), "played {plays} of 10000");
    }
}
/// What was picked in a device's menu.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DevAct {
    None,
    Cut,
    Copy,
    Rename,
    InfoText,
    Delete,
    Fold,
    PresetName,
    HiQuality,
    SaveDefault,
    Reset,
    MoveLeft,
    MoveRight,
    LoadKit,
    SaveKit,
    Group,
    GroupKit,
    Ungroup,
}

/// The start of every notice that a device can't move there.
const MOVE_REFUSED: &str = "The device can't move";

/// Whether Group to Drum Kit may turn `d` into a kit: an instrument playing a sample (a drum
/// kit is an instrument, and takes the instrument's place). A Convolution Reverb's impulse
/// response counted too: the kit then sat among the audio effects - #671.
pub(crate) fn can_group_to_kit(d: &Device) -> bool {
    d.is_instrument() && d.sample.as_ref().is_some_and(|a| a.data.is_some())
}

/// Where device `di` goes when moved `dir` (-1 left, 1 right): the place it swaps with, if the
/// chain keeps its order (MIDI effects, then the instrument, then audio effects).
pub(crate) fn can_move(devs: &[Device], di: usize, dir: i32) -> Result<usize, &'static str> {
    let to = if dir < 0 { di.checked_sub(1) } else { Some(di + 1).filter(|&k| k < devs.len()) };
    let Some(to) = to else { return Err("The device can't move: it is at the end of the chain already.") };
    let (a, b) = (di.min(to), di.max(to));
    // after the swap the earlier place holds devs[b]: it mustn't come later in the order
    // (`Device::chain_rank`, the rule `Track::move_device` keeps)
    if devs[b].chain_rank() > devs[a].chain_rank() {
        return Err("The device can't move there: MIDI effects come before the instrument, audio effects after it.");
    }
    Ok(to)
}

/// A device's menu (its title bar's options button or right-click), in the original's order:
/// edit commands, naming, delete and grouping, fold and the preset-name switch, then saving
/// the default. Group puts the device into a new rack (one chain); Ungroup takes a rack's
/// devices out of it.
fn device_menu(ui: &mut egui::Ui, d: &Device, moves: (bool, bool)) -> DevAct {
    use crate::menus::{ctx_check as check, ctx_item as item};
    let mut act = DevAct::None;
    if item(ui, "Cut", &crate::commands::keys("edit.cut"), true) {
        act = DevAct::Cut;
    }
    if item(ui, "Copy", &crate::commands::keys("edit.copy"), true) {
        act = DevAct::Copy;
    }
    ui.separator();
    if item(ui, "Rename", &crate::commands::keys("edit.rename"), true) {
        act = DevAct::Rename;
    }
    if item(ui, "Edit Info Text", "", true) {
        act = DevAct::InfoText;
    }
    ui.separator();
    if item(ui, "Delete", "Del", true) {
        act = DevAct::Delete;
    }
    // (not an External Audio Effect or Instrument: in a rack it would do nothing - #596 -
    // nor a modulator, which nothing runs there: #1615)
    if item(ui, "Group", &crate::commands::keys("edit.group"), !d.is_rack() && crate::fx::chain_ok(&d.kind)) {
        act = DevAct::Group;
    }
    // an instrument playing a sample becomes a drum kit with that sample on its first pad (C1);
    // other devices have no sample to put on a pad
    if item(ui, "Group to Drum Kit", "", can_group_to_kit(d)) {
        act = DevAct::GroupKit;
    }
    if item(ui, "Ungroup", &crate::commands::keys("edit.ungroup"), d.is_rack()) {
        act = DevAct::Ungroup;
    }
    if item(ui, "Fold", "", !d.folded) {
        act = DevAct::Fold;
    }
    if check(ui, d.show_preset_name, "Show Preset Name", "") {
        act = DevAct::PresetName;
    }
    // Hi-Quality: the effect at twice the sample rate (cleaner distortion; a little more CPU
    // and 23 samples of delay, lined up by Delay Compensation)
    if crate::oversample::can_oversample(&d.kind) && check(ui, d.hq, "Hi-Quality", "") {
        act = DevAct::HiQuality;
    }
    ui.separator();
    if item(ui, "Reset to Defaults", "", crate::library::can_reset(d)) {
        act = DevAct::Reset;
    }
    if item(ui, "Save as Default Preset", "", d.info().is_some()) {
        act = DevAct::SaveDefault;
    }
    ui.separator();
    if item(ui, "Move Left", "", moves.0) {
        act = DevAct::MoveLeft;
    }
    if item(ui, "Move Right", "", moves.1) {
        act = DevAct::MoveRight;
    }
    if d.kind == "drum_kit" {
        if item(ui, "Load Kit...", "", true) {
            act = DevAct::LoadKit;
        }
        if item(ui, "Save Kit As...", "", true) {
            act = DevAct::SaveKit;
        }
    }
    act
}

#[cfg(test)]
mod group_kit_tests {
    use super::*;

    /// Group to Drum Kit is for an instrument playing a sample: a One-Shot Sampler with a hit
    /// may become a kit, a Convolution Reverb with an impulse response may not - the kit sat
    /// among the audio effects (#671).
    #[test]
    fn only_a_sample_playing_instrument_groups_to_a_kit() {
        let mut s = Song::empty();
        let sample = || Some(AudioRef { path: "x.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(48_000.0, vec![vec![0.1; 64]]))) });
        let mut sampler = s.device("drum_sampler").unwrap();
        sampler.sample = sample();
        assert!(can_group_to_kit(&sampler), "a One-Shot Sampler with a hit");
        let mut reverb = s.device("convolution").unwrap();
        reverb.sample = sample();
        assert!(!can_group_to_kit(&reverb), "not a Convolution Reverb, though it holds a sample");
        let empty = s.device("drum_sampler").unwrap();
        assert!(!can_group_to_kit(&empty), "nor a sampler with no sample");
    }
}

#[cfg(test)]
mod drum_row_tests {
    use super::drum_row_h;

    #[test]
    fn drum_rows_cap_squeeze_and_floor() {
        // a tall editor: rows stop at their full height, with room left below
        assert_eq!(drum_row_h(900.0, 16), 24.0);
        // a shorter one squeezes them to fit, all showing
        assert!((drum_row_h(256.0, 16) - 16.0).abs() < 1e-4);
        // a very short one keeps them readable and lets them scroll
        assert_eq!(drum_row_h(90.0, 16), 11.0);
    }

    #[test]
    fn row_edges_land_on_whole_pixels() {
        // on a 125% screen 24-point rows start between pixels; snapped, every edge is whole
        for i in 0..40 {
            let y = 100.3 + i as f32 * 24.0 * 0.83;
            let px = super::snap_px(y, 1.25) * 1.25;
            assert!((px - px.round()).abs() < 1e-3);
        }
    }
}

/// A note pressed in the piano roll sounds from the press until the mouse is let go, and the
/// release doesn't play it again - for a quick click and a long hold alike.
#[cfg(test)]
mod note_press_tests {
    use super::*;

    /// What the preview sent in each frame of a press at frame 2 let go at frame `up`.
    fn sent(up: usize, frames: usize) -> Vec<Vec<String>> {
        let mut app = App::for_tests();
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        let mut clip = Clip::midi("c", [0, 0, 0], 16.0);
        // (a note on every row, the clip's whole length: the press lands on one)
        for p in 0..128u8 {
            clip.notes.push(Note { pitch: p, start: 0.0, len: 16.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        app.song.tracks[t].slots = vec![Some(clip.clone())];
        app.pr_preview = true;
        let ctx = egui::Context::default();
        let at = egui::pos2(600.0, 300.0);
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 700.0));
        let button = |pressed: bool| crate::testui::button(at, pressed);
        let mut out = vec![];
        for k in 0..frames {
            let events = match k {
                0 => vec![egui::Event::PointerMoved(at)],
                2 => vec![button(true)],
                _ if k == up => vec![button(false)],
                _ => vec![],
            };
            let input = egui::RawInput { events, time: Some(k as f64 * 0.06), screen_rect: Some(area), ..Default::default() };
            ctx.run_ui(input, |ui| {
                app.release_stuck_notes(ui.ctx());
                let _ = app.piano_roll(ui, area, &mut clip, ClipSel::Slot(t, 0));
            }).drop_without_applying_deltas();
            out.push(app.engine.lock().live.drain(..).map(|e| format!("{}{}", if e.on { "on" } else { "off" }, e.pitch)).collect());
        }
        out
    }

    /// The piano keys left of the roll: a press sounds the key until it is let go, and the
    /// release doesn't play it again - with the frame's stuck-note check running first, as in
    /// the app, which lets go of the held key before the roll sees the button come up.
    #[test]
    fn a_piano_key_pressed_sounds_once() {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 700.0));
        // (where the keys are: the first point left of the grid whose press sounds)
        let run = |x: f32, up: usize| -> Vec<Vec<String>> {
            let mut app = App::for_tests();
            let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
            let mut clip = Clip::midi("c", [0, 0, 0], 16.0);
            app.song.tracks[t].slots = vec![Some(clip.clone())];
            app.pr_preview = true;
            let ctx = egui::Context::default();
            let at = egui::pos2(x, 300.0);
            let button = |pressed: bool| crate::testui::button(at, pressed);
            let mut out = vec![];
            for k in 0..up + 4 {
                let events = match k {
                    0 => vec![egui::Event::PointerMoved(at)],
                    2 => vec![button(true)],
                    _ if k == up => vec![button(false)],
                    _ => vec![],
                };
                let input = egui::RawInput { events, time: Some(k as f64 * 0.06), screen_rect: Some(area), focused: true, ..Default::default() };
                ctx.run_ui(input, |ui| {
                    app.release_stuck_notes(ui.ctx());
                    let _ = app.piano_roll(ui, area, &mut clip, ClipSel::Slot(t, 0));
                }).drop_without_applying_deltas();
                out.push(app.engine.lock().live.drain(..).map(|e| format!("{}{}", if e.on { "on" } else { "off" }, e.pitch)).collect());
            }
            out
        };
        let x = (0..120).map(|k| k as f32 * 2.5).find(|&x| run(x, 4)[2].iter().any(|e| e.starts_with("on"))).expect("the keys are found");
        for up in [4, 12] {
            let s = run(x, up);
            assert!(s[2].iter().any(|e| e.starts_with("on")), "the press plays it: {s:?}");
            assert!(s[up].iter().any(|e| e.starts_with("off")), "letting go ends it: {s:?}");
            assert_eq!(s.iter().flatten().filter(|e| e.starts_with("on")).count(), 1, "played once, not again on the release: {s:?}");
        }
    }

    #[test]
    fn a_pressed_note_sounds_until_let_go_and_only_once() {
        for up in [4, 30] {
            let s = sent(up, up + 8);
            assert!(s[2].len() == 1 && s[2][0].starts_with("on"), "the press plays it: {s:?}");
            assert!(s[3..up].iter().all(|f| f.is_empty()), "it sounds on while held ({up}): {s:?}");
            assert!(s[up].len() == 1 && s[up][0].starts_with("off"), "letting go ends it: {s:?}");
            assert!(s.iter().flatten().filter(|e| e.starts_with("on")).count() == 1, "played once: {s:?}");
        }
    }
}

/// Every device's panel draws in a few frames on a track whose clip holds no sound - no sample
/// loaded, nothing played - and none of them hangs.
#[cfg(test)]
mod empty_device_panel_tests {
    use super::*;

    /// A double-click on the Compressor's threshold handle puts Threshold back to its default
    /// (`devview::push_defaults`, as the EQ and Auto Filter handles do).
    #[test]
    fn a_double_click_on_a_curve_handle_resets_it() {
        let mut app = App::for_tests();
        let mut d = app.song.device("compressor").expect("a compressor");
        let k = d.info().unwrap().params.iter().position(|p| p.id == "threshold").unwrap();
        let def = d.info().unwrap().params[k].default;
        d.params[k] = def - 12.0;
        let uid = d.uid;
        let t = app.song.add_track(crate::model::TrackKind::Audio, 0);
        app.song.tracks[t].devices = vec![d];
        app.song.fix();
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_device(Some(0));
        let mut h = crate::testui::Harness::new(1400.0, 320.0);
        let mut view = |ui: &mut egui::Ui| app.device_chain(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let handle = h.rect_of(egui::Id::new(("dynh", uid))).expect("the threshold handle");
        h.click(handle.center(), false, &mut view);
        h.click(handle.center(), false, &mut view);
        drop(view);
        app.finish_edit();
        assert_eq!(app.song.tracks[t].devices[0].params[k], def, "Threshold back at its default");
    }

    #[test]
    fn every_device_panel_draws_with_no_sound() {
        let ctx = egui::Context::default();
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1400.0, 320.0));
        for info in crate::fx::all_devices() {
            let mut app = App::for_tests();
            let Some(d) = app.song.device(info.id) else { continue };
            let t = app.song.add_track(if d.is_instrument() || crate::fx::is_midi_fx(info.id) { crate::model::TrackKind::Midi } else { crate::model::TrackKind::Audio }, 0);
            app.song.tracks[t].devices = vec![d];
            app.song.tracks[t].slots = vec![Some(Clip::midi("empty", [0, 0, 0], 4.0))];
            app.song.fix();
            app.finish_edit();
            app.sel.set_track(TrackRef::Track(t));
            app.sel.set_device(Some(0));
            let started = std::time::Instant::now();
            for k in 0..3 {
                let input = egui::RawInput { time: Some(k as f64 * 0.05), screen_rect: Some(area), ..Default::default() };
                ctx.run_ui(input, |ui| app.device_chain(ui)).drop_without_applying_deltas();
            }
            assert!(started.elapsed().as_secs_f64() < 5.0, "{} took {:?}", info.id, started.elapsed());
        }
    }
}

/// A Ctrl+drag on notes let go where it began leaves no copies on top of them (#410).
#[cfg(test)]
mod note_copy_drag_tests {
    use super::*;

    #[test]
    fn a_copy_drag_back_to_its_start_leaves_no_copies() {
        copy_drag_and_back(|_| ());
    }

    /// Nor while a middle drag pans another copy of the program's window, as a test beside it does:
    /// the notes moved on under the pointer and the copies stayed, now and then (#1321).
    #[test]
    fn a_pan_in_another_window_moves_no_notes_here() {
        let other = egui::Context::default();
        other.add_plugin(crate::widgets::MiddlePan);
        copy_drag_and_back(|k| {
            let at = egui::pos2(300.0, 100.0 + k as f32 * 40.0);
            let press = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Middle, pressed: true, modifiers: Default::default() };
            let events = if k == 0 { vec![press] } else { vec![egui::Event::PointerMoved(at)] };
            other.run_ui(egui::RawInput { events, ..Default::default() }, |_| ()).drop_without_applying_deltas();
            assert!(crate::widgets::middle_origin(&other).is_some(), "it is under way there");
        });
    }

    /// A Ctrl+drag from a note and back to it, `between` called before each frame.
    fn copy_drag_and_back(between: impl Fn(usize)) {
        let mut app = App::for_tests();
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        let mut clip = Clip::midi("c", [0, 0, 0], 16.0);
        for p in 0..128u8 {
            clip.notes.push(Note { pitch: p, start: 0.0, len: 16.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        app.song.tracks[t].slots = vec![Some(clip.clone())];
        let ctx = egui::Context::default();
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 700.0));
        let at = egui::pos2(600.0, 300.0);
        let ctrl = egui::Modifiers::COMMAND;
        let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: ctrl };
        let path: Vec<egui::Pos2> = (1..=6).map(|s| egui::pos2(at.x + s as f32 * 10.0, at.y)).chain((0..6).rev().map(|s| egui::pos2(at.x + s as f32 * 10.0, at.y))).collect();
        let mut frames: Vec<Vec<egui::Event>> = vec![vec![egui::Event::ModifiersChanged(ctrl), egui::Event::PointerMoved(at)], vec![button(at, true)]];
        frames.extend(path.iter().map(|p| vec![egui::Event::PointerMoved(*p)]));
        frames.push(vec![button(at, false)]);
        frames.push(vec![]);
        let mut most = 0;
        for (k, events) in frames.into_iter().enumerate() {
            between(k);
            let input = egui::RawInput { events, time: Some(k as f64 * 0.05), screen_rect: Some(area), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                let _ = app.piano_roll(ui, area, &mut clip, ClipSel::Slot(t, 0));
            });
            out.textures_delta.clear();
            most = most.max(clip.notes.len());
        }
        assert!(most > 128, "the drag made its copies while it went on: {most}");
        let last: Vec<(u8, f64)> = clip.notes.iter().skip(126).map(|n| (n.pitch, n.start)).collect();
        assert_eq!(clip.notes.len(), 128, "let go where it began: the copies are gone - the last notes {last:?}, the view at row {} and beat {}", app.pr_top, app.pr_scroll);
    }
}

/// A clip of a huge length in the envelope editor: the grid's lines are counted and thinned to
/// one per two pixels, so a frame draws a bounded number of them, not one per bar (#67).
#[cfg(test)]
mod huge_envelope_tests {
    use super::*;
    use crate::model::Clip;

    #[test]
    fn a_huge_clip_draws_a_bounded_envelope_grid() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let mut clip = Clip::midi("long", [0, 0, 0], 1_000_000.0);
        app.song.tracks[a].slots[0] = Some(clip.clone());
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1200.0, 400.0));
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| {
            let _ = app.clip_envelopes(ui, area, &mut clip, ClipSel::Slot(a, 0));
        });
        out.textures_delta.clear();
        assert!(out.shapes.len() < 5_000, "a bounded grid: {} shapes", out.shapes.len());
    }
}

/// A clip envelope's last point dragged when its neighbour lies past the envelope's end (the clip
/// was shortened after they were drawn) (#259).
#[cfg(test)]
mod envelope_drag_tests {
    use super::*;
    use crate::model::{AutoLane, AutoPoint, Clip};
    use crate::testui::Harness;

    #[test]
    fn the_last_point_past_a_shortened_end_drags_safely() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let mut clip = Clip::midi("c", [90, 90, 90], 2.0);
        let pt = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        clip.envelopes.push(AutoLane { target: AutoTarget::Volume, points: vec![pt(0.0, 0.5), pt(2.001, 0.0), pt(2.002, 1.0)], unlinked: 0.0 });
        app.song.tracks[a].arrangement.push(ArrClip::new(0.0, 2.0, clip));
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Arr(a, 0)));
        app.detail = DetailMode::Clip;
        app.clip_tab = 1;
        app.clip_env_target = AutoTarget::Volume;
        let mut h = Harness::new(1200.0, 400.0);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let area = h.rect_of(Id::new("cenv_area")).expect("the envelope editor");
        // the last point sits a pixel or two past the right edge, at the top: grab it from inside
        let at = pos2(area.right() - 1.0, area.top() + 1.0);
        let to = pos2(area.right() - 1.0, area.center().y);
        let press = crate::testui::button;
        h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
        h.frame(vec![press(at, true)], &mut view);
        // (the drag starts where the pointer is once it has moved far enough: still near the point)
        h.frame(vec![egui::Event::PointerMoved(at + vec2(0.0, -6.5))], &mut view);
        h.frame(vec![egui::Event::PointerMoved(to)], &mut view);
        h.frame(vec![press(to, false)], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let ps = &app.song.tracks[a].arrangement[0].clip.envelopes[0].points;
        let last = ps.last().unwrap();
        assert!(last.value < 0.8, "the last point was dragged down: {ps:?}");
        assert!(ps.windows(2).all(|w| w[0].beat <= w[1].beat), "the points stay in order: {ps:?}");
    }

    /// A click on an existing envelope point changes nothing: no undo step and the Set not marked
    /// changed; a click on empty space still adds a point as one step (#982).
    #[test]
    fn a_click_on_a_point_adds_no_undo_step() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let mut clip = Clip::midi("c", [90, 90, 90], 2.0);
        let pt = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        clip.envelopes.push(AutoLane { target: AutoTarget::Volume, points: vec![pt(0.0, 0.5), pt(1.0, 0.75), pt(2.0, 0.5)], unlinked: 0.0 });
        app.song.tracks[a].arrangement.push(ArrClip::new(0.0, 2.0, clip));
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Arr(a, 0)));
        app.detail = DetailMode::Clip;
        app.clip_tab = 1;
        app.clip_env_target = AutoTarget::Volume;
        let mut h = Harness::new(1200.0, 400.0);
        let points = |app: &App| app.song.tracks[a].arrangement[0].clip.envelopes[0].points.clone();
        let before = points(&app);
        let press = crate::testui::button;
        let click = |app: &mut App, h: &mut Harness, at: egui::Pos2| {
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            h.frame(vec![press(at, true)], &mut view);
            h.frame(vec![press(at, false)], &mut view);
            h.frame(vec![], &mut view);
            drop(view);
            app.finish_edit();
        };
        {
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
        }
        let area = h.rect_of(Id::new("cenv_area")).expect("the envelope editor");
        let steps = (app.undo_steps().0, app.changes);
        click(&mut app, &mut h, pos2(area.left() + area.width() * 0.5, area.bottom() - 0.75 * area.height()));
        assert_eq!((app.undo_steps().0, app.changes), steps, "a click on the point at beat 1 is no change");
        assert_eq!(points(&app), before, "and the points are as they were");
        // (the same click on empty space adds a point, as one step: the test can't pass by
        // missing the editor)
        click(&mut app, &mut h, pos2(area.left() + area.width() * 0.25, area.bottom() - 0.2 * area.height()));
        assert_eq!(points(&app).len(), before.len() + 1, "a click on empty space adds a point");
        assert_eq!(app.undo_steps().0, steps.0 + 1, "as one undo step");
    }

    /// A device control picked for one track's clip doesn't carry over to a clip on another
    /// track: the envelope editor goes back to Clip Volume, and an envelope drawn there works on
    /// this clip's own track (#679).
    #[test]
    fn the_envelope_target_stays_with_its_track() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let b = app.song.add_track(TrackKind::Midi, 1);
        let sat = app.song.device("saturator").unwrap();
        let sat_uid = sat.uid;
        app.song.tracks[a].devices.push(sat);
        app.song.tracks[a].arrangement.push(ArrClip::new(0.0, 2.0, Clip::midi("on a", [90, 90, 90], 2.0)));
        app.song.tracks[b].arrangement.push(ArrClip::new(0.0, 2.0, Clip::midi("on b", [90, 90, 90], 2.0)));
        app.finish_edit();
        app.detail = DetailMode::Clip;
        app.clip_tab = 1;
        // Saturator: Drive picked on track A's clip
        app.sel.set_clip(Some(ClipSel::Arr(a, 0)));
        app.clip_env_target = AutoTarget::Device { dev: sat_uid, param: 0 };
        let mut h = Harness::new(1200.0, 400.0);
        {
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            h.frame(vec![], &mut view);
        }
        assert_eq!(app.clip_env_target, AutoTarget::Device { dev: sat_uid, param: 0 }, "kept on its own track's clip");
        // then a clip on track B
        app.sel.set_clip(Some(ClipSel::Arr(b, 0)));
        {
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            h.frame(vec![], &mut view);
        }
        assert_eq!(app.clip_env_target, AutoTarget::Volume, "back to Clip Volume on another track's clip");
        // and an audio clip's Transposition doesn't carry to a MIDI clip
        app.clip_env_target = AutoTarget::Transpose;
        {
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            h.frame(vec![], &mut view);
        }
        assert_eq!(app.clip_env_target, AutoTarget::Volume, "no Transposition on a MIDI clip");
    }
}

/// The note editor folded to the scale asks the Set its key and scale only: no copy of the whole
/// Set - here one with a huge clip on another track - every frame (#66).
#[cfg(test)]
mod scale_fold_tests {
    use super::*;
    use crate::model::{Clip, Note};

    #[test]
    fn folding_to_the_scale_copies_no_set() {
        let mut app = App::for_tests();
        let small = app.song.add_track(TrackKind::Midi, 0);
        let big = app.song.add_track(TrackKind::Midi, 1);
        let note = |pitch: u8, start: f64| Note { pitch, start, len: 0.25, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        let mut c = Clip::midi("small", [1, 2, 3], 4.0);
        c.notes = vec![note(60, 0.0), note(64, 1.0)];
        app.song.tracks[small].slots[0] = Some(c);
        let mut huge = Clip::midi("huge", [1, 2, 3], 4096.0);
        huge.notes = (0..100_000).map(|i| note(40 + (i % 40) as u8, i as f64 * 0.04)).collect();
        app.song.tracks[big].slots[0] = Some(huge);
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(small, 0)));
        app.detail = DetailMode::Clip;
        app.show_detail = true;
        app.pr_fold = 2;
        let ctx = egui::Context::default();
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 400.0));
        let frame = |app: &mut App| {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| app.detail_view(ui));
            out.textures_delta.clear();
        };
        frame(&mut app);
        frame(&mut app);
        let (largest, ()) = crate::alloc_count::largest(|| frame(&mut app));
        let huge_bytes = 100_000 * std::mem::size_of::<Note>();
        assert!(largest < huge_bytes / 4, "no copy of the Set: largest allocation {largest} bytes (the other clip's notes take {huge_bytes})");
        // Snap Notes to Scale neither (and it still snaps: E flat to E in C major)
        app.song.tracks[small].slots[0].as_mut().unwrap().notes[1].pitch = 63;
        let (largest, ()) = crate::alloc_count::largest(|| app.snap_notes_to_scale());
        assert!(largest < huge_bytes / 4, "Snap Notes to Scale copies no Set: {largest} bytes");
        assert!(app.song.key_scale().has(app.song.tracks[small].slots[0].as_ref().unwrap().notes[1].pitch), "the note is in the scale now");
    }
}

/// A note's right-click menu in the note editor: Deactivate Note(s) switches the note off (kept,
/// not played), and again on; the engine doesn't play a switched-off note.
#[cfg(test)]
mod note_menu_tests {
    use super::*;
    use crate::model::{Clip, Note};

    #[test]
    fn a_notes_menu_switches_it_off_and_on() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut c = Clip::midi("c", [90, 160, 220], 4.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 2.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.song.tracks[t].slots[0] = Some(c);
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.sel.set_editor(Some(ClipSel::Slot(t, 0)));
        app.detail = DetailMode::Clip;
        app.show_detail = true;
        let mut h = crate::testui::Harness::new(1400.0, 420.0);
        let mut view = |ui: &mut egui::Ui| {
            app.detail_view(ui);
            app.run_later();
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let note = h.rect_of(Id::new(("note", 0usize))).expect("the note is drawn");
        h.click(note.center(), true, &mut view);
        assert!(h.click_label("Deactivate Note(s)", &mut view), "the note's menu offers it: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        assert!(app.song.tracks[t].slots[0].as_ref().unwrap().notes[0].off, "switched off");
        // the 0 key switches it back on while the note editor has the focus
        app.pr_focus = true;
        let ctx = egui::Context::default();
        assert!(app.run_command(&ctx, "notes.toggle_active"));
        assert!(!app.song.tracks[t].slots[0].as_ref().unwrap().notes[0].off, "and back on");
    }

    #[test]
    fn a_switched_off_note_is_not_played() {
        let peak = |off: bool| -> f32 {
            let mut s = Song::empty();
            let m = s.add_track(TrackKind::Midi, 0);
            s.tracks[m].devices = vec![s.device("subtractive_synth").unwrap()];
            let mut c = Clip::midi("c", [1, 2, 3], 4.0);
            c.notes.push(Note { pitch: 60, start: 0.0, len: 4.0, vel: 120, prob: 1.0, vel_dev: 0, expr: Default::default(), off });
            s.tracks[m].arrangement.push(ArrClip::new(0.0, 4.0, c));
            let u = s.tracks[m].uid;
            let mut rt = crate::engine::Rt::new_offline(&s, 48_000.0);
            rt.play();
            rt.render(9_600);
            rt.tracks[&u].peak[0]
        };
        assert!(peak(false) > 1e-3, "an active note sounds");
        assert!(peak(true) < 1e-6, "a switched-off one doesn't");
    }
}

/// With a device of an unknown kind in the chain (it draws no panel), a device dragged by its
/// title lands where it is dropped: the drop place was the count of panels left of the pointer,
/// one off past the unknown device (#784).
#[cfg(test)]
mod unknown_device_drag_tests {
    use super::*;

    #[test]
    fn a_drag_past_an_unknown_device_lands_where_dropped() {
        let mut app = App::for_tests();
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        let synth = app.song.device("subtractive_synth").unwrap();
        let mut unknown = app.song.device("chorus").unwrap();
        unknown.kind = "a_device_from_a_newer_version".into();
        let chorus = app.song.device("chorus").unwrap();
        let reverb = app.song.device("room_reverb").unwrap();
        let uids: Vec<u64> = [&synth, &unknown, &chorus, &reverb].iter().map(|d| d.uid).collect();
        app.song.tracks[t].devices = vec![synth, unknown, chorus, reverb];
        app.song.fix();
        app.finish_edit();
        let tr = TrackRef::Track(t);
        app.sel.set_track(tr);
        let mut h = crate::testui::Harness::new(2400.0, 320.0);
        let mut view = |ui: &mut egui::Ui| app.device_chain(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        assert_eq!(app.dev_rects.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![0, 2, 3], "the unknown device draws no panel");
        // the chorus (2) dragged past the reverb's middle: to the end
        let rev = app.dev_rects[2].1;
        app.dev_drag = Some((tr, 2));
        let mut view = |ui: &mut egui::Ui| app.device_chain(ui);
        h.frame(vec![egui::Event::PointerMoved(pos2(rev.right() - 5.0, rev.center().y))], &mut view);
        drop(view);
        let now: Vec<u64> = app.song.tracks[t].devices.iter().map(|d| d.uid).collect();
        assert_eq!(now, vec![uids[0], uids[1], uids[3], uids[2]], "the chorus went to the end");
    }
}

/// The clip editors as a person uses them (cycle 14): warp markers, envelopes, grey notes, arrow
/// keys, the loop brace and what is heard.
#[cfg(test)]
mod editor_use_tests {
    use super::*;
    use crate::model::{Clip, Note};
    use crate::testui::Harness;

    fn note(pitch: u8, start: f64, len: f64) -> Note {
        Note { pitch, start, len, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }
    }

    /// `clip` on a new track's Arrangement lane, picked, in the clip editor, drawn twice.
    fn shown(clip: Clip, tab: u8) -> (App, Harness, usize) {
        let mut app = App::for_tests();
        let kind = if clip.is_audio() { TrackKind::Audio } else { TrackKind::Midi };
        let t = app.song.add_track(kind, 0);
        let len = clip.length;
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, len, clip)];
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.detail = DetailMode::Clip;
        app.clip_tab = tab;
        app.clip_env_target = AutoTarget::Volume;
        let mut h = Harness::new(1400.0, 500.0);
        frame(&mut app, &mut h, vec![]);
        frame(&mut app, &mut h, vec![]);
        app.finish_edit();
        (app, h, t)
    }

    fn frame(app: &mut App, h: &mut Harness, events: Vec<egui::Event>) {
        h.frame(events, &mut |ui: &mut egui::Ui| draw(app, ui));
    }

    fn draw(app: &mut App, ui: &mut egui::Ui) {
        app.release_stuck_notes(ui.ctx());
        app.detail_view(ui)
    }

    fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        crate::testui::button(pos, pressed)
    }

    fn click(app: &mut App, h: &mut Harness, at: egui::Pos2) {
        h.click(at, false, &mut |ui: &mut egui::Ui| draw(app, ui));
    }

    fn clip_of(app: &App, t: usize) -> &Clip {
        &app.song.tracks[t].arrangement[0].clip
    }

    /// A double-click on a warp marker takes it away, on the sixteenth grid or off it (#1143).
    #[test]
    fn a_double_click_takes_a_warp_marker_away() {
        for beat in [2.0, 1.1] {
            let mut c = Clip::midi("loop", [90, 90, 90], 4.0);
            let data = crate::model::AudioData::new(48_000.0, vec![vec![0.1; 96_000]; 2]);
            c.audio = Some(crate::model::AudioRef { path: "loop.wav".into(), data: Some(std::sync::Arc::new(data)) });
            c.warp = true;
            c.warp_bpm = 120.0;
            c.warp_markers = vec![[0.0, 0.0], [beat, beat * 0.5], [3.5, 1.75]];
            let (mut app, mut h, t) = shown(c, 0);
            let at = h.rect_of(Id::new(("warpmk", 1usize))).expect("the marker").center();
            for _ in 0..2 {
                click(&mut app, &mut h, at);
            }
            let left: Vec<f64> = clip_of(&app, t).warp_markers.iter().map(|m| m[0]).collect();
            assert_eq!(left, [0.0, 3.5], "the marker at {beat}");
            // (elsewhere a double-click still adds one; a while later, or it is a third click)
            for _ in 0..12 {
                frame(&mut app, &mut h, vec![]);
            }
            let bg = h.rect_of(Id::new("warp_bg")).expect("the waveform");
            let at = egui::pos2(bg.left() + bg.width() * 0.25, bg.center().y);
            for _ in 0..2 {
                click(&mut app, &mut h, at);
            }
            assert_eq!(clip_of(&app, t).warp_markers.len(), 3);
        }
    }

    fn enveloped(values: &[f32], unlinked: f64) -> Clip {
        let mut c = Clip::midi("e", [90, 90, 90], (values.len() - 1) as f64);
        let points = values.iter().enumerate().map(|(k, v)| AutoPoint { beat: k as f64, value: *v, curve: 0.0 }).collect();
        c.envelopes = vec![AutoLane { target: AutoTarget::Volume, points, unlinked }];
        c
    }

    /// Alt let go in the middle of bending a line: the line stays what is bent, and the point
    /// dragged last stays where it is (#1144).
    #[test]
    fn letting_go_of_alt_while_bending_moves_no_point() {
        let (mut app, mut h, t) = shown(enveloped(&[0.5, 0.5, 0.2, 0.8, 0.2], 0.0), 1);
        let area = h.rect_of(Id::new("cenv_area")).expect("the envelope");
        let at = |beat: f32, v: f32| egui::pos2(area.left() + area.width() * beat / 4.0, area.bottom() - v * area.height());
        let drag = |app: &mut App, h: &mut Harness, from: egui::Pos2, to: egui::Pos2, alt: (bool, bool)| {
            h.mods.alt = alt.0;
            frame(app, h, vec![egui::Event::PointerMoved(from)]);
            frame(app, h, vec![button(from, true)]);
            // (the drag starts where the pointer is once it has moved far enough: still near)
            frame(app, h, vec![egui::Event::PointerMoved(from + vec2(0.0, if to.y < from.y { -6.5 } else { 6.5 }))]);
            frame(app, h, vec![egui::Event::PointerMoved(from.lerp(to, 0.5))]);
            h.mods.alt = alt.1;
            frame(app, h, vec![egui::Event::PointerMoved(to)]);
            frame(app, h, vec![button(to, false)]);
            h.mods.alt = false;
            frame(app, h, vec![]);
        };
        // point 1 dragged first
        drag(&mut app, &mut h, at(1.0, 0.5), at(1.0, 0.7), (false, false));
        let before = clip_of(&app, t).envelopes[0].points.clone();
        assert!((before[1].value - 0.7).abs() < 0.02, "point 1 moved: {before:?}");
        // then the line between points 2 and 3 bent, Alt let go first
        drag(&mut app, &mut h, at(2.5, 0.9), at(2.5, 0.5), (true, false));
        let after = &clip_of(&app, t).envelopes[0].points;
        assert!(after[2].curve.abs() > 0.1, "the line is bent: {after:?}");
        for (a, b) in after.iter().zip(&before) {
            assert_eq!((a.beat, a.value), (b.beat, b.value), "no point moved: {after:?}");
        }
    }

    /// The playhead over an envelope with a loop of its own runs round that loop (#1145).
    #[test]
    fn an_unlinked_envelopes_playhead_runs_in_its_own_loop() {
        let mut c = enveloped(&[0.5, 0.5, 0.5, 0.5, 0.5], 4.0);
        c.length = 16.0;
        let (mut app, h, t) = shown(c, 1);
        app.rv.playing = true;
        app.rv.beat = 9.0;
        let area = h.rect_of(Id::new("cenv_area")).expect("the envelope");
        let mut clip = clip_of(&app, t).clone();
        let whole = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 500.0));
        // (drawn in a place of its own: its area is asked for again there)
        let ctx = egui::Context::default();
        let mut at = None;
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(whole), ..Default::default() }, |ui| {
                let _ = app.clip_envelopes(ui, whole, &mut clip, ClipSel::Arr(t, 0));
                at = ui.ctx().read_response(Id::new("cenv_area")).map(|r| r.rect);
            });
            out.textures_delta.clear();
            if let Some(a) = at {
                let x = a.left() + a.width() / 4.0;
                let white = crate::theme::g(255);
                let lines: Vec<f32> = out
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::LineSegment { points, stroke } if stroke.color == white && points[0].x == points[1].x => Some(points[0].x),
                        _ => None,
                    })
                    .collect();
                assert!(lines.iter().any(|l| (l - x).abs() < 1.0), "beat 9 is beat 1 of its third time round: {lines:?}, wanted {x}");
            }
        }
        assert!(at.is_some() && area.width() > 0.0);
    }

    /// Arrow keys move the picked notes together: at the edge none is left behind, so the way
    /// back brings the phrase back (#1147); a press that moves nothing is no edit (#1166).
    #[test]
    fn arrow_keys_keep_a_phrases_shape() {
        let mut c = Clip::midi("n", [90, 90, 90], 8.0);
        c.notes = vec![note(120, 0.5, 1.0), note(125, 1.5, 0.5)];
        let (mut app, mut h, t) = shown(c, 0);
        app.pr_grid = 1.0;
        app.pr_focus = true;
        app.sel.set_notes(vec![0, 1]);
        let key = |app: &mut App, h: &mut Harness, key: egui::Key, shift: bool| {
            h.mods.shift = shift;
            let modifiers = h.mods;
            app.pr_focus = true;
            frame(app, h, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            frame(app, h, vec![egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers }]);
            app.finish_edit();
        };
        let at = |app: &App| clip_of(app, t).notes.iter().map(|n| (n.pitch, n.start, n.len)).collect::<Vec<_>>();
        key(&mut app, &mut h, egui::Key::ArrowLeft, false);
        assert_eq!(at(&app), [(120, 0.0, 1.0), (125, 1.0, 0.5)], "half a beat for both");
        let steps = app.undo_steps().0;
        key(&mut app, &mut h, egui::Key::ArrowLeft, false);
        key(&mut app, &mut h, egui::Key::ArrowUp, true);
        assert_eq!((at(&app), app.undo_steps().0), (vec![(120, 0.0, 1.0), (125, 1.0, 0.5)], steps), "no room: no edit");
        key(&mut app, &mut h, egui::Key::ArrowUp, false);
        key(&mut app, &mut h, egui::Key::ArrowUp, false);
        key(&mut app, &mut h, egui::Key::ArrowUp, false);
        assert_eq!(at(&app).iter().map(|n| n.0).collect::<Vec<_>>(), [122, 127], "the chord keeps its shape");
    }

    /// With two clips picked, a click on the piano keys at the height of the other clip's long
    /// note keeps the editor where it is; one on the note in the grid goes to its clip (#1146).
    #[test]
    fn only_a_click_in_the_grid_goes_to_the_other_clip() {
        let mut c = Clip::midi("mine", [90, 90, 90], 8.0);
        c.notes = vec![note(60, 0.0, 1.0)];
        let (mut app, mut h, t) = shown(c, 0);
        let mut o = Clip::midi("other", [90, 90, 90], 8.0);
        o.notes = (40..80).map(|p| note(p, 0.0, 8.0)).collect();
        let u = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        app.song.tracks[u].arrangement = vec![ArrClip::new(0.0, 8.0, o)];
        app.changed();
        app.finish_edit();
        // (scrolled, so the grey notes start left of the grid)
        app.pr_zoom = 4.0;
        app.pr_scroll = 2.0;
        app.sel.set_multi(vec![(t, 0), (u, 0)]);
        frame(&mut app, &mut h, vec![]);
        frame(&mut app, &mut h, vec![]);
        app.pr_scroll = 2.0;
        frame(&mut app, &mut h, vec![]);
        let grid = h.rect_of(Id::new("pr_bg")).expect("the grid");
        for dx in [5.0, 20.0, 40.0] {
            click(&mut app, &mut h, egui::pos2(grid.left() - dx, grid.center().y));
            assert_eq!(app.sel.clip(), Some(ClipSel::Arr(t, 0)), "{dx} left of the grid");
        }
        click(&mut app, &mut h, grid.center());
        assert_eq!(app.sel.clip(), Some(ClipSel::Arr(u, 0)), "in the grid");
    }

    /// Several notes dragged past the start, or past the highest or lowest note, stop together as
    /// they stand to each other, and come back as they were: each stopped by itself, which made a
    /// chord one note (#1279).
    #[test]
    fn dragged_notes_keep_their_distances_at_the_edges() {
        for (dx, dy, want) in [
            (-900.0, 0.0, [(0.0, 124), (0.5, 120), (1.5, 117)]),
            (0.0, -400.0, [(1.0, 127), (1.5, 123), (2.5, 120)]),
            (0.0, 4000.0, [(1.0, 7), (1.5, 3), (2.5, 0)]),
        ] {
            let mut c = Clip::midi("chord", [90, 90, 90], 8.0);
            c.notes = vec![note(124, 1.0, 1.0), note(120, 1.5, 1.0), note(117, 2.5, 1.0)];
            let was: Vec<(f64, u8)> = c.notes.iter().map(|n| (n.start, n.pitch)).collect();
            let (mut app, mut h, t) = shown(c, 0);
            app.pr_grid = 0.25;
            app.pr_top = 127.0;
            app.sel.set_notes(vec![0, 1, 2]);
            frame(&mut app, &mut h, vec![]);
            let at = h.rect_of(Id::new(("note", 1usize))).expect("the note").center();
            frame(&mut app, &mut h, vec![egui::Event::PointerMoved(at)]);
            frame(&mut app, &mut h, vec![button(at, true)]);
            // (the drag begins a few pixels on, where the pointer is first seen to have moved)
            let at = at + vec2(dx, dy).normalized() * 7.0;
            let to = at + vec2(dx, dy);
            for k in 0..=8 {
                frame(&mut app, &mut h, vec![egui::Event::PointerMoved(at + vec2(dx, dy) * (k as f32 / 8.0))]);
            }
            let now = |app: &App| clip_of(app, t).notes.iter().map(|n| (n.start, n.pitch)).collect::<Vec<_>>();
            assert_eq!(now(&app), want, "dragged {dx}, {dy}");
            // (still held, back to where it began: nothing was lost)
            frame(&mut app, &mut h, vec![egui::Event::PointerMoved(at)]);
            assert_eq!(now(&app), was, "and back");
            frame(&mut app, &mut h, vec![egui::Event::PointerMoved(to)]);
            frame(&mut app, &mut h, vec![button(to, false)]);
            frame(&mut app, &mut h, vec![]);
            assert_eq!(now(&app), want, "let go there");
        }
    }

    /// Warp markers a 1/64 beat apart, or closer: one dragged between them stays between them, and
    /// the first one goes to the clip's start (#1260).
    #[test]
    fn a_dragged_warp_marker_never_passes_its_neighbours() {
        let drag = |len: f64, markers: Vec<[f64; 2]>, k: usize, to: f32| {
            let mut c = Clip::midi("loop", [90, 90, 90], len);
            let data = crate::model::AudioData::new(48_000.0, vec![vec![0.1; 96_000]; 2]);
            c.audio = Some(crate::model::AudioRef { path: "loop.wav".into(), data: Some(std::sync::Arc::new(data)) });
            c.warp = true;
            c.warp_bpm = 120.0;
            c.warp_markers = markers;
            let (mut app, mut h, t) = shown(c, 0);
            let from = h.rect_of(Id::new(("warpmk", k))).expect("the marker").center();
            let bg = h.rect_of(Id::new("warp_bg")).expect("the waveform");
            let to = egui::pos2(bg.left() + bg.width() * to / len as f32, from.y);
            h.mods.shift = true;
            frame(&mut app, &mut h, vec![egui::Event::PointerMoved(from)]);
            frame(&mut app, &mut h, vec![button(from, true)]);
            for f in [0.25, 0.5, 1.0] {
                frame(&mut app, &mut h, vec![egui::Event::PointerMoved(from.lerp(to, f))]);
            }
            frame(&mut app, &mut h, vec![button(to, false)]);
            frame(&mut app, &mut h, vec![]);
            clip_of(&app, t).warp_markers.iter().map(|m| m[0]).collect::<Vec<_>>()
        };
        // no room between the first and the last: the middle one stays
        for to in [0.03, 0.2] {
            assert_eq!(drag(0.25, vec![[0.0, 0.0], [0.1, 0.05], [0.11, 0.055], [0.12, 0.06], [0.25, 0.125]], 2, to), [0.0, 0.1, 0.11, 0.12, 0.25], "to {to}");
        }
        // room there: it stops a 1/64 beat from the next
        assert_eq!(drag(4.0, vec![[0.0, 0.0], [1.0, 0.5], [3.0, 1.5]], 1, 3.8), [0.0, 3.0 - 1.0 / 64.0, 3.0]);
        // the first one, brought back to beat 0
        assert_eq!(drag(4.0, vec![[1.0, 0.0], [3.0, 1.5]], 0, -0.2), [0.0, 3.0]);
    }

    /// The insert mark set by a click in a long clip isn't there in the next clip: notes pasted
    /// into a short one landed far past its end (#1206).
    #[test]
    fn the_insert_mark_stays_with_its_clip() {
        let long = Clip::midi("long", [90, 90, 90], 16.0);
        let (mut app, mut h, t) = shown(long, 0);
        app.pr_grid = 1.0;
        app.pr_focus = true;
        app.set_clipboard(crate::app::Clipboard::Notes(vec![note(60, 0.0, 1.0)]));
        let short = Clip::midi("short", [90, 90, 90], 4.0);
        app.song.tracks[t].arrangement.push(ArrClip::new(16.0, 4.0, short));
        app.changed();
        app.finish_edit();
        frame(&mut app, &mut h, vec![]);
        let grid = h.rect_of(Id::new("pr_bg")).expect("the grid");
        let at = egui::pos2(grid.right() - 60.0, grid.center().y);
        frame(&mut app, &mut h, vec![egui::Event::PointerMoved(at)]);
        frame(&mut app, &mut h, vec![button(at, true)]);
        frame(&mut app, &mut h, vec![button(at, false)]);
        frame(&mut app, &mut h, vec![]);
        let starts = |app: &App, k: usize| app.song.tracks[t].arrangement[k].clip.notes.iter().map(|n| n.start).collect::<Vec<_>>();
        // the other clip, picked and shown: its notes go to its start
        app.sel.set_clip(Some(ClipSel::Arr(t, 1)));
        frame(&mut app, &mut h, vec![]);
        app.paste();
        assert_eq!(starts(&app, 1), [0.0]);
        // and back in the first, the mark is where it was put
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        frame(&mut app, &mut h, vec![]);
        app.paste();
        assert!(starts(&app, 0)[0] > 8.0, "{:?}", starts(&app, 0));
    }

    /// A note heard from the note editor ends when the mouse is let go, whatever is shown by
    /// then (#1150).
    #[test]
    fn a_heard_note_ends_when_the_editor_is_gone() {
        let mut app = App::for_tests();
        let ctx = egui::Context::default();
        let run = |app: &mut App, time: f64, events: Vec<egui::Event>| {
            ctx.run_ui(egui::RawInput { events, time: Some(time), focused: true, ..Default::default() }, |ui| app.release_stuck_notes(ui.ctx())).drop_without_applying_deltas();
            let evs: Vec<(u8, bool)> = app.engine.lock().live.drain(..).map(|e| (e.pitch, e.on)).collect();
            evs
        };
        let at = pos2(5.0, 5.0);
        run(&mut app, 0.0, vec![egui::Event::PointerMoved(at)]);
        run(&mut app, 0.1, vec![button(at, true)]);
        app.pr_audition = Some((7, 64, 0.1));
        app.pr_audition_held = true;
        assert!(run(&mut app, 1.0, vec![]).is_empty(), "held: it sounds on");
        assert_eq!(run(&mut app, 1.1, vec![button(at, false)]), [(64, false)]);
        assert!(app.pr_audition.is_none() && !app.pr_audition_held);
        // one that isn't held: a quarter second
        app.pr_audition = Some((7, 65, 2.0));
        assert!(run(&mut app, 2.1, vec![]).is_empty());
        assert_eq!(run(&mut app, 2.4, vec![]), [(65, false)]);
    }

    /// Pressing on the clip's loop brace and holding still is no edit; moving it is (#1166).
    #[test]
    fn a_loop_brace_held_still_is_no_edit() {
        let mut c = Clip::midi("n", [90, 90, 90], 8.0);
        c.loop_start = 2.0;
        c.length = 4.0;
        let (mut app, mut h, t) = shown(c, 0);
        app.pr_grid = 1.0;
        let brace = h.rect_of(Id::new("pr_loop_m")).expect("the brace").center();
        let changes = app.changes;
        frame(&mut app, &mut h, vec![egui::Event::PointerMoved(brace)]);
        frame(&mut app, &mut h, vec![button(brace, true)]);
        // (less than half a grid step)
        frame(&mut app, &mut h, vec![egui::Event::PointerMoved(brace + vec2(8.0, 0.0))]);
        frame(&mut app, &mut h, vec![egui::Event::PointerMoved(brace + vec2(9.0, 0.0))]);
        app.finish_edit();
        assert_eq!((app.changes, clip_of(&app, t).loop_start), (changes, 2.0));
        frame(&mut app, &mut h, vec![egui::Event::PointerMoved(brace + vec2(400.0, 0.0))]);
        frame(&mut app, &mut h, vec![button(brace + vec2(400.0, 0.0), false)]);
        app.finish_edit();
        assert!(clip_of(&app, t).loop_start > 2.0 && app.changes > changes, "a real move is one");
    }
}
