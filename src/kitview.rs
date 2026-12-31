//! The drum kit's rack view: a column of view buttons, a bank overview, a 4 x 4 pad grid
//! (each pad with mute, preview and solo), an optional chain list with each pad's routing and
//! mixing (receive note, choke group, level, pan, mute, solo) and the selected pad's own panel
//! (its sample's waveform, level, pan and tuning). Laid out after the person's workstation;
//! drawn and worded by AbleCraft.

use crate::app::{App, BrowserItem};
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, FontId, Id, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

const BTN_W: f32 = 22.0;
const BANK_W: f32 = 22.0;
const PAD_W: f32 = 64.0;
const CHAIN_W: f32 = 420.0;
const PANEL_W: f32 = 300.0;

/// A pad with a sample: AbleCraft's light grey, or a surface tinted toward the theme's accent.
#[allow(non_snake_case)]
fn PAD_FILLED() -> Color32 {
    if crate::theme::is_own() { Color32::from_rgb(168, 168, 168) } else { crate::theme::lerp(crate::theme::g(54), crate::theme::accent(), 0.22) }
}

/// A chain's colour band in the chain list: AbleCraft's amber, or the theme's lit colour.
#[allow(non_snake_case)]
fn CHAIN_BAND() -> Color32 {
    if crate::theme::is_own() { Color32::from_rgb(196, 150, 60) } else { crate::theme::hot() }
}

/// A chain's level field: AbleCraft's deep teal, or a dark tint of the accent.
#[allow(non_snake_case)]
fn LEVEL_FIELD() -> Color32 {
    if crate::theme::is_own() { Color32::from_rgb(28, 70, 78) } else { crate::theme::lerp(crate::theme::g(28), crate::theme::accent(), 0.25) }
}
#[allow(non_snake_case)]
fn PAD_SEL() -> Color32 {
    crate::theme::sel_row_or(Color32::from_rgb(112, 146, 158))
}
#[allow(non_snake_case)]
fn PAD_EMPTY() -> Color32 {
    crate::theme::g(62)
}
#[allow(non_snake_case)]
fn PAD_STRIP() -> Color32 {
    crate::theme::g(58)
}

/// How wide the kit's rack view is with its current panels open.
pub fn kit_width(d: &Device) -> f32 {
    8.0 + BTN_W + BANK_W + 4.0 * PAD_W + 8.0 + if d.show_chains { CHAIN_W } else { 0.0 } + if d.show_pad_panel { PANEL_W } else { 0.0 }
}

/// A pad's name: its sample's file name without the extension.
fn pad_name(d: &Device, i: usize) -> Option<String> {
    d.pads.get(i).and_then(|p| p.as_ref()).map(|a| std::path::Path::new(&a.path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())
}

fn mix_of(d: &Device, i: usize) -> PadMix {
    d.pad_mix.get(i).copied().unwrap_or_default()
}

fn mix_mut(d: &mut Device, i: usize) -> &mut PadMix {
    if d.pad_mix.len() < crate::fx::KIT_PADS {
        d.pad_mix.resize(crate::fx::KIT_PADS, PadMix::default());
    }
    &mut d.pad_mix[i]
}

/// Two-line wrap for a pad name (the grid's cells are narrow).
fn wrap2(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        return name.to_string();
    }
    match name.char_indices().filter(|(i, c)| *c == ' ' && *i <= max).map(|(i, _)| i).next_back() {
        Some(i) => format!("{}\n{}", &name[..i], name[i + 1..].chars().take(max).collect::<String>()),
        None => name.chars().take(max).collect(),
    }
}

impl App {
    /// A row of effect chips along `r` (a pad's own, a return chain's) in kit `kit`: which are
    /// shown, and where (`list_row`; the one being edited kept in view). `after`: where the row
    /// ends, for the + button.
    fn fx_chips(&self, ui: &egui::Ui, kit: u64, id: Id, r: Rect, devs: &[Device], after: &mut f32) -> Vec<(usize, Rect)> {
        let widths: Vec<f32> = devs.iter().map(|dv| (dv.display_name().len() as f32 * 6.0 + 22.0).clamp(46.0, 110.0)).collect();
        let edited = devs.iter().position(|dv| self.kit_fx_edit == Some((kit, dv.uid)));
        let shown = list_row(ui, id, r, &widths, edited);
        if let Some((_, last)) = shown.last() {
            *after = if shown.len() < devs.len() { r.right() } else { last.right() } + 3.0;
        }
        shown
    }

