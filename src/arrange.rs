//! Arrangement view: a timeline of clips per track, loop brace, ruler, track headers on the right.

use crate::app::{App, ClipSel, DetailMode, DropTarget, Rename};
use crate::model::Track;
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// The heights a track's lane can be dragged to, and Fit gives (points).
const LANE_H: std::ops::RangeInclusive<f32> = 20.0..=300.0;

/// The empty band under the last Arrangement track (points): drops for a new track land there.
const EMPTY_BAND: f32 = 64.0;

#[derive(Clone, Debug)]
pub enum Drag {
    /// Moving an Arrangement clip; `copy` when Alt or Ctrl was held as the drag began, so a
    /// copy stays where the clip was (and its automation stays with that copy).
    /// `clip`: its id, so the drag follows it (and ends when it is gone).
    ArrMove { track: usize, idx: usize, grab: f64, copy: bool, clip: u64 },
    /// `clip`: its id, so the drag follows it (and ends when it is gone - #621).
    ArrResize { track: usize, idx: usize, clip: u64 },
    LoopMove { grab: f64 },
    LoopStart,
    LoopEnd,
    /// Dragging a locator by its triangle (snapped to the grid).
    LocatorMove { idx: usize, grab: f64 },
    /// Dragging an audio clip's fade-in or fade-out handle (`out` for the fade-out).
    /// `press`: where (screen x) it was grabbed, until the pointer has moved from there -
    /// nothing changes before that, so grabbing a cut piece's fade leaves its sound alone.
    Fade { track: usize, idx: usize, out: bool, press: Option<f32>, clip: u64 },
    /// `copies`: a Ctrl+drag's copies were added (the last `copies` notes; the picks before them
    /// in `from`) - a release where it began takes them away again.
    Note { grab_beat: f64, grab_pitch: i32, orig: Vec<(usize, f64, u8)>, copies: usize, from: Vec<usize> },
    NoteResize { grab: f64, orig: Vec<(usize, f64)> },
    /// Dragging the left edge of notes: the start moves, the end stays. orig is (index, start, length).
    NoteStart { grab: f64, orig: Vec<(usize, f64, f64)> },
    /// Painting notes in Draw Mode: one note per grid step, (step, note index).
    NoteDraw { cols: Vec<(i64, usize)> },
    /// Alt+dragging notes up or down: their velocities change. orig is (index, velocity).
    NoteVel { grab_y: f32, orig: Vec<(usize, u8)> },
    /// Dragging an automation point. `area` is the lane rect at grab time.
    AutoPoint { tr: TrackRef, li: usize, idx: usize, area: Rect },
    /// Dragging across arrangement lanes: a time selection from `beat` on track `track`.
    TimeSel { beat: f64, track: usize },
    /// Dragging a clip inside the time selection by its title: everything in the selection
    /// moves (with `copy`, is copied) by the time and tracks the pointer moves from `beat` on
    /// track `track`, landing when let go (#797).
    RangeMove { beat: f64, track: usize, copy: bool },
}

/// Height of the time ruler (minutes and seconds) under the lanes.
const TIME_H: f32 = 18.0;
/// The insert mark's colour (the cyan line and markers of the original).
const INSERT: Color32 = Color32::from_rgb(40, 196, 222);

const HEAD_W: f32 = 368.0;
/// The arrangement mixer's smallest height, and the smallest height the lanes keep above it.
pub const ARR_MIXER_MIN: f32 = 300.0;
pub const ARR_LANES_MIN: f32 = 250.0;
const LOOP_H: f32 = 14.0;
const RULER_H: f32 = 20.0;
const OVERVIEW_H: f32 = 26.0;
/// The locator row under the loop brace.
const LOC_H: f32 = 15.0;
/// Height of an automation lane under a track.
const AUTO_H: f32 = 56.0;
/// Vertical padding inside an automation lane.
const AUTO_PAD: f32 = 7.0;

/// One row of the arrangement: the track's clips, one of its take lanes, or its automation
/// lane.
#[derive(Clone, Copy, PartialEq)]
enum LaneKind {
    Clips,
    Take(usize),
    Auto,
}

/// How tall a take lane is.
const TAKE_H: f32 = 40.0;

/// A level in a track header, as the mixer writes it: "0.0" at 0 dB, "-6.0", "-∞" at the bottom
/// (it wrote "0" at 0 dB, so a header at 0 dB read differently from the mixer and the others).
pub fn header_db(db: f32) -> String {
    if db <= -69.9 {
        "-\u{221e}".into()
    } else if db.abs() < 0.05 {
        "0.0".into()
    } else {
        format!("{db:.1}")
    }
}

pub fn lane_h(kind: TrackKind) -> f32 {
    match kind {
        // (an open track: room for its five In/Out rows, as in the person's pictures)
        TrackKind::Midi | TrackKind::Audio => 110.0,
        TrackKind::Return => 24.0,
        TrackKind::Master => 24.0,
    }
}

/// The time selection's colour (and a picked clip's body tint): the light blue of a picked
/// track's name plate in AbleCraft's own look, the theme's selection colour otherwise.
fn arr_sel_col() -> Color32 {
    crate::theme::sel_or(Color32::from_rgb(176, 221, 235))
}

/// The lines where an Arrangement clip goes round its loop.
pub(crate) fn seam_colour(clip: [u8; 3]) -> Color32 {
    shade(rgb(clip), 0.7)
}

/// Draws a clip's notes or waveform into `body`, as they lie on its own timeline from 0 to `len`
/// beats (in its editors, whatever part of it plays).
pub fn draw_clip_body(p: &egui::Painter, body: Rect, clip: &Clip, len: f64, tempo: f64, ink: Color32) {
    draw_clip_picture(p, body, clip, len, tempo, ink, &|x| Some(x), &[(0.0, 0.0, len)])
}

/// Draws a clip placed in the Arrangement into `body` as it plays there, for `len` beats from
/// `offset` beats into it: from its Start marker, then round its loop (#1379: from 0 to its end
/// over and over, so what lay under the playhead wasn't what was heard).
pub fn draw_clip_body_at(p: &egui::Painter, body: Rect, clip: &Clip, len: f64, offset: f64, tempo: f64, ink: Color32) {
    let passes = crate::model::ClipPasses::new(clip, offset);
    let last = crate::model::clip_end(clip);
    let heard = |b: f64| Some(crate::model::clip_pos(clip, offset + b)).filter(|b| *b < last);
    // (only the passes on screen, and at most 256: a short loop in a very long clip has millions)
    let beat = |x: f32| (x - body.left()) as f64 / body.width().max(1.0) as f64 * len;
    let seen = p.clip_rect().x_range();
    let shown: Vec<_> = (passes.at(beat(seen.min).clamp(0.0, len))..=passes.at(beat(seen.max).clamp(0.0, len))).take(256).map(|k| passes.pass(k)).collect();
    draw_clip_picture(p, body, clip, len, tempo, ink, &heard, &shown)
}

/// The picture of both: `heard` is the clip's beat under a beat of `body` (none: nothing plays
/// there), `passes` the stretches of the clip drawn - where in `body` it begins, from where to where
/// in the clip.
#[allow(clippy::too_many_arguments)]
fn draw_clip_picture(p: &egui::Painter, body: Rect, clip: &Clip, len: f64, tempo: f64, ink: Color32, heard: &dyn Fn(f64) -> Option<f64>, passes: &[(f64, f64, f64)]) {
    let px_per_beat = body.width() as f64 / len.max(0.001);
    if let Some(data) = clip.audio.as_ref().and_then(|a| a.data.as_ref()) {
        let mid = body.center().y;
        let half = body.height() * 0.45 * wave_zoom();
        let (top, bot) = (body.top(), body.bottom());
        let x0 = body.left().max(p.clip_rect().left());
        let x1 = body.right().min(p.clip_rect().right());
        let mut x = x0;
        while x < x1 {
            let frame = heard((x - body.left()) as f64 / px_per_beat).map(|b| (crate::model::audio_secs(clip, b, tempo) * data.sr as f64) as usize);
            if let Some(&(lo, hi)) = frame.and_then(|f| data.peaks.get(f / PEAK_STEP)) {
                p.line_segment([pos2(x, (mid - hi * half).max(top)), pos2(x, (mid - lo * half + 0.5).min(bot))], Stroke::new(1.0, ink));
            }
            x += 1.0;
        }
        return;
    }
    // an audio clip whose file wasn't found: marked, with the file's name
    if let Some(a) = clip.audio.as_ref() {
        crate::missing::draw_missing_audio(p, body, &a.path);
        return;
    }
    if clip.notes.is_empty() {
        return;
    }
    let lo = clip.notes.iter().map(|n| n.pitch).min().unwrap_or(60) as f32;
    let hi = clip.notes.iter().map(|n| n.pitch).max().unwrap_or(60) as f32;
    let range = (hi - lo + 1.0).max(8.0);
    let nh = (body.height() / range).clamp(1.5, 5.0);
    for &(at, from, to) in passes {
        for n in &clip.notes {
            let s = at + n.start - from;
            if s >= len || n.start < from - 1e-9 || n.start >= to {
                continue;
            }
            let e = (s + n.len.min(to - n.start)).min(len);
            let x = body.left() + (s * px_per_beat) as f32;
            let w = (((e - s) * px_per_beat) as f32).max(1.5);
            let y = body.bottom() - 2.0 - ((n.pitch as f32 - lo + 0.5) / range) * (body.height() - 4.0);
            p.rect_filled(Rect::from_min_size(pos2(x, y - nh * 0.5), vec2(w, nh)), 0.0, ink);
        }
    }
}

/// The fixed grid just finer than a bar: the largest power-of-two number of beats under it (2 in
/// 4/4 and 3/4, 1 in 2/4, 1/2 in 1/4) - never as wide as the bar or wider.
#[cfg(test)]
mod grid_tests {
    /// Narrow Grid from a one-bar grid goes to the grid just finer than the bar, in any
    /// signature (#286).
    #[test]
    fn narrowing_a_bar_grid_goes_finer() {
        assert_eq!(super::grid_below_bar(4.0), 2.0);
        assert_eq!(super::grid_below_bar(3.0), 2.0);
        assert_eq!(super::grid_below_bar(2.0), 1.0);
        assert_eq!(super::grid_below_bar(1.0), 0.5);
        assert_eq!(super::grid_below_bar(3.5), 2.0);
    }
}

fn grid_below_bar(bar: f64) -> f64 {
    let mut g = 1.0f64;
    while g * 2.0 < bar - 1e-9 {
        g *= 2.0;
    }
    while g >= bar - 1e-9 && g > 1.0 / 64.0 {
        g /= 2.0;
    }
    g
}

impl App {
    /// A clip drag begins on track `ti`: the automation points under the clip (`start` for
    /// `len` beats) are noted - (track, lane, beat, value) - so only they move with it.
    pub(crate) fn record_clip_automation(&mut self, ti: usize, start: f64, len: f64) {
        self.arr_move_auto.clear();
        self.arr_move_from = (ti, start);
        self.record_more_clip_automation(ti, start, len);
    }

    /// As `record_clip_automation`, adding to the points noted: the other clips picked with
    /// the dragged one (#723).
    fn record_more_clip_automation(&mut self, ti: usize, start: f64, len: f64) {
        let Some(t) = self.song.tracks.get(ti) else { return };
        self.arr_move_auto.extend(t.auto.iter().enumerate().flat_map(|(li, l)| l.points.iter().filter(|p| p.beat >= start - 1e-9 && p.beat < start + len - 1e-9).map(move |p| (ti, li, p.beat, p.value, p.beat))));
    }

    /// The dragged clip leaves for another track: the points noted go back to where they were when
    /// the drag began. (They are its first track's: left where the clip had taken them on the way,
    /// that track's automation was shifted for good - #1551; and none of the new track's moves by
    /// mistake - #540.) They stay noted, for the clip coming back to that track in the same drag: none
    /// followed it any more then (#1616).
    fn put_back_clip_automation(&mut self) {
        for (track, li, beat, value, home) in &mut self.arr_move_auto {
            let Some(lane) = self.song.tracks.get_mut(*track).and_then(|t| t.auto.get_mut(*li)) else { continue };
            if let Some(p) = lane.points.iter_mut().find(|p| (p.beat - *beat).abs() < 1e-9 && p.value == *value) {
                p.beat = *home;
                *beat = *home;
                lane.points.sort_by(|a, b| a.beat.total_cmp(&b.beat));
            }
        }
    }

    /// The clips on track `track` moved by `delta` beats: the points noted on that track when
    /// the drag began move with them (found again by their place and value), none other.
    pub(crate) fn move_clip_automation(&mut self, track: usize, delta: f64) {
        let Some(t) = self.song.tracks.get_mut(track) else { return };
        let mut moved = vec![false; t.auto.len()];
        for rec in self.arr_move_auto.iter_mut().filter(|r| r.0 == track) {
            let Some(lane) = t.auto.get_mut(rec.1) else { continue };
            if let Some(p) = lane.points.iter_mut().find(|p| (p.beat - rec.2).abs() < 1e-9 && p.value == rec.3) {
                p.beat = (p.beat + delta).max(0.0);
                rec.2 = p.beat;
                moved[rec.1] = true;
            }
        }
        for (li, lane) in t.auto.iter_mut().enumerate() {
            if moved[li] {
                lane.points.sort_by(|a, b| a.beat.total_cmp(&b.beat));
            }
        }
    }

    /// The other Arrangement clips picked with clip `idx` of `track` (Ctrl+click), by track and
    /// clip id: they move with it when it is dragged. None for a copying drag, or a clip not
    /// among the picked ones.
    fn arr_group_of(&self, track: usize, idx: usize, copy: bool) -> Vec<(usize, u64)> {
        let m = self.sel.multi();
        if copy || m.len() < 2 || !m.contains(&(track, idx)) {
            return vec![];
        }
        m.iter()
            .filter(|&&p| p != (track, idx))
            .filter_map(|&(t, i)| self.song.tracks.get(t).filter(|tr| tr.frozen.is_none()).and_then(|tr| tr.arrangement.get(i)).map(|a| (t, a.clip.id)))
            .collect()
    }

    /// Track `t`'s Arrangement clip with clip id `id`.
    fn arr_clip_by_id(&self, t: usize, id: u64) -> Option<&ArrClip> {
        self.song.tracks.get(t)?.arrangement.iter().find(|a| a.clip.id == id)
    }

    /// A clip dragged into place on track `track` (at `idx`, id `clip`): the clips it lies over
    /// are cut where it begins and ends (`Track::replace_range`); nothing changes when it lies
    /// over none.
    pub(crate) fn land_arr_clip(&mut self, track: usize, idx: usize, clip: u64) {
        let Some(t) = self.song.tracks.get_mut(track) else { return };
        let Some(a) = t.arrangement.get(idx).filter(|a| a.clip.id == clip) else { return };
        let (s, e) = (a.start, a.start + a.len);
        let over = t.arrangement.iter().enumerate().any(|(k, o)| k != idx && o.start < e - 1e-9 && o.start + o.len > s + 1e-9);
        if !over {
            return;
        }
        let a = t.arrangement.remove(idx);
        let ni = t.put_clip(a);
        self.sel.set_clip(Some(ClipSel::Arr(track, ni)));
        self.changed();
    }

    /// Picks locator `li`: the clips and the time selection are let go, so Delete takes the
    /// locator - it took the clips in a time selection made before (#1269).
    fn pick_locator(&mut self, li: usize) {
        self.sel_locator = Some(li);
        self.sel.set_clip(None);
        self.arr_sel = None;
    }

    /// Clear Envelope and Clear All Envelopes: takes away the lanes of `tr` that `which` names. With
    /// none there it is no edit: it cleared Redo, and marked the Set changed (#1273).
    fn clear_envelopes(&mut self, tr: TrackRef, which: impl Fn(&crate::model::AutoLane) -> bool) {
        let Some(t) = self.song.track_mut(tr) else { return };
        let before = t.auto.len();
        t.auto.retain(|l| !which(l));
        if t.auto.len() != before {
            self.changed();
        }
    }

    /// Drops an automation point at `beat` with `value` on track `tr`'s lane for `target`
    /// (made if the track has none yet): a double-click on the lane, or its Add Point Here.
    fn add_auto_point(&mut self, tr: TrackRef, target: AutoTarget, beat: f64, value: f32) {
        let end = self.song.arrangement_end().max(self.song.bar_len() * 8.0);
        if let Some(t) = self.song.track_mut(tr) {
            let lane = t.ensure_auto(target, end);
            let at = lane.points.partition_point(|q| q.beat < beat);
            lane.points.insert(at, AutoPoint { beat, value, curve: 0.0 });
            self.changed();
        }
    }

    /// The arrangement grid in beats: a fixed size, or (adaptive) the finest step that keeps
    /// grid lines at least a set distance apart at this zoom; triplets make it 2/3 as long.
    pub(crate) fn arr_grid(&self) -> f64 {
        let tri = if self.arr_triplet { 2.0 / 3.0 } else { 1.0 };
        if let Some(f) = self.arr_fixed {
            return f * tri;
        }
        arr_adaptive_grid(self.arr_zoom as f64, self.song.bar_len(), self.arr_adapt) * tri
    }

    /// The grid's settings: Snap to Grid, the adaptive step, the fixed size and whether it is a note
    /// value.
    pub(crate) fn grid_now(&self) -> (bool, u8, Option<f64>, bool) {
        (self.arr_snap, self.arr_adapt, self.arr_fixed, self.arr_fixed_note)
    }

    /// The lines of the arrangement grid `grid` (`arr_grid`), to snap to.
    pub(crate) fn arr_lines(&self, grid: f64) -> crate::model::GridLines {
        if self.arr_fixed.is_some() && self.arr_fixed_note { self.song.note_lines(grid) } else { self.song.grid_lines(grid) }
    }

