//! Session view: tracks as columns of clip slots, scenes as rows, a mixer under each column.

use crate::app::{App, BrowserItem, ClipSel, DetailMode, DropTarget, Rename};
use crate::engine::Pending;
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

pub const COL_W: f32 = 118.0;
/// A chain column's width (the Chain Mixer's columns are narrower than tracks).
pub const CHAIN_W: f32 = 74.0;

/// Where a chain column sits.
#[derive(Clone, Copy)]
pub struct ChainGeo {
    pub x: f32,
    pub w: f32,
    pub top: f32,
    pub slots_top: f32,
    pub stop_top: f32,
    pub bottom: f32,
    pub mixer_h: f32,
    pub io_h: f32,
}

/// The narrowest and widest a track's column can be dragged.
pub const MIN_COL_W: f32 = 52.0;
pub const MAX_COL_W: f32 = 420.0;

/// A track's column width in the Session View.
pub fn col_w_of(t: &crate::model::Track) -> f32 {
    if t.col_w > 0.0 { t.col_w.clamp(MIN_COL_W, MAX_COL_W) } else { COL_W }
}

/// Where each column starts (from the first track's left edge) and the total width.
pub fn col_lefts(widths: &[f32]) -> (Vec<f32>, f32) {
    let mut at = 0.0;
    let lefts = widths
        .iter()
        .map(|w| {
            let l = at;
            at += w;
            l
        })
        .collect();
    (lefts, at)
}

/// The column under `x` (measured from the first track's left edge), if any.
pub fn col_at(widths: &[f32], x: f32) -> Option<usize> {
    if x < 0.0 {
        return None;
    }
    let mut at = 0.0;
    for (i, w) in widths.iter().enumerate() {
        if x < at + w {
            return Some(i);
        }
        at += w;
    }
    None
}
const HEADER_H: f32 = 21.0;
const SLOT_H: f32 = 22.6;
const STOP_H: f32 = 22.0;
const MAIN_W: f32 = 130.0;
/// Height of the In/Out section above the mixer.
pub const IO_H: f32 = 142.0;

/// The grey Live uses for a selected track column or scene row.
fn hilite() -> Color32 {
    crate::theme::g(70)
}
/// The value arc of the mixer's send and pan knobs (cyan, like the original's mixer).
#[allow(non_snake_case)]
fn MIX_ARC() -> Color32 {
    crate::theme::knob_or(Color32::from_rgb(64, 196, 220))
}

/// Fill of a selected empty clip slot (sampled from the person's picture).
#[allow(non_snake_case)]
fn SLOT_SEL() -> Color32 {
    crate::theme::sel_or(Color32::from_rgb(176, 221, 235))
}

/// Lit colour of a track-stop square while its stop waits for the next launch step.
#[allow(non_snake_case)]
fn STOP_BLINK() -> Color32 {
    crate::theme::g(190)
}

/// One small track-stop square in a slot row.
fn stop_square_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    p: &egui::Painter,
    r: Rect,
    uid: u64,
    scene: usize,
    blink: bool,
) {
    let says = format!("Track Stop: {}, scene {}", app.song.tracks.iter().find(|t| t.uid == uid).map_or("", |t| &t.name), scene + 1);
    let resp = crate::craftpress::press_sense(ui, Id::new(("tstop", uid, r.min.y.round() as i32)), r, &says, Sense::CLICK);
    let sq = Rect::from_center_size(r.center(), vec2(9.0, 9.0));
    // the empty slots' squares stay plain while the track plays, like the original's (they
    // were outlined in the accent colour - purple in some themes - which the person flagged)
    p.rect_filled(sq, 1.5, if blink { STOP_BLINK() } else { BTN() });
    if resp.hovered() {
        p.rect_stroke(r, crate::theme::rr(1.0), Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 70)), StrokeKind::Inside);
    }
    app.hint(&resp, "Track Stop", "Stops this track's clip when playback reaches this scene row.");
    if resp.clicked() {
        app.stop_track_or_group(uid);
    }
}

/// The Track Delay row under a mixer strip.
const DELAY_H: f32 = 20.0;

impl App {
    /// Session record into an empty slot of an armed MIDI track: a new clip (default length
    /// from Preferences) that records what is played.
    pub fn record_into_slot(&mut self, ti: usize, s: usize) {
        if self.song.tracks.get(ti).and_then(|t| t.slots.get(s)).is_none_or(|c| c.is_some()) || self.refuse_new_clip(ti) {
            return;
        }
        let bar = self.song.bar_len();
        let color = self.song.tracks[ti].color;
        let len = bar * self.prefs.default_clip_bars.max(0.0625);
        self.song.tracks[ti].slots[s] = Some(Clip::midi("Recording", color, len));
        self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
        self.sel.set_track(TrackRef::Track(ti));
        self.changed();
        self.engine.sync_song(&self.song);
        self.launch_clip(ti, s);
        self.record = true;
        self.detail = DetailMode::Clip;
    }

    /// Count-in blink for waiting launches and stops: lit for the first half of every beat
    /// while the transport runs, so it counts the beats down to the launch. (Nothing can wait
    /// while the transport is stopped: a launch then starts it at once.)
    pub fn beat_blink(&self) -> bool {
        !self.rv.playing || self.rv.clock.rem_euclid(1.0) < 0.5
    }