    /// Draws the kit's rack view in `body` (below the device title). Edits go into `nd`.
    pub(crate) fn kit_rack(&mut self, ui: &mut egui::Ui, body: Rect, d: &Device, nd: &mut Device, changed: &mut bool, track_uid: u64) {
        let p = ui.painter().clone();
        let mut live: Vec<(u8, bool)> = vec![];
        let x0 = body.left() + 4.0;

        // ---- view buttons: chain list, selected pad's panel
        let buttons: [(&str, bool, &str, &str); 2] = [
            ("\u{2261}", d.show_chains, "Chain List", "Shows every pad as a chain with its routing and mixing: the note it answers to, its choke group, level, pan, mute and solo."),
            ("\u{25AD}", d.show_pad_panel, "Pad Panel", "Shows the selected pad's sample and its own level, pan and tuning beside the pads."),
        ];
        for (k, (icon, on, name, help)) in buttons.iter().enumerate() {
            let br = Rect::from_center_size(pos2(x0 + BTN_W * 0.5, body.top() + 14.0 + k as f32 * 22.0), vec2(17.0, 17.0));
            let resp = crate::craftpress::press_sense(ui, Id::new(("kitbtn", d.uid, k)), br, "Kit", Sense::CLICK);
            p.circle_filled(br.center(), 8.5, if *on { ACCENT() } else if resp.hovered() { crate::theme::g(90) } else { crate::theme::g(66) });
            p.text(br.center(), Align2::CENTER_CENTER, *icon, FontId::proportional(11.0), if *on { crate::theme::on_fill(ACCENT()) } else { TEXT() });
            if resp.clicked() {
                if k == 0 {
                    nd.show_chains = !nd.show_chains;
                } else {
                    nd.show_pad_panel = !nd.show_pad_panel;
                }
                self.show_in_device(d.uid, |x| (x.show_chains, x.show_pad_panel) = (nd.show_chains, nd.show_pad_panel));
            }
            self.hint(&resp, name, help);
        }

        // ---- bank overview: all 128 notes as 8 blocks of 16, filled pads light; the 16 shown
        // in the grid are a lighter grey. Click a row to show it (and the three above); the wheel
        // over the pads moves the view a row at a time
        let bx = x0 + BTN_W + 2.0;
        let bank_h = (body.height() - 8.0) / 8.0;
        let view = (d.pad_view as usize).min(crate::fx::KIT_PADS - 16);
        let ov = Rect::from_min_size(pos2(bx, body.top() + 4.0), vec2(4.0 * 4.5, bank_h * 8.0));
        let oresp = ui.interact(ov, Id::new(("kitov", d.uid)), Sense::click_and_drag());
        for b in 0..8usize {
            let top = body.top() + 4.0 + (7 - b) as f32 * bank_h;
            for c in 0..16usize {
                let note = b * 16 + c;
                let (cx, cy) = (c % 4, 3 - c / 4);
                let cell = Rect::from_min_size(pos2(bx + cx as f32 * 4.5, top + 2.0 + cy as f32 * (bank_h - 4.0) / 4.0), vec2(3.5, ((bank_h - 4.0) / 4.0 - 1.0).max(1.0)));
                let shown = (view..view + 16).contains(&note);
                let filled = pad_name(d, note).is_some();
                p.rect_filled(cell, 0.0, if filled { crate::theme::g(200) } else if shown { crate::theme::g(110) } else { crate::theme::g(52) });
                if let Some(pp) = oresp.interact_pointer_pos()
                    && (oresp.clicked() || oresp.dragged()) && pp.y >= cell.top() - 1.0 && pp.y <= cell.bottom() + 1.0 && c % 4 == 0 {
                        let start = (note / 4 * 4).min(crate::fx::KIT_PADS - 16) as u8;
                        if start != nd.pad_view {
                            nd.pad_view = start;
                            self.show_in_device(d.uid, |x| x.pad_view = start);
                        }
                    }
            }
        }
        self.hint(&oresp, "Pad Overview", "All 128 pads (every note), 16 to a block, lowest at the bottom. Light: pads with a sample. Click or drag to choose which 16 the pads show.");

        // ---- the pads: pad 1 (C1) at the bottom left, like a pad controller
        let gx = bx + BANK_W + 2.0;
        let pad_h = (body.height() - 6.0) / 4.0;
        let drop_item = egui::DragAndDrop::payload::<BrowserItem>(ui.ctx()).map(|a| (*a).clone());
        let released = ui.input(|i| i.pointer.any_released());
        let pointer = ui.input(|i| i.pointer.hover_pos());
        // scrolling over the pads moves the shown bank a row (4 pads) a notch: counted from the
        // wheel's own events (a line is a notch, 40 points of a touchpad one), the rest carried to
        // the next. The smoothed scroll spreads a notch over several frames, under the threshold
        // it was held to in each - only a fast spin moved it, by several rows (#929).
        let grid_r = Rect::from_min_size(pos2(gx, body.top()), vec2(4.0 * PAD_W, body.height()));
        if ui.rect_contains_pointer(grid_r) {
            let notches: f32 = ui.input(|i| {
                i.events.iter().map(|e| match e {
                    egui::Event::MouseWheel { unit, delta, .. } => match unit {
                        egui::MouseWheelUnit::Point => delta.y / 40.0,
                        egui::MouseWheelUnit::Line => delta.y,
                        egui::MouseWheelUnit::Page => delta.y * 4.0,
                    },
                    _ => 0.0,
                }).sum()
            });
            let acc_id = Id::new(("kit_wheel", d.uid));
            let acc = ui.ctx().data(|m| m.get_temp::<f32>(acc_id)).unwrap_or(0.0) + notches;
            let steps = acc.trunc();
            ui.ctx().data_mut(|m| m.insert_temp(acc_id, acc - steps));
            if steps != 0.0 {
                let v = (view as i32 + 4 * steps as i32).clamp(0, crate::fx::KIT_PADS as i32 - 16) as u8;
                if v != nd.pad_view {
                    nd.pad_view = v;
                    self.show_in_device(d.uid, |x| x.pad_view = v);
                }
            }
        }
        for k in 0..16usize {
            let i = view + k;
            let (col, row) = (k % 4, 3 - k / 4);
            let pr = Rect::from_min_size(pos2(gx + col as f32 * PAD_W, body.top() + 2.0 + row as f32 * pad_h), vec2(PAD_W - 3.0, pad_h - 3.0));
            let strip = Rect::from_min_max(pos2(pr.left(), pr.bottom() - 14.0), pr.max);
            let name_r = Rect::from_min_max(pr.min, pos2(pr.right(), strip.top() - 1.0));
            let name = pad_name(d, i);
            let mix = mix_of(d, i);
            let sel = d.sel_pad == i;
            let note = crate::fx::KIT_BASE_NOTE + i as u8;
            let nresp = crate::craftpress::press_sense(ui, Id::new(("kitpad", d.uid, i)), name_r, "Pad", Sense::CLICK);
            let fill = if nresp.is_pointer_button_down_on() {
                ACCENT()
            } else if sel {
                PAD_SEL()
            } else if name.is_some() {
                PAD_FILLED()
            } else {
                PAD_EMPTY()
            };
            p.rect_filled(name_r, crate::theme::rr(1.0), fill);
            let label = name.clone().unwrap_or_default();
            let tcol = if mix.mute { crate::theme::g(110) } else if name.is_some() { crate::theme::on_fill(fill) } else { DIM() };
            p.with_clip_rect(name_r.shrink(1.0)).text(name_r.center(), Align2::CENTER_CENTER, wrap2(&label, 11), FontId::proportional(11.0), tcol);
            if nresp.clicked() {
                nd.sel_pad = i;
                self.show_in_device(d.uid, |x| x.sel_pad = i);
                if name.is_some() {
                    live.push((note, true));
                    live.push((note, false));
                }
            }
            // a sample dropped from the browser fills the pad
            if let (Some(BrowserItem::Sample(path)), Some(pp)) = (&drop_item, pointer)
                // (the part of the pad that shows: scrolled out of sight under the browser, it took
                // what was let go there - #1561)
                && pr.intersect(ui.clip_rect()).contains(pp) {
                    p.rect_stroke(pr.expand(1.0), crate::theme::rr(1.0), Stroke::new(1.5, ACCENT()), StrokeKind::Outside);
                    if released {
                        match load_audio(&path.to_string_lossy()) {
                            Ok(data) => {
                                if nd.pads.len() < crate::fx::KIT_PADS {
                                    nd.pads.resize(crate::fx::KIT_PADS, None);
                                }
                                nd.pads[i] = Some(AudioRef { path: path.to_string_lossy().into(), data: Some(data) });
                                nd.sel_pad = i;
                                *changed = true;
                                egui::DragAndDrop::clear_payload(ui.ctx());
                            }
                            Err(e) => self.status = e,
                        }
                    }
                }
            self.hint(
                &nresp,
                &format!("Pad {} ({})", i + 1, note_name(note)),
                if name.is_some() { "Click to select this pad and hear it. Drop a sample here to replace it." } else { "An empty pad. Drop a sample from the browser here to fill it." },
            );
            // mute, preview, solo
            p.rect_filled(strip, crate::theme::rr(1.0), PAD_STRIP());
            let bw = strip.width() / 3.0;
            for k in 0..3 {
                let br = Rect::from_min_size(pos2(strip.left() + k as f32 * bw, strip.top()), vec2(bw, strip.height()));
                let resp = crate::craftpress::press_sense(ui, Id::new(("kitpadbtn", d.uid, i, k)), br, "Pad Button", Sense::CLICK);
                let lit = match k {
                    0 => mix.mute,
                    2 => mix.solo,
                    _ => resp.is_pointer_button_down_on(),
                };
                let lit_fill = if k == 2 { SOLO() } else { ACCENT() };
                if lit {
                    p.rect_filled(br.shrink(1.0), crate::theme::rr(1.0), lit_fill);
                }
                let col = if lit { crate::theme::on_fill(lit_fill) } else { crate::theme::g(190) };
                match k {
                    0 => {
                        p.text(br.center(), Align2::CENTER_CENTER, "M", tiny(), col);
                    }
                    1 => play_triangle(&p, br.center(), 7.0, col),
                    _ => {
                        p.text(br.center(), Align2::CENTER_CENTER, "S", tiny(), col);
                    }
                }
                match k {
                    0 if resp.clicked() => {
                        let m = mix_mut(nd, i);
                        m.mute = !m.mute;
                        *changed = true;
                    }
                    1 if resp.clicked() && name.is_some() => {
                        live.push((note, true));
                        live.push((note, false));
                    }
                    2 if resp.clicked() => {
                        let m = mix_mut(nd, i);
                        m.solo = !m.solo;
                        *changed = true;
                    }
                    _ => {}
                }
                let (hn, hh) = match k {
                    0 => ("Pad Mute", "Silences this pad."),
                    1 => ("Pad Preview", "Plays this pad once."),
                    _ => ("Pad Solo", "Plays only the soloed pads."),
                };
                self.hint(&resp, hn, hh);
            }
        }
        let mut x = gx + 4.0 * PAD_W + 6.0;

        // ---- chain list: one row per filled pad, with its routing and mixing
        if d.show_chains {
            let cr = Rect::from_min_max(pos2(x, body.top() + 2.0), pos2(x + CHAIN_W - 6.0, body.bottom() - 2.0));
            p.rect_filled(cr, crate::theme::rr(2.0), crate::theme::g(40));
            let cols: [(&str, f32); 7] = [("Chain", 110.0), ("Receive", 54.0), ("Choke", 54.0), ("Vol", 58.0), ("Pan", 46.0), ("", 24.0), ("", 24.0)];
            let mut cx = cr.left() + 6.0;
            for (lab, w) in cols {
                p.text(pos2(cx, cr.top() + 9.0), Align2::LEFT_CENTER, lab, tiny(), DIM());
                cx += w;
            }
            let mut y = cr.top() + 20.0;
            let filled: Vec<usize> = (0..crate::fx::KIT_PADS).filter(|i| pad_name(d, *i).is_some()).collect();
            if filled.is_empty() {
                p.text(cr.center(), Align2::CENTER_CENTER, "Drop samples on the pads to make chains", tiny(), DIM());
            }
            // (the bottom keeps two rows for the kit's return chains)
            let list_bottom = cr.bottom() - 44.0;
            let row_h = ((list_bottom - y - 4.0) / filled.len().max(1) as f32).clamp(14.0, 19.0);
            // (more pads than rows: the list scrolls - the wheel over it, or the arrows by its
            // header - and follows the pad picked; the pads that didn't fit couldn't be reached
            // - #729)
            let fit = (((list_bottom - y) / row_h).floor().max(1.0)) as usize;
            let more = filled.len().saturating_sub(fit);
            let scroll_id = Id::new(("kitchain_first", d.uid));
            let (mut first, last_sel): (usize, usize) = ui.ctx().data(|m| m.get_temp(scroll_id)).unwrap_or((0, usize::MAX));
            if more > 0 {
                let list_r = Rect::from_min_max(pos2(cr.left(), y), pos2(cr.right(), list_bottom));
                let wheel: f32 = ui.input(|i| i.raw.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
                if wheel != 0.0 && ui.rect_contains_pointer(list_r) {
                    first = if wheel < 0.0 { first + 1 } else { first.saturating_sub(1) };
                }
                for (k, (glyph, down)) in [("\u{25B2}", false), ("\u{25BC}", true)].into_iter().enumerate() {
                    let ar = Rect::from_min_size(pos2(cr.right() - 38.0 + k as f32 * 18.0, cr.top() + 2.0), vec2(16.0, 14.0));
                    let can = if down { first < more } else { first > 0 };
                    let resp = crate::craftpress::press_sense(ui, Id::new(("kitchain_page", d.uid, k)), ar, "Chain Page", Sense::CLICK);
                    p.rect_filled(ar, crate::theme::rr(1.0), if resp.hovered() && can { crate::theme::g(70) } else { crate::theme::g(50) });
                    p.text(ar.center(), Align2::CENTER_CENTER, glyph, tiny(), if can { TEXT() } else { DIM() });
                    if resp.clicked() && can {
                        first = if down { first + fit.saturating_sub(1).max(1) } else { first.saturating_sub(fit.saturating_sub(1).max(1)) };
                    }
                    self.hint(&resp, if down { "More Chains Below" } else { "More Chains Above" }, "The list shows the chains that fit: scroll over it, or click here, for the others.");
                }
                // (a pad picked elsewhere - on the grid - comes into view)
                if d.sel_pad != last_sel
                    && let Some(at) = filled.iter().position(|&i| i == d.sel_pad) {
                        if at < first {
                            first = at;
                        } else if at >= first + fit {
                            first = at + 1 - fit;
                        }
                    }
            }
            first = first.min(more);
            ui.ctx().data_mut(|m| m.insert_temp(scroll_id, (first, d.sel_pad)));
            for i in filled.into_iter().skip(first) {
                if y + row_h > list_bottom {
                    break;
                }
                let mix = mix_of(d, i);
                let rr = Rect::from_min_size(pos2(cr.left() + 3.0, y), vec2(cr.width() - 6.0, row_h - 2.0));
                let sel = d.sel_pad == i;
                let mut cx = rr.left() + 3.0;
                // name: the pad's colour band, lit when selected
                let nr = Rect::from_min_size(pos2(cx - 2.0, rr.top()), vec2(106.0, rr.height()));
                let nresp = crate::craftpress::press_sense(ui, Id::new(("kitchain", d.uid, i)), nr, "Chain", Sense::CLICK);
                let band = if sel { PAD_SEL() } else { CHAIN_BAND() };
                p.rect_filled(nr, crate::theme::rr(1.0), band);
                p.with_clip_rect(nr.shrink(1.0)).text(pos2(nr.left() + 4.0, nr.center().y), Align2::LEFT_CENTER, pad_name(d, i).unwrap_or_default(), tiny(), crate::theme::on_fill(band));
                if nresp.clicked() {
                    nd.sel_pad = i;
                    self.show_in_device(d.uid, |x| x.sel_pad = i);
                }
                self.hint(&nresp, "Chain", "This pad's chain. Click to select the pad.");
                cx += 110.0;
                // receive: the note that plays this pad
                let field = |cx: f32, w: f32| Rect::from_min_size(pos2(cx, rr.top()), vec2(w - 4.0, rr.height()));
                let fr = field(cx, 54.0);
                p.rect_filled(fr, crate::theme::rr(1.0), crate::theme::g(28));
                p.text(pos2(fr.left() + 4.0, fr.center().y), Align2::LEFT_CENTER, note_name(crate::fx::KIT_BASE_NOTE + i as u8), tiny(), TEXT());
                cx += 54.0;
                // choke group: None or 1..16
                let fr = field(cx, 54.0);
                let cresp = crate::craftpress::press_sense(ui, Id::new(("kitchoke", d.uid, i)), fr, "Choke", Sense::CLICK);
                p.rect_filled(fr, crate::theme::rr(1.0), crate::theme::g(28));
                let label = if mix.choke == 0 { "None".to_string() } else { mix.choke.to_string() };
                p.text(pos2(fr.left() + 4.0, fr.center().y), Align2::LEFT_CENTER, label, tiny(), TEXT());
                if let Some(g) = choke_menu(&cresp, mix.choke) {
                    mix_mut(nd, i).choke = g;
                    *changed = true;
                }
                self.hint(&cresp, "Choke", "Pads in the same choke group cut each other off (an open hi-hat stopped by a closed one).");
                cx += 54.0;
                // level and pan: drag up or down, double-click resets
                for (k, w) in [(0usize, 58.0f32), (1, 46.0)] {
                    let fr = field(cx, w);
                    let resp = ui.interact(fr, Id::new(("kitmix", d.uid, i, k)), Sense::click_and_drag());
                    p.rect_filled(fr, crate::theme::rr(1.0), if k == 0 { LEVEL_FIELD() } else { crate::theme::g(28) });
                    let text = if k == 0 { format!("{} dB", fmt_db(mix.vol)) } else { fmt_pan(mix.pan) };
                    p.text(fr.center(), Align2::CENTER_CENTER, text, tiny(), TEXT());
                    if resp.dragged() {
                        let dv = -resp.drag_delta().y;
                        let m = mix_mut(nd, i);
                        if k == 0 {
                            m.vol = (m.vol + dv * 0.25).clamp(-70.0, 12.0);
                        } else {
                            m.pan = (m.pan + dv * 0.01).clamp(-1.0, 1.0);
                        }
                        *changed = true;
                    }
                    if resp.double_clicked() {
                        let m = mix_mut(nd, i);
                        if k == 0 {
                            m.vol = 0.0;
                        } else {
                            m.pan = 0.0;
                        }
                        *changed = true;
                    }
                    self.hint(&resp, if k == 0 { "Chain Volume" } else { "Chain Pan" }, "Drag up or down; double-click resets.");
                    cx += w;
                }
                // mute and solo
                for k in 0..2 {
                    let br = Rect::from_min_size(pos2(cx, rr.top()), vec2(20.0, rr.height()));
                    let resp = crate::craftpress::press_sense(ui, Id::new(("kitms", d.uid, i, k)), br, "Pad Mute or Solo", Sense::CLICK);
                    let on = if k == 0 { !mix.mute } else { mix.solo };
                    let bf = if on { if k == 0 { ACCENT() } else { SOLO() } } else { crate::theme::g(50) };
                    p.rect_filled(br, crate::theme::rr(1.0), bf);
                    p.text(br.center(), Align2::CENTER_CENTER, if k == 0 { "\u{25C9}" } else { "S" }, tiny(), if on { crate::theme::on_fill(bf) } else { TEXT() });
                    if resp.clicked() {
                        let m = mix_mut(nd, i);
                        if k == 0 {
                            m.mute = !m.mute;
                        } else {
                            m.solo = !m.solo;
                        }
                        *changed = true;
                    }
                    self.hint(&resp, if k == 0 { "Chain On" } else { "Chain Solo" }, if k == 0 { "Lit while the pad plays; click to silence it." } else { "Plays only the soloed pads." });
                    cx += 24.0;
                }
                y += row_h;
            }
            // the kit's own return chains A and B: effects the pads' sends feed (a room for all
            // the drums, say), mixed back into the kit
            let ry = list_bottom + 2.0;
            p.line_segment([pos2(cr.left() + 4.0, ry), pos2(cr.right() - 4.0, ry)], Stroke::new(1.0, LINE()));
            if nd.kit_returns.len() < 2 {
                nd.kit_returns.resize_with(2, Default::default);
                nd.kit_returns[0].name = "Return A".into();
                nd.kit_returns[1].name = "Return B".into();
            }
            for k in 0..2usize {
                let row = Rect::from_min_size(pos2(cr.left() + 4.0, ry + 4.0 + k as f32 * 19.0), vec2(cr.width() - 8.0, 17.0));
                p.text(pos2(row.left() + 2.0, row.center().y), Align2::LEFT_CENTER, ["Return A", "Return B"][k], tiny(), DIM());
                let mut fx_x = row.left() + 58.0;
                let devs = d.kit_returns.get(k).map(|c| c.devices.clone()).unwrap_or_default();
                let mut remove: Option<u64> = None;
                for (j, chip) in self.fx_chips(ui, d.uid, Id::new(("kitret_scroll", d.uid, k)), Rect::from_min_max(pos2(fx_x, row.top()), pos2(row.right() - 24.0, row.top() + 16.0)), &devs, &mut fx_x) {
                    let dv = &devs[j];
                    let name = dv.display_name();
                    let editing = self.kit_fx_edit == Some((d.uid, dv.uid));
                    p.rect_filled(chip, crate::theme::rr(2.0), if editing { crate::theme::g(76) } else { crate::theme::g(56) });
                    let dot = pos2(chip.left() + 7.0, chip.center().y);
                    p.circle_filled(dot, 3.5, if dv.on { ACCENT() } else { crate::theme::g(90) });
                    let onr = crate::craftpress::press_sense(ui, Id::new(("kitret_on", d.uid, k, j)), Rect::from_center_size(dot, vec2(12.0, 14.0)), "Return On", Sense::CLICK);
                    // (by the effect's id: the edited kit's chains may have moved this pass -
                    // #626, as #530 for the pads)
                    if onr.clicked()
                        && let Some(x) = nd.kit_returns.get_mut(k).and_then(|r| r.devices.iter_mut().find(|x| x.uid == dv.uid)) {
                            x.on = !dv.on;
                            *changed = true;
                        }
                    p.with_clip_rect(chip.shrink(1.0)).text(pos2(chip.left() + 13.0, chip.center().y), Align2::LEFT_CENTER, &name, tiny(), if dv.on { TEXT() } else { DIM() });
                    let r = crate::craftpress::press_sense(ui, Id::new(("kitret", d.uid, k, j)), Rect::from_min_max(pos2(chip.left() + 12.0, chip.top()), chip.max), "Return", Sense::CLICK);
                    if r.clicked() {
                        self.kit_fx_edit = if editing { None } else { Some((d.uid, dv.uid)) };
                    }
                    egui::Popup::context_menu(&r).style(crate::menus::dark_menu).show(|ui| {
                        if ui.button("Remove").clicked() {
                            remove = Some(dv.uid);
                            ui.close();
                        }
                    });
                    self.hint(&r, &name, "An effect on the kit's return chain: every pad's send to it plays through it. Click to edit, the dot switches it, right-click removes it.");
                }
                let ab = Rect::from_min_size(pos2(fx_x, row.top()), vec2(18.0, 16.0));
                let ar = crate::craftpress::press_sense(ui, Id::new(("kitret_add", d.uid, k)), ab, "Add Return Effect", Sense::CLICK);
                p.rect_filled(ab, crate::theme::rr(2.0), if ar.hovered() { crate::theme::g(76) } else { crate::theme::g(56) });
                p.text(ab.center(), Align2::CENTER_CENTER, "+", FontId::proportional(12.0), TEXT());
                self.hint(&ar, "Add Return Effect", "Puts an effect on this return chain; turn up a pad's Send in its pad panel to feed it.");
                let mut add: Option<&'static str> = None;
                egui::Popup::menu(&ar).style(crate::menus::themed_popup).show(|ui| {
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for info in crate::fx::effects().into_iter().filter(|i| crate::fx::chain_ok(i.id)) {
                            if ui.button(info.name).clicked() {
                                add = Some(info.id);
                                ui.close();
                            }
                        }
                    });
                });
                if let Some(id) = add
                    && let Some(dv) = self.device_from_item(&BrowserItem::Effect(id)) {
                        self.kit_fx_edit = Some((d.uid, dv.uid));
                        nd.kit_returns[k].devices.push(dv);
                        *changed = true;
                    }
                if let Some(u) = remove
                    && let Some(r) = nd.kit_returns.get_mut(k)
                    && let Some(j) = r.devices.iter().position(|x| x.uid == u) {
                        r.devices.remove(j);
                        *changed = true;
                    }
            }
            x += CHAIN_W;
        }