    pub fn arrange_view(&mut self, ui: &mut egui::Ui) {
        let whole = ui.max_rect();
        self.note_focus(ui, whole);
        // like the original: a mixer section under the arrangement when the mixer is shown; its
        // top edge drags between a minimum mixer height and a minimum height for the lanes
        let area = if self.show_mixer {
            let max_mix = (whole.height() - ARR_LANES_MIN).max(ARR_MIXER_MIN);
            let mix_h = self.prefs.arr_mixer_h.clamp(ARR_MIXER_MIN, max_mix);
            self.prefs.arr_mixer_h = mix_h;
            let mixer = Rect::from_min_max(pos2(whole.left(), whole.bottom() - mix_h), whole.max);
            self.arr_mixer_split_y = Some(mixer.top());
            self.mixer_row(ui, mixer);
            Rect::from_min_max(whole.min, pos2(whole.right(), mixer.top() - 2.0))
        } else {
            self.arr_mixer_split_y = None;
            whole
        };
        let painter = ui.painter().clone();
        painter.rect_filled(area, 0.0, WIN());
        // a time ruler (minutes and seconds) runs along the bottom, under the lanes
        let time_strip = Rect::from_min_max(pos2(area.left(), area.bottom() - TIME_H), area.max);
        let area = Rect::from_min_max(area.min, pos2(area.right(), area.bottom() - TIME_H));
        // the timeline fills the left and the track headers (with their mixer controls) sit in a
        // column on the right, like the original - or, with View > Track Headers on the Left, the
        // other way round
        let (head_l, head_r, lanes_left, lanes_right) = if self.prefs.arr_headers_left {
            (area.left(), area.left() + HEAD_W, area.left() + HEAD_W, area.right())
        } else {
            (area.right() - HEAD_W, area.right(), area.left(), area.right() - HEAD_W)
        };
        let timeline = Rect::from_min_max(pos2(lanes_left, area.top()), pos2(lanes_right, area.bottom()));
        let lanes_top = area.top() + OVERVIEW_H + RULER_H + LOOP_H + LOC_H;
        let lanes_rect = Rect::from_min_max(pos2(lanes_left, lanes_top), pos2(lanes_right, area.bottom()));
        let bar = self.song.bar_len();
        let zoom = self.arr_zoom;
        let scroll = self.arr_scroll;
        let b2x = move |b: f64| lanes_left + ((b - scroll as f64) as f32) * zoom;
        let x2b = move |x: f32| ((x - lanes_left) / zoom + scroll) as f64;

        // wheel: scroll / zoom
        // (an Alt+wheel's notches and where: the track there changes height once the lanes are laid out)
        let mut alt_height: (f32, f32) = (0.0, 0.0);
        if let Some(p) = ui.input(|i| i.pointer.hover_pos())
            && ui.rect_contains_pointer(area) {
                let zd = ui.input(|i| i.zoom_delta());
                if (zd - 1.0).abs() > 1e-4 && p.x < lanes_right {
                    let at = x2b(p.x);
                    self.arr_zoom = (self.arr_zoom * zd).clamp(1.5, 400.0);
                    self.arr_scroll = (at as f32 - (p.x - lanes_left) / self.arr_zoom).max(0.0);
                } else {
                    // Alt+wheel (the track's height, below), one step per
                    // notch, from the raw events so the smoothed delta can't also
                    // scroll the lanes with the same notch
                    // (by the keys the scroll began with, which its events carry: pressed while a
                    // trackpad's scroll coasts, Alt stopped it dead and Shift turned it sideways - #1731)
                    let mut tick = 0.0f32;
                    ui.input_mut(|i| {
                        let mut consumed = false;
                        i.raw.events.retain(|e| {
                            if let egui::Event::MouseWheel { delta, modifiers, .. } = e
                                && modifiers.alt {
                                    tick += delta.y + delta.x;
                                    consumed = true;
                                    return false;
                                }
                            true
                        });
                        if consumed {
                            i.smooth_scroll_delta = egui::Vec2::ZERO;
                        }
                    });
                    // (the smoothed wheel hands a notch out over the next frames too: a moment after
                    // an Alt notch the lanes don't scroll - Alt+wheel only zooms, it doesn't also move
                    // the tracks up or down)
                    let now = ui.input(|i| i.time);
                    let alt_id = Id::new("arr_alt_wheel_at");
                    if tick.abs() > 1e-3 {
                        ui.ctx().data_mut(|d| d.insert_temp(alt_id, now));
                    }
                    let alt_recent = ui.ctx().data(|d| d.get_temp::<f64>(alt_id)).is_some_and(|t| now - t < 0.5);
                    if tick.abs() > 1e-3 {
                        // Alt+wheel makes the track under the pointer taller or shorter (applied once
                        // the lanes are laid out, below); Ctrl+wheel zooms the timeline
                        alt_height = (tick, p.y);
                    } else if !alt_recent {
                        let d = ui.input(|i| i.smooth_scroll_delta);
                        // (a wheel turned with Shift comes sideways)
                        self.arr_scroll = (self.arr_scroll - d.x / self.arr_zoom).max(0.0);
                        self.arr_scroll_y -= d.y;
                    }
                }
            }
        // a middle-button drag pans the Arrangement in both directions (time and tracks)
        if let Some(d) = crate::widgets::middle_drag(ui, timeline) {
            self.arr_scroll = (self.arr_scroll - d.x / self.arr_zoom).max(0.0);
            self.arr_scroll_y -= d.y;
        }
        if self.zoom_to_song {
            self.zoom_to_song = false;
            let end = self.song.arrangement_end().max(bar * 4.0) + bar;
            self.arr_zoom = ((lanes_right - lanes_left) / end as f32).clamp(1.5, 400.0);
            self.arr_scroll = 0.0;
        }
        // follow the playhead
        if self.rv.playing && self.prefs.follow {
            let x = b2x(self.rv.beat);
            if x > lanes_right - 20.0 || x < lanes_left {
                self.arr_scroll = (self.rv.beat as f32 - 2.0).max(0.0);
            }
        }
        let zoom = self.arr_zoom;
        let scroll = self.arr_scroll;
        let b2x = move |b: f64| lanes_left + ((b - scroll as f64) as f32) * zoom;
        let x2b = move |x: f32| ((x - lanes_left) / zoom + scroll) as f64;
        let grid = self.arr_grid();
        // Snap to Grid off: positions follow the pointer freely (a 1/128 note's precision)
        let snap_on = self.arr_snap;
        let lines = self.arr_lines(grid);
        let snap = |b: f64| if snap_on { lines.nearest(b) } else { (b * 32.0).round() / 32.0 };

        // lanes: tracks (plus their automation lanes), then returns and main
        let mut lanes: Vec<(TrackRef, LaneKind, f32, f32)> = vec![];
        let lh = |app: &App, t: &Track| app.lane_h.get(&t.uid).copied().unwrap_or(lane_h(t.kind));
        let auto_of = |app: &App, uid: u64| app.auto_show.contains(&uid);
        // (plus the empty band under the tracks, so a full Set still has room to drop into)
        let mut total_h: f32 = 12.0 + EMPTY_BAND;
        for t in self.song.all_tracks() {
            total_h += lh(self, t);
            if t.show_takes {
                total_h += TAKE_H * t.takes.len() as f32;
            }
            if auto_of(self, t.uid) {
                total_h += AUTO_H;
            }
        }
        self.arr_scroll_y = self.arr_scroll_y.clamp(0.0, (total_h - lanes_rect.height() + 40.0).max(0.0));
        let mut y = lanes_top - self.arr_scroll_y;
        for i in self.visible_tracks() {
            let h = lh(self, &self.song.tracks[i]);
            lanes.push((TrackRef::Track(i), LaneKind::Clips, y, h));
            y += h;
            // its take lanes, under it
            if self.song.tracks[i].show_takes {
                for k in 0..self.song.tracks[i].takes.len() {
                    lanes.push((TrackRef::Track(i), LaneKind::Take(k), y, TAKE_H));
                    y += TAKE_H;
                }
            }
            if auto_of(self, self.song.tracks[i].uid) {
                lanes.push((TrackRef::Track(i), LaneKind::Auto, y, AUTO_H));
                y += AUTO_H;
            }
        }
        let tracks_end = y;
        // like the original, an empty band always follows the last track - room to drop files
        // and devices for a new track, even when the tracks fill the view (scroll down to it)
        y += EMPTY_BAND;
        // the returns and Main sit at the bottom of the lanes, like the original, unless the
        // tracks above reach down that far
        let main_h = lh(self, &self.song.master);
        let mut bottom_h = main_h + if auto_of(self, self.song.master.uid) { AUTO_H } else { 0.0 };
        for rt in &self.song.returns {
            bottom_h += lh(self, rt) + if auto_of(self, rt.uid) { AUTO_H } else { 0.0 };
        }
        y = y.max(area.bottom() - bottom_h - 1.0);
        let returns_top = y;
        for i in 0..self.song.returns.len() {
            let h = lh(self, &self.song.returns[i]);
            lanes.push((TrackRef::Return(i), LaneKind::Clips, y, h));
            y += h;
            if auto_of(self, self.song.returns[i].uid) {
                lanes.push((TrackRef::Return(i), LaneKind::Auto, y, AUTO_H));
                y += AUTO_H;
            }
        }
        lanes.push((TrackRef::Master, LaneKind::Clips, y, main_h));
        let mut lanes_end = y + main_h;
        if auto_of(self, self.song.master.uid) {
            lanes.push((TrackRef::Master, LaneKind::Auto, lanes_end, AUTO_H));
            lanes_end += AUTO_H;
        }
        // Alt+wheel over a track (its lane or its header): 8 pixels taller or shorter a notch
        if alt_height.0.abs() > 1e-3
            && let Some(&(tr, _, _, h)) = lanes.iter().find(|(_, kind, ly, h)| *kind == LaneKind::Clips && alt_height.1 >= *ly && alt_height.1 < ly + h)
            && let Some(t) = self.song.track(tr) {
                let (uid, kind) = (t.uid, t.kind);
                let nh = (h + alt_height.0 * 8.0).clamp(crate::als::FOLDED_LANE_H, 600.0).round();
                if (nh - lane_h(kind)).abs() < 0.5 {
                    self.lane_h.remove(&uid);
                } else {
                    self.lane_h.insert(uid, nh);
                }
                self.status = format!("{}: {nh:.0} px tall", t.name);
            }

        let lp = painter.with_clip_rect(lanes_rect.intersect(timeline));
        // lane backgrounds + grid
        for (tr, kind, ly, h) in &lanes {
            let r = Rect::from_min_max(pos2(lanes_left, *ly), pos2(lanes_right, ly + h - 1.0));
            let sel = self.sel.track() == *tr;
            if *kind == LaneKind::Auto {
                // a whisper of the track colour, like the original's envelope lanes
                let base = mix(self.song.track(*tr).map(|t| rgb(t.color)).unwrap_or(WIN()), WIN(), 0.82);
                lp.rect_filled(r, 0.0, if sel { mix(base, crate::theme::g(64), 0.5) } else { base });
            } else {
                lp.rect_filled(r, 0.0, if sel { crate::theme::g(64) } else { WIN() });
            }
        }
        // grid lines from the bar the view starts in; bar lines follow time signature changes
        let (_, mut b, _) = self.song.bar_info(x2b(lanes_left).max(0.0));
        // (a grid of bars is whole bars in every signature - #1282)
        let step = if grid < 1.0 { 1.0 } else if lines.in_bars() { f64::INFINITY } else { grid };
        let mut guard = 0;
        while b2x(b) < lanes_right && guard < 20000 {
            let x = b2x(b);
            let (_, bs, bl) = self.song.bar_info(b + 1e-7);
            let is_bar = (bs - b).abs() < 1e-6;
            lp.line_segment([pos2(x, lanes_top), pos2(x, lanes_end)], Stroke::new(1.0, if is_bar { crate::theme::g(24) } else { crate::theme::g(32) }));
            // never step past the next bar line (bars can be shorter than the grid step)
            b = (b + step).min(bs + bl);
            guard += 1;
        }
        if self.song.loop_on {
            let r = Rect::from_min_max(pos2(b2x(self.song.loop_start), lanes_top), pos2(b2x(self.song.loop_start + self.song.loop_len), lanes_end));
            lp.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 6));
        }

        // like the original: the empty space under the tracks says where to drop things, takes
        // drops for a new track, and right-clicks for the Insert menu
        let empty = Rect::from_min_max(pos2(lanes_left, tracks_end + 1.0), pos2(lanes_right, returns_top - 1.0)).intersect(lanes_rect);
        if empty.height() > 4.0 {
            let beat = ui.input(|i| i.pointer.hover_pos()).map(|p| snap(x2b(p.x)).max(0.0)).unwrap_or(0.0);
            self.drop_zones.push((empty, crate::app::DropTarget::NewTrackAt(beat)));
            let eresp = crate::craftpress::press_sense(ui, Id::new("arr_empty_band"), empty, "Arrangement", Sense::CLICK);
            egui::Popup::context_menu(&eresp).style(crate::menus::dark_menu).show(|ui| self.empty_area_menu(ui));
        }
        if empty.height() > 20.0 {
            let cy = ((tracks_end + returns_top) * 0.5).clamp(empty.top() + 10.0, empty.bottom() - 10.0);
            lp.text(pos2(lanes_rect.center().x, cy), Align2::CENTER_CENTER, "Drop Files and Devices Here", small(), crate::theme::g(176));
        }
        // the time selection: a light blue band over the tracks it covers - the colour of a
        // picked track's name plate, as in the original (seen there: the band is that light blue
        // on empty lanes, and the clips under it are tinted with it - below)
        if let Some((a, b, t0, t1)) = self.arr_sel {
            for (tr, kind, ly, h) in &lanes {
                if let TrackRef::Track(i) = tr
                    && *i >= t0 && *i <= t1 && *kind == LaneKind::Clips {
                        lp.rect_filled(Rect::from_min_max(pos2(b2x(a), *ly), pos2(b2x(b), ly + h - 1.0)), 0.0, arr_sel_col());
                    }
            }
        }

        // lane interactions first, so clips on top win
        let hover = ui.input(|i| i.pointer.hover_pos());
        for (tr, kind, ly, h) in lanes.clone() {
            if kind != LaneKind::Clips {
                continue;
            }
            let r = Rect::from_min_max(pos2(lanes_left, ly), pos2(lanes_right, ly + h - 1.0)).intersect(lanes_rect);
            if r.height() <= 0.0 {
                continue;
            }
            let Some(t) = self.song.track(tr) else { continue };
            let (uid, kind) = (t.uid, t.kind);
            if let TrackRef::Track(ti) = tr {
                let beat = hover.map(|p| snap(x2b(p.x)).max(0.0)).unwrap_or(0.0);
                self.drop_zones.push((r, DropTarget::ArrLane(ti, beat)));
            } else {
                self.drop_zones.push((r, DropTarget::Track(tr)));
            }
            let resp = ui.interact(r, Id::new(("lane", uid)), Sense::CLICK | Sense::DRAG);
            // (a selection begins where the mouse went down - #1558)
            let press = ui.input(|i| i.pointer.press_origin()).filter(|_| resp.drag_started());
            let at = press.or(resp.interact_pointer_pos()).map(|p| snap(x2b(p.x)).max(0.0));
            // a click puts the insert mark here (and the play position, like the original)
            if resp.clicked() || resp.secondary_clicked() {
                self.sel.set_track(tr);
                self.sel.set_clip(None);
                let inside_sel = match (self.arr_sel, tr, at) {
                    (Some((a, b, t0, t1)), TrackRef::Track(i), Some(x)) => i >= t0 && i <= t1 && x >= a && x <= b,
                    _ => false,
                };
                // a right-click inside the selection keeps it, for the menu's commands
                if !(resp.secondary_clicked() && inside_sel) {
                    self.arr_sel = None;
                    if let Some(x) = at {
                        self.set_position(x);
                    }
                }
            }
            // dragging across lanes selects time on the tracks it passes
            if resp.drag_started()
                && let (TrackRef::Track(ti), Some(x)) = (tr, at) {
                    self.sel.set_track(tr);
                    self.sel.set_clip(None);
                    self.drag = Some(Drag::TimeSel { beat: x, track: ti });
                    self.arr_sel = Some((x, x, ti, ti));
                }
            // double-clicking an empty MIDI lane makes a one-bar MIDI clip at the grid line
            // under the pointer and opens it
            if resp.double_clicked() && kind == TrackKind::Midi
                && let (TrackRef::Track(ti), Some(p)) = (tr, resp.interact_pointer_pos()) {
                    let b = x2b(p.x);
                    let start = if snap_on { lines.at(b) } else { ((b * 4.0).floor() / 4.0).max(0.0) };
                    // (a bar long where it is - #1282)
                    self.arr_new_midi_clip(ti, start, self.song.bar_info(start).2);
                }
            egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| self.arr_lane_menu(ui, tr));
            self.hint(&resp, "Arrangement Lane", "Click to set the insert mark; drag to select time across tracks; double-click a MIDI track to make an empty clip. Right-click for the grid, loop and clip commands. Ctrl+wheel zooms; Alt+wheel makes the track taller or shorter.");
        }
        // the insert mark: a cyan line in the selected track's lane while nothing is selected
        if self.arr_sel.is_none() && !self.rv.playing
            && let Some((_, _, ly, h)) = lanes.iter().find(|(tr, kind, _, _)| *tr == self.sel.track() && *kind == LaneKind::Clips) {
                let x = b2x(self.start_marker);
                lp.line_segment([pos2(x, *ly), pos2(x, ly + h - 1.0)], Stroke::new(1.0, INSERT));
            }

        // clips
        // (the last place known, kept here while the pointer is out of the window: there it is nowhere, and
        // what was being dragged went to the start of the song - #1821 -, and a time selection back to the
        // one track it began on - #1913)
        let last_place = Id::new("arr_pointer_place");
        let (pointer_beat, pointer_y) = match hover.or(ui.input(|i| i.pointer.interact_pos())) {
            Some(p) => {
                ui.ctx().data_mut(|d| d.insert_temp(last_place, (x2b(p.x), p.y)));
                (x2b(p.x), p.y)
            }
            None => ui.ctx().data(|d| d.get_temp(last_place)).unwrap_or((0.0, f32::NAN)),
        };
        // (where a drag that begins now was pressed: what is dragged goes as far as the pointer does, from
        // there and not from where a quick flick had got to - #1823)
        let press_beat = ui.input(|i| i.pointer.press_origin()).map_or(pointer_beat, |p| x2b(p.x));
        for (tr, kind, ly, h) in lanes.clone() {
            let TrackRef::Track(ti) = tr else { continue };
            if kind != LaneKind::Clips {
                continue;
            }
            if self.song.tracks[ti].is_group {
                // a group's lane shows where its tracks have clips: a slim bar per clip in the
                // clip's colour, one band per track inside (it holds no clips of its own)
                let members = self.group_members(ti);
                let n = members.len().max(1) as f32;
                let band = ((h - 6.0) / n).clamp(2.0, 10.0);
                for (k, &m) in members.iter().enumerate() {
                    let y0 = ly + 3.0 + k as f32 * band;
                    if y0 + band > ly + h - 2.0 {
                        break;
                    }
                    for ac in &self.song.tracks[m].arrangement {
                        let r = Rect::from_min_max(pos2(b2x(ac.start), y0), pos2(b2x(ac.start + ac.len), y0 + band - 1.0));
                        if r.right() < lanes_left || r.left() > lanes_right {
                            continue;
                        }
                        lp.rect_filled(r, 1.0, shade(rgb(ac.clip.color), if ac.clip.active { 0.85 } else { 0.4 }));
                    }
                }
                continue;
            }
            let tv = self.rv.tracks.get(&self.song.tracks[ti].uid).cloned().unwrap_or_default();
            for ci in 0..self.song.tracks[ti].arrangement.len() {
                // (a clip's menu can delete or cut it mid-loop: the clips after it are drawn
                // next frame)
                let Some(ac) = self.song.tracks[ti].arrangement.get(ci) else { break };
                let r = Rect::from_min_max(pos2(b2x(ac.start), ly + 1.0), pos2(b2x(ac.start + ac.len), ly + h - 2.0));
                if r.right() < lanes_left || r.left() > lanes_right || r.bottom() < lanes_top || r.top() > area.bottom() {
                    continue;
                }
                let selected = self.sel.clip() == Some(ClipSel::Arr(ti, ci)) || self.sel.multi().contains(&(ti, ci));
                let col = rgb(ac.clip.color);
                // greyed while the track plays the session, or when the clip is deactivated
                let dim = tv.arr_off || !ac.clip.active;
                // picked: its body takes the selection's light blue and its title keeps the clip's
                // colour, as in the original (no white outline)
                let head_c = if dim { crate::theme::g(90) } else { col };
                let body_c = if dim { crate::theme::g(62) } else if selected { mix(crate::theme::clip_body(col), arr_sel_col(), 0.8) } else { crate::theme::clip_body(col) };
                let ink = if dim { crate::theme::readable(crate::theme::g(110), body_c, 3.0) } else { crate::theme::clip_ink(col, body_c) };
                let rad = crate::theme::rr(3.0);
                lp.rect_filled(r, rad, body_c);
                let hr = Rect::from_min_max(r.min, pos2(r.right(), r.top() + 14.0));
                let top_round = egui::CornerRadius { nw: rad as u8, ne: rad as u8, sw: 0, se: 0 };
                lp.rect_filled(hr, top_round, head_c);
                lp.with_clip_rect(hr.intersect(lanes_rect)).text(pos2(hr.left() + 5.0, hr.center().y), Align2::LEFT_CENTER, &ac.clip.name, tiny(), crate::theme::on_fill(head_c));
                // the notes / waveform keep clear of the clip's rounded corners (a note drawn
                // into a corner made it look square, unlike the rounded top ones)
                let inset = (rad * 0.6).max(1.0);
                let body = Rect::from_min_max(pos2(r.left() + inset, hr.bottom() + 1.0), pos2(r.right() - inset, r.bottom() - inset));
                draw_clip_body_at(&lp.with_clip_rect(body.intersect(lanes_rect).intersect(timeline)), body, &ac.clip, ac.len, ac.offset, self.song.tempo, ink);
                // loop seams
                // (from the first pass on screen, and at most 512: a short loop in a very long
                // clip has millions)
                if ac.clip.looping {
                    let passes = crate::model::ClipPasses::new(&ac.clip, ac.offset);
                    let first = passes.at((x2b(lanes_left) - ac.start).max(0.0)).max(1);
                    for x in (first..first + 512).map(|k| passes.pass(k).0).take_while(|b| *b < ac.len - 1e-6).map(|b| b2x(ac.start + b)).take_while(|x| *x <= lanes_right) {
                        lp.line_segment([pos2(x, hr.bottom()), pos2(x, r.bottom())], Stroke::new(1.0, seam_colour(ac.clip.color)));
                    }
                }
                // a frozen track's clips are tinted icy blue
                if self.song.tracks[ti].frozen.is_some() {
                    lp.rect_filled(r, rad, Color32::from_rgba_unmultiplied(170, 215, 255, 60));
                }
                // the part of the clip inside the time selection is tinted with the band's colour
                if let Some((a, b, t0, t1)) = self.arr_sel
                    && ti >= t0 && ti <= t1 {
                        let part = Rect::from_min_max(pos2(b2x(a).max(r.left()), r.top()), pos2(b2x(b).min(r.right()), r.bottom()));
                        if part.width() > 0.0 {
                            let c = arr_sel_col();
                            lp.rect_filled(part, 0.0, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 110));
                        }
                    }
                // a hairline edge in the clip's colour
                let edge = if crate::theme::is_dark() { shade(head_c, 0.8) } else { shade(head_c, 0.62) };
                lp.rect_stroke(r, rad, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
                let vis = r.intersect(lanes_rect).intersect(timeline);
                if vis.width() <= 0.0 || vis.height() <= 0.0 {
                    continue;
                }
                let uid = self.song.tracks[ti].uid;
                let resp = ui.interact(vis, Id::new(("arrclip", uid, ci)), Sense::CLICK | Sense::DRAG);
                let edge = Rect::from_min_max(pos2(r.right() - 5.0, r.top()), r.max).intersect(vis);
                let eresp = ui.interact(edge, Id::new(("arredge", uid, ci)), Sense::DRAG);
                // over the clip's title strip an open hand (it moves the clip), a closed one while
                // it is dragged - as in the original; over its body the arrow (the edge, below,
                // shows the resize arrows)
                if resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                } else if resp.hovered() && ui.input(|i| i.pointer.hover_pos()).is_some_and(|pp| hr.contains(pp)) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                if eresp.hovered() || eresp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                // a drag begun in the clip's body (below its title) selects time, as across empty
                // lanes - the title moves the clip (#796); a drag by the title of a clip inside the
                // time selection carries the whole selection (#797)
                let press = ui.input(|i| i.pointer.press_origin());
                let on_title = press.is_some_and(|p| hr.contains(p));
                let (c_start, c_len) = (self.song.tracks[ti].arrangement[ci].start, self.song.tracks[ti].arrangement[ci].len);
                let in_range = self.arr_sel.is_some_and(|(a, b, t0, t1)| b - a > 1e-9 && ti >= t0 && ti <= t1 && c_start < b - 1e-9 && c_start + c_len > a + 1e-9);
                let body_drag = resp.drag_started() && !on_title;
                let range_drag = resp.drag_started() && on_title && in_range && self.song.tracks[ti].frozen.is_none();
                if body_drag {
                    let x = snap(x2b(press.map_or(r.left(), |p| p.x))).max(0.0);
                    self.sel.set_track(tr);
                    self.sel.set_clip(None);
                    self.sel.multi_mut().clear();
                    self.drag = Some(Drag::TimeSel { beat: x, track: ti });
                    self.arr_sel = Some((x, x, ti, ti));
                }
                if range_drag {
                    let copy = ui.input(|i| i.modifiers.alt || i.modifiers.ctrl);
                    self.drag = Some(Drag::RangeMove { beat: press.map_or(pointer_beat, |p| x2b(p.x)), track: ti, copy });
                }
                // Ctrl+click: multi-clip editing - this clip joins (or leaves) the picked ones,
                // the one clicked in focus; a plain click picks it alone
                let ctrl = ui.input(|i| i.modifiers.command);
                // (a click on a clip ends a time selection: Delete then takes the clip, not the
                // time once selected; so do dragging it by its title, its edge or its fade - #1269)
                if resp.clicked() {
                    self.arr_sel = None;
                }
                if resp.clicked() && ctrl {
                    if self.sel.multi().contains(&(ti, ci)) && self.sel.clip() != Some(ClipSel::Arr(ti, ci)) {
                        self.sel.multi_mut().retain(|x| *x != (ti, ci));
                    } else {
                        if let Some(ClipSel::Arr(a, b)) = self.sel.clip()
                            && !self.sel.multi().contains(&(a, b)) {
                                self.sel.multi_mut().push((a, b));
                            }
                        if !self.sel.multi().contains(&(ti, ci)) {
                            self.sel.multi_mut().push((ti, ci));
                        }
                        self.sel.set_clip(Some(ClipSel::Arr(ti, ci)));
                        self.sel.set_track(tr);
                        self.detail = DetailMode::Clip;
                        self.sel.notes_mut().clear();
                    }
                } else if resp.clicked() || (resp.drag_started() && !body_drag && !range_drag) {
                    self.arr_sel = None;
                    // (a drag of one of the picked clips moves them all; a click picks it alone:
                    // Delete took the others too - #1474)
                    if resp.clicked() || !self.sel.multi().contains(&(ti, ci)) {
                        self.sel.multi_mut().clear();
                    }
                    self.sel.set_clip(Some(ClipSel::Arr(ti, ci)));
                    self.sel.set_track(tr);
                    self.detail = DetailMode::Clip;
                    self.sel.notes_mut().clear();
                }
                if resp.double_clicked() {
                    self.show_detail = true;
                }
                if resp.drag_started() && !body_drag && !range_drag
                    && self.song.tracks[ti].frozen.is_none() {
                        // Alt or Ctrl as the drag begins: duplicate - a copy stays behind and the
                        // dragged one moves
                        let copy = ui.input(|i| i.modifiers.alt || i.modifiers.ctrl);
                        if copy {
                            let mut dup = self.song.tracks[ti].arrangement[ci].clone();
                            // (the copy left behind is a clip of its own; the dragged one keeps
                            // its id and its selection)
                            dup.clip.id = crate::model::new_clip_id();
                            self.song.tracks[ti].arrangement.push(dup);
                            self.sel.multi_mut().clear();
                            self.changed();
                        }
                        self.drag = Some(Drag::ArrMove { track: ti, idx: ci, grab: press_beat - self.song.tracks[ti].arrangement[ci].start, copy, clip: self.song.tracks[ti].arrangement[ci].clip.id });
                        let (s0, l0) = (self.song.tracks[ti].arrangement[ci].start, self.song.tracks[ti].arrangement[ci].len);
                        self.record_clip_automation(ti, s0, l0);
                        // (and under the other clips picked with it, on their own tracks - #723)
                        for (t, id) in self.arr_group_of(ti, ci, copy) {
                            if let Some((s, l)) = self.arr_clip_by_id(t, id).map(|a| (a.start, a.len)) {
                                self.record_more_clip_automation(t, s, l);
                            }
                        }
                    }
                if eresp.drag_started() {
                    self.arr_sel = None;
                    self.sel.set_clip(Some(ClipSel::Arr(ti, ci)));
                    // (and its track, as a click on it: Paste went to the one picked before - #1725)
                    self.sel.set_track(tr);
                    if self.song.tracks[ti].frozen.is_none() {
                        self.drag = Some(Drag::ArrResize { track: ti, idx: ci, clip: self.song.tracks[ti].arrangement[ci].clip.id });
                    }
                }
                // audio clips: fades, drawn as lines from the bottom corners up to where the
                // fade ends, with a small handle at the top of each that drags the fade
                if self.song.tracks[ti].arrangement[ci].clip.is_audio() {
                    let ((fi, fo), (lv_in, lv_out)) = self.song.tracks[ti].arrangement[ci].fades();
                    let body_top = r.top() + 15.0;
                    // (a piece cut out of a fade starts or ends part-way up)
                    let (y_in, y_out) = (r.bottom() - lv_in as f32 * (r.bottom() - body_top), r.bottom() - lv_out as f32 * (r.bottom() - body_top));
                    let fp = lp.with_clip_rect(r.intersect(lanes_rect).intersect(timeline));
                    let line_col = Color32::from_rgba_unmultiplied(255, 255, 255, 190);
                    // a fade longer than its piece (cut out of a longer fade) is drawn, and its
                    // handle placed, inside the clip: up to the level it reaches at the far end
                    let (a_start, a_len) = (self.song.tracks[ti].arrangement[ci].start, self.song.tracks[ti].arrangement[ci].len);
                    let (fi_in, fo_in) = (fi.min(a_len), fo.min(a_len));
                    let level_y = |lv: f64, f: f64, shown: f64| {
                        let reached = if f > 1e-9 { lv + (1.0 - lv) * shown / f } else { 1.0 };
                        r.bottom() - reached as f32 * (r.bottom() - body_top)
                    };
                    let (yi_end, yo_end) = (level_y(lv_in, fi, fi_in), level_y(lv_out, fo, fo_in));
                    let xi = b2x(a_start + fi_in);
                    let xo = b2x(a_start + a_len - fo_in);
                    if fi > 1e-9 {
                        fp.add(egui::Shape::convex_polygon(vec![pos2(r.left(), body_top), pos2(xi, body_top), pos2(xi, yi_end), pos2(r.left(), y_in)], Color32::from_black_alpha(70), Stroke::NONE));
                        fp.line_segment([pos2(r.left(), y_in), pos2(xi, yi_end)], Stroke::new(1.2, line_col));
                    }
                    if fo > 1e-9 {
                        fp.add(egui::Shape::convex_polygon(vec![pos2(xo, body_top), pos2(r.right(), body_top), pos2(r.right(), y_out), pos2(xo, yo_end)], Color32::from_black_alpha(70), Stroke::NONE));
                        fp.line_segment([pos2(xo, yo_end), pos2(r.right(), y_out)], Stroke::new(1.2, line_col));
                    }
                    let show = resp.hovered() || selected || fi > 1e-9 || fo > 1e-9 || matches!(self.drag, Some(Drag::Fade { track, idx, .. }) if track == ti && idx == ci);
                    // (none on a frozen track: its render can't be edited - #620)
                    let fades_editable = self.song.tracks[ti].frozen.is_none();
                    for (out, hx) in [(false, xi.max(r.left() + 3.0).min(r.right() - 3.0)), (true, xo.min(r.right() - 3.0).max(r.left() + 3.0))].into_iter().filter(|_| fades_editable) {
                        let hrr = Rect::from_center_size(pos2(hx, body_top + 3.0), vec2(9.0, 9.0));
                        let hresp = ui.interact(hrr.intersect(vis), Id::new(("fade", uid, ci, out)), Sense::DRAG);
                        if show || hresp.hovered() {
                            let hot = hresp.hovered() || hresp.dragged();
                            fp.rect_filled(Rect::from_center_size(hrr.center(), vec2(6.0, 6.0)), 1.0, if hot { crate::theme::g(255) } else { line_col });
                        }
                        if hresp.hovered() || hresp.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        if hresp.drag_started() {
                            self.arr_sel = None;
                            self.sel.set_clip(Some(ClipSel::Arr(ti, ci)));
                            self.sel.set_track(tr);
                            self.drag = Some(Drag::Fade { track: ti, idx: ci, out, press: Some(hresp.interact_pointer_pos().map_or(hx, |p| p.x)), clip: self.song.tracks[ti].arrangement[ci].clip.id });
                        }
                        self.hint(&hresp, if out { "Fade Out" } else { "Fade In" }, "Drag sideways to set how long the clip fades in or out. Create Fades in the clip's menu adds short fades at both ends.");
                    }
                }
                if resp.secondary_clicked() {
                    // (a right-click on a clip that isn't among the Ctrl-picked ones picks it
                    // alone, as a left click does: its menu's Delete or Cut took the others
                    // too - #670)
                    if !self.sel.multi().contains(&(ti, ci)) {
                        self.sel.multi_mut().clear();
                    }
                    // (one outside the time selection ends it: its menu's Delete takes the clip;
                    // one inside keeps it, and Delete takes the selection - #798)
                    if !in_range {
                        self.arr_sel = None;
                    }
                    self.sel.set_clip(Some(ClipSel::Arr(ti, ci)));
                    self.sel.set_track(tr);
                    self.sel.notes_mut().clear();
                }
                egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
                    use crate::menus::ctx_item;
                    let pick = |app: &mut App| {
                        app.sel.set_clip(Some(ClipSel::Arr(ti, ci)));
                        app.sel.notes_mut().clear();
                        app.detail = DetailMode::Clip;
                    };
                    if ctx_item(ui, "Cut", &crate::commands::keys("edit.cut"), true) {
                        pick(self);
                        self.copy(true);
                    }
                    if ctx_item(ui, "Copy", &crate::commands::keys("edit.copy"), true) {
                        pick(self);
                        self.copy(false);
                    }
                    if ctx_item(ui, "Duplicate", &crate::commands::keys("edit.duplicate"), true) {
                        pick(self);
                        self.duplicate_selected();
                    }
                    if ctx_item(ui, "Delete", &crate::commands::keys("edit.delete"), true) {
                        pick(self);
                        self.delete_selection();
                    }
                    ui.separator();
                    if ctx_item(ui, "Rename", &crate::commands::keys("edit.rename"), true) {
                        let name = self.song.tracks[ti].arrangement.get(ci).map(|a| a.clip.name.clone()).unwrap_or_default();
                        self.renaming = Some((Rename::Clip(ClipSel::Arr(ti, ci)), name));
                    }
                    if ctx_item(ui, "Edit Info Text", "", true) {
                        let info = self.song.tracks[ti].arrangement.get(ci).map(|a| a.clip.info.clone()).unwrap_or_default();
                        self.renaming = Some((Rename::ClipInfo(ClipSel::Arr(ti, ci)), info));
                    }
                    let is_audio = self.song.tracks[ti].arrangement.get(ci).is_some_and(|a| a.clip.is_audio());
                    if ctx_item(ui, "Create Fade", &crate::commands::keys("create.fade"), is_audio) {
                        // short fades at both ends, so the clip starts and stops without clicks
                        self.sel.set_clip(Some(ClipSel::Arr(ti, ci)));
                        self.create_fade();
                    }
                    ui.separator();
                    if ctx_item(ui, "Loop Selection", &crate::commands::keys("edit.loop_selection"), true)
                        && let Some(a) = self.song.tracks[ti].arrangement.get(ci) {
                            self.song.loop_start = a.start;
                            self.song.loop_len = a.len;
                            self.song.loop_on = true;
                            self.changed();
                        }
                    if ctx_item(ui, "Select Clip Time", "", true)
                        && let Some(a) = self.song.tracks[ti].arrangement.get(ci) {
                            self.arr_sel = Some((a.start, a.start + a.len, ti, ti));
                        }
                    let cur = self.song.tracks[ti].arrangement.get(ci).map(|a| a.clip.color).unwrap_or([0; 3]);
                    ui.separator();
                    if let Some(c) = crate::session::color_grid(ui, cur) {
                        if let Some(a) = self.song.tracks[ti].arrangement.get_mut(ci) {
                            a.clip.color = c;
                        }
                        self.changed();
                    }
                });
            }
        }

        // clip dragging
        // (a dragged clip is followed by its id: deleted, cut or moved by something else during
        // the drag, the drag ends - it never takes over the clip now in its old place)
        // (a fade or resize drag too - #621)
        if let Some(Drag::ArrMove { track, idx, clip, .. } | Drag::ArrResize { track, idx, clip } | Drag::Fade { track, idx, clip, .. }) = self.drag.as_mut() {
            let here = self.song.tracks.get(*track).and_then(|t| t.arrangement.get(*idx)).is_some_and(|a| a.clip.id == *clip);
            if !here {
                match self.song.tracks.iter().enumerate().find_map(|(ti, t)| t.arrangement.iter().position(|a| a.clip.id == *clip).map(|ci| (ti, ci))) {
                    Some((ti, ci)) => (*track, *idx) = (ti, ci),
                    None => self.drag = None,
                }
            }
        }
        if let Some(d) = self.drag.clone() {
            let down = ui.input(|i| i.pointer.primary_down());
            match d {
                Drag::ArrMove { track, idx, grab, copy, .. } if down => {
                    let mut ns = snap(pointer_beat - grab).max(0.0);
                    // the other clips picked with this one (Ctrl+click) move with it, by the same
                    // time, each on its own lane; a group stays on its lanes
                    let group = self.arr_group_of(track, idx, copy);
                    if !group.is_empty()
                        && let Some(old) = self.song.tracks.get(track).and_then(|t| t.arrangement.get(idx)).map(|a| a.start) {
                            // (none goes before the song's start: the earliest stops at 0)
                            let earliest = group.iter().filter_map(|&(t, id)| self.arr_clip_by_id(t, id).map(|a| a.start)).fold(old, f64::min);
                            ns = ns.max(old - earliest);
                            let d = ns - old;
                            if d.abs() > 1e-9 {
                                for &(t, id) in &group {
                                    if let Some(a) = self.song.tracks.get_mut(t).and_then(|tr| tr.arrangement.iter_mut().find(|a| a.clip.id == id)) {
                                        a.start += d;
                                    }
                                }
                                // their automation moves with them on their own tracks (the
                                // grabbed clip's track below), Lock Envelopes off - only the
                                // grabbed clip's moved (#723)
                                if !self.lock_envelopes && !copy {
                                    let mut others: Vec<usize> = group.iter().map(|g| g.0).filter(|&t| t != track).collect();
                                    others.sort_unstable();
                                    others.dedup();
                                    for t in others {
                                        self.move_clip_automation(t, d);
                                    }
                                }
                            }
                        }
                    // move to another lane of the same kind
                    let mut dst = track;
                    if let Some(p) = hover.filter(|_| group.is_empty()) {
                        for (tr, kind, ly, h) in &lanes {
                            if let TrackRef::Track(o) = tr
                                && *kind == LaneKind::Clips && p.y >= *ly && p.y < ly + h && self.song.tracks[*o].kind == self.song.tracks[track].kind
                                    // (not onto a group lane, which shows only its members'
                                    // clips, nor a frozen track, whose clips Unfreeze replaces)
                                    && !self.song.tracks[*o].is_group && self.song.tracks[*o].frozen.is_none() {
                                    dst = *o;
                                }
                        }
                    }
                    if idx < self.song.tracks[track].arrangement.len() {
                        if dst != track {
                            self.put_back_clip_automation();
                            let mut ac = self.song.tracks[track].arrangement.remove(idx);
                            self.sel.arr_clip_removed(track, idx);
                            ac.start = ns;
                            self.song.tracks[dst].arrangement.push(ac);
                            let ni = self.song.tracks[dst].arrangement.len() - 1;
                            self.drag = Some(Drag::ArrMove { track: dst, idx: ni, grab, copy, clip: self.song.tracks[dst].arrangement[ni].clip.id });
                            self.sel.set_clip(Some(ClipSel::Arr(dst, ni)));
                            self.sel.set_track(TrackRef::Track(dst));
                            if dst == self.arr_move_from.0 && !self.lock_envelopes && !copy {
                                self.move_clip_automation(dst, ns - self.arr_move_from.1);
                            }
                            self.changed();
                        } else if (self.song.tracks[track].arrangement[idx].start - ns).abs() > 1e-9 {
                            let (old, len) = (self.song.tracks[track].arrangement[idx].start, self.song.tracks[track].arrangement[idx].len);
                            self.song.tracks[track].arrangement[idx].start = ns;
                            if !self.lock_envelopes && !copy {
                                // the automation under the clip when the drag began moves with it
                                // (Lock Envelopes off) - not points it passes over on the way
                                let _ = len;
                                self.move_clip_automation(track, ns - old);
                            }
                            self.changed();
                        }
                    }
                }
                Drag::Fade { track, idx, out, press, clip } if down => {
                    // (until the handle really moves nothing changes: a cut piece's fade keeps
                    // the level it carries from the cut)
                    let moved = match press {
                        None => true,
                        Some(px) => hover.is_some_and(|p| (p.x - px).abs() >= 2.0),
                    };
                    if moved && press.is_some() {
                        self.drag = Some(Drag::Fade { track, idx, out, press: None, clip });
                    }
                    if let Some(ac) = self.song.tracks.get_mut(track).and_then(|t| t.arrangement.get_mut(idx)).filter(|_| moved) {
                        // (each fade stays within the clip. A fade still longer than its piece - cut
                        // out of a longer one - doesn't block the other: it gives way to it,
                        // keeping the level it starts from or ends at)
                        let len = ac.len;
                        let room = |other: f64| if other >= len - 1e-9 { len } else { (len - other).max(0.0) };
                        if out {
                            let nv = (ac.start + len - pointer_beat).clamp(0.0, room(ac.fade_in));
                            if (ac.fade_out - nv).abs() > 1e-9 {
                                ac.fade_out = nv;
                                // (dragged by hand: a plain fade down to silence)
                                ac.fade_out_to = 0.0;
                                ac.fade_in = ac.fade_in.min(len - nv);
                                self.changed();
                            }
                        } else {
                            let nv = (pointer_beat - ac.start).clamp(0.0, room(ac.fade_out));
                            if (ac.fade_in - nv).abs() > 1e-9 {
                                ac.fade_in = nv;
                                ac.fade_in_from = 0.0;
                                ac.fade_out = ac.fade_out.min(len - nv);
                                self.changed();
                            }
                        }
                    }
                }
                Drag::Fade { .. } => self.drag = None,
                Drag::ArrResize { track, idx, clip } if down => {
                    if let Some(ac) = self.song.tracks.get_mut(track).and_then(|t| t.arrangement.get_mut(idx))
                        && let Some(to) = crate::widgets::grabbed(ui, Id::new(("arr_edge_grab", clip)), ac.start + ac.len, x2b) {
                        let ne = snap(to).max(ac.start + grid.min(1.0));
                        let nl = ne - ac.start;
                        if (ac.len - nl).abs() > 1e-9 {
                            ac.len = nl;
                            if !ac.clip.looping && ac.clip.audio.is_none() {
                                // (its play begins at its Start marker - without it the last
                                // beats were silent, #1465 - and a split's right piece part-way
                                // in: its clip runs on from there - #617)
                                let from = crate::model::clip_start(&ac.clip) + ac.offset;
                                crate::model::set_clip_len(&mut ac.clip, from + nl);
                            }
                            self.changed();
                        }
                    }
                }
                Drag::LocatorMove { idx, grab } if down => {
                    let nb = snap(pointer_beat - grab).max(0.0);
                    if let Some(l) = self.song.locators.get_mut(idx)
                        && (l.beat - nb).abs() > 1e-9 {
                            l.beat = nb;
                            self.changed();
                        }
                }
                Drag::LocatorMove { idx, .. } => {
                    // keep the locators in order, and the moved one selected
                    if let Some(moved) = self.song.locators.get(idx).cloned() {
                        self.song.locators.sort_by(|a, b| a.beat.total_cmp(&b.beat));
                        self.sel_locator = self.song.locators.iter().position(|l| l.beat == moved.beat && l.name == moved.name);
                    }
                    self.drag = None;
                }
                Drag::LoopMove { grab } if down => {
                    // (each only when it moved: held still, or moved by less than a grid step,
                    // it made an undo step and took Redo away - #1166)
                    if crate::model::moved(&mut self.song.loop_start, snap(pointer_beat - grab).max(0.0)) {
                        self.changed();
                    }
                }
                Drag::LoopStart if down => {
                    let end = self.song.loop_start + self.song.loop_len;
                    // (`min`/`max`, not `clamp`: a loop shorter than a grid step can't panic)
                    let most = if snap_on { lines.apart(end, false) } else { end - grid.min(end) };
                    if let Some(to) = crate::widgets::grabbed(ui, Id::new("arr_loop_s_grab"), self.song.loop_start, x2b) {
                        let ns = snap(to).min(most).max(0.0);
                        if crate::model::moved(&mut self.song.loop_start, ns) {
                            self.song.loop_len = end - ns;
                            self.changed();
                        }
                    }
                }
                Drag::LoopEnd if down => {
                    let least = if snap_on { lines.apart(self.song.loop_start, true) } else { self.song.loop_start + grid };
                    let end = self.song.loop_start + self.song.loop_len;
                    if let Some(to) = crate::widgets::grabbed(ui, Id::new("arr_loop_e_grab"), end, x2b) {
                        let len = snap(to).max(least) - self.song.loop_start;
                        if crate::model::moved(&mut self.song.loop_len, len) {
                            self.changed();
                        }
                    }
                }
                Drag::AutoPoint { tr, li, idx, area } if down => {
                    if let Some(p) = hover {
                        let value = ((area.bottom() - AUTO_PAD - p.y) / (area.height() - AUTO_PAD * 2.0)).clamp(0.0, 1.0);
                        if let Some(lane) = self.song.track_mut(tr).and_then(|t| t.auto.get_mut(li))
                            && idx < lane.points.len() {
                                // keep the order: a point may slide between its neighbours but not past them
                                let lo = if idx > 0 { lane.points[idx - 1].beat } else { 0.0 };
                                let hi = if idx + 1 < lane.points.len() { lane.points[idx + 1].beat } else { f64::INFINITY };
                                // (`max`/`min`, not `clamp`: points out of order can't panic)
                                let nb = snap(pointer_beat).max(0.0).max(lo).min(hi.max(lo));
                                if (lane.points[idx].beat - nb).abs() > 1e-9 || (lane.points[idx].value - value).abs() > 1e-6 {
                                    lane.points[idx].beat = nb;
                                    lane.points[idx].value = value;
                                    self.changed();
                                }
                            }
                    }
                }
                Drag::RangeMove { beat, track, copy } => {
                    // by the grid's steps in time (none before the song's start), and by whole
                    // lanes up or down: the clip lanes in the order shown
                    if let Some((a, b, t0, t1)) = self.arr_sel {
                        // (its start from the line nearest it to the one nearest where it is
                        // taken: lines aren't evenly spaced past a signature change - #1282)
                        let d = (snap(a + pointer_beat - beat) - snap(a)).max(-a);
                        let order: Vec<(usize, f32, f32)> = lanes
                            .iter()
                            .filter_map(|(tr, kind, ly, h)| match (tr, kind) {
                                (TrackRef::Track(o), LaneKind::Clips) => Some((*o, *ly, *h)),
                                _ => None,
                            })
                            .collect();
                        let from = order.iter().position(|l| l.0 == track);
                        let to = order.iter().position(|l| pointer_y >= l.1 && pointer_y < l.1 + l.2).or(from);
                        let dt = match (from, to) {
                            (Some(f), Some(t)) => t as i64 - f as i64,
                            _ => 0,
                        };
                        if down {
                            // where it will land: the selection's outline, moved
                            let lp = ui.painter().with_clip_rect(lanes_rect);
                            let c = arr_sel_col();
                            for (k, &(o, _, _)) in order.iter().enumerate() {
                                let dest = k as i64 + dt;
                                if o < t0 || o > t1 || dest < 0 {
                                    continue;
                                }
                                if let Some(&(_, dy, dh)) = order.get(dest as usize) {
                                    let rr = Rect::from_min_max(pos2(b2x(a + d), dy), pos2(b2x(b + d), dy + dh - 1.0));
                                    lp.rect_filled(rr, 0.0, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 70));
                                    lp.rect_stroke(rr, 0.0, Stroke::new(1.5, c), egui::StrokeKind::Inside);
                                }
                            }
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        } else {
                            self.drag = None;
                            if d.abs() > 1e-9 || dt != 0 {
                                self.move_arr_range(d, dt, copy);
                            }
                        }
                    } else {
                        self.drag = None;
                    }
                }
                Drag::TimeSel { beat, track } if down => {
                    let x = snap(pointer_beat).max(0.0);
                    // the track whose lanes the pointer is on, its automation's and takes' too; above the
                    // first the first, below the last the last (there it was the track it began on alone)
                    let mut own = lanes.iter().filter_map(|(tr, kind, ly, _)| match (tr, kind) {
                        (TrackRef::Track(o), LaneKind::Clips) => Some((*o, *ly)),
                        _ => None,
                    });
                    let first = own.next();
                    let over = first.into_iter().chain(own.take_while(|(_, ly)| pointer_y >= *ly)).last().map_or(track, |(o, _)| o);
                    let (a, b) = (beat.min(x), beat.max(x));
                    let sel = Some((a, b, track.min(over), track.max(over)));
                    if self.arr_sel != sel {
                        self.arr_sel = sel;
                        self.start_marker = a;
                        self.status = format!("Time selection: {} to {}", crate::widgets::fmt_pos(&self.song, a), crate::widgets::fmt_pos(&self.song, b));
                    }
                }
                Drag::TimeSel { .. } => {
                    // a drag that never moved selects nothing
                    if self.arr_sel.is_some_and(|(a, b, _, _)| (b - a).abs() < 1e-9) {
                        self.arr_sel = None;
                    } else if let Some((a, _, _, _)) = self.arr_sel {
                        // (the song, playing elsewhere, jumped to the selection - #1614)
                        self.move_insert_marker(a);
                    }
                    self.drag = None;
                }
                Drag::ArrMove { track, idx, copy: false, clip, .. } => {
                    // the clip let go takes the place it landed on, as a paste does: what lay
                    // under it is cut away, so no two clips play over each other on one lane -
                    // and so does each clip moved with it, all of them staying picked
                    let group = self.arr_group_of(track, idx, false);
                    self.land_arr_clip(track, idx, clip);
                    for &(t, id) in &group {
                        if let Some(i) = self.song.tracks.get(t).and_then(|tr| tr.arrangement.iter().position(|a| a.clip.id == id)) {
                            self.land_arr_clip(t, i, id);
                        }
                    }
                    if !group.is_empty() {
                        let ids: Vec<(usize, u64)> = group.iter().copied().chain(std::iter::once((track, clip))).collect();
                        let picked: Vec<(usize, usize)> = ids.iter().filter_map(|&(t, id)| self.song.tracks.get(t).and_then(|tr| tr.arrangement.iter().position(|a| a.clip.id == id)).map(|i| (t, i))).collect();
                        if let Some(&(t, i)) = picked.last() {
                            self.sel.set_clip(Some(ClipSel::Arr(t, i)));
                        }
                        self.sel.set_multi(picked);
                    }
                    self.drag = None;
                }
                Drag::ArrMove { track, idx, copy: true, clip, .. } => {
                    // a copying drag let go where it began: no second clip on top of the first
                    let mut began = false;
                    if let Some((at, len)) = self.song.tracks.get(track).and_then(|t| t.arrangement.get(idx)).map(|a| (a.start, a.len)) {
                        let t = &mut self.song.tracks[track];
                        if let Some(j) = (0..t.arrangement.len()).rev().find(|&j| j != idx && (t.arrangement[j].start - at).abs() < 1e-9 && (t.arrangement[j].len - len).abs() < 1e-9) {
                            t.arrangement.remove(j);
                            self.sel.set_clip(Some(ClipSel::Arr(track, if j < idx { idx - 1 } else { idx })));
                            self.changed();
                            began = true;
                        }
                    }
                    // let go elsewhere: the copy takes the place it landed on, as a paste (#538)
                    if !began {
                        self.land_arr_clip(track, idx, clip);
                    }
                    self.drag = None;
                }
                Drag::ArrResize { track, idx, clip } => {
                    // made longer over the next clip: it takes the place it now covers, as a
                    // moved clip does (both played over each other - #924)
                    self.land_arr_clip(track, idx, clip);
                    self.drag = None;
                }
                Drag::LoopMove { .. } | Drag::LoopStart | Drag::LoopEnd | Drag::AutoPoint { .. } => self.drag = None,
                _ => {}
            }
        }

        // arrangement overview: a miniature of the whole song above the ruler, like the original
        let ov = Rect::from_min_max(pos2(lanes_left, area.top()), pos2(lanes_right, area.top() + OVERVIEW_H));
        painter.rect_filled(ov, 0.0, crate::theme::g(56));
        let ov_end = self.song.arrangement_end().max(bar * 4.0);
        let ov_k = (ov.width() - 8.0) / ov_end as f32;
        let ov_h = (ov.height() - 6.0).max(6.0);
        let span = (lanes_end - lanes_top).max(1.0);
        let op = painter.with_clip_rect(ov);
        for (tr, kind, ly, h) in &lanes {
            let TrackRef::Track(ti) = *tr else { continue };
            if *kind != LaneKind::Clips {
                continue;
            }
            let y0 = ov.top() + 3.0 + ((ly - lanes_top) / span * ov_h).max(0.0);
            let y1 = ov.top() + 3.0 + ((ly - lanes_top + h - 2.0) / span * ov_h).max(0.0);
            for ac in &self.song.tracks[ti].arrangement {
                let x0 = ov.left() + 4.0 + ac.start as f32 * ov_k;
                let x1 = ov.left() + 4.0 + (ac.start + ac.len) as f32 * ov_k;
                if x1 < ov.left() || x0 > ov.right() {
                    continue;
                }
                op.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1.max(x0 + 1.0), y1.max(y0 + 1.0))), crate::theme::rr(1.0), rgb(ac.clip.color));
            }
        }
        let ovp = ov.left() + 4.0 + self.rv.beat as f32 * ov_k;
        op.line_segment([pos2(ovp, ov.top()), pos2(ovp, ov.bottom())], Stroke::new(1.0, if self.rv.playing { crate::theme::g(255) } else { DIM() }));
        // as on the original: the whole song in miniature with an outline round the part in view;
        // it is a zoom hot spot (a magnifier pointer, hidden while held): drag sideways to scroll,
        // down to zoom in and up to zoom out around the point grabbed; double-click shows the
        // whole song
        let vis_beats = ((lanes_right - lanes_left) / self.arr_zoom.max(0.01)) as f64;
        let vx0 = (ov.left() + 4.0 + self.arr_scroll * ov_k).max(ov.left() + 1.0);
        let vx1 = (ov.left() + 4.0 + (self.arr_scroll as f64 + vis_beats) as f32 * ov_k).min(ov.right() - 1.0);
        op.rect_stroke(ov.shrink(1.0), crate::theme::rr(3.0), Stroke::new(1.0, crate::theme::g(80)), egui::StrokeKind::Inside);
        if vx1 > vx0 {
            op.rect_stroke(Rect::from_min_max(pos2(vx0, ov.top() + 1.5), pos2(vx1.max(vx0 + 4.0), ov.bottom() - 1.5)), crate::theme::rr(2.0), Stroke::new(2.0, crate::theme::g(150)), egui::StrokeKind::Inside);
        }
        let oresp = ui.interact(ov, Id::new("arr_overview"), Sense::CLICK | Sense::DRAG);
        if oresp.drag_started()
            && let Some(p) = oresp.interact_pointer_pos() {
                ui.ctx().data_mut(|d| d.insert_temp(Id::new("ov_grab"), (p, self.arr_scroll, self.arr_zoom)));
            }
        if oresp.dragged() {
            let grab: Option<(egui::Pos2, f32, f32)> = ui.ctx().data(|d| d.get_temp(Id::new("ov_grab")));
            if let (Some((p0, s0, z0)), Some(now)) = (grab, oresp.interact_pointer_pos()) {
                // zoom around the song position that was in the middle of the view
                let nz = (z0 * 2f32.powf((now.y - p0.y) / 18.0)).clamp(1.5, 400.0);
                let w = lanes_right - lanes_left;
                let centre = s0 + w * 0.5 / z0;
                // sideways: the outline follows the pointer across the miniature
                let shifted = centre + (now.x - p0.x) / ov_k.max(1e-6);
                self.arr_zoom = nz;
                self.arr_scroll = (shifted - w * 0.5 / nz).max(0.0);
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        } else if let Some(hp) = oresp.hover_pos() {
            crate::widgets::magnifier_cursor(ui.ctx(), hp);
        }
        if oresp.double_clicked() {
            self.zoom_to_song = true;
        }
        self.hint(&oresp, "Arrangement Overview", "The whole song in miniature; the outline shows the part in view. Drag sideways to scroll, down to zoom in and up to zoom out; double-click to see the whole song. Ctrl+wheel zooms too.");

        // like the original, top to bottom: the beat ruler (bar numbers), the loop brace, then
        // the locators
        let ruler = Rect::from_min_max(pos2(lanes_left, ov.bottom()), pos2(lanes_right, ov.bottom() + RULER_H));
        let loop_r = Rect::from_min_max(pos2(lanes_left, ruler.bottom()), pos2(lanes_right, ruler.bottom() + LOOP_H));
        let loc_r = Rect::from_min_max(pos2(lanes_left, loop_r.bottom()), pos2(lanes_right, lanes_top));
        painter.rect_filled(ruler, 0.0, PANEL());
        painter.rect_filled(loop_r, 0.0, crate::theme::g(38));
        painter.rect_filled(loc_r, 0.0, crate::theme::g(34));
        painter.line_segment([pos2(lanes_left, loc_r.bottom() - 0.5), pos2(lanes_right, loc_r.bottom() - 0.5)], Stroke::new(1.0, crate::theme::g(24)));
        let rp = painter.with_clip_rect(Rect::from_min_max(ruler.min, loc_r.max));
        // dotted beat lines and solid bar lines across the ruler, like the original
        let beat_step = if zoom >= 9.0 { 1.0 } else { f64::INFINITY };
        let (_, mut bb, _) = self.song.bar_info(x2b(lanes_left).max(0.0));
        let mut guard = 0;
        while b2x(bb) < lanes_right && guard < 20000 {
            let x = b2x(bb);
            let (_, bs, bl) = self.song.bar_info(bb + 1e-7);
            let is_bar = (bs - bb).abs() < 1e-6;
            rp.line_segment(
                [pos2(x, ruler.top() + 3.0), pos2(x, ruler.bottom())],
                Stroke::new(1.0, if is_bar { crate::theme::g(72) } else { crate::theme::g(56) }),
            );
            // zoomed in: every beat; zoomed out: every bar (time signature changes included)
            bb = (bb + beat_step).min(bs + bl);
            guard += 1;
        }
        let label_every = {
            let mut e = 1.0;
            while (e * bar) as f32 * zoom < 36.0 {
                e *= 2.0;
            }
            e
        };
        // bar numbers follow the time signature changes
        let every = label_every.max(1.0) as i64;
        let (_, mut b, _) = self.song.bar_info(x2b(lanes_left).max(0.0));
        let mut guard = 0;
        while b2x(b) < lanes_right && guard < 4000 {
            let (idx, start, len) = self.song.bar_info(b + 1e-7);
            if idx % every == 0 {
                let x = b2x(start);
                rp.line_segment([pos2(x, ruler.bottom() - 6.0), pos2(x, ruler.bottom())], Stroke::new(1.0, DIM()));
                rp.text(pos2(x + 3.0, ruler.center().y - 2.0), Align2::LEFT_CENTER, format!("{}", idx + 1), tiny(), TEXT());
            }
            b = start + len;
            guard += 1;
        }
        // the loop brace: an outlined bar while the loop is off, filled while on, with a hollow
        // ▷ at its start (Loop Start / Punch-In Point) and ◁ at its end (Loop End / Punch-Out
        // Point), each dragged on its own
        let lr = Rect::from_min_max(pos2(b2x(self.song.loop_start), loop_r.top() + 1.5), pos2(b2x(self.song.loop_start + self.song.loop_len), loop_r.bottom() - 1.5));
        let brace_col = if self.song.loop_on { shade(ACCENT(), 0.9) } else { crate::theme::g(150) };
        if self.song.loop_on {
            rp.rect_filled(lr, crate::theme::rr(2.0), brace_col);
        } else {
            rp.rect_stroke(lr, crate::theme::rr(2.0), Stroke::new(1.0, brace_col), egui::StrokeKind::Inside);
        }
        let ls_r = Rect::from_min_max(lr.min, pos2(lr.left() + 11.0, lr.bottom()));
        let le_r = Rect::from_min_max(pos2(lr.right() - 11.0, lr.top()), lr.max);
        let ls = ui.interact(ls_r.intersect(loop_r), Id::new("loop_s"), Sense::DRAG);
        let le = ui.interact(le_r.intersect(loop_r), Id::new("loop_e"), Sense::DRAG);
        let lresp = ui.interact(Rect::from_min_max(pos2(ls_r.right(), lr.top()), pos2(le_r.left().max(ls_r.right()), lr.bottom())).intersect(loop_r), Id::new("loopbrace"), Sense::CLICK | Sense::DRAG);
        let arrow_col = |hot: bool| if self.song.loop_on { if hot { crate::theme::g(255) } else { crate::theme::on_fill(brace_col) } } else if hot { crate::theme::g(255) } else { crate::theme::g(200) };
        let (cy, hh) = (lr.center().y, (lr.height() * 0.5 - 2.0).max(2.5));
        rp.add(egui::Shape::closed_line(vec![pos2(lr.left() + 2.5, cy - hh), pos2(lr.left() + 2.5 + hh * 1.6, cy), pos2(lr.left() + 2.5, cy + hh)], Stroke::new(1.2, arrow_col(ls.hovered() || ls.dragged()))));
        rp.add(egui::Shape::closed_line(vec![pos2(lr.right() - 2.5, cy - hh), pos2(lr.right() - 2.5 - hh * 1.6, cy), pos2(lr.right() - 2.5, cy + hh)], Stroke::new(1.2, arrow_col(le.hovered() || le.dragged()))));
        if ls.hovered() || le.hovered() || ls.dragged() || le.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        self.hint(&ls, "Loop Start / Punch-In Point", "Drag to move where the loop starts; with Punch-In on, recording starts here too.");
        self.hint(&le, "Loop End / Punch-Out Point", "Drag to move where the loop ends; with Punch-Out on, recording stops here too.");
        if lresp.drag_started() {
            self.drag = Some(Drag::LoopMove { grab: press_beat - self.song.loop_start });
        }
        if ls.drag_started() {
            self.drag = Some(Drag::LoopStart);
        }
        if le.drag_started() {
            self.drag = Some(Drag::LoopEnd);
        }
        if lresp.clicked() {
            self.song.loop_on = !self.song.loop_on;
            self.changed();
        }
        // right-clicking the loop brace: switch the loop, or start the song from there
        let brace_beat = lresp.interact_pointer_pos().map(|p| snap(x2b(p.x)).max(0.0));
        if let Some(b) = brace_beat.filter(|_| lresp.secondary_clicked()) {
            ui.ctx().data_mut(|d| d.insert_temp(Id::new("brace_at"), b));
        }
        egui::Popup::context_menu(&lresp).style(crate::menus::dark_menu).show(|ui| {
            if crate::menus::ctx_item(ui, "Loop", "", true) {
                self.song.loop_on = !self.song.loop_on;
                self.changed();
            }
            ui.separator();
            if crate::menus::ctx_item(ui, "Set Song Start Time Here", "", true) {
                let b = ui.ctx().data(|d| d.get_temp::<f64>(Id::new("brace_at"))).unwrap_or(self.song.loop_start);
                self.set_position(b);
            }
        });
        self.hint(&lresp, "Loop Brace", "Click to switch the loop on or off; drag it to move the loop, or its ends to resize it. Right-click to start the song from here.");
        // the beat ruler: click to place the play position; drag left/right to scroll and up/down
        // to zoom (down zooms in), around the point grabbed; double-click zooms to the selection
        let rresp = ui.interact(ruler, Id::new("ruler"), Sense::CLICK | Sense::DRAG);
        if rresp.clicked()
            && let Some(p) = rresp.interact_pointer_pos() {
                let b = snap(x2b(p.x)).max(0.0);
                if self.rv.playing {
                    // (as every other jump: the notes sounding at the new place are chased in)
                    self.engine.lock().locate(b);
                } else {
                    self.arr_sel = None;
                    self.set_position(b);
                }
            }
        // as on the original: a magnifier under the pointer, hidden while held; down zooms in and
        // up zooms out around the beat grabbed (about 2x per 18 pixels), left/right drags the
        // song along. Worked out from where the drag began, so it never jitters.
        if rresp.drag_started()
            && let Some(p) = rresp.interact_pointer_pos() {
                ui.ctx().data_mut(|d| d.insert_temp(Id::new("ruler_grab"), (x2b(p.x), p, self.arr_zoom)));
            }
        if rresp.dragged() {
            let grab: Option<(f64, egui::Pos2, f32)> = ui.ctx().data(|d| d.get_temp(Id::new("ruler_grab")));
            if let (Some((gb, p0, z0)), Some(now)) = (grab, rresp.interact_pointer_pos()) {
                let nz = (z0 * 2f32.powf((now.y - p0.y) / 18.0)).clamp(1.5, 400.0);
                self.arr_zoom = nz;
                self.arr_scroll = (gb as f32 - (now.x - lanes_left) / nz).max(0.0);
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        } else if let Some(hp) = rresp.hover_pos() {
            crate::widgets::magnifier_cursor(ui.ctx(), hp);
        }
        if rresp.double_clicked() {
            self.zoom_to_selection(lanes_right - lanes_left);
        }
        self.hint(&rresp, "Beat Ruler", "Click to set where playback starts. Drag left or right to scroll, down to zoom in and up to zoom out, around the point you grab. Double-click to zoom in to the time selection.");
        // the insert mark / start position: cyan, like the original's
        let sx = b2x(self.start_marker);
        if sx >= lanes_left && sx <= lanes_right {
            rp.add(egui::Shape::convex_polygon(vec![pos2(sx - 4.0, ruler.bottom() - 6.0), pos2(sx + 4.0, ruler.bottom() - 6.0), pos2(sx, ruler.bottom())], INSERT, Stroke::NONE));
        }
        if let Some((a, b, _, _)) = self.arr_sel {
            for x in [b2x(a), b2x(b)] {
                if x >= lanes_left && x <= lanes_right {
                    rp.add(egui::Shape::convex_polygon(vec![pos2(x - 3.0, ruler.bottom() - 5.0), pos2(x + 3.0, ruler.bottom() - 5.0), pos2(x, ruler.bottom())], INSERT, Stroke::NONE));
                }
            }
        }
        // the time ruler along the bottom
        self.time_ruler(ui, &painter, time_strip, lanes_left, lanes_right, &b2x, &x2b);
        // the grid size, large and grey at the lower right of the lanes (the original's "2/1")
        painter.text(pos2(lanes_right - 8.0, area.bottom() - 14.0), Align2::RIGHT_CENTER, grid_fraction(grid), egui::FontId::proportional(22.0), crate::theme::g(96));
        // under the headers: the waveform zoom, then Optimize Height (H) and Width (W)
        {
            let cy = time_strip.center().y;
            let wr = Rect::from_center_size(pos2(head_l + 12.0, cy), vec2(18.0, 15.0));
            let wresp = crate::craftpress::press_sense(ui, Id::new("arr_wavezoom_btn"), wr, "Waveform Zoom", Sense::CLICK);
            let wz = wave_zoom();
            painter.rect_filled(wr, crate::theme::rr(2.0), if wz != 1.0 { ACCENT() } else { crate::theme::g(60) });
            crate::icons::draw(&painter, wr.shrink(2.0), &crate::icons::BARS, if wz != 1.0 { crate::theme::btn_text(ACCENT()) } else { TEXT() });
            if wresp.clicked() {
                set_wave_zoom(1.0);
            }
            self.hint(&wresp, "Waveform Zoom", "Click to set the audio clips' waveform height back to normal.");
            let fr = Rect::from_min_size(pos2(wr.right() + 4.0, cy - 7.5), vec2(42.0, 15.0));
            let fresp = ui.interact(fr, Id::new("arr_wavezoom"), Sense::CLICK | Sense::DRAG);
            if fresp.dragged() {
                set_wave_zoom((wz * (1.0 - fresp.drag_delta().y * 0.02 + fresp.drag_delta().x * 0.02)).clamp(1.0, 16.0));
            }
            if fresp.double_clicked() {
                set_wave_zoom(1.0);
            }
            painter.rect_filled(fr, crate::theme::rr(1.0), crate::theme::g(28));
            let f = ((wz.ln() / 16f32.ln()).clamp(0.0, 1.0) * fr.width()).max(4.0);
            painter.rect_filled(Rect::from_min_size(fr.min, vec2(f, fr.height())), crate::theme::rr(1.0), crate::theme::level_bar());
            painter.text(fr.center(), Align2::CENTER_CENTER, format!("{wz:.2}x"), tiny(), TEXT());
            self.hint(&fresp, "Waveform Zoom", "Drag up or right to make the audio clips' waveforms taller (up to 16x), down or left to shrink them; double-click for 1x.");
            for (k, (lab, title, text)) in [
                ("H", "Optimize Arrangement Height", "Makes every track as tall as fits, so all of them show in the Arrangement without scrolling."),
                ("W", "Optimize Arrangement Width", "Zooms the Arrangement so the whole song fits in the view."),
            ]
            .into_iter()
            .enumerate()
            {
                let br = Rect::from_center_size(pos2(fr.right() + 30.0 + k as f32 * 21.0, cy), vec2(18.0, 15.0));
                let bresp = crate::craftpress::press_sense(ui, Id::new(("arr_hw", k)), br, title, Sense::CLICK);
                painter.rect_filled(br, crate::theme::rr(2.0), crate::theme::g(if bresp.hovered() { 60 } else { 40 }));
                painter.text(br.center(), Align2::CENTER_CENTER, lab, small(), TEXT());
                self.hint(&bresp, title, text);
                if bresp.clicked() {
                    if k == 0 {
                        let vis = self.visible_tracks();
                        let n = vis.len().max(1) as f32;
                        let autos: f32 = vis.iter().filter(|&&i| self.auto_show.contains(&self.song.tracks[i].uid)).count() as f32 * AUTO_H;
                        let avail = lanes_rect.height() - bottom_h - autos - 12.0;
                        let h = (avail / n).floor().clamp(*LANE_H.start(), *LANE_H.end());
                        for i in vis {
                            self.lane_h.insert(self.song.tracks[i].uid, h);
                        }
                        self.arr_scroll_y = 0.0;
                    } else {
                        self.zoom_to_song = true;
                    }
                }
            }
        }
        // the locator row, as on the person's running copy of the original: the row is a scrub
        // area (a speaker pointer; click or drag to play from there), each locator's triangle
        // selects it (lit light blue), drags it along the grid, and a double-click on it plays
        // from it; its right-click menu has the time signature commands and Delete Locator
        let scrub = ui.interact(loc_r, Id::new("loc_scrub"), Sense::CLICK | Sense::DRAG);
        let mut tri_hot = false;
        for li in 0..self.song.locators.len() {
            // (its menu can delete one mid-loop: the rest are drawn next frame)
            let Some(l) = self.song.locators.get(li).cloned() else { break };
            let x = b2x(l.beat);
            if x < lanes_left - 200.0 || x > lanes_right {
                continue;
            }
            let next_x = self.song.locators.iter().map(|o| b2x(o.beat)).filter(|nx| *nx > x + 1.0).fold(f32::INFINITY, f32::min);
            let (ty, th) = (loc_r.center().y, (loc_r.height() * 0.5 - 2.5).max(3.0));
            let tri_r = Rect::from_min_max(pos2(x - 1.0, loc_r.top()), pos2(x + 4.0 + th * 1.5, loc_r.bottom()));
            let tresp = ui.interact(tri_r.intersect(loc_r), egui::Id::new(("loc", li)), Sense::CLICK | Sense::DRAG);
            tri_hot |= tresp.hovered() || tresp.dragged();
            let selected = self.sel_locator == Some(li);
            let lcol = if tresp.hovered() { crate::theme::g(255) } else { TEXT() };
            rp.line_segment([pos2(x, loc_r.top()), pos2(x, loc_r.bottom())], Stroke::new(1.0, crate::theme::g(80)));
            let tri = vec![pos2(x + 2.0, ty - th), pos2(x + 2.0 + th * 1.5, ty), pos2(x + 2.0, ty + th)];
            if selected || tresp.dragged() {
                rp.add(egui::Shape::convex_polygon(tri, crate::theme::sel(), Stroke::NONE));
            } else {
                rp.add(egui::Shape::closed_line(tri, Stroke::new(1.2, lcol)));
            }
            let label_r = Rect::from_min_max(pos2(x, loc_r.top()), pos2(next_x.min(x + 260.0), loc_r.bottom()));
            rp.with_clip_rect(label_r.intersect(loc_r)).text(pos2(x + 6.0 + th * 1.5, ty), Align2::LEFT_CENTER, &l.name, tiny(), lcol);
            painter.with_clip_rect(lanes_rect.intersect(timeline)).line_segment([pos2(x, lanes_top), pos2(x, area.bottom())], Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30)));
            if tresp.clicked() || tresp.drag_started() {
                self.pick_locator(li);
            }
            if tresp.drag_started() {
                self.drag = Some(Drag::LocatorMove { idx: li, grab: press_beat - l.beat });
            }
            if tresp.clicked() && !self.rv.playing {
                self.set_position(l.beat);
            }
            if tresp.double_clicked() {
                // play from the locator
                self.set_position(l.beat);
                if !self.rv.playing {
                    self.play();
                }
            }
            if tresp.hovered() || tresp.dragged() {
                ui.ctx().set_cursor_icon(if tresp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Default });
            }
            self.hint(&tresp, &format!("Locator: {}", l.name), "Marks a place in the song; the Set button adds one at the play position. Double-click to play from here; drag to move it; Ctrl+R renames the selected locator and Delete removes it.");
            if tresp.secondary_clicked() {
                self.pick_locator(li);
            }
            egui::Popup::context_menu(&tresp).style(crate::menus::dark_menu).show(|ui| {
                if crate::menus::ctx_item(ui, "Insert Time Signature Change", "", true) {
                    self.song.add_sig_change(l.beat);
                    self.changed();
                }
                if crate::menus::ctx_item(ui, "Delete All Time Signature Changes", "", !self.song.sig_changes.is_empty()) {
                    self.song.sig_changes.clear();
                    self.changed();
                }
                ui.separator();
                if crate::menus::ctx_item(ui, "Delete Locator", "", true) && li < self.song.locators.len() {
                    self.song.locators.remove(li);
                    self.sel_locator = None;
                    self.changed();
                }
            });
        }
        // time signature changes: a small "n/d" tag at each, on the right of the locator row's
        // line; right-click to pick another signature or delete it
        for si in 0..self.song.sig_changes.len() {
            let Some(c) = self.song.sig_changes.get(si).cloned() else { break };
            let x = b2x(c.beat);
            if x < lanes_left - 40.0 || x > lanes_right {
                continue;
            }
            let label = format!("{}/{}", c.num, c.den);
            let tr = Rect::from_min_size(pos2(x + 1.0, loc_r.top() + 1.0), vec2(label.len() as f32 * 6.5 + 8.0, loc_r.height() - 2.0));
            let sresp = crate::craftpress::press_sense(ui, Id::new(("sigchg", si)), tr.intersect(loc_r), &format!("Time Signature {label}"), Sense::CLICK);
            tri_hot |= sresp.hovered();
            rp.rect_filled(tr, crate::theme::rr(2.0), crate::theme::g(if sresp.hovered() { 80 } else { 62 }));
            rp.text(tr.center(), Align2::CENTER_CENTER, &label, tiny(), TEXT());
            self.hint(&sresp, &format!("Time Signature {label}"), "From this bar on, bars have this many beats of this note value. Right-click to change it or delete it.");
            egui::Popup::context_menu(&sresp).style(crate::menus::dark_menu).show(|ui| {
                for (n, d) in [(2u32, 4u32), (3, 4), (4, 4), (5, 4), (6, 4), (7, 4), (3, 8), (5, 8), (6, 8), (7, 8), (9, 8), (12, 8)] {
                    if crate::menus::ctx_check(ui, c.num == n && c.den == d, &format!("{n}/{d}"), "") {
                        if let Some(sc) = self.song.sig_changes.get_mut(si) {
                            sc.num = n;
                            sc.den = d;
                        }
                        self.changed();
                    }
                }
                ui.separator();
                if crate::menus::ctx_item(ui, "Delete Time Signature Change", "", true) && si < self.song.sig_changes.len() {
                    self.song.sig_changes.remove(si);
                    self.changed();
                }
            });
        }
        // the scrub area: a speaker under the pointer; click or drag to play from there
        if (scrub.hovered() || scrub.dragged()) && !tri_hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            if let Some(hp) = ui.input(|i| i.pointer.hover_pos()) {
                let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("scrub_cursor")));
                let ir = Rect::from_center_size(hp, vec2(16.0, 16.0));
                crate::icons::draw(&lp, ir.translate(vec2(1.0, 1.0)), &crate::icons::SPEAKER, Color32::BLACK);
                crate::icons::draw(&lp, ir, &crate::icons::SPEAKER, Color32::WHITE);
            }
        }
        if !tri_hot && (scrub.clicked() || scrub.dragged())
            && let Some(p) = scrub.interact_pointer_pos() {
                let b = snap(x2b(p.x)).max(0.0);
                self.set_position(b);
                if !self.rv.playing {
                    self.play();
                }
            }
        if !tri_hot {
            self.hint(&scrub, "Scrub Area", "Click to play from this point; drag to scrub through the song.");
        }
        let px = b2x(self.rv.beat);
        if px >= lanes_left && px <= lanes_right {
            painter.with_clip_rect(timeline).line_segment([pos2(px, ruler.top()), pos2(px, area.bottom())], Stroke::new(1.0, if self.rv.playing { crate::theme::g(255) } else { DIM() }));
        }

        // over the track headers, like the original: Set / Delete Locator, Automation Mode and
        // Lock Envelopes on the ruler's row; Previous / Next Locator under them
        {
            let top_r = Rect::from_min_max(pos2(head_l, area.top()), pos2(head_r, lanes_top));
            painter.rect_filled(top_r, 0.0, WIN());
            let row1 = ruler.center().y;
            let row2 = (loop_r.center().y + loc_r.center().y) * 0.5;
            let here = self.locator_here().is_some();
            let set_r = Rect::from_center_size(pos2(head_l + 26.0, row1), vec2(36.0, 16.0));
            let sresp = crate::craftpress::press_sense(ui, Id::new("loc_setdel"), set_r, "Set / Delete Locator", Sense::CLICK);
            painter.rect_filled(set_r, set_r.height() * 0.5, crate::theme::g(if sresp.hovered() { 72 } else { 58 }));
            painter.text(set_r.center(), Align2::CENTER_CENTER, if here { "Del" } else { "Set" }, egui::FontId::proportional(11.5), TEXT());
            if sresp.clicked() {
                self.set_or_delete_locator();
            }
            self.hint(&sresp, "Set / Delete Locator", "Set adds a locator at the play position; when the play position is on a locator the button reads Del and removes it.");
            let tile = |r: Rect, on: bool, hot: bool| -> Color32 {
                if on {
                    painter.rect_filled(r, crate::theme::rr(2.0), ACCENT());
                    crate::theme::btn_text(ACCENT())
                } else {
                    painter.rect_filled(r, crate::theme::rr(2.0), crate::theme::g(if hot { 50 } else { 30 }));
                    painter.rect_stroke(r, crate::theme::rr(2.0), Stroke::new(1.0, crate::theme::g(if hot { 120 } else { 70 })), egui::StrokeKind::Inside);
                    crate::theme::g(if hot { 235 } else { 190 })
                }
            };
            let am_r = Rect::from_center_size(pos2(set_r.right() + 18.0, row1), vec2(24.0, 16.0));
            let amresp = crate::craftpress::press_sense(ui, Id::new("arr_automode"), am_r, "Automation Mode", Sense::CLICK);
            let c = tile(am_r, self.automation_mode(), amresp.hovered());
            crate::icons::draw(&painter, Rect::from_center_size(am_r.center(), vec2(12.0, 12.0)), &crate::icons::AUTOMATION, c);
            if amresp.clicked() {
                self.toggle_automation_mode();
            }
            self.hint(&amresp, "Automation Mode", "Switches the tracks between showing their clips and showing their automation (A).");
            let lk_r = Rect::from_center_size(pos2(am_r.right() + 16.0, row1), vec2(24.0, 16.0));
            let lkresp = crate::craftpress::press_sense(ui, Id::new("arr_lockenv"), lk_r, "Lock Envelopes", Sense::CLICK);
            let c = tile(lk_r, self.lock_envelopes, lkresp.hovered());
            crate::icons::draw(&painter, Rect::from_center_size(lk_r.center(), vec2(12.0, 12.0)), &crate::icons::LOCK, c);
            if lkresp.clicked() {
                self.lock_envelopes = !self.lock_envelopes;
            }
            self.hint(&lkresp, "Lock Envelopes", "When on, automation stays at its place in the song when you move clips; when off, it moves along with the clips.");
            for (k, (icon, dir, title, text)) in [
                (&crate::icons::ARROW_LEFT, -1, "Previous Locator", "Jumps to the locator before the play position, or to the start of the song."),
                (&crate::icons::ARROW_RIGHT, 1, "Next Locator", "Jumps to the locator after the play position, or to the end of the song."),
            ]
            .into_iter()
            .enumerate()
            {
                let c = pos2(head_l + 16.0 + k as f32 * 20.0, row2);
                let br = Rect::from_center_size(c, vec2(17.0, 17.0));
                let bresp = crate::craftpress::press_sense(ui, Id::new(("loc_jump", k)), br, title, Sense::CLICK);
                painter.circle_filled(c, 8.0, crate::theme::g(if bresp.hovered() { 80 } else { 62 }));
                crate::icons::draw(&painter, Rect::from_center_size(c, vec2(11.0, 11.0)), icon, TEXT());
                if bresp.clicked() {
                    self.jump_locator(dir);
                }
                self.hint(&bresp, title, text);
            }
        }

        // take lanes: each recording pass (or an inserted lane) under its track, its comped parts
        // lit; drag across part of a take, or click one of its clips, to comp it into the
        // track's main lane
        for (tr, kind, ly, h) in lanes.clone() {
            let (LaneKind::Take(k), TrackRef::Track(ti)) = (kind, tr) else { continue };
            let r = Rect::from_min_max(pos2(lanes_left, ly), pos2(lanes_right, ly + h - 1.0)).intersect(lanes_rect);
            if r.height() <= 0.0 {
                continue;
            }
            let Some(t) = self.song.tracks.get(ti) else { continue };
            let Some(lane) = t.takes.get(k) else { continue };
            let col = rgb(t.color);
            lp.rect_filled(r, 0.0, mix(col, WIN(), 0.9));
            for &(a, b) in &lane.comped {
                lp.rect_filled(Rect::from_min_max(pos2(b2x(a), r.top()), pos2(b2x(b), r.bottom())), 0.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 60));
            }
            let body_c = crate::theme::clip_body(col);
            let ink = crate::theme::clip_ink(col, body_c);
            for ac in &lane.clips {
                let cr = Rect::from_min_max(pos2(b2x(ac.start), ly + 2.0), pos2(b2x(ac.start + ac.len), ly + h - 3.0));
                if cr.right() < lanes_left || cr.left() > lanes_right {
                    continue;
                }
                lp.rect_stroke(cr, crate::theme::rr(2.0), Stroke::new(1.0, shade(col, 0.85)), egui::StrokeKind::Inside);
                draw_clip_body_at(&lp.with_clip_rect(cr.intersect(lanes_rect).intersect(timeline)), cr.shrink(2.0), &ac.clip, ac.len, ac.offset, self.song.tempo, ink);
            }
            let uid = t.uid;
            let resp = ui.interact(r, Id::new(("take_lane", uid, k)), Sense::click_and_drag());
            let did = Id::new(("take_drag", uid, k));
            // (from where the mouse went down, not where a quick flick has taken it - #1823)
            if resp.drag_started()
                && let Some(p) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
                    ui.ctx().data_mut(|d| d.insert_temp(did, snap(x2b(p.x)).max(0.0)));
                }
            let from: Option<f64> = ui.ctx().data(|d| d.get_temp(did));
            if let (true, Some(a), Some(p)) = (resp.dragged(), from, resp.interact_pointer_pos()) {
                let b = snap(x2b(p.x)).max(0.0);
                lp.rect_filled(Rect::from_min_max(pos2(b2x(a.min(b)), r.top()), pos2(b2x(a.max(b)), r.bottom())), 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 40));
            }
            let mut comp: Option<(f64, f64)> = None;
            if resp.drag_stopped() {
                if let (Some(a), Some(p)) = (from, resp.interact_pointer_pos()) {
                    let b = snap(x2b(p.x)).max(0.0);
                    comp = Some((a.min(b), a.max(b)));
                }
                ui.ctx().data_mut(|d| d.remove::<f64>(did));
            }
            if resp.clicked()
                && let Some(p) = resp.interact_pointer_pos() {
                    let at = x2b(p.x);
                    comp = lane.clips.iter().find(|c| at >= c.start && at < c.start + c.len).map(|c| (c.start, c.start + c.len));
                }
            let name = lane.name.clone();
            egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
                if crate::menus::ctx_item(ui, "Comp This Whole Take", "", true) {
                    let span = Self::lane_span(&self.song.tracks[ti].takes[k].clips);
                    if let Some((a, b)) = span {
                        self.song.tracks[ti].comp_take(k, a, b);
                        self.changed();
                    }
                }
                if crate::menus::ctx_item(ui, "Delete Take Lane", "", true) {
                    self.delete_take_lane(ti, k);
                }
            });
            if let Some((a, b)) = comp
                && b > a + 1e-6 {
                    self.song.tracks[ti].comp_take(k, a, b);
                    self.status = format!("{name}: bars {:.0} to {:.0} comped into the track", self.song.bar_of(a) + 1.0, self.song.bar_of(b) + 1.0);
                    self.changed();
                }
            self.hint(&resp, &name, "A take lane: drag across part of it (or click one of its clips) to put that part into the track's main lane - comping. Its lit parts are the ones the track plays from this take. Right-click to comp it all or delete it.");
        }

        // headers (right-hand column, like the original's track title bars)
        let hp = painter.with_clip_rect(Rect::from_min_max(pos2(head_l, lanes_top), pos2(head_r, area.bottom())));
        painter.rect_filled(Rect::from_min_max(pos2(head_l, lanes_top), pos2(head_r, area.bottom())), 0.0, WIN());
        for (tr, kind, ly, h) in lanes {
            let r = Rect::from_min_max(pos2(head_l + 1.0, ly), pos2(head_r, ly + h - 1.0));
            if r.bottom() < lanes_top || r.top() > area.bottom() {
                continue;
            }
            let hclip = Rect::from_min_max(pos2(head_l, lanes_top), pos2(head_r, area.bottom()));
            if let (LaneKind::Take(k), Some(t)) = (kind, self.song.track(tr)) {
                // a take lane's name, in the track's colour
                hp.rect_filled(r, 0.0, mix(rgb(t.color), WIN(), 0.8));
                let name = t.takes.get(k).map(|l| l.name.clone()).unwrap_or_default();
                let lit = t.takes.get(k).is_some_and(|l| !l.comped.is_empty());
                hp.text(pos2(r.left() + 22.0, r.center().y), Align2::LEFT_CENTER, name, small(), if lit { TEXT() } else { DIM() });
                continue;
            }
            if kind == LaneKind::Auto {
                // the envelope lane: its chooser in the header column, its curve in the timeline
                let body = Rect::from_min_max(pos2(lanes_left, ly), pos2(lanes_right, ly + h - 1.0)).intersect(lanes_rect);
                self.auto_lane_ui(ui, &hp, &lp, r, body, tr, lanes_left, zoom, scroll, grid, hclip);
                continue;
            }
            self.arr_header(ui, &hp, r, tr, hclip);
            // drag the lower edge to change the track height
            let Some(uid) = self.song.track(tr).map(|t| t.uid) else { continue };
            let edge = Rect::from_min_max(pos2(area.left(), r.bottom() - 2.0), pos2(area.right(), r.bottom() + 3.0)).intersect(hclip.union(lanes_rect));
            if edge.height() > 0.0 {
                // (a click too: a double-click needs it, and the hint promises one - #923)
                let er = ui.interact(edge, egui::Id::new(("lane_edge", uid)), Sense::CLICK | Sense::DRAG);
                if er.hovered() || er.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    painter.line_segment([pos2(area.left(), r.bottom()), pos2(area.right(), r.bottom())], Stroke::new(1.5, shade(ACCENT(), 0.7)));
                }
                self.drag_lane_height(&er, uid, h);
            }
        }
    }

    /// The beats a take lane's clips cover, from the first's start to the last's end.
