//! The rack's view in the Device View: beside its eight macro knobs, the list of its chains
//! (select one; mix view: On, Solo, volume and pan; key, velocity and chain zones; add,
//! duplicate or delete them; macro variations and Rand) and the selected
//! chain's devices as tabs (add one from a menu, switch it on or off, delete it), with the
//! picked device's controls as knobs underneath. A control's right-click maps it to one of the
//! rack's macros (the macro then moves it across its whole travel). Laid out and worded by
//! AbleCraft.

use crate::app::App;
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, FontId, Id, Rect, Sense, Stroke, pos2, vec2};

/// Where device `uid` is in rack `rack`'s chains (chain, place): the edits of the device section
/// find their device by its id, as the kit view does (#530, #626), not at the drawn rack's places,
/// which another edit in the same pass can have moved (#726).
fn dev_place(rack: &Device, uid: u64) -> Option<(usize, usize)> {
    rack.chains.iter().enumerate().find_map(|(c, ch)| ch.devices.iter().position(|x| x.uid == uid).map(|i| (c, i)))
}

/// Whether racks `d` (as drawn) and `nd` (as being edited) have the same chains: as many, each
/// with the same devices (by id).
fn same_chains(d: &Device, nd: &Device) -> bool {
    d.chains.len() == nd.chains.len() && d.chains.iter().zip(&nd.chains).all(|(a, b)| a.devices.iter().map(|x| x.uid).eq(b.devices.iter().map(|x| x.uid)))
}

/// Where the drawn rack's chain `ci` is in the rack being edited: the same place while the
/// chains are as drawn, else the chain holding the same devices (None for an empty chain, which
/// can't be told apart). Every chain-list edit finds its chain here, as the device edits find
/// their device by its id (`dev_place`): another edit in the same pass can have moved the chains,
/// and the drawn place edited another chain, or went past the end (#726, #860).
fn chain_in(d: &Device, nd: &Device, ci: usize) -> Option<usize> {
    if same_chains(d, nd) {
        return (ci < nd.chains.len()).then_some(ci);
    }
    let want: Vec<u64> = d.chains.get(ci)?.devices.iter().map(|x| x.uid).collect();
    if want.is_empty() {
        return None;
    }
    nd.chains.iter().position(|c| c.devices.iter().map(|x| x.uid).eq(want.iter().copied()))
}

/// How wide the rack's view is beside its macro knobs.
pub const RACK_VIEW_W: f32 = 600.0;