        // ---- the selected pad's own panel: sample, level, pan, tuning
        let pr = Rect::from_min_max(pos2(x, body.top() + 2.0), pos2(x + PANEL_W - 8.0, body.bottom() - 2.0));
        // the effect being edited, a pad's or a return chain's: its controls in a small window,
        // whether or not the Pad Panel shows (inside it, a return's effect couldn't be edited
        // with the panel hidden - #1180)
        if let Some((kit, fx_uid)) = self.kit_fx_edit.filter(|(k, _)| *k == d.uid) {
            // (a pad's effect, or one on the kit's returns: the returns come after the pads)
            let npads = nd.chains.len();
            let found = nd.chains.iter().chain(nd.kit_returns.iter()).enumerate().find_map(|(c, ch)| ch.devices.iter().position(|x| x.uid == fx_uid).map(|k| (c, k)));
            match found {
                Some((c, k)) => {
                    let mut open = true;
                    let chain_name = if c < npads { nd.chains[c].name.clone() } else { nd.kit_returns[c - npads].name.clone() };
                    let dev_name = if c < npads { nd.chains[c].devices[k].display_name() } else { nd.kit_returns[c - npads].devices[k].display_name() };
                    let title = format!("{chain_name} \u{00B7} {dev_name}");
                    let place = crate::craftdlg::Place::At(egui::Align2::LEFT_TOP, pos2(pr.left(), (pr.top() - 330.0).max(40.0)));
                    crate::craftdlg::tool_window(ui.ctx(), ("kitfx_win", kit, fx_uid), &title, &mut open, [260.0, 400.0], place, |ui| {
                        let dv = if c < npads { &mut nd.chains[c].devices[k] } else { &mut nd.kit_returns[c - npads].devices[k] };
                        if let Some(info) = dv.info() {
                            for (pk, pi) in info.params.iter().enumerate() {
                                let mut v = dv.params.get(pk).copied().unwrap_or(pi.default);
                                let r = ui.add(egui::Slider::new(&mut v, pi.min..=pi.max).text(pi.name).custom_formatter(|x, _| pi.format(x as f32)));
                                if r.changed() {
                                    if let Some(slot) = dv.params.get_mut(pk) {
                                        *slot = pi.clamp(v);
                                    }
                                    *changed = true;
                                }
                            }
                        }
                    });
                    if !open {
                        self.kit_fx_edit = None;
                    }
                }
                None => self.kit_fx_edit = None,
            }
        }
        if d.show_pad_panel {
            p.rect_filled(pr, crate::theme::rr(2.0), crate::theme::g(46));
            p.rect_stroke(pr, crate::theme::rr(2.0), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            let i = d.sel_pad.min(crate::fx::KIT_PADS - 1);
            let title = Rect::from_min_size(pr.min, vec2(pr.width(), 18.0));
            p.rect_filled(title, crate::theme::rr(2.0), crate::theme::g(64));
            let name = pad_name(d, i);
            p.with_clip_rect(title).text(pos2(title.left() + 6.0, title.center().y), Align2::LEFT_CENTER, format!("{}  \u{00B7}  {}", name.clone().unwrap_or_else(|| "Empty Pad".into()), note_name(crate::fx::KIT_BASE_NOTE + i as u8)), tiny(), TEXT());
            // the pad's own effects: a row of chips (click one to edit it, its dot switches it,
            // right-click removes it) and + to add one; the pad plays through them in order
            let fx_y = title.bottom() + 3.0;
            let ci = d.chains.iter().position(|c| c.key_lo as usize == i && c.key_hi as usize == i);
            let mut fx_x = pr.left() + 4.0;
            p.text(pos2(fx_x, fx_y + 8.0), Align2::LEFT_CENTER, "FX", tiny(), DIM());
            fx_x += 18.0;
            // (by the effect's id: the edited kit's chains may have moved this pass - #530)
            let mut remove_fx: Option<u64> = None;
            // (where the waveform ends and the knob row starts)
            let wave_bottom = pr.top() + 18.0 + (pr.height() - 18.0) * 0.5;
            if let Some(ci) = ci {
                let devs = &d.chains[ci].devices;
                for (k, cr) in self.fx_chips(ui, d.uid, Id::new(("kitfx_scroll", d.uid, i)), Rect::from_min_max(pos2(fx_x, fx_y), pos2(pr.right() - 26.0, fx_y + 16.0)), devs, &mut fx_x) {
                    let dv = &devs[k];
                    let name = dv.display_name();
                    let editing = self.kit_fx_edit == Some((d.uid, dv.uid));
                    p.rect_filled(cr, crate::theme::rr(2.0), if editing { crate::theme::g(76) } else { crate::theme::g(56) });
                    let dot = pos2(cr.left() + 7.0, cr.center().y);
                    p.circle_filled(dot, 3.5, if dv.on { ACCENT() } else { crate::theme::g(90) });
                    let onr = crate::craftpress::press_sense(ui, Id::new(("kitfx_on", d.uid, i, k)), Rect::from_center_size(dot, vec2(12.0, 14.0)), "Effect On", Sense::CLICK);
                    if onr.clicked()
                        && let Some(x) = nd.chains.iter_mut().flat_map(|c| c.devices.iter_mut()).find(|x| x.uid == dv.uid) {
                            x.on = !dv.on;
                            *changed = true;
                        }
                    p.with_clip_rect(cr.shrink(1.0)).text(pos2(cr.left() + 13.0, cr.center().y), Align2::LEFT_CENTER, &name, tiny(), if dv.on { TEXT() } else { DIM() });
                    let r = crate::craftpress::press_sense(ui, Id::new(("kitfx", d.uid, i, k)), Rect::from_min_max(pos2(cr.left() + 12.0, cr.top()), cr.max), "Effect", Sense::CLICK);
                    if r.clicked() {
                        self.kit_fx_edit = if editing { None } else { Some((d.uid, dv.uid)) };
                    }
                    egui::Popup::context_menu(&r).style(crate::menus::dark_menu).show(|ui| {
                        if ui.button("Remove").clicked() {
                            remove_fx = Some(dv.uid);
                            ui.close();
                        }
                    });
                    self.hint(&r, &name, "This pad's own effect. Click to edit it, the dot switches it on or off, right-click to remove it.");
                }
            }
            // the pad's sends to the kit's return chains A and B (drag up or down), one above the
            // other at the right of the knob row: on the effects' row, the chips and + ran under
            // them and clicks went to the wrong control (#728)
            for (k, lab) in ["A", "B"].iter().enumerate() {
                let sb = Rect::from_min_size(pos2(pr.right() - 4.0 - 44.0, wave_bottom + 10.0 + k as f32 * 20.0), vec2(44.0, 16.0));
                let v = mix_of(d, i).sends[k];
                let sr = ui.interact(sb, Id::new(("kitsend", d.uid, i, k)), Sense::click_and_drag());
                p.rect_filled(sb, crate::theme::rr(2.0), crate::theme::g(30));
                p.rect_filled(Rect::from_min_size(sb.min, vec2(sb.width() * v, sb.height())), crate::theme::rr(2.0), crate::theme::lerp(crate::theme::g(30), ACCENT(), 0.55));
                p.text(sb.center(), Align2::CENTER_CENTER, format!("{lab} {:.0}%", v * 100.0), tiny(), TEXT());
                if let Some(nv) = drag_or_reset(&sr, v, |v, d| v - d.y / 100.0 + d.x / 100.0, 0.0..=1.0, 0.0) {
                    mix_mut(nd, i).sends[k] = nv;
                    *changed = true;
                }
                self.hint(&sr, &format!("Send {lab}"), "How much of this pad goes to the kit's return chain (shown under the chain list). Drag up or down; double-click for none.");
            }
            let ab = Rect::from_min_size(pos2(fx_x, fx_y), vec2(18.0, 16.0));
            let ar = crate::craftpress::press_sense(ui, Id::new(("kitfx_add", d.uid, i)), ab, "Add Pad Effect", Sense::CLICK);
            p.rect_filled(ab, crate::theme::rr(2.0), if ar.hovered() { crate::theme::g(76) } else { crate::theme::g(56) });
            p.text(ab.center(), Align2::CENTER_CENTER, "+", FontId::proportional(12.0), TEXT());
            self.hint(&ar, "Add Pad Effect", "Puts an audio effect on this pad only (a reverb on the snare, a filter on the hats...); the pad plays through its effects before it joins the others.");
            let mut add_fx: Option<&'static str> = None;
            egui::Popup::menu(&ar).style(crate::menus::themed_popup).show(|ui| {
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for info in crate::fx::effects().into_iter().filter(|i| crate::fx::chain_ok(i.id)) {
                        if ui.button(info.name).clicked() {
                            add_fx = Some(info.id);
                            ui.close();
                        }
                    }
                });
            });
            if let Some(id) = add_fx
                && let Some(dv) = self.device_from_item(&BrowserItem::Effect(id)) {
                    let at = match nd.chains.iter().position(|c| c.key_lo as usize == i && c.key_hi as usize == i) {
                        Some(k) => k,
                        None => {
                            nd.chains.push(crate::model::Chain { name: name.unwrap_or_else(|| note_name(crate::fx::KIT_BASE_NOTE + i as u8)), key_lo: i as u8, key_hi: i as u8, ..Default::default() });
                            nd.chains.len() - 1
                        }
                    };
                    self.kit_fx_edit = Some((d.uid, dv.uid));
                    nd.chains[at].devices.push(dv);
                    *changed = true;
                }
            if let Some(uid) = remove_fx
                && let Some((ci, k)) = nd.chains.iter().enumerate().filter(|(_, c)| c.key_lo as usize == i && c.key_hi as usize == i).find_map(|(c, ch)| ch.devices.iter().position(|x| x.uid == uid).map(|k| (c, k))) {
                    nd.chains[ci].devices.remove(k);
                    if nd.chains[ci].devices.is_empty() {
                        nd.chains.remove(ci);
                    }
                    *changed = true;
                }
            let wr = Rect::from_min_max(pos2(pr.left() + 4.0, title.bottom() + 24.0), pos2(pr.right() - 4.0, wave_bottom));
            p.rect_filled(wr, crate::theme::rr(2.0), crate::theme::g(26));
            match d.pads.get(i).and_then(|p| p.as_ref()).and_then(|a| a.data.as_ref()) {
                Some(data) => {
                    let mid = wr.center().y;
                    let n = data.peaks.len().max(1);
                    for xx in 0..wr.width() as usize {
                        // (audio with no frames has no peaks: drawn flat, not a crash - #529)
                        let (lo, hi) = data.peaks.get((xx * n / wr.width().max(1.0) as usize).min(n - 1)).copied().unwrap_or((0.0, 0.0));
                        let px = wr.left() + xx as f32;
                        p.line_segment([pos2(px, mid - hi * wr.height() * 0.45), pos2(px, mid - lo * wr.height() * 0.45)], Stroke::new(1.0, ACCENT()));
                    }
                }
                None => match d.pads.get(i).and_then(|p| p.as_ref()).filter(|a| !a.path.is_empty()) {
                    // a pad whose sample file wasn't found: named, so it can be found again
                    Some(a) => crate::missing::draw_missing_audio(&p, wr, &a.path),
                    None => {
                        p.text(wr.center(), Align2::CENTER_CENTER, "Drop a sample on a pad", tiny(), DIM());
                    }
                },
            }
            // (the pad's own setting - what the knob writes - not where a macro has moved it,
            // and the chain list's range, so a quiet pad doesn't jump up when nudged)
            let mix = mix_of(d, i);
            let knobs: [(&str, f32, f32, f32, bool); 3] = [("Volume", mix.vol, -70.0, 12.0, false), ("Pan", mix.pan, -1.0, 1.0, true), ("Transpose", mix.tune, -24.0, 24.0, true)];
            let ky = wr.bottom() + 6.0;
            for (k, (lab, v, lo, hi, bip)) in knobs.iter().enumerate() {
                let cell = Rect::from_min_size(pos2(pr.left() + 6.0 + k as f32 * 70.0, ky), vec2(64.0, pr.bottom() - ky - 2.0));
                p.text(pos2(cell.center().x, cell.top() + 6.0), Align2::CENTER_CENTER, *lab, tiny(), DIM());
                let kr = Rect::from_center_size(pos2(cell.center().x, cell.top() + 30.0), vec2(30.0, 30.0));
                let def = if *bip { 0.5 } else { (0.0 - lo) / (hi - lo) };
                let mut t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
                let resp = knob_at(ui, Id::new(("kitknob", d.uid, i, k)), lab, kr, &mut t, def, ACCENT(), *bip);
                if resp.changed() {
                    let nv = lo + t * (hi - lo);
                    let m = mix_mut(nd, i);
                    match k {
                        0 => m.vol = nv,
                        1 => m.pan = nv,
                        _ => m.tune = nv.round(),
                    }
                    *changed = true;
                }
                let mapped: Vec<u8> = d.macro_maps.iter().filter(|m| m.chain == i && m.param == k).map(|m| m.mac).collect();
                let shown = if !mapped.is_empty() {
                    format!("Macro {}", mapped.iter().map(|m| (m + 1).to_string()).collect::<Vec<_>>().join(","))
                } else {
                    match k {
                        0 => format!("{} dB", fmt_db(mix.vol)),
                        1 => fmt_pan(mix.pan),
                        _ => format!("{:+.0} st", mix.tune),
                    }
                };
                p.text(pos2(cell.center().x, cell.top() + 54.0), Align2::CENTER_CENTER, shown, tiny(), if mapped.is_empty() { TEXT() } else { crate::theme::readable(ACCENT(), crate::theme::g(46), 3.0) });
                // right-click: map it to one of the kit's macros (the macro then moves it
                // across its whole travel)
                egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
                    for mac in 0..8u8 {
                        let on = mapped.contains(&mac);
                        if ui.selectable_label(on, format!("Map to Macro {}", mac + 1)).clicked() {
                            if on {
                                nd.macro_maps.retain(|m| !(m.mac == mac && m.chain == i && m.param == k));
                            } else {
                                nd.macro_maps.push(crate::model::MacroMap { mac, chain: i, dev: 0, param: k, lo: 0.0, hi: 1.0 });
                            }
                            *changed = true;
                            ui.close();
                        }
                    }
                });
                self.hint(&resp, &format!("Pad {lab}"), "This pad's own setting. Drag up or down; double-click resets. Right-click to map it to one of the kit's macros.");
            }
            // the choke group, as a small box at the end of the knob row
            let cb = Rect::from_min_size(pos2(pr.left() + 6.0 + 3.0 * 70.0, ky + 18.0), vec2(64.0, 18.0));
            p.text(pos2(cb.center().x, ky + 6.0), Align2::CENTER_CENTER, "Choke", tiny(), DIM());
            let cresp = crate::craftpress::press_sense(ui, Id::new(("kitpanelchoke", d.uid, i)), cb, "Choke", Sense::CLICK);
            p.rect_filled(cb, crate::theme::rr(2.0), crate::theme::g(28));
            p.text(cb.center(), Align2::CENTER_CENTER, if mix.choke == 0 { "None".to_string() } else { format!("Group {}", mix.choke) }, tiny(), TEXT());
            if let Some(g) = choke_menu(&cresp, mix.choke) {
                mix_mut(nd, i).choke = g;
                *changed = true;
            }
            self.hint(&cresp, "Choke", "Pads in the same choke group cut each other off.");
        }

        if !live.is_empty() {
            let mut rt = self.engine.lock();
            for (note, on) in live {
                rt.live.push(crate::engine::LiveEv { track: track_uid, on, pitch: note, vel: if on { 110 } else { 0 }, id: 0 });
            }
        }
    }
}