fn lane_span(clips: &[ArrClip]) -> Option<(f64, f64)> {
    let a = clips.iter().map(|c| c.start).fold(f64::MAX, f64::min);
    let b = clips.iter().map(|c| c.start + c.len).fold(f64::MIN, f64::max);
    (a < b).then_some((a, b))
}

/// The time ruler under the lanes: minutes:seconds (or frames) at a spacing that fits the
    /// zoom. Click places the play position; right-click copies the time selection or changes
    /// the format.
    #[allow(clippy::too_many_arguments)]
    fn time_ruler(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, strip: Rect, lanes_left: f32, lanes_right: f32, b2x: &dyn Fn(f64) -> f32, x2b: &dyn Fn(f32) -> f64) {
        let tr_r = Rect::from_min_max(pos2(lanes_left, strip.top()), pos2(lanes_right, strip.bottom()));
        painter.rect_filled(strip, 0.0, WIN());
        painter.rect_filled(tr_r, 0.0, PANEL());
        painter.line_segment([tr_r.left_top(), tr_r.right_top()], Stroke::new(1.0, crate::theme::g(24)));
        // (as it plays, through the tempo lane, each tick counted on from the one before; how far
        // apart they are by the tempo where the view begins - #1378)
        use crate::model::{beat_after, secs_between, tempo_at};
        let left = x2b(lanes_left).max(0.0);
        let px_per_sec = self.arr_zoom as f64 * tempo_at(&self.song, left).unwrap_or(self.song.tempo).max(1.0) / 60.0;
        let step = [0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0].into_iter().find(|s| s * px_per_sec >= 64.0).unwrap_or(1200.0);
        let tp = painter.with_clip_rect(tr_r);
        let gone = secs_between(&self.song, 0.0, left);
        let mut s = (gone / step).ceil() * step;
        let mut at = beat_after(&self.song, left, s - gone);
        // (a tempo lane can bring the ticks closer further on: at most one for two pixels)
        let mut room = (tr_r.width() / 2.0) as usize;
        while b2x(at) < lanes_right && room > 0 {
            room -= 1;
            let x = b2x(at);
            let next = beat_after(&self.song, at, step);
            tp.line_segment([pos2(x, tr_r.top() + 2.0), pos2(x, tr_r.top() + 8.0)], Stroke::new(1.0, DIM()));
            // small ticks in between
            for k in 1..5 {
                let xs = b2x(beat_after(&self.song, at, step * k as f64 / 5.0));
                tp.line_segment([pos2(xs, tr_r.top() + 2.0), pos2(xs, tr_r.top() + 4.0)], Stroke::new(1.0, crate::theme::g(80)));
            }
            tp.text(pos2(x + 3.0, tr_r.center().y + 1.0), Align2::LEFT_CENTER, fmt_ruler_time(s, self.time_fmt), tiny(), TEXT());
            s += step;
            at = next;
        }
        let x = b2x(self.start_marker);
        if x >= lanes_left && x <= lanes_right {
            tp.add(egui::Shape::convex_polygon(vec![pos2(x - 4.0, tr_r.top() + 6.0), pos2(x + 4.0, tr_r.top() + 6.0), pos2(x, tr_r.top())], INSERT, Stroke::NONE));
        }
        let resp = crate::craftpress::press_sense(ui, Id::new("time_ruler"), tr_r, "Time Ruler", Sense::CLICK);
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos() {
                self.arr_sel = None;
                self.set_position(x2b(p.x).max(0.0));
            }
        let has_sel = self.arr_sel.is_some();
        egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
            use crate::menus::{ctx_check, ctx_item};
            if ctx_item(ui, "Copy", &crate::commands::keys("edit.copy"), has_sel) {
                self.time_edit("copy");
            }
            ui.separator();
            for (i, name) in ["Time", "24 fps (Film)", "25 fps (PAL)", "30 fps", "29.97 fps (Drop Frame / NTSC-TV)", "29.97 fps (Non-Drop / NTSC)"].iter().enumerate() {
                if ctx_check(ui, self.time_fmt == i as u8, name, "") {
                    self.time_fmt = i as u8;
                }
            }
        });
        self.hint(&resp, "Time Ruler", "The song's time in minutes and seconds (or video frames). Click to set where playback starts; right-click to change the format.");
    }

    /// Zooms the arrangement so the time selection fills the lanes (remembering the old view
    /// for "Zoom Back from Time Selection").
    pub fn zoom_to_selection(&mut self, width: f32) {
        let Some((a, b, _, _)) = self.arr_sel.filter(|(a, b, _, _)| b - a > 1e-6) else { return };
        self.arr_zoom_back = Some((self.arr_zoom, self.arr_scroll));
        self.arr_zoom = (width / (b - a) as f32 * 0.96).clamp(1.5, 400.0);
        self.arr_scroll = (a as f32 - (b - a) as f32 * 0.02).max(0.0);
    }

    /// A new empty MIDI clip in the arrangement, selected and opened in the Clip View.
    pub fn arr_new_midi_clip(&mut self, ti: usize, start: f64, len: f64) {
        if self.refuse_new_clip(ti) {
            return;
        }
        let Some(t) = self.song.tracks.get_mut(ti) else { return };
        if t.kind != TrackKind::Midi {
            return;
        }
        let color = t.color;
        // (in place of what lay there, as a paste: not on top of it - #618)
        let ni = t.put_clip(ArrClip::new(start, len, Clip::midi("MIDI Clip", color, len)));
        self.sel.set_clip(Some(ClipSel::Arr(ti, ni)));
        self.sel.set_track(TrackRef::Track(ti));
        self.arr_sel = None;
        self.sel.notes_mut().clear();
        self.detail = DetailMode::Clip;
        self.show_detail = true;
        self.changed();
    }

    /// The clips of `clips` inside `[a, b)` (cut at its edges), and what is left outside.
    fn split_range(clips: &[ArrClip], a: f64, b: f64) -> (Vec<ArrClip>, Vec<ArrClip>) {
        let mut v = clips.to_vec();
        split_clips_at(&mut v, a);
        split_clips_at(&mut v, b);
        v.into_iter().partition(|c| c.start >= a - 1e-9 && c.start + c.len <= b + 1e-9)
    }

    /// The Arrangement's time selection moved (with `copy`, copied) by `d` beats and `dt` lanes:
    /// everything inside it, cut at its edges, lands there - each piece taking the place it
    /// lands on, as a paste - and the selection moves with it; one Undo step. When any piece
    /// can't land (past the first or last track, on a group, a frozen track or one of the other
    /// kind) nothing moves and the status says why (#797).
    pub(crate) fn move_arr_range(&mut self, d: f64, dt: i64, copy: bool) {
        let Some((a, b, t0, t1)) = self.arr_sel.filter(|s| s.1 - s.0 > 1e-9) else { return };
        let d = d.max(-a);
        let order = self.visible_tracks();
        // (a track inside a folded group has no lane of its own: it keeps its track, and moves
        // to another only once the group is unfolded)
        let dest_of = |t: usize| -> Option<usize> {
            let Some(k) = order.iter().position(|&o| o == t) else { return (dt == 0).then_some(t) };
            let k = k as i64 + dt;
            if k < 0 { None } else { order.get(k as usize).copied() }
        };
        let src = self.arr_sel_tracks(t0, t1);
        // what each track carries, and where to
        let mut carried: Vec<(usize, usize, Vec<ArrClip>)> = vec![];
        for &t in &src {
            let tr = &self.song.tracks[t];
            let (inside, _) = Self::split_range(&tr.arrangement, a, b);
            if inside.is_empty() {
                continue;
            }
            let to = dest_of(t);
            let folded_in = (!order.contains(&t)).then(|| order.iter().copied().find(|&g| self.song.tracks[g].group_folded && self.group_members(g).contains(&t))).flatten();
            let why = match to.and_then(|o| self.song.tracks.get(o)) {
                _ if tr.frozen.is_some() => Some(format!("{} is frozen", tr.name)),
                None if let Some(g) = folded_in => Some(format!("unfold {} to move its tracks' clips to other tracks", self.song.tracks[g].name)),
                None => Some("it would go past the first or last track".to_string()),
                Some(o) if o.is_group || o.frozen.is_some() => Some(format!("{} can't take clips while it is {}", o.name, if o.is_group { "a group" } else { "frozen" })),
                Some(o) if o.kind != tr.kind => Some(format!("{}'s clips can only go on a {} track", tr.name, if tr.kind == TrackKind::Audio { "audio" } else { "MIDI" })),
                Some(_) => None,
            };
            if let Some(why) = why {
                self.status = format!("The selection wasn't moved: {why}.");
                return;
            }
            carried.push((t, to.unwrap_or(t), inside));
        }
        if !copy {
            for &(t, _, _) in &carried {
                let (_, outside) = Self::split_range(&self.song.tracks[t].arrangement, a, b);
                self.song.tracks[t].arrangement = outside;
            }
            // the track's automation inside the selection moves with its clips, as a clip drag's
            // does (Lock Envelopes off; along its own track only, as there - #540), taking the
            // place of what was where it lands (#858: it stayed behind)
            if !self.lock_envelopes && dt == 0 && d.abs() > 1e-12 {
                for &(t, _, _) in &carried {
                    for lane in &mut self.song.tracks[t].auto {
                        let (inside, rest): (Vec<AutoPoint>, Vec<AutoPoint>) = lane.points.iter().partition(|p| p.beat >= a - 1e-9 && p.beat < b - 1e-9);
                        if inside.is_empty() {
                            continue;
                        }
                        lane.points = rest.into_iter().filter(|p| !(p.beat >= a + d - 1e-9 && p.beat < b + d - 1e-9)).collect();
                        lane.points.extend(inside.into_iter().map(|p| AutoPoint { beat: (p.beat + d).max(0.0), ..p }));
                        lane.points.sort_by(|x, y| x.beat.total_cmp(&y.beat));
                    }
                }
            }
        }
        for (_, to, pieces) in carried {
            for mut p in pieces {
                p.start += d;
                // (a copy is a clip of its own; a moved piece stays the same clip)
                if copy {
                    p.clip.id = crate::model::new_clip_id();
                }
                let (_, outside) = Self::split_range(&self.song.tracks[to].arrangement, p.start, p.start + p.len);
                self.song.tracks[to].arrangement = outside;
                self.song.tracks[to].arrangement.push(p);
            }
        }
        // (each lane where pieces landed is put in start order after the edit, as every lane is:
        // `App::keep_lanes_in_order` - #855, #934)
        // the selection where it landed
        let moved: Vec<usize> = src.iter().filter(|t| order.contains(t)).filter_map(|&t| dest_of(t)).collect();
        let (n0, n1) = (moved.iter().copied().min().unwrap_or(t0), moved.iter().copied().max().unwrap_or(t1));
        self.arr_sel = Some((a + d, b + d, n0, n1));
        self.start_marker = a + d;
        self.sel.set_clip(None);
        self.sel.set_multi(Vec::new());
        self.changed();
    }

    /// Delete with a time selection in the Arrangement: everything inside it, on the tracks it
    /// spans, cut at its edges, as one Undo step; the selection stays (as in the original).
    /// False when there is none, or nothing inside it (#798, #817).
    pub(crate) fn delete_arr_range(&mut self) -> bool {
        if self.view != crate::app::View::Arrange {
            return false;
        }
        let Some((a, b, t0, t1)) = self.arr_sel.filter(|s| s.1 - s.0 > 1e-9) else { return false };
        let mut gone = false;
        let mut frozen = false;
        for t in self.arr_sel_tracks(t0, t1) {
            let tr = &self.song.tracks[t];
            let (inside, outside) = Self::split_range(&tr.arrangement, a, b);
            if inside.is_empty() {
                continue;
            }
            if tr.frozen.is_some() {
                frozen = true;
                continue;
            }
            self.song.tracks[t].arrangement = outside;
            gone = true;
        }
        if gone {
            self.sel.set_clip(None);
            self.sel.set_multi(Vec::new());
            self.changed();
        }
        if frozen {
            self.notify("Frozen clips can't be deleted: unfreeze the track first");
        }
        // (nothing in the time selection: Delete goes on to what is selected)
        gone || frozen
    }

    /// Delete (the key, the Edit menu, a clip's menu): the notes being edited, else the
    /// Arrangement's time selection, else what is selected.
    pub fn delete_selection(&mut self) {
        if !self.notes_in_hand() && self.delete_arr_range() {
            return;
        }
        self.delete_selected();
    }

    /// Whether the arrangement grid can get narrower / wider from where it is.
    pub fn arr_grid_steps(&self) -> (bool, bool) {
        let bar = self.song.bar_len();
        match self.arr_fixed {
            Some(f) => (f > 0.125 + 1e-9, f < bar * 8.0 - 1e-9),
            None => (self.arr_adapt < 4, self.arr_adapt > 0),
        }
    }

    /// Narrow Grid / Widen Grid (Ctrl+1 / Ctrl+2 in the arrangement): one step finer or
    /// coarser, in whichever grid mode is on.
    pub fn arr_grid_step(&mut self, narrow: bool) {
        let bar = self.song.bar_len();
        let (can_narrow, can_widen) = self.arr_grid_steps();
        match self.arr_fixed {
            Some(f) if narrow && can_narrow => self.arr_fixed = Some(if f > bar { f / 2.0 } else if (f - bar).abs() < 1e-9 { grid_below_bar(bar) } else { f / 2.0 }),
            Some(f) if !narrow && can_widen => self.arr_fixed = Some(if f >= bar { f * 2.0 } else if f * 2.0 > bar { bar } else { f * 2.0 }),
            None if narrow && can_narrow => self.arr_adapt += 1,
            None if !narrow && can_widen => self.arr_adapt -= 1,
            _ => {}
        }
        // (stepped to a bar or more, it is counted in bars)
        self.arr_fixed_note &= self.arr_fixed.is_some_and(|f| f < bar - 1e-9);
        // (named as under the lanes: every size the steps reach, 1/8 and 2 bars included - #547)
        self.status = format!("Grid: {}", crate::arrange::grid_fraction(self.arr_grid()));
    }

    /// The right-click menu of an arrangement lane, in the original's order: zoom, insert clip,
    /// loop, render commands (not in AbleCraft yet, greyed), then the grid settings.
    fn arr_lane_menu(&mut self, ui: &mut egui::Ui, tr: TrackRef) {
        use crate::menus::{ctx_check, ctx_item};
        let bar = self.song.bar_len();
        let midi = self.song.track(tr).is_some_and(|t| t.kind == TrackKind::Midi);
        if ctx_item(ui, "Zoom Back from Time Selection", &crate::commands::keys("arrange.zoom_back"), self.arr_zoom_back.is_some())
            && let Some((z, s)) = self.arr_zoom_back.take() {
                self.arr_zoom = z;
                self.arr_scroll = s;
            }
        ui.separator();
        // a copied clip - from the Session View too - goes onto this track at the insert mark
        // (where the right-click put it), as Ctrl+V does
        let clip_copied = matches!(self.clipboard, Some(crate::app::Clipboard::Clip(_)) | Some(crate::app::Clipboard::Arr(_)));
        let lane_ok = matches!(tr, TrackRef::Track(ti) if self.song.tracks.get(ti).is_some_and(|t| !t.is_group && t.frozen.is_none()));
        if ctx_item(ui, "Paste", &crate::commands::keys("edit.paste"), clip_copied && lane_ok) {
            self.sel.set_track(tr);
            self.sel.set_clip(None);
            self.paste();
        }
        ui.separator();
        if ctx_item(ui, "Insert Empty MIDI Clip", &crate::commands::keys("create.midi_clip"), midi)
            && let TrackRef::Track(ti) = tr {
                let (start, len) = self.new_clip_span();
                self.arr_new_midi_clip(ti, start, len);
            }
        ui.separator();
        let loop_label = if self.song.loop_on && self.arr_sel.is_none() { "Deactivate Loop" } else { "Activate Loop" };
        if ctx_item(ui, loop_label, &crate::commands::keys("edit.loop_selection"), true) {
            match self.arr_sel {
                Some((a, b, _, _)) if b - a > 1e-6 => {
                    self.song.loop_start = a;
                    self.song.loop_len = b - a;
                    self.song.loop_on = true;
                }
                _ => self.song.loop_on = !self.song.loop_on,
            }
            self.changed();
        }
        ui.separator();
        // the lane's track: freeze, bounce, and pasting a copied clip as audio
        if let TrackRef::Track(ti) = tr {
            let t = &self.song.tracks[ti];
            let frozen = t.frozen.is_some();
            let has_clips = !t.is_group && t.has_clips();
            let is_audio = t.kind == TrackKind::Audio && !t.is_group;
            if frozen {
                if ctx_item(ui, "Unfreeze Track", &crate::commands::keys("edit.freeze_track"), true) {
                    self.unfreeze_track(ti);
                }
            } else if ctx_item(ui, "Freeze Track", &crate::commands::keys("edit.freeze_track"), has_clips) {
                self.freeze_track(ti, true);
            }
            if ctx_item(ui, "Bounce Track in Place", "", has_clips && !frozen) {
                self.freeze_track(ti, false);
            }
            let clip_here = matches!(self.sel.clip(), Some(ClipSel::Arr(t2, _)) if t2 == ti);
            if ctx_item(ui, "Bounce to New Track", &crate::commands::keys("edit.bounce"), clip_here) {
                self.bounce_to_new_track();
            }
            let can_paste = matches!(self.clipboard, Some(crate::app::Clipboard::Clip(_)) | Some(crate::app::Clipboard::Arr(_))) && self.clip_src.is_some();
            if ctx_item(ui, "Paste Bounced Audio", &crate::commands::keys("edit.paste_bounced"), can_paste && is_audio) {
                self.sel.set_track(tr);
                self.paste_bounced_audio();
            }
        } else {
            ctx_item(ui, "Freeze Track", &crate::commands::keys("edit.freeze_track"), false);
            ctx_item(ui, "Bounce Track in Place", "", false);
            ctx_item(ui, "Bounce to New Track", &crate::commands::keys("edit.bounce"), false);
            ctx_item(ui, "Paste Bounced Audio", &crate::commands::keys("edit.paste_bounced"), false);
        }
        ui.separator();
        if ctx_check(ui, self.arr_snap, "Snap to Grid", &crate::commands::keys("options.quantization_on")) {
            self.arr_snap = !self.arr_snap;
        }
        // grid widths, laid out in rows of choices like the original's menu
        let choice = |ui: &mut egui::Ui, on: bool, label: &str| -> bool {
            let txt = egui::RichText::new(format!("{}{label}", if on { "\u{2713} " } else { "   " })).size(13.0);
            let r = ui.add(egui::Button::new(txt).frame(false).min_size(vec2(56.0, 19.0)));
            if r.clicked() {
                ui.close();
            }
            r.clicked()
        };
        ui.label(egui::RichText::new("  Adaptive Grid:").size(13.0));
        let adapt = if self.arr_fixed.is_none() { Some(self.arr_adapt) } else { None };
        for row in [&[(0u8, "Widest"), (1, "Wide"), (2, "Medium")][..], &[(3u8, "Narrow"), (4, "Narrowest")][..]] {
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                for (k, name) in row {
                    if choice(ui, adapt == Some(*k), name) {
                        self.arr_adapt = *k;
                        self.arr_fixed = None;
                    }
                }
            });
        }
        ui.label(egui::RichText::new("  Fixed Grid:").size(13.0));
        for row in [&FIXED_GRIDS[..5], &FIXED_GRIDS[5..]] {
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                for (name, v, bars) in row {
                    let beats = if *bars { v * bar } else { *v };
                    // (where a bar is as long as a note value, the one of the two that was picked)
                    let on = self.arr_fixed.is_some_and(|f| (f - beats).abs() < 1e-9) && (*bars != self.arr_fixed_note || beats < bar - 1e-9);
                    if choice(ui, on, name) {
                        self.arr_fixed = Some(beats);
                        self.arr_fixed_note = !*bars;
                    }
                }
            });
        }
        ui.separator();
        let (can_narrow, can_widen) = self.arr_grid_steps();
        if ctx_item(ui, "Narrow Grid", &crate::commands::keys("options.smaller_quantization"), can_narrow) {
            self.arr_grid_step(true);
        }
        if ctx_item(ui, "Widen Grid", &crate::commands::keys("options.larger_quantization"), can_widen) {
            self.arr_grid_step(false);
        }
        ui.separator();
        if ctx_check(ui, self.arr_triplet, "Triplet Grid", &crate::commands::keys("arrange.triplet_grid")) {
            self.arr_triplet = !self.arr_triplet;
        }
    }

    /// The control a track's automation lane shows when none was picked yet.
    pub(crate) fn auto_default_target(&self, tr: TrackRef) -> AutoTarget {
        self.song.track(tr).and_then(|t| t.auto.first().map(|l| l.target)).unwrap_or(AutoTarget::Volume)
    }

    /// The automation lane under a track: a chooser strip in the header column and
    /// the envelope curve in the timeline. Drawn with copied-out data so that the
    /// interactions below can borrow the song freely.
    #[allow(clippy::too_many_arguments)]
    fn auto_lane_ui(
        &mut self,
        ui: &mut egui::Ui,
        hp: &egui::Painter,
        p: &egui::Painter,
        hd: Rect,
        body: Rect,
        tr: TrackRef,
        lanes_left: f32,
        zoom: f32,
        scroll: f32,
        grid: f64,
        hclip: Rect,
    ) {
        // copy everything the lane needs out of the song in one short-lived borrow
        let (uid, col, n_mix, target, lane_idx, points, ghost_v, name, choices) = {
            let Some(t) = self.song.track(tr) else { return };
            let target = self
                .auto_sel
                .get(&t.uid)
                .copied()
                .unwrap_or_else(|| t.auto.first().map(|l| l.target).unwrap_or(AutoTarget::Volume));
            let lane_idx = t.auto.iter().position(|l| l.target == target);
            let points = lane_idx.map(|i| t.auto[i].points.clone()).unwrap_or_default();
            let mut choices = vec![
                (AutoTarget::Volume, "Volume".to_string()),
                (AutoTarget::Pan, "Pan".to_string()),
            ];
            // the Main track's lane can draw the song's tempo
            if tr == TrackRef::Master {
                choices.insert(0, (AutoTarget::Tempo, "Song Tempo".to_string()));
            }
            for i in 0..t.sends.len() {
                choices.push((AutoTarget::Send(i), format!("Send {}", crate::model::return_letter(i))));
            }
            // (Main's tempo counts too: its Pan stood under Devices - #1722)
            let n_mix = choices.len();
            // every device's controls, those inside racks too (named by their rack)
            for d in &t.devices {
                d.each_named("", &mut |d, name| device_auto_choices(&mut choices, d, name));
            }
            (
                t.uid,
                rgb(t.color),
                n_mix,
                target,
                lane_idx,
                points,
                target.current_norm(t).unwrap_or(0.5),
                target.name(t),
                choices,
            )
        };
        let b2x = |b: f64| lanes_left + ((b - scroll as f64) * zoom as f64) as f32;
        let x2b = |x: f32| ((x - lanes_left) / zoom + scroll) as f64;
        // (Snap to Grid off: new points land where they are put)
        let snap_on = self.arr_snap;
        let lines = self.arr_lines(grid);
        let snap = move |b: f64| if snap_on { lines.nearest(b) } else { b };

        // ---- header column: the chooser for what this lane draws on
        let chooser = Rect::from_min_max(pos2(hd.left() + 4.0, hd.top() + 3.0), pos2(hd.right() - 4.0, hd.top() + 19.0)).intersect(hclip);
        if chooser.height() > 0.0 {
            let cres = crate::craftpress::press_sense(ui, Id::new(("autochoice", uid)), chooser, &format!("Automation Chooser: {}", self.song.track(tr).map_or("", |t| &t.name)), Sense::CLICK);
            hp.rect_filled(chooser, crate::theme::rr(2.0), if cres.hovered() { PANEL3() } else { PANEL2() });
            hp.rect_stroke(chooser, crate::theme::rr(2.0), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            hp.with_clip_rect(chooser).text(pos2(chooser.left() + 5.0, chooser.center().y), Align2::LEFT_CENTER, &name, tiny(), TEXT());
            arrow_right(hp, pos2(chooser.right() - 7.0, chooser.center().y), DIM());
            let mut chosen: Option<AutoTarget> = None;
            egui::Popup::menu(&cres).style(crate::menus::themed_popup).show(|ui| {
                ui.label(egui::RichText::new("Mixer").strong().color(ACCENT()));
                for (m, label) in choices.iter().take(n_mix) {
                    if ui.selectable_label(*m == target, label.as_str()).clicked() {
                        chosen = Some(*m);
                        ui.close();
                    }
                }
                if choices.len() > n_mix {
                    ui.separator();
                    ui.label(egui::RichText::new("Devices").strong().color(ACCENT()));
                    egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                        for (m, label) in choices.iter().skip(n_mix) {
                            let short = label.split_once(": ").map(|(_, s)| s).unwrap_or(label.as_str());
                            if ui.selectable_label(*m == target, short).clicked() {
                                chosen = Some(*m);
                                ui.close();
                            }
                        }
                    });
                }
            });
            if let Some(m) = chosen {
                self.auto_sel.insert(uid, m);
            }
            self.hint(&cres, "Automation Chooser", "Pick what this lane draws on: volume, pan, a send, or any knob of the track's devices. Double-click in the lane to drop a point; drag points to move them; double-click a point to remove it.");
        }

        // ---- timeline: the envelope
        let vis = body;
        if vis.height() <= 0.0 {
            return;
        }
        // samples dropped here land on the track's timeline, like on the clip lane
        if let TrackRef::Track(ti) = tr {
            let beat = ui.input(|i| i.pointer.hover_pos()).map(|q| snap(x2b(q.x)).max(0.0)).unwrap_or(0.0);
            self.drop_zones.push((vis, DropTarget::ArrLane(ti, beat)));
        }
        let inner_h = (vis.height() - AUTO_PAD * 2.0).max(1.0);
        let v2y = |v: f32| vis.bottom() - AUTO_PAD - v.clamp(0.0, 1.0) * inner_h;
        let y2v = |y: f32| ((vis.bottom() - AUTO_PAD - y) / inner_h).clamp(0.0, 1.0);
        // (each bent segment drawn through steps along its curve - see AutoPoint::curve)
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity(points.len() * 2);
        for (k, q) in points.iter().enumerate() {
            pts.push((b2x(q.beat), v2y(q.value)));
            if let Some(nx) = points.get(k + 1)
                && q.curve.abs() > 1e-4 {
                    for s in 1..16 {
                        let t = s as f64 / 16.0;
                        let v = q.value + (nx.value - q.value) * crate::model::curved(t, q.curve) as f32;
                        pts.push((b2x(q.beat + (nx.beat - q.beat) * t), v2y(v)));
                    }
                }
        }
        let fill_col = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26);

        if pts.is_empty() {
            // the lane doesn't exist yet: a dashed line at the control's current value,
            // like the original's non-automated lanes
            let y = v2y(ghost_v);
            for s in egui::Shape::dashed_line(&[pos2(vis.left(), y), pos2(vis.right(), y)], Stroke::new(1.0, DIM()), 3.0, 3.0) {
                p.add(s);
            }
            p.text(pos2(vis.left() + 6.0, y - 5.0), Align2::LEFT_BOTTOM, "double-click to draw", tiny(), DIM());
        } else {
            // the area under the curve, held flat before the first and after the last point
            let bot = vis.bottom() - 1.0;
            let piece = |p: &egui::Painter, ax: f32, ay: f32, bx: f32, by: f32| {
                if bx <= ax {
                    return;
                }
                if (by - ay).abs() < 0.1 {
                    p.rect_filled(Rect::from_min_max(pos2(ax, ay), pos2(bx, bot)), 0.0, fill_col);
                } else {
                    p.add(egui::Shape::convex_polygon(vec![pos2(ax, ay), pos2(bx, by), pos2(bx, bot), pos2(ax, bot)], fill_col, Stroke::NONE));
                }
            };
            let mut px = vis.left();
            let mut py = pts[0].1;
            for &(x, y) in &pts {
                let cx = x.clamp(vis.left(), vis.right());
                piece(p, px, py, cx, y);
                px = cx;
                py = y;
            }
            piece(p, px, py, vis.right(), py);
            // the curve itself
            let mut path: Vec<egui::Pos2> = Vec::with_capacity(pts.len() + 2);
            path.push(pos2(vis.left(), pts[0].1));
            for &(x, y) in &pts {
                path.push(pos2(x, y));
            }
            if let Some(&(_, y)) = pts.last() {
                path.push(pos2(vis.right(), y));
            }
            p.add(egui::Shape::line(path, Stroke::new(1.5, col)));
        }

        // lane interactions (below the points, so points win)
        let lresp = ui.interact(vis, Id::new(("autolane", uid)), Sense::CLICK | Sense::DRAG);
        // Alt+drag on a line between two points bends it (up or down), Alt+double-click
        // straightens it again; the pointer shows it while Alt is held over the line
        let alt = ui.input(|i| i.modifiers.alt);
        let seg_at = |x: f32| -> Option<usize> {
            let b = x2b(x);
            points.windows(2).position(|w| b >= w[0].beat && b < w[1].beat)
        };
        if alt && lane_idx.is_some() && lresp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        let curve_id = Id::new(("autocurve", uid));
        // (the line under the press, not where a quick flick has taken the pointer - #1558)
        if lresp.drag_started() && alt
            && let Some(pos) = ui.input(|i| i.pointer.press_origin()).or(lresp.interact_pointer_pos()) {
                ui.ctx().data_mut(|d| d.insert_temp(curve_id, seg_at(pos.x)));
            }
        if lresp.dragged()
            && let (Some(li), Some(Some(k))) = (lane_idx, ui.ctx().data(|d| d.get_temp::<Option<usize>>(curve_id))) {
                let dy = lresp.drag_delta().y;
                if let Some(t) = self.song.track_mut(tr)
                    && let Some(lane) = t.auto.get_mut(li)
                        && k + 1 < lane.points.len() {
                            // (dragging up bends the line up, whichever way it runs)
                            let rising = lane.points[k + 1].value >= lane.points[k].value;
                            let d = dy / 80.0 * if rising { 1.0 } else { -1.0 };
                            lane.points[k].curve = (lane.points[k].curve + d).clamp(-1.0, 1.0);
                            self.changed();
                        }
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
        if lresp.drag_stopped() {
            ui.ctx().data_mut(|d| d.remove::<Option<usize>>(curve_id));
        }
        if lresp.double_clicked() && alt
            && let (Some(li), Some(pos)) = (lane_idx, lresp.interact_pointer_pos())
                && let Some(k) = seg_at(pos.x)
                    && let Some(t) = self.song.track_mut(tr)
                        && let Some(lane) = t.auto.get_mut(li)
                            && let Some(q) = lane.points.get_mut(k) {
                                q.curve = 0.0;
                                self.changed();
                            }
        if lresp.clicked() {
            self.sel.set_track(tr);
            // like the original: clicking the dashed line of a lane that doesn't exist
            // yet inserts its first breakpoint
            if lane_idx.is_none()
                && let Some(pos) = lresp.interact_pointer_pos() {
                    let gy = v2y(ghost_v);
                    if (pos.y - gy).abs() < 5.0 {
                        let beat = snap(x2b(pos.x)).max(0.0);
                        let end = self.song.arrangement_end().max(self.song.bar_len() * 8.0);
                        if let Some(t) = self.song.track_mut(tr) {
                            let lane = t.ensure_auto(target, end);
                            let at = lane.points.partition_point(|q| q.beat < beat);
                            lane.points.insert(at, AutoPoint { beat, value: ghost_v, curve: 0.0 });
                            self.changed();
                        }
                    }
                }
        }
        if lresp.double_clicked() && !alt
            && let Some(pos) = lresp.interact_pointer_pos() {
                self.add_auto_point(tr, target, snap(x2b(pos.x)).max(0.0), y2v(pos.y));
            }
        self.hint(&lresp, "Automation Lane", "Double-click to drop a point; drag points to shape the movement; double-click a point to remove it. Alt+drag a line between two points to bend it into a curve; Alt+double-click straightens it. Right-click for more options.");
        // (where it was right-clicked: the pointer is on the menu's row by the time it is
        // clicked - #1163)
        let menu_id = Id::new(("autolane_at", uid));
        if let Some(pos) = lresp.interact_pointer_pos().filter(|_| lresp.secondary_clicked()) {
            ui.ctx().data_mut(|d| d.insert_temp(menu_id, pos));
        }
        egui::Popup::context_menu(&lresp).style(crate::menus::dark_menu).show(|ui| {
            if ui.button("Add Point Here").clicked() {
                if let Some(pos) = ui.ctx().data(|d| d.get_temp::<egui::Pos2>(menu_id)) {
                    self.add_auto_point(tr, target, snap(x2b(pos.x)).max(0.0), y2v(pos.y));
                }
                ui.close();
            }
            if ui.button("Clear Envelope").clicked() {
                self.clear_envelopes(tr, |l| l.target == target);
                ui.close();
            }
            if ui.button("Clear All Envelopes").clicked() {
                self.clear_envelopes(tr, |_| true);
                ui.close();
            }
            if ui.button("Hide Automation").clicked() {
                self.auto_show.remove(&uid);
                ui.close();
            }
        });

        // the points themselves
        if let Some(li) = lane_idx {
            for (idx, q) in points.iter().enumerate() {
                let (x, y) = (b2x(q.beat), v2y(q.value));
                if x < vis.left() - 12.0 || x > vis.right() + 12.0 {
                    continue;
                }
                let pr = Rect::from_center_size(pos2(x, y), vec2(9.0, 9.0));
                let pres = ui.interact(pr, Id::new(("autopt", uid, li, idx)), Sense::CLICK | Sense::DRAG);
                let hov = pres.hovered() || pres.dragged();
                if hov {
                    ui.ctx().set_cursor_icon(if pres.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                }
                p.rect_filled(Rect::from_center_size(pos2(x, y), vec2(6.5, 6.5)), crate::theme::rr(1.0), if hov { ACCENT() } else { crate::theme::g(235) });
                if pres.drag_started() {
                    self.drag = Some(Drag::AutoPoint { tr, li, idx, area: vis });
                }
                if pres.double_clicked()
                    && let Some(t) = self.song.track_mut(tr)
                        && let Some(lane) = t.auto.get_mut(li) {
                            if lane.points.len() > 2 {
                                lane.points.remove(idx);
                                self.changed();
                            } else {
                                self.notify("An envelope keeps at least two points; drag them instead");
                            }
                        }
                egui::Popup::context_menu(&pres).style(crate::menus::dark_menu).show(|ui| {
                    if ui.button("Delete Point").clicked() {
                        if let Some(t) = self.song.track_mut(tr)
                            && let Some(lane) = t.auto.get_mut(li)
                                && lane.points.len() > 2 {
                                    lane.points.remove(idx);
                                    self.changed();
                                }
                        ui.close();
                    }
                });
                if hov {
                    let text = {
                        let t = self.song.track(tr);
                        t.map(|t| target.format(t, target.denorm(t, q.value).unwrap_or(q.value))).unwrap_or_default()
                    };
                    let title = format!("{} at {}", name, fmt_pos(&self.song, q.beat));
                    self.hint(&pres, &title, &format!("{text}. Drag to move; double-click or right-click to delete."));
                }
            }
        }
    }

    /// A track's header in the Arrangement, laid out like the original's (measured on the
    /// person's picture at 100%): one row with a play button and the name on the track's
    /// colour (128 px), a dark field (87 px; the session clip playing on the track, or Main's
    /// output), the wide activator (number or letter), Solo, Arm (returns: Pre/Post) and a slim
    /// meter. Main shows its volume (teal) and pan (blue) there instead. A taller track adds the
    /// In/Out choosers under the field (with View > In/Out), volume, pan and sends under the
    /// buttons, and the automation lane switch under the name.
    fn arr_header(&mut self, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, tr: TrackRef, clip: Rect) {
        let Some(t) = self.song.track(tr).cloned() else { return };
        let sel = self.sel.track() == tr;
        let picked = self.header_picked(tr);
        p.rect_filled(r, 0.0, if sel { crate::theme::g(56) } else { WIN() });
        let vis = r.intersect(clip);
        if vis.height() <= 0.0 {
            return;
        }
        let x = r.left() + 1.0;
        let row_h = (r.height() - 2.0).clamp(6.0, 21.0);
        let top = r.top() + 1.0;
        // (as on the person's running copy of the original) the name column is the track's
        // colour all the way down; the middle column holds the In/Out choosers a row each;
        // the mixer column the activator, Solo and Arm, then volume and pan, then the sends
        let plate = Rect::from_min_size(pos2(x, top), vec2(128.0, (r.height() - 2.0).max(row_h)));
        let field = Rect::from_min_size(pos2(x + 134.0, top), vec2(87.0, row_h));
        let col_act = Rect::from_min_size(pos2(x + 230.0, top + 2.0), vec2(56.0, (row_h - 4.0).max(4.0)));
        let col_s = Rect::from_min_size(pos2(x + 292.0, top + 2.0), vec2(26.0, col_act.height()));
        let col_arm = Rect::from_min_size(pos2(x + 323.0, top + 2.0), vec2(26.0, col_act.height()));
        let meter = Rect::from_min_size(pos2(x + 354.0, top + 2.0), vec2(9.0, (r.height() - 6.0).max(col_act.height())));
        // the rows below the first: 21.5 apart, 17 high
        const ROW: f32 = 21.5;
        let row_y = |k: usize| top + 2.0 + k as f32 * ROW;
        let fits = |k: usize| row_y(k) + 17.0 <= r.bottom() - 1.0;
        let is_main = t.kind == TrackKind::Master;
        // (the theme's selection colour, as in the Session View - #1724)
        let fill = if picked { arr_sel_col() } else { rgb(t.color) };
        p.rect_filled(plate, 0.0, fill);
        let ink = crate::theme::on_fill(fill);
        // the whole header selects the track and opens its menu; the buttons sit on top
        let resp = crate::craftpress::press_sense(ui, Id::new(("arrhead", t.uid)), vis, &format!("Track Header: {}", t.name), Sense::CLICK);
        if resp.clicked() {
            let mods = ui.input(|i| i.modifiers);
            self.pick_track_header(tr, mods);
        }
        // like the original, a double-click shows or hides the track's devices (Rename is in
        // the menu and Ctrl+R)
        if resp.double_clicked() {
            self.toggle_track_devices(tr);
        }
        if resp.secondary_clicked() {
            self.pick_for_track_menu(tr);
        }
        egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| self.track_menu(ui, tr, true));
        // the grey part beside the name plate, where no control sits: an up-down cursor, and a
        // drag makes the track taller or shorter, as in the original (the controls drawn after
        // this sit on top and keep their clicks; a click here still picks the track)
        {
            let grey = Rect::from_min_max(pos2(plate.right() + 1.0, r.top()), r.max).intersect(vis);
            let gresp = ui.interact(grey, Id::new(("arrhead_h", t.uid)), Sense::CLICK | Sense::DRAG);
            if gresp.hovered() || gresp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            if !self.drag_lane_height(&gresp, t.uid, r.height() + 1.0) && gresp.clicked() {
                let mods = ui.input(|i| i.modifiers);
                self.pick_track_header(tr, mods);
            }
            if gresp.secondary_clicked() {
                self.pick_for_track_menu(tr);
            }
            egui::Popup::context_menu(&gresp).style(crate::menus::dark_menu).show(|ui| self.track_menu(ui, tr, true));
            self.hint(&gresp, &t.name, "Drag up or down to make the track shorter or taller (double-click: back to its usual height). Click to select the track; right-click for its menu.");
        }
        let info = t.info.clone();
        self.hint(&resp, &t.name, if info.is_empty() { "Click to select the track (Ctrl or Shift to pick more); right-click for its menu. Drag the lower edge to make the track taller." } else { &info });
        // the fold button: a ring with a triangle, down while the track is open (tall), right
        // while folded to one row; a group's folds its tracks away
        let pc = pos2(plate.left() + 11.0, top + row_h * 0.5);
        let rad = (row_h * 0.36).min(7.5);
        let uid = t.uid;
        let folded = if t.is_group { t.group_folded } else { r.height() <= crate::als::FOLDED_LANE_H + 0.5 };
        let pr = Rect::from_center_size(pc, vec2(rad * 2.0 + 4.0, row_h));
        let presp = crate::craftpress::press_sense(ui, Id::new(("arrfold", uid)), pr.intersect(clip), &format!("{}: {}", if t.is_group { "Fold Group" } else { "Fold Track" }, t.name), Sense::CLICK);
        p.circle_stroke(pc, rad, Stroke::new(1.3, ink));
        let s = rad * 0.52;
        let tri = if folded {
            vec![pos2(pc.x - s * 0.55, pc.y - s), pos2(pc.x + s * 0.95, pc.y), pos2(pc.x - s * 0.55, pc.y + s)]
        } else {
            vec![pos2(pc.x - s, pc.y - s * 0.55), pos2(pc.x + s, pc.y - s * 0.55), pos2(pc.x, pc.y + s * 0.95)]
        };
        p.add(egui::Shape::convex_polygon(tri, ink, Stroke::NONE));
        // (a sweep across fold buttons folds - or opens - every track it passes)
        if let Some(fold) = crate::widgets::paint_toggle(ui, &presp, "arr_fold", folded) {
            if t.is_group {
                if let Some(tt) = self.song.track_mut(tr) {
                    tt.group_folded = fold;
                }
                self.changed();
            } else if !fold {
                let open = match t.kind {
                    TrackKind::Midi | TrackKind::Audio => lane_h(t.kind),
                    _ => 68.0,
                };
                if open == lane_h(t.kind) {
                    self.lane_h.remove(&uid);
                } else {
                    self.lane_h.insert(uid, open);
                }
            } else {
                self.lane_h.insert(uid, crate::als::FOLDED_LANE_H);
            }
        }
        if t.is_group {
            self.hint(&presp, "Fold Group", "Folds the group shut to hide its tracks, or opens it to show them.");
        } else {
            self.hint(&presp, "Fold Track", "Folds the track to a single row, or opens it to its full height with more of its controls.");
        }
        // the name, after any group stripes
        let mut name_x = plate.left() + 22.0;
        if let TrackRef::Track(ti) = tr {
            let mut groups_in: Vec<[u8; 3]> = self.song.ancestors(ti).iter().filter_map(|g| self.song.tracks.iter().find(|o| o.uid == *g)).map(|o| o.color).collect();
            groups_in.reverse();
            for (k, gc) in groups_in.iter().enumerate() {
                p.rect_filled(Rect::from_min_size(plate.min + vec2(k as f32 * 3.0, 0.0), vec2(3.0, plate.height())), 0.0, shade(rgb(*gc), 0.75));
            }
            name_x += groups_in.len() as f32 * 3.0;
        }
        let shown = if t.frozen.is_some() { format!("{} (Frozen)", t.name) } else { t.name.clone() };
        let name_row = Rect::from_min_size(plate.min, vec2(plate.width(), row_h));
        p.with_clip_rect(name_row.intersect(clip)).text(pos2(name_x, name_row.center().y), Align2::LEFT_CENTER, &shown, egui::FontId::proportional(13.0), ink);

        let mut nt = t.clone();
        let mut changed = false;
        let mut solo_alone = false;
        let midi = t.kind == TrackKind::Midi;
        let has_inst = t.devices.iter().any(|d| d.is_instrument());
        // a MIDI track without an instrument makes no sound: no volume, pan or sends
        let sounding = !(midi && !has_inst);
        let io_row = |k: usize| Rect::from_min_size(pos2(field.left(), row_y(k)), vec2(field.width(), 17.0));
        let empty_field = |p: &egui::Painter, fr: Rect| {
            p.rect_filled(fr, crate::theme::rr(1.0), crate::theme::g(24));
            p.rect_filled(fr.shrink(1.0), crate::theme::rr(1.0), crate::theme::g(44));
        };

        // the middle column
        let mut io_k = 0usize;
        if is_main {
            // Main's output pair, with a small meter glyph at the left like the original
            let fr0 = io_row(0);
            let fp = p.with_clip_rect(fr0.intersect(clip));
            for k in 0..2 {
                fp.rect_filled(Rect::from_min_size(pos2(fr0.left() + 4.0 + k as f32 * 3.0, fr0.top() + 3.0), vec2(2.0, fr0.height() - 6.0)), 0.0, crate::theme::g(30));
            }
            let pairs = (self.engine.channels / 2).max(1);
            let pair_name = |k: usize| format!("{}/{}", k * 2 + 1, k * 2 + 2);
            let mut outs: Vec<String> = (0..pairs).map(pair_name).collect();
            outs.push(crate::model::SURROUND_OUT.to_string());
            outs.extend(["-", "Configure..."].map(String::from));
            let now = if self.song.surround { crate::model::SURROUND_OUT.to_string() } else { pair_name(self.song.main_out as usize) };
            let fr = Rect::from_min_max(pos2(fr0.left() + 12.0, fr0.top()), fr0.max);
            if fr.intersects(clip)
                && let Some(v) = self.io_drop(ui, &fp, fr, clip, ("arr_mainout", 0), &now, &outs, false) {
                    if v == crate::model::SURROUND_OUT {
                        self.song.surround = true;
                        self.song.main_out = 0;
                        self.changed();
                    } else if let Some(k) = (0..pairs).find(|k| pair_name(*k) == v) {
                        self.song.main_out = k as u8;
                        self.song.surround = false;
                        self.changed();
                    }
                }
        } else {
            // the session clip this track plays instead of its arrangement (or, stopped there,
            // a lit field): a click hands the track back to the arrangement
            let playing = self.rv.tracks.get(&uid).and_then(|v| v.playing);
            let off = self.rv.tracks.get(&uid).is_some_and(|v| v.arr_off || v.playing.is_some());
            if off && !t.is_group && fits(0) {
                let fr = io_row(0);
                let fp = p.with_clip_rect(fr.intersect(clip));
                let shown_clip = match (tr, playing) {
                    (TrackRef::Track(ti), Some(ps)) => self.song.tracks[ti].slots.get(ps.slot).and_then(|c| c.as_ref()).map(|c| (c.color, c.name.clone())),
                    _ => None,
                };
                if let Some((cc, cn)) = shown_clip {
                    fp.rect_filled(fr, crate::theme::rr(1.0), rgb(cc));
                    play_triangle(&fp, pos2(fr.left() + 7.0, fr.center().y), 7.0, GREEN);
                    fp.text(pos2(fr.left() + 14.0, fr.center().y), Align2::LEFT_CENTER, &cn, tiny(), crate::theme::on_fill(rgb(cc)));
                } else {
                    fp.rect_filled(fr, crate::theme::rr(1.0), shade(ACCENT(), 0.55));
                    fp.text(fr.center(), Align2::CENTER_CENTER, "Back to Arr.", tiny(), crate::theme::on_fill(shade(ACCENT(), 0.55)));
                }
                fp.rect_stroke(fr, crate::theme::rr(1.0), Stroke::new(1.0, ACCENT()), egui::StrokeKind::Inside);
                let bresp = crate::craftpress::press_sense(ui, Id::new(("arrback", uid)), fr.intersect(clip), &format!("Back to Arrangement: {}", t.name), Sense::CLICK);
                if bresp.clicked() {
                    self.engine.lock().back_to_arrangement_track(uid);
                }
                self.hint(&bresp, "Back to Arrangement", "This track plays a clip from the Session View (or was stopped there) instead of its arrangement. Click to let it play the arrangement again.");
                io_k = 1;
            }
            let io_on = self.show_io && !folded;
            match t.kind {
                TrackKind::Midi | TrackKind::Audio if io_on && !t.is_group => {
                    let (ins, cur_in, outs, cur_out, fixed) = self.io_lists(tr);
                    if fits(io_k) {
                        if let Some(v) = self.io_drop(ui, p, io_row(io_k), clip, ("arr_in", uid), &cur_in, &ins, false) {
                            nt.input = if v == "All Ins" || v == "Ext. In" { String::new() } else { v };
                            changed = true;
                        }
                        io_k += 1;
                    }
                    if fits(io_k) {
                        // the input's channel: MIDI channels, or the sound card's inputs
                        let fr = io_row(io_k);
                        if midi {
                            let mut ch: Vec<String> = vec!["All Channels".into()];
                            ch.extend((1..=16).map(|k| format!("Ch. {k}")));
                            let cur = if t.in_ch == 0 { "All Channels".to_string() } else { format!("Ch. {}", t.in_ch) };
                            if let Some(v) = self.io_drop(ui, p, fr, clip, ("arr_inch", uid), &cur, &ch, false) {
                                nt.in_ch = v.strip_prefix("Ch. ").and_then(|n| n.parse().ok()).unwrap_or(0);
                                changed = true;
                            }
                        } else {
                            let chs: Vec<String> = ["1/2", "1", "2"].map(String::from).to_vec();
                            let cur = chs.get(t.in_ch.min(2) as usize).cloned().unwrap_or_else(|| "1/2".into());
                            let ext = crate::engine::ext_input(&t);
                            if let Some(v) = self.io_drop(ui, p, fr, clip, ("arr_inch", uid), &cur, &chs, !ext) {
                                nt.in_ch = chs.iter().position(|c| *c == v).unwrap_or(0) as u8;
                                changed = true;
                            }
                        }
                        io_k += 1;
                    }
                    if fits(io_k) {
                        // monitoring: In / Auto / Off
                        let mut bx = field.left();
                        for (lab, code, bw) in [("In", 0u8, 24.0), ("Auto", 1, 36.0), ("Off", 2, 25.0)] {
                            let br = Rect::from_min_size(pos2(bx, row_y(io_k)), vec2(bw, 17.0));
                            let on = t.monitor == code;
                            if br.intersects(clip) && toggle_named(ui, Id::new(("arrmon", uid, code)), br, on, lab, &format!("Monitor {lab}: {}", t.name), ACCENT()).on_hover_text("Monitor: In always, Auto when armed, Off never").clicked() {
                                nt.monitor = code;
                                changed = true;
                            }
                            bx += bw + 1.0;
                        }
                        io_k += 1;
                    }
                    if fits(io_k) {
                        if let Some(v) = self.io_drop(ui, p, io_row(io_k), clip, ("arr_out", uid), &cur_out, &outs, fixed) {
                            nt.output = if v == "Main" || v == "No Output" { String::new() } else { v };
                            changed = true;
                        }
                        io_k += 1;
                    }
                    if fits(io_k) {
                        // the output's channel: a MIDI port's channel, Ext. Out's pair, Track
                        // In; no box at all for Main, No Output or Sends Only (an empty grey box
                        // read as drawn wrong)
                        let fr = io_row(io_k);
                        let (items, cur, dim) = self.out_channels(tr);
                        if !items.is_empty()
                            && let Some(v) = self.io_drop(ui, p, fr, clip, ("arr_outch", uid), &cur, &items, dim)
                            && crate::session::set_out_channel(&mut nt, &v)
                        {
                            changed = true;
                        }
                    }
                }
                _ if io_on => {
                    // a group or a return: an empty row, then where it goes
                    if io_k == 0 && fits(0) {
                        empty_field(p, io_row(0));
                        io_k = 1;
                    }
                    if fits(io_k) {
                        let (_, _, outs, cur_out, fixed) = self.io_lists(tr);
                        let outs = if matches!(tr, TrackRef::Return(_)) { ["Ext. Out", "Configure...", "-", "Main", "-", "Sends Only"].map(String::from).to_vec() } else { outs };
                        if let Some(v) = self.io_drop(ui, p, io_row(io_k), clip, ("arr_out", uid), &cur_out, &outs, fixed) {
                            nt.output = if v == "Main" || v == "No Output" { String::new() } else { v };
                            changed = true;
                        }
                    }
                }
                _ => {
                    if io_k == 0 && fits(0) {
                        empty_field(p, io_row(0));
                    }
                }
            }
        }

        // the mixer column
        let wide = Rect::from_min_max(col_s.min, col_arm.max);
        if !sounding && !t.is_group {
            // (as on the original: a MIDI track with nothing to mix shows a lighter blank)
            let blank = Rect::from_min_max(pos2(col_act.left() - 3.0, r.top() + 1.0), pos2(col_arm.right() + 3.0, r.bottom() - 1.0));
            p.rect_filled(blank.intersect(clip), 0.0, crate::theme::g(70));
        }
        if is_main {
            // volume, and the cue (preview) volume in blue
            let vr = Rect::from_min_size(col_act.min, vec2(col_act.width(), 17.0));
            if self.vol_bar(ui, p, Id::new(("arrvol", uid)), vr, clip, &mut nt.volume_db, crate::theme::level_bar(), ("Track Volume", "Drag sideways (or up and down) to change the volume; double-click for 0 dB.")) {
                changed = true;
            }
            let cr = Rect::from_min_size(wide.min, vec2(wide.width(), 17.0));
            let mut cue = self.song.cue_db;
            if self.vol_bar(ui, p, Id::new("arrcue"), cr, clip, &mut cue, crate::theme::knob_or(Color32::from_rgb(70, 120, 220)), ("Cue Volume", "How loud the browser's previews play. Drag to change; double-click for 0 dB.")) {
                self.song.cue_db = cue;
                self.changed();
            }
            if fits(1) {
                let pr2 = Rect::from_min_size(pos2(wide.left(), row_y(1)), vec2(wide.width(), 17.0));
                if self.pan_or_split(ui, p, uid, pr2, clip, &mut nt) {
                    changed = true;
                }
            }
        } else {
            let num = crate::model::track_number(tr);
            // (sweeping across them sets every one the same way, as the first press did)
            if col_act.intersects(clip) {
                let r = toggle_named(ui, Id::new(("aact", uid)), col_act, !t.mute, &num, &format!("Track Activator: {}", t.name), ACCENT()).on_hover_text("Track Activator");
                if let Some(on) = crate::widgets::paint_toggle(ui, &r, "track_on", !t.mute) {
                    nt.mute = !on;
                    changed = true;
                }
            }
            if col_s.intersects(clip) {
                let r = toggle_named(ui, Id::new(("asolo", uid)), col_s, t.solo, "S", &format!("Solo: {}", t.name), SOLO()).on_hover_text("Solo");
                if let Some(on) = crate::widgets::paint_toggle(ui, &r, "track_solo", t.solo) {
                    // (the press is exclusive like the mixer's Solo and the S key, unless Ctrl is
                    // held; a sweep on from it adds the tracks it passes - #681)
                    solo_alone = on && ui.input(|i| i.pointer.primary_pressed() && !i.modifiers.command) && r.is_pointer_button_down_on();
                    nt.solo = on;
                    changed = true;
                }
            }
            match tr {
                TrackRef::Return(k) => {
                    // where the tracks' sends to this return are taken
                    let pre = t.send_pre;
                    let (lab, on_col) = if pre { ("Pre", crate::theme::pre()) } else { ("Post", MAIN_ORANGE()) };
                    if col_arm.intersects(clip) && toggle_named(ui, Id::new(("aprepost", k)), col_arm, true, lab, &format!("Send {} {lab}", crate::model::return_letter(k)), on_col).on_hover_text("Sends to this return: Post (after the track's fader) or Pre (before it). Click to switch.").clicked() {
                        nt.send_pre = !nt.send_pre;
                        changed = true;
                    }
                }
                // (no Arm on a group, nor on a frozen track: what it recorded was lost at
                // Unfreeze - #672)
                _ if !t.is_group
                    && t.frozen.is_none()
                    && col_arm.intersects(clip) => {
                        let aresp = toggle_named(ui, Id::new(("aarm", uid)), col_arm, t.arm, "", &format!("Arm: {}", t.name), RED);
                        let c = col_arm.center();
                        let on = t.arm;
                        let gcol = if on { crate::theme::on_fill(RED) } else { TEXT() };
                        p.circle_filled(c, 4.2, gcol);
                        if midi {
                            let bg = if on { RED } else { PANEL2() };
                            let pts: Vec<egui::Pos2> = std::iter::once(c)
                                .chain((0..=8).map(|k| {
                                    let a = std::f32::consts::PI + k as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
                                    c + vec2(a.cos(), a.sin()) * 2.9
                                }))
                                .collect();
                            p.add(egui::Shape::convex_polygon(pts, bg, Stroke::NONE));
                        }
                        if aresp.on_hover_text("Arm Recording").clicked() {
                            nt.arm = !nt.arm;
                            changed = true;
                        }
                    }
                _ => {}
            }
            // a taller track: volume (teal) and pan, then the sends two to a row
            if sounding && fits(1) {
                let vr = Rect::from_min_size(pos2(col_act.left(), row_y(1)), vec2(col_act.width(), 17.0));
                if self.vol_bar(ui, p, Id::new(("arrvol", uid)), vr, clip, &mut nt.volume_db, crate::theme::level_bar(), ("Track Volume", "Drag sideways (or up and down) to change the track's volume; double-click for 0 dB.")) {
                    changed = true;
                }
                let pr2 = Rect::from_min_size(pos2(wide.left(), row_y(1)), vec2(wide.width(), 17.0));
                if self.pan_or_split(ui, p, uid, pr2, clip, &mut nt) {
                    changed = true;
                }
                if !matches!(tr, TrackRef::Return(_)) {
                    // (the row as wide as the volume and pan above it: it stopped at the Solo
                    // column, short of the arm column the rows above reach)
                    let half = (wide.right() - col_act.left() - 2.0) * 0.5;
                    for k in 0..self.song.returns.len().min(nt.sends.len()) {
                        let rk = 2 + k / 2;
                        if !fits(rk) {
                            break;
                        }
                        let sx = col_act.left() + (k % 2) as f32 * (half + 2.0);
                        let sr = Rect::from_min_size(pos2(sx, row_y(rk)), vec2(half, 17.0));
                        let letter = crate::model::return_letter(k);
                        if self.send_bar(ui, p, Id::new(("arrsend", uid, k)), sr, clip, &mut nt.sends[k], letter) {
                            changed = true;
                        }
                    }
                }
            }
            // the bottom-left corner of the name plate, as in the original: the take lanes switch
            // (a ring with three lines - shown when the track has take lanes, lit while they show)
            // and beside it the automation lane switch (AbleCraft's own, shown while the pointer
            // is over the header or the lane is open)
            let corner_y = plate.bottom() - 18.0;
            let mut corner_x = plate.left() + 4.0;
            if !folded && fits(1) && let TrackRef::Track(ti) = tr
                && (!t.takes.is_empty() || t.show_takes) {
                    let tk = Rect::from_min_size(pos2(corner_x, corner_y), vec2(16.0, 16.0));
                    if tk.intersects(clip) {
                        let tresp = crate::craftpress::press_sense(ui, Id::new(("atakes", uid)), tk, &format!("Show/Hide Take Lanes: {}", t.name), Sense::CLICK);
                        let c = tk.center();
                        let ink = crate::theme::on_fill(fill);
                        if tresp.hovered() || t.show_takes {
                            p.circle_stroke(c, 7.0, Stroke::new(1.2, ink));
                        }
                        for k in -1..=1 {
                            let y = c.y + k as f32 * 3.0;
                            p.line_segment([pos2(c.x - 3.5, y), pos2(c.x + 3.5, y)], Stroke::new(1.2, ink));
                        }
                        if tresp.clicked() {
                            nt.show_takes = !nt.show_takes;
                            changed = true;
                            let _ = ti;
                        }
                        self.hint(&tresp, "Show/Hide Take Lanes", &format!("Shows or hides this track's take lanes ({}).", crate::commands::keys("view.take_lanes")));
                    }
                    corner_x += 20.0;
                }
            let auto_on = self.auto_show.contains(&uid);
            if !folded && fits(1) && (auto_on || ui.input(|i| i.pointer.hover_pos()).is_some_and(|pp| vis.contains(pp))) {
                let au = Rect::from_min_size(pos2(corner_x, corner_y + 0.5), vec2(18.0, 15.0));
                if au.intersects(clip)
                    && toggle_named(ui, Id::new(("aauto", uid)), au, auto_on, "A", &format!("Automation Lane: {}", t.name), SEL()).on_hover_text("Show or hide this track's automation lane").clicked() {
                        if auto_on {
                            self.auto_show.remove(&uid);
                        } else {
                            let dflt = self.auto_default_target(tr);
                            self.auto_show.insert(uid);
                            self.auto_sel.entry(uid).or_insert(dflt);
                        }
                    }
            }
        }
        // the meter: MIDI activity as a column of dots on a MIDI track without an instrument,
        // two slim bars the track's height on the others
        if meter.intersects(clip) {
            let m = self.meters.get(&uid).copied().unwrap_or([0.0; 2]);
            let mp = p.with_clip_rect(meter.expand(1.0).intersect(clip));
            if !sounding {
                let lv = ((soundcraft_dsp::gain_to_db(m[0].max(m[1])) + 60.0) / 60.0).clamp(0.0, 1.0);
                let n = ((meter.height() - 2.0) / 10.0).floor().max(1.0) as usize;
                for k in 0..n {
                    let cy = meter.bottom() - 4.0 - k as f32 * 10.0;
                    let lit = (k as f32 + 0.5) / n as f32 <= lv;
                    mp.circle_filled(pos2(meter.center().x, cy), 3.4, if lit { GREEN } else { crate::theme::g(26) });
                }
            } else {
                // the mixer's meter: two bars of exactly the same width, peak-hold lines (drawn
                // with the header's clipped painter: the lanes scroll under the ruler)
                crate::widgets::stereo_meter(ui, mp.clip_rect(), &format!("Level: {}", t.name), egui::Id::new(("arr meter", t.uid)), Rect::from_min_size(meter.min, vec2(7.0, meter.height())), m, None, false);
            }
        }
        if changed {
            // arming is exclusive like the mixer's, unless Ctrl is held
            if nt.arm && !t.arm && !ui.input(|i| i.modifiers.command) {
                for o in &mut self.song.tracks {
                    o.arm = false;
                }
            }
            if solo_alone {
                for o in self.song.tracks.iter_mut().chain(self.song.returns.iter_mut()) {
                    o.solo = false;
                }
            }
            if let Some(d) = self.song.track_mut(tr) {
                // (the take lanes switch too: it was left out, so the button did nothing - #668)
                d.show_takes = nt.show_takes;
                d.mute = nt.mute;
                d.solo = nt.solo;
                d.arm = nt.arm;
                d.volume_db = nt.volume_db;
                d.pan = nt.pan;
                d.split_pan = nt.split_pan;
                d.pan_l = nt.pan_l;
                d.pan_r = nt.pan_r;
                d.sends = nt.sends.clone();
                d.input = nt.input.clone();
                d.output = nt.output.clone();
                d.monitor = nt.monitor;
                d.send_pre = nt.send_pre;
                d.in_ch = nt.in_ch;
                d.out_ch = nt.out_ch;
            }
            self.write_rides(&[(t.uid, t.volume_db, t.pan)]);
            self.changed();
        }
    }

    /// A drag on a track's lane height (the lane's lower edge, the header's grey area): dragged,
    /// track `uid`'s lane becomes `from` plus the drag, within `LANE_H`; double-clicked, it goes
    /// back to its usual height. Whether it was double-clicked.
    fn drag_lane_height(&mut self, resp: &egui::Response, uid: u64, from: f32) -> bool {
        if resp.dragged() {
            self.lane_h.insert(uid, (from + resp.drag_delta().y).clamp(*LANE_H.start(), *LANE_H.end()));
        }
        let reset = resp.double_clicked();
        if reset {
            self.lane_h.remove(&uid);
        }
        reset
    }

    /// A horizontal volume field (drag sideways, double-click for 0 dB), filled in `col`.
    #[allow(clippy::too_many_arguments)]
    fn vol_bar(&mut self, ui: &mut egui::Ui, p: &egui::Painter, id: Id, r: Rect, clip: Rect, db: &mut f32, col: Color32, hint: (&str, &str)) -> bool {
        if !r.intersects(clip) {
            return false;
        }
        let resp = ui.interact(r.intersect(clip), id, Sense::CLICK | Sense::DRAG);
        let mut changed = false;
        if let Some(x) = drag_or_reset(&resp, *db, |v, d| v + d.x * 0.4 - d.y * 0.4, -70.0..=6.0, 0.0) {
            *db = x;
            changed = true;
        }
        p.rect_filled(r, crate::theme::rr(1.0), crate::theme::g(26));
        let f = volume_norm(*db);
        p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * f, r.height())), crate::theme::rr(1.0), col);
        // the value reads on whatever lies under it: the bar's colour or the empty field
        let under = if r.left() + r.width() * f >= r.center().x { col } else { crate::theme::g(26) };
        p.text(r.center(), Align2::CENTER_CENTER, header_db(*db), tiny(), crate::theme::on_fill(under));
        self.hint(&resp, hint.0, hint.1);
        changed
    }

    /// The track's pan in a header: one bar, or with Split Stereo Pan two half bars (left and
    /// right channel). Right-click switches the mode, as on the mixer's pan knob.
    fn pan_or_split(&mut self, ui: &mut egui::Ui, p: &egui::Painter, uid: u64, r: Rect, clip: Rect, nt: &mut Track) -> bool {
        let mut changed = false;
        let hit = ui.interact(r.intersect(clip), Id::new(("arrpanmode", uid)), Sense::hover());
        if nt.split_pan {
            let half = (r.width() - 2.0) * 0.5;
            let lr = Rect::from_min_size(r.min, vec2(half, r.height()));
            let rr = Rect::from_min_size(pos2(r.left() + half + 2.0, r.top()), vec2(half, r.height()));
            changed |= self.pan_bar(ui, p, Id::new(("arrpanl", uid)), lr, clip, &mut nt.pan_l);
            changed |= self.pan_bar(ui, p, Id::new(("arrpanr", uid)), rr, clip, &mut nt.pan_r);
        } else {
            changed |= self.pan_bar(ui, p, Id::new(("arrpan", uid)), r, clip, &mut nt.pan);
        }
        // (the bars take the clicks; a right-click anywhere over them opens the mode menu)
        if hit.hovered() && ui.input(|i| i.pointer.secondary_clicked()) {
            ui.ctx().data_mut(|d| d.insert_temp(Id::new(("arrpanmenu", uid)), true));
        }
        let open: bool = ui.ctx().data(|d| d.get_temp(Id::new(("arrpanmenu", uid))).unwrap_or(false));
        if open {
            let mut close = false;
            egui::Area::new(Id::new(("arrpanmenu_a", uid))).order(egui::Order::Foreground).fixed_pos(r.left_bottom()).show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let lab = if nt.split_pan { "Stereo Pan Mode" } else { "Split Stereo Pan Mode" };
                    if ui.button(lab).clicked() {
                        nt.split_pan = !nt.split_pan;
                        changed = true;
                        close = true;
                    }
                });
            });
            if close || ui.input(|i| i.pointer.primary_clicked() && !i.pointer.hover_pos().is_some_and(|pp| r.expand(40.0).contains(pp))) || crate::craftui::escape_pressed(ui.ctx()) {
                ui.ctx().data_mut(|d| d.insert_temp(Id::new(("arrpanmenu", uid)), false));
            }
        }
        changed
    }

    /// A horizontal pan field: blue, with a mark at the pan position; double-click centres it.
    #[allow(clippy::too_many_arguments)]
    fn pan_bar(&mut self, ui: &mut egui::Ui, p: &egui::Painter, id: Id, r: Rect, clip: Rect, pan: &mut f32) -> bool {
        if !r.intersects(clip) {
            return false;
        }
        let resp = ui.interact(r.intersect(clip), id, Sense::CLICK | Sense::DRAG);
        let mut changed = false;
        if let Some(x) = drag_or_reset(&resp, *pan, |v, d| v + (d.x - d.y) / 100.0, -1.0..=1.0, 0.0) {
            *pan = x;
            changed = true;
        }
        // (as on the original: a grey field reading C, 25L or 25R, blue from the centre out)
        let blue = crate::theme::knob_or(Color32::from_rgb(58, 110, 200));
        let bg = crate::theme::g(38);
        p.rect_filled(r, crate::theme::rr(1.0), bg);
        if pan.abs() > 0.005 {
            let mx = r.left() + r.width() * (*pan * 0.5 + 0.5);
            let (x0, x1) = if mx < r.center().x { (mx, r.center().x) } else { (r.center().x, mx) };
            p.rect_filled(Rect::from_min_max(pos2(x0, r.top()), pos2(x1, r.bottom())), 0.0, blue);
        }
        p.text(r.center(), Align2::CENTER_CENTER, fmt_pan(*pan), tiny(), crate::theme::on_fill(bg));
        self.hint(&resp, "Track Panorama", "Drag sideways to pan the track left or right; double-click to centre it.");
        changed
    }

    /// A horizontal send field for return `letter` (0..1), drag to change, double-click for none.
    #[allow(clippy::too_many_arguments)]
    fn send_bar(&mut self, ui: &mut egui::Ui, p: &egui::Painter, id: Id, r: Rect, clip: Rect, v: &mut f32, letter: char) -> bool {
        if !r.intersects(clip) {
            return false;
        }
        let resp = ui.interact(r.intersect(clip), id, Sense::CLICK | Sense::DRAG);
        let mut changed = false;
        if let Some(x) = drag_or_reset(&resp, *v, |v, d| v + (d.x - d.y) / 120.0, 0.0..=1.0, 0.0) {
            *v = x;
            changed = true;
        }
        // (as on the original: a grey field with the send in dB, "-∞" for none)
        let bg = crate::theme::g(38);
        let fillc = shade(ACCENT(), 0.8);
        let fillw = r.width() * v.clamp(0.0, 1.0);
        p.rect_filled(r, crate::theme::rr(1.0), bg);
        p.rect_filled(Rect::from_min_size(r.min, vec2(fillw, r.height())), crate::theme::rr(1.0), fillc);
        let db = if *v <= 0.0 { -70.0 } else { soundcraft_dsp::gain_to_db(*v) };
        p.text(r.center(), Align2::CENTER_CENTER, header_db(db), tiny(), crate::theme::on_fill(if fillw >= r.width() * 0.5 { fillc } else { bg }));
        self.hint(&resp, &format!("Send {letter}: {}", header_db(db)), "How much of the track goes to this return track. Drag to change; double-click for none.");
        changed
    }
}