impl App {
    pub(crate) fn rack_view(&mut self, ui: &mut egui::Ui, body: Rect, d: &Device, nd: &mut Device, changed: &mut bool) {
        let p = ui.painter().with_clip_rect(body);
        p.rect_filled(body, crate::theme::rr(2.0), crate::theme::g(30));
        let chains_r = Rect::from_min_max(body.min + vec2(4.0, 4.0), pos2(body.left() + 214.0, body.bottom() - 4.0));
        let devs_r = Rect::from_min_max(pos2(chains_r.right() + 6.0, body.top() + 4.0), body.max - vec2(4.0, 4.0));

        // ---- the chains
        p.text(pos2(chains_r.left() + 2.0, chains_r.top() + 8.0), Align2::LEFT_CENTER, "Chains", FontId::proportional(11.5), TEXT());
        let add = Rect::from_min_size(pos2(chains_r.right() - 22.0, chains_r.top()), vec2(20.0, 16.0));
        let ar = crate::craftpress::press_sense(ui, Id::new(("rk_addch", d.uid)), add, "Add Chain", Sense::click());
        p.rect_filled(add, crate::theme::rr(3.0), if ar.hovered() { crate::theme::g(70) } else { crate::theme::g(48) });
        p.text(add.center(), Align2::CENTER_CENTER, "+", FontId::proportional(13.0), TEXT());
        if ar.clicked() {
            let k = nd.chains.len() + 1;
            nd.chains.push(Chain { name: format!("Chain {k}"), ..Chain::default() });
            nd.sel_chain = nd.chains.len() - 1;
            nd.sel_in_chain = 0;
            *changed = true;
        }
        self.hint(&ar, "Add Chain", "Adds an empty chain: put devices in it with Add Device. Every chain plays side by side and they are mixed together.");
        // Auto Select: the chain list follows the chain that takes the notes being played
        let asb = Rect::from_min_size(pos2(add.left() - 48.0, chains_r.top()), vec2(44.0, 16.0));
        let asr = crate::craftpress::press_sense(ui, Id::new(("rk_autosel", d.uid)), asb, "Auto Select", Sense::click());
        let asf = if d.auto_select { ACCENT() } else if asr.hovered() { crate::theme::g(70) } else { crate::theme::g(48) };
        p.rect_filled(asb, crate::theme::rr(3.0), asf);
        p.text(asb.center(), Align2::CENTER_CENTER, "Auto", FontId::proportional(10.5), if d.auto_select { crate::theme::btn_text(asf) } else { TEXT() });
        if asr.clicked() {
            nd.auto_select = !d.auto_select;
            *changed = true;
        }
        self.hint(&asr, "Auto Select", "When on, the chain list selects whichever chain takes the notes you play (by its key and velocity zones and the Chain Selector), so its devices show up as you play.");
        if d.auto_select
            && let Some(ci) = self.probes.get(&d.uid).and_then(|pr| pr.chain).filter(|ci| *ci < d.chains.len())
                && ci != d.sel_chain {
                    nd.sel_chain = ci;
                    nd.sel_in_chain = 0;
                    self.show_playing_chain(d.uid, ci);
                }
        // what the chain list shows: the mix (On, Solo, volume, pan), or one kind of zone
        let mode_id = Id::new(("rk_mode", d.uid));
        let mut mode: u8 = ui.ctx().data(|dd| dd.get_temp(mode_id).unwrap_or(0));
        let modes = ["Mix", "Key", "Vel", "Chain"];
        let tw = (chains_r.width() - 30.0) / 4.0;
        for (k, m) in modes.iter().enumerate() {
            let tr = Rect::from_min_size(pos2(chains_r.left() + k as f32 * (tw + 2.0), chains_r.top() + 19.0), vec2(tw, 15.0));
            let r = crate::craftpress::press(ui, Id::new(("rk_tab", d.uid, k)), tr, m, crate::craftpress::Kind::Tab, Some(mode as usize == k), false);
            let on = mode as usize == k;
            p.rect_filled(tr, crate::theme::rr(2.0), if on { ACCENT() } else if r.hovered() { crate::theme::g(62) } else { crate::theme::g(44) });
            p.text(tr.center(), Align2::CENTER_CENTER, *m, tiny(), if on { crate::theme::btn_text(ACCENT()) } else { TEXT() });
            if r.clicked() {
                mode = k as u8;
                ui.ctx().data_mut(|dd| dd.insert_temp(mode_id, mode));
            }
            let tip = match k {
                0 => "Each chain's On, Solo, volume and pan.",
                1 => "Key zones: the notes each chain hears. Drag a zone's edges or the zone itself; double-click for all notes.",
                2 => "Velocity zones: how hard a note must be played for each chain to hear it. Drag the edges or the zone; double-click for all.",
                _ => "Chain zones: the rack's Chain Selector (the marker on top) picks which chains play. Drag zones and the marker; right-click a zone for a fade at its edges.",
            };
            self.hint(&r, &format!("{m} View"), tip);
        }
        let rows_top = chains_r.top() + 40.0;
        if nd.chains.is_empty() {
            p.text(pos2(chains_r.left() + 4.0, rows_top + 10.0), Align2::LEFT_CENTER, "No chains yet: + adds one.", tiny(), DIM());
        }
        // in the Chain view, the selector above the zones
        let zone_x0 = chains_r.left() + 74.0;
        let zone_w = chains_r.right() - 2.0 - zone_x0;
        let v2x = |v: f32| zone_x0 + v.clamp(0.0, 127.0) / 127.0 * zone_w;
        let x2v = |x: f32| ((x - zone_x0) / zone_w * 127.0).clamp(0.0, 127.0);
        if mode == 3 && !d.chains.is_empty() {
            let sel = d.get("chain_sel").unwrap_or(0.0);
            let bar = Rect::from_min_max(pos2(zone_x0, rows_top - 4.0), pos2(zone_x0 + zone_w, rows_top + 2.0));
            p.rect_filled(bar, 0.0, crate::theme::g(36));
            let x = v2x(sel);
            p.add(egui::Shape::convex_polygon(vec![pos2(x - 5.0, bar.top() - 3.0), pos2(x + 5.0, bar.top() - 3.0), pos2(x, bar.bottom())], ACCENT(), Stroke::NONE));
            let sr = ui.interact(bar.expand2(vec2(4.0, 4.0)), Id::new(("rk_selector", d.uid)), Sense::click_and_drag());
            if let (true, Some(pp)) = (sr.dragged() || sr.clicked(), sr.interact_pointer_pos()) {
                nd.set("chain_sel", x2v(pp.x).round());
                *changed = true;
            }
            self.hint(&sr, "Chain Selector", &format!("{sel:.0}: the chains whose Chain zone covers it play. Drag it (it is also the rack's Chain Selector control, to automate or map)."));
        }
        let mut drop_chain: Option<usize> = None;
        let mut dup_chain: Option<usize> = None;
        let mut extract_chain: Option<usize> = None;
        let row_space = (chains_r.bottom() - 46.0 - rows_top).max(22.0);
        // (more chains than fit: the list scrolls - the wheel, or the arrows by the title - and
        // follows the selected chain; the ones below were never drawn, so couldn't be picked,
        // soloed or deleted - #790)
        let shown = (((row_space - 2.0) / 22.0).floor() as usize).max(1);
        let list_id = Id::new(("rk_chain_scroll", d.uid));
        let list_area = Rect::from_min_max(pos2(chains_r.left(), rows_top), pos2(chains_r.right(), rows_top + row_space));
        let first = list_first(ui, list_id, list_area, d.chains.len(), shown, Some(d.sel_chain));
        if d.chains.len() > shown {
            let up = Rect::from_min_size(pos2(chains_r.left() + 46.0, chains_r.top() + 1.0), vec2(16.0, 14.0));
            let down = Rect::from_min_size(pos2(up.right() + 2.0, up.top()), up.size());
            let last = (first + shown).min(d.chains.len());
            if list_arrow(ui, up, Id::new(("rk_chain_up", d.uid)), 0, first > 0) {
                list_scroll(ui, list_id, -1);
            }
            if list_arrow(ui, down, Id::new(("rk_chain_down", d.uid)), 1, last < d.chains.len()) {
                list_scroll(ui, list_id, 1);
            }
            p.text(pos2(down.right() + 4.0, down.center().y), Align2::LEFT_CENTER, format!("{}-{last}/{}", first + 1, d.chains.len()), tiny(), DIM());
        }
        for (ci, ch) in d.chains.iter().enumerate().skip(first).take(shown) {
            // (the chain this row edits, in the rack being edited - #860)
            let chain_k = chain_in(d, nd, ci);
            let row = Rect::from_min_size(pos2(chains_r.left(), rows_top + 4.0 + (ci - first) as f32 * 22.0), vec2(chains_r.width(), 20.0));
            let sel = d.sel_chain == ci;
            p.rect_filled(row, crate::theme::rr(2.0), if sel { crate::theme::g(66) } else { crate::theme::g(42) });
            let name_w = if mode == 0 { row.width() - 146.0 } else { 70.0 };
            let nr = Rect::from_min_size(row.min, vec2(name_w, row.height()));
            let resp = crate::craftpress::press_sense(ui, Id::new(("rk_ch", d.uid, ci)), nr, "Chain", Sense::click());
            p.with_clip_rect(nr.shrink(1.0)).text(pos2(nr.left() + 6.0, nr.center().y), Align2::LEFT_CENTER, &ch.name, small(), if ch.mute { DIM() } else { TEXT() });
            if resp.clicked()
                && let Some(k) = chain_k {
                    nd.sel_chain = k;
                    nd.sel_in_chain = 0;
                    *changed = true;
                }
            egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
                if ui.button("Duplicate Chain").clicked() {
                    dup_chain = Some(ci);
                    ui.close();
                }
                if ui.button("Delete Chain").clicked() {
                    drop_chain = Some(ci);
                    ui.close();
                }
                // its devices move out of the rack onto a new track of their own
                if ui.button("Extract Chain").clicked() {
                    extract_chain = Some(ci);
                    ui.close();
                }
            });
            if mode == 0 {
                // On (the chain's switch), Solo, volume and pan
                let mb = Rect::from_min_size(pos2(nr.right() + 2.0, row.top() + 2.0), vec2(18.0, 16.0));
                let mr = crate::craftpress::press_sense(ui, Id::new(("rk_mute", d.uid, ci)), mb, "Chain Activator", Sense::click());
                // (off, in the volume and pan fields' grey: in the rows' own grey the box vanished
                // on every row but the selected one)
                p.rect_filled(mb, crate::theme::rr(2.0), if !ch.mute { ACCENT() } else { crate::theme::g(28) });
                p.text(mb.center(), Align2::CENTER_CENTER, "On", FontId::proportional(9.5), if !ch.mute { crate::theme::btn_text(ACCENT()) } else { DIM() });
                if mr.clicked() {
                    if let Some(c) = chain_k.and_then(|k| nd.chains.get_mut(k)) {
                        c.mute = !ch.mute;
                    }
                    *changed = true;
                }
                let sb = Rect::from_min_size(pos2(mb.right() + 3.0, mb.top()), vec2(18.0, 16.0));
                let sr = crate::craftpress::press_sense(ui, Id::new(("rk_solo", d.uid, ci)), sb, "Chain Solo", Sense::click());
                p.rect_filled(sb, crate::theme::rr(2.0), if ch.solo { SOLO() } else { crate::theme::g(28) });
                p.text(sb.center(), Align2::CENTER_CENTER, "S", FontId::proportional(9.5), if ch.solo { crate::theme::btn_text(SOLO()) } else { DIM() });
                if sr.clicked() {
                    if let Some(c) = chain_k.and_then(|k| nd.chains.get_mut(k)) {
                        c.solo = !ch.solo;
                    }
                    *changed = true;
                }
                let vb = Rect::from_min_size(pos2(sb.right() + 3.0, mb.top()), vec2(54.0, 16.0));
                let vr = ui.interact(vb, Id::new(("rk_vol", d.uid, ci)), Sense::click_and_drag());
                p.rect_filled(vb, crate::theme::rr(2.0), crate::theme::g(28));
                p.text(vb.center(), Align2::CENTER_CENTER, format!("{} dB", fmt_db(ch.vol_db)), tiny(), TEXT());
                if let Some(x) = drag_or_reset(&vr, ch.vol_db, |v, d| v - d.y * 0.25, -70.0..=6.0, 0.0) {
                    if let Some(c) = chain_k.and_then(|k| nd.chains.get_mut(k)) {
                        c.vol_db = x;
                    }
                    *changed = true;
                }
                self.hint(&vr, "Chain Volume", "Drag up or down; double-click for 0 dB.");
                let pb = Rect::from_min_max(pos2(vb.right() + 3.0, mb.top()), pos2(row.right() - 2.0, mb.bottom()));
                let pr = ui.interact(pb, Id::new(("rk_pan", d.uid, ci)), Sense::click_and_drag());
                p.rect_filled(pb, crate::theme::rr(2.0), crate::theme::g(28));
                p.text(pb.center(), Align2::CENTER_CENTER, fmt_pan(ch.pan), tiny(), TEXT());
                if let Some(x) = drag_or_reset(&pr, ch.pan, |v, d| v + (d.x - d.y) / 100.0, -1.0..=1.0, 0.0) {
                    if let Some(c) = chain_k.and_then(|k| nd.chains.get_mut(k)) {
                        c.pan = x;
                    }
                    *changed = true;
                }
                self.hint(&pr, "Chain Pan", "Drag sideways or up and down; double-click to centre it.");
            } else {
                // a zone: its range on 0..127 (Chain view: its fades shown lighter)
                let (lo, hi) = match mode {
                    1 => (ch.key_lo, ch.key_hi),
                    2 => (ch.vel_lo, ch.vel_hi),
                    _ => (ch.sel_lo, ch.sel_hi),
                };
                let (lo, hi) = (lo.min(hi) as f32, lo.max(hi) as f32);
                let track = Rect::from_min_max(pos2(zone_x0, row.top() + 3.0), pos2(zone_x0 + zone_w, row.bottom() - 3.0));
                p.rect_filled(track, 0.0, crate::theme::g(30));
                if mode == 3 && ch.sel_fade > 0 {
                    let f = ch.sel_fade as f32;
                    p.rect_filled(Rect::from_min_max(pos2(v2x(lo - f), track.top()), pos2(v2x(hi + f), track.bottom())), 0.0, shade(ACCENT(), 0.35));
                }
                let zr = Rect::from_min_max(pos2(v2x(lo), track.top()), pos2(v2x(hi).max(v2x(lo) + 2.0), track.bottom()));
                p.rect_filled(zr, crate::theme::rr(1.0), if sel { ACCENT() } else { shade(ACCENT(), 0.7) });
                let zresp = ui.interact(track, Id::new(("rk_zone", d.uid, ci, mode)), Sense::click_and_drag());
                let grab_id = Id::new(("rk_zone_grab", d.uid, ci, mode));
                if zresp.drag_started()
                    && let Some(pp) = zresp.interact_pointer_pos() {
                        // 0 = low edge, 1 = high edge, 2 = the whole zone (with where it was
                        // grabbed). By where the button went down: the pointer has moved by the
                        // time this is a drag. The nearer edge; a zone too narrow to tell them
                        // apart opens the way it is dragged. (Kept as an f64 it was never found
                        // again below, and every drag moved the whole zone - #1291)
                        let at = ui.input(|i| i.pointer.press_origin()).unwrap_or(pp).x;
                        let (l, r) = ((at - zr.left()).abs(), (at - zr.right()).abs());
                        let high = if zr.width() < 8.0 { pp.x > at } else { r < l };
                        let what: f32 = if l.min(r) >= 5.0 { 2.0 } else if high { 1.0 } else { 0.0 };
                        ui.ctx().data_mut(|dd| dd.insert_temp(grab_id, (what, x2v(at) - lo)));
                    }
                if let (true, Some(pp)) = (zresp.dragged(), zresp.interact_pointer_pos()) {
                    let (what, off): (f32, f32) = ui.ctx().data(|dd| dd.get_temp(grab_id)).unwrap_or((2.0, 0.0));
                    let v = x2v(pp.x);
                    let (mut nlo, mut nhi) = (lo, hi);
                    if what == 0.0 {
                        nlo = v.min(hi);
                    } else if what == 1.0 {
                        nhi = v.max(lo);
                    } else {
                        let w = hi - lo;
                        // (a velocity zone begins at 1: at the left edge its low end was held
                        // there and its high end wasn't, so it shrank every frame - #1393)
                        let first = if mode == 2 { 1.0 } else { 0.0 };
                        nlo = (v - off).min(127.0 - w).max(first);
                        nhi = (nlo + w).min(127.0);
                    }
                    let (a, b) = (nlo.round() as u8, nhi.round() as u8);
                    if let Some(c) = chain_k.and_then(|k| nd.chains.get_mut(k)) {
                        match mode {
                            1 => (c.key_lo, c.key_hi) = (a, b),
                            2 => (c.vel_lo, c.vel_hi) = (a.max(1), b.max(1)),
                            _ => (c.sel_lo, c.sel_hi) = (a, b),
                        }
                        *changed = true;
                    }
                }
                if zresp.double_clicked()
                    && let Some(c) = chain_k.and_then(|k| nd.chains.get_mut(k)) {
                        match mode {
                            1 => (c.key_lo, c.key_hi) = (0, 127),
                            2 => (c.vel_lo, c.vel_hi) = (1, 127),
                            _ => (c.sel_lo, c.sel_hi, c.sel_fade) = (0, 127, 0),
                        }
                        *changed = true;
                    }
                if mode == 3 {
                    egui::Popup::context_menu(&zresp).style(crate::menus::dark_menu).show(|ui| {
                        ui.label(egui::RichText::new("Fade at the edges").small());
                        for f in [0u8, 8, 16, 32, 64] {
                            if ui.selectable_label(ch.sel_fade == f, if f == 0 { "None".to_string() } else { format!("{f} steps") }).clicked() {
                                if let Some(c) = chain_k.and_then(|k| nd.chains.get_mut(k)) {
                                    c.sel_fade = f;
                                }
                                *changed = true;
                                ui.close();
                            }
                        }
                    });
                }
                let label = match mode {
                    1 => format!("{} - {}", crate::widgets::note_name(lo as u8), crate::widgets::note_name(hi as u8)),
                    _ => format!("{lo:.0} - {hi:.0}"),
                };
                if zresp.hovered() {
                    self.info = Some((format!("{} zone", modes[mode as usize]), format!("{}: {label}. Drag its edges or the zone; double-click for the whole range.", ch.name)));
                }
            }
        }
        if let Some(ci) = dup_chain.and_then(|ci| chain_in(d, nd, ci))
            && let Some(mut c) = nd.chains.get(ci).cloned() {
            c.name = format!("{} Copy", c.name);
            self.own_devices(&mut c.devices);
            nd.chains.insert(ci + 1, c);
            // (the macros on the chains after it stay on their own chains)
            nd.macros_after_chain_insert(ci + 1);
            *changed = true;
        }
        if let Some(ci) = extract_chain.and_then(|ci| chain_in(d, nd, ci))
            && let Some(c) = nd.chains.get(ci).cloned()
            && self.extract_chain(c)
        {
            // (the chain leaves the rack only when the new track was made)
            nd.remove_chain(ci);
            *changed = true;
        } else if let Some(ci) = drop_chain.and_then(|ci| chain_in(d, nd, ci)) {
            nd.remove_chain(ci);
            *changed = true;
        }
        // (the chains changed places in this pass: the device section below would edit `nd`
        // at the drawn rack's places - another chain's device, or past the end - #726)
        let reshaped = dup_chain.is_some() || drop_chain.is_some() || extract_chain.is_some();
        // macro variations: store the macros as they are, recall them later; Rand shakes the
        // mapped macros up
        let vy = chains_r.bottom() - 38.0;
        p.text(pos2(chains_r.left() + 2.0, vy + 7.0), Align2::LEFT_CENTER, "Variations", tiny(), DIM());
        let newb = Rect::from_min_size(pos2(chains_r.left() + 62.0, vy), vec2(40.0, 15.0));
        let randb = Rect::from_min_size(pos2(newb.right() + 4.0, vy), vec2(40.0, 15.0));
        // Macro Map mode: Map, then a macro number, then click controls of the chain's devices
        // to map them to it (click again to unmap); Map again (or Esc) to finish
        let mapb = Rect::from_min_size(pos2(randb.right() + 4.0, vy), vec2(40.0, 15.0));
        let mresp = crate::craftpress::press_sense(ui, Id::new(("rk_map", d.uid)), mapb, "Macro Map Mode", Sense::click());
        let mapping = self.macro_map.filter(|(u, _)| *u == d.uid);
        let mfill = if mapping.is_some() { ACCENT() } else if mresp.hovered() { crate::theme::g(70) } else { crate::theme::g(48) };
        p.rect_filled(mapb, crate::theme::rr(3.0), mfill);
        p.text(mapb.center(), Align2::CENTER_CENTER, "Map", tiny(), if mapping.is_some() { crate::theme::btn_text(mfill) } else { TEXT() });
        if mresp.clicked() {
            self.macro_map = if mapping.is_some() { None } else { Some((d.uid, Some(0))) };
        }
        if mapping.is_some() && crate::craftui::escape_pressed(ui.ctx()) {
            self.macro_map = None;
        }
        self.hint(&mresp, "Macro Map Mode", "Pick a macro number, then click the controls of the chain's devices that it should move (click again to unmap). Click Map again, or press Esc, to finish.");
        if let Some((_, picked)) = self.macro_map.filter(|(u, _)| *u == d.uid) {
            // the macro numbers, above the variations
            for mac in 0..8u8 {
                let b = Rect::from_min_size(pos2(chains_r.left() + 2.0 + mac as f32 * 22.0, vy - 19.0), vec2(20.0, 15.0));
                let r = crate::craftpress::press_sense(ui, Id::new(("rk_mapmac", d.uid, mac)), b, "Macro", Sense::click());
                let on = picked == Some(mac);
                let f = if on { ACCENT() } else if r.hovered() { crate::theme::g(70) } else { crate::theme::g(44) };
                p.rect_filled(b, crate::theme::rr(2.0), f);
                p.text(b.center(), Align2::CENTER_CENTER, (mac + 1).to_string(), tiny(), if on { crate::theme::btn_text(f) } else { TEXT() });
                if r.clicked() {
                    self.macro_map = Some((d.uid, Some(mac)));
                }
                self.hint(&r, &format!("Macro {}", mac + 1), "The macro to map: click controls of the chain's devices to map them to it.");
            }
        }
        let nr = crate::craftpress::press_sense(ui, Id::new(("rk_var_new", d.uid)), newb, "New Variation", Sense::click());
        let rr = crate::craftpress::press_sense(ui, Id::new(("rk_rand", d.uid)), randb, "Randomize Macros", Sense::click());
        for (b, r, t) in [(newb, &nr, "New"), (randb, &rr, "Rand")] {
            p.rect_filled(b, crate::theme::rr(3.0), if r.hovered() { crate::theme::g(70) } else { crate::theme::g(48) });
            p.text(b.center(), Align2::CENTER_CENTER, t, tiny(), TEXT());
        }
        let macros_now = |dv: &Device| -> [f32; 8] { std::array::from_fn(|k| dv.get(&format!("macro{}", k + 1)).unwrap_or(0.0)) };
        if nr.clicked() {
            let k = nd.macro_vars.len() + 1;
            nd.macro_vars.push((format!("Variation {k}"), macros_now(d)));
            *changed = true;
        }
        self.hint(&nr, "New Variation", "Stores the eight macros as they are now; click a stored variation to bring them back.");
        if rr.clicked() {
            // only the macros that move something
            let mut seed = (self.ui_now * 1000.0) as u64 ^ d.uid;
            for mac in 0..8u8 {
                if nd.macro_maps.iter().any(|m| m.mac == mac) {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    nd.set(&format!("macro{}", mac + 1), (seed % 128) as f32);
                }
            }
            *changed = true;
        }
        self.hint(&rr, "Randomize Macros", "Gives every mapped macro a random setting (macros that move nothing stay as they are).");
        let mut launch: Option<usize> = None;
        let mut drop_var: Option<usize> = None;
        let mut over_var: Option<usize> = None;
        let var_r = Rect::from_min_max(pos2(chains_r.left(), vy + 18.0), pos2(chains_r.right(), vy + 33.0));
        let widths: Vec<f32> = d.macro_vars.iter().map(|(name, _)| (name.len() as f32 * 5.5 + 10.0).min(90.0)).collect();
        for (k, b) in list_row(ui, Id::new(("rk_var_scroll", d.uid)), var_r, &widths, None) {
            let name = &d.macro_vars[k].0;
            let r = crate::craftpress::press_sense(ui, Id::new(("rk_var", d.uid, k)), b, "Variation", Sense::click());
            p.rect_filled(b, crate::theme::rr(3.0), if r.hovered() { crate::theme::g(76) } else { crate::theme::g(56) });
            p.with_clip_rect(b).text(b.center(), Align2::CENTER_CENTER, name, tiny(), TEXT());
            if r.clicked() {
                launch = Some(k);
            }
            egui::Popup::context_menu(&r).style(crate::menus::dark_menu).show(|ui| {
                if ui.button("Overwrite with the macros now").clicked() {
                    over_var = Some(k);
                    ui.close();
                }
                if ui.button("Delete").clicked() {
                    drop_var = Some(k);
                    ui.close();
                }
            });
            self.hint(&r, name, "Click to bring these macro settings back; right-click to overwrite or delete it.");
        }
        if let Some(k) = launch {
            let vals = d.macro_vars[k].1;
            for (m, v) in vals.iter().enumerate() {
                nd.set(&format!("macro{}", m + 1), *v);
            }
            *changed = true;
        }
        if let Some(k) = over_var {
            nd.macro_vars[k].1 = macros_now(d);
            *changed = true;
        }
        if let Some(k) = drop_var {
            nd.macro_vars.remove(k);
            *changed = true;
        }

        // ---- the selected chain's devices
        if reshaped {
            return;
        }
        let Some(ch) = d.chains.get(d.sel_chain) else {
            p.text(devs_r.center(), Align2::CENTER_CENTER, "Pick or add a chain.", small(), DIM());
            return;
        };
        let ci = d.sel_chain;
        p.text(pos2(devs_r.left() + 2.0, devs_r.top() + 8.0), Align2::LEFT_CENTER, &ch.name, FontId::proportional(11.5), TEXT());
        let addd = Rect::from_min_size(pos2(devs_r.right() - 90.0, devs_r.top()), vec2(88.0, 16.0));
        let adr = crate::craftpress::press_sense(ui, Id::new(("rk_adddev", d.uid)), addd, "Add Device", Sense::click());
        p.rect_filled(addd, crate::theme::rr(3.0), if adr.hovered() { crate::theme::g(70) } else { crate::theme::g(48) });
        p.text(addd.center(), Align2::CENTER_CENTER, "Add Device", tiny(), TEXT());
        let mut new_kind: Option<String> = None;
        egui::Popup::menu(&adr).style(crate::menus::themed_popup).show(|ui| {
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                ui.label(egui::RichText::new("Instruments").small());
                for info in crate::fx::instruments().into_iter().filter(|i| crate::fx::chain_ok(i.id)) {
                    if ui.button(info.name).clicked() {
                        new_kind = Some(info.id.to_string());
                        ui.close();
                    }
                }
                ui.separator();
                ui.label(egui::RichText::new("Audio Effects").small());
                for info in crate::fx::effects().into_iter().filter(|i| i.id != "rack" && crate::fx::chain_ok(i.id)) {
                    if ui.button(info.name).clicked() {
                        new_kind = Some(info.id.to_string());
                        ui.close();
                    }
                }
                ui.separator();
                ui.label(egui::RichText::new("MIDI Effects").small());
                for info in crate::fx::midi_effects() {
                    if ui.button(info.name).clicked() {
                        new_kind = Some(info.id.to_string());
                        ui.close();
                    }
                }
            });
        });
        self.hint(&adr, "Add Device", "Puts an instrument or effect at the end of this chain. A rack with an instrument in any chain plays notes; otherwise it works on the track's sound.");
        if let Some(k) = new_kind {
            let uid = self.song.uid();
            if let Some(dv) = Device::new(uid, &k) {
                if let Some(kc) = chain_in(d, nd, ci)
                    && let Some(c) = nd.chains.get_mut(kc) {
                        // MIDI effects go before the instrument, the rest at the end
                        let at = if crate::fx::is_midi_fx(&k) { c.devices.iter().take_while(|x| crate::fx::is_midi_fx(&x.kind)).count() } else { c.devices.len() };
                        c.devices.insert(at, dv);
                        nd.sel_in_chain = at;
                        nd.macros_after_device_insert(kc, at);
                    }
                *changed = true;
            }
        }
        // an instrument or effect dragged in from the browser joins this chain (MIDI effects
        // before the instrument, the rest at the end)
        if let (Some(item), Some(pp)) = (egui::DragAndDrop::payload::<crate::app::BrowserItem>(ui.ctx()).map(|a| (*a).clone()), ui.input(|i| i.pointer.hover_pos()))
            && devs_r.contains(pp) && !matches!(item, crate::app::BrowserItem::Sample(_) | crate::app::BrowserItem::Clip(_) | crate::app::BrowserItem::Template(_) | crate::app::BrowserItem::SetFile(_)) {
                p.rect_stroke(devs_r.shrink(1.0), crate::theme::rr(2.0), Stroke::new(1.5, ACCENT()), egui::StrokeKind::Inside);
                if ui.input(|i| i.pointer.any_released()) {
                    // (a rack or kit doesn't go inside a rack's chain - the Add Device menu leaves
                    // them out too)
                    // (nor an External Audio Effect or Instrument: they work only on a track - #596)
                    if let Some(dv) = self.device_from_item(&item).filter(|dv| !matches!(dv.kind.as_str(), "rack" | "drum_kit") && crate::fx::chain_ok(&dv.kind))
                        && let Some(k) = chain_in(d, nd, ci)
                        && let Some(c) = nd.chains.get_mut(k) {
                            let at = if crate::fx::is_midi_fx(&dv.kind) { c.devices.iter().take_while(|x| crate::fx::is_midi_fx(&x.kind)).count() } else { c.devices.len() };
                            c.devices.insert(at, dv);
                            nd.sel_in_chain = at;
                            nd.macros_after_device_insert(k, at);
                            *changed = true;
                        }
                    egui::DragAndDrop::clear_payload(ui.ctx());
                }
            }
        if ch.devices.is_empty() {
            p.text(pos2(devs_r.left() + 4.0, devs_r.top() + 34.0), Align2::LEFT_CENTER, "This chain is empty: Add Device puts an instrument or effect in it, or drag one in from the browser.", tiny(), DIM());
            return;
        }
        // the device tabs (the selected one kept in view)
        let ty = devs_r.top() + 22.0;
        let mut drop_dev: Option<u64> = None;
        let widths: Vec<f32> = ch.devices.iter().map(|dv| (dv.display_name().len() as f32 * 6.5 + 26.0).clamp(60.0, 140.0)).collect();
        let tabs_r = Rect::from_min_max(pos2(devs_r.left(), ty), pos2(devs_r.right(), ty + 18.0));
        for (di, tr) in list_row(ui, Id::new(("rk_tab_scroll", d.uid, ci)), tabs_r, &widths, Some(d.sel_in_chain)) {
            let dv = &ch.devices[di];
            let name = dv.display_name();
            let sel = d.sel_in_chain == di;
            p.rect_filled(tr, crate::theme::rr(2.0), if sel { crate::theme::g(70) } else { crate::theme::g(44) });
            let dot = pos2(tr.left() + 8.0, tr.center().y);
            p.circle_filled(dot, 4.0, if dv.on { ACCENT() } else { crate::theme::g(80) });
            let onr = crate::craftpress::press_sense(ui, Id::new(("rk_on", d.uid, ci, di)), Rect::from_center_size(dot, vec2(12.0, 12.0)), "Device On", Sense::click());
            if onr.clicked()
                && let Some((a, b)) = dev_place(nd, dv.uid) {
                    nd.chains[a].devices[b].on = !dv.on;
                    *changed = true;
                }
            // (a plug-in that isn't here is named in amber)
            let gone = crate::plugins::is_hosted(&dv.kind) && dv.info().is_none();
            let ncol = if gone { crate::missing::MISSING_COL } else if dv.on { TEXT() } else { DIM() };
            p.with_clip_rect(tr.shrink(1.0)).text(pos2(tr.left() + 16.0, tr.center().y), Align2::LEFT_CENTER, &name, tiny(), ncol);
            let resp = crate::craftpress::press_sense(ui, Id::new(("rk_dev", d.uid, ci, di)), Rect::from_min_max(pos2(tr.left() + 14.0, tr.top()), tr.max), "Device", Sense::click());
            if resp.clicked() {
                nd.sel_in_chain = di;
                *changed = true;
            }
            egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
                if ui.button("Delete").clicked() {
                    drop_dev = Some(dv.uid);
                    ui.close();
                }
            });
        }
        if let Some((ci, di)) = drop_dev.and_then(|u| dev_place(nd, u)) {
            nd.chains[ci].devices.remove(di);
            nd.macro_maps.retain(|m| !(m.chain == ci && m.dev == di));
            for m in nd.macro_maps.iter_mut().filter(|m| m.chain == ci && m.dev > di) {
                m.dev -= 1;
            }
            nd.sel_in_chain = nd.sel_in_chain.min(nd.chains[ci].devices.len().saturating_sub(1));
            *changed = true;
            return;
        }
        // the picked device's controls
        let Some(dv) = ch.devices.get(d.sel_in_chain) else { return };
        let di = d.sel_in_chain;
        let grid = Rect::from_min_max(pos2(devs_r.left(), ty + 24.0), devs_r.max);
        let Some(info) = dv.info() else {
            // a plug-in that isn't here: what it was, in place of its controls (it stays in the
            // chain with its saved sound)
            if crate::plugins::is_hosted(&dv.kind) {
                let why = match crate::plugins::missing_without_loading(&dv.kind) {
                    crate::plugins::Missing::NotInstalled => "not installed on this computer",
                    crate::plugins::Missing::WontLoad => "installed here but it didn't load",
                    crate::plugins::Missing::HostingOff => "plug-ins are off in this run",
                };
                let text = format!("Plug-in missing: {} - {why}. Its sound and settings are kept in the Set.", crate::missing::plugin_label(dv));
                let g = ui.painter().layout(text, tiny(), crate::missing::MISSING_COL, grid.width() - 8.0);
                p.galley(pos2(grid.left() + 4.0, grid.top() + 4.0), g, crate::missing::MISSING_COL);
            }
            return;
        };
        let rows = ((grid.height() / 56.0).floor() as usize).max(1);
        // (more controls than fit: the wheel, or the arrows at the grid's end, bring the others -
        // they couldn't be seen, set or mapped here - #1289)
        let cols = info.params.len().div_ceil(rows);
        let fit = |w: f32| (((w + 2.0) / 58.0).floor() as usize).max(1);
        let more = cols > fit(grid.width());
        let grid = if more { grid.with_max_x(grid.right() - 20.0) } else { grid };
        let grid_id = Id::new(("rk_grid_scroll", dv.uid));
        let shown = fit(grid.width());
        let first = list_first(ui, grid_id, grid, cols, shown, None);
        if more {
            let left = Rect::from_min_size(pos2(grid.right() + 3.0, grid.top()), vec2(17.0, 22.0));
            if list_arrow(ui, left, grid_id.with("left"), 2, first > 0) {
                list_scroll(ui, grid_id, -(shown as i64));
            }
            if list_arrow(ui, left.translate(vec2(0.0, 24.0)), grid_id.with("right"), 3, first + shown < cols) {
                list_scroll(ui, grid_id, shown as i64);
            }
        }
        for (k, pi) in info.params.iter().enumerate().skip(first * rows).take(shown * rows) {
            let (c, r) = (k / rows - first, k % rows);
            let cell = Rect::from_min_size(pos2(grid.left() + c as f32 * 58.0, grid.top() + r as f32 * 56.0), vec2(56.0, 54.0));
            let mapped: Vec<u8> = d.macro_maps.iter().filter(|m| m.chain == ci && m.dev == di && m.param == k).map(|m| m.mac).collect();
            p.with_clip_rect(cell).text(pos2(cell.center().x, cell.top() + 6.0), Align2::CENTER_CENTER, pi.name, tiny(), DIM());
            let v = dv.params.get(k).copied().unwrap_or(pi.default);
            let kr = Rect::from_center_size(pos2(cell.center().x, cell.top() + 27.0), vec2(28.0, 28.0));
            let mut t = pi.to_normalized(v);
            let col = if !mapped.is_empty() { Color32::from_rgb(110, 200, 120) } else if dv.on { ACCENT() } else { DIM() };
            let map_mac = self.macro_map.filter(|(u, _)| *u == d.uid).and_then(|(_, m)| m);
            let kresp = knob_at(ui, Id::new(("rk_k", d.uid, ci, di, k)), pi.name, kr, &mut t, pi.to_normalized(pi.default), col, pi.min < 0.0 && pi.max > 0.0);
            if let Some(mac) = map_mac {
                // Macro Map mode: every control is outlined, a click maps or unmaps it
                let mapped_here = mapped.contains(&mac);
                p.rect_stroke(cell.shrink(1.0), crate::theme::rr(2.0), Stroke::new(1.0, if mapped_here { Color32::from_rgb(110, 200, 120) } else { ACCENT() }), egui::StrokeKind::Inside);
                if kresp.clicked()
                    && let Some((nc, nd_i)) = dev_place(nd, dv.uid) {
                        if mapped_here {
                            nd.macro_maps.retain(|m| !(m.mac == mac && m.chain == nc && m.dev == nd_i && m.param == k));
                        } else {
                            nd.macro_maps.push(MacroMap { mac, chain: nc, dev: nd_i, param: k, lo: 0.0, hi: 1.0 });
                        }
                        *changed = true;
                    }
            } else if kresp.changed()
                && let Some((nc, nd_i)) = dev_place(nd, dv.uid) {
                    if let Some(x) = nd.chains[nc].devices[nd_i].params.get_mut(k) {
                        *x = pi.from_normalized(t);
                    }
                    *changed = true;
                }
            let txt = if mapped.is_empty() { pi.format(v) } else { format!("Macro {}", mapped.iter().map(|m| (m + 1).to_string()).collect::<Vec<_>>().join(",")) };
            p.with_clip_rect(cell).text(pos2(cell.center().x, cell.bottom() - 6.0), Align2::CENTER_CENTER, txt, tiny(), if mapped.is_empty() { TEXT() } else { Color32::from_rgb(110, 200, 120) });
            egui::Popup::context_menu(&kresp).style(crate::menus::dark_menu).show(|ui| {
                for mac in 0..8u8 {
                    let on = mapped.contains(&mac);
                    if ui.selectable_label(on, format!("Map to Macro {}", mac + 1)).clicked()
                        && let Some((nc, nd_i)) = dev_place(nd, dv.uid) {
                            if on {
                                nd.macro_maps.retain(|m| !(m.mac == mac && m.chain == nc && m.dev == nd_i && m.param == k));
                            } else {
                                nd.macro_maps.push(MacroMap { mac, chain: nc, dev: nd_i, param: k, lo: 0.0, hi: 1.0 });
                            }
                            *changed = true;
                            ui.close();
                        }
                }
                // each mapping's own range: where on this control the macro's travel starts
                // and ends (the ends may cross, for a macro that turns it down)
                // (the mappings of this device where it is in the rack being edited: they are
                // kept by place - #860)
                let here = dev_place(nd, dv.uid);
                for m in nd.macro_maps.iter_mut().filter(|m| Some((m.chain, m.dev)) == here && m.param == k) {
                    ui.separator();
                    ui.label(egui::RichText::new(format!("Macro {} range", m.mac + 1)).small());
                    let mut lo = m.lo * 100.0;
                    let mut hi = m.hi * 100.0;
                    let a = ui.add(egui::Slider::new(&mut lo, 0.0..=100.0).text("Min").suffix(" %"));
                    let b = ui.add(egui::Slider::new(&mut hi, 0.0..=100.0).text("Max").suffix(" %"));
                    if a.changed() || b.changed() {
                        m.lo = lo / 100.0;
                        m.hi = hi / 100.0;
                        *changed = true;
                    }
                }
            });
            if kresp.hovered() {
                self.info = Some((format!("{}: {}", dv.display_name(), pi.name), format!("{}. Right-click to map it to one of the rack's macros (it then moves across its whole travel).", pi.format(v))));
            }
        }
    }
}