/// A pad's choke group list (None, Group 1..16) under `resp` when it is clicked; the group
/// picked, if one was.
fn choke_menu(resp: &egui::Response, current: u8) -> Option<u8> {
    let mut picked = None;
    egui::Popup::menu(resp).style(crate::menus::themed_popup).show(|ui| {
        for g in 0..=16u8 {
            let lab = if g == 0 { "None".to_string() } else { format!("Group {g}") };
            if ui.selectable_label(current == g, lab).clicked() {
                picked = Some(g);
                ui.close();
            }
        }
    });
    picked
}

/// The drum pad panel's Volume knob covers -70 to +12 dB, as the chain list does: a pad at
/// -50 dB nudged up stays near -50, it didn't jump to -36 (the knob's old floor) (#425).
#[cfg(test)]
mod pad_volume_tests {
    use super::*;

    #[test]
    fn a_quiet_pad_nudged_stays_quiet() {
        // (with a macro mapped to the pad's volume and turned up, the knob still starts from
        // the pad's own setting - what it writes - not where the macro put it)
        for with_macro in [false, true] {
            let mut app = App::for_tests();
            let t = app.song.tracks[0].uid;
            let mut kit = app.song.device("drum_kit").unwrap();
            kit.sel_pad = 0;
            mix_mut(&mut kit, 0).vol = -50.0;
            if with_macro {
                kit.macro_maps = vec![crate::model::MacroMap { mac: 0, chain: 0, dev: 0, param: 0, lo: 0.0, hi: 1.0 }];
                kit.set("macro1", 127.0);
            }
            let d = kit.clone();
            let mut nd = kit;
            let mut h = crate::testui::Harness::new(1200.0, 400.0);
            let body = h.area;
            let mut changed = false;
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            let k = h.rect_of(Id::new(("kitknob", d.uid, 0usize, 0usize))).expect("the pad's Volume knob").center();
            let button = crate::testui::button;
            h.frame(vec![egui::Event::PointerMoved(k)], &mut view);
            h.frame(vec![button(k, true)], &mut view);
            for s in 1..=6 {
                h.frame(vec![egui::Event::PointerMoved(k - vec2(0.0, s as f32 * 2.0))], &mut view);
            }
            h.frame(vec![button(k - vec2(0.0, 12.0), false)], &mut view);
            drop(view);
            let v = mix_of(&nd, 0).vol;
            assert!(v > -50.0 && v < -40.0, "nudged up a little from -50 dB (macro: {with_macro}): {v}");
        }
    }
}