/// Adaptive grid: the smallest of 1/32 note, 1/16, ... 1 bar, 2 bars, ... whose lines stay at
/// least this far apart (Widest .. Narrowest) at `zoom` pixels per beat.
pub fn arr_adaptive_grid(zoom: f64, bar: f64, adapt: u8) -> f64 {
    let min_px = [64.0, 40.0, 24.0, 14.0, 7.0][adapt.min(4) as usize];
    let mut g = 0.125;
    while g * zoom < min_px && g < bar * 256.0 {
        // below a bar the steps halve note values; from a bar up they double bars
        g = if g < bar && g * 2.0 > bar { bar } else { g * 2.0 };
    }
    g
}

/// The fixed grid sizes offered in the arrangement's menu: (name, size, counted in bars?);
/// sizes below a bar are in beats (quarter notes).
pub const FIXED_GRIDS: [(&str, f64, bool); 9] = [
    ("8 Bars", 8.0, true),
    ("4 Bars", 4.0, true),
    ("2 Bars", 2.0, true),
    ("1 Bar", 1.0, true),
    ("1/2", 2.0, false),
    ("1/4", 1.0, false),
    ("1/8", 0.5, false),
    ("1/16", 0.25, false),
    ("1/32", 0.125, false),
];

/// A time on the time ruler: minutes:seconds, or with frames for the film/video formats.
pub fn fmt_ruler_time(secs: f64, fmt: u8) -> String {
    let s = secs.max(0.0);
    let m = (s / 60.0).floor() as i64;
    let sec = (s - m as f64 * 60.0).floor() as i64;
    match fmt {
        0 => format!("{m}:{sec:02}"),
        _ => {
            let fps = [24.0, 24.0, 25.0, 30.0, 29.97, 29.97][fmt.min(5) as usize];
            let f = ((s.fract()) * fps).floor() as i64;
            let sep = if fmt == 4 { ';' } else { ':' };
            format!("{m}:{sec:02}{sep}{f:02}")
        }
    }
}