    pub fn session_view(&mut self, ui: &mut egui::Ui) {
        let area = ui.max_rect();
        let painter = ui.painter().clone();
        painter.rect_filled(area, 0.0, WIN());
        self.note_focus(ui, area);
        // at large interface zooms the view can be short: the clip grid keeps room for its
        // header, three scene rows and the stop row, so the In/Out section folds away first and
        // then the whole mixer, instead of being drawn over the clips
        let grid_min = HEADER_H + 3.0 * SLOT_H + STOP_H;
        let room = area.height() - grid_min;
        let io_fits = self.show_io && room >= 232.0 + IO_H;
        // a short view keeps a slim mixer (volume, pan and the buttons; sends folded away)
        let slim = (172.0..232.0).contains(&room);
        let mixer_fits = room >= 172.0;
        let strip_h = if slim { 172.0 } else { 232.0 } + if self.show_delay { DELAY_H } else { 0.0 };
        let mixer_h = if self.show_mixer && mixer_fits { strip_h + if io_fits { IO_H } else { 0.0 } } else { 0.0 };
        let sends_shown = self.show_sends;
        if slim {
            self.show_sends = false;
        }
        self.mixer_split_y = if self.show_mixer && mixer_fits { Some(area.bottom() - mixer_h) } else { None };
        let n_ret_shown = if self.show_returns { self.song.returns.len() } else { 0 };
        let right_w = n_ret_shown as f32 * COL_W + MAIN_W;
        let tracks_area = Rect::from_min_max(area.min, pos2((area.right() - right_w).max(area.left() + 60.0), area.bottom()));
        let right_area = Rect::from_min_max(pos2(tracks_area.right(), area.top()), area.max);
        let slots_top = area.top() + HEADER_H;
        let stop_top = area.bottom() - mixer_h - STOP_H;
        let slots_rect = Rect::from_min_max(pos2(area.left(), slots_top), pos2(area.right(), stop_top));
        let n_scenes = self.song.scenes.len();

        // scrolling
        let content_h = n_scenes as f32 * SLOT_H;
        let vis_tracks = self.visible_tracks();
        let cols = self.session_cols(&vis_tracks);
        let widths: Vec<f32> = cols.iter().map(|&(ti, ch)| if ch.is_some() { CHAIN_W } else { col_w_of(&self.song.tracks[ti]) }).collect();
        let (lefts, total_w) = col_lefts(&widths);
        let content_w = total_w + 96.0;
        let io_h = if self.show_mixer && mixer_fits && io_fits { IO_H } else { 0.0 };
        let show_mixer = self.show_mixer && mixer_fits;
        self.session_scroll_x -= sideways(ui, area);
        if ui.rect_contains_pointer(slots_rect) {
            self.session_scroll_y -= ui.input(|i| i.smooth_scroll_delta.y);
        }
        // a middle-button drag pans the grid: sideways through the tracks anywhere (`sideways`),
        // up and down through the scenes when it starts on the clip slots
        if let Some(d) = crate::widgets::middle_drag(ui, area)
            && crate::widgets::middle_origin(ui.ctx()).is_some_and(|o| slots_rect.contains(o))
        {
            self.session_scroll_y -= d.y;
        }
        self.session_scroll_x = self.session_scroll_x.clamp(0.0, (content_w - tracks_area.width()).max(0.0));
        self.session_scroll_y = self.session_scroll_y.clamp(0.0, (content_h - slots_rect.height() + 60.0).max(0.0));

        // the selected clip's scene row is highlighted across everything, like Live
        let sel_row = match self.sel.clip() {
            Some(ClipSel::Slot(_, s)) => Some(s),
            _ => self.picked_scene(),
        };
        let tp = painter.with_clip_rect(tracks_area);
        for s in 0..n_scenes {
            let y = slots_top + s as f32 * SLOT_H - self.session_scroll_y;
            // (kept inside the clip grid: a tall mixer covers the lower rows, and neither the
            // highlight nor the row lines may show through it or the stop row)
            if y + SLOT_H >= slots_top && y <= stop_top && sel_row == Some(s) {
                painter.with_clip_rect(slots_rect).rect_filled(Rect::from_min_max(pos2(area.left(), y), pos2(area.right(), y + SLOT_H)), 0.0, hilite());
            }
        }

        // something being dragged over the grid: a column that can take it lights up, like the
        // original (a browser item, or a session clip moving to another slot)
        let drag_item: Option<BrowserItem> = egui::DragAndDrop::payload::<BrowserItem>(ui.ctx()).map(|a| (*a).clone());
        let clip_drag: Option<crate::app::ClipDrag> = egui::DragAndDrop::payload::<crate::app::ClipDrag>(ui.ctx()).map(|a| *a);
        let drag_pos = if drag_item.is_some() || clip_drag.is_some() { ui.input(|i| i.pointer.hover_pos()) } else { None };
        let clip_kind = clip_drag.and_then(|d| self.song.tracks.get(d.ti).and_then(|t| t.slots.get(d.s)).and_then(|c| c.as_ref()).map(|c| if c.is_audio() { TrackKind::Audio } else { TrackKind::Midi }));

        // track columns (members of a folded group are hidden)
        for (vi, &(ti, chain)) in cols.iter().enumerate() {
            let cw = widths[vi];
            let x = tracks_area.left() + lefts[vi] - self.session_scroll_x;
            if x + cw < tracks_area.left() || x > tracks_area.right() {
                continue;
            }
            if let Some(k) = chain {
                let geo = ChainGeo { x, w: cw, top: area.top(), slots_top, stop_top, bottom: area.bottom(), mixer_h: if show_mixer { mixer_h } else { 0.0 }, io_h };
                self.chain_column(ui, &tp, ti, k, geo, tracks_area);
                continue;
            }
            let col = Rect::from_min_max(pos2(x, area.top()), pos2(x + cw, area.bottom()));
            self.drop_zones.push((col.intersect(tracks_area), DropTarget::Track(TrackRef::Track(ti))));
            let selected = self.sel.track() == TrackRef::Track(ti);
            let drag_over = drag_pos.is_some_and(|p| col.intersect(tracks_area).contains(p))
                && drag_item.as_ref().is_some_and(|it| self.drop_ok(it, ti));
            // the selected track's column is lighter all the way down (through the empty space too)
            if selected || drag_over {
                tp.rect_filled(Rect::from_min_max(pos2(x, slots_top), pos2(x + cw, stop_top)), 0.0, hilite());
            }
            if drag_over {
                // and the header too, so the whole track reads as the target
                tp.rect_filled(Rect::from_min_size(col.min, vec2(cw, HEADER_H)), 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 40));
            }
            self.track_header(ui, &tp, Rect::from_min_size(col.min, vec2(cw, HEADER_H)), TrackRef::Track(ti), tracks_area);
            self.col_resize(ui, ti, x + cw, area.top(), tracks_area);
            let sp = tp.with_clip_rect(slots_rect.intersect(tracks_area));
            // a pad grid's window over the clips (8 tracks x 8 scenes), framed like the original
            // frames a controller's
            if !self.prefs.grid_in.is_empty() && ti >= self.grid_track && ti < self.grid_track + 8 {
                let y0 = slots_top + self.grid_scene as f32 * SLOT_H - self.session_scroll_y;
                let y1 = y0 + 8.0f32.min((n_scenes - self.grid_scene.min(n_scenes)) as f32) * SLOT_H;
                let ring = Stroke::new(2.0, Color32::from_rgb(230, 70, 70));
                sp.line_segment([pos2(x, y0), pos2(x + cw, y0)], ring);
                sp.line_segment([pos2(x, y1), pos2(x + cw, y1)], ring);
                if ti == self.grid_track {
                    sp.line_segment([pos2(x + 1.0, y0), pos2(x + 1.0, y1)], ring);
                }
                if ti + 1 == (self.grid_track + 8).min(self.song.tracks.len()) {
                    sp.line_segment([pos2(x + cw - 1.0, y0), pos2(x + cw - 1.0, y1)], ring);
                }
            }
            let uid = self.song.tracks[ti].uid;
            let is_group = self.song.tracks[ti].is_group;
            // a group's buttons speak for the tracks inside it
            let members: Vec<usize> = if is_group { self.group_members(ti) } else { Vec::new() };
            let member_uids: Vec<u64> = if is_group { members.iter().map(|&m| self.song.tracks[m].uid).collect() } else { vec![uid] };
            let playing_now = member_uids.iter().any(|u| self.rv.tracks.get(u).and_then(|t| t.playing).is_some());
            // a stop waiting for the next launch step blinks on the beat, like a waiting clip
            let stop_blink = member_uids.iter().any(|u| self.rv.tracks.get(u).is_some_and(|t| matches!(t.queued, Some((Pending::Stop, _))))) && self.beat_blink();
            for s in 0..n_scenes {
                let y = slots_top + s as f32 * SLOT_H - self.session_scroll_y;
                if y + SLOT_H < slots_top || y > stop_top {
                    continue;
                }
                // (Key Map mode: every slot can take a key)
                self.map_spot(Rect::from_min_size(pos2(x, y), vec2(cw, SLOT_H)).intersect(slots_rect).intersect(tracks_area), MapTarget::Slot(uid, s));
                // row divider across all columns (clipped to the grid like the slots)
                sp.line_segment(
                    [pos2(x, y + SLOT_H - 1.0), pos2(x + cw, y + SLOT_H - 1.0)],
                    Stroke::new(1.0, LINE()),
                );
                // an empty slot shows the small track-stop square; a clip replaces it with its play button
                if is_group && members.iter().any(|&m| self.song.tracks[m].slots.get(s).is_some_and(Option::is_some)) {
                    // a row where a track inside the group has a clip: the group's launch button
                    let r = Rect::from_min_size(pos2(x + 1.0, y + 1.0), vec2(cw - 2.0, SLOT_H - 2.0));
                    let vis = r.intersect(slots_rect).intersect(tracks_area);
                    self.group_slot(ui, &sp, r, vis, ti, s, &members);
                    continue;
                }
                let filled = self.song.tracks[ti].slots.get(s).is_some_and(Option::is_some);
                let r = if filled {
                    Rect::from_min_size(pos2(x + 1.0, y + 1.0), vec2(cw - 2.0, SLOT_H - 2.0))
                } else {
                    // a selected empty slot is light blue across its whole width, square included,
                    // with a thin dark outline (from the person's picture)
                    if self.slot_picked(ti, s) {
                        let fr = Rect::from_min_size(pos2(x + 1.0, y + 1.0), vec2(cw - 2.0, SLOT_H - 3.0));
                        sp.rect_filled(fr, crate::theme::rr(1.0), SLOT_SEL());
                        sp.rect_stroke(fr, crate::theme::rr(1.0), Stroke::new(1.0, crate::theme::g(36)), StrokeKind::Inside);
                    }
                    let sq = Rect::from_min_size(pos2(x + 4.0, y + (SLOT_H - 9.0) * 0.5), vec2(9.0, 9.0));
                    if sq.intersects(slots_rect) {
                        let is_audio_rec = crate::engine::ext_input(&self.song.tracks[ti]);
                        let rec_armed = (self.song.tracks[ti].arm && (self.song.tracks[ti].kind == TrackKind::Midi || is_audio_rec)) || self.auto_armed(ti);
                        let recording_here = is_audio_rec && self.engine.lock().slot_rec.get(&uid) == Some(&s);
                        if rec_armed {
                            // an armed track's empty slot shows a record button where the stop
                            // square would be (like the original); only it starts a recording
                            let br = sq.expand(3.0);
                            let resp = crate::craftpress::press_sense(ui, Id::new(("slotrec", uid, s)), br, &format!("Clip Record: {}, scene {}", self.song.tracks[ti].name, s + 1), Sense::CLICK);
                            // dark grey like the stop squares (measured on the original): an armed
                            // track is ready to record, it is not recording
                            sp.circle_filled(sq.center(), 4.5, if recording_here { RED } else { BTN() });
                            if recording_here {
                                ui.ctx().request_repaint();
                            }
                            if resp.hovered() {
                                sp.circle_stroke(sq.center(), 4.5, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 70)));
                            }
                            if resp.clicked() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
                                if is_audio_rec {
                                    self.audio_record_into_slot(ti, s);
                                } else {
                                    self.record_into_slot(ti, s);
                                }
                            }
                            self.hint(&resp, "Clip Record", "Records a new clip into this slot from what you play (the track is armed).");
                        } else if !self.song.tracks[ti].no_stop.get(s).copied().unwrap_or(false) {
                            stop_square_ui(self, ui, &sp, sq, uid, s, stop_blink);
                        }
                    }
                    Rect::from_min_size(pos2(x + 15.0, y + 1.0), vec2(cw - 16.0, SLOT_H - 2.0))
                };
                let vis = r.intersect(slots_rect).intersect(tracks_area);
                self.clip_slot(ui, &sp, r, vis, ti, s);
            }
            // stop button row under the grid
            let sq = Rect::from_min_size(pos2(x + 1.0, stop_top + (STOP_H - 9.0) * 0.5), vec2(9.0, 9.0));
            let resp = crate::craftpress::press_sense(ui, Id::new(("stopbtn", uid)), sq.intersect(tracks_area), &format!("Clip Stop: {}", self.song.tracks[ti].name), Sense::CLICK);
            self.map_spot(sq.expand(3.0).intersect(tracks_area), MapTarget::TrackStop(uid));
            if resp.hovered() {
                tp.rect_stroke(sq, 1.5, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 70)), StrokeKind::Inside);
            }
            tp.rect_filled(sq, 1.5, if stop_blink { STOP_BLINK() } else { BTN() });
            if playing_now {
                tp.rect_stroke(sq, 1.5, Stroke::new(1.0, ACCENT()), StrokeKind::Inside);
            }
            self.hint(&resp, "Clip Stop", if is_group { "Stops the clips playing in every track of this group, on the next launch-quantization step." } else { "Stops the clip playing (or recording) in this track, on the next launch-quantization step." });
            if resp.clicked() {
                self.stop_track_or_group(uid);
            }
            // the status row is closed off by dark double lines above and below, like the original
            for yy in [stop_top, stop_top + STOP_H] {
                tp.line_segment([pos2(x, yy), pos2(x + cw, yy)], Stroke::new(2.0, crate::theme::g(36)));
            }
            // the track status display, right of the stop square (measured in the original):
            // - a looping session clip: how many times it has come round, a pie in the clip's
            //   colour whose darker part grows clockwise as the loop plays, and the loop length
            //   in beats
            // - a one-shot clip: the time it has left
            // - otherwise: a thin line that walks right as the arrangement position moves
            let st = Rect::from_min_max(pos2(sq.right() + 4.0, stop_top + 2.0), pos2(x + cw - 3.0, stop_top + STOP_H - 2.0)).intersect(tracks_area);
            let stresp = ui.interact(st, Id::new(("tstatus", uid)), Sense::HOVER);
            let tv = self.rv.tracks.get(&uid).cloned().unwrap_or_default();
            let num_col = crate::theme::g(150);
            let mut drew = false;
            if let Some(ps) = tv.playing
                && let Some(c) = self.song.tracks[ti].slots.get(ps.slot).and_then(|c| c.as_ref()) {
                    drew = true;
                    if c.looping {
                        // (from its Start marker once, then round its loop - #1381)
                        let passes = crate::model::ClipPasses::new(c, 0.0);
                        let el = (self.rv.clock - ps.origin).max(0.0);
                        let k = passes.at(el);
                        let (at, from, to) = passes.pass(k);
                        let (pass, prog, len) = (k + 1, ((el - at) / (to - from)).clamp(0.0, 1.0) as f32, passes.round());
                        let cy = stop_top + STOP_H * 0.5;
                        tp.text(pos2(x + cw * 0.35, cy), Align2::CENTER_CENTER, pass.to_string(), small(), num_col);
                        let cc = pos2(x + cw * 0.59, cy);
                        let rad = 6.5;
                        let base = rgb(c.color);
                        tp.circle_filled(cc, rad, base);
                        if prog > 0.0 {
                            // the played part, a shade darker: one solid shape (a single mesh,
                            // so no light seams between slices bleed through), the outline drawn
                            // over its edge
                            let dark = shade(base, 0.74);
                            let mut mesh = egui::Mesh::default();
                            mesh.colored_vertex(cc, dark);
                            let n = 48u32;
                            for k in 0..=n {
                                let a = -std::f32::consts::FRAC_PI_2 + prog * std::f32::consts::TAU * k as f32 / n as f32;
                                mesh.colored_vertex(pos2(cc.x + a.cos() * rad, cc.y + a.sin() * rad), dark);
                            }
                            for k in 1..=n {
                                mesh.add_triangle(0, k, k + 1);
                            }
                            tp.add(egui::Shape::mesh(mesh));
                        }
                        tp.circle_stroke(cc, rad, Stroke::new(1.0, crate::theme::g(20)));
                        let beats = if (len - len.round()).abs() < 1e-6 { format!("{}", len.round() as i64) } else { format!("{len:.2}") };
                        tp.text(pos2(x + cw * 0.83, cy), Align2::CENTER_CENTER, beats, small(), num_col);
                    } else {
                        let left = ((crate::model::once_len(c) - (self.rv.clock - ps.started_at)).max(0.0) * 60.0 / self.tempo_now()) as i64;
                        tp.text(pos2(st.left() + 2.0, st.center().y), Align2::LEFT_CENTER, format!("{}:{:02}", left / 60, left % 60), tiny(), TEXT());
                    }
                }
            if !drew && !tv.arr_off {
                // the arrangement around the playback position, as the original shows it: a
                // window of about 20 beats at 4.5 px a beat - the line moves in from the start
                // and stops in the middle (about 10 beats in), the track's arrangement clips
                // scrolling past under it in their colours (measured on the original playing a
                // 64-bar clip: the clip's end met the line on the bar it ends)
                const PX_BEAT: f32 = 4.5;
                let (x0, x1) = (x + 22.0, x + cw - 5.0);
                let beat = self.rv.beat.max(0.0) as f32;
                let lx = x0 + (beat * PX_BEAT).min(((x1 - x0) * 0.5).max(1.0));
                let from = beat - (lx - x0) / PX_BEAT;
                let to = from + (x1 - x0) / PX_BEAT;
                if let Some(t) = self.song.tracks.get(ti) {
                    for c in &t.arrangement {
                        let (s, e) = (c.start as f32, (c.start + c.len) as f32);
                        if e <= from || s >= to {
                            continue;
                        }
                        let a = x0 + (s.max(from) - from) * PX_BEAT;
                        let b = x0 + (e.min(to) - from) * PX_BEAT;
                        let [r, g, bl] = c.clip.color;
                        tp.rect_filled(Rect::from_min_max(pos2(a, stop_top + 4.0), pos2(b.max(a + 1.0), stop_top + STOP_H - 4.0)), 0.0, Color32::from_rgb(r, g, bl));
                    }
                }
                tp.line_segment([pos2(lx, stop_top + 5.0), pos2(lx, stop_top + STOP_H - 5.0)], Stroke::new(1.5, crate::theme::g(170)));
            }
            self.hint(&stresp, "Track Status Display", "What this track is doing. A playing loop shows how many times it has come round, a pie that fills as it plays and its length in beats; a one-shot clip counts down; otherwise a thin line follows the playback position over the track's arrangement clips, which scroll past once it is about ten beats in.");
            if show_mixer {
                let mr = Rect::from_min_max(pos2(x, area.bottom() - mixer_h), pos2(x + cw, area.bottom()));
                let (ior, mr) = (Rect::from_min_max(mr.min, pos2(mr.right(), mr.top() + io_h)), Rect::from_min_max(pos2(mr.left(), mr.top() + io_h), mr.max));
                if io_h > 0.0 {
                    self.io_section(ui, &tp, ior, TrackRef::Track(ti), tracks_area);
                }
                self.mixer_strip(ui, &tp, mr, TrackRef::Track(ti), tracks_area);
            }
        }
        // a session clip being dragged: like the original, a see-through copy of the clip
        // sits in the slot it would land in (no column lights up); off the grid it simply
        // follows the pointer
        if let (Some(cd), Some(p)) = (clip_drag, drag_pos)
            && let Some(c) = self.song.tracks.get(cd.ti).and_then(|t| t.slots.get(cd.s)).and_then(|c| c.as_ref()) {
                let col = col_at(&widths, p.x - tracks_area.left() + self.session_scroll_x);
                let row = ((p.y - slots_top + self.session_scroll_y) / SLOT_H).floor();
                let snapped = (tracks_area.contains(p) && slots_rect.contains(p) && row >= 0.0)
                    .then_some(col)
                    .flatten()
                    .map(|c| (c, row as usize))
                    .filter(|&(vi, s)| vi < cols.len() && cols[vi].1.is_none() && s < n_scenes && clip_kind.is_some_and(|k| self.song.tracks[cols[vi].0].kind == k));
                let gr = match snapped {
                    Some((vi, s)) => Rect::from_min_size(
                        pos2(tracks_area.left() + lefts[vi] - self.session_scroll_x + 1.0, slots_top + s as f32 * SLOT_H - self.session_scroll_y + 1.0),
                        vec2(widths[vi] - 2.0, SLOT_H - 2.0),
                    ),
                    None => Rect::from_min_size(pos2(p.x - 14.0, p.y - SLOT_H * 0.5), vec2(COL_W - 3.0, SLOT_H - 2.0)),
                };
                let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("clip_ghost")));
                // (drawn as the clip itself is - its fill, launch pill, triangle and name - a little
                // see-through, so it reads as the clip being moved)
                let see = |c: Color32| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 200);
                let fill = shade(if c.active { rgb(c.color) } else { crate::theme::g(108) }, 0.86);
                let rad = crate::theme::rr(3.0);
                lp.rect_filled(gr, rad, see(fill));
                lp.rect_stroke(gr, rad, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 160)), StrokeKind::Inside);
                let pill = Rect::from_min_max(gr.min + vec2(2.0, 2.0), pos2(gr.left() + 17.0, gr.bottom() - 2.0));
                lp.rect_filled(pill, crate::theme::rr(2.0), see(shade(fill, 0.7)));
                play_triangle(&lp, pill.center() + vec2(0.5, 0.0), 8.0, see(crate::theme::on_fill(shade(fill, 0.7))));
                lp.with_clip_rect(Rect::from_min_max(pos2(pill.right(), gr.top()), pos2(gr.right() - 3.0, gr.bottom())))
                    .text(pos2(pill.right() + 5.0, gr.center().y), Align2::LEFT_CENTER, &c.name, small(), see(crate::theme::on_fill(fill)));
                if ui.input(|i| i.modifiers.ctrl || i.modifiers.alt) {
                    // copying: a small plus at the end
                    lp.text(pos2(gr.right() - 6.0, gr.center().y), Align2::CENTER_CENTER, "+", small(), crate::theme::on_fill(fill));
                }
            }        // empty space where a new track can be dropped (kept invisible like the original); a
        // sample dropped there lands in the scene row under the pointer
        let ex = tracks_area.left() + total_w - self.session_scroll_x;
        if ex < tracks_area.right() - 20.0 {
            // the whole empty area to the right of the tracks takes drops, from the top of the
            // grid down through the mixer and I/O rows (as in the original)
            let r = Rect::from_min_max(pos2(ex + 2.0, area.top()), pos2(tracks_area.right(), area.bottom()));
            if r.width() > 10.0 {
                self.drop_zones.push((r, DropTarget::NewTrack));
                // a right-click there: the Insert menu (tracks and scenes), as in the original
                let eresp = crate::craftpress::press_sense(ui, Id::new("session_empty_area"), r, "Session Grid", Sense::CLICK);
                egui::Popup::context_menu(&eresp).style(crate::menus::dark_menu).show(|ui| self.empty_area_menu(ui));
                for s in 0..n_scenes {
                    let y = slots_top + s as f32 * SLOT_H - self.session_scroll_y;
                    let rr = Rect::from_min_max(pos2(r.left(), y), pos2(r.right(), y + SLOT_H)).intersect(slots_rect);
                    if rr.height() > 0.0 {
                        self.drop_zones.push((rr, DropTarget::NewTrackRow(s)));
                    }
                }
            }
            // like the original, the empty space says this - at the fourth row's height when
            // there is room, and folded onto three lines in a narrow strip (as after scrolling
            // to the last track, seen on the person's running copy)
            let room = tracks_area.right() - ex;
            if room > 220.0 {
                tp.text(pos2((ex + tracks_area.right()) * 0.5, slots_top + 3.5 * SLOT_H), Align2::CENTER_CENTER, "Drop Files and Devices Here", small(), crate::theme::g(176));
            } else if room > 56.0 {
                let cx = (ex + tracks_area.right()) * 0.5;
                for (k, line) in ["Drop Files", "and Devices", "Here"].iter().enumerate() {
                    tp.text(pos2(cx, slots_top + 5.5 * SLOT_H + k as f32 * 15.0), Align2::CENTER_CENTER, *line, small(), crate::theme::g(176));
                }
            }
        }

        // returns, scene column and main, pinned right
        painter.rect_filled(right_area, 0.0, WIN());
        let mut x = right_area.left();
        for ri in 0..n_ret_shown {
            let col = Rect::from_min_max(pos2(x, area.top()), pos2(x + COL_W, area.bottom()));
            self.drop_zones.push((col, DropTarget::Track(TrackRef::Return(ri))));
            let selected = self.sel.track() == TrackRef::Return(ri);
            if selected {
                painter.with_clip_rect(slots_rect).rect_filled(Rect::from_min_max(pos2(x, slots_top), pos2(x + COL_W, stop_top)), 0.0, hilite());
            }
            self.track_header(ui, &painter, Rect::from_min_size(col.min, vec2(COL_W, HEADER_H)), TrackRef::Return(ri), right_area);
            let scp = painter.with_clip_rect(slots_rect);
            for s in 0..n_scenes {
                let y = slots_top + s as f32 * SLOT_H - self.session_scroll_y;
                if y + SLOT_H < slots_top || y > stop_top {
                    continue;
                }
                // (a return holds no clips: its rows are empty, without the stop squares a
                // track's empty slots show, as the person says the original's are)
                scp.line_segment([pos2(x, y + SLOT_H - 1.0), pos2(x + COL_W, y + SLOT_H - 1.0)], Stroke::new(1.0, LINE()));
            }
            if show_mixer {
                let mr = Rect::from_min_max(pos2(x, area.bottom() - mixer_h), pos2(x + COL_W, area.bottom()));
                let (ior, mr) = (Rect::from_min_max(mr.min, pos2(mr.right(), mr.top() + io_h)), Rect::from_min_max(pos2(mr.left(), mr.top() + io_h), mr.max));
                if io_h > 0.0 {
                    self.io_section(ui, &painter, ior, TrackRef::Return(ri), right_area);
                }
                self.mixer_strip(ui, &painter, mr, TrackRef::Return(ri), right_area);
            }
            x += COL_W;
        }
        // the Main column holds the scene launchers, like the original
        let col = Rect::from_min_max(pos2(x, area.top()), pos2(area.right(), area.bottom()));
        self.drop_zones.push((col, DropTarget::Track(TrackRef::Master)));
        self.track_header(ui, &painter, Rect::from_min_size(col.min, vec2(col.width(), HEADER_H)), TrackRef::Master, right_area);
        let scp = painter.with_clip_rect(slots_rect);
        for s in 0..n_scenes {
            let y = slots_top + s as f32 * SLOT_H - self.session_scroll_y;
            if y + SLOT_H < slots_top || y > stop_top {
                continue;
            }
            scp.line_segment([pos2(x, y + SLOT_H - 1.0), pos2(area.right(), y + SLOT_H - 1.0)], Stroke::new(1.0, LINE()));
            let r = Rect::from_min_size(pos2(x, y), vec2(area.right() - x, SLOT_H));
            self.map_spot(r.intersect(slots_rect), MapTarget::Scene(s));
            self.scene_slot(ui, &scp, r, r.intersect(slots_rect), s);
        }
        // the Main track's stop row, like the original: Stop All Clips square on the left, and on
        // the right the global Follow Actions switch and Back to Arrangement
        let sq = Rect::from_min_size(pos2(x + 4.0, stop_top + (STOP_H - 9.0) * 0.5), vec2(9.0, 9.0));
        let resp = crate::craftpress::press_sense(ui, Id::new("stopall"), sq.expand(3.0).intersect(right_area), "Stop All Clips", Sense::CLICK);
        self.map_spot(sq.expand(3.0).intersect(right_area), MapTarget::StopAll);
        painter.rect_filled(sq, 1.5, BTN());
        if resp.hovered() {
            painter.rect_stroke(sq.expand(2.0), crate::theme::rr(1.0), Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 70)), StrokeKind::Inside);
        }
        self.hint(&resp, "Stop All Clips", "Stops every playing or recording clip, on the next launch-quantization step. Same as pressing the stop square in every track at once.");
        if resp.clicked() {
            // (slot takes finish first - #675)
            self.stop_all_clips();
        }
        let b2 = Rect::from_min_size(pos2(area.right() - 24.0, stop_top + (STOP_H - 14.0) * 0.5), vec2(20.0, 14.0));
        let b1 = Rect::from_min_size(pos2(b2.left() - 24.0, b2.top()), vec2(20.0, 14.0));
        // follow actions on/off: a ▶ with three dots
        let fa = crate::craftpress::press_sense(ui, Id::new("followactions"), b1.intersect(right_area), "Enable Follow Actions Globally", Sense::CLICK);
        let on = self.follow_actions_on;
        painter.rect_filled(b1, crate::theme::rr(2.0), if on { crate::theme::g(90) } else if fa.hovered() { PANEL3() } else { BTN() });
        let fc = if on { crate::theme::g(230) } else { DIM() };
        play_triangle(&painter, pos2(b1.left() + 7.0, b1.center().y), 7.0, fc);
        for k in 0..3 {
            painter.circle_filled(pos2(b1.right() - 5.0, b1.top() + 3.5 + k as f32 * 3.5), 1.0, fc);
        }
        if fa.clicked() {
            self.follow_actions_on = !self.follow_actions_on;
        }
        self.hint(&fa, "Enable Follow Actions Globally", "When off, no clip's follow action fires anywhere in the Set.");
        // back to arrangement: lit orange while session clips override the arrangement
        let ba = crate::craftpress::press_sense(ui, Id::new("backtoarr_main"), b2.intersect(right_area), "Back to Arrangement", Sense::CLICK);
        let over = self.rv.any_override;
        painter.rect_filled(b2, crate::theme::rr(2.0), if over { ACCENT() } else if ba.hovered() { PANEL3() } else { BTN() });
        let bc = if over { crate::theme::on_fill(ACCENT()) } else { DIM() };
        play_triangle(&painter, pos2(b2.left() + 6.0, b2.center().y), 7.0, bc);
        for k in 0..3 {
            painter.line_segment([pos2(b2.left() + 11.0, b2.top() + 3.5 + k as f32 * 3.5), pos2(b2.right() - 3.0, b2.top() + 3.5 + k as f32 * 3.5)], Stroke::new(1.2, bc));
        }
        if ba.clicked() && over {
            self.engine.lock().back_to_arrangement();
        }
        self.hint(&ba, "Back to Arrangement", "Lights up while session clips play instead of the arrangement. Click it to hand playback back to the arrangement (F10).");
        if show_mixer {
            let mr = Rect::from_min_max(pos2(x, area.bottom() - mixer_h), pos2(area.right(), area.bottom()));
            let (ior, mr) = (Rect::from_min_max(mr.min, pos2(mr.right(), mr.top() + io_h)), Rect::from_min_max(pos2(mr.left(), mr.top() + io_h), mr.max));
            if io_h > 0.0 {
                self.io_section(ui, &painter, ior, TrackRef::Master, right_area);
            }
            self.mixer_strip(ui, &painter, mr, TrackRef::Master, right_area);
        }
        self.show_sends = sends_shown;
        // scrollbar hint
        if content_h > slots_rect.height() {
            let frac = slots_rect.height() / content_h;
            let h = slots_rect.height() * frac;
            let y = slots_rect.top() + self.session_scroll_y / content_h * slots_rect.height();
            painter.rect_filled(Rect::from_min_size(pos2(right_area.left() - 5.0, y), vec2(4.0, h)), crate::theme::rr(3.0), PANEL3());
        }
    }

    /// The mixer as one row (used under the arrangement): a name plate and a mixer strip per
    /// track, the returns and the Main track pinned on the right.
    pub fn mixer_row(&mut self, ui: &mut egui::Ui, area: Rect) {
        let painter = ui.painter().clone();
        painter.rect_filled(area, 0.0, WIN());
        painter.line_segment([area.left_top(), area.right_top()], Stroke::new(1.0, LINE()));
        let n_ret = if self.show_returns { self.song.returns.len() } else { 0 };
        let right_w = n_ret as f32 * COL_W + MAIN_W;
        let tracks_area = Rect::from_min_max(area.min, pos2((area.right() - right_w).max(area.left() + 60.0), area.bottom()));
        let right_area = Rect::from_min_max(pos2(tracks_area.right(), area.top()), area.max);
        let tp = painter.with_clip_rect(tracks_area);
        let vis = self.visible_tracks();
        let cols = self.session_cols(&vis);
        let widths: Vec<f32> = cols.iter().map(|&(ti, ch)| if ch.is_some() { CHAIN_W } else { col_w_of(&self.song.tracks[ti]) }).collect();
        let (lefts, total_w) = col_lefts(&widths);
        // (scrolled for itself: placed by the Session View's scroll, which only that view could
        // change, the tracks past its right edge were out of reach - #1280)
        let most = (total_w - tracks_area.width()).max(0.0);
        self.mixer_scroll_x = (self.mixer_scroll_x - sideways(ui, area)).clamp(0.0, most);
        for (vi, &(ti, chain)) in cols.iter().enumerate() {
            let cw = widths[vi];
            let x = tracks_area.left() + lefts[vi] - self.mixer_scroll_x;
            if x + cw < tracks_area.left() || x > tracks_area.right() {
                continue;
            }
            if let Some(k) = chain {
                let geo = ChainGeo { x, w: cw, top: area.top(), slots_top: area.top() + HEADER_H, stop_top: area.top() + HEADER_H, bottom: area.bottom(), mixer_h: area.height() - HEADER_H, io_h: 0.0 };
                self.chain_column(ui, &tp, ti, k, geo, tracks_area);
                continue;
            }
            let col = Rect::from_min_max(pos2(x, area.top()), pos2(x + cw, area.bottom()));
            self.drop_zones.push((col.intersect(tracks_area), DropTarget::Track(TrackRef::Track(ti))));
            self.track_header(ui, &tp, Rect::from_min_size(col.min, vec2(cw, HEADER_H)), TrackRef::Track(ti), tracks_area);
            self.col_resize(ui, ti, x + cw, area.top(), tracks_area);
            self.mixer_strip(ui, &tp, Rect::from_min_max(pos2(x, area.top() + HEADER_H), col.max), TrackRef::Track(ti), tracks_area);
        }
        let mut x = right_area.left();
        for ri in 0..n_ret {
            let col = Rect::from_min_max(pos2(x, area.top()), pos2(x + COL_W, area.bottom()));
            self.drop_zones.push((col, DropTarget::Track(TrackRef::Return(ri))));
            self.track_header(ui, &painter, Rect::from_min_size(col.min, vec2(COL_W, HEADER_H)), TrackRef::Return(ri), right_area);
            self.mixer_strip(ui, &painter, Rect::from_min_max(pos2(x, area.top() + HEADER_H), col.max), TrackRef::Return(ri), right_area);
            x += COL_W;
        }
        let col = Rect::from_min_max(pos2(x, area.top()), area.max);
        self.drop_zones.push((col, DropTarget::Track(TrackRef::Master)));
        self.track_header(ui, &painter, Rect::from_min_size(col.min, vec2(col.width(), HEADER_H)), TrackRef::Master, right_area);
        self.mixer_strip(ui, &painter, Rect::from_min_max(pos2(x, area.top() + HEADER_H), col.max), TrackRef::Master, right_area);
    }

    /// The tempo now: the one it plays at (the tempo lane's or a scene's under way), or the Set's
    /// own while stopped.
    pub(crate) fn tempo_now(&self) -> f64 {
        if self.rv.playing && self.rv.tempo > 0.0 { self.rv.tempo } else { self.song.tempo }
    }

    /// The Session View's columns: each shown track, followed by its chains when its Chain
    /// Mixer is unfolded (track index, chain number in [`crate::model::chain_mixer`]'s list).
    pub fn session_cols(&self, vis: &[usize]) -> Vec<(usize, Option<usize>)> {
        let mut out = vec![];
        for &ti in vis {
            out.push((ti, None));
            let t = &self.song.tracks[ti];
            if t.chains_open
                && let Some((_, list)) = crate::model::chain_mixer(t) {
                    out.extend((0..list.len()).map(|k| (ti, Some(k))));
                }
        }
        out
    }

    /// One chain's name and mixing: (name, volume dB, pan -1..1, on, solo).
    fn chain_mix(&self, ti: usize, k: usize) -> Option<(String, f32, f32, bool, bool)> {
        let t = self.song.tracks.get(ti)?;
        let (di, list) = crate::model::chain_mixer(t)?;
        let d = &t.devices[di];
        let i = *list.get(k)?;
        if d.kind == "drum_kit" {
            let m = d.pad_mix.get(i).copied().unwrap_or_default();
            let name = d.pads.get(i).and_then(|p| p.as_ref()).and_then(|a| std::path::Path::new(&a.path).file_stem().map(|s| s.to_string_lossy().to_string())).unwrap_or_else(|| note_name(i as u8));
            Some((name, m.vol, m.pan, !m.mute, m.solo))
        } else {
            let c = d.chains.get(i)?;
            let name = if c.name.is_empty() { c.devices.first().map(|d| d.display_name()).unwrap_or_else(|| format!("Chain {}", i + 1)) } else { c.name.clone() };
            Some((name, c.vol_db, c.pan, !c.mute, c.solo))
        }
    }

    fn set_chain_mix(&mut self, ti: usize, k: usize, vol: f32, pan: f32, on: bool, solo: bool) {
        let Some((di, list)) = self.song.tracks.get(ti).and_then(crate::model::chain_mixer) else { return };
        let Some(&i) = list.get(k) else { return };
        let d = &mut self.song.tracks[ti].devices[di];
        if d.kind == "drum_kit" {
            if d.pad_mix.len() < crate::fx::KIT_PADS {
                d.pad_mix.resize(crate::fx::KIT_PADS, crate::model::PadMix::default());
            }
            let m = &mut d.pad_mix[i];
            (m.vol, m.pan, m.mute, m.solo) = (vol, pan, !on, solo);
        } else if let Some(c) = d.chains.get_mut(i) {
            (c.vol_db, c.pan, c.mute, c.solo) = (vol, pan, !on, solo);
        }
    }

    /// A chain's column in the Session View (its Chain Mixer unfolded): its name in the track's
    /// colour, an empty clip area (chains hold no clips) and its mixer strip - pan, volume,
    /// on/off and Solo.
    fn chain_column(&mut self, ui: &mut egui::Ui, p: &egui::Painter, ti: usize, k: usize, g: ChainGeo, clip: Rect) {
        let Some((name, mut vol, mut pan, mut on, mut solo)) = self.chain_mix(ti, k) else { return };
        let uid = self.song.tracks[ti].uid;
        let base = rgb(self.song.tracks[ti].color);
        let head = Rect::from_min_size(pos2(g.x, g.top), vec2(g.w, HEADER_H));
        let fill = shade(base, 0.82);
        p.rect_filled(head, 0.0, fill);
        p.rect_stroke(head, 0.0, Stroke::new(1.0, shade(base, 0.55)), StrokeKind::Inside);
        p.with_clip_rect(head.intersect(clip)).text(pos2(head.left() + 4.0, head.center().y), Align2::LEFT_CENTER, &name, small(), crate::theme::on_fill(fill));
        let hresp = crate::craftpress::press_sense(ui, Id::new(("chainhead", uid, k)), head.intersect(clip), &name, Sense::CLICK);
        self.hint(&hresp, &name, "A chain of this track's instrument, shown by the Chain Mixer. Its strip below sets the chain's volume, pan, on/off and Solo.");
        // (chains hold no clips: their part of the grid is plain)
        if g.stop_top > g.slots_top {
            p.rect_filled(Rect::from_min_max(pos2(g.x, g.slots_top), pos2(g.x + g.w, g.stop_top + STOP_H)), 0.0, crate::theme::g(40));
        }
        p.line_segment([pos2(g.x + g.w - 0.5, g.top), pos2(g.x + g.w - 0.5, g.bottom)], Stroke::new(1.0, crate::theme::g(30)));
        if g.mixer_h <= 0.0 {
            return;
        }
        let mr = Rect::from_min_max(pos2(g.x, g.bottom - g.mixer_h + g.io_h), pos2(g.x + g.w, g.bottom));
        let mut changed = false;
        // pan
        let kr = Rect::from_center_size(pos2(mr.center().x, mr.top() + 24.0), vec2(28.0, 28.0));
        if kr.intersects(clip) {
            let mut norm = (pan * 0.5 + 0.5).clamp(0.0, 1.0);
            let kresp = knob_at(ui, Id::new(("chainpan", uid, k)), &format!("Chain Pan: {name}"), kr, &mut norm, 0.5, crate::theme::knob_or(Color32::from_rgb(70, 120, 220)), true);
            if kresp.changed() {
                pan = (norm * 2.0 - 1.0).clamp(-1.0, 1.0);
                changed = true;
            }
            self.hint(&kresp, &format!("Chain Pan: {}", fmt_pan(pan)), "Where this chain sits left to right. Double-click to centre it.");
        }
        // volume
        let fr = Rect::from_min_max(pos2(mr.right() - 22.0, mr.top() + 46.0), pos2(mr.right() - 8.0, mr.bottom() - 10.0));
        if fr.intersects(clip) && fr.height() > 20.0 {
            let before = vol;
            let fresp = fader(ui, Id::new(("chainvol", uid, k)), &format!("Chain Volume: {name}"), fr, &mut vol, [0.0; 2], None);
            if (vol - before).abs() > 1e-6 {
                changed = true;
            }
            self.hint(&fresp, &format!("Chain Volume: {} dB", fmt_db(vol)), "This chain's level. Drag up or down; double-click for 0 dB.");
        }
        // on/off and Solo
        let ab = Rect::from_min_size(pos2(mr.left() + 6.0, mr.bottom() - 62.0), vec2((g.w - 34.0).clamp(18.0, 40.0), 18.0));
        if ab.intersects(clip) && toggle_named(ui, Id::new(("chainon", uid, k)), ab, on, &format!("{}", k + 1), &format!("Chain Activator: {name}"), ACCENT()).on_hover_text("Chain Activator: switch the chain on or off").clicked() {
            on = !on;
            changed = true;
        }
        let sb = Rect::from_min_size(pos2(ab.left(), ab.bottom() + 6.0), vec2(ab.width(), 16.0));
        if sb.intersects(clip) && toggle_named(ui, Id::new(("chainsolo", uid, k)), sb, solo, "S", &format!("Chain Solo: {name}"), SOLO()).on_hover_text("Solo this chain").clicked() {
            solo = !solo;
            changed = true;
        }
        if changed {
            self.set_chain_mix(ti, k, vol, pan, on, solo);
            self.changed();
        }
    }

    /// The right edge of a track's title bar: drag it to make the track's column (its clips,
    /// stop button and mixer strip) wider or narrower, like the original; double-click for the
    /// usual width (AbleCraft's own shortcut).
    fn col_resize(&mut self, ui: &mut egui::Ui, ti: usize, right: f32, top: f32, clip: Rect) {
        let Some(uid) = self.song.tracks.get(ti).map(|t| t.uid) else { return };
        let hr = Rect::from_min_max(pos2(right - 4.0, top), pos2(right + 3.0, top + HEADER_H)).intersect(clip);
        if hr.width() <= 0.0 {
            return;
        }
        let resp = ui.interact(hr, Id::new(("colw", uid)), Sense::CLICK | Sense::DRAG);
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if resp.dragged() {
            // (following the pointer, so the edge stays under it)
            if let Some(p) = resp.interact_pointer_pos() {
                let cur = col_w_of(&self.song.tracks[ti]);
                let w = (cur + (p.x - right)).clamp(MIN_COL_W, MAX_COL_W);
                if w != cur {
                    // (only the view needs it while dragging: the engine gets it on the release)
                    self.song.tracks[ti].col_w = w;
                    self.layout_dirty = true;
                }
            }
        }
        if resp.double_clicked() {
            self.song.tracks[ti].col_w = 0.0;
            self.changed();
        }
        self.hint(&resp, "Track Width", "Drag to make this track's column wider or narrower. Double-click for the usual width.");
    }

    pub fn track_header(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, tr: TrackRef, clip: Rect) {
        let Some(t) = self.song.track(tr).cloned() else { return };
        let t = &t;
        let col = rgb(t.color);
        // the master's name plate is neutral grey in the original
        // a header clicked to select its track turns light blue with dark text (as in the
        // original); picking a clip afterwards gives it back its colour
        let head_sel = self.header_picked(tr);
        let fill = if head_sel {
            crate::theme::sel_or(Color32::from_rgb(176, 221, 235))
        } else if t.kind == TrackKind::Master && t.color == [200, 200, 200] {
            crate::theme::hot_or(Color32::from_rgb(246, 108, 3))
        } else {
            col
        };
        p.rect_filled(r, 0.0, fill);
        let shown = if t.frozen.is_some() { format!("{} (Frozen)", t.name) } else { t.name.clone() };
        let is_group = t.is_group;
        let group_folded = t.group_folded;
        // the groups it sits in, outermost first
        let mut groups_in: Vec<[u8; 3]> = match tr {
            TrackRef::Track(ti) => self.song.ancestors(ti).iter().filter_map(|g| self.song.tracks.iter().find(|o| o.uid == *g)).map(|o| o.color).collect(),
            _ => Vec::new(),
        };
        groups_in.reverse();
        let indent = groups_in.len() as f32 * 3.0;
        let text_x = if is_group { r.left() + 18.0 + indent } else { r.left() + 5.0 + indent };
        // (the name stops short of the chain button when there is one: a long name ran under it)
        let chains_btn = matches!(tr, TrackRef::Track(_)) && crate::model::chain_mixer(t).is_some();
        let name_r = Rect::from_min_max(r.min, pos2(r.right() - if chains_btn { 20.0 } else { 2.0 }, r.bottom())).intersect(clip);
        p.with_clip_rect(name_r).text(pos2(text_x, r.center().y), Align2::LEFT_CENTER, &shown, small(), crate::theme::on_fill(fill));
        for (k, gc) in groups_in.iter().enumerate() {
            // a member: a stripe in each group's colour along its left edge, one per level
            p.rect_filled(Rect::from_min_size(r.min + vec2(k as f32 * 3.0, 0.0), vec2(3.0, r.height())), 0.0, shade(rgb(*gc), 0.75));
        }
        // the name plate's own click area, registered before the fold buttons on it so they sit
        // on top and keep their clicks (egui gives a click to the widget registered last: the
        // plate took the group's - #926)
        let resp = ui.interact(r.intersect(clip), Id::new(("thead", t.uid)), Sense::click_and_drag());
        if is_group {
            // the fold triangle: open (pointing down) or folded (pointing right)
            let c = pos2(r.left() + 9.0 + indent, r.center().y);
            let tri = if group_folded {
                vec![pos2(c.x - 2.5, c.y - 4.0), pos2(c.x + 3.0, c.y), pos2(c.x - 2.5, c.y + 4.0)]
            } else {
                vec![pos2(c.x - 4.0, c.y - 2.5), pos2(c.x + 4.0, c.y - 2.5), pos2(c.x, c.y + 3.0)]
            };
            p.add(egui::Shape::convex_polygon(tri, crate::theme::on_fill(fill), Stroke::NONE));
            let fr = Rect::from_center_size(c, vec2(16.0, r.height()));
            let fresp = crate::craftpress::press_sense(ui, Id::new(("groupfold", t.uid)), fr, &format!("Fold Group: {}", t.name), Sense::CLICK);
            // (a sweep across group fold buttons folds - or opens - every group it passes)
            if let Some(fold) = crate::widgets::paint_toggle(ui, &fresp, "session_group_fold", group_folded) {
                if let Some(tt) = self.song.track_mut(tr) {
                    tt.group_folded = fold;
                }
                self.changed();
                return;
            }
            self.hint(&fresp, "Fold Group", "Folds the group shut to hide its tracks, or opens it to show them.");
        }
        // the Chain Mixer's fold button: on a track whose instrument is a rack or a drum kit;
        // pointing down while folded, right while its chains show beside the track
        let has_chains = matches!(tr, TrackRef::Track(_)) && crate::model::chain_mixer(t).is_some();
        if has_chains {
            let c = pos2(r.right() - 11.0, r.center().y);
            let ink = crate::theme::on_fill(fill);
            p.circle_stroke(c, 6.0, Stroke::new(1.2, ink));
            let s = 3.0;
            let tri = if t.chains_open {
                vec![pos2(c.x - s * 0.6, c.y - s), pos2(c.x + s, c.y), pos2(c.x - s * 0.6, c.y + s)]
            } else {
                vec![pos2(c.x - s, c.y - s * 0.6), pos2(c.x + s, c.y - s * 0.6), pos2(c.x, c.y + s)]
            };
            p.add(egui::Shape::convex_polygon(tri, ink, Stroke::NONE));
            let fresp = crate::craftpress::press_sense(ui, Id::new(("chainfold", t.uid)), Rect::from_center_size(c, vec2(15.0, 15.0)).intersect(clip), &format!("Chain Mixer Fold Button: {}", t.name), Sense::CLICK);
            if fresp.clicked() {
                if let Some(tt) = self.song.track_mut(tr) {
                    tt.chains_open = !tt.chains_open;
                }
                self.changed();
                return;
            }
            self.hint(&fresp, "Chain Mixer Fold Button", "Shows or hides this track's instrument chains (a rack's chains, or a drum kit's pads) as columns of their own beside it, each with its volume, pan, on/off and Solo.");
        }
        if t.arm {
            p.circle_filled(pos2(r.right() - if has_chains { 25.0 } else { 9.0 }, r.center().y), 4.0, RED);
        }
        let name = t.name.clone();
        let _kind = t.kind;
        // Ctrl+click adds or removes a track; Shift+click picks every shown track between the
        // selected one and this one
        if resp.clicked() {
            let mods = ui.input(|i| i.modifiers);
            self.pick_track_header(tr, mods);
        } else if resp.drag_started() {
            self.pick_track_header(tr, egui::Modifiers::NONE);
        }
        // dragging a header sideways moves the track; it lands where the pointer lets go
        if let TrackRef::Track(ti) = tr {
            if resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            // (one move per pass: the moved track's header is drawn again further along this
            // same pass and saw the same release - it moved a second time, from its new place)
            let pass = ui.ctx().cumulative_pass_nr();
            let moved_id = Id::new("thead_moved_pass");
            let moved_now = ui.ctx().data(|d| d.get_temp::<u64>(moved_id)) == Some(pass);
            if resp.drag_stopped()
                && !moved_now
                && let Some(pp) = ui.input(|i| i.pointer.interact_pos()) {
                    // (the column under the pointer - each its own width, an open Chain
                    // Mixer's chain columns too, a folded group's tracks none - and the track it
                    // shows; counting steps of this column's width landed tracks away - #623)
                    let shown = self.visible_tracks();
                    let cols = self.session_cols(&shown);
                    let widths: Vec<f32> = cols.iter().map(|&(i, ch)| if ch.is_some() { CHAIN_W } else { col_w_of(&self.song.tracks[i]) }).collect();
                    let (lefts, _) = col_lefts(&widths);
                    if let Some(here) = cols.iter().position(|&c| c == (ti, None)) {
                        let x = lefts[here] + (pp.x - r.left());
                        let to = match col_at(&widths, x) {
                            Some(vi) => cols[vi].0,
                            None if x < 0.0 => cols[0].0,
                            None => cols[cols.len() - 1].0,
                        };
                        if to != ti {
                            ui.ctx().data_mut(|d| d.insert_temp(moved_id, pass));
                            self.move_track(ti, to);
                            return;
                        }
                    }
                }
        }
        // like the original: a double-click shows or hides the track's devices (rename with
        // Ctrl+R or the menu)
        if resp.double_clicked() {
            self.toggle_track_devices(tr);
        }
        let info = self.song.track(tr).map(|t| t.info.clone()).unwrap_or_default();
        self.hint(&resp, &name, if info.is_empty() { "Click to select the track; drag sideways to move it; double-click to show or hide its devices; Del deletes it. Ctrl+R renames it. Right-click for the track's menu." } else { &info });
        if resp.secondary_clicked() {
            self.pick_for_track_menu(tr);
        }
        egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| self.track_menu(ui, tr, false));
    }

    fn clip_slot(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, vis: Rect, ti: usize, s: usize) {
        if vis.width() <= 0.0 || vis.height() <= 0.0 {
            return;
        }
        let t = &self.song.tracks[ti];
        let uid = t.uid;
        let tv = self.rv.tracks.get(&uid).cloned().unwrap_or_default();
        let is_playing = tv.playing.map(|ps| ps.slot == s).unwrap_or(false);
        let is_queued = matches!(tv.queued, Some((Pending::Launch(q), _)) if q == s);
        // kept ready at the last transport stop: plays again on the next Play
        let is_ready = !self.rv.playing && tv.resume == Some(s);
        let selected = self.slot_picked(ti, s);
        let blink = self.beat_blink();
        if is_queued {
            ui.ctx().request_repaint();
        }
        let tri = Rect::from_min_size(r.min, vec2(18.0, r.height()));
        self.drop_zones.push((vis, DropTarget::Slot(ti, s)));
        match &t.slots[s] {
            Some(c) => {
                let launch_mode = c.launch_mode;
                let (clip_info, clip_name) = (c.info.clone(), c.name.clone());
                // a deactivated clip is drawn grey
                let col = if c.active { rgb(c.color) } else { crate::theme::g(108) };
                let fill = if selected { mix(col, Color32::WHITE, 0.3) } else { shade(col, 0.86) };
                let tile = r.shrink2(vec2(1.5, 1.0));
                let rad = crate::theme::rr(3.0);
                p.rect_filled(tile, rad, fill);
                // the launch button: a darker rounded pill at the clip's left end
                let pill = Rect::from_min_max(tile.min + vec2(2.0, 2.0), pos2(tile.left() + 17.0, tile.bottom() - 2.0));
                p.rect_filled(pill, crate::theme::rr(2.0), shade(fill, 0.7));
                // green while playing, and blinking green on the beat while waiting to start
                let tc = if is_playing || is_ready || (is_queued && blink) { GREEN } else { crate::theme::on_fill(shade(fill, 0.7)) };
                play_triangle(p, pill.center() + vec2(0.5, 0.0), 8.0, tc);
                if is_playing || is_ready {
                    p.rect_stroke(pill, crate::theme::rr(2.0), Stroke::new(1.0, GREEN), StrokeKind::Inside);
                }
                let name_right = if c.is_audio() { tile.right() - 16.0 } else { tile.right() - 3.0 };
                p.with_clip_rect(Rect::from_min_max(pos2(pill.right(), tile.top()), pos2(name_right, tile.bottom())).intersect(vis))
                    .text(pos2(pill.right() + 5.0, tile.center().y), Align2::LEFT_CENTER, &c.name, small(), crate::theme::on_fill(fill));
                if c.is_audio() {
                    crate::icons::draw(p, Rect::from_center_size(pos2(tile.right() - 9.0, tile.center().y), vec2(11.0, 11.0)), &crate::icons::BARS, shade(crate::theme::on_fill(fill), 0.9));
                }
                if is_playing
                    && let Some(ps) = tv.playing {
                        // (where the clip is in itself, start marker and loop counted - #544)
                        let prog = (crate::model::clip_pos(c, (self.rv.clock - ps.origin).max(0.0)) / c.length.max(0.25)).clamp(0.0, 1.0) as f32;
                        let full = tile.right() - 3.0 - (pill.right() + 3.0);
                        let br = Rect::from_min_size(pos2(pill.right() + 3.0, tile.bottom() - 3.0), vec2(full * prog, 2.0));
                        p.rect_filled(br, 1.0, shade(fill, 0.45));
                    }
                if selected {
                    let sel_edge = if crate::theme::is_dark() { Color32::WHITE } else { Color32::from_rgb(20, 20, 24) };
                    p.rect_stroke(tile, rad, Stroke::new(1.5, sel_edge), StrokeKind::Inside);
                } else if !crate::theme::is_dark() {
                    p.rect_stroke(tile, rad, Stroke::new(1.0, shade(fill, 0.68)), StrokeKind::Inside);
                }
                let tresp = crate::craftpress::press_sense(ui, Id::new(("slotplay", uid, s)), tri.intersect(vis), &format!("Clip Launch Button: {}", c.name), Sense::CLICK);
                let resp = ui.interact(Rect::from_min_max(pos2(tri.right(), r.top()), r.max).intersect(vis), Id::new(("slot", uid, s)), Sense::CLICK | Sense::DRAG);
                // dragging the clip's name moves it to another slot (Ctrl/Alt copies); one of a
                // picked block carries the whole block, which stays picked (#794)
                let in_block = selected && self.slot_block().is_some();
                if resp.drag_started() {
                    egui::DragAndDrop::set_payload(ui.ctx(), crate::app::ClipDrag { ti, s });
                    self.block_drag = in_block;
                    if !in_block {
                        self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                        self.sel.set_track(TrackRef::Track(ti));
                    }
                }
                if tresp.hovered() {
                    let pill = Rect::from_min_max(r.min + vec2(3.5, 3.0), pos2(r.left() + 18.5, r.bottom() - 3.0));
                    p.rect_stroke(pill, crate::theme::rr(2.0), Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
                }
                if resp.hovered() && !selected {
                    p.rect_stroke(r.shrink2(vec2(1.5, 1.0)), crate::theme::rr(3.0), Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 110)), StrokeKind::Inside);
                }
                self.hint(&tresp, "Clip Launch Button", "Plays this clip. It starts on the next bar (or whatever the launch quantization says) so it stays in time with everything else; while it waits, the button blinks on each beat, and it turns green once playing.\n\nEach track plays one clip at a time; clips on different tracks play together. How a click behaves (trigger, gate, toggle, repeat) is set in the clip's Launch panel.");
                let info = clip_info;
                if info.is_empty() {
                    self.hint(&resp, "Clip", "Click to select it; double-click to open it in the Clip View. Drag it to another slot to move it (hold Ctrl or Alt to copy), or into the empty space for a new track. Right-click for more.");
                } else {
                    self.hint(&resp, &clip_name, &info);
                }
                // letting go of something dragged here (an instrument, an effect, a sample) is
                // not a click: it only adds the item, it never launches this clip
                let dropping = egui::DragAndDrop::has_any_payload(ui.ctx());
                if matches!(launch_mode, LaunchMode::Gate | LaunchMode::Repeat)
                    && !dropping
                    && tresp.is_pointer_button_down_on()
                    && ui.input(|i| i.pointer.primary_pressed())
                {
                    self.launch_clip_held(ti, s);
                    // (only with "Select on Launch" on, as a Trigger or Toggle click - #979)
                    if self.prefs.select_on_launch {
                        self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                        self.sel.set_track(TrackRef::Track(ti));
                    }
                }
                if tresp.clicked() && !dropping {
                    if !matches!(launch_mode, LaunchMode::Gate | LaunchMode::Repeat) {
                        self.launch_clip(ti, s);
                    }
                    // "Select on Launch" (a preference, also in the clip's right-click menu)
                    if self.prefs.select_on_launch {
                        self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                        self.sel.set_track(TrackRef::Track(ti));
                    }
                }
                if resp.clicked() && !dropping && ui.input(|i| i.modifiers.shift) {
                    // Shift+click: a block of slots from the selected one to this one
                    self.extend_slot_block(ti, s);
                } else if resp.clicked() && !dropping {
                    // a single click only selects (the bottom panel keeps what it shows, like the
                    // original); a double-click opens the clip in the Clip View
                    self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                    self.sel.set_track(TrackRef::Track(ti));
                    self.sel.notes_mut().clear();
                }
                if resp.double_clicked() {
                    self.show_detail = true;
                    self.detail = DetailMode::Clip;
                }
                // right-clicking a clip selects it first, then opens its menu (one of a picked
                // block keeps the block picked: the menu's Delete takes them all - #795)
                if resp.secondary_clicked() && !in_block {
                    self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                    self.sel.set_track(TrackRef::Track(ti));
                    self.sel.notes_mut().clear();
                }
                egui::Popup::context_menu(&resp)
                    .style(crate::menus::dark_menu)
                    .show(|ui| self.clip_slot_menu(ui, ti, s));
            }
            None => {
                // (a selected empty slot's light-blue fill is drawn with the row, under the square)
                let armed = t.arm;
                let kind = t.kind;
                // (a drag from here draws a box: every slot it covers is picked - #793)
                let resp = ui.interact(vis, Id::new(("slot", uid, s)), Sense::CLICK | Sense::DRAG);
                if resp.hovered() {
                    p.rect_filled(r, crate::theme::rr(1.0), Color32::from_rgba_unmultiplied(255, 255, 255, 12));
                }
                if resp.drag_started() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
                    self.slot_box = Some((ti, s));
                    self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                    self.sel.set_track(TrackRef::Track(ti));
                }
                self.hint(&resp, "Empty Clip Slot", if armed { "The track is armed: the small circle records a new clip here. Double-click the slot to create an empty MIDI clip instead." } else if kind == TrackKind::Midi { "Double-click to create a MIDI clip. The small square stops the track. Drop instruments, effects or samples here." } else { "Drop a sample here to make an audio clip. The small square stops the track." });
                // letting go of something dragged here (an instrument, a clip, a sample) is not a
                // click: it must never start a recording
                let dropping = egui::DragAndDrop::has_any_payload(ui.ctx());
                if resp.clicked() && !dropping && ui.input(|i| i.modifiers.shift) {
                    self.extend_slot_block(ti, s);
                } else if resp.clicked() && !dropping {
                    // the slot body only selects; the record button (where the stop square
                    // sits, like the original) is drawn and handled with the row's squares
                    self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                    self.sel.set_track(TrackRef::Track(ti));
                }
                if resp.double_clicked() && kind == TrackKind::Midi && self.song.tracks[ti].slots[s].is_none() {
                    self.new_midi_clip(ti, s);
                }
                egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
                    if kind == TrackKind::Midi && ui.button("Insert MIDI Clip").clicked() {
                        self.new_midi_clip(ti, s);
                        ui.close();
                    }
                    if ui.button("Insert Scene").clicked() {
                        self.after_frame(move |a| {
                            a.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                            a.insert_scene();
                        });
                        ui.close();
                    }
                    let no_stop = self.song.tracks[ti].no_stop.get(s).copied().unwrap_or(false);
                    if crate::menus::ctx_item(ui, if no_stop { "Add Stop Button" } else { "Remove Stop Button" }, &crate::commands::keys("edit.split"), true) {
                        self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                        self.toggle_stop_button(ti, s);
                    }
                });
            }
        }
    }

    /// A group track's slot in a row where a track inside it has a clip: one launch button that
    /// plays that row for the whole group. It is green while any of those clips plays and blinks
    /// while they wait to start.
    #[allow(clippy::too_many_arguments)]
    fn group_slot(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, vis: Rect, gi: usize, s: usize, members: &[usize]) {
        if vis.width() <= 0.0 || vis.height() <= 0.0 {
            return;
        }
        let g = &self.song.tracks[gi];
        let (uid, gcol) = (g.uid, rgb(g.color));
        let mut playing = false;
        let mut queued = false;
        for &m in members {
            let tv = self.rv.tracks.get(&self.song.tracks[m].uid);
            playing |= tv.is_some_and(|t| t.playing.is_some_and(|ps| ps.slot == s));
            queued |= tv.is_some_and(|t| matches!(t.queued, Some((Pending::Launch(q), _)) if q == s));
        }
        if queued {
            ui.ctx().request_repaint();
        }
        let tile = r.shrink2(vec2(1.5, 1.0));
        let rad = crate::theme::rr(3.0);
        // a quieter tile than a clip: the group's colour, darkened, with no name
        let fill = shade(gcol, 0.55);
        p.rect_filled(tile, rad, fill);
        let pill = Rect::from_min_max(tile.min + vec2(2.0, 2.0), pos2(tile.left() + 17.0, tile.bottom() - 2.0));
        p.rect_filled(pill, crate::theme::rr(2.0), shade(fill, 0.7));
        let lit = playing || (queued && self.beat_blink());
        play_triangle(p, pill.center() + vec2(0.5, 0.0), 8.0, if lit { GREEN } else { crate::theme::on_fill(shade(fill, 0.7)) });
        if playing {
            p.rect_stroke(pill, crate::theme::rr(2.0), Stroke::new(1.0, GREEN), StrokeKind::Inside);
        }
        // a thin bar per member clip in that row, in the clip's colour, so the row reads at a glance
        let clips: Vec<[u8; 3]> = members.iter().filter_map(|&m| self.song.tracks[m].slots.get(s).and_then(|c| c.as_ref()).map(|c| c.color)).collect();
        let bars = Rect::from_min_max(pos2(pill.right() + 4.0, tile.center().y - 2.0), pos2(tile.right() - 4.0, tile.center().y + 2.0));
        if !clips.is_empty() && bars.width() > 4.0 {
            let w = bars.width() / clips.len() as f32;
            for (k, c) in clips.iter().enumerate() {
                let br = Rect::from_min_size(pos2(bars.left() + k as f32 * w, bars.top()), vec2((w - 2.0).max(1.0), bars.height()));
                p.with_clip_rect(vis).rect_filled(br, 1.0, rgb(*c));
            }
        }
        let resp = crate::craftpress::press_sense(ui, Id::new(("groupslot", uid, s)), vis, &format!("Group Slot Launch Button: {}, scene {}", self.song.tracks[gi].name, s + 1), Sense::CLICK);
        if resp.hovered() {
            p.rect_stroke(tile, rad, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 110)), StrokeKind::Inside);
        }
        self.hint(&resp, "Group Slot Launch Button", "Plays this row's clips in every track of the group at once (tracks with nothing in this row stop), like a scene launch for just this group.");
        if resp.clicked() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
            self.launch_group_row(gi, s);
            self.sel.set_track(TrackRef::Track(gi));
        }
    }

    /// A session clip's right-click menu, in the original's order: edit commands, the clip's own
    /// commands, track rendering, crop, slot and follow-action commands, the launch preference
    /// and a colour grid. Commands AbleCraft can't do yet are shown greyed out.
    fn clip_slot_menu(&mut self, ui: &mut egui::Ui, ti: usize, s: usize) {
        use crate::menus::{ctx_check as check, ctx_item as item};
        let Some(clip) = self.song.tracks.get(ti).and_then(|t| t.slots.get(s)).cloned().flatten() else {
            ui.close();
            return;
        };
        let sel = ClipSel::Slot(ti, s);
        let pick = |app: &mut App| {
            app.sel.set_clip(Some(sel));
            app.sel.set_track(TrackRef::Track(ti));
            app.sel.notes_mut().clear();
        };
        if item(ui, "Cut", &crate::commands::keys("edit.cut"), true) {
            pick(self);
            self.copy(true);
        }
        if item(ui, "Copy", &crate::commands::keys("edit.copy"), true) {
            pick(self);
            self.copy(false);
        }
        if item(ui, "Duplicate", &crate::commands::keys("edit.duplicate"), true) {
            pick(self);
            self.duplicate_selected();
        }
        if item(ui, "Delete", "Del", true) {
            // (one of a picked block: every clip in the block, as one step - #795)
            if self.slot_picked(ti, s) && self.slot_block().is_some() {
                self.delete_selected();
            } else {
                pick(self);
                if self.delete_slot_clip(ti, s) {
                    self.sel.set_clip(None);
                }
            }
        }
        ui.separator();
        if item(ui, "Rename", &crate::commands::keys("edit.rename"), true) {
            pick(self);
            self.renaming = Some((crate::app::Rename::Clip(sel), clip.name.clone()));
        }
        if item(ui, "Edit Info Text", "", true) {
            pick(self);
            self.renaming = Some((crate::app::Rename::ClipInfo(sel), clip.info.clone()));
        }
        if item(ui, "Extract Groove(s)", "", true) {
            pick(self);
            self.extract_groove(sel);
        }
        if item(ui, if clip.active { "Deactivate Clip" } else { "Activate Clip" }, "0", true) {
            if let Some(c) = self.clip_mut(sel) {
                c.active = !c.active;
            }
            self.changed();
        }
        if !clip.is_audio() && item(ui, "Export MIDI Clip...", "", true) {
            pick(self);
            self.export_midi_clip();
        }
        ui.separator();
        let frozen = self.song.tracks[ti].frozen.is_some();
        if frozen {
            if item(ui, "Unfreeze Track", &crate::commands::keys("edit.freeze_track"), true) {
                self.unfreeze_track(ti);
            }
        } else if item(ui, "Freeze Track", &crate::commands::keys("edit.freeze_track"), true) {
            self.freeze_track(ti, true);
        }
        if item(ui, "Bounce Track in Place", "", !frozen) {
            self.freeze_track(ti, false);
        }
        if item(ui, "Bounce to New Track", &crate::commands::keys("edit.bounce"), true) {
            pick(self);
            self.bounce_to_new_track();
        }
        let can_paste_bounce = matches!(self.clipboard, Some(crate::app::Clipboard::Clip(_)) | Some(crate::app::Clipboard::Arr(_))) && self.clip_src.is_some();
        if item(ui, "Paste Bounced Audio", &crate::commands::keys("edit.paste_bounced"), can_paste_bounce && self.song.tracks[ti].kind == TrackKind::Audio) {
            pick(self);
            self.paste_bounced_audio();
        }
        ui.separator();
        if item(ui, "Crop Clip", &crate::commands::keys("clip.crop"), !clip.is_audio()) {
            self.crop_session_clip(ti, s);
        }
        if item(ui, "Copy to Arrangement", "", true) {
            self.clip_to_arrangement(ti, s);
        }
        ui.separator();
        let no_stop = self.song.tracks[ti].no_stop.get(s).copied().unwrap_or(false);
        if item(ui, if no_stop { "Add Stop Button" } else { "Remove Stop Button" }, &crate::commands::keys("edit.split"), true) {
            self.toggle_stop_button(ti, s);
        }
        if item(ui, "Create Follow Action Chain", &crate::commands::keys("clip.follow_chain"), true) {
            self.follow_action_chain(ti, s);
        }
        ui.separator();
        if check(ui, self.prefs.select_on_launch, "Select on Launch (Pref)", "") {
            self.prefs.select_on_launch = !self.prefs.select_on_launch;
            self.prefs.save();
        }
        ui.separator();
        if let Some(c) = color_grid(ui, clip.color) {
            if let Some(cl) = self.clip_mut(sel) {
                cl.color = c;
            }
            self.changed();
        }
    }

    /// Crop Clip: a MIDI clip keeps only what lies inside its length; notes running past the
    /// end are cut there.
    pub fn crop_session_clip(&mut self, ti: usize, s: usize) {
        if self.refuse_locked(ti) {
            return;
        }
        let Some(Some(c)) = self.song.tracks.get_mut(ti).and_then(|t| t.slots.get_mut(s)) else { return };
        crop_notes(c);
        self.changed();
    }

    /// Create Follow Action Chain: this clip and the clips right under it (up to the first empty
    /// slot) each play once and hand over to the next; the last one goes back to the first of
    /// the chain - a Jump to its row, not First, which went to the track's first clip, outside
    /// the chain when it started lower down (#619).
    pub fn follow_action_chain(&mut self, ti: usize, s: usize) {
        let Some(t) = self.song.tracks.get_mut(ti) else { return };
        if t.slots.get(s).is_none_or(|c| c.is_none()) {
            return;
        }
        let mut end = s;
        while end + 1 < t.slots.len() && t.slots[end + 1].is_some() {
            end += 1;
        }
        for k in s..=end {
            if let Some(c) = t.slots[k].as_mut() {
                c.follow_action = if k == end && end > s { FollowAction::Jump(s) } else { FollowAction::Next };
                c.follow_after = 1;
            }
        }
        self.follow_actions_on = true;
        self.changed();
    }

    fn scene_slot(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, vis: Rect, s: usize) {
        if vis.height() <= 0.0 {
            return;
        }
        let picked = self.picked_scene() == Some(s);
        let sc = &self.song.scenes[s];
        // a picked scene: light blue across the cell with dark text (the person's running copy
        // of the original, round 143)
        let tc = if picked {
            let fr = Rect::from_min_max(r.min + vec2(1.0, 1.0), r.max - vec2(1.0, 2.0));
            p.rect_filled(fr, crate::theme::rr(1.0), SLOT_SEL());
            p.rect_stroke(fr, crate::theme::rr(1.0), Stroke::new(1.0, crate::theme::g(36)), StrokeKind::Inside);
            crate::theme::on_fill(SLOT_SEL())
        } else {
            TEXT()
        };
        let tri = Rect::from_min_size(r.min + vec2(4.0, 0.0), vec2(18.0, r.height()));
        let tresp = crate::craftpress::press_sense(ui, Id::new(("scenego", s)), tri.intersect(vis), &format!("Launch scene {}", sc.name), Sense::CLICK);
        play_triangle(p, tri.center(), 9.0, if tresp.hovered() { GREEN } else if picked { crate::theme::on_fill(SLOT_SEL()) } else { crate::theme::g(80) });
        let num = format!("{}", s + 1);
        p.text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, &num, small(), tc);
        let mut label = if sc.name == num { String::new() } else { sc.name.clone() };
        if let Some(t) = sc.tempo {
            label = format!("{label} {t:.0} BPM");
        }
        if let Some((n, d)) = sc.sig {
            label = format!("{label} {n}/{d}");
        }
        if !label.is_empty() {
            p.text(pos2(r.right() - 26.0, r.center().y), Align2::RIGHT_CENTER, label.trim(), small(), tc);
        }
        let name = sc.name.clone();
        if tresp.on_hover_text("Launch scene").clicked() {
            self.launch_scene(s);
        }
        let resp = crate::craftpress::press_sense(ui, Id::new(("scene", s)), Rect::from_min_max(pos2(tri.right(), r.top()), r.max).intersect(vis), &format!("Scene {name}"), Sense::CLICK);
        if resp.clicked() || resp.secondary_clicked() {
            self.pick_scene(s);
        }
        if resp.double_clicked() {
            self.renaming = Some((Rename::Scene(s), name.clone()));
        }
        egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
            use crate::menus::{ctx_check as check, ctx_item as item};
            if item(ui, "Launch Scene", "Enter", true) {
                self.launch_scene(s);
            }
            ui.separator();
            if item(ui, "Rename", &crate::commands::keys("edit.rename"), true) {
                self.renaming = Some((Rename::Scene(s), name.clone()));
            }
            if item(ui, "Insert Scene", &crate::commands::keys("create.scene"), true) {
                self.after_frame(move |a| {
                    a.sel.set_clip(Some(ClipSel::Slot(0, s)));
                    a.insert_scene();
                });
            }
            if item(ui, "Duplicate", &crate::commands::keys("edit.duplicate"), true) {
                self.after_frame(move |a| a.duplicate_scene(s));
            }
            if item(ui, "Delete", "Del", self.song.scenes.len() > 1) {
                self.after_frame(move |a| a.delete_scene(s));
            }
            ui.separator();
            // the scene's own tempo and time signature, taken from the Set's current ones
            let (has_t, has_sig) = self.song.scenes.get(s).map(|sc| (sc.tempo.is_some(), sc.sig.is_some())).unwrap_or((false, false));
            if check(ui, has_t, &format!("Scene Tempo ({:.0} BPM)", self.song.tempo), "") {
                if let Some(sc) = self.song.scenes.get_mut(s) {
                    sc.tempo = if has_t { None } else { Some(self.song.tempo) };
                }
                self.changed();
            }
            if check(ui, has_sig, &format!("Scene Time Signature ({}/{})", self.song.sig_num, self.song.sig_den), "") {
                if let Some(sc) = self.song.scenes.get_mut(s) {
                    sc.sig = if has_sig { None } else { Some((self.song.sig_num, self.song.sig_den)) };
                }
                self.changed();
            }
        });
    }

    /// The Track Delay field: drag up or down to move the track later or earlier (0.1 ms a
    /// pixel, Shift for 0.01), double-click for none.
    fn track_delay_field(&mut self, ui: &mut egui::Ui, p: &egui::Painter, dr: Rect, tr: TrackRef, t: &Track, clip: Rect) {
        p.rect_filled(dr, 0.0, WIN());
        p.line_segment([dr.left_top(), dr.right_top()], Stroke::new(1.0, LINE()));
        let fr = Rect::from_min_size(pos2(dr.left() + 6.0, dr.top() + 3.0), vec2((dr.width() - 12.0).min(96.0), DELAY_H - 6.0));
        if !fr.intersects(clip) {
            return;
        }
        let resp = ui.interact(fr.intersect(clip), Id::new(("tdelay", t.uid)), Sense::click_and_drag());
        p.rect_filled(fr, crate::theme::rr(2.0), if resp.hovered() || resp.dragged() { crate::theme::g(44) } else { FIELD() });
        let on = t.delay_ms.abs() > 1e-3;
        let txt = format!("{:.2} ms", t.delay_ms);
        p.text(fr.center(), Align2::CENTER_CENTER, txt, tiny(), if on { crate::theme::readable(ACCENT(), FIELD(), 3.0) } else { TEXT() });
        let step = if ui.input(|i| i.modifiers.shift) { 0.01 } else { 0.1 };
        let max = crate::engine::MAX_TRACK_DELAY_MS;
        let v = drag_or_reset(&resp, t.delay_ms, |v, d| v - d.y * step, -max..=max, 0.0).unwrap_or(t.delay_ms).clamp(-max, max);
        if (v - t.delay_ms).abs() > 1e-6 {
            if let Some(dst) = self.song.track_mut(tr) {
                dst.delay_ms = v;
            }
            self.changed();
        }
        self.hint(&resp, &format!("Track Delay: {:.2} ms", t.delay_ms), "Plays this track's sound later (or earlier, below zero - the other tracks then wait) to line up a sound that speaks late or early. Drag up or down (Shift for fine steps); double-click for none.");
    }

    /// Who is heard under the Set's solos (`Song::solo_heard`), worked out once per frame for
    /// all the strips.
    fn solo_heard(&self, ctx: &egui::Context) -> std::sync::Arc<(Vec<bool>, Vec<bool>)> {
        let id = Id::new("solo_heard_frame");
        let frame = ctx.cumulative_pass_nr();
        if let Some((f, h)) = ctx.data(|d| d.get_temp::<(u64, std::sync::Arc<(Vec<bool>, Vec<bool>)>)>(id))
            && f == frame {
                return h;
            }
        let h = std::sync::Arc::new(self.song.solo_heard());
        ctx.data_mut(|d| d.insert_temp(id, (frame, h.clone())));
        h
    }

    pub fn mixer_strip(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, tr: TrackRef, clip: Rect) {
        let n_ret = self.song.returns.len();
        let Some(t) = self.song.track(tr).cloned() else { return };
        // Track Delay (View > Mixer Controls): a field along the strip's bottom, like the
        // original's; the rest of the strip sits above it
        let r = if self.show_delay && t.kind != TrackKind::Master && r.height() > 120.0 {
            let dr = Rect::from_min_max(pos2(r.left(), r.bottom() - DELAY_H), r.max);
            self.track_delay_field(ui, p, dr, tr, &t, clip);
            Rect::from_min_max(r.min, pos2(r.right(), dr.top()))
        } else {
            r
        };
        let strip_bg = if self.sel.track() == tr { hilite() } else { WIN() };
        p.rect_filled(r, 0.0, strip_bg);
        p.line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, LINE()));
        let x0 = r.left();
        let top = r.top();
        let color = rgb(t.color);
        let mut changed = false;
        let mut nt = t.clone();
        let is_chan = t.kind == TrackKind::Midi || t.kind == TrackKind::Audio;
        // a MIDI track with no instrument makes no sound, so (like the original) it shows no
        // sends, volume or pan: only a dotted line where the meter would be
        let silent = t.kind == TrackKind::Midi && !t.devices.iter().any(|d| d.is_instrument());
        // ---- sends: a "Sends" label top right, knobs staggered in pairs like the original
        let pairs = n_ret.div_ceil(2).max(1);
        let sends_h = 66.0 + 44.0 * (pairs as f32 - 1.0);
        if is_chan && n_ret > 0 && !silent && self.show_sends {
            p.text(pos2(r.right() - 12.0, top + 10.0), Align2::RIGHT_CENTER, "Sends", small(), TEXT());
            for ri in 0..n_ret {
                // big knobs staggered in pairs, like the original: A up-left, B down-right
                let (pair, j) = (ri / 2, ri % 2);
                let c = pos2(x0 + 24.0 + j as f32 * 40.0, top + 22.0 + j as f32 * 18.0 + pair as f32 * 44.0);
                let kr = Rect::from_center_size(c, vec2(30.0, 30.0));
                let letter = crate::model::return_letter(ri);
                if kr.intersects(clip) {
                    let mut v = nt.sends.get(ri).copied().unwrap_or(0.0);
                    let resp = knob_at(ui, Id::new(("send", t.uid, ri)), &format!("Send {letter}: {}", t.name), kr.intersect(clip), &mut v, 0.0, MIX_ARC(), false);
                    self.map_spot(kr.intersect(clip), MapTarget::Send(t.uid, ri as u8));
                    if resp.hovered() || resp.dragged() {
                        focus_brackets(p, kr.expand(2.0));
                    }
                    if resp.changed() {
                        if let Some(sv) = nt.sends.get_mut(ri) {
                            *sv = v;
                        }
                        changed = true;
                    }
                    self.hint(&resp, &format!("Send {letter}: {}", fmt_db(soundcraft_dsp::gain_to_db(v))), &format!("How much of this track goes to return track {letter}. Drag up or down; double-click sets it back to off."));
                }
                p.text(pos2(c.x, c.y + 13.0), Align2::CENTER_CENTER, letter.to_string(), tiny(), DIM());
            }
        } else if t.kind == TrackKind::Master {
            p.text(pos2(r.right() - 12.0, top + 10.0), Align2::RIGHT_CENTER, "Sends", small(), TEXT());
            // one Pre/Post switch per return: where its sends are taken, before or after the
            // track faders (orange Post, teal Pre, like the original)
            for k in 0..n_ret {
                let br = Rect::from_min_size(pos2(r.right() - 44.0, top + 22.0 + k as f32 * 18.0), vec2(32.0, 14.0));
                if !br.intersects(clip) {
                    continue;
                }
                // a thin line leads from the left edge to each switch
                p.line_segment([pos2(x0 + 6.0, br.center().y), pos2(br.left() - 2.0, br.center().y)], Stroke::new(1.0, crate::theme::g(110)));
                let pre = self.song.returns.get(k).is_some_and(|rt| rt.send_pre);
                let send_name = format!("Send {} {}", (b'A' + (k % 26) as u8) as char, if pre { "Pre" } else { "Post" });
                let resp = crate::craftpress::press(ui, Id::new(("prepost", k)), br, &send_name, crate::craftpress::Kind::Button, None, false);
                let (bg, label) = if pre { (crate::theme::pre(), "Pre") } else { (MAIN_ORANGE(), "Post") };
                p.rect_filled(br, crate::theme::rr(3.0), if resp.hovered() { shade(bg, 1.1) } else { bg });
                p.text(br.center(), Align2::CENTER_CENTER, label, tiny(), crate::theme::btn_text(bg));
                if resp.clicked() {
                    if let Some(rt) = self.song.returns.get_mut(k) {
                        rt.send_pre = !rt.send_pre;
                    }
                    changed = true;
                }
                let letter = crate::model::return_letter(k);
                self.hint(&resp, &format!("Sends to {letter}: {}", if pre { "Pre" } else { "Post" }), "Where every track's send to this return is taken: Post is after the track's volume fader, Pre is before it (the fader then doesn't change what is sent). Click to switch.");
            }
        }
        let sends_h = if self.show_sends { sends_h } else { 6.0 };
        let ly = top + sends_h;
        p.line_segment([pos2(x0, ly), pos2(r.right(), ly)], Stroke::new(1.0, LINE()));
        if silent {
            // dark dots about 7 px wide, 10 px apart, down the whole section (measured)
            let x = x0 + 82.0;
            let mut yy = ly + 18.0;
            while yy < r.bottom() - 10.0 {
                p.circle_filled(pos2(x, yy), 3.6, crate::theme::g(24));
                yy += 10.0;
            }
            let by = ly + 89.0;
            self.strip_buttons(ui, p, r, tr, &t, &mut nt, &mut changed, by, clip, is_chan);
            p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 5.0), r.max), 0.0, color);
            if changed {
                if let Some(dst) = self.song.track_mut(tr) {
                    dst.mute = nt.mute;
                    dst.solo = nt.solo;
                    dst.arm = nt.arm;
                    // (its A and B buttons are drawn here too, and did nothing - #1281)
                    dst.xfade = nt.xfade;
                }
                self.changed();
            }
            return;
        }
        // ---- fader triangle + stereo meter in a narrow column, with a dB scale to its right
        let meter = if t.kind == TrackKind::Master { self.master_meter } else { self.meters.get(&t.uid).copied().unwrap_or([0.0; 2]) };
        let fx = (x0 + 44.0).min(r.right() - 26.0);
        let fr = Rect::from_min_max(pos2(fx, ly + 6.0), pos2(fx + 22.0, r.bottom() - 10.0));
        if fr.height() > 20.0 && fr.intersects(clip) {
            // (the meter shows the peak and, solid under it, the RMS level - as the original's)
            let rms = if t.kind == TrackKind::Master { None } else { self.meters_rms.get(&t.uid).copied() };
            let resp = crate::widgets::fader(ui, Id::new(("vol", t.uid)), &format!("Volume: {}", t.name), fr.intersect(clip), &mut nt.volume_db, meter, rms);
            self.map_spot(fr.intersect(clip), MapTarget::Volume(t.uid));
            if resp.changed() {
                changed = true;
            }
            self.hint(&resp, &format!("Track Volume: {} dB", fmt_db(nt.volume_db)), "Drag the triangle to set the level. The meter beside it shows the track's output: the dimmer bar its peak level (the loudest moments), the solid bar its RMS level (how loud it sounds on average). Double-click sets 0 dB.");
            if r.width() >= 80.0 {
                let tr_top = fr.top() + 4.0;
                let tr_bot = fr.bottom() - 4.0;
                for d in [0, 12, 24, 36, 48, 60] {
                    let yy = tr_bot - meter_t(-(d as f32)) * (tr_bot - tr_top);
                    p.line_segment([pos2(fr.right() + 1.0, yy), pos2(fr.right() + 4.0, yy)], Stroke::new(1.0, DIM()));
                    p.text(pos2(fr.right() + 6.0, yy), Align2::LEFT_CENTER, d.to_string(), tiny(), TEXT());
                }
            }
        }
        // peak hold tick beside the meter
        let mut hold_db = -70.0f32;
        if let Some((hold, _)) = self.peak_hold.get(&t.uid) {
            hold_db = soundcraft_dsp::gain_to_db(*hold);
            if hold_db > -70.0 {
                let tt = meter_t(hold_db).min(1.0);
                let tr_ = Rect::from_min_max(pos2(fr.left() + crate::widgets::METER_LEFT, fr.top() + 4.0), pos2(fr.right() - 2.0, fr.bottom() - 4.0));
                let yy = tr_.bottom() - tt * tr_.height();
                p.line_segment([pos2(tr_.left(), yy), pos2(tr_.right(), yy)], Stroke::new(1.5, if hold_db >= -0.01 { RED } else { Color32::WHITE }));
            }
        }
        // ---- left column: peak pill, volume field, pan knob, number / S / arm
        let pill = Rect::from_min_size(pos2(x0 + 3.0, ly + 6.0), vec2(40.0, 16.0));
        if pill.intersects(clip) {
            let resp = crate::craftpress::press_sense(ui, Id::new(("pkpill", t.uid)), pill.intersect(clip), &format!("Peak Level: {}", t.name), Sense::CLICK);
            p.rect_filled(pill, crate::theme::rr(6.5), crate::theme::g(36));
            p.rect_stroke(pill, crate::theme::rr(6.5), Stroke::new(1.0, crate::theme::g(110)), StrokeKind::Inside);
            let txt = if hold_db <= -69.9 { "-\u{221E}".to_string() } else { format!("{:.1}", hold_db) };
            p.text(pill.center(), Align2::CENTER_CENTER, txt, small(), if hold_db > -0.01 { RED } else { TEXT() });
            self.hint(&resp, "Peak Level", "The loudest moment of this track since playback started (red at 0 dB or more, which can distort). Click to clear it.");
            if resp.clicked() {
                self.peak_hold.remove(&t.uid);
            }
        }
        let vf = Rect::from_min_size(pos2(x0 + 3.0, ly + 25.0), vec2(40.0, 17.0));
        if vf.intersects(clip) {
            let resp = ui.interact(vf.intersect(clip), Id::new(("volfield", t.uid)), Sense::CLICK | Sense::DRAG);
            p.rect_filled(vf, crate::theme::rr(2.0), crate::theme::g(30));
            p.rect_stroke(vf, crate::theme::rr(2.0), Stroke::new(1.0, crate::theme::g(if resp.hovered() { 110 } else { 60 })), StrokeKind::Inside);
            let txt = if nt.volume_db <= -69.9 { "-\u{221E}".to_string() } else { format!("{:.1}", nt.volume_db) };
            p.text(vf.center(), Align2::CENTER_CENTER, txt, small(), TEXT());
            let fine = ui.input(|i| i.modifiers.shift);
            if let Some(x) = drag_or_reset(&resp, nt.volume_db, |v, d| v - d.y * if fine { 0.05 } else { 0.4 }, -70.0..=6.0, 0.0) {
                nt.volume_db = x;
                changed = true;
            }
            self.hint(&resp, "Track Volume", "The track's level in dB. Drag up or down (Shift for fine steps); double-click sets 0 dB. The triangle beside the meter does the same.");
        }
        let kr = Rect::from_center_size(pos2(x0 + 22.0, ly + 62.0), vec2(30.0, 30.0));
        if kr.intersects(clip) && nt.split_pan {
            // Split Stereo Pan: two small sliders, L and R, each placing its channel
            let pr = Rect::from_center_size(kr.center(), vec2(40.0, 32.0));
            for (k, lab) in [(0usize, "L"), (1, "R")] {
                let sr = Rect::from_min_size(pos2(pr.left(), pr.top() + k as f32 * 17.0), vec2(pr.width(), 14.0));
                let resp = ui.interact(sr.intersect(clip), Id::new(("splitpan", t.uid, k)), Sense::click_and_drag());
                p.rect_filled(sr, crate::theme::rr(1.0), FIELD());
                let v = if k == 0 { nt.pan_l } else { nt.pan_r };
                // the bar grows from the middle toward the side the channel is placed
                let mid = sr.center().x;
                let x = mid + v * (sr.width() * 0.5 - 1.0);
                p.rect_filled(Rect::from_min_max(pos2(mid.min(x), sr.top() + 1.0), pos2(mid.max(x), sr.bottom() - 1.0)), 0.0, MIX_ARC());
                p.line_segment([pos2(mid, sr.top()), pos2(mid, sr.bottom())], Stroke::new(1.0, crate::theme::g(90)));
                p.text(pos2(sr.left() + 3.0, sr.center().y), Align2::LEFT_CENTER, lab, tiny(), TEXT());
                let nv = drag_or_reset(&resp, v, |v, d| v + (d.x - d.y) / 60.0, -1.0..=1.0, if k == 0 { -1.0 } else { 1.0 }).unwrap_or(v);
                if (nv - v).abs() > 1e-6 {
                    if k == 0 {
                        nt.pan_l = nv;
                    } else {
                        nt.pan_r = nv;
                    }
                    changed = true;
                }
                resp.context_menu(|ui| {
                    if ui.button("Stereo Pan Mode").clicked() {
                        nt.split_pan = false;
                        changed = true;
                        ui.close();
                    }
                });
                self.hint(&resp, &format!("{} Channel Pan: {}", if k == 0 { "Left" } else { "Right" }, fmt_pan(nv)), "Split Stereo Pan Mode: where this channel of the track goes between the speakers. Drag sideways (or up and down); double-click puts it back to its own side. Right-click for Stereo Pan Mode.");
            }
        } else if kr.intersects(clip) {
            let mut v = (nt.pan + 1.0) * 0.5;
            let resp = knob_at(ui, Id::new(("pan", t.uid)), &format!("Track Pan: {}", t.name), kr.intersect(clip), &mut v, 0.5, MIX_ARC(), true);
            self.map_spot(kr.intersect(clip), MapTarget::Pan(t.uid));
            // a small triangle over the knob marks the centre, like the original
            let tc = pos2(kr.center().x, kr.top() - 2.0);
            let tresp = crate::craftpress::press_sense(ui, Id::new(("pancentre", t.uid)), Rect::from_center_size(tc, vec2(10.0, 7.0)).intersect(clip), &format!("Pan Centre: {}", t.name), Sense::CLICK);
            p.add(egui::Shape::convex_polygon(vec![pos2(tc.x - 4.0, tc.y - 3.0), pos2(tc.x + 4.0, tc.y - 3.0), pos2(tc.x, tc.y + 2.0)], if nt.pan == 0.0 { crate::theme::g(20) } else { MIX_ARC() }, Stroke::NONE));
            if tresp.clicked() && nt.pan != 0.0 {
                nt.pan = 0.0;
                changed = true;
            }
            self.hint(&tresp, "Pan Centre", "Click to put the track back in the middle of the stereo field.");
            if resp.hovered() || resp.dragged() {
                focus_brackets(p, kr.expand(2.0));
            }
            if resp.changed() {
                nt.pan = (v * 2.0 - 1.0).clamp(-1.0, 1.0);
                if nt.pan.abs() < 0.02 {
                    nt.pan = 0.0;
                }
                changed = true;
            }
            resp.context_menu(|ui| {
                if ui.button("Split Stereo Pan Mode").clicked() {
                    nt.split_pan = true;
                    changed = true;
                    ui.close();
                }
            });
            self.hint(&resp, &format!("Track Pan: {}", fmt_pan(nt.pan)), "Where the track sits between the left and right speakers. Drag up or down; double-click (or the small triangle above) centres it. Right-click for Split Stereo Pan Mode (each channel placed on its own).");
        }
        let by = ly + 89.0;
        self.strip_buttons(ui, p, r, tr, &t, &mut nt, &mut changed, by, clip, is_chan);
        // the track's colour strip along the very bottom, like the original
        p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 5.0), r.max), 0.0, if t.kind == TrackKind::Master { MAIN_ORANGE() } else { color });
        if changed {
            if let Some(dst) = self.song.track_mut(tr) {
                dst.volume_db = nt.volume_db;
                dst.pan = nt.pan;
                dst.split_pan = nt.split_pan;
                dst.pan_l = nt.pan_l;
                dst.pan_r = nt.pan_r;
                dst.mute = nt.mute;
                dst.solo = nt.solo;
                dst.arm = nt.arm;
                dst.sends = nt.sends;
                dst.xfade = nt.xfade;
            }
            self.write_rides(&[(t.uid, t.volume_db, t.pan)]);
            self.changed();
        }
    }
}