/// One wheel notch over the kit's pads moves the bank one row (4 pads): a notch spread over
/// frames by the smoothed scroll never passed the threshold (#929).
#[cfg(test)]
mod pad_wheel_tests {
    use super::*;

    #[test]
    fn one_wheel_notch_moves_the_pads_one_row() {
        let mut app = App::for_tests();
        let t = app.song.tracks[0].uid;
        let kit = app.song.device("drum_kit").unwrap();
        let start = kit.pad_view;
        let d = kit.clone();
        let mut nd = kit;
        let mut h = crate::testui::Harness::new(1200.0, 400.0);
        let body = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let pad = h.rect_of(Id::new(("kitpad", d.uid, start as usize))).expect("the first shown pad").center();
        // one notch as a smooth-scrolling mouse sends it, eased over four frames: 40 points
        let part = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 10.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel };
        h.frame(vec![egui::Event::PointerMoved(pad)], &mut view);
        for _ in 0..4 {
            h.frame(vec![part.clone()], &mut view);
        }
        for _ in 0..6 {
            h.frame(vec![], &mut view);
        }
        drop(view);
        assert_eq!(nd.pad_view, start + 4, "one notch: one row up");
    }
}

/// A pad's effect removed from its menu while the edited kit's chains have moved this pass (a
/// chain put in front of it): the effect clicked goes, found by its id - not whatever sits at
/// its old place in another chain (#530).
#[cfg(test)]
mod pad_fx_remove_tests {
    use super::*;
    use crate::model::Chain;