/// The grid size as the original writes it under the lanes: whole notes as "n/1", shorter
/// steps as "1/n", triplets with a "T" ("1/8T").
pub fn grid_fraction(g: f64) -> String {
    let whole = g / 4.0;
    if whole >= 1.0 - 1e-6 {
        return format!("{}/1", whole.round() as i64);
    }
    let d = 1.0 / whole;
    if (d - d.round()).abs() < 1e-6 && (d.round() as i64).count_ones() == 1 {
        return format!("1/{}", d.round() as i64);
    }
    // a triplet step: 2/3 of a straight one
    let straight = 1.0 / (whole * 1.5);
    format!("1/{}T", straight.round() as i64)
}

static WAVE_ZOOM: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// How tall audio waveforms are drawn (1x = normal, up to 16x for quiet recordings).
pub fn wave_zoom() -> f32 {
    f32::from_bits(WAVE_ZOOM.load(std::sync::atomic::Ordering::Relaxed))
}

pub fn set_wave_zoom(z: f32) {
    WAVE_ZOOM.store(z.clamp(1.0, 16.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// An automation lane's choices for device `d` - each of its controls a lane can be kept by,
/// the first 256 (`detail::mappable_controls`: past them the one-byte number wrapped round onto
/// another control - #694). `name`: what to call it.
fn device_auto_choices(choices: &mut Vec<(AutoTarget, String)>, d: &crate::model::Device, name: &str) {
    if let Some(info) = d.info() {
        for (pi, pinfo) in crate::detail::mappable_controls(info.params) {
            choices.push((AutoTarget::Device { dev: d.uid, param: pi }, format!("{name}: {}", pinfo.name)));
        }
    }
}

#[cfg(test)]
mod auto_choice_tests {
    use super::*;

    /// A plug-in with 300 controls offers its first 256 for automation, each once: control 300
    /// was offered and automated control 44 (#694).
    #[test]
    fn automation_offers_only_the_controls_a_lane_can_keep() {
        let base = crate::fx::info("stereo_utility").unwrap();
        let params: Vec<soundcraft_dsp::ParamInfo> = (1..=300).map(|i| soundcraft_dsp::ParamInfo { id: Box::leak(format!("p{i}").into_boxed_str()), name: Box::leak(format!("Control {i}").into_boxed_str()), ..base.params[0].clone() }).collect();
        let id = "clap:test.three-hundred-controls-694";
        let info: &'static soundcraft_dsp::PluginInfo = Box::leak(Box::new(soundcraft_dsp::PluginInfo { id, params: Box::leak(params.into_boxed_slice()), ..base.clone() }));
        crate::plugins::STAND_IN.lock().unwrap().push(info);
        let mut s = crate::model::Song::empty();
        let mut d = s.device("stereo_utility").unwrap();
        d.kind = id.into();
        let mut choices = vec![];
        device_auto_choices(&mut choices, &d, "Many");
        assert_eq!(choices.len(), 256, "the first 256 controls");
        let mut targets: Vec<AutoTarget> = choices.iter().map(|c| c.0).collect();
        targets.dedup();
        assert_eq!(targets.len(), 256, "each control once - none wrapped onto another");
        assert!(choices.last().unwrap().1.ends_with("Control 256"));
    }
}

#[cfg(test)]
mod arr_grid_tests {
    use super::*;

    #[test]
    fn adaptive_grid_gets_finer_as_you_zoom_in_and_with_narrower_settings() {
        // 18 px per beat, 4/4: "Narrow" keeps lines at least 14 px apart -> one beat
        assert_eq!(arr_adaptive_grid(18.0, 4.0, 3), 1.0);
        // zoomed far in, the grid reaches 1/32 notes
        assert_eq!(arr_adaptive_grid(200.0, 4.0, 4), 0.125);
        // widest is never finer than narrowest
        for z in [2.0, 9.0, 30.0, 120.0] {
            assert!(arr_adaptive_grid(z, 4.0, 0) >= arr_adaptive_grid(z, 4.0, 4));
        }
        // in 3/4 the step above a beat-and-a-half is one whole bar
        assert_eq!(arr_adaptive_grid(5.0, 3.0, 3), 3.0);
    }

    #[test]
    fn grid_readout_like_the_original() {
        assert_eq!(grid_fraction(8.0), "2/1");
        assert_eq!(grid_fraction(4.0), "1/1");
        assert_eq!(grid_fraction(1.0), "1/4");
        assert_eq!(grid_fraction(0.25), "1/16");
        assert_eq!(grid_fraction(2.0 / 3.0), "1/4T");
    }

    #[test]
    fn time_ruler_labels() {
        assert_eq!(fmt_ruler_time(0.0, 0), "0:00");
        assert_eq!(fmt_ruler_time(70.0, 0), "1:10");
        assert_eq!(fmt_ruler_time(10.5, 3), "0:10:15");
        assert_eq!(fmt_ruler_time(10.5, 4), "0:10;14");
    }
}

#[cfg(test)]
mod header_value_tests {
    use super::*;

    #[test]
    fn header_levels_read_like_the_original() {
        assert_eq!(header_db(0.0), "0.0", "as the mixer writes it");
        assert_eq!(header_db(-6.0), "-6.0");
        assert_eq!(header_db(-70.0), "-\u{221e}");
        assert_eq!(header_db(3.24), "3.2");
        assert_eq!(fmt_pan(0.0), "C");
        assert_eq!(fmt_pan(-0.5), "25L");
    }
}

/// A short loop in a very long arrangement clip, scrolled far into it: the loop seams are
/// drawn from the first pass on screen, at most 512, not every one from the clip's start (#67).
#[cfg(test)]
mod loop_seam_tests {
    use super::*;
    use crate::model::Clip;

    #[test]
    fn far_into_a_long_looped_clip_the_seams_are_bounded() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let mut c = Clip::midi("loop", [0, 0, 0], 1.0);
        c.looping = true;
        app.song.tracks[a].arrangement.push(ArrClip::new(0.0, 400_000.0, c));
        app.finish_edit();
        app.arr_scroll = 399_000.0;
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1400.0, 700.0));
        let ctx = egui::Context::default();
        let mut shapes = 0;
        for k in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput { time: Some(k as f64 * 0.05), screen_rect: Some(area), ..Default::default() }, |ui| app.arrange_view(ui));
            out.textures_delta.clear();
            shapes = out.shapes.len();
        }
        assert!(shapes < 20_000, "a bounded number of seams: {shapes} shapes");
    }
}