// a rack's layout fits (checked when building, not by a test)
const _: () = assert!(RACK_VIEW_W > 400.0);

impl App {
    /// Auto Select: rack `uid`'s chain list shows chain `ci`, the one taking the notes played.
    /// What the list shows, not an edit: set in the Set and in the last kept step alike - no undo
    /// step, no unsaved mark - so playing across key-split chains doesn't push the person's
    /// edits out of the history.
    pub(crate) fn show_playing_chain(&mut self, uid: u64, ci: usize) {
        for song in [&mut self.song, &mut self.committed] {
            for t in song.all_tracks_mut() {
                if let Some(x) = crate::model::find_device_deep_mut(&mut t.devices, uid) {
                    x.sel_chain = ci;
                    x.sel_in_chain = 0;
                }
            }
        }
    }

    /// Extract Chain: a new track right after the selected one, holding the chain's devices at
    /// the chain's level and pan - a MIDI track when the chain plays or shapes notes (an
    /// instrument or MIDI effects), else an audio track. Whether it was made (then the chain
    /// leaves the rack); when not - a return or the Main track, or a chain with more than one
    /// instrument - the person is told why, and the chain stays.
    pub(crate) fn extract_chain(&mut self, c: crate::model::Chain) -> bool {
        if c.devices.iter().filter(|x| x.is_instrument()).count() > 1 {
            // (one track plays one instrument: two in a row would leave only the last heard)
            self.notify("This chain holds more than one instrument: a track plays one, so it stays in the rack.");
            return false;
        }
        let crate::model::TrackRef::Track(ti) = self.sel.track() else {
            self.notify("Extract Chain makes a new track, so it works on a rack on a regular track.");
            return false;
        };
        let kind = if c.devices.iter().any(|x| x.role() != crate::model::DeviceRole::Other) { TrackKind::Midi } else { TrackKind::Audio };
        // (placed as an inserted or pasted track is: after a group's members, inside the group
        // the rack's track is in - its sound went past the group's effects - #1177)
        let (at, group) = self.place_after(Some(ti));
        let at = self.song.add_track(kind, at);
        let t = &mut self.song.tracks[at];
        t.group = group;
        t.name = format!("{} {}", at + 1, c.name);
        t.devices = c.devices;
        t.volume_db = c.vol_db;
        t.pan = c.pan;
        // (off or soloed as it was: a silenced chain sounded at once. A track has no zones: the
        // ones it had are named - #1292)
        (t.mute, t.solo) = (c.mute, c.solo);
        let zones = [("Key", c.key_lo > 0 || c.key_hi < 127), ("Velocity", c.vel_lo > 1 || c.vel_hi < 127), ("Chain", c.sel_lo > 0 || c.sel_hi < 127)];
        let lost: Vec<&str> = zones.iter().filter(|z| z.1).map(|z| z.0).collect();
        let lost = if lost.is_empty() { String::new() } else { format!(" A track has no zones: it plays without its {} zone{}.", lost.join(" and "), if lost.len() == 1 { "" } else { "s" }) };
        self.notify(&format!("Chain \"{}\" is on a track of its own now.{lost}", c.name));
        true
    }
}