impl App {
    /// The tracks track `tr`'s menu works on: every picked one when it is among them, else it
    /// alone (none for a return or Main).
    pub(crate) fn menu_tracks(&self, tr: TrackRef) -> Vec<usize> {
        let TrackRef::Track(ti) = tr else { return Vec::new() };
        let picked = self.selected_tracks();
        if picked.contains(&ti) { picked } else { vec![ti] }
    }

    /// A track header's right-click menu, as the original lays it out for each kind of track:
    /// audio and MIDI tracks (edit, rename, freeze, insert, select, colours, assign, save as
    /// default), return tracks (edit, rename, insert, colours) and the Main track (insert,
    /// colours). `arrangement` adds the arrangement-only take lane and automation entries.
    pub fn track_menu(&mut self, ui: &mut egui::Ui, tr: TrackRef, arrangement: bool) {
        use crate::menus::ctx_item as item;
        let Some(t) = self.song.track(tr).cloned() else { return };
        let chan = matches!(tr, TrackRef::Track(_));
        let main = t.kind == TrackKind::Master;
        if !main {
            // (structural changes wait until the views are drawn: `after_frame`)
            // (every picked track when this one is among them, as their keys do: only the one
            // under the pointer was taken, though all stayed lit - #1164)
            let picks = self.menu_tracks(tr);
            if item(ui, "Cut", &crate::commands::keys("edit.cut"), chan) {
                let picks = picks.clone();
                self.after_frame(move |a| a.copy_tracks(&picks, true));
            }
            if item(ui, "Copy", &crate::commands::keys("edit.copy"), chan) {
                self.copy_tracks(&picks, false);
            }
            if item(ui, "Duplicate", &crate::commands::keys("edit.duplicate"), true) {
                let picks = picks.clone();
                self.after_frame(move |a| match tr {
                    TrackRef::Track(_) => a.duplicate_tracks(&picks),
                    TrackRef::Return(i) => a.duplicate_return(i),
                    TrackRef::Master => {}
                });
            }
            if item(ui, "Delete", "Del", true) {
                self.after_frame(move |a| match tr {
                    TrackRef::Track(_) => a.delete_tracks(&picks),
                    _ => a.delete_track(tr),
                });
            }
            ui.separator();
            if item(ui, "Rename", &crate::commands::keys("edit.rename"), true) {
                self.renaming = Some((Rename::Track(tr), t.name.clone()));
            }
        }
        if item(ui, "Edit Info Text", "", true) {
            self.renaming = Some((Rename::TrackInfo(tr), t.info.clone()));
        }
        ui.separator();
        if let TrackRef::Track(ti) = tr {
            let frozen = t.frozen.is_some();
            // the arrangement and the session clips are both rendered; a group has none of its own
            let has_clips = !t.is_group && t.has_clips();
            if frozen {
                if item(ui, "Unfreeze Track", &crate::commands::keys("edit.freeze_track"), true) {
                    self.unfreeze_track(ti);
                }
                if item(ui, "Flatten", "", true) {
                    self.flatten_track(ti);
                }
            } else if item(ui, "Freeze Track", &crate::commands::keys("edit.freeze_track"), has_clips) {
                self.freeze_track(ti, true);
            }
            if item(ui, "Bounce Track in Place", "", has_clips && !frozen) {
                self.freeze_track(ti, false);
            }
            // Track Tuning: this track's instruments in a tuning of their own
            if !t.is_group {
                ui.menu_button("Track Tuning", |ui| {
                    let own = !t.tuning.is_empty() || !t.tuning_scale.is_empty();
                    if crate::menus::ctx_check(ui, !own, "The Set's Tuning", "") {
                        let tk = &mut self.song.tracks[ti];
                        tk.tuning.clear();
                        tk.tuning_scale.clear();
                        self.status = format!("{} plays in the Set's tuning", t.name);
                        self.changed();
                    }
                    ui.separator();
                    for (name, _) in crate::model::TUNINGS {
                        if crate::menus::ctx_check(ui, t.tuning_scale.is_empty() && t.tuning == *name, name, "") {
                            let tk = &mut self.song.tracks[ti];
                            tk.tuning = name.to_string();
                            tk.tuning_scale.clear();
                            self.status = format!("{} plays in {name}, from the Set's key", t.name);
                            self.changed();
                        }
                    }
                    ui.separator();
                    let scala = if t.tuning_scale.is_empty() { "Load Scala File...".to_string() } else { format!("Load Scala File... (now {})", t.tuning) };
                    if item(ui, &scala, "", true) {
                        // (the tuning goes to this track when the file is chosen, found again by its id)
                        let (uid, track_name) = (t.uid, t.name.clone());
                        let dialog = craft_dialogs::FileDialog::open().filter("Scala tuning", &["scl", "ascl"]);
                        self.ask_file(dialog, move |app, _, p| match crate::library::load_scala_scale(&p) {
                            Ok((_, scale)) => {
                                let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                                if let Some(tk) = app.song.tracks.iter_mut().find(|tk| tk.uid == uid) {
                                    tk.tuning = name.clone();
                                    tk.tuning_scale = scale;
                                    app.status = format!("{track_name} plays in {name}, one step per key from the Set's key");
                                    app.changed();
                                }
                            }
                            Err(e) => app.notify(&e),
                        });
                    }
                });
            }
            ui.separator();
        }
        self.insert_track_items(ui);
        if let (true, TrackRef::Track(ti)) = (chan, tr) {
            // several picked tracks (Ctrl/Shift on the name plates) go into one group together
            let many = self.menu_tracks(tr).len() > 1;
            if item(ui, "Group Tracks", &crate::commands::keys("edit.group"), true) {
                self.after_frame(move |a| {
                    if !many {
                        a.sel.set_track(tr);
                        a.sel_more.clear();
                    }
                    a.group_selected_track();
                });
            }
            if t.is_group && item(ui, "Ungroup Tracks", &crate::commands::keys("edit.ungroup"), true) {
                self.after_frame(move |a| a.ungroup(ti));
            }
            // put the track into an existing group (not itself or one inside it), or take it
            // out of the one it is in (a level up)
            let inside: Vec<u64> = if t.is_group { self.song.descendants(t.uid).into_iter().map(|d| self.song.tracks[d].uid).collect() } else { Vec::new() };
            let groups: Vec<(u64, String)> = self
                .song
                .tracks
                .iter()
                .filter(|o| o.is_group && o.uid != t.uid && !inside.contains(&o.uid) && t.group != Some(o.uid))
                .map(|o| (o.uid, o.name.clone()))
                .collect();
            if !many {
                for (gid, gname) in groups {
                    if item(ui, &format!("Move into {gname}"), "", true) {
                        self.after_frame(move |a| a.set_track_group(ti, Some(gid)));
                    }
                }
                if let Some(g) = t.group {
                    let up = self.song.tracks.iter().find(|o| o.uid == g).and_then(|o| o.group);
                    if item(ui, "Take out of Group", "", true) {
                        self.after_frame(move |a| a.set_track_group(ti, up));
                    }
                }
            }
        }
        ui.separator();
        // selects the time the track's arrangement clips cover (or, in the Session View, its
        // first clip)
        let span = t.arrangement.iter().fold(None, |acc: Option<(f64, f64)>, a| {
            let (s, e) = (a.start, a.start + a.len);
            Some(acc.map_or((s, e), |(x, y)| (x.min(s), y.max(e))))
        });
        let first_slot = t.slots.iter().position(Option::is_some);
        let can_select = chan && if arrangement { span.is_some() } else { first_slot.is_some() || span.is_some() };
        if item(ui, "Select Track Content", "", can_select)
            && let TrackRef::Track(i) = tr {
                if arrangement || first_slot.is_none() {
                    if let Some((a, b)) = span {
                        self.arr_sel = Some((a, b, i, i));
                        self.move_insert_marker(a);
                    }
                } else if let Some(s) = first_slot {
                    self.sel.set_clip(Some(ClipSel::Slot(i, s)));
                    self.sel.set_track(tr);
                }
            }
        if arrangement {
            ui.separator();
            let is_track = matches!(tr, TrackRef::Track(_)) && !t.is_group;
            if item(ui, "Insert Take Lane", &crate::commands::keys("create.take_lane"), is_track) {
                self.sel.set_track(tr);
                self.insert_take_lane();
            }
            if is_track && crate::menus::ctx_check(ui, t.show_takes, "Show Take Lanes", &crate::commands::keys("view.take_lanes")) {
                self.sel.set_track(tr);
                self.toggle_take_lanes();
            }
            ui.separator();
            let auto_on = self.auto_show.contains(&t.uid);
            if item(ui, if auto_on { "Hide Automation Lane" } else { "Show Automation Lane" }, "", true) {
                if auto_on {
                    self.auto_show.remove(&t.uid);
                } else {
                    let dflt = self.auto_default_target(tr);
                    self.auto_show.insert(t.uid);
                    self.auto_sel.entry(t.uid).or_insert(dflt);
                }
            }
        }
        ui.separator();
        if let Some(c) = color_grid(ui, t.color) {
            if let Some(tt) = self.song.track_mut(tr) {
                tt.color = c;
            }
            self.changed();
        }
        if chan {
            ui.separator();
            if item(ui, "Assign Track Color to Clips", "", true) {
                if let Some(tt) = self.song.track_mut(tr) {
                    let c = tt.color;
                    for s in tt.slots.iter_mut().flatten() {
                        s.color = c;
                    }
                    for a in &mut tt.arrangement {
                        a.clip.color = c;
                    }
                }
                self.changed();
            }
            ui.separator();
            let label = if t.frozen.as_deref().unwrap_or(&t).kind == TrackKind::Midi { "Save as Default MIDI Track" } else { "Save as Default Audio Track" };
            if item(ui, label, "", true) {
                self.save_default_track(&t);
            }
        }
    }