/// Dragging a clip through the real Arrangement view (headless, with pointer events): a clip
/// moved onto another track and then sideways leaves that track's own automation where it was
/// (#540); and, on its own track, it carries only the points it sat on (#161).
#[cfg(test)]
mod clip_drag_view_tests {
    use super::*;
    use crate::model::{AutoLane, AutoPoint, Clip};

    /// Runs one frame of the Arrangement with `events`.
    fn frame(app: &mut App, ctx: &egui::Context, k: usize, events: Vec<egui::Event>) {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1400.0, 700.0));
        let input = egui::RawInput { events, time: Some(k as f64 * 0.05), screen_rect: Some(area), focused: true, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.arrange_view(ui));
        out.textures_delta.clear();
    }

    fn lane_of(app: &App, ti: usize) -> egui::Rect {
        app.drop_zones.iter().find(|(_, t)| matches!(t, crate::app::DropTarget::ArrLane(i, _) if *i == ti)).map(|(r, _)| *r).expect("the lane is shown")
    }

    /// Two clips picked together on two tracks, each with a volume point under it, dragged two
    /// beats right: both points move with their clips - only the grabbed clip's moved (#723).
    #[test]
    fn picked_clips_dragged_together_take_their_automation() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        app.lock_envelopes = false;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let b = app.song.add_track(TrackKind::Midi, 1);
        let pts = || vec![AutoPoint { beat: 0.0, value: 0.2, curve: 0.0 }, AutoPoint { beat: 4.0, value: 0.5, curve: 0.0 }, AutoPoint { beat: 12.0, value: 0.2, curve: 0.0 }];
        for t in [a, b] {
            app.song.tracks[t].auto = vec![AutoLane { target: AutoTarget::Volume, points: pts(), unlinked: 0.0 }];
            app.song.tracks[t].arrangement.push(ArrClip::new(2.0, 4.0, Clip::midi("c", [0, 0, 0], 4.0)));
        }
        app.arr_scroll = 0.0;
        app.finish_edit();
        let ctx = egui::Context::default();
        let mut k = 0;
        frame(&mut app, &ctx, k, vec![]);
        k += 1;
        frame(&mut app, &ctx, k, vec![]);
        *app.sel.multi_mut() = vec![(a, 0), (b, 0)];
        app.sel.set_clip(Some(ClipSel::Arr(a, 0)));
        let la = lane_of(&app, a);
        let (scroll, zoom) = (app.arr_scroll as f64, app.arr_zoom);
        let x_of = |beat: f64| la.left() + ((beat - scroll) as f32) * zoom;
        // (by the title: a drag begun in the body selects time - #796)
        let start = egui::pos2(x_of(4.0), la.top() + 8.0);
        let button = crate::testui::button;
        k += 1;
        frame(&mut app, &ctx, k, vec![egui::Event::PointerMoved(start)]);
        k += 1;
        frame(&mut app, &ctx, k, vec![button(start, true)]);
        let mut end = start;
        for s in 1..=6 {
            end = egui::pos2(start.x + (x_of(6.0) - x_of(4.0)) * s as f32 / 6.0, start.y);
            k += 1;
            frame(&mut app, &ctx, k, vec![egui::Event::PointerMoved(end)]);
        }
        k += 1;
        frame(&mut app, &ctx, k, vec![button(end, false)]);
        k += 1;
        frame(&mut app, &ctx, k, vec![]);
        // (as far as the drag took them: a drag starts after a few pixels, so the grab is a
        // little later than the press)
        let moved = app.song.tracks[a].arrangement[0].start - 2.0;
        assert!(moved >= 1.0 - 1e-9, "the clips moved: {moved}");
        for t in [a, b] {
            assert!((app.song.tracks[t].arrangement[0].start - (2.0 + moved)).abs() < 1e-9, "track {t}'s clip moved with the other");
            let beats: Vec<f64> = app.song.tracks[t].auto[0].points.iter().map(|q| q.beat).collect();
            assert!(beats.iter().any(|x| (x - (4.0 + moved)).abs() < 1e-9) && !beats.contains(&4.0), "track {t}'s point moved with its clip by {moved}: {beats:?}");
        }
    }

    #[test]
    fn a_clip_dragged_to_another_track_leaves_its_automation_alone() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let b = app.song.add_track(TrackKind::Midi, 1);
        let pts = |v: f32| vec![AutoPoint { beat: 0.0, value: 0.2, curve: 0.0 }, AutoPoint { beat: 4.0, value: v, curve: 0.0 }, AutoPoint { beat: 12.0, value: 0.2, curve: 0.0 }];
        app.song.tracks[a].auto = vec![AutoLane { target: AutoTarget::Volume, points: pts(0.5), unlinked: 0.0 }];
        app.song.tracks[b].auto = vec![AutoLane { target: AutoTarget::Volume, points: pts(0.5), unlinked: 0.0 }];
        app.song.tracks[a].arrangement.push(ArrClip::new(2.0, 4.0, Clip::midi("c", [0, 0, 0], 4.0)));
        app.arr_scroll = 0.0;
        app.finish_edit();
        let ctx = egui::Context::default();
        let mut k = 0;
        frame(&mut app, &ctx, k, vec![]);
        k += 1;
        frame(&mut app, &ctx, k, vec![]);
        let (la, lb) = (lane_of(&app, a), lane_of(&app, b));
        let x_of = |beat: f64| la.left() + ((beat - app.arr_scroll as f64) as f32) * app.arr_zoom;
        // (by the title: a drag begun in the body selects time - #796)
        let start = egui::pos2(x_of(4.0), la.top() + 8.0);
        // press on the clip, move down onto track 2 (same time), then 2 beats right, let go
        let mut path = vec![start];
        for s in 1..=6 {
            path.push(egui::pos2(start.x, la.top() + 8.0 + (lb.top() - la.top()) * s as f32 / 6.0));
        }
        let down = *path.last().unwrap();
        for s in 1..=6 {
            path.push(egui::pos2(down.x + (x_of(6.0) - x_of(4.0)) * s as f32 / 6.0, down.y));
        }
        let button = crate::testui::button;
        k += 1;
        frame(&mut app, &ctx, k, vec![egui::Event::PointerMoved(start)]);
        k += 1;
        frame(&mut app, &ctx, k, vec![button(start, true)]);
        for p in path.iter().skip(1) {
            k += 1;
            frame(&mut app, &ctx, k, vec![egui::Event::PointerMoved(*p)]);
        }
        let end = *path.last().unwrap();
        k += 1;
        frame(&mut app, &ctx, k, vec![button(end, false)]);
        k += 1;
        frame(&mut app, &ctx, k, vec![]);
        assert!(app.song.tracks[b].arrangement.len() == 1 && app.song.tracks[a].arrangement.is_empty(), "the clip moved to track 2");
        let beats = |t: usize| app.song.tracks[t].auto[0].points.iter().map(|q| q.beat).collect::<Vec<_>>();
        assert!(beats(b).contains(&4.0), "track 2's own point stays at beat 4: {:?}", beats(b));
        assert!(beats(a).contains(&4.0), "track 1's point isn't left half-moved: {:?}", beats(a));
    }

    /// A clip dragged down onto a frozen track's lane, or an audio clip onto a group track's,
    /// stays on its own lane: a group lane shows only its members' clips and Unfreeze replaces a
    /// frozen track's, so a clip put there would be lost (#162).
    #[test]
    fn a_clip_is_not_dragged_onto_a_group_or_frozen_lane() {
        use crate::model::AudioRef;
        let drag_down = |app: &mut App, from: usize, to: usize| {
            let ctx = egui::Context::default();
            let mut k = 0;
            frame(app, &ctx, k, vec![]);
            k += 1;
            frame(app, &ctx, k, vec![]);
            let (la, lb) = (lane_of(app, from), lane_of(app, to));
            let start = egui::pos2(la.left() + ((1.0 - app.arr_scroll as f64) as f32) * app.arr_zoom, la.center().y);
            let button = crate::testui::button;
            k += 1;
            frame(app, &ctx, k, vec![egui::Event::PointerMoved(start)]);
            k += 1;
            frame(app, &ctx, k, vec![button(start, true)]);
            let mut end = start;
            for s in 1..=6 {
                end = egui::pos2(start.x, la.center().y + (lb.center().y - la.center().y) * s as f32 / 6.0);
                k += 1;
                frame(app, &ctx, k, vec![egui::Event::PointerMoved(end)]);
            }
            k += 1;
            frame(app, &ctx, k, vec![button(end, false)]);
            k += 1;
            frame(app, &ctx, k, vec![]);
        };
        // a frozen MIDI track below
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        app.arr_scroll = 0.0;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let f = app.song.add_track(TrackKind::Midi, 1);
        app.song.tracks[a].arrangement.push(ArrClip::new(0.0, 4.0, Clip::midi("c", [0, 0, 0], 4.0)));
        app.song.tracks[f].frozen = Some(Box::new(app.song.tracks[f].clone()));
        app.finish_edit();
        drag_down(&mut app, a, f);
        assert!(app.song.tracks[f].arrangement.is_empty(), "nothing lands on the frozen track");
        assert_eq!(app.song.tracks[a].arrangement.len(), 1, "the clip stays on its own lane");
        // a group track below an audio track
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        app.arr_scroll = 0.0;
        let x = app.song.add_track(TrackKind::Audio, 0);
        let y = app.song.add_track(TrackKind::Audio, 1);
        let ux = app.song.tracks[x].uid;
        app.song.group_tracks(&[y]).expect("a group");
        let x = app.song.tracks.iter().position(|t| t.uid == ux).unwrap();
        let g = app.song.tracks.iter().position(|t| t.is_group).unwrap();
        assert!(g > x, "the group's lane is below the audio track's");
        let mut c = Clip::midi("a", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "loop.wav".into(), data: None });
        app.song.tracks[x].arrangement.push(ArrClip::new(0.0, 4.0, c));
        app.finish_edit();
        drag_down(&mut app, x, g);
        assert!(app.song.tracks[g].arrangement.is_empty(), "nothing lands on the group track");
        assert_eq!(app.song.tracks[x].arrangement.len(), 1, "the clip stays on its own lane");
    }

    /// A clip deleted in the middle of its drag: the drag ends, and the clip now first on the
    /// lane - at the dragged one's old place in the list - is never moved instead (#406).
    #[test]
    fn a_drag_ends_when_its_clip_is_gone() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let a = app.song.add_track(TrackKind::Midi, 0);
        app.song.tracks[a].arrangement.push(ArrClip::new(2.0, 2.0, Clip::midi("dragged", [0, 0, 0], 2.0)));
        app.song.tracks[a].arrangement.push(ArrClip::new(8.0, 2.0, Clip::midi("other", [0, 0, 0], 2.0)));
        app.arr_scroll = 0.0;
        app.finish_edit();
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, 0, vec![]);
        frame(&mut app, &ctx, 1, vec![]);
        let la = lane_of(&app, a);
        let x_of = |beat: f64| la.left() + ((beat - app.arr_scroll as f64) as f32) * app.arr_zoom;
        let start = egui::pos2(x_of(3.0), la.center().y);
        let button = crate::testui::button;
        frame(&mut app, &ctx, 2, vec![egui::Event::PointerMoved(start)]);
        frame(&mut app, &ctx, 3, vec![button(start, true)]);
        for s in 1..=4 {
            frame(&mut app, &ctx, 3 + s, vec![egui::Event::PointerMoved(egui::pos2(start.x + s as f32 * 6.0, start.y))]);
        }
        // the dragged clip goes (Delete, a command, an assistant) while the button is still down
        let gone = app.song.tracks[a].arrangement.iter().position(|c| c.clip.name == "dragged").expect("still there");
        app.song.tracks[a].arrangement.remove(gone);
        for s in 5..=12 {
            frame(&mut app, &ctx, 3 + s, vec![egui::Event::PointerMoved(egui::pos2(start.x + s as f32 * 12.0, start.y))]);
        }
        let end = egui::pos2(start.x + 144.0, start.y);
        frame(&mut app, &ctx, 20, vec![button(end, false)]);
        let other = &app.song.tracks[a].arrangement[0];
        assert_eq!((other.clip.name.as_str(), other.start), ("other", 8.0), "the other clip stays where it was");
    }
}

/// A click on the beat ruler while playing chases in the notes sounding at the new place: a long
/// note under it is heard at once, not only from its next start (#283).
#[cfg(test)]
mod ruler_click_tests {
    use super::*;
    use crate::model::{Clip, Note};

    #[test]
    fn a_ruler_click_while_playing_chases_the_notes_there() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let synth = app.song.device("subtractive_synth").unwrap();
        app.song.tracks[a].devices = vec![synth];
        let mut clip = Clip::midi("long", [0, 0, 0], 16.0);
        clip.notes.push(Note { pitch: 60, start: 6.0, len: 10.0, vel: 110, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.song.tracks[a].arrangement.push(ArrClip::new(0.0, 16.0, clip));
        app.arr_scroll = 0.0;
        app.finish_edit();
        let uid = app.song.tracks[a].uid;
        {
            let s = app.song.clone();
            let mut rt = app.engine.lock();
            rt.sync(&s);
            rt.play();
            rt.render(2_400);
        }
        app.rv.playing = true;
        let ctx = egui::Context::default();
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1400.0, 700.0));
        let run = |app: &mut App, k: usize, events: Vec<egui::Event>| {
            let input = egui::RawInput { events, time: Some(k as f64 * 0.05), screen_rect: Some(area), focused: true, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| app.arrange_view(ui));
            out.textures_delta.clear();
        };
        run(&mut app, 0, vec![]);
        run(&mut app, 1, vec![]);
        let lane = app.drop_zones.iter().find(|(_, t)| matches!(t, crate::app::DropTarget::ArrLane(i, _) if *i == a)).map(|(r, _)| *r).expect("the lane");
        // the beat ruler sits under the overview strip at the top of the view
        let at = egui::pos2(lane.left() + ((10.0 - app.arr_scroll as f64) as f32) * app.arr_zoom, OVERVIEW_H + RULER_H * 0.5);
        let button = |pressed: bool| crate::testui::button(at, pressed);
        run(&mut app, 2, vec![egui::Event::PointerMoved(at)]);
        run(&mut app, 3, vec![button(true)]);
        run(&mut app, 4, vec![button(false)]);
        let mut rt = app.engine.lock();
        assert!((rt.beat - 10.0).abs() < 0.5, "the play position moved to the click: {}", rt.beat);
        rt.tracks.get_mut(&uid).unwrap().peak = [0.0; 2];
        rt.render(4_800);
        assert!(rt.tracks[&uid].peak[0] > 1e-3, "the long note under the new place sounds at once");
    }
}

/// Right-click menus that delete what is being drawn, and the loop brace's start handle, used as a
/// person would; none may crash (#156, #277, #280).
#[cfg(test)]
mod menu_delete_tests {
    use super::*;
    use crate::model::Clip;
    use crate::testui::Harness;

    fn lane_of(app: &App, ti: usize) -> Rect {
        app.drop_zones.iter().find(|(_, t)| matches!(t, crate::app::DropTarget::ArrLane(i, _) if *i == ti)).map(|(r, _)| *r).expect("the lane")
    }

    fn x_of(app: &App, lane: Rect, beat: f64) -> f32 {
        lane.left() + ((beat - app.arr_scroll as f64) as f32) * app.arr_zoom
    }

    fn arrange() -> (App, Harness) {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        app.arr_scroll = 0.0;
        (app, Harness::new(1400.0, 700.0))
    }

    /// A point double-clicked onto an automation lane lands where it is put with Snap to Grid
    /// off, and on the grid with it on (#165).
    #[test]
    fn automation_points_snap_only_with_snap_on() {
        let beat_of_new_point = |snap: bool| {
            let (mut app, mut h) = arrange();
            let a = app.song.add_track(TrackKind::Midi, 0);
            let uid = app.song.tracks[a].uid;
            app.auto_show.insert(uid);
            app.arr_snap = snap;
            app.finish_edit();
            let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            drop(view);
            let lane = lane_of(&app, a);
            let auto = h.rect_of(egui::Id::new(("autolane", uid))).expect("the automation lane");
            let at = egui::pos2(x_of(&app, lane, 1.4), auto.center().y);
            let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
            h.click(at, false, &mut view);
            h.click(at, false, &mut view);
            drop(view);
            let pts: Vec<f64> = app.song.tracks[a].auto.iter().flat_map(|l| l.points.iter().map(|p| p.beat)).collect();
            // (a new lane starts with a point at each end; the one put in is between them)
            assert_eq!(pts.len(), 3, "one point was put in: {pts:?}");
            pts[1]
        };
        let free = beat_of_new_point(false);
        assert!((free - 1.4).abs() < 1e-3, "Snap off: the point is where it was put ({free})");
        let snapped = beat_of_new_point(true);
        assert!((snapped - 1.4).abs() > 0.01 && (snapped / 0.0625 - (snapped / 0.0625).round()).abs() < 1e-9, "Snap on: on a grid line ({snapped})");
    }