/// A rack chain's pan field reads in the mixer's own steps: fully right is "50R", not "2500R"
/// (#624).
#[cfg(test)]
mod pan_readout_tests {
    use crate::app::{App, DetailMode};
    use crate::model::{Chain, TrackKind, TrackRef};

    #[test]
    fn a_chains_pan_reads_50r_at_full_right() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![Chain { name: "Right".into(), pan: 1.0, devices: vec![app.song.device("subtractive_synth").unwrap()], ..Default::default() }];
        app.song.tracks[t].devices = vec![rack];
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.detail = DetailMode::Devices;
        app.show_detail = true;
        let mut h = crate::testui::Harness::new(1600.0, 360.0);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.painted.iter().any(|s| s == "50R"), "the chain's pan reads 50R: {:?}", h.painted.iter().filter(|s| s.ends_with('R') || s.ends_with('L')).collect::<Vec<_>>());
        assert!(!h.painted.iter().any(|s| s == "2500R"));
    }
}

/// An External Audio Effect or Instrument reaches the sound card only as a track's own device:
/// a rack's Add Device menu doesn't offer it, and Group doesn't put it in a rack (#596).
#[cfg(test)]
mod external_in_rack_tests {
    use crate::app::{App, DetailMode};
    use crate::model::{Chain, TrackKind, TrackRef};