    /// A copy of return track `i` (with its devices), added after the last return; every track
    /// gets a send to it at the same level as to the original.
    pub fn duplicate_return(&mut self, i: usize) {
        let Some(mut t) = self.song.returns.get(i).cloned() else { return };
        self.own_track(&mut t);
        t.name = format!("{} Copy", t.name);
        self.song.returns.push(t);
        let n = self.song.returns.len();
        for tt in &mut self.song.tracks {
            let v = tt.sends.get(i).copied().unwrap_or(0.0);
            tt.sends.resize(n, 0.0);
            tt.sends[n - 1] = v;
        }
        // the returns feed it as they feed the original: a return sends only to those after it,
        // so the ones before the original send the copy (last of all) what they send the
        // original, and those after it - whose sends to the original aren't heard - nothing; the
        // original doesn't feed its copy (the copy had no sends from returns at all - #787)
        for (r, rt) in self.song.returns.iter_mut().enumerate().take(n - 1) {
            let v = if r < i { rt.sends.get(i).copied().unwrap_or(0.0) } else { 0.0 };
            rt.sends.resize(n, 0.0);
            rt.sends[n - 1] = v;
        }
        self.song.fix();
        self.sel.set_track(TrackRef::Return(n - 1));
        self.changed();
    }

    /// Remembers this track's devices, colour and mixer settings as the starting point for new
    /// tracks of its kind (Insert Audio / MIDI Track use it).
    pub fn save_default_track(&mut self, t: &Track) {
        let mut d = default_track_of(t);
        self.take_patches(d.devices.iter_mut());
        match serde_json::to_string(&d) {
            Ok(js) => {
                if d.kind == TrackKind::Midi {
                    self.prefs.default_midi_track = Some(js);
                } else {
                    self.prefs.default_audio_track = Some(js);
                }
                self.prefs.save();
                self.notify(&format!("New {} tracks now start like this one", if d.kind == TrackKind::Midi { "MIDI" } else { "audio" }));
            }
            Err(e) => self.notify(&format!("Couldn't save the default track: {e}")),
        }
    }
}