    /// With bars 1-4 selected, Delete takes what was picked after that: a clip dragged by its
    /// title, one resized by its edge, one whose fade was dragged, a locator, a track, a device -
    /// it took the clips in bars 1-4 (#1269).
    #[test]
    fn delete_takes_what_was_picked_after_the_time_selection() {
        let press = |pos, button, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
        for what in ["title", "edge", "fade", "locator", "locator menu", "track", "device"] {
            let (mut app, mut h) = arrange();
            app.song = crate::model::Song::empty();
            app.song.add_track(TrackKind::Audio, 0);
            app.song.add_track(TrackKind::Audio, 1);
            let clip = || {
                let mut c = Clip::midi("a", [200, 120, 40], 4.0);
                c.audio = Some(crate::model::AudioRef { path: "gone.wav".into(), data: None });
                c
            };
            app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, clip()), ArrClip::new(24.0, 4.0, clip())];
            app.song.locators = vec![crate::model::Locator { beat: 20.0, name: "Here".into() }];
            let eq = app.song.device("room_reverb").expect("a device");
            app.song.tracks[1].devices = vec![eq];
            app.song.fix();
            (app.arr_snap, app.arr_zoom) = (false, 24.0);
            app.changed();
            app.finish_edit();
            let uid = app.song.tracks[0].uid;
            let mut frame = |app: &mut App, ev: Vec<egui::Event>| {
                let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
                h.frame(ev, &mut view);
                app.keep_selection();
                ["arrclip", "arredge"].map(|n| h.rect_of(Id::new((n, uid, 1usize)))).into_iter().chain([h.rect_of(Id::new(("fade", uid, 1usize, false))), h.rect_of(Id::new(("loc", 0usize))), h.rect_of(Id::new(("arrhead", app.song.tracks[1].uid)))]).collect::<Vec<_>>()
            };
            frame(&mut app, vec![]);
            let at = frame(&mut app, vec![]);
            app.arr_sel = Some((0.0, 16.0, 0, 0));
            app.sel.set_clip(None);
            frame(&mut app, vec![]);
            let rect = |k: usize| at[k].unwrap_or_else(|| panic!("{what}: not drawn"));
            let right = egui::PointerButton::Secondary;
            let left = egui::PointerButton::Primary;
            let (p, drag, button) = match what {
                "title" => (rect(0).left_top() + vec2(30.0, 5.0), true, left),
                "edge" => (rect(1).center(), true, left),
                "fade" => (rect(2).center(), true, left),
                "locator" => (rect(3).left_center() + vec2(4.0, 0.0), false, left),
                "locator menu" => (rect(3).left_center() + vec2(4.0, 0.0), false, right),
                "track" => (rect(4).left_top() + vec2(60.0, 6.0), false, left),
                _ => (egui::Pos2::ZERO, false, left),
            };
            if what == "device" {
                app.sel.set_track(TrackRef::Track(1));
                app.detail = DetailMode::Devices;
                let mut d = Harness::new(1400.0, 400.0);
                let title = Id::new(("dtitle", app.song.tracks[1].devices[0].uid));
                let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
                d.click_id(title, false, &mut view);
            } else {
                frame(&mut app, vec![egui::Event::PointerMoved(p)]);
                frame(&mut app, vec![press(p, button, true)]);
                if drag {
                    for k in 1..4 {
                        frame(&mut app, vec![egui::Event::PointerMoved(p + vec2(k as f32 * 8.0, 0.0))]);
                    }
                }
                frame(&mut app, vec![press(p + if drag { vec2(24.0, 0.0) } else { vec2(0.0, 0.0) }, button, false)]);
                frame(&mut app, vec![]);
            }
            app.finish_edit();
            app.delete_selection();
            app.finish_edit();
            let first = app.song.tracks.first().is_some_and(|t| t.arrangement.iter().any(|a| a.start == 0.0));
            assert!(first, "{what}: the clip in bars 1-4 stays");
            let left = (app.song.tracks[0].arrangement.len(), app.song.locators.len(), app.song.tracks.len(), app.song.tracks.get(1).map_or(1, |t| t.devices.len()));
            let want = match what {
                "title" | "edge" | "fade" => (1, 1, 2, 1),
                "track" => (2, 1, 1, 1),
                "device" => (2, 1, 2, 0),
                _ => (2, 0, 2, 1),
            };
            assert_eq!(left, want, "{what}: it went (clips, locators, tracks, devices)");
        }
    }

    /// Add Point Here puts the point where the lane was right-clicked, not under the menu's row
    /// (#1163).
    #[test]
    fn add_point_here_is_where_the_right_click_was() {
        let (mut app, mut h) = arrange();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let uid = app.song.tracks[a].uid;
        app.auto_show.insert(uid);
        app.arr_snap = false;
        app.finish_edit();
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let lane = lane_of(&app, a);
        let auto = h.rect_of(egui::Id::new(("autolane", uid))).expect("the automation lane");
        let at = egui::pos2(x_of(&app, lane, 3.3), auto.center().y);
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.click(at, true, &mut view);
        assert!(h.click_label("Add Point Here", &mut view), "the menu opened");
        drop(view);
        let pts: Vec<f64> = app.song.tracks[a].auto.iter().flat_map(|l| l.points.iter().map(|p| p.beat)).collect();
        assert!(pts.iter().any(|b| (b - 3.3).abs() < 0.05), "at beat 3.3: {pts:?}");
    }

    /// A long clip whose sample is missing draws only what is on screen, wherever it is scrolled
    /// to: its hatching ran over all of it, and never ended far enough along (#1233).
    #[test]
    fn a_long_missing_clip_draws_only_what_is_on_screen() {
        for (len, at) in [(600.0, 0.0), (600.0, 500.0), (1_000_000.0, 0.0), (1_000_000.0, 999_990.0)] {
            let (mut app, mut h) = arrange();
            app.song = crate::model::Song::empty();
            app.song.add_track(TrackKind::Audio, 0);
            let mut frame = |app: &mut App| {
                let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
                h.frame(vec![], &mut view);
                h.frame(vec![], &mut view);
                h.shapes
            };
            (app.arr_zoom, app.arr_scroll) = (400.0, at);
            let empty = frame(&mut app);
            let mut c = Clip::midi("gone", [200, 120, 40], len);
            c.audio = Some(crate::model::AudioRef { path: "gone.wav".into(), data: None });
            app.song.tracks[0].arrangement.push(ArrClip::new(0.0, len, c));
            app.changed();
            app.finish_edit();
            (app.arr_zoom, app.arr_scroll) = (400.0, at);
            let drawn = frame(&mut app).saturating_sub(empty);
            // (1,400 pixels of lines 10 apart, and what else a clip draws)
            assert!((60..500).contains(&drawn), "{len} beats, from {at}: {drawn} shapes");
        }
    }

    /// The mixer under the Arrangement, and the Second Window's, scrolls sideways on its own, to
    /// the last track and no further (#1280).
    #[test]
    fn the_mixer_row_scrolls_to_the_last_track() {
        use crate::app::DropTarget;
        let wheel = |delta, modifiers| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, modifiers, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel };
        let at = egui::pos2(300.0, 650.0);
        let middle = |pressed, pos| egui::Event::PointerButton { pos, button: egui::PointerButton::Middle, pressed, modifiers: Default::default() };
        for (way, second) in [("wheel", false), ("Shift and wheel", false), ("middle drag", false), ("wheel", true)] {
            let (mut app, mut h) = arrange();
            h.ctx.add_plugin(crate::widgets::MiddlePan);
            app.song = crate::model::Song::empty();
            for k in 0..30 {
                app.song.add_track(TrackKind::Audio, k);
            }
            app.finish_edit();
            app.show_mixer = true;
            let mut view = |ui: &mut egui::Ui| {
                app.drop_zones.clear();
                if second { app.mixer_row(ui, ui.max_rect()) } else { app.arrange_view(ui) }
            };
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            for k in 0..60 {
                match way {
                    "wheel" => h.frame(vec![wheel(egui::vec2(-120.0, 0.0), Default::default())], &mut view),
                    "middle drag" => {
                        h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
                        h.frame(vec![middle(true, at)], &mut view);
                        h.frame(vec![egui::Event::PointerMoved(at - egui::vec2(200.0, 0.0))], &mut view);
                        h.frame(vec![middle(false, at)], &mut view);
                    }
                    _ => {
                        h.mods = egui::Modifiers::SHIFT;
                        h.frame(vec![wheel(egui::vec2(0.0, -120.0), h.mods)], &mut view);
                        h.mods = if k == 59 { Default::default() } else { h.mods };
                    }
                }
            }
            h.frame(vec![], &mut view);
            drop(view);
            let strip = |app: &App, ti: usize| app.drop_zones.iter().filter(|(_, t)| matches!(t, DropTarget::Track(TrackRef::Track(i)) if *i == ti)).map(|(r, _)| *r).next_back();
            let last = strip(&app, 29).unwrap_or_else(|| panic!("{way}: the last track's strip is shown, scrolled {}", app.mixer_scroll_x));
            assert!(last.width() > 60.0, "{way}: all of it: {last:?}");
            assert!(strip(&app, 0).is_none() && app.session_scroll_x == 0.0, "{way}: the Session View stays where it was");
        }
    }

    /// Past a time signature change what is snapped lands on the bar lines drawn: 4/4 to 3/4 after
    /// one bar puts them at 4, 7 and 10 (#1282).
    #[test]
    fn snapping_follows_the_bar_lines() {
        use crate::model::{SigChange, Song};
        let mut s = Song::empty();
        s.sig_changes = vec![SigChange { beat: 4.0, num: 3, den: 4 }];
        let at = |s: &Song, grid: f64, b: &[f64]| b.iter().map(|b| s.grid_lines(grid).nearest(*b)).collect::<Vec<_>>();
        assert_eq!(at(&s, 4.0, &[1.0, 3.0, 5.0, 6.0, 8.0, 9.0, -2.0]), [0.0, 4.0, 4.0, 7.0, 7.0, 10.0, 0.0]);
        assert_eq!(at(&s, 8.0, &[3.0, 4.0, 9.0, 12.0]), [0.0, 7.0, 7.0, 13.0], "2 bars: every second bar line");
        assert_eq!(at(&s, 2.0, &[4.9, 5.4, 6.4, 6.8]), [4.0, 6.0, 6.0, 7.0], "a half note: again from each bar line");
        assert_eq!(at(&Song::empty(), 0.25, &[0.3, 7.9, 1000.12]), [0.25, 8.0, 1000.0], "one signature: as before");
        // a clip dragged, the insert marker by the arrow keys, a point on an automation lane
        let (mut app, mut h) = arrange();
        app.song = s;
        app.song.add_track(TrackKind::Midi, 0);
        app.song.tracks[0].arrangement.push(ArrClip::new(0.0, 2.0, Clip::midi("a", [200, 120, 40], 2.0)));
        (app.arr_snap, app.arr_fixed, app.arr_zoom) = (true, Some(4.0), 40.0);
        app.auto_show.insert(app.song.tracks[0].uid);
        app.changed();
        app.finish_edit();
        let mut frame = |app: &mut App, ev: Vec<egui::Event>| {
            let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
            h.frame(ev, &mut view);
            h.rect_of(egui::Id::new(("autolane", app.song.tracks[0].uid)))
        };
        frame(&mut app, vec![]);
        let auto = frame(&mut app, vec![]).expect("the automation lane");
        let lane = lane_of(&app, 0);
        let press = crate::testui::button;
        let from = egui::pos2(x_of(&app, lane, 1.0), lane.top() + 6.0);
        let mut to = from;
        frame(&mut app, vec![egui::Event::PointerMoved(from)]);
        frame(&mut app, vec![press(from, true)]);
        for _ in 0..8 {
            to.x += 40.0;
            frame(&mut app, vec![egui::Event::PointerMoved(to)]);
        }
        frame(&mut app, vec![press(to, false)]);
        frame(&mut app, vec![]);
        app.finish_edit();
        assert_eq!(app.song.tracks[0].arrangement[0].start, 7.0, "the clip dragged 8 beats on");
        let p = egui::pos2(x_of(&app, lane, 9.2), auto.center().y);
        frame(&mut app, vec![egui::Event::PointerMoved(p)]);
        for down in [true, false, true, false] {
            frame(&mut app, vec![press(p, down)]);
        }
        frame(&mut app, vec![]);
        let pts: Vec<f64> = app.song.tracks[0].auto.iter().flat_map(|l| l.points.iter().map(|p| p.beat)).collect();
        assert!(pts.contains(&10.0), "a point put in at 9.2: {pts:?}");
        app.sel.set_clip(None);
        app.sel.multi_mut().clear();
        app.arr_sel = None;
        app.start_marker = 0.0;
        let mut went = vec![];
        for dx in [1, 1, 1, -1, -1, -1] {
            app.arrow_key(if dx > 0 { egui::Key::ArrowRight } else { egui::Key::ArrowLeft }, false);
            went.push(app.start_marker);
        }
        assert_eq!(went, [4.0, 7.0, 10.0, 7.0, 4.0, 0.0], "the insert marker by the arrow keys");
        // a time selection carried on by its clip's title
        app.arr_sel = Some((4.0, 10.0, 0, 0));
        let mut q = egui::pos2(x_of(&app, lane, 8.0), lane.top() + 6.0);
        frame(&mut app, vec![egui::Event::PointerMoved(q)]);
        frame(&mut app, vec![press(q, true)]);
        for _ in 0..3 {
            q.x += 40.0;
            frame(&mut app, vec![egui::Event::PointerMoved(q)]);
        }
        frame(&mut app, vec![press(q, false)]);
        frame(&mut app, vec![]);
        assert_eq!(app.arr_sel.map(|r| r.0), Some(7.0), "the time selection");
    }

    /// What the keys, the menus, the loop brace's ends and a control surface put on the timeline is on
    /// the bar lines drawn, past a time signature change too: 4/4 to 3/4 at beat 4, lines at 0, 4, 7
    /// and 10 (#1282).
    #[test]
    fn what_is_put_on_the_timeline_follows_the_bar_lines() {
        use crate::model::{SigChange, Song};
        use crate::surface::Act;
        let set = |num: u32, den: u32| {
            let (mut app, mut h) = arrange();
            app.song = Song::empty();
            app.song.sig_changes = vec![SigChange { beat: 4.0, num, den }];
            app.song.add_track(TrackKind::Midi, 0);
            app.song.fix();
            (app.arr_snap, app.arr_fixed, app.arr_zoom, app.main_focus) = (true, Some(4.0), 40.0, true);
            app.sel.set_track(TrackRef::Track(0));
            app.changed();
            app.finish_edit();
            let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            drop(view);
            (app, h)
        };
        let key = |app: &mut App, right: bool, shift: bool| {
            app.arrow_key(if right { egui::Key::ArrowRight } else { egui::Key::ArrowLeft }, shift);
            app.arr_sel.map(|s| (s.0, s.1))
        };
        // Shift and the arrows, from the insert marker to its right, then to its left
        let (mut app, _) = set(3, 4);
        app.start_marker = 4.0;
        assert_eq!([true, true, false, false].map(|r| key(&mut app, r, true)), [Some((4.0, 7.0)), Some((4.0, 10.0)), Some((4.0, 7.0)), Some((4.0, 7.0))]);
        (app.arr_sel, app.start_marker) = (None, 7.0);
        assert_eq!([false, false, true, true].map(|r| key(&mut app, r, true)), [Some((4.0, 7.0)), Some((0.0, 7.0)), Some((4.0, 7.0)), Some((4.0, 7.0))]);
        (app.arr_sel, app.start_marker) = (None, 0.0);
        assert_eq!(key(&mut app, false, true), None, "nothing before the start");
        // the selection carried on by the arrows
        app.arr_sel = Some((4.0, 7.0, 0, 0));
        assert_eq!([true, false, false].map(|r| key(&mut app, r, false)), [Some((7.0, 10.0)), Some((4.0, 7.0)), Some((0.0, 3.0))]);
        // a double-click on the empty lane, and Insert Empty MIDI Clip in its menu and by its command
        let clips = |app: &App| app.song.tracks[0].arrangement.iter().map(|a| (a.start, a.len, a.clip.length)).collect::<Vec<_>>();
        for (beat, clip) in [(7.5, (7.0, 3.0, 3.0)), (1.0, (0.0, 4.0, 4.0))] {
            for menu in [false, true] {
                let (mut app, mut h) = set(3, 4);
                let lane = lane_of(&app, 0);
                let at = egui::pos2(x_of(&app, lane, beat), lane.center().y);
                let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
                h.click(at, menu, &mut view);
                if menu {
                    assert!(h.click_label("Insert Empty MIDI Clip", &mut view), "{:?}", h.labels());
                } else {
                    h.click(at, false, &mut view);
                }
                drop(view);
                assert_eq!(clips(&app), [clip], "at {beat}, by the menu: {menu}");
            }
        }
        let (mut app, _) = set(3, 4);
        app.start_marker = 7.0;
        assert!(app.run_command(&egui::Context::default(), "create.midi_clip"));
        assert_eq!(clips(&app), [(7.0, 3.0, 3.0)]);
        // the loop's ends dragged as near each other as they go
        for (end, from, to, want) in [("loop_e", 10.0, 1.0, (4.0, 3.0)), ("loop_s", 4.0, 13.0, (7.0, 3.0))] {
            let (mut app, mut h) = set(3, 4);
            (app.song.loop_start, app.song.loop_len) = (4.0, 6.0);
            app.finish_edit();
            let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            let mut at = h.rect_of(egui::Id::new(end)).expect("the loop's end").center();
            let press = crate::testui::button;
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            h.frame(vec![press(at, true)], &mut view);
            for _ in 0..9 {
                at.x += (to - from) as f32 * 40.0 / 9.0;
                h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            }
            h.frame(vec![press(at, false)], &mut view);
            drop(view);
            assert_eq!((app.song.loop_start, app.song.loop_len), want, "{end}");
        }
        // a control surface's Forward and Rewind, Add Locator, Copy to Arrangement
        let (mut app, _) = set(3, 4);
        app.start_marker = 4.0;
        let went = [Act::Forward, Act::Forward, Act::Rewind, Act::Rewind, Act::Rewind].map(|a| {
            app.surface_act(a);
            app.start_marker
        });
        assert_eq!(went, [7.0, 10.0, 7.0, 4.0, 0.0]);
        app.start_marker = 8.6;
        app.add_locator();
        assert_eq!(app.song.locators[0].beat, 8.5, "a quarter of the bar from 7 to 10");
        app.song.tracks[0].slots = vec![Some(Clip::midi("s", [0, 0, 0], 3.0))];
        app.rv.beat = 9.0;
        app.clip_to_arrangement(0, 0);
        assert_eq!((clips(&app)[0].0, app.status.as_str()), (7.0, "Clip placed in the arrangement at bar 3"));
    }

    /// A press on a clip's right edge or on an end of the loop brace that moves nothing changes
    /// nothing, wherever they lie off the grid; dragged, they keep the hold they were taken by (#1552).
    #[test]
    fn a_press_on_an_edge_moves_nothing() {
        let set = || {
            let (mut app, mut h) = arrange();
            let t = app.song.add_track(TrackKind::Midi, 0);
            // (one ends off the grid, one is shorter than a step, with another right after it)
            app.song.tracks[t].arrangement = [(4.0, 3.6), (10.0, 0.5), (10.5, 4.0)].map(|(at, len)| ArrClip::new(at, len, Clip::midi("c", [0, 0, 0], len))).into();
            (app.song.loop_start, app.song.loop_len) = (1.3, 7.4);
            (app.arr_snap, app.arr_fixed, app.arr_zoom) = (true, Some(1.0), 60.0);
            app.finish_edit();
            for _ in 0..2 {
                h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
            }
            let uid = app.song.tracks[t].uid;
            (app, h, uid)
        };
        let now = |app: &App| (app.song.tracks[0].arrangement.iter().map(|a| (a.start, a.len, a.clip.length)).collect::<Vec<_>>(), app.song.loop_start, app.song.loop_len);
        let (app, _, uid) = set();
        let was = now(&app);
        // (the loop's start is taken at its right side, its end at its left)
        let handles = [(Id::new(("arredge", uid, 0usize)), 1.0), (Id::new(("arredge", uid, 1usize)), 1.0), (Id::new("loop_s"), 9.0), (Id::new("loop_e"), 2.0)];
        for (id, inside) in handles {
            for shake in [0.0, 1.0] {
                let (mut app, mut h, _) = set();
                let steps = (app.changes, app.undo_steps());
                let r = h.rect_of(id).expect("the handle");
                let at = egui::pos2(r.left() + inside, r.center().y);
                h.flick(at, at + egui::vec2(shake, 0.0), &mut |ui: &mut egui::Ui| app.arrange_view(ui));
                app.finish_edit();
                assert_eq!((now(&app), app.changes, app.undo_steps()), (was.clone(), steps.0, steps.1), "{inside} px in, moved by {shake}");
            }
        }
        // dragged: from where each one is, not from where it was taken
        for (k, by, want) in [(0, 72.0, (9.0, 1.3, 8.7)), (2, 9.0, (7.6, 1.0, 8.7)), (3, -9.0, (7.6, 1.3, 9.0))] {
            let (mut app, mut h, _) = set();
            let r = h.rect_of(handles[k].0).unwrap();
            let at = egui::pos2(r.left() + handles[k].1, r.center().y);
            h.drag(at, at + egui::vec2(by, 0.0), &mut |ui: &mut egui::Ui| app.arrange_view(ui));
            let (clips, from, len) = now(&app);
            let got = (clips[0].0 + clips[0].1, from, from + len);
            assert!((got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-6 && (got.2 - want.2).abs() < 1e-6, "{by} px: {got:?}, not {want:?}");
        }
    }

    /// A clip dragged along its lane and then onto another track leaves the first one's automation
    /// where it was before the drag: it stayed where the clip had taken it on the way (#1551).
    #[test]
    fn a_clip_gone_to_another_track_puts_the_automation_back() {
        let (mut app, mut h) = arrange();
        app.lock_envelopes = false;
        let (a, b) = (app.song.add_track(TrackKind::Midi, 0), app.song.add_track(TrackKind::Midi, 1));
        let pts = |v: &[(f64, f32)]| v.iter().map(|p| crate::model::AutoPoint { beat: p.0, value: p.1, curve: 0.0 }).collect::<Vec<_>>();
        // (two alike under the clip, one grid step apart, and one the clip passes over)
        let own = pts(&[(0.0, 0.2), (4.0, 0.5), (5.0, 0.5), (6.0, 0.7), (9.0, 0.3), (16.0, 0.2)]);
        for t in [a, b] {
            app.song.tracks[t].auto = vec![crate::model::AutoLane { target: AutoTarget::Volume, points: own.clone(), unlinked: 0.0 }];
        }
        app.song.tracks[a].arrangement.push(ArrClip::new(4.0, 4.0, Clip::midi("c", [0, 0, 0], 4.0)));
        (app.arr_snap, app.arr_fixed, app.arr_zoom) = (true, Some(1.0), 40.0);
        app.finish_edit();
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        }
        let (la, lb) = (lane_of(&app, a), lane_of(&app, b));
        let at = egui::pos2(x_of(&app, la, 5.0), la.top() + 8.0);
        let mut step = |app: &mut App, ev: Vec<egui::Event>| h.frame(ev, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        step(&mut app, vec![egui::Event::PointerMoved(at)]);
        step(&mut app, vec![crate::testui::button(at, true)]);
        for k in 1..=16 {
            step(&mut app, vec![egui::Event::PointerMoved(at + egui::vec2(10.0 * k as f32, 0.0))]);
        }
        let moved = app.song.tracks[a].arrangement[0].start - 4.0;
        let beats = |app: &App, t: usize| app.song.tracks[t].auto[0].points.iter().map(|p| p.beat).collect::<Vec<_>>();
        assert!(moved >= 3.0 && beats(&app, a).contains(&(6.0 + moved)), "on its lane the points go with it: {:?}", beats(&app, a));
        let over = egui::pos2(at.x + 160.0, lb.top() + 8.0);
        step(&mut app, vec![egui::Event::PointerMoved(over)]);
        step(&mut app, vec![]);
        step(&mut app, vec![crate::testui::button(over, false)]);
        step(&mut app, vec![]);
        assert_eq!((app.song.tracks[a].arrangement.len(), app.song.tracks[b].arrangement.len()), (0, 1), "it is on the other track");
        assert_eq!(app.song.tracks[a].auto[0].points, own, "the first track's automation");
        assert_eq!(app.song.tracks[b].auto[0].points, own, "and the other's");
    }

    /// A clip dragged over a neighbouring track and back to its own takes its automation along to where
    /// it is let go, as without the detour; with Lock Envelopes on the automation stays (#1616).
    #[test]
    fn a_clip_back_from_another_track_takes_its_automation() {
        for (lock, detours) in [(false, 1), (false, 2), (true, 1)] {
            let (mut app, mut h) = arrange();
            app.lock_envelopes = lock;
            let (a, b) = (app.song.add_track(TrackKind::Midi, 0), app.song.add_track(TrackKind::Midi, 1));
            for t in [a, b] {
                let points = [(0.0, 0.2), (4.0, 0.5), (6.0, 0.7), (20.0, 0.2)].map(|p| crate::model::AutoPoint { beat: p.0, value: p.1, curve: 0.0 }).into();
                app.song.tracks[t].auto = vec![crate::model::AutoLane { target: AutoTarget::Volume, points, unlinked: 0.0 }];
            }
            app.song.tracks[a].arrangement.push(ArrClip::new(4.0, 4.0, Clip::midi("c", [0, 0, 0], 4.0)));
            (app.arr_snap, app.arr_fixed, app.arr_zoom) = (true, Some(1.0), 40.0);
            app.finish_edit();
            for _ in 0..2 {
                h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
            }
            let (ya, yb) = (lane_of(&app, a).top() + 8.0, lane_of(&app, b).top() + 8.0);
            let x = x_of(&app, lane_of(&app, a), 5.0);
            let mut step = |app: &mut App, ev: Vec<egui::Event>| {
                h.frame(ev, &mut |ui: &mut egui::Ui| app.arrange_view(ui));
            };
            let at = |beats: f32, y: f32| egui::pos2(x + 40.0 * beats, y);
            step(&mut app, vec![egui::Event::PointerMoved(at(0.0, ya))]);
            step(&mut app, vec![crate::testui::button(at(0.0, ya), true)]);
            for k in 1..=4 {
                step(&mut app, vec![egui::Event::PointerMoved(at(k as f32 * 0.5, ya))]);
            }
            for k in 0..detours {
                step(&mut app, vec![egui::Event::PointerMoved(at(3.0 + k as f32, yb))]);
                assert_eq!(app.song.tracks[b].arrangement.len(), 1, "on the other track");
                step(&mut app, vec![egui::Event::PointerMoved(at(5.0 + k as f32, ya))]);
                step(&mut app, vec![]);
            }
            step(&mut app, vec![egui::Event::PointerMoved(at(8.0, ya))]);
            step(&mut app, vec![crate::testui::button(at(8.0, ya), false)]);
            step(&mut app, vec![]);
            let beats = |app: &App, t: usize| app.song.tracks[t].auto[0].points.iter().map(|p| p.beat).collect::<Vec<_>>();
            assert_eq!(app.song.tracks[a].arrangement[0].start, 12.0);
            assert_eq!(beats(&app, a), if lock { [0.0, 4.0, 6.0, 20.0] } else { [0.0, 12.0, 14.0, 20.0] }, "locked {lock}, {detours} detours");
            assert_eq!(beats(&app, b), [0.0, 4.0, 6.0, 20.0], "the other track's stays");
        }
    }

    /// A quick flick - the pointer far off by the time the drag is known - takes what was pressed: a
    /// time selection begins there, and Alt bends the automation line pressed (#1558).
    #[test]
    fn a_quick_flick_begins_where_it_was_pressed() {
        let (mut app, mut h) = arrange();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let uid = app.song.tracks[t].uid;
        let pts = [(0.0, 0.2), (4.0, 0.8), (8.0, 0.2)].map(|p| crate::model::AutoPoint { beat: p.0, value: p.1, curve: 0.0 });
        app.song.tracks[t].auto = vec![crate::model::AutoLane { target: AutoTarget::Volume, points: pts.into(), unlinked: 0.0 }];
        app.auto_show.insert(uid);
        (app.arr_snap, app.arr_fixed, app.arr_zoom) = (true, Some(1.0), 40.0);
        app.finish_edit();
        for _ in 0..2 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        }
        let lane = lane_of(&app, t);
        let at = egui::pos2(x_of(&app, lane, 4.0), lane.center().y);
        h.flick(at, at + egui::vec2(160.0, 0.0), &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        assert_eq!(app.arr_sel.map(|s| (s.0, s.1)), Some((4.0, 8.0)));
        app.arr_sel = None;
        h.mods = egui::Modifiers::ALT;
        let auto = h.rect_of(Id::new(("autolane", uid))).expect("the automation lane");
        let at = egui::pos2(x_of(&app, lane, 3.5), auto.bottom() - 4.0);
        h.flick(at, at + egui::vec2(60.0, -20.0), &mut |ui: &mut egui::Ui| app.arrange_view(ui));
        let curves: Vec<f32> = app.song.tracks[t].auto[0].points.iter().map(|p| p.curve).collect();
        assert!(curves[0] != 0.0 && curves[1] == 0.0, "the first line is bent: {curves:?}");
    }

    /// The Arrangement's loop brace pressed and moved by less than a grid step is no edit (#1166).
    #[test]
    fn the_loop_brace_held_still_is_no_edit() {
        let (mut app, mut h) = arrange();
        app.song.add_track(TrackKind::Midi, 0);
        app.song.loop_start = 4.0;
        app.song.loop_len = 8.0;
        app.finish_edit();
        app.arr_snap = true;
        let changes = app.changes;
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        drop(view);
        for d in [Drag::LoopMove { grab: 0.0 }, Drag::LoopStart, Drag::LoopEnd] {
            let lane = lane_of(&app, 0).left();
            let beat = if matches!(d, Drag::LoopEnd) { 12.0 } else { 4.0 };
            let at = egui::pos2(lane + ((beat - app.arr_scroll as f64) as f32) * app.arr_zoom + 1.0, 40.0);
            let press = |pressed| crate::testui::button(at, pressed);
            let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            h.frame(vec![press(true)], &mut view);
            drop(view);
            app.drag = Some(d);
            let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            drop(view);
            app.drag = None;
            let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
            h.frame(vec![press(false)], &mut view);
        }
        app.finish_edit();
        assert_eq!((app.changes, app.song.loop_start, app.song.loop_len), (changes, 4.0, 8.0));
    }

    /// A double-click on a track's lower edge in the Arrangement puts it back at its usual
    /// height, as its hint says: the edge took only drags, so it did nothing (#923).
    #[test]
    fn double_clicking_a_lanes_lower_edge_resets_its_height() {
        let (mut app, mut h) = arrange();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let uid = app.song.tracks[a].uid;
        app.lane_h.insert(uid, 160.0);
        app.finish_edit();
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let edge = h.rect_of(egui::Id::new(("lane_edge", uid))).expect("the lower edge");
        h.click(edge.center(), false, &mut view);
        h.click(edge.center(), false, &mut view);
        drop(view);
        assert!(!app.lane_h.contains_key(&uid), "back at its usual height: {:?}", app.lane_h.get(&uid));
    }

    #[test]
    fn deleting_the_first_of_three_clips_from_its_menu() {
        let (mut app, mut h) = arrange();
        let a = app.song.add_track(TrackKind::Midi, 0);
        for b in [0.0, 4.0, 8.0] {
            app.song.tracks[a].arrangement.push(ArrClip::new(b, 4.0, Clip::midi("c", [90, 90, 90], 4.0)));
        }
        app.finish_edit();
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let lane = lane_of(&app, a);
        let at = egui::pos2(x_of(&app, lane, 1.0), lane.center().y);
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.click(at, true, &mut view);
        assert!(h.click_label("Delete", &mut view), "the clip's menu shows Delete: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        let starts: Vec<f64> = app.song.tracks[a].arrangement.iter().map(|c| c.start).collect();
        assert_eq!(starts, vec![4.0, 8.0], "the first clip is gone, the others stay");
    }

    /// A frozen track has no Arm button in its Arrangement header (what it recorded was lost at
    /// Unfreeze); a track that isn't frozen has one (#672).
    #[test]
    fn a_frozen_track_has_no_arm_button() {
        let (mut app, mut h) = arrange();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let b = app.song.add_track(TrackKind::Midi, 1);
        app.song.tracks[b].frozen = Some(Box::new(app.song.tracks[b].clone()));
        let (ua, ub) = (app.song.tracks[a].uid, app.song.tracks[b].uid);
        app.finish_edit();
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        assert!(h.rect_of(egui::Id::new(("aarm", ua))).is_some(), "a track that isn't frozen has its Arm button");
        assert!(h.rect_of(egui::Id::new(("aarm", ub))).is_none(), "the frozen track has none");
    }

    /// Two clips Ctrl-picked, then another right-clicked and Delete chosen from its menu: only
    /// that clip goes - the picked ones went too (#670).
    #[test]
    fn a_right_clicked_clips_delete_leaves_the_picked_ones() {
        let (mut app, mut h) = arrange();
        let a = app.song.add_track(TrackKind::Midi, 0);
        for b in [0.0, 4.0, 8.0] {
            app.song.tracks[a].arrangement.push(ArrClip::new(b, 4.0, Clip::midi("c", [90, 90, 90], 4.0)));
        }
        app.finish_edit();
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        // the first two picked with Ctrl
        *app.sel.multi_mut() = vec![(a, 0), (a, 1)];
        app.sel.set_clip(Some(ClipSel::Arr(a, 1)));
        let lane = lane_of(&app, a);
        let at = egui::pos2(x_of(&app, lane, 9.0), lane.center().y);
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.click(at, true, &mut view);
        assert!(h.click_label("Delete", &mut view), "the clip's menu shows Delete: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        let starts: Vec<f64> = app.song.tracks[a].arrangement.iter().map(|c| c.start).collect();
        assert_eq!(starts, vec![0.0, 4.0], "only the right-clicked clip is gone");
    }

    #[test]
    fn deleting_the_first_of_three_locators_and_a_time_signature_change() {
        let (mut app, mut h) = arrange();
        let _ = app.song.add_track(TrackKind::Midi, 0);
        for b in [4.0, 8.0, 12.0] {
            app.song.locators.push(crate::model::Locator { beat: b, name: format!("L{b}") });
        }
        app.song.sig_changes.push(crate::model::SigChange { beat: 16.0, num: 3, den: 4 });
        app.song.sig_changes.push(crate::model::SigChange { beat: 19.0, num: 4, den: 4 });
        app.finish_edit();
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let lane = lane_of(&app, 0);
        let y = OVERVIEW_H + RULER_H + LOOP_H + LOC_H * 0.5;
        let (loc, sig) = (egui::pos2(x_of(&app, lane, 4.0) + 2.0, y), egui::pos2(x_of(&app, lane, 16.0) + 6.0, y));
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.click(loc, true, &mut view);
        assert!(h.click_label("Delete Locator", &mut view), "the locator's menu shows Delete Locator: {:?}", h.labels());
        h.frame(vec![], &mut view);
        h.click(sig, true, &mut view);
        assert!(h.click_label("Delete Time Signature Change", &mut view), "the tag's menu shows Delete Time Signature Change");
        h.frame(vec![], &mut view);
        drop(view);
        let beats: Vec<f64> = app.song.locators.iter().map(|l| l.beat).collect();
        assert_eq!(beats, vec![8.0, 12.0]);
        let sigs: Vec<f64> = app.song.sig_changes.iter().map(|c| c.beat).collect();
        assert_eq!(sigs, vec![19.0]);
    }

    #[test]
    fn a_loop_shorter_than_the_grid_keeps_its_start_handle_safe() {
        let (mut app, mut h) = arrange();
        let _ = app.song.add_track(TrackKind::Midi, 0);
        // a 1-bar loop from beat 2, with a fixed 2-bar grid
        app.song.loop_start = 2.0;
        app.song.loop_len = 4.0;
        app.song.loop_on = true;
        app.arr_fixed = Some(8.0);
        app.finish_edit();
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let lane = lane_of(&app, 0);
        let at = egui::pos2(x_of(&app, lane, 2.0) + 4.0, OVERVIEW_H + RULER_H + LOOP_H * 0.5);
        let to = at + egui::vec2(app.arr_zoom * 1.5, 0.0);
        let press = crate::testui::button;
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
        h.frame(vec![press(at, true)], &mut view);
        h.frame(vec![egui::Event::PointerMoved(at + egui::vec2(8.0, 0.0))], &mut view);
        h.frame(vec![egui::Event::PointerMoved(to)], &mut view);
        h.frame(vec![press(to, false)], &mut view);
        drop(view);
        assert!(app.song.loop_start >= 0.0 && app.song.loop_len > 0.0, "the loop stays a loop: {} + {}", app.song.loop_start, app.song.loop_len);
        assert!((app.song.loop_start + app.song.loop_len - 6.0).abs() < 1e-9, "its end stays put");
    }
}

/// View > Track Headers on the Left moves the Arrangement's header column (and its mixer
/// controls) to the left of the timeline; the lanes then start right of it.
#[cfg(test)]
mod header_side_tests {
    use super::*;

    #[test]
    fn the_track_headers_go_to_either_side() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let uid = app.song.tracks[a].uid;
        let mut h = crate::testui::Harness::new(1400.0, 700.0);
        let mut place = |app: &mut App, left: bool| {
            app.prefs.arr_headers_left = left;
            // (the window clears these each frame; drawn alone, the view's are cleared here)
            app.drop_zones.clear();
            let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            drop(view);
            let lane = app.drop_zones.iter().find(|(_, t)| matches!(t, crate::app::DropTarget::ArrLane(i, _) if *i == a)).map(|(r, _)| *r).expect("the lane");
            let plate = h.rect_of(Id::new(("arrhead", uid))).expect("the name plate");
            (lane, plate)
        };
        let (lane, plate) = place(&mut app, false);
        assert!(plate.left() >= lane.right() - 1.0, "headers on the right: plate {plate:?}, lane {lane:?}");
        let (lane, plate) = place(&mut app, true);
        assert!(plate.right() <= lane.left() + 1.0, "headers on the left: plate {plate:?}, lane {lane:?}");
    }
}

#[cfg(test)]
mod arr_edit_tests {
    use super::*;
    use crate::model::{ArrClip, AudioRef, Clip};
    use egui::{Event, PointerButton};

    fn lane_clips_overlap(t: &crate::model::Track) -> bool {
        let mut v: Vec<(f64, f64)> = t.arrangement.iter().map(|a| (a.start, a.start + a.len)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.windows(2).any(|w| w[1].0 < w[0].1 - 1e-9)
    }

    fn draw(app: &mut App, h: &mut crate::testui::Harness, events: Vec<Event>) {
        app.drop_zones.clear();
        let mut view = |ui: &mut egui::Ui| app.arrange_view(ui);
        h.frame(events, &mut view);
    }

    /// #681: a Solo press in an Arrangement track header is exclusive like the mixer's - the
    /// returns' solos go too - unless Ctrl is held. #668: the take lanes button shows and hides
    /// the track's take lanes.
    #[test]
    fn header_solo_is_exclusive_and_the_take_lanes_button_works() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let b = app.song.add_track(TrackKind::Midi, 1);
        app.song.add_return();
        app.song.tracks[a].solo = true;
        app.song.returns[0].solo = true;
        app.song.tracks[b].new_take_lane();
        app.song.fix();
        app.finish_edit();
        let ub = app.song.tracks[b].uid;
        let mut h = crate::testui::Harness::new(1400.0, 700.0);
        draw(&mut app, &mut h, vec![]);
        draw(&mut app, &mut h, vec![]);
        fn click(app: &mut App, h: &mut crate::testui::Harness, at: egui::Pos2, ctrl: bool) {
            let modifiers = egui::Modifiers { ctrl, command: ctrl, ..Default::default() };
            h.mods = modifiers;
            let ev = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers };
            draw(app, h, vec![Event::PointerMoved(at)]);
            draw(app, h, vec![ev(true)]);
            draw(app, h, vec![ev(false)]);
            draw(app, h, vec![]);
            h.mods = egui::Modifiers::default();
        }
        let solo = h.rect_of(Id::new(("asolo", ub))).expect("track B's Solo").center();
        let takes = h.rect_of(Id::new(("atakes", ub))).expect("track B's take lanes button").center();
        click(&mut app, &mut h, solo, false);
        assert!(app.song.tracks[b].solo, "B soloed");
        assert!(!app.song.tracks[a].solo && !app.song.returns[0].solo, "the others' solos go, the return's too");
        // with Ctrl, another solo is added
        let ua = app.song.tracks[a].uid;
        let solo_a = h.rect_of(Id::new(("asolo", ua))).expect("track A's Solo").center();
        click(&mut app, &mut h, solo_a, true);
        assert!(app.song.tracks[a].solo && app.song.tracks[b].solo, "Ctrl adds a solo");
        let shown = app.song.tracks[b].show_takes;
        click(&mut app, &mut h, takes, false);
        assert_eq!(app.song.tracks[b].show_takes, !shown, "the take lanes show or hide");
    }

    /// #617: the right piece of a split, resized, keeps playing from where it starts.
    #[test]
    fn resizing_a_split_pieces_end_keeps_its_notes_playing() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let uid = app.song.tracks[a].uid;
        let mut c = Clip::midi("M", app.song.tracks[a].color, 8.0);
        c.looping = false;
        let (_, right) = ArrClip::new(0.0, 8.0, c).split(4.0);
        assert!((right.offset - 4.0).abs() < 1e-9);
        app.song.tracks[a].arrangement = vec![right];
        let mut h = crate::testui::Harness::new(1400.0, 700.0);
        draw(&mut app, &mut h, vec![]);
        draw(&mut app, &mut h, vec![]);
        let clip = h.rect_of(Id::new(("arrclip", uid, 0usize))).expect("the clip");
        let edge = h.rect_of(Id::new(("arredge", uid, 0usize))).expect("its end");
        let ppb = clip.width() / 4.0;
        let from = edge.center();
        let to = pos2(clip.left() + ppb * 7.0, from.y);
        let ev = crate::testui::button;
        draw(&mut app, &mut h, vec![Event::PointerMoved(from)]);
        draw(&mut app, &mut h, vec![ev(from, true)]);
        for k in 1..=6 {
            let p = from + (to - from) * (k as f32 / 6.0);
            draw(&mut app, &mut h, vec![Event::PointerMoved(p)]);
        }
        draw(&mut app, &mut h, vec![ev(to, false)]);
        let ac = &app.song.tracks[a].arrangement[0];
        assert!(ac.len > 4.0 + 1e-9, "the piece got longer: {}", ac.len);
        assert!((ac.clip.length - (ac.offset + ac.len)).abs() < 1e-9, "the clip runs to the piece's end: length {}, offset {}, len {}", ac.clip.length, ac.offset, ac.len);
    }

    /// #621: a resize drag whose clip is deleted partway through ends; it never takes over the
    /// clip that slid into its place.
    #[test]
    fn a_resize_drag_never_jumps_to_another_clip() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let uid = app.song.tracks[a].uid;
        let col = app.song.tracks[a].color;
        app.song.tracks[a].arrangement = vec![ArrClip::new(0.0, 4.0, Clip::midi("A", col, 4.0)), ArrClip::new(8.0, 4.0, Clip::midi("B", col, 4.0))];
        let mut h = crate::testui::Harness::new(1400.0, 700.0);
        draw(&mut app, &mut h, vec![]);
        draw(&mut app, &mut h, vec![]);
        let clip = h.rect_of(Id::new(("arrclip", uid, 0usize))).expect("clip A");
        let edge = h.rect_of(Id::new(("arredge", uid, 0usize))).expect("its end");
        let ppb = clip.width() / 4.0;
        let from = edge.center();
        let ev = crate::testui::button;
        draw(&mut app, &mut h, vec![Event::PointerMoved(from)]);
        draw(&mut app, &mut h, vec![ev(from, true)]);
        for k in 1..=3 {
            draw(&mut app, &mut h, vec![Event::PointerMoved(from + vec2(ppb * k as f32 * 0.5, 0.0))]);
        }
        // A goes while its end is held: B slides into its place in the list
        app.song.tracks[a].arrangement.remove(0);
        let to = pos2(clip.left() + ppb * 10.0, from.y);
        for k in 1..=4 {
            let p = from + (to - from) * (k as f32 / 4.0);
            draw(&mut app, &mut h, vec![Event::PointerMoved(p)]);
        }
        draw(&mut app, &mut h, vec![ev(to, false)]);
        let b = &app.song.tracks[a].arrangement[0];
        assert_eq!(b.clip.name, "B");
        assert!((b.len - 4.0).abs() < 1e-9 && (b.start - 8.0).abs() < 1e-9, "B untouched: start {}, len {}", b.start, b.len);
    }

    /// #618: a new empty MIDI clip takes the place of what lay there.
    #[test]
    fn a_new_midi_clip_replaces_what_lay_there() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let color = app.song.tracks[a].color;
        app.song.tracks[a].arrangement = vec![ArrClip::new(0.0, 8.0, Clip::midi("Old", color, 8.0))];
        app.arr_new_midi_clip(a, 2.0, 2.0);
        let t = &app.song.tracks[a];
        assert!(!lane_clips_overlap(t), "no two clips on top of each other: {:?}", t.arrangement.iter().map(|c| (c.start, c.len)).collect::<Vec<_>>());
        let Some(ClipSel::Arr(st, si)) = app.sel.clip() else { panic!("the new clip selected") };
        assert_eq!(st, a);
        assert_eq!(t.arrangement[si].clip.name, "MIDI Clip", "the selected one is the new clip");
        assert!((t.arrangement[si].start - 2.0).abs() < 1e-9);
    }

    /// #620: a frozen track's clips stay as they are.
    #[test]
    fn a_frozen_tracks_clips_cant_be_faded_deleted_split_or_duplicated() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let a = app.song.add_track(TrackKind::Audio, 0);
        let uid = app.song.tracks[a].uid;
        let mut c = Clip::midi("Render", app.song.tracks[a].color, 4.0);
        let ch = vec![0.0f32; 48000];
        c.audio = Some(AudioRef { path: "r.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(48000.0, vec![ch.clone(), ch]))) });
        app.song.tracks[a].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        let mut h = crate::testui::Harness::new(1400.0, 700.0);
        // not frozen: the fade handles are there
        draw(&mut app, &mut h, vec![]);
        draw(&mut app, &mut h, vec![]);
        assert!(h.rect_of(Id::new(("fade", uid, 0usize, false))).is_some(), "fade handles on a plain track");
        app.song.tracks[a].frozen = Some(Box::new(app.song.tracks[a].clone()));
        draw(&mut app, &mut h, vec![]);
        draw(&mut app, &mut h, vec![]);
        assert!(h.rect_of(Id::new(("fade", uid, 0usize, false))).is_none(), "no fade-in handle when frozen");
        assert!(h.rect_of(Id::new(("fade", uid, 0usize, true))).is_none(), "no fade-out handle when frozen");
        let before: Vec<(f64, f64)> = app.song.tracks[a].arrangement.iter().map(|c| (c.start, c.len)).collect();
        app.sel.set_clip(Some(ClipSel::Arr(a, 0)));
        app.start_marker = 2.0;
        app.split_at_marker();
        app.sel.set_clip(Some(ClipSel::Arr(a, 0)));
        app.duplicate_selected();
        app.sel.set_clip(Some(ClipSel::Arr(a, 0)));
        app.pr_focus = false;
        app.delete_selected();
        let after: Vec<(f64, f64)> = app.song.tracks[a].arrangement.iter().map(|c| (c.start, c.len)).collect();
        assert_eq!(after, before, "split, duplicate and delete left the frozen clip alone");
    }

    /// #622: Del removes every Ctrl+clicked clip, on every track, with the focused one.
    #[test]
    fn deleting_several_picked_clips_deletes_them_all() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        let ua = { let i = app.song.add_track(TrackKind::Midi, 0); app.song.tracks[i].uid };
        let ub = { let i = app.song.add_track(TrackKind::Midi, 0); app.song.tracks[i].uid };
        let at = |app: &App, u: u64| app.song.tracks.iter().position(|t| t.uid == u).unwrap();
        let (a, b) = (at(&app, ua), at(&app, ub));
        let col = app.song.tracks[a].color;
        app.song.tracks[a].arrangement = (0..3).map(|k| ArrClip::new(k as f64 * 4.0, 4.0, Clip::midi(&format!("A{k}"), col, 4.0))).collect();
        app.song.tracks[b].arrangement = (0..2).map(|k| ArrClip::new(k as f64 * 4.0, 4.0, Clip::midi(&format!("B{k}"), col, 4.0))).collect();
        app.sel.set_multi(vec![(a, 0), (a, 2), (b, 1)]);
        app.sel.set_clip(Some(ClipSel::Arr(a, 2)));
        app.pr_focus = false;
        app.delete_selected();
        let names = |t: usize| app.song.tracks[t].arrangement.iter().map(|c| c.clip.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(a), vec!["A1".to_string()]);
        assert_eq!(names(b), vec!["B0".to_string()]);
        assert!(app.sel.multi().is_empty() && app.sel.clip().is_none());
    }
}