    #[test]
    fn removing_a_pad_effect_finds_it_by_id() {
        let mut app = App::for_tests();
        let t = app.song.tracks[0].uid;
        let dev = |app: &mut App, k: &str| app.song.device(k).unwrap();
        let mut kit = dev(&mut app, "drum_kit");
        kit.chains = vec![Chain { name: "Pad 1".into(), key_lo: 0, key_hi: 0, devices: vec![dev(&mut app, "compressor"), dev(&mut app, "room_reverb")], ..Default::default() }];
        kit.sel_pad = 0;
        let d = kit.clone();
        let mut nd = kit;
        nd.chains.insert(0, Chain { name: "Pad 8".into(), key_lo: 7, key_hi: 7, devices: vec![dev(&mut app, "overdrive"), dev(&mut app, "color_limiter")], ..Default::default() });
        let mut h = crate::testui::Harness::new(1200.0, 400.0);
        let body = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let chip = h.rect_of(Id::new(("kitfx", d.uid, 0usize, 1usize))).expect("the reverb's chip");
        h.click(chip.center(), true, &mut view);
        assert!(h.click_label("Remove", &mut view), "the chip's menu: {:?}", h.labels());
        drop(view);
        let kinds = |c: &Chain| c.devices.iter().map(|x| x.kind.clone()).collect::<Vec<_>>();
        let pad = |n: u8| nd.chains.iter().find(|c| c.key_lo == n).unwrap();
        assert_eq!(kinds(pad(0)), vec!["compressor"], "the reverb went");
        assert_eq!(kinds(pad(7)), vec!["overdrive", "color_limiter"], "the other pad's chain is untouched");
    }