// ------------------------------------------------------------------ In/Out section

#[allow(non_snake_case)]
fn IO_LABEL() -> Color32 {
    crate::theme::g(200)
}
#[allow(non_snake_case)]
fn IO_FIELD() -> Color32 {
    crate::theme::g(30)
}

fn io_chooser(p: &egui::Painter, r: Rect, text: &str, dim: bool) {
    p.rect_filled(r, crate::theme::rr(2.0), IO_FIELD());
    p.rect_stroke(r, crate::theme::rr(2.0), Stroke::new(1.0, crate::theme::g(58)), StrokeKind::Inside);
    let col = if dim { crate::theme::g(100) } else { IO_LABEL() };
    p.with_clip_rect(r).text(pos2(r.left() + 3.0, r.center().y), Align2::LEFT_CENTER, text, egui::FontId::proportional(12.0), col);
    let c = pos2(r.right() - 7.0, r.center().y);
    crate::widgets::chevron(p, c, col, 1.4);
}

impl App {
    /// The In/Out section: where a track's input comes from, how it's monitored, where it goes.
    pub fn io_section(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, tr: TrackRef, clip: Rect) {
        let Some(t) = self.song.track(tr).cloned() else { return };
        if self.sel.track() == tr && t.kind != TrackKind::Master {
            p.rect_filled(r, 0.0, hilite());
        }
        let x0 = r.left() + 5.0;
        let w = r.width() - 12.0;
        let f = egui::FontId::proportional(12.0);
        let row = |dy: f32| Rect::from_min_size(pos2(x0, r.top() + dy), vec2(w, 16.0));
        let pc = p.with_clip_rect(clip);
        match t.kind {
            // a group track has no input of its own (it hears its tracks): only where it goes
            TrackKind::Audio if t.is_group => {
                pc.text(pos2(x0, r.top() + 98.0), Align2::LEFT_CENTER, "Audio To", f, IO_LABEL());
                let me = if let TrackRef::Track(i) = tr { i } else { usize::MAX };
                let mut outs: Vec<String> = ["Ext. Out", "Configure...", "-", "Main", "-"].map(String::from).to_vec();
                for (i, o) in self.song.tracks.iter().enumerate() {
                    if i != me && o.kind == TrackKind::Audio && !o.is_group {
                        outs.push(crate::model::track_tag(i, o));
                    }
                }
                outs.push("Sends Only".into());
                let inside = t.group.is_some();
                let cur = if inside { "Group".to_string() } else if t.output.is_empty() { "Main".to_string() } else { t.output.clone() };
                if let Some(v) = self.io_drop(ui, &pc, row(106.0), clip, ("io_out", t.uid), &cur, &outs, inside) {
                    if let Some(tt) = self.song.track_mut(tr) {
                        tt.output = if v == "Main" { String::new() } else { v };
                    }
                    self.changed();
                }
                self.out_channel_drop(ui, &pc, row(126.0), clip, tr, "io_outch");
            }
            TrackKind::Midi | TrackKind::Audio => {
                let midi = t.kind == TrackKind::Midi;
                let has_inst = t.devices.iter().any(|d| d.is_instrument());
                // other tracks by "number-name", like the original's lists
                pc.text(pos2(x0, r.top() + 8.0), Align2::LEFT_CENTER, if midi { "MIDI From" } else { "Audio From" }, f.clone(), IO_LABEL());
                let fr = row(16.0);
                // (the same lists as the Arrangement's I/O section: `io_lists`)
                let (items, cur_in, outs, cur_out, to_group) = self.io_lists(tr);
                if let Some(v) = self.io_drop(ui, &pc, fr, clip, ("io_in", t.uid), &cur_in, &items, false) {
                    if let Some(tt) = self.song.track_mut(tr) {
                        tt.input = if v == "All Ins" || v == "Ext. In" { String::new() } else { v };
                    }
                    self.changed();
                }
                let r2 = Rect::from_min_max(pos2(fr.left() + if midi { 10.0 } else { 0.0 }, fr.bottom() + 4.0), pos2(fr.right(), fr.bottom() + 20.0));
                if midi {
                    let mut ch: Vec<String> = vec!["All Channels".into()];
                    ch.extend((1..=16).map(|k| format!("Ch. {k}")));
                    let cur = if t.in_ch == 0 { "All Channels".to_string() } else { format!("Ch. {}", t.in_ch) };
                    if let Some(v) = self.io_drop(ui, &pc, r2, clip, ("io_ch", t.uid), &cur, &ch, false) {
                        if let Some(tt) = self.song.track_mut(tr) {
                            tt.in_ch = v.strip_prefix("Ch. ").and_then(|n| n.parse().ok()).unwrap_or(0);
                        }
                        self.changed();
                    }
                } else {
                    // the sound card input: channels 1 and 2 as a pair, or one alone
                    let chs: Vec<String> = ["1/2", "1", "2"].map(String::from).to_vec();
                    let cur = chs.get(t.in_ch.min(2) as usize).cloned().unwrap_or_else(|| "1/2".into());
                    let ext = crate::engine::ext_input(&t);
                    if let Some(v) = self.io_drop(ui, &pc, r2, clip, ("io_ch", t.uid), &cur, &chs, !ext) {
                        if let Some(tt) = self.song.track_mut(tr) {
                            tt.in_ch = chs.iter().position(|c| *c == v).unwrap_or(0) as u8;
                        }
                        self.changed();
                    }
                }
                pc.text(pos2(x0, r2.bottom() + 9.0), Align2::LEFT_CENTER, "Monitor", f.clone(), IO_LABEL());
                let my = r2.bottom() + 18.0;
                let labels = [("In", 0u8, 17.0), ("Auto", 1, 31.0), ("Off", 2, 22.0)];
                let mut bx = x0;
                for (lab, code, bw) in labels {
                    let br = Rect::from_min_size(pos2(bx, my), vec2(bw, 15.0));
                    let on = t.monitor == code;
                    let resp = crate::craftpress::press(ui, Id::new(("mon", t.uid, code)), br.intersect(clip), &format!("Monitor {lab}: {}", t.name), crate::craftpress::Kind::Button, Some(on), false);
                    let fill = if on { ACCENT() } else { IO_FIELD() };
                    pc.rect_filled(br, crate::theme::rr(1.0), fill);
                    pc.text(br.center(), Align2::CENTER_CENTER, lab, f.clone(), if on { crate::theme::btn_text(ACCENT()) } else { IO_LABEL() });
                    if resp.clicked() {
                        if let Some(tt) = self.song.track_mut(tr) {
                            tt.monitor = code;
                        }
                        self.changed();
                    }
                    self.hint(&resp, "Monitor", "In: always hear the keyboard on this track. Auto: hear it when the track is armed (or selected). Off: never.");
                    bx += bw + 1.0;
                }
                // a MIDI track without an instrument sends MIDI; with one it sends audio
                let midi_out = midi && !has_inst;
                pc.text(pos2(x0, my + 24.0), Align2::LEFT_CENTER, if midi_out { "MIDI To" } else { "Audio To" }, f, IO_LABEL());
                // (a sounding track inside a group goes to the group, shown as "Group", fixed)
                if let Some(v) = self.io_drop(ui, &pc, row(my + 32.0 - r.top()), clip, ("io_out", t.uid), &cur_out, &outs, to_group) {
                    if let Some(tt) = self.song.track_mut(tr) {
                        tt.output = if v == "Main" || v == "No Output" { String::new() } else { v };
                    }
                    self.changed();
                }
                // the output's channel: a MIDI port's channel, Ext. Out's pair, Track In
                self.out_channel_drop(ui, &pc, row(my + 52.0 - r.top()), clip, tr, "io_outch");
            }
            TrackKind::Return => {
                pc.text(pos2(x0, r.top() + 98.0), Align2::LEFT_CENTER, "Audio To", f, IO_LABEL());
                let outs: Vec<String> = ["Ext. Out", "Configure...", "-", "Main", "-", "Sends Only"].map(String::from).to_vec();
                let cur = if t.output.is_empty() { "Main".to_string() } else { t.output.clone() };
                if let Some(v) = self.io_drop(ui, &pc, row(106.0), clip, ("io_out", t.uid), &cur, &outs, false) {
                    if let Some(tt) = self.song.track_mut(tr) {
                        tt.output = if v == "Main" { String::new() } else { v };
                    }
                    self.changed();
                }
                self.out_channel_drop(ui, &pc, row(126.0), clip, tr, "io_outch");
            }
            TrackKind::Master => {
                // the sound card's output pairs: the cue (previews, click, cued tracks) can
                // have a pair of its own, for headphones
                let pairs = (self.engine.channels / 2).max(1);
                let pair_name = |k: usize| format!("{}/{}", k * 2 + 1, k * 2 + 2);
                let mut outs: Vec<String> = (0..pairs).map(pair_name).collect();
                outs.extend(["-", "Configure..."].map(String::from));
                let cue_now = pair_name(self.song.cue_out as usize);
                // Main can also be 5.1: six speakers (channels 1-6), placed by Surround Panners
                let main_now = if self.song.surround { crate::model::SURROUND_OUT.to_string() } else { pair_name(self.song.main_out as usize) };
                let mut main_outs = outs.clone();
                main_outs.insert(pairs, crate::model::SURROUND_OUT.to_string());
                let pick = |v: &str| (0..pairs).find(|k| pair_name(*k) == v).map(|k| k as u8);
                pc.text(pos2(x0, r.top() + 80.0), Align2::LEFT_CENTER, "Cue Out", f.clone(), IO_LABEL());
                if let Some(k) = self.io_drop(ui, &pc, row(88.0), clip, ("io_cue", 0), &cue_now, &outs, false).as_deref().and_then(pick) {
                    self.song.cue_out = k;
                    self.changed();
                }
                pc.text(pos2(x0, r.top() + 116.0), Align2::LEFT_CENTER, "Main Out", f, IO_LABEL());
                match self.io_drop(ui, &pc, row(124.0), clip, ("io_mainout", 0), &main_now, &main_outs, false) {
                    Some(v) if v == crate::model::SURROUND_OUT => {
                        self.song.surround = true;
                        self.song.main_out = 0;
                        self.changed();
                    }
                    Some(v) => {
                        if let Some(k) = pick(&v) {
                            self.song.main_out = k;
                            self.song.surround = false;
                            self.changed();
                        }
                    }
                    None => {}
                }
            }
        }
    }