/// The Arrangement's clips worked on several at once, driven through the whole app with the
/// mouse and keys, as in the original: a drag begun in a clip's body selects time across the
/// tracks and clips it covers (#796); a picked clip inside the selection dragged by its title
/// takes everything in the selection with it, Ctrl copies, as one Undo step (#797); Delete -
/// the key or the clip's menu - removes everything in the selection as one Undo step (#798).
#[cfg(test)]
mod time_selection_tests {
    use super::*;
    use crate::testui::Harness;
    use egui::{Event, PointerButton};

    type S = (App, Harness, eframe::Frame);

    /// Two MIDI tracks: clips at beats 0-4 and 8-12 on the first, 4-8 on the second; a grid of
    /// one beat, the Arrangement shown, drawn twice.
    fn set_up() -> S {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        for k in 0..2 {
            app.song.add_track(TrackKind::Midi, k);
        }
        app.song.fix();
        for (t, at, name) in [(0usize, 0.0, "a"), (0, 8.0, "c"), (1, 4.0, "b")] {
            app.song.tracks[t].arrangement.push(ArrClip::new(at, 4.0, crate::model::Clip::midi(name, [200, 120, 40], 4.0)));
        }
        app.view = crate::app::View::Arrange;
        app.arr_scroll = 0.0;
        app.arr_snap = true;
        app.arr_fixed = Some(1.0);
        app.show_detail = false;
        // (the Set as set up is the kept state the Undo steps go back to)
        app.changed();
        app.finish_edit();
        let h = Harness::new(1600.0, 1000.0);
        crate::craftui::install(&h.ctx);
        let mut s = (app, h, eframe::Frame::_new_kittest());
        run(&mut s, vec![]);
        run(&mut s, vec![]);
        s
    }

    /// A time selection over a folded group: Delete cuts it out of every track inside the group,
    /// a move by time moves their pieces, and a move to other tracks is refused until the group
    /// is unfolded - the members were left alone and the key swallowed (#817).
    #[test]
    fn a_time_selection_over_a_folded_group_reaches_its_tracks() {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        for k in 0..3 {
            app.song.add_track(TrackKind::Midi, k);
        }
        app.song.fix();
        for t in 0..3 {
            app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 8.0, crate::model::Clip::midi("c", [200, 120, 40], 8.0)));
        }
        let g = app.song.group_tracks(&[0, 1]).expect("a group");
        app.song.tracks[g].group_folded = true;
        let members = app.group_members(g);
        assert_eq!(members.len(), 2);
        let other = (0..app.song.tracks.len()).find(|&i| i != g && !members.contains(&i)).unwrap();
        app.view = crate::app::View::Arrange;
        app.changed();
        app.finish_edit();
        let spans = |app: &App, t: usize| -> Vec<(f64, f64)> {
            let mut v: Vec<(f64, f64)> = app.song.tracks[t].arrangement.iter().map(|c| (c.start, c.start + c.len)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        };
        // a move to other tracks: refused, and it says why
        app.arr_sel = Some((2.0, 6.0, g, g));
        app.move_arr_range(0.0, 1, false);
        assert!(app.status.contains("unfold"), "it says why: {}", app.status);
        for &m in &members {
            assert_eq!(spans(&app, m), vec![(0.0, 8.0)], "nothing moved");
        }
        // a move by time: the pieces move
        app.move_arr_range(8.0, 0, false);
        for &m in &members {
            assert_eq!(spans(&app, m), vec![(0.0, 2.0), (6.0, 8.0), (10.0, 14.0)], "{}", app.status);
        }
        assert_eq!(app.arr_sel, Some((10.0, 14.0, g, g)), "the selection moved with them on the group's lane");
        // Delete: cut out of both
        app.delete_selection();
        for &m in &members {
            assert_eq!(spans(&app, m), vec![(0.0, 2.0), (6.0, 8.0)], "{}", app.status);
        }
        assert_eq!(spans(&app, other), vec![(0.0, 8.0)], "a track outside the selection stays");
        // the time commands too: Consolidate joins each track's pieces into one clip
        app.arr_sel = Some((0.0, 8.0, g, g));
        app.consolidate();
        for &m in &members {
            assert_eq!(spans(&app, m), vec![(0.0, 8.0)], "{}", app.status);
        }
    }

    /// Edits that put a clip on the end of a lane leave the lane in start order, the clip they
    /// picked still picked: a split, a clip let go where nothing lay (as a drag does), a sample
    /// dropped on a lane (#934; a split left [0, 8, 2]).
    #[test]
    fn every_lane_edit_leaves_the_lane_in_start_order() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        app.song = crate::model::Song::empty();
        let t = app.song.add_track(TrackKind::Midi, 0);
        app.song.fix();
        for (at, name) in [(4.0, "A"), (8.0, "B")] {
            app.song.tracks[t].arrangement.push(ArrClip::new(at, 2.0, crate::model::Clip::midi(name, [200, 120, 40], 2.0)));
        }
        app.changed();
        app.finish_edit();
        let starts = |app: &App| app.song.tracks[t].arrangement.iter().map(|a| a.start).collect::<Vec<f64>>();
        let picked = |app: &App| match app.sel.clip() {
            Some(ClipSel::Arr(pt, k)) => app.song.tracks.get(pt).and_then(|tr| tr.arrangement.get(k)).map(|a| (a.clip.name.clone(), a.start)),
            _ => None,
        };
        // (a) A split at beat 5: the second piece is picked
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.start_marker = 5.0;
        app.split_at_marker();
        app.finish_edit();
        assert_eq!(starts(&app), vec![4.0, 5.0, 8.0]);
        assert_eq!(picked(&app).map(|p| p.1), Some(5.0), "the second piece is picked");
        // (b) B let go at beat 0, where nothing lies, as a drag leaves it
        let b = app.song.tracks[t].arrangement.iter().position(|a| a.clip.name == "B").unwrap();
        let id = app.song.tracks[t].arrangement[b].clip.id;
        app.song.tracks[t].arrangement[b].start = 0.0;
        app.sel.set_clip(Some(ClipSel::Arr(t, b)));
        app.land_arr_clip(t, b, id);
        app.changed();
        app.finish_edit();
        assert_eq!(starts(&app), vec![0.0, 4.0, 5.0], "in start order");
        assert_eq!(picked(&app), Some(("B".to_string(), 0.0)), "B still picked");
        // (c) a sample dropped on an audio lane after its clip
        let td = crate::test_dir::TestDir::new("lane-order");
        let wav = td.join("hit.wav");
        crate::engine::write_render(&vec![0.2f32; 9_600], &wav.to_string_lossy(), 48_000).unwrap();
        let au = app.song.add_track(TrackKind::Audio, 1);
        app.song.tracks[au].arrangement.push(ArrClip::new(8.0, 2.0, crate::model::Clip::midi("C", [0, 0, 0], 2.0)));
        app.changed();
        app.finish_edit();
        app.add_item(&crate::app::BrowserItem::Sample(wav.clone()), crate::app::DropTarget::ArrLane(au, 2.0));
        app.finish_edit();
        let s: Vec<f64> = app.song.tracks[au].arrangement.iter().map(|a| a.start).collect();
        assert!(s.len() == 2 && s.is_sorted_by(|x, y| x <= y), "{s:?}");
        assert!(matches!(app.sel.clip(), Some(ClipSel::Arr(pt, 0)) if pt == au), "the dropped sample picked: {:?}", app.sel.clip());
    }

    /// Consolidating track 1's clips picks the new clip on track 1, not a clip of the same place
    /// and length on track 0, which the next edit then hit (#922).
    #[test]
    fn consolidate_picks_its_own_new_clip() {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let b = app.song.add_track(TrackKind::Midi, 1);
        app.song.fix();
        app.song.tracks[a].arrangement.push(ArrClip::new(0.0, 8.0, crate::model::Clip::midi("Same", [200, 120, 40], 8.0)));
        for at in [0.0, 4.0] {
            app.song.tracks[b].arrangement.push(ArrClip::new(at, 4.0, crate::model::Clip::midi("Part", [40, 120, 200], 4.0)));
        }
        app.view = crate::app::View::Arrange;
        app.changed();
        app.finish_edit();
        app.arr_sel = Some((0.0, 8.0, b, b));
        app.consolidate();
        assert_eq!(app.song.tracks[b].arrangement.len(), 1, "{}", app.status);
        assert!(matches!(app.sel.clip(), Some(ClipSel::Arr(t, 0)) if t == b), "the new clip on track 1: {:?}", app.sel.clip());
    }

    /// The time selection 10..12 moved to 0 on its track: the lane stays in start order (the
    /// piece went on the end - #855), and the track's automation inside it moves with it, in
    /// place of what was where it lands (it stayed behind - #858).
    #[test]
    fn a_moved_time_selection_keeps_the_lane_in_order_and_takes_its_automation() {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        let t = app.song.add_track(TrackKind::Midi, 0);
        app.song.fix();
        for (at, name) in [(0.0, "A"), (4.0, "B"), (10.0, "C")] {
            app.song.tracks[t].arrangement.push(ArrClip::new(at, 2.0, crate::model::Clip::midi(name, [200, 120, 40], 2.0)));
        }
        let pt = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        app.song.tracks[t].auto = vec![AutoLane { target: AutoTarget::Volume, points: vec![pt(0.5, 0.5), pt(6.0, 0.6), pt(10.0, 0.2), pt(11.0, 0.8)], unlinked: 0.0 }];
        app.view = crate::app::View::Arrange;
        app.changed();
        app.finish_edit();
        app.arr_sel = Some((10.0, 12.0, t, t));
        app.move_arr_range(-10.0, 0, false);
        // (the lane is put in order as the edit settles, as after every edit - #934)
        app.finish_edit();
        let starts: Vec<f64> = app.song.tracks[t].arrangement.iter().map(|c| c.start).collect();
        assert_eq!(starts, vec![0.0, 4.0], "C in A's place, the lane in order: {}", app.status);
        assert_eq!(app.song.tracks[t].arrangement[0].clip.name, "C");
        let pts: Vec<(f64, f32)> = app.song.tracks[t].auto[0].points.iter().map(|p| (p.beat, p.value)).collect();
        assert_eq!(pts, vec![(0.0, 0.2), (1.0, 0.8), (6.0, 0.6)], "the ramp moved with C, in place of the point there");
    }

    fn run(s: &mut S, events: Vec<Event>) {
        let (app, h, frame) = s;
        crate::craftui::root_input(&h.ctx);
        let mut view = |ui: &mut egui::Ui| eframe::App::ui(app, ui, frame);
        h.frame(events, &mut view);
    }

    /// Where beat `beat` is on track `t`'s lane: `title` on the clips' title strip, else low in
    /// their body.
    fn at(s: &S, t: usize, beat: f64, title: bool) -> egui::Pos2 {
        let lane = s.0.drop_zones.iter().find(|(_, d)| matches!(d, crate::app::DropTarget::ArrLane(i, _) if *i == t)).map(|(r, _)| *r).expect("the lane is shown");
        let x = lane.left() + ((beat - s.0.arr_scroll as f64) as f32) * s.0.arr_zoom;
        egui::pos2(x, if title { lane.top() + 8.0 } else { lane.bottom() - 10.0 })
    }

    fn drag(s: &mut S, from: egui::Pos2, to: egui::Pos2) {
        let ev = crate::testui::button;
        run(s, vec![Event::PointerMoved(from)]);
        run(s, vec![ev(from, true)]);
        for k in 1..=8 {
            run(s, vec![Event::PointerMoved(from + (to - from) * (k as f32 / 8.0))]);
        }
        run(s, vec![ev(to, false)]);
        run(s, vec![]);
        run(s, vec![]);
    }

    /// Each track's clips as (start, length), in order.
    fn clips(app: &App) -> Vec<Vec<(f64, f64)>> {
        app.song.tracks.iter().map(|t| {
            let mut v: Vec<(f64, f64)> = t.arrangement.iter().map(|a| (a.start, a.len)).collect();
            v.sort_by(|x, y| x.0.total_cmp(&y.0));
            v
        }).collect()
    }

    fn start() -> Vec<Vec<(f64, f64)>> {
        vec![vec![(0.0, 4.0), (8.0, 4.0)], vec![(4.0, 4.0)]]
    }

    /// The selection: from beat 1 in clip a's body to beat 10 on the second track.
    fn select(s: &mut S) {
        let (from, to) = (at(s, 0, 1.0, false), at(s, 1, 10.0, false));
        drag(s, from, to);
    }

    /// A time selection on the third and fourth tracks, then the first track deleted: the
    /// selection stays on the same two tracks (now the second and third), and Delete cuts their
    /// clips, not the next track's. It kept its track numbers (#925).
    #[test]
    fn the_time_selection_follows_its_tracks_when_one_above_is_deleted() {
        let mut app = App::for_tests();
        app.view = crate::app::View::Arrange;
        app.song = crate::model::Song::empty();
        for k in 0..4 {
            let t = app.song.add_track(TrackKind::Midi, k);
            app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 8.0, crate::model::Clip::midi("c", [200, 120, 40], 8.0)));
        }
        app.song.fix();
        let uids: Vec<u64> = app.song.tracks.iter().map(|t| t.uid).collect();
        app.changed();
        app.finish_edit();
        app.keep_selection();
        app.arr_sel = Some((2.0, 4.0, 2, 3));
        app.keep_selection();
        app.delete_track(crate::model::TrackRef::Track(0));
        app.finish_edit();
        // the next frame, before any key acts
        app.keep_selection();
        assert_eq!(app.arr_sel, Some((2.0, 4.0, 1, 2)), "on the same tracks");
        app.delete_selection();
        app.finish_edit();
        let cut = |app: &App, u: u64| app.song.tracks.iter().find(|t| t.uid == u).map(|t| t.arrangement.len());
        assert_eq!(cut(&app, uids[1]), Some(1), "the track above the band untouched");
        assert_eq!(cut(&app, uids[2]), Some(2), "the band's first track cut");
        assert_eq!(cut(&app, uids[3]), Some(2), "the band's last track cut");
    }

    /// Clip a (0-4) made longer by its right edge to beat 10, over clip c (8-12): c gives way
    /// from 10, as under a moved clip; both played over each other (#924).
    #[test]
    fn a_clip_made_longer_over_the_next_one_takes_its_place() {
        let mut s = set_up();
        let edge = at(&s, 0, 4.0, false) - egui::vec2(2.0, 0.0);
        let to = at(&s, 0, 10.0, false) - egui::vec2(2.0, 0.0);
        drag(&mut s, edge, to);
        let lane = &clips(&s.0)[0];
        assert_eq!(lane[0].0, 0.0, "{}", s.0.status);
        let end = lane[0].0 + lane[0].1;
        assert!(end > 8.5, "a reaches past c's start: {lane:?}");
        assert!(lane.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0 + 1e-9), "no clips over each other: {lane:?}");
    }

    /// A clip that doesn't loop, its right edge dragged, plays to the end of its block from its Start
    /// marker too, and a split's right piece from where it starts (#1465).
    #[test]
    fn a_resized_clip_plays_to_its_blocks_end() {
        for (start, offset, end) in [(2.0, 0.0, 0.0), (2.0, 1.0, 0.0), (1.5, 0.0, 4.0), (0.0, 0.0, 0.0)] {
            let mut s = set_up();
            let a = &mut s.0.song.tracks[0].arrangement[0];
            (a.clip.looping, a.clip.start_marker, a.clip.end_marker, a.offset) = (false, start, end, offset);
            a.clip.notes = vec![crate::model::Note { pitch: 60, start: start + offset + 6.5, len: 0.25, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
            s.0.finish_edit();
            run(&mut s, vec![]);
            let edge = at(&s, 0, 4.0, false) - egui::vec2(2.0, 0.0);
            let to = at(&s, 0, 7.0, false) - egui::vec2(2.0, 0.0);
            drag(&mut s, edge, to);
            let a = &s.0.song.tracks[0].arrangement[0];
            assert_eq!(a.len, 7.0, "{}", s.0.status);
            assert_eq!(crate::model::once_len(&a.clip) - a.offset, 7.0, "start {start}, offset {offset}: it plays as long as its block");
            assert_eq!(crate::editops::arr_clip_notes(a).iter().map(|n| n.start).collect::<Vec<_>>(), [6.5], "start {start}, offset {offset}: the note near the end is heard");
        }
    }

    #[test]
    fn a_drag_begun_on_a_clip_selects_time_across_the_clips() {
        let mut s = set_up();
        select(&mut s);
        assert_eq!(s.0.arr_sel, Some((1.0, 10.0, 0, 1)), "beats 1 to 10 on both tracks are selected");
        assert_eq!(clips(&s.0), start(), "and no clip moved");
    }

    #[test]
    fn dragging_a_clip_in_the_selection_moves_the_selection_as_one_step() {
        let mut s = set_up();
        select(&mut s);
        // clip b, by its title, eight beats right
        let (from, to) = (at(&s, 1, 5.0, true), at(&s, 1, 13.0, true));
        drag(&mut s, from, to);
        // in it were a's beats 1-4, c's 8-10 and all of b: each moved on by eight beats (c's
        // 10-12, left behind, is covered by a's moved piece and gives way to it)
        assert_eq!(clips(&s.0), vec![vec![(0.0, 1.0), (9.0, 3.0), (16.0, 2.0)], vec![(12.0, 4.0)]], "{}", s.0.status);
        assert_eq!(s.0.arr_sel, Some((9.0, 18.0, 0, 1)), "the selection moved with them");
        s.0.undo();
        assert_eq!(clips(&s.0), start(), "one Undo puts it all back");
        // Ctrl copies: what was there stays
        run(&mut s, vec![]);
        select(&mut s);
        let (from, to) = (at(&s, 1, 5.0, true), at(&s, 1, 13.0, true));
        s.1.mods = egui::Modifiers::CTRL;
        drag(&mut s, from, to);
        s.1.mods = egui::Modifiers::default();
        assert_eq!(clips(&s.0), vec![vec![(0.0, 4.0), (8.0, 1.0), (9.0, 3.0), (16.0, 2.0)], vec![(4.0, 4.0), (12.0, 4.0)]], "{}", s.0.status);
        s.0.undo();
        assert_eq!(clips(&s.0), start(), "one Undo takes the copies away");
    }

    #[test]
    fn delete_removes_everything_in_the_selection_as_one_step() {
        let mut s = set_up();
        select(&mut s);
        let key = |pressed| Event::Key { key: egui::Key::Delete, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        run(&mut s, vec![key(true), key(false)]);
        run(&mut s, vec![]);
        assert_eq!(clips(&s.0), vec![vec![(0.0, 1.0), (10.0, 2.0)], vec![]], "the Delete key: everything in beats 1-10 gone");
        assert_eq!(s.0.arr_sel, Some((1.0, 10.0, 0, 1)), "the selection stays");
        s.0.undo();
        assert_eq!(clips(&s.0), start(), "one Undo brings it all back");
        // from the menu of a clip inside the selection
        run(&mut s, vec![]);
        select(&mut s);
        let click = |s: &mut S, at: egui::Pos2, button: PointerButton| {
            let ev = |pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
            run(s, vec![Event::PointerMoved(at)]);
            run(s, vec![ev(true)]);
            run(s, vec![ev(false)]);
            run(s, vec![]);
        };
        let b = at(&s, 1, 5.0, true);
        click(&mut s, b, PointerButton::Secondary);
        let item = s.1.find("Delete").unwrap_or_else(|| panic!("the clip's menu shows Delete: {:?}", s.1.labels()));
        click(&mut s, item.center(), PointerButton::Primary);
        run(&mut s, vec![]);
        assert_eq!(clips(&s.0), vec![vec![(0.0, 1.0), (10.0, 2.0)], vec![]], "the menu's Delete: everything in the selection gone");
        s.0.undo();
        assert_eq!(clips(&s.0), start(), "one Undo brings it all back");
    }
}