    /// A kit with more pads than the Chain List has rows: the list scrolls, with the wheel and
    /// its arrows, to the pads that didn't fit, and follows a pad picked on the grid (#729).
    #[test]
    fn the_chain_list_reaches_every_pad() {
        let mut app = App::for_tests();
        let t = app.song.tracks[0].uid;
        let mut kit = app.song.device("drum_kit").unwrap();
        kit.pads = (0..crate::fx::KIT_PADS).map(|k| Some(crate::model::AudioRef { path: format!("pad{k}.wav"), data: None })).collect();
        kit.show_chains = true;
        kit.sel_pad = 0;
        let d = kit.clone();
        let mut nd = kit;
        // a short device view: about nine rows fit
        let mut h = crate::testui::Harness::new(1400.0, 230.0);
        let body = h.area;
        let mut changed = false;
        let last = crate::fx::KIT_PADS - 1;
        let row = |h: &crate::testui::Harness, i: usize| h.rect_of(Id::new(("kitchain", d.uid, i)));
        {
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
        }
        assert!(row(&h, 0).is_some() && row(&h, last).is_none(), "the list starts at the top, the last pad below");
        // the arrow down pages on until the last pad shows
        let down = h.rect_of(Id::new(("kitchain_page", d.uid, 1usize))).expect("the arrow down").center();
        for _ in 0..crate::fx::KIT_PADS {
            if row(&h, last).is_some() {
                break;
            }
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
            h.click(down, false, &mut view);
        }
        assert!(row(&h, last).is_some(), "the last pad reached with the arrow");
        // the wheel over the list scrolls back up
        let over = row(&h, last).unwrap().center();
        for _ in 0..crate::fx::KIT_PADS {
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
            h.frame(vec![egui::Event::PointerMoved(over), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, 1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() }], &mut view);
        }
        {
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
            h.frame(vec![], &mut view);
        }
        assert!(row(&h, 0).is_some(), "the wheel brings the first pad back");
        // a pad picked on the grid comes into view
        let mut picked = d.clone();
        picked.sel_pad = last;
        {
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &picked, &mut nd, &mut changed, t);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
        }
        assert!(row(&h, last).is_some(), "the picked pad shows in the list");
    }

    /// A pad's effect chips and + stay clear of its Send A and B boxes on the same row, however
    /// long the effects' names (#728).
    #[test]
    fn pad_effect_chips_stay_clear_of_the_sends() {
        let mut app = App::for_tests();
        let t = app.song.tracks[0].uid;
        let mut named = |k: &str, name: &str| {
            let mut d = app.song.device(k).unwrap();
            d.preset = name.into();
            d
        };
        let fx = vec![named("compressor", "A Very Long Compressor Name"), named("room_reverb", "An Even Longer Reverb Name"), named("overdrive", "Third Long Effect Name")];
        let mut kit = app.song.device("drum_kit").unwrap();
        kit.chains = vec![Chain { name: "Pad 1".into(), key_lo: 0, key_hi: 0, devices: fx, ..Default::default() }];
        kit.sel_pad = 0;
        let d = kit.clone();
        let mut nd = kit;
        let mut h = crate::testui::Harness::new(1400.0, 400.0);
        let body = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let sends: Vec<Rect> = (0..2usize).map(|k| h.rect_of(Id::new(("kitsend", d.uid, 0usize, k))).expect("a send box")).collect();
        let plus = h.rect_of(Id::new(("kitfx_add", d.uid, 0usize))).expect("the + button");
        // (and clear of the pad's knobs too)
        let knobs: Vec<Rect> = (0..3usize).filter_map(|k| h.rect_of(Id::new(("kitknob", d.uid, 0usize, k)))).collect();
        assert_eq!(knobs.len(), 3, "the pad's three knobs");
        for s in &sends {
            assert!(!plus.intersects(*s), "+ {plus:?} under a send {s:?}");
            for k in 0..3usize {
                if let Some(c) = h.rect_of(Id::new(("kitfx", d.uid, 0usize, k))) {
                    assert!(!c.intersects(*s), "chip {k} {c:?} under a send {s:?}");
                }
            }
            for kn in &knobs {
                assert!(!kn.intersects(*s), "a knob {kn:?} under a send {s:?}");
            }
        }
        assert!(!sends[0].intersects(sends[1]), "the two sends apart");
    }

    /// Every effect on a pad, and on a kit's return, can be scrolled to and picked, with + clear of
    /// them; the effect being edited is in view (#1290).
    #[test]
    fn every_effect_on_a_pad_or_a_return_can_be_reached() {
        for ret in [false, true] {
            let mut app = App::for_tests();
            let t = app.song.tracks[0].uid;
            let fx: Vec<Device> = (0..7).map(|_| app.song.device("compressor").unwrap()).collect();
            let uids: Vec<u64> = fx.iter().map(|d| d.uid).collect();
            let mut kit = app.song.device("drum_kit").unwrap();
            let chain = Chain { name: "Pad 1".into(), key_lo: 0, key_hi: 0, devices: fx, ..Default::default() };
            kit.show_chains = true;
            if ret {
                kit.kit_returns = vec![chain, Chain::default()];
            } else {
                kit.chains = vec![chain];
            }
            kit.sel_pad = 0;
            let d = kit.clone();
            let mut nd = kit;
            let mut h = crate::testui::Harness::new(1400.0, 400.0);
            let body = h.area;
            let mut changed = false;
            let chip = |k: usize| if ret { Id::new(("kitret", d.uid, 0usize, k)) } else { Id::new(("kitfx", d.uid, 0usize, k)) };
            let (row, plus) = if ret { (Id::new(("kitret_scroll", d.uid, 0usize)), Id::new(("kitret_add", d.uid, 0usize))) } else { (Id::new(("kitfx_scroll", d.uid, 0usize)), Id::new(("kitfx_add", d.uid, 0usize))) };
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            assert!(h.rect_of(chip(6)).is_none(), "seven don't fit");
            for _ in 0..7 {
                if h.rect_of(chip(6)).is_some() {
                    break;
                }
                let a = h.rect_of(row.with("right")).unwrap_or_else(|| panic!("no arrow, ret {ret}: chips {:?}", (0..7).map(|k| h.rect_of(chip(k))).collect::<Vec<_>>())).center();
                h.click(a, false, &mut view);
            }
            let last = h.rect_of(chip(6)).expect("the last effect is reached");
            let (plus, arrows) = (h.rect_of(plus).expect("+"), h.rect_of(row.with("left")).unwrap().union(h.rect_of(row.with("right")).unwrap()));
            assert!(!plus.intersects(last) && !plus.intersects(arrows) && !arrows.intersects(last), "+ {plus:?}, arrows {arrows:?}, chip {last:?}");
            h.click(last.center(), false, &mut view);
            drop(view);
            assert_eq!(app.kit_fx_edit, Some((d.uid, uids[6])), "the last effect is picked");
            // another one picked elsewhere (its window, a new effect): its chip comes into view
            app.kit_fx_edit = Some((d.uid, uids[0]));
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            assert!(h.rect_of(chip(0)).is_some());
        }
    }
}