    /// A track's In/Out choices, as the mixer's In/Out section lists them: (input list, current
    /// input, output list, current output, output fixed because it goes to its group).
    pub(crate) fn io_lists(&self, tr: TrackRef) -> (Vec<String>, String, Vec<String>, String, bool) {
        let Some(t) = self.song.track(tr) else { return Default::default() };
        let me = if let TrackRef::Track(i) = tr { i } else { usize::MAX };
        let tag = crate::model::track_tag;
        let midi = t.kind == TrackKind::Midi;
        let has_inst = t.devices.iter().any(|d| d.is_instrument());
        let mut ins: Vec<String> = vec![];
        if midi {
            ins.extend(["All Ins", "Computer Keyboard", "Configure...", "-"].map(String::from));
            for (i, o) in self.song.tracks.iter().enumerate() {
                if i != me && o.kind == TrackKind::Midi && o.devices.iter().any(|d| d.is_instrument()) {
                    ins.push(tag(i, o));
                }
            }
            ins.extend(["-", "No Input"].map(String::from));
        } else {
            ins.extend(["Ext. In", "Configure...", "-", "Resampling", "-"].map(String::from));
            for (i, o) in self.song.tracks.iter().enumerate() {
                if i != me && (o.kind == TrackKind::Audio || o.devices.iter().any(|d| d.is_instrument())) {
                    ins.push(tag(i, o));
                }
            }
            for (k, o) in self.song.returns.iter().enumerate() {
                ins.push(format!("{}-{}", crate::model::return_letter(k), o.name.split_once(' ').map(|(_, rest)| rest).unwrap_or(&o.name)));
            }
            ins.extend(["Main", "-", "No Input"].map(String::from));
        }
        let cur_in = if t.input.is_empty() { (if midi { "All Ins" } else { "Ext. In" }).to_string() } else { t.input.clone() };
        let midi_out = midi && !has_inst;
        let mut outs: Vec<String> = vec![];
        if midi_out {
            outs.extend(self.midi_out_ports.iter().cloned());
            outs.extend(["Configure...", "-"].map(String::from));
            for (i, o) in self.song.tracks.iter().enumerate() {
                if i != me && o.kind == TrackKind::Midi && o.devices.iter().any(|d| d.is_instrument()) {
                    outs.push(tag(i, o));
                }
            }
            outs.extend(["-", "No Output"].map(String::from));
        } else {
            outs.extend(["Ext. Out", "Configure...", "-", "Main", "-"].map(String::from));
            for (i, o) in self.song.tracks.iter().enumerate() {
                if i != me && o.kind == TrackKind::Audio && !o.is_group {
                    outs.push(tag(i, o));
                }
            }
            outs.push("Sends Only".into());
        }
        let to_group = t.group.is_some() && !midi_out;
        let cur_out = if to_group {
            "Group".to_string()
        } else if t.output.is_empty() {
            (if midi_out { "No Output" } else { "Main" }).to_string()
        } else {
            t.output.clone()
        };
        (ins, cur_in, outs, cur_out, to_group)
    }

    /// One In/Out chooser: the field, and on click its list ("-" draws a separator). The
    /// current choice is lit like the original's; "Configure..." opens the audio settings.
    /// Returns the picked entry.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn io_drop(&mut self, ui: &mut egui::Ui, pc: &egui::Painter, r: Rect, clip: Rect, id: (&str, u64), current: &str, items: &[String], dim: bool) -> Option<String> {
        io_chooser(pc, r, current, dim);
        if !r.intersects(clip) {
            return None;
        }
        // (what it shows, then what it is and whose: "All Ins" was each track's - #1907)
        let whose = self.song.all_tracks().find(|t| t.uid == id.1).map_or_else(String::new, |t| format!(": {}", t.name));
        let says = format!("{current} ({}{whose})", io_hint(id.0).0);
        let resp = crate::craftpress::press_sense(ui, Id::new(id), r.intersect(clip), &says, Sense::CLICK);
        if resp.hovered() {
            pc.rect_stroke(r, crate::theme::rr(1.0), Stroke::new(1.0, crate::theme::g(110)), StrokeKind::Inside);
        }
        let (title, text) = io_hint(id.0);
        self.hint(&resp, title, text);
        let mut picked = None;
        // (nothing to choose - an output to Main has no channel: the field says so on hover)
        if items.is_empty() {
            return None;
        }
        egui::Popup::menu(&resp).style(crate::menus::themed_popup).show(|ui| {
            ui.set_min_width(r.width().max(110.0));
            for it in items {
                if it == "-" {
                    ui.separator();
                    continue;
                }
                if ui.selectable_label(it == current, it).clicked() {
                    if it == "Configure..." {
                        self.show_prefs = true;
                    } else {
                        picked = Some(it.clone());
                    }
                    ui.close();
                }
            }
        });
        picked
    }

    /// The Output Channel chooser's entries, its current one and whether it is greyed: an
    /// external MIDI port's channels, Ext. Out's output pairs, Track In for another track or the
    /// group, and nothing for Main, Sends Only or No Output.
    pub(crate) fn out_channels(&self, tr: TrackRef) -> (Vec<String>, String, bool) {
        let Some(t) = self.song.track(tr) else { return (vec![], String::new(), true) };
        let midi_out = t.kind == TrackKind::Midi && !t.devices.iter().any(|d| d.is_instrument());
        if midi_out && self.midi_out_ports.contains(&t.output) {
            return ((1..=16).map(|c| format!("Ch. {c}")).collect(), format!("Ch. {}", t.out_ch.min(15) + 1), false);
        }
        if !midi_out && t.output == crate::engine::EXT_OUT {
            let pairs = (self.engine.channels / 2).clamp(1, crate::engine::EXT_CH / 2);
            let items: Vec<String> = (0..pairs).map(|k| format!("{}/{}", k * 2 + 1, k * 2 + 2)).collect();
            let cur = items.get(t.out_ch as usize).cloned().unwrap_or_else(|| items[0].clone());
            return (items, cur, false);
        }
        let to_group = !midi_out && t.group.is_some() && t.kind != TrackKind::Return;
        let to_track = !t.output.is_empty() && !matches!(t.output.as_str(), "Sends Only" | "No Output" | "Main");
        if to_group || to_track {
            return (vec!["Track In".into()], "Track In".into(), false);
        }
        (vec![], String::new(), true)
    }

    /// The Output Channel chooser of track `tr` in `r` (id `kind`), and what is picked in it.
    pub(crate) fn out_channel_drop(&mut self, ui: &mut egui::Ui, pc: &egui::Painter, r: Rect, clip: Rect, tr: TrackRef, kind: &str) {
        let Some(uid) = self.song.track(tr).map(|t| t.uid) else { return };
        let (items, cur, dim) = self.out_channels(tr);
        // (nothing to choose - Main, No Output, Sends Only: no box at all; an empty grey box read
        // as drawn wrong)
        if items.is_empty() {
            return;
        }
        if let Some(v) = self.io_drop(ui, pc, r, clip, (kind, uid), &cur, &items, dim)
            && let Some(tt) = self.song.track_mut(tr)
            && set_out_channel(tt, &v)
        {
            self.changed();
        }
    }
}

/// The Output Channel picked: a MIDI channel ("Ch. 3") or an output pair ("3/4"), into
/// `Track::out_ch`. False when there is nothing to keep (Track In).
pub(crate) fn set_out_channel(t: &mut Track, v: &str) -> bool {
    if let Some(c) = v.strip_prefix("Ch. ").and_then(|c| c.parse::<u8>().ok()) {
        t.out_ch = c.saturating_sub(1).min(15);
        return true;
    }
    if let Some(a) = v.split_once('/').and_then(|(a, _)| a.parse::<u8>().ok()) {
        t.out_ch = (a.saturating_sub(1) / 2).min(crate::engine::EXT_CH as u8 / 2 - 1);
        return true;
    }
    false
}

/// What each In/Out chooser is, for the hover text and Info View.
pub(crate) fn io_hint(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "io_in" | "arr_in" => ("Input Type", "Where this track's sound or notes come from: the sound card's inputs (Ext. In), MIDI ports or the computer keyboard (All Ins), or another track. The Input Channel chooser below picks the channel of it."),
        "io_ch" | "arr_inch" => ("Input Channel", "Which channel of the input chosen above this track listens to: a MIDI channel (or all of them), the sound card's input pair, or one input alone. What it offers follows the Input Type above it."),
        "io_out" | "arr_out" => ("Output Type", "Where this track's sound or notes go: Main, another track, a group, the sound card's outputs (Ext. Out), or for a MIDI track without an instrument a MIDI port or another track's instrument. Sends Only reaches the returns but not Main. The Output Channel chooser below picks the channel of it."),
        "io_outch" | "arr_outch" => ("Output Channel", "Which channel of the output chosen above this track uses: the MIDI channel a MIDI port gets, the sound card output pair for Ext. Out, or Track In when it goes to another track or its group. Main has no channel to choose: its outputs are set on the Main track. What it offers follows the Output Type above it."),
        "io_mainout" | "arr_mainout" => ("Main Output", "The sound card outputs the Main track plays out of: a stereo pair, or 5.1 for six speakers placed by Surround Panners. Configure... opens the audio settings."),
        "io_cue" => ("Cue Output", "The sound card outputs the cue plays out of - previews, the click and cued tracks - so headphones can hear them on a pair of their own."),
        _ => ("Routing", "Click to choose where this track's sound or notes come from or go. Configure... opens the audio settings."),
    }
}