    #[test]
    fn external_devices_stay_out_of_racks() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![Chain { name: "One".into(), devices: vec![app.song.device("chorus").unwrap()], ..Default::default() }];
        let ru = rack.uid;
        app.song.tracks[t].devices = vec![rack];
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.detail = DetailMode::Devices;
        app.show_detail = true;
        let mut h = crate::testui::Harness::new(1600.0, 420.0);
        {
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            let add = h.rect_of(egui::Id::new(("rk_adddev", ru))).expect("the chain's Add Device");
            h.click(add.center(), false, &mut view);
            let labels = h.labels();
            assert!(labels.contains(&"Chorus") || labels.contains(&"Reverb"), "the menu is open: {labels:?}");
            assert!(!labels.iter().any(|l| l.starts_with("External")), "no external device offered: {labels:?}");
        }
        // Group on an External Audio Effect: it stays as it is
        let a = app.song.add_track(TrackKind::Audio, 0);
        app.song.tracks[a].devices = vec![app.song.device("ext_fx").unwrap()];
        let uid = app.song.tracks[a].devices[0].uid;
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(a));
        let mut h = crate::testui::Harness::new(1600.0, 420.0);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let title = h.rect_of(egui::Id::new(("dtitle", uid))).expect("the device's title");
        h.click(title.center(), true, &mut view);
        let group = format!("Group {}", crate::commands::keys("edit.group"));
        assert!(h.click_label(&group, &mut view), "the device's menu: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        assert_eq!(app.song.tracks[a].devices[0].kind, "ext_fx", "not put in a rack");
    }
}