/// A kit return chain's effect switched or removed while the edited kit's return chain has
/// changed this pass: the effect clicked is the one changed, found by its id (#626).
#[cfg(test)]
mod kit_return_fx_tests {
    use super::*;
    use crate::model::Chain;

    /// A return's effect opens its window with the Pad Panel hidden too (#1180).
    #[test]
    fn a_returns_effect_opens_without_the_pad_panel() {
        for panel in [true, false] {
            let mut app = App::for_tests();
            let t = app.song.tracks[0].uid;
            let mut kit = app.song.device("drum_kit").unwrap();
            let reverb = app.song.device("room_reverb").unwrap();
            let first = reverb.info().unwrap().params[0].name;
            kit.kit_returns = vec![Chain { name: "Return A".into(), devices: vec![reverb], ..Default::default() }];
            kit.show_chains = true;
            kit.show_pad_panel = panel;
            let d = kit.clone();
            let mut nd = kit;
            let mut h = crate::testui::Harness::new(1200.0, 800.0);
            let body = Rect::from_min_max(pos2(0.0, 500.0), pos2(1200.0, 800.0));
            let mut changed = false;
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            assert!(h.find_all(first).is_empty(), "no window yet");
            let chip = h.rect_of(Id::new(("kitret", d.uid, 0usize, 0usize))).expect("the reverb's chip");
            h.click(chip.center(), false, &mut view);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            assert!(!h.find_all(first).is_empty(), "Pad Panel {panel}: its controls show: {:?}", h.labels());
        }
    }

    #[test]
    fn return_chain_effects_are_found_by_id() {
        let mut app = App::for_tests();
        let t = app.song.tracks[0].uid;
        let dev = |app: &mut App, k: &str| app.song.device(k).unwrap();
        let mut kit = dev(&mut app, "drum_kit");
        kit.chains = vec![Chain { name: "Pad 1".into(), key_lo: 0, key_hi: 0, ..Default::default() }];
        kit.kit_returns = vec![Chain { name: "A".into(), devices: vec![dev(&mut app, "compressor"), dev(&mut app, "room_reverb")], ..Default::default() }];
        kit.show_chains = true;
        kit.sel_pad = 0;
        let d = kit.clone();
        let kinds = |c: &Chain| c.devices.iter().map(|x| (x.kind.clone(), x.on)).collect::<Vec<_>>();
        // the compressor already went this pass: the reverb's switch and Remove still reach it
        for remove in [false, true] {
            let mut nd = kit.clone();
            nd.kit_returns[0].devices.remove(0);
            let mut h = crate::testui::Harness::new(1200.0, 400.0);
            let body = h.area;
            let mut changed = false;
            let mut view = |ui: &mut egui::Ui| app.kit_rack(ui, body, &d, &mut nd, &mut changed, t);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            if remove {
                let chip = h.rect_of(Id::new(("kitret", d.uid, 0usize, 1usize))).expect("the reverb's chip");
                h.click(chip.center(), true, &mut view);
                assert!(h.click_label("Remove", &mut view), "the chip's menu: {:?}", h.labels());
                drop(view);
                assert_eq!(kinds(&nd.kit_returns[0]), vec![], "the reverb went");
            } else {
                let dot = h.rect_of(Id::new(("kitret_on", d.uid, 0usize, 1usize))).expect("the reverb's switch");
                h.click(dot.center(), false, &mut view);
                drop(view);
                assert_eq!(kinds(&nd.kit_returns[0]), vec![("room_reverb".to_string(), false)], "the reverb switched off");
            }
        }
    }
}