impl App {
    /// The number (track activator), Solo and Arm buttons of a mixer strip.
    #[allow(clippy::too_many_arguments)]
    fn strip_buttons(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, tr: TrackRef, t: &Track, nt: &mut Track, changed: &mut bool, by: f32, clip: Rect, is_chan: bool) {
        let x0 = r.left();
        if t.kind != TrackKind::Master {
            let num = crate::model::track_number(tr);
            // sizes measured from the original at 100%: a 28 px square number, 28 x 16 buttons
            let ar = Rect::from_min_size(pos2(x0 + 14.0, by - 8.0), vec2(28.0, 27.0));
            if ar.intersects(clip) {
                // lit orange when on; switched off it turns grey with a light outline; while
                // another track is soloed (and this one isn't) it dims, as in the original
                let resp = crate::craftpress::press_sense(ui, Id::new(("act", t.uid)), ar, &format!("Track Activator: {}", t.name), Sense::CLICK);
                if matches!(tr, TrackRef::Track(_)) {
                    self.map_spot(ar.intersect(clip), MapTarget::Activator(t.uid));
                }
                // (as the engine hears it: a soloed track's groups and the tracks in a soloed
                // group play, so they don't dim; a soloed return dims the tracks - #756, #757)
                let implied_mute = match tr {
                    TrackRef::Track(i) => !self.solo_heard(ui.ctx()).0.get(i).copied().unwrap_or(true),
                    TrackRef::Return(i) => !self.solo_heard(ui.ctx()).1.get(i).copied().unwrap_or(true),
                    TrackRef::Master => false,
                };
                let (bg, fg, outline) = if nt.mute {
                    (crate::theme::g(46), crate::theme::g(200), true)
                } else if implied_mute {
                    (crate::theme::g(112), crate::theme::g(40), false)
                } else {
                    (ACCENT(), crate::theme::btn_text(ACCENT()), false)
                };
                let rad = crate::theme::rr(3.0);
                p.rect_filled(ar, rad, if resp.hovered() { shade(bg, 1.12) } else { bg });
                if outline {
                    p.rect_stroke(ar, rad, Stroke::new(1.0, crate::theme::g(200)), StrokeKind::Inside);
                }
                p.text(ar.center(), Align2::CENTER_CENTER, &num, egui::FontId::proportional(15.0), fg);
                // (sweeping across them sets every one the same way, as the first press did)
                if let Some(on) = crate::widgets::paint_toggle(ui, &resp, "track_on", !t.mute) {
                    nt.mute = !on;
                    *changed = true;
                }
                self.hint(&resp, "Track Activator", "Switches the track on and off. It dims while another track is soloed.");
            }
            let cue_mode = self.song.cue_mode;
            let sr = Rect::from_min_size(pos2(x0 + 14.0, by + 23.0), vec2(28.0, 16.0));
            if let TrackRef::Track(_) = tr {
                self.map_spot(sr.intersect(clip), MapTarget::Solo(t.uid));
            }
            if sr.intersects(clip)
                && strip_btn(ui, p, Id::new(("solo", t.uid)), &format!("Solo: {}", t.name), sr, nt.solo, if cue_mode { SEL() } else { SOLO() }, |p, c, col| {
                    if cue_mode {
                        // a headphone: a head band and two ear cups
                        p.add(egui::Shape::line(
                            (0..=10).map(|k| {
                                let a = std::f32::consts::PI + k as f32 / 10.0 * std::f32::consts::PI;
                                pos2(c.x + a.cos() * 4.0, c.y + 1.0 + a.sin() * 4.0)
                            }).collect(),
                            Stroke::new(1.2, col),
                        ));
                        for sx in [-4.0f32, 4.0] {
                            p.rect_filled(Rect::from_center_size(pos2(c.x + sx, c.y + 2.5), vec2(2.2, 4.0)), 0.6, col);
                        }
                    } else {
                        p.text(c, Align2::CENTER_CENTER, "S", egui::FontId::proportional(12.0), col);
                    }
                })
                .on_hover_text(if cue_mode { "Cue (preview this track without silencing the others)" } else { "Solo" })
                .clicked()
            {
                let excl = !ui.input(|i| i.modifiers.command);
                nt.solo = !nt.solo;
                if excl && nt.solo {
                    // (the returns' too, as the S key does - #682)
                    for o in self.song.tracks.iter_mut().chain(self.song.returns.iter_mut()) {
                        o.solo = false;
                    }
                }
                *changed = true;
            }
            if is_chan {
                let rr = Rect::from_min_size(pos2(x0 + 14.0, by + 43.0), vec2(28.0, 16.0));
                // (a frozen track has none either: it plays its render, and what it recorded was
                // lost at Unfreeze - #672)
                let can_arm = !t.is_group && t.frozen.is_none();
                if can_arm
                    && let TrackRef::Track(_) = tr {
                        self.map_spot(rr.intersect(clip), MapTarget::Arm(t.uid));
                    }
                let is_midi = t.kind == TrackKind::Midi;
                // a group track records nothing itself, so it has no Arm button
                if rr.intersects(clip)
                    && can_arm
                    && strip_btn(ui, p, Id::new(("arm", t.uid)), &format!("Arm: {}", t.name), rr, nt.arm, RED, |p, c, col| {
                        if is_midi {
                            // a MIDI track's arm: a round glyph with a notch cut out of it
                            p.circle_filled(c, 4.6, col);
                            let pts: Vec<egui::Pos2> = std::iter::once(c)
                                .chain((0..=8).map(|k| {
                                    let a = std::f32::consts::PI + k as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
                                    c + vec2(a.cos(), a.sin()) * 3.2
                                }))
                                .collect();
                            p.add(egui::Shape::convex_polygon(pts, crate::theme::g(30), Stroke::NONE));
                        } else {
                            p.circle_filled(c, 3.6, col);
                        }
                    })
                    .on_hover_text("Arm Recording")
                    .clicked()
                {
                    // like the original: arming is exclusive (only one track armed) unless Ctrl
                    // is held to arm several
                    let excl = !ui.input(|i| i.modifiers.command);
                    nt.arm = !nt.arm;
                    if excl && nt.arm {
                        for o in &mut self.song.tracks {
                            o.arm = false;
                        }
                    }
                    *changed = true;
                }
                // crossfade assignment, bottom right of the strip (clear of the meter scale and
                // the colour strip): with View > Mixer Controls > Crossfader on, the original's
                // A and B assign buttons (click one to assign, again to clear); otherwise a small
                // tag shows the assignment
                let (aw, ah) = (14.0, 14.0);
                let ay = r.bottom() - 9.0 - ah;
                if self.show_xfader {
                    for (k, l) in [(1u8, "A"), (2u8, "B")] {
                        let xr = Rect::from_min_size(pos2(r.right() - 34.0 + (k - 1) as f32 * (aw + 2.0), ay), vec2(aw, ah));
                        if !xr.intersects(clip) {
                            continue;
                        }
                        let on = nt.xfade == k;
                        let on_col = if k == 1 { SEL() } else { MAIN_ORANGE() };
                        let resp = strip_btn(ui, p, Id::new(("xfade", t.uid, k)), &format!("Crossfade {l}: {}", t.name), xr, on, on_col, |p, c, col| {
                            p.text(c, Align2::CENTER_CENTER, l, tiny(), col);
                        });
                        if resp.clicked() {
                            nt.xfade = if on { 0 } else { k };
                            *changed = true;
                        }
                        self.hint(&resp, &format!("Crossfade Assign {l}"), "Puts this track on that side of the crossfader on the Main track; click again to take it off the crossfader.");
                    }
                } else if nt.xfade != 0 {
                    let (l, c) = if nt.xfade == 1 { ("A", SEL()) } else { ("B", MAIN_ORANGE()) };
                    let xr = Rect::from_min_size(pos2(r.right() - 18.0, ay), vec2(aw, ah));
                    p.rect_filled(xr, crate::theme::rr(2.0), c);
                    p.text(xr.center(), Align2::CENTER_CENTER, l, tiny(), crate::theme::on_fill(c));
                }
            }
        } else {
            // the Solo/Cue switch, and under it the cue (preview) volume: a blue knob with a
            // headphone mark, as on the original's Main strip
            let sr = Rect::from_min_size(pos2(x0 + 6.0, by + 2.0), vec2(32.0, 14.0));
            let cue = self.song.cue_mode;
            let resp = crate::craftpress::press_sense(ui, Id::new("solo_cue"), sr, "Solo / Cue Mode", Sense::CLICK);
            let sfill = crate::theme::g(if resp.hovered() { 84 } else { 70 });
            p.rect_filled(sr, 1.5, sfill);
            p.rect_stroke(sr, 1.5, Stroke::new(1.0, crate::theme::g(30)), StrokeKind::Inside);
            p.text(sr.center(), Align2::CENTER_CENTER, if cue { "Cue" } else { "Solo" }, tiny(), crate::theme::on_fill(sfill));
            if resp.clicked() {
                self.song.cue_mode = !self.song.cue_mode;
                *changed = true;
            }
            self.hint(&resp, "Solo / Cue Mode", "Solo: a track's Solo button silences the other tracks. Cue: the buttons turn into cue (headphone) buttons for listening to a track without silencing the rest of the mix. Click to switch.");
            let kr = Rect::from_center_size(pos2(sr.center().x, sr.bottom() + 19.0), vec2(30.0, 30.0));
            if kr.bottom() < r.bottom() && kr.intersects(clip) {
                let mut norm = volume_norm(self.song.cue_db);
                let kresp = knob_at(ui, Id::new("cue_vol"), "Preview Volume", kr, &mut norm, 70.0 / 76.0, crate::theme::knob_or(Color32::from_rgb(70, 120, 220)), false);
                if kresp.changed() {
                    self.song.cue_db = (norm * 76.0 - 70.0).clamp(-70.0, 6.0);
                    *changed = true;
                }
                // a small headphone mark at the bottom of the knob
                let hc = pos2(kr.center().x, kr.bottom() - 3.0);
                p.add(egui::Shape::line(
                    (0..=10).map(|k| {
                        let a = std::f32::consts::PI + k as f32 / 10.0 * std::f32::consts::PI;
                        pos2(hc.x + a.cos() * 3.5, hc.y + a.sin() * 3.5)
                    }).collect(),
                    Stroke::new(1.1, crate::theme::g(150)),
                ));
                for sx in [-3.5f32, 3.5] {
                    p.rect_filled(Rect::from_center_size(pos2(hc.x + sx, hc.y + 1.0), vec2(1.8, 3.0)), 0.5, crate::theme::g(150));
                }
                self.hint(&kresp, &format!("Cue Volume: {} dB", fmt_db(self.song.cue_db)), "How loud the browser's previews play. Double-click for 0 dB.");
            }
        }
    }
}

/// A mixer strip button (Solo, Arm): a square-cornered dark box with a dark border, lit in
/// `on_col` when on; `glyph` draws the symbol in the given colour. Sized like the original's.
#[allow(clippy::too_many_arguments)]
fn strip_btn(ui: &mut egui::Ui, p: &egui::Painter, id: Id, name: &str, r: Rect, on: bool, on_col: Color32, glyph: impl FnOnce(&egui::Painter, egui::Pos2, Color32)) -> egui::Response {
    let resp = crate::craftpress::press_sense(ui, id, r, name, Sense::CLICK);
    let bg = if on { on_col } else if resp.hovered() { crate::theme::g(48) } else { crate::theme::g(30) };
    let rad = crate::theme::rr(2.0);
    p.rect_filled(r, rad, bg);
    if !on {
        p.rect_stroke(r, rad, Stroke::new(1.0, crate::theme::g(if resp.hovered() { 110 } else { 66 })), StrokeKind::Inside);
    }
    // the symbol always reads on its button: dark or light, whichever the fill needs
    let col = if on { crate::theme::on_fill(bg) } else { crate::theme::ink(crate::theme::g(200), bg) };
    glyph(p, r.center(), col);
    resp
}

/// The colour grid at the bottom of the clip and track menus: 13 hues in five shades and a
/// column of greys. Returns the colour picked (and closes the menu).
pub fn color_grid(ui: &mut egui::Ui, current: [u8; 3]) -> Option<[u8; 3]> {
    let mut picked = None;
    let sw = vec2(17.0, 17.0);
    ui.add_space(3.0);
    for row in 0..5 {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            for col in 0..14 {
                let c = menu_palette(row, col);
                let (cr, cresp) = ui.allocate_exact_size(sw, Sense::CLICK);
                ui.painter().rect_filled(cr.shrink(2.0), 0.0, rgb(c));
                if c == current || cresp.hovered() {
                    ui.painter().rect_stroke(cr.shrink(0.5), 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
                }
                if cresp.clicked() {
                    picked = Some(c);
                    ui.close();
                }
            }
        });
        ui.add_space(3.0);
    }
    picked
}

/// The clip menu's colour grid: AbleCraft's own palette of 13 hues round the colour wheel in
/// five shades (bright, vivid, pale, soft, deep), and a 14th column of greys.
pub fn menu_palette(row: usize, col: usize) -> [u8; 3] {
    if col == 13 {
        let v = [250u8, 214, 176, 128, 70][row.min(4)];
        return [v, v, v];
    }
    let h = col as f32 / 13.0 * 330.0;
    let (s, v) = [(0.45, 1.0), (0.85, 0.97), (0.25, 0.97), (0.45, 0.78), (0.75, 0.62)][row.min(4)];
    hsv(h, s, v)
}

use crate::theme::hsv_rgb as hsv;

/// Keeps a MIDI clip's notes inside its length (Crop Clip).
pub fn crop_notes(c: &mut Clip) {
    let len = c.length.max(0.0625);
    c.notes.retain(|n| n.start < len - 1e-9 && n.start >= 0.0);
    for n in &mut c.notes {
        n.cut_to(len - n.start);
    }
}


/// What Save as Default Track keeps of `t`: its devices, colour and mixer, no clips and no name -
/// of a frozen track, what it is under the freeze (#1165: an empty audio track was saved).
pub(crate) fn default_track_of(t: &Track) -> Track {
    let mut d = t.frozen.as_deref().unwrap_or(t).clone();
    d.slots.iter_mut().for_each(|s| *s = None);
    d.arrangement.clear();
    d.takes.clear();
    d.name.clear();
    d
}

#[cfg(test)]
mod clip_menu_tests {
    use super::*;