/// Extract Chain places its track as inserted ones are: after a group's last member, and inside
/// the group its rack's track is in (#1177).
#[cfg(test)]
mod extract_place_tests {
    use crate::app::App;
    use crate::model::{Chain, Song, TrackKind, TrackRef};

    #[test]
    fn an_extracted_chain_keeps_to_the_groups() {
        let mut app = App::for_tests();
        app.song = Song::empty();
        for _ in 0..3 {
            app.song.add_track(TrackKind::Audio, 0);
        }
        app.song.tracks[0].is_group = true;
        let g = app.song.tracks[0].uid;
        app.song.tracks[1].group = Some(g);
        let chain = |app: &mut App| Chain { name: "Wet".into(), devices: vec![app.song.device("chorus").unwrap()], ..Default::default() };
        app.sel.set_track(TrackRef::Track(1));
        let c = chain(&mut app);
        assert!(app.extract_chain(c));
        assert!(app.song.tracks[2].group == Some(g) && app.song.tracks[2].name.ends_with("Wet"), "in its track's group");
        app.sel.set_track(TrackRef::Track(0));
        let c = chain(&mut app);
        assert!(app.extract_chain(c));
        assert!(app.song.tracks[3].group.is_none() && app.song.tracks[3].name.ends_with("Wet"), "after the group's members");
    }
}