    #[test]
    fn crop_drops_notes_past_the_end_and_cuts_long_ones() {
        let mut c = Clip::midi("t", [0, 0, 0], 4.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        c.notes.push(Note { pitch: 62, start: 3.0, len: 2.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        c.notes.push(Note { pitch: 64, start: 5.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        crop_notes(&mut c);
        assert_eq!(c.notes.len(), 2);
        assert!((c.notes[1].len - 1.0).abs() < 1e-9);
    }

    #[test]
    fn palette_has_distinct_colours() {
        let mut all: Vec<[u8; 3]> = (0..5).flat_map(|r| (0..14).map(move |c| menu_palette(r, c))).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 70);
    }

    #[test]
    fn old_sets_load_clips_as_active() {
        let c: Clip = serde_json::from_str(r#"{"name":"x","color":[1,2,3],"length":4.0,"looping":true,"notes":[]}"#).unwrap();
        assert!(c.active);
    }
}

#[cfg(test)]
mod col_width_tests {
    use super::*;

    #[test]
    fn columns_take_their_own_widths() {
        let mut s = crate::model::Song::default_set_with(1);
        s.tracks[1].col_w = 200.0;
        s.tracks[2].col_w = 10.0;
        let w: Vec<f32> = s.tracks.iter().map(col_w_of).collect();
        // the usual width, a widened one, and one held at the narrowest
        assert_eq!((w[0], w[1], w[2]), (COL_W, 200.0, MIN_COL_W));
        let (lefts, total) = col_lefts(&w);
        assert_eq!(lefts[1], COL_W);
        assert_eq!(lefts[2], COL_W + 200.0);
        assert_eq!(total, w.iter().sum::<f32>());
        // the pointer finds the right column across the wide one
        assert_eq!(col_at(&w, 5.0), Some(0));
        assert_eq!(col_at(&w, COL_W + 199.0), Some(1));
        assert_eq!(col_at(&w, COL_W + 201.0), Some(2));
        assert_eq!(col_at(&w, total + 1.0), None);
        // a Set keeps it
        let text = serde_json::to_string(&s.tracks[1]).unwrap();
        let back: crate::model::Track = serde_json::from_str(&text).unwrap();
        assert_eq!(back.col_w, 200.0);
    }
}

#[cfg(test)]
mod chain_mixer_tests {
    use crate::model::*;

    #[test]
    fn the_chain_mixer_shows_for_rack_and_kit_instruments_only() {
        let mut s = Song::default_set_with(1);
        let synth = s.device("subtractive_synth").unwrap();
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { name: "Guitar".into(), devices: vec![synth.clone()], ..Default::default() }, Chain { name: "Pad".into(), devices: vec![synth.clone()], ..Default::default() }];
        // a plain synth: no chain mixer
        s.tracks[0].devices = vec![synth];
        assert!(chain_mixer(&s.tracks[0]).is_none());
        // an instrument rack: its two chains
        s.tracks[0].devices = vec![rack];
        assert_eq!(chain_mixer(&s.tracks[0]).map(|(d, l)| (d, l.len())), Some((0, 2)));
        // a drum kit: the pads holding a sample
        let mut kit = s.device("drum_kit").unwrap();
        kit.pads = vec![None; crate::fx::KIT_PADS];
        kit.pads[36] = Some(AudioRef { path: "kick.wav".into(), data: None });
        kit.pads[38] = Some(AudioRef { path: "snare.wav".into(), data: None });
        s.tracks[1].devices = vec![kit];
        assert_eq!(chain_mixer(&s.tracks[1]).map(|(_, l)| l), Some(vec![36, 38]));
        // an audio effect rack ahead of nothing to play is not an instrument
        let mut fxr = s.device("rack").unwrap();
        fxr.chains = vec![Chain { devices: vec![s.device("room_reverb").unwrap()], ..Default::default() }];
        s.tracks[2].devices = vec![fxr];
        assert!(chain_mixer(&s.tracks[2]).is_none());
    }
}

/// Deleting a track or a scene from its right-click menu while the rest are drawn (#278, #279).
#[cfg(test)]
mod menu_delete_tests {
    use super::*;
    use crate::testui::Harness;

    fn session(tracks: usize, scenes: usize) -> (App, Harness) {
        let mut app = App::for_tests();
        app.view = crate::app::View::Session;
        while app.song.tracks.len() < tracks {
            let n = app.song.tracks.len();
            app.song.add_track(TrackKind::Midi, n);
        }
        while app.song.scenes.len() < scenes {
            app.insert_scene();
        }
        app.finish_edit();
        (app, Harness::new(1400.0, 800.0))
    }

    /// A frozen track's mixer strip has no Arm button (what it recorded was lost at Unfreeze);
    /// a track that isn't frozen has one (#672).
    #[test]
    fn a_frozen_tracks_strip_has_no_arm_button() {
        let (mut app, mut h) = session(2, 1);
        app.show_mixer = true;
        app.song.tracks[1].frozen = Some(Box::new(app.song.tracks[1].clone()));
        let (ua, ub) = (app.song.tracks[0].uid, app.song.tracks[1].uid);
        let mut view = |ui: &mut egui::Ui| app.session_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        assert!(h.rect_of(Id::new(("arm", ua))).is_some(), "a track that isn't frozen has its Arm button");
        assert!(h.rect_of(Id::new(("arm", ub))).is_none(), "the frozen track has none");
    }

    /// A MIDI track with no instrument yet draws its A and B crossfade buttons, and they work
    /// (#1281).
    #[test]
    fn a_silent_tracks_crossfade_buttons_work() {
        let (mut app, mut h) = session(2, 1);
        app.show_mixer = true;
        app.show_xfader = true;
        app.song.tracks[0].devices.clear();
        app.finish_edit();
        let uid = app.song.tracks[0].uid;
        let mut click = |app: &mut App, k: u8| {
            let mut view = |ui: &mut egui::Ui| app.session_view(ui);
            h.click_id(Id::new(("xfade", uid, k)), false, &mut view);
            drop(view);
            app.song.tracks[0].xfade
        };
        assert_eq!([click(&mut app, 1), click(&mut app, 2), click(&mut app, 2)], [1, 2, 0], "A, B, and B again");
    }

    /// With "Select on Launch" off, launching a clip in Gate (or Repeat) mode leaves the
    /// selection where it was, as a Trigger clip's launch does: the press picked it (#979).
    #[test]
    fn a_gate_clips_launch_keeps_the_selection_with_select_on_launch_off() {
        let (mut app, mut h) = session(2, 2);
        app.prefs.select_on_launch = false;
        let mut c = crate::model::Clip::midi("gate", [0, 0, 0], 4.0);
        c.launch_mode = crate::model::LaunchMode::Gate;
        app.song.tracks[1].slots[0] = Some(c);
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(0));
        app.sel.set_clip(None);
        let uid = app.song.tracks[1].uid;
        let mut view = |ui: &mut egui::Ui| app.session_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let play = h.rect_of(Id::new(("slotplay", uid, 0usize))).expect("the clip's launch button");
        h.click(play.center(), false, &mut view);
        drop(view);
        assert_eq!(app.sel.track(), TrackRef::Track(0), "the track selection stays");
        assert_eq!(app.sel.clip(), None, "no clip picked");
    }

    /// Right-clicking one of two picked tracks' name plates keeps both picked (its menu acts on
    /// both); right-clicking another track picks that one alone.
    #[test]
    fn a_right_click_on_a_picked_track_keeps_the_pick() {
        let (mut app, mut h) = session(3, 1);
        let uids: Vec<u64> = app.song.tracks.iter().map(|t| t.uid).collect();
        let mut view = |ui: &mut egui::Ui| app.session_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let plate = h.rect_of(Id::new(("thead", uids[0]))).expect("the first track's name plate");
        let second = h.rect_of(Id::new(("thead", uids[1]))).expect("the second track's name plate");
        // the first picked, the second added with Ctrl
        h.click(plate.center(), false, &mut view);
        h.mods = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        h.click(second.center(), false, &mut view);
        h.mods = egui::Modifiers::default();
        drop(view);
        assert_eq!(app.selected_tracks(), vec![0, 1], "two picked");
        let mut view = |ui: &mut egui::Ui| app.session_view(ui);
        h.click(plate.center(), true, &mut view);
        h.frame(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }], &mut view);
        let other = h.rect_of(Id::new(("thead", uids[2]))).expect("the third track's name plate");
        drop(view);
        assert_eq!(app.selected_tracks(), vec![0, 1], "both stay picked");
        let mut view = |ui: &mut egui::Ui| app.session_view(ui);
        h.click(other.center(), true, &mut view);
        drop(view);
        assert_eq!(app.selected_tracks(), vec![2], "another track picked alone");
    }

    #[test]
    fn deleting_the_second_of_four_tracks_from_its_name_plate() {
        let (mut app, mut h) = session(4, 2);
        let uids: Vec<u64> = app.song.tracks.iter().map(|t| t.uid).collect();
        let mut view = |ui: &mut egui::Ui| {
            app.session_view(ui);
            app.run_later();
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let plate = h.rect_of(Id::new(("thead", uids[1]))).expect("the second track's name plate");
        h.click(plate.center(), true, &mut view);
        assert!(h.click_label("Delete", &mut view), "the track's menu shows Delete: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        let left: Vec<u64> = app.song.tracks.iter().map(|t| t.uid).collect();
        assert_eq!(left, vec![uids[0], uids[2], uids[3]]);
    }

    #[test]
    fn deleting_the_third_of_eight_scenes_from_its_menu() {
        let (mut app, mut h) = session(2, 8);
        for (i, sc) in app.song.scenes.iter_mut().enumerate() {
            sc.name = format!("Scene {}", (b'A' + i as u8) as char);
        }
        let names: Vec<String> = app.song.scenes.iter().map(|s| s.name.clone()).collect();
        let mut view = |ui: &mut egui::Ui| {
            app.session_view(ui);
            app.run_later();
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.rect_of(Id::new(("scene", 7usize))).is_some(), "all eight scenes are on screen");
        let slot = h.rect_of(Id::new(("scene", 2usize))).expect("the third scene");
        h.click(slot.center(), true, &mut view);
        assert!(h.click_label("Delete", &mut view), "the scene's menu shows Delete: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        let left: Vec<String> = app.song.scenes.iter().map(|s| s.name.clone()).collect();
        assert_eq!(left.len(), 7);
        assert_eq!(left[2], names[3], "the scene after it moved up");
    }

    /// A click on a group's fold button folds the group, and one on a drum track's Chain Mixer
    /// fold button opens its chains: the name plate's own click area is registered after them and
    /// covers them, and egui gives a click to the widget on top (#926).
    #[test]
    fn the_fold_buttons_on_the_name_plates_take_their_clicks() {
        let (mut app, mut h) = session(3, 1);
        let g = app.song.group_tracks(&[1, 2]).expect("a group");
        let gu = app.song.tracks[g].uid;
        let mut kit = app.song.device("drum_kit").expect("a drum kit");
        // (a pad with a sample: the Chain Mixer shows the pads that hold one)
        let hit = vec![0.5f32; 64];
        kit.pads = vec![None; crate::fx::KIT_PADS];
        kit.pads[0] = Some(crate::model::AudioRef { path: "hit.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(48_000.0, vec![hit.clone(), hit]))) });
        app.song.tracks[0].devices = vec![kit];
        let ku = app.song.tracks[0].uid;
        app.changed();
        app.finish_edit();
        let mut view = |ui: &mut egui::Ui| {
            app.session_view(ui);
            app.run_later();
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let fold = h.rect_of(Id::new(("groupfold", gu))).expect("the group's fold button");
        h.click(fold.center(), false, &mut view);
        let chains = h.rect_of(Id::new(("chainfold", ku))).expect("the Chain Mixer fold button");
        h.click(chains.center(), false, &mut view);
        drop(view);
        let t = |u: u64| app.song.tracks.iter().find(|t| t.uid == u).unwrap();
        assert!(t(gu).group_folded, "the group folded");
        assert!(t(ku).chains_open, "the chains opened");
    }

    #[test]
    fn grouping_and_ungrouping_from_the_name_plates() {
        let (mut app, mut h) = session(4, 2);
        let uids: Vec<u64> = app.song.tracks.iter().map(|t| t.uid).collect();
        let mut view = |ui: &mut egui::Ui| {
            app.session_view(ui);
            app.run_later();
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let plate = h.rect_of(Id::new(("thead", uids[1]))).expect("the second track's name plate");
        h.click(plate.center(), true, &mut view);
        assert!(h.click_label("Group Tracks", &mut view), "the track's menu shows Group Tracks: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        let group = app.song.tracks.iter().find(|t| t.is_group).map(|t| t.uid).expect("a group track");
        assert_eq!(app.song.tracks.len(), 5);
        let mut view = |ui: &mut egui::Ui| {
            app.session_view(ui);
            app.run_later();
        };
        h.frame(vec![], &mut view);
        let plate = h.rect_of(Id::new(("thead", group))).expect("the group's name plate");
        h.click(plate.center(), true, &mut view);
        assert!(h.click_label("Ungroup Tracks", &mut view), "the group's menu shows Ungroup Tracks: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        let left: Vec<u64> = app.song.tracks.iter().map(|t| t.uid).collect();
        assert_eq!(left, uids, "the four tracks are back as they were");
    }
}

/// A Session track dragged by its name lands on the column let go over, whatever the columns'
/// widths (#623).
#[cfg(test)]
mod header_drag_tests {
    use super::*;
    use egui::Event;

    #[test]
    fn a_dragged_track_lands_where_it_is_let_go() {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        // a narrow track, two wide ones, then narrow ones again
        let names = ["A", "B", "C", "D", "E", "F"];
        for (k, n) in names.iter().enumerate() {
            let i = app.song.add_track(TrackKind::Midi, k);
            app.song.tracks[i].name = n.to_string();
            app.song.tracks[i].col_w = if k == 1 || k == 2 { 400.0 } else { MIN_COL_W };
        }
        app.song.fix();
        app.finish_edit();
        app.view = crate::app::View::Session;
        let a = app.song.tracks.iter().find(|t| t.name == "A").unwrap().uid;
        let c = app.song.tracks.iter().find(|t| t.name == "C").unwrap().uid;
        let mut h = crate::testui::Harness::new(2400.0, 800.0);
        let start: Vec<String> = app.song.tracks.iter().map(|t| t.name.clone()).collect();
        assert_eq!(start, names, "the tracks in order to begin with");
        let mut view = |ui: &mut egui::Ui| app.session_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let wa = h.rect_of(Id::new(("thead", a))).expect("A's name").width();
        assert!(wa < 80.0, "A is narrow: {wa}");
        let from = h.rect_of(Id::new(("thead", a))).expect("A's name").center();
        let to = h.rect_of(Id::new(("thead", c))).expect("C's name").center();
        let ev = crate::testui::button;
        h.frame(vec![Event::PointerMoved(from)], &mut view);
        h.frame(vec![ev(from, true)], &mut view);
        for k in 1..=8 {
            h.frame(vec![Event::PointerMoved(from + (to - from) * (k as f32 / 8.0))], &mut view);
        }
        h.frame(vec![ev(to, false)], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let order: Vec<String> = app.song.tracks.iter().map(|t| t.name.clone()).collect();
        assert_eq!(order.iter().position(|n| n == "A"), Some(2), "A lands in C's place: {order:?}");
    }
}

/// The mixer's Solo is exclusive over the return tracks too (#682).
#[cfg(test)]
mod mixer_solo_tests {
    use super::*;
    use egui::Event;

    #[test]
    fn the_mixers_solo_clears_the_returns_solos() {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        let a = app.song.add_track(TrackKind::Midi, 0);
        app.song.add_return();
        app.song.returns[0].solo = true;
        app.song.fix();
        app.finish_edit();
        app.view = crate::app::View::Session;
        let ua = app.song.tracks[a].uid;
        let mut h = crate::testui::Harness::new(2400.0, 900.0);
        let mut view = |ui: &mut egui::Ui| app.session_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let at = h.rect_of(Id::new(("solo", ua))).expect("the track's Solo in the mixer").center();
        let ev = |pressed| crate::testui::button(at, pressed);
        h.frame(vec![Event::PointerMoved(at)], &mut view);
        h.frame(vec![ev(true)], &mut view);
        h.frame(vec![ev(false)], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        assert!(app.song.tracks[a].solo, "the track soloed");
        assert!(!app.song.returns[0].solo, "the return's solo goes");
    }
}

/// Create Follow Action Chain started below the track's first clip loops back to where the
/// chain starts, and that jump keeps its clip as scenes come and go (#619).
#[cfg(test)]
mod follow_chain_tests {
    use super::*;
    use crate::model::{Clip, FollowAction};

    #[test]
    fn the_chain_loops_back_to_its_own_start() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        while app.song.scenes.len() < 6 {
            app.song.scenes.push(crate::model::Scene::new(format!("{}", app.song.scenes.len() + 1)));
        }
        app.song.fix();
        for k in [0, 2, 3, 4] {
            app.song.tracks[t].slots[k] = Some(Clip::midi(&format!("c{k}"), [0, 0, 0], 4.0));
        }
        app.finish_edit();
        app.follow_action_chain(t, 2);
        let act = |app: &App, k: usize| app.song.tracks[t].slots[k].as_ref().unwrap().follow_action;
        assert_eq!((act(&app, 2), act(&app, 3)), (FollowAction::Next, FollowAction::Next));
        assert_eq!(act(&app, 4), FollowAction::Jump(2), "the last one goes back to the chain's start");
        assert_eq!(act(&app, 0), FollowAction::None, "the clip above the chain is left alone");
        // a scene deleted above it: the jump follows its clip up a row
        app.delete_scene(1);
        assert_eq!(act(&app, 3), FollowAction::Jump(1));
        assert_eq!(app.song.tracks[t].slots[1].as_ref().unwrap().name, "c2");
        // kept in a saved Set
        let c = app.song.tracks[t].slots[3].clone().unwrap();
        let back: Clip = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back.follow_action, FollowAction::Jump(1));
        // its clip's row deleted: no jump left pointing at another clip
        app.delete_scene(1);
        assert_eq!(act(&app, 2), FollowAction::None);
    }
}

/// Duplicate Return: a return before the original feeds the copy at the same level as the
/// original; one after it (its send back to the original isn't heard) feeds the copy nothing -
/// the copy got no sends from returns at all (#787).
#[cfg(test)]
mod duplicate_return_tests {
    use crate::app::App;

    #[test]
    fn the_returns_feed_a_copy_as_they_feed_the_original() {
        let mut app = App::for_tests();
        app.song.returns.clear();
        for _ in 0..3 {
            app.song.add_return();
        }
        // B (0) feeds A (1) at 50 %; C (2) sends back to A, which isn't heard
        app.song.returns[0].sends[1] = 0.5;
        app.song.returns[2].sends[1] = 0.7;
        app.finish_edit();
        app.duplicate_return(1);
        let r = &app.song.returns;
        assert_eq!(r.len(), 4);
        assert_eq!(r[0].sends[3], 0.5, "B feeds the copy as it feeds A");
        assert_eq!(r[2].sends[3], 0.0, "C, after A, doesn't");
        assert_eq!(r[1].sends[3], 0.0, "A doesn't feed its copy");
    }
}

/// The Session View's clips picked several at once, driven through the whole app with the
/// mouse: a box drag over empty space picks every slot it covers (#793); dragging one of the
/// picked clips moves them all, Ctrl copies them, as one Undo step (#794); Delete - the key or
/// the clip's menu - removes them all as one Undo step (#795).
#[cfg(test)]
mod slot_block_tests {
    use super::*;
    use crate::testui::Harness;
    use egui::{Event, PointerButton};

    /// A picked block of playing clips moved keeps each clip playing where it lands, with its
    /// own place in the engine: down one scene over itself, and sideways one track over another
    /// playing track (#813: moved one at a time, a clip carried onto a slot a later move read
    /// from was carried again, and one track's state overwrote another's).
    #[test]
    fn a_moved_block_keeps_each_clip_playing_where_it_lands() {
        let make = |tracks: usize, clips: &[(usize, usize)]| {
            let mut app = App::for_tests();
            app.song = crate::model::Song::empty();
            for k in 0..tracks {
                app.song.add_track(TrackKind::Midi, k);
            }
            app.song.fix();
            let mut ids = vec![];
            for &(t, s) in clips {
                let mut c = crate::model::Clip::midi("c", [200, 120, 40], 4.0);
                c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
                ids.push(c.id);
                app.song.tracks[t].slots[s] = Some(c);
            }
            app.view = crate::app::View::Session;
            app.song.quant = 0.0;
            app.finish_edit();
            app.sync_engine_now();
            app.play();
            (app, ids)
        };
        let playing = |app: &App, t: usize| app.engine.lock().tracks.get(&app.song.tracks[t].uid).and_then(|x| x.playing).map(|p| (p.slot, p.clip));
        // one track, scenes 0-2, scene 0 playing: the block dragged down one scene
        let (mut app, ids) = make(1, &[(0, 0), (0, 1), (0, 2)]);
        app.launch_clip(0, 0);
        app.engine.lock().render(4_800);
        assert_eq!(playing(&app, 0).map(|p| p.0), Some(0), "scene 0 plays");
        app.sel.set_slot_block((0, 0), (0, 2));
        app.move_slot_block(crate::app::ClipDrag { ti: 0, s: 0 }, crate::app::DropTarget::Slot(0, 1), false);
        assert_eq!(playing(&app, 0), Some((1, ids[0])), "the clip that played now plays in slot 1");
        // two playing tracks moved one track right
        let (mut app, ids) = make(3, &[(0, 0), (1, 0)]);
        app.launch_clip(0, 0);
        app.launch_clip(1, 0);
        app.engine.lock().render(4_800);
        app.sel.set_slot_block((0, 0), (1, 0));
        app.move_slot_block(crate::app::ClipDrag { ti: 0, s: 0 }, crate::app::DropTarget::Slot(1, 0), false);
        assert_eq!(playing(&app, 1), Some((0, ids[0])), "the first track's clip plays on the second");
        assert_eq!(playing(&app, 2), Some((0, ids[1])), "the second's on the third");
        assert_eq!(playing(&app, 0), None, "the first track has nothing playing");
    }

    /// Two MIDI tracks with clips in slots (0,0), (0,1) and (1,0), six scenes; the app in the
    /// Session View, drawn twice.
    fn set_up() -> (App, Harness, eframe::Frame, [u64; 3]) {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        for k in 0..2 {
            app.song.add_track(TrackKind::Midi, k);
        }
        while app.song.scenes.len() < 6 {
            app.song.scenes.push(crate::model::Scene::new(format!("{}", app.song.scenes.len() + 1)));
        }
        app.song.fix();
        let mut ids = [0u64; 3];
        for (k, (t, s)) in [(0usize, 0usize), (0, 1), (1, 0)].into_iter().enumerate() {
            let c = crate::model::Clip::midi(&format!("clip {k}"), [200, 120, 40], 4.0);
            ids[k] = c.id;
            app.song.tracks[t].slots[s] = Some(c);
        }
        app.view = crate::app::View::Session;
        // (the Set as set up is the kept state the Undo steps go back to)
        app.changed();
        app.finish_edit();
        let h = Harness::new(1600.0, 1000.0);
        crate::craftui::install(&h.ctx);
        let mut s = (app, h, eframe::Frame::_new_kittest(), ids);
        run(&mut s, vec![]);
        run(&mut s, vec![]);
        s
    }

    fn run(s: &mut (App, Harness, eframe::Frame, [u64; 3]), events: Vec<Event>) {
        let (app, h, frame, _) = s;
        crate::craftui::root_input(&h.ctx);
        let mut view = |ui: &mut egui::Ui| eframe::App::ui(app, ui, frame);
        h.frame(events, &mut view);
    }

    fn slot(s: &(App, Harness, eframe::Frame, [u64; 3]), t: usize, sc: usize) -> egui::Pos2 {
        let uid = s.0.song.tracks[t].uid;
        s.1.rect_of(Id::new(("slot", uid, sc))).unwrap_or_else(|| panic!("slot {t},{sc} is drawn")).center()
    }

    /// A press at `from`, the pointer moved to `to` in steps, let go there.
    fn drag(s: &mut (App, Harness, eframe::Frame, [u64; 3]), from: egui::Pos2, to: egui::Pos2, button: PointerButton) {
        let ev = |at, pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
        run(s, vec![Event::PointerMoved(from)]);
        run(s, vec![ev(from, true)]);
        for k in 1..=8 {
            run(s, vec![Event::PointerMoved(from + (to - from) * (k as f32 / 8.0))]);
        }
        run(s, vec![ev(to, false)]);
        run(s, vec![]);
        run(s, vec![]);
    }

    /// Where each of the three clips is now, by its id.
    fn places(app: &App, ids: &[u64; 3]) -> Vec<Option<(usize, usize)>> {
        ids.iter()
            .map(|id| app.song.tracks.iter().enumerate().find_map(|(t, tr)| tr.slots.iter().position(|c| c.as_ref().is_some_and(|c| c.id == *id)).map(|s| (t, s))))
            .collect()
    }

    /// The box: from the empty slot (1,2) to the clip (0,0).
    fn pick_three(s: &mut (App, Harness, eframe::Frame, [u64; 3])) {
        let (from, to) = (slot(s, 1, 2), slot(s, 0, 0));
        drag(s, from, to, PointerButton::Primary);
    }

    #[test]
    fn a_box_drag_picks_every_slot_it_covers() {
        let mut s = set_up();
        pick_three(&mut s);
        let app = &s.0;
        for (t, sc) in [(0, 0), (0, 1), (1, 0), (0, 2), (1, 1), (1, 2)] {
            assert!(app.slot_picked(t, sc), "slot {t},{sc} is picked (drawn highlighted)");
        }
        assert!(!app.slot_picked(0, 3) && !app.slot_picked(1, 3), "the slots below the box aren't");
        assert_eq!(places(app, &s.3), vec![Some((0, 0)), Some((0, 1)), Some((1, 0))], "a box drag moves nothing");
    }

    #[test]
    fn dragging_a_picked_clip_moves_the_block_as_one_step() {
        let mut s = set_up();
        pick_three(&mut s);
        // clip (0,0) dragged three scenes down
        let (from, to) = (slot(&s, 0, 0), slot(&s, 0, 3));
        drag(&mut s, from, to, PointerButton::Primary);
        assert_eq!(places(&s.0, &s.3), vec![Some((0, 3)), Some((0, 4)), Some((1, 3))], "all three moved: {}", s.0.status);
        assert!(s.0.slot_picked(0, 3) && s.0.slot_picked(0, 4) && s.0.slot_picked(1, 3), "and stay picked");
        s.0.undo();
        assert_eq!(places(&s.0, &s.3), vec![Some((0, 0)), Some((0, 1)), Some((1, 0))], "one Undo puts all three back");
        // Ctrl copies: the originals stay, the copies land three scenes down
        run(&mut s, vec![]);
        pick_three(&mut s);
        let (from, to) = (slot(&s, 0, 0), slot(&s, 0, 3));
        s.1.mods = egui::Modifiers::CTRL;
        drag(&mut s, from, to, PointerButton::Primary);
        s.1.mods = egui::Modifiers::default();
        assert_eq!(places(&s.0, &s.3), vec![Some((0, 0)), Some((0, 1)), Some((1, 0))], "the originals stay");
        let copies = [(0usize, 3usize), (0, 4), (1, 3)].iter().filter(|&&(t, sc)| s.0.song.tracks[t].slots[sc].is_some()).count();
        assert_eq!(copies, 3, "three copies: {}", s.0.status);
        s.0.undo();
        let left = [(0usize, 3usize), (0, 4), (1, 3)].iter().filter(|&&(t, sc)| s.0.song.tracks[t].slots[sc].is_some()).count();
        assert_eq!(left, 0, "one Undo takes the three copies away");
    }

    /// The old Shift block stays gone once another slot is clicked: clicking its last slot again
    /// picks that slot alone, and Delete takes only its clip (#814: the block's other corner was
    /// kept apart from the selection, and came back).
    #[test]
    fn an_old_shift_block_doesnt_come_back() {
        let mut s = set_up();
        let click = |s: &mut (App, Harness, eframe::Frame, [u64; 3]), at: egui::Pos2, shift: bool| {
            let mods = egui::Modifiers { shift, ..Default::default() };
            s.1.mods = mods;
            let ev = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: mods };
            run(s, vec![Event::PointerMoved(at)]);
            run(s, vec![ev(true)]);
            run(s, vec![ev(false)]);
            s.1.mods = egui::Modifiers::default();
            run(s, vec![]);
        };
        // a Shift block over (0,0) to (1,1), then a click elsewhere, then the old focus again
        let (a, b, elsewhere) = (slot(&s, 0, 1), slot(&s, 1, 0), slot(&s, 0, 4));
        click(&mut s, a, false);
        click(&mut s, b, true);
        assert!(s.0.slot_picked(0, 0) && s.0.slot_picked(1, 1), "the block is picked");
        click(&mut s, elsewhere, false);
        click(&mut s, b, false);
        assert!(!s.0.slot_picked(0, 0), "the old block didn't come back");
        let key = |pressed| Event::Key { key: egui::Key::Delete, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        run(&mut s, vec![key(true), key(false)]);
        run(&mut s, vec![]);
        assert_eq!(places(&s.0, &s.3), vec![Some((0, 0)), Some((0, 1)), None], "Delete takes only the clicked clip");
    }

    #[test]
    fn delete_removes_the_whole_block_as_one_step() {
        // from the clip's menu
        let mut s = set_up();
        pick_three(&mut s);
        // (a click: moved there, pressed, let go, and a frame for what it opens)
        let click = |s: &mut (App, Harness, eframe::Frame, [u64; 3]), at: egui::Pos2, button: PointerButton| {
            let ev = |pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
            run(s, vec![Event::PointerMoved(at)]);
            run(s, vec![ev(true)]);
            run(s, vec![ev(false)]);
            run(s, vec![]);
        };
        let at = slot(&s, 0, 1);
        click(&mut s, at, PointerButton::Secondary);
        let item = s.1.find("Delete").unwrap_or_else(|| panic!("the clip's menu shows Delete: {:?}", s.1.labels()));
        click(&mut s, item.center(), PointerButton::Primary);
        run(&mut s, vec![]);
        assert_eq!(places(&s.0, &s.3), vec![None, None, None], "all three gone");
        s.0.undo();
        assert_eq!(places(&s.0, &s.3), vec![Some((0, 0)), Some((0, 1)), Some((1, 0))], "one Undo brings all three back");
        // with the Delete key
        run(&mut s, vec![]);
        pick_three(&mut s);
        let key = |pressed| Event::Key { key: egui::Key::Delete, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        run(&mut s, vec![key(true), key(false)]);
        run(&mut s, vec![]);
        assert_eq!(places(&s.0, &s.3), vec![None, None, None], "the Delete key: all three gone");
        s.0.undo();
        assert_eq!(places(&s.0, &s.3), vec![Some((0, 0)), Some((0, 1)), Some((1, 0))], "one Undo brings all three back");
    }
}

/// The Session view's buttons are CraftLibs press targets: a mixer strip's Solo and Arm are
/// found by name, and a click on Solo solos the track.
#[cfg(test)]
mod craft_target_tests {
    use crate::app::App;
    use crate::model::TrackKind;

    #[test]
    fn the_strips_solo_and_arm_are_named_and_answer_clicks() {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        let i = app.song.add_track(TrackKind::Midi, 0);
        app.song.fix();
        app.finish_edit();
        app.view = crate::app::View::Session;
        let (track_uid, app_track) = (app.song.tracks[i].uid, app.song.tracks[i].name.clone());
        let mut h = crate::testui::Harness::new(1600.0, 900.0);
        let mut view = |ui: &mut egui::Ui| app.session_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let whose = app_track.as_str();
        assert!(h.find(&format!("Arm: {whose}")).is_some(), "Arm is named: {:?}", h.labels());
        // (the strip's own Solo button, by its id: a node with its name sits exactly on it)
        let solo = h.rect_of(egui::Id::new(("solo", track_uid))).expect("the strip's Solo button");
        assert!(h.find_all(&format!("Solo: {whose}")).iter().any(|r| (r.center() - solo.center()).length() < 1.0), "the strip's Solo button is named Solo");
        h.click(solo.center(), false, &mut view);
        drop(view);
        assert!(app.song.tracks[i].solo, "the click soloed the track");
    }
}