/// Extract Chain from the chain's own menu: the track is off or soloed as the chain was, with its
/// volume and pan, and the notice names the zones a track can't have (#1292).
#[cfg(test)]
mod extract_state_tests {
    use crate::app::{App, DetailMode};
    use crate::model::{Chain, Song, TrackKind, TrackRef};

    #[test]
    fn an_extracted_chain_stays_off_or_soloed() {
        for (mute, solo, zones) in [(true, false, false), (false, true, true), (false, false, false)] {
            let mut app = App::for_tests();
            app.song = Song::empty();
            let t = app.song.add_track(TrackKind::Midi, 0);
            let mut rack = app.song.device("rack").unwrap();
            let synth = app.song.device("subtractive_synth").unwrap();
            let mut low = Chain { name: "Low".into(), devices: vec![synth], vol_db: -3.0, mute, solo, ..Default::default() };
            if zones {
                (low.key_hi, low.vel_lo) = (47, 64);
            }
            rack.chains = vec![Chain { name: "Rest".into(), ..Default::default() }, low];
            let row = egui::Id::new(("rk_ch", rack.uid, 1usize));
            app.song.tracks[t].devices = vec![rack];
            app.finish_edit();
            app.sel.set_track(TrackRef::Track(t));
            app.detail = DetailMode::Devices;
            app.show_detail = true;
            let mut h = crate::testui::Harness::new(1600.0, 360.0);
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            let r = h.rect_of(row).expect("the chain's row");
            h.click(r.center(), true, &mut view);
            assert!(h.click_label("Extract Chain", &mut view), "{:?}", h.labels());
            drop(view);
            let n = &app.song.tracks[t + 1];
            assert!(n.name.ends_with("Low") && n.volume_db == -3.0, "{}: {}", n.name, app.status);
            assert_eq!((n.mute, n.solo), (mute, solo), "as the chain was");
            assert_eq!(app.song.tracks[t].devices[0].chains.len(), 1, "it left the rack");
            let told = app.status.contains("Key and Velocity zones");
            assert!(told == zones && !app.status.contains("Chain zone"), "{}", app.status);
        }
    }
}

/// A rack with more chains than its list has room for, and a chain with more devices than fit
/// in the tab row: the arrows scroll them, so the last chain and the last device can be picked
/// (#790).
#[cfg(test)]
mod overflow_tests {
    use crate::app::{App, DetailMode};
    use crate::model::{Chain, TrackKind, TrackRef};

    #[test]
    fn a_twelve_chain_rack_lets_the_last_chain_and_device_be_picked() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let mut rack = app.song.device("rack").unwrap();
        let devs: Vec<_> = (0..12).map(|_| app.song.device("chorus").unwrap()).collect();
        rack.chains = (0..12).map(|k| Chain { name: format!("Chain {}", k + 1), devices: if k == 11 { devs.clone() } else { vec![] }, ..Default::default() }).collect();
        let ru = rack.uid;
        app.song.tracks[t].devices = vec![rack];
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.detail = DetailMode::Devices;
        app.show_detail = true;
        let mut h = crate::testui::Harness::new(1600.0, 300.0);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let last = egui::Id::new(("rk_ch", ru, 11usize));
        assert!(h.rect_of(last).is_none(), "the panel is too small for 12 chains");
        for _ in 0..12 {
            if h.rect_of(last).is_some() {
                break;
            }
            let down = h.rect_of(egui::Id::new(("rk_chain_down", ru))).expect("the list's down arrow");
            h.click(down.center(), false, &mut view);
        }
        let row = h.rect_of(last).expect("the last chain is reached");
        h.click(row.center(), false, &mut view);
        h.frame(vec![], &mut view);
        let last_tab = egui::Id::new(("rk_dev", ru, 11usize, 11usize));
        for _ in 0..12 {
            if h.rect_of(last_tab).is_some() {
                break;
            }
            let right = h.rect_of(egui::Id::new(("rk_tab_scroll", ru, 11usize)).with("right")).expect("the tabs' right arrow");
            h.click(right.center(), false, &mut view);
        }
        let tab = h.rect_of(last_tab).expect("the last device's tab is reached");
        h.click(tab.center(), false, &mut view);
        drop(view);
        let rack = &app.song.tracks[t].devices[0];
        assert_eq!(rack.sel_chain, 11, "the last chain picked");
        assert_eq!(rack.sel_in_chain, 11, "the last device picked");
    }

    /// A rack alone on a track, its view drawn.
    fn shown(edit: impl FnOnce(&mut App, &mut crate::model::Device)) -> (App, crate::testui::Harness, u64) {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let mut rack = app.song.device("rack").unwrap();
        edit(&mut app, &mut rack);
        let ru = rack.uid;
        app.song.tracks[t].devices = vec![rack];
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.detail = DetailMode::Devices;
        app.show_detail = true;
        let mut h = crate::testui::Harness::new(1600.0, 300.0);
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.detail_view(ui));
        }
        (app, h, ru)
    }

    fn rack(app: &App) -> &crate::model::Device {
        &app.song.track(app.sel.track()).unwrap().devices[0]
    }

    /// Clicks `arrow` until `id` is drawn; where it is.
    fn reach(app: &mut App, h: &mut crate::testui::Harness, arrow: egui::Id, id: egui::Id) -> egui::Rect {
        for _ in 0..40 {
            if let Some(r) = h.rect_of(id) {
                return r;
            }
            let a = h.rect_of(arrow).expect("an arrow").center();
            h.click(a, false, &mut |ui: &mut egui::Ui| app.detail_view(ui));
        }
        panic!("{id:?} isn't reached");
    }

    /// Every stored macro variation can be scrolled to and brought back, and the first again
    /// (#1288).
    #[test]
    fn every_stored_variation_can_be_reached() {
        let (mut app, mut h, ru) = shown(|_, r| {
            r.macro_vars = (0..12).map(|k| (format!("Variation {}", k + 1), [k as f32 * 10.0; 8])).collect();
        });
        let row = egui::Id::new(("rk_var_scroll", ru));
        let var = |k: usize| egui::Id::new(("rk_var", ru, k));
        assert!(h.rect_of(var(11)).is_none(), "twelve don't fit");
        for (k, arrow) in [(11usize, "right"), (0, "left")] {
            let at = reach(&mut app, &mut h, row.with(arrow), var(k)).center();
            h.click(at, false, &mut |ui: &mut egui::Ui| app.detail_view(ui));
            assert_eq!(rack(&app).get("macro1"), Some(k as f32 * 10.0), "variation {k}");
        }
        // (nothing drawn past the chains' part of the rack)
        let drawn: Vec<f32> = (0..12).filter_map(|k| h.rect_of(var(k))).map(|r| r.right()).collect();
        let arrow = h.rect_of(row.with("left")).unwrap().left();
        assert!(drawn.iter().all(|r| *r <= arrow), "{drawn:?} under the arrows at {arrow}");
    }

    /// Every control of a chain's device can be reached, with the arrows and with the wheel, and
    /// turned (#1289).
    #[test]
    fn every_control_of_a_chains_device_can_be_reached() {
        let (mut app, mut h, ru) = shown(|app, r| {
            r.chains = vec![Chain { name: "Grains".into(), devices: vec![app.song.device("grain_studio").unwrap()], ..Default::default() }];
        });
        let dv = rack(&app).chains[0].devices[0].clone();
        let n = dv.info().unwrap().params.len();
        let grid = egui::Id::new(("rk_grid_scroll", dv.uid));
        let knob = |k: usize| egui::Id::new(("rk_k", ru, 0usize, 0usize, k));
        assert!(h.rect_of(knob(n - 1)).is_none(), "{n} controls don't fit");
        for k in 0..n {
            reach(&mut app, &mut h, grid.with("right"), knob(k));
        }
        let last = h.rect_of(knob(n - 1)).unwrap();
        assert!(last.right() <= h.rect_of(grid.with("right")).unwrap().left(), "clear of the arrows");
        // a drag up turns it: the control is the device's own
        let mut at = last.center();
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        let b = crate::testui::button;
        h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
        h.frame(vec![b(at, true)], &mut view);
        for _ in 0..8 {
            at.y -= 5.0;
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
        }
        h.frame(vec![b(at, false)], &mut view);
        at = last.center();
        h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
        // the wheel over the grid goes back to the first controls
        let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, 1.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel };
        for _ in 0..n {
            h.frame(vec![wheel.clone()], &mut view);
        }
        h.frame(vec![], &mut view);
        drop(view);
        assert!(h.rect_of(knob(0)).is_some(), "the first controls again");
        assert!(rack(&app).chains[0].devices[0].params[n - 1] > dv.params[n - 1], "the last control was turned");
    }

    /// A velocity zone dragged as a whole against the left edge, and held there, keeps its width; a
    /// full one stays full (#1393).
    #[test]
    fn a_velocity_zone_keeps_its_width_at_the_edge() {
        for (zone, from, want) in [((40, 80), 60.0, (1, 41)), ((1, 127), 64.0, (1, 127)), ((90, 100), 95.0, (1, 11))] {
            let (mut app, mut h, ru) = shown(|_, r| {
                r.chains = vec![Chain { name: "One".into(), vel_lo: zone.0, vel_hi: zone.1, ..Default::default() }];
            });
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            assert!(h.click_label("Vel", &mut view), "{:?}", h.labels());
            let track = h.rect_of(egui::Id::new(("rk_zone", ru, 0usize, 2u8))).expect("the velocity zone");
            let at = egui::pos2(track.left() + track.width() * from / 127.0, track.center().y);
            let b = crate::testui::button;
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            h.frame(vec![b(at, true)], &mut view);
            for k in 0..30 {
                h.frame(vec![egui::Event::PointerMoved(at - egui::vec2(track.width() + k as f32, 0.0))], &mut view);
            }
            h.frame(vec![b(at, false)], &mut view);
            drop(view);
            let c = &rack(&app).chains[0];
            assert_eq!((c.vel_lo, c.vel_hi), want, "{zone:?}");
        }
    }

    /// A zone one key wide opens to the side it is dragged, a zone at 0 too; a wide one moves the
    /// edge it is grabbed by, and as a whole by its middle (#1291).
    #[test]
    fn a_narrow_zones_edges_can_both_be_dragged() {
        let drag = |zone: (u8, u8), from: f32, by: f32| {
            let (mut app, mut h, ru) = shown(|_, r| {
                r.chains = vec![Chain { name: "One".into(), key_lo: zone.0, key_hi: zone.1, ..Default::default() }];
            });
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            assert!(h.click_label("Key", &mut view), "{:?}", h.labels());
            let track = h.rect_of(egui::Id::new(("rk_zone", ru, 0usize, 1u8))).expect("the key zone");
            let mut at = egui::pos2(track.left() + track.width() * from / 127.0, track.center().y);
            let b = crate::testui::button;
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            h.frame(vec![b(at, true)], &mut view);
            for _ in 0..10 {
                at.x += track.width() * by / 127.0 / 10.0;
                h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            }
            h.frame(vec![b(at, false)], &mut view);
            drop(view);
            let c = &rack(&app).chains[0];
            (c.key_lo, c.key_hi)
        };
        let near = |got: (u8, u8), want: (u8, u8)| (got.0 as i32 - want.0 as i32).abs() <= 2 && (got.1 as i32 - want.1 as i32).abs() <= 2;
        for (zone, from, by, want) in [
            ((60, 60), 60.0, 30.0, (60, 90)),
            ((60, 60), 60.0, -30.0, (30, 60)),
            ((0, 0), 0.5, 40.0, (0, 40)),
            ((40, 80), 80.0, 20.0, (40, 100)),
            ((40, 80), 40.0, 20.0, (60, 80)),
            ((40, 80), 60.0, 20.0, (60, 100)),
        ] {
            let got = drag(zone, from, by);
            assert!(near(got, want), "{zone:?} dragged by {by} from {from}: {got:?}, not {want:?}");
        }
    }
}

/// A chain before the selected one gone in the same pass as a click on a device's on/off
/// dot: the click switches that device, found in the rack being edited by its id - at the
/// drawn rack's places it edited past the end of the chains (a panic) or another chain's
/// device (#726).
#[cfg(test)]
mod reshaped_rack_tests {
    use crate::app::App;
    use crate::model::{Chain, Device};

    /// With chain A gone from the rack being edited earlier in the pass, chain C's Solo solos C,
    /// not B, and its Duplicate Chain copies C without a panic: the rows edited the rack being
    /// edited at their drawn places (#860).
    #[test]
    fn chain_row_edits_hit_their_own_chain_after_a_chain_went() {
        let mut app = App::for_tests();
        let mut d = app.song.device("rack").unwrap();
        let dev = |app: &mut App| app.song.device("chorus").unwrap();
        d.chains = vec![
            Chain { name: "A".into(), devices: vec![dev(&mut app)], ..Default::default() },
            Chain { name: "B".into(), devices: vec![dev(&mut app)], ..Default::default() },
            Chain { name: "C".into(), devices: vec![dev(&mut app)], ..Default::default() },
        ];
        let ru = d.uid;
        let body = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(1000.0, 300.0));
        type Act<'a> = &'a dyn Fn(&mut crate::testui::Harness, &mut dyn FnMut(&mut egui::Ui));
        let run = |app: &mut App, d: &Device, act: Act| -> Option<Device> {
            let mut h = crate::testui::Harness::new(1200.0, 400.0);
            let mut edited: Option<Device> = None;
            let mut view = |ui: &mut egui::Ui| {
                // (chain A gone from the rack being edited earlier in this pass)
                let mut nd = d.clone();
                nd.remove_chain(0);
                let mut changed = false;
                app.rack_view(ui, body, d, &mut nd, &mut changed);
                if changed {
                    edited = Some(nd);
                }
            };
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            act(&mut h, &mut view);
            drop(view);
            edited
        };
        // Solo on C's row
        let nd = run(&mut app, &d, &|h, view| {
            let r = h.rect_of(egui::Id::new(("rk_solo", ru, 2usize))).expect("chain C's Solo");
            h.click(r.center(), false, &mut |ui| view(ui));
        }).expect("the click edited the rack");
        let solo = |name: &str| nd.chains.iter().find(|c| c.name == name).map(|c| c.solo);
        assert_eq!((solo("B"), solo("C")), (Some(false), Some(true)), "C is soloed, B isn't");
        // Duplicate Chain on C's row: no panic, the copy follows C
        let nd = run(&mut app, &d, &|h, view| {
            let r = h.rect_of(egui::Id::new(("rk_ch", ru, 2usize))).expect("chain C's name");
            h.click(r.center(), true, &mut |ui| view(ui));
            assert!(h.click_label("Duplicate Chain", &mut |ui| view(ui)), "the chain's menu: {:?}", h.labels());
        }).expect("the menu edited the rack");
        let names: Vec<&str> = nd.chains.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["B", "C", "C Copy"]);
    }

    #[test]
    fn a_device_click_edits_its_own_device_after_a_chain_went() {
        let mut app = App::for_tests();
        let mut d = app.song.device("rack").unwrap();
        let (a1, b1, b2) = (app.song.device("chorus").unwrap(), app.song.device("chorus").unwrap(), app.song.device("room_reverb").unwrap());
        let (b1u, b2u) = (b1.uid, b2.uid);
        d.chains = vec![Chain { name: "A".into(), devices: vec![a1], ..Default::default() }, Chain { name: "B".into(), devices: vec![b1, b2], ..Default::default() }];
        d.sel_chain = 1;
        d.sel_in_chain = 0;
        let ru = d.uid;
        let mut h = crate::testui::Harness::new(1200.0, 400.0);
        let body = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(1000.0, 300.0));
        let mut edited: Option<Device> = None;
        let mut view = |ui: &mut egui::Ui| {
            // (chain A gone from the rack being edited earlier in this pass)
            let mut nd = d.clone();
            nd.remove_chain(0);
            let mut changed = false;
            app.rack_view(ui, body, &d, &mut nd, &mut changed);
            if changed {
                edited = Some(nd);
            }
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let dot = h.rect_of(egui::Id::new(("rk_on", ru, 1usize, 0usize))).expect("chain B's first device's on/off dot");
        h.click(dot.center(), false, &mut view);
        drop(view);
        let nd = edited.expect("the click edited the rack");
        let find = |u: u64| nd.chains.iter().flat_map(|c| c.devices.iter()).find(|x| x.uid == u).map(|x| x.on);
        assert_eq!(find(b1u), Some(false), "the device clicked is switched off");
        assert_eq!(find(b2u), Some(true), "the one beside it isn't");
    }
}
