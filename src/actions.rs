//! Small actions behind menu entries and shortcuts, plus two small windows
//! (File Manager, Undo History).

use crate::app::{App, ClipSel, DetailMode, Rename, View};
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, Id, Rect, Sense, pos2, vec2};

impl App {
    pub fn toggle_view(&mut self) {
        self.view = if self.view == View::Session { View::Arrange } else { View::Session };
    }

    pub fn toggle_detail_mode(&mut self) {
        self.show_detail = true;
        self.detail = if self.detail == DetailMode::Clip { DetailMode::Devices } else { DetailMode::Clip };
    }

    /// Zoom In/Out (+/-): the person's rule — plain + and - change the row
    /// height only, Shift+plus and Shift+minus change the time zoom only. In
    /// the arrangement the +/- zooms the timeline.
    pub fn zoom_editor(&mut self, f: f32, shift: bool) {
        if self.show_detail && self.detail == DetailMode::Clip && self.pr_view.is_some() {
            let anchor = self.pr_view.map(|(g, _, _)| g.center()).unwrap();
            if shift {
                self.pr_zoom_h_at(f, anchor);
                self.status = format!("Clip time zoom: {:.2}", self.pr_zoom);
            } else {
                self.pr_zoom_v_at(f, anchor);
                self.status = format!("Clip zoom: {:.0} px per row", self.pr_row_h);
            }
        } else if self.view == View::Arrange {
            self.arr_zoom = (self.arr_zoom * f).clamp(1.5, 400.0);
            self.status = format!("Arrangement zoom: {:.0} px per bar", self.arr_zoom * self.song.bar_len() as f32);
        }
    }

    pub fn expand_detail(&mut self) {
        self.show_detail = true;
        self.prefs.detail_h = if self.prefs.detail_h < 400.0 { 640.0 } else { 240.0 };
    }

    pub fn focus_search(&mut self, ctx: &egui::Context) {
        self.show_browser = true;
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("focus_search"), true));
    }

    pub fn set_ui_zoom(&mut self, ctx: &egui::Context, z: f32) {
        let z = z.clamp(0.6, 2.0);
        self.prefs.ui_scale = z;
        Self::apply_zoom(ctx, z);
        self.prefs.save();
    }

    /// 100% means one screen pixel per unit, like the original, whatever the system's
    /// display scaling is; the user's zoom setting multiplies that.
    pub fn apply_zoom(ctx: &egui::Context, z: f32) {
        let native = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.5);
        let want = z.clamp(0.6, 2.0) / native;
        if (ctx.zoom_factor() - want).abs() > 1e-3 {
            ctx.set_zoom_factor(want);
        }
    }

    /// Automation Mode: shows every track's automation lane in the timeline.
    /// (A deleted track's stays noted, for Undo to bring its lane back with it, and counts for nothing until
    /// then: the button stood on with no lane in sight - #1810.)
    pub fn automation_mode(&self) -> bool {
        self.song.all_tracks().any(|t| self.auto_show.contains(&t.uid))
    }

    pub fn toggle_automation_mode(&mut self) {
        if !self.automation_mode() {
            let uids: Vec<u64> = self.song.tracks.iter().map(|t| t.uid).collect();
            self.auto_show.extend(uids);
            self.view = View::Arrange;
        } else {
            self.auto_show.clear();
        }
    }

    pub fn toggle_record(&mut self) {
        // (Record switched off with keys down: their notes are recorded up to here - #1263)
        if self.record {
            self.record_held_notes();
        }
        self.record = !self.record;
        if self.record && !self.rv.playing {
            if self.prefs.count_in_bars > 0 {
                self.play_with_count_in();
            } else {
                self.play();
            }
        }
    }

    /// Shift+Space: carries on from where playback stopped.
    pub fn continue_play(&mut self) {
        let mut rt = self.engine.lock();
        if rt.playing {
            return;
        }
        // (the playhead went back to the insert marker when it stopped: read from there, this was
        // Play again - #1258)
        rt.beat = self.stopped_at.take().filter(|(_, marker)| *marker == self.start_marker).map_or(self.start_marker, |(b, _)| b);
        rt.metronome = self.metronome;
        rt.play();
    }

    /// Ctrl+L: loop the arrangement's time selection, or the selected arrangement clip.
    pub fn loop_selected_clip(&mut self) {
        // (a time selection only where it is seen: in the Session View the one left behind in the
        // Arrangement moved its loop - #1611)
        if let Some((a, b, _, _)) = self.arr_sel.filter(|(a, b, _, _)| self.view == crate::app::View::Arrange && b - a > 1e-6) {
            self.song.loop_start = a;
            self.song.loop_len = b - a;
            self.song.loop_on = true;
            self.changed();
            return;
        }
        if let Some(ClipSel::Arr(t, i)) = self.shown_clip()
            && let Some(a) = self.song.tracks.get(t).and_then(|tr| tr.arrangement.get(i)) {
                self.song.loop_start = a.start;
                self.song.loop_len = a.len;
                self.song.loop_on = true;
                self.changed();
            }
    }

    /// Ctrl+R: renames whatever is selected: a clip, else a device (in the Device View), else
    /// the track.
    pub fn rename_selected(&mut self) {
        if self.view == crate::app::View::Arrange
            && let Some(i) = self.sel_locator.filter(|i| *i < self.song.locators.len()) {
                self.renaming = Some((crate::app::Rename::Locator(i), self.song.locators[i].name.clone()));
                return;
            }
        if let Some(sel) = self.shown_clip()
            && let Some(c) = self.clip_ref(sel) {
                self.renaming = Some((Rename::Clip(sel), c.name.clone()));
                return;
            }
        if self.detail == crate::app::DetailMode::Devices
            && let Some(d) = self.sel.device().and_then(|i| self.song.track(self.sel.track()).and_then(|t| t.devices.get(i))) {
                self.renaming = Some((Rename::Device(self.sel.track(), d.uid), d.display_name()));
                return;
            }
        if let Some(t) = self.song.track(self.sel.track()) {
            self.renaming = Some((Rename::Track(self.sel.track()), t.name.clone()));
        }
    }

    pub fn solo_selected(&mut self) {
        let tr = self.sel.track();
        // (the Main track has no solo)
        if tr == TrackRef::Master {
            return;
        }
        let on = self.song.track(tr).map(|t| !t.solo).unwrap_or(false);
        // (exclusive: every other solo goes, the returns' too)
        for t in self.song.tracks.iter_mut().chain(self.song.returns.iter_mut()) {
            t.solo = false;
        }
        if let Some(t) = self.song.track_mut(tr) {
            t.solo = on;
        }
        self.changed();
    }

    pub fn arm_selected(&mut self) {
        // (an undo step only when a track was armed or disarmed: a return, Main, a group or a
        // frozen track can't be - the arm buttons aren't shown on them either - #616)
        let TrackRef::Track(ti) = self.sel.track() else { return };
        let Some(t) = self.song.tracks.get_mut(ti) else { return };
        if !t.can_arm() {
            return;
        }
        t.arm = !t.arm;
        // like the arm buttons: arming is exclusive - the others let go
        if t.arm {
            for (k, o) in self.song.tracks.iter_mut().enumerate() {
                if k != ti {
                    o.arm = false;
                }
            }
        }
        self.changed();
    }

    /// Where Insert Empty MIDI Clip puts it in the Arrangement, and how long it is: the time
    /// selection, or a bar at the insert mark, as long as bars are there (#1282).
    pub(crate) fn new_clip_span(&self) -> (f64, f64) {
        match self.arr_sel {
            Some((a, b, _, _)) if b - a > 1e-6 => (a, b - a),
            _ => (self.start_marker, self.song.bar_info(self.start_marker).2),
        }
    }

    pub fn insert_empty_midi_clip(&mut self) {
        // (each branch hands the exact track that gets the clip to its primitive, which refuses
        // a frozen one and says so by name - #780; a frozen MIDI track has become an audio
        // track, so the branches ask `takes_midi_clips`, not its kind - #852)
        // in the arrangement: over the time selection, or one bar at the insert mark
        if self.view == crate::app::View::Arrange {
            if let TrackRef::Track(t) = self.sel.track()
                && self.song.tracks.get(t).is_some_and(|x| x.takes_midi_clips()) {
                    let (start, len) = self.new_clip_span();
                    self.arr_new_midi_clip(t, start, len);
                    return;
                }
            self.status = "Select a MIDI track first.".into();
            return;
        }
        if let Some(ClipSel::Slot(t, s)) = self.sel.clip()
            && self.song.tracks.get(t).is_some_and(|x| x.takes_midi_clips() && x.slots.get(s).is_some_and(|c| c.is_none())) {
                self.new_midi_clip(t, s);
                return;
            }
        if let TrackRef::Track(t) = self.sel.track() {
            // (a Set with no tracks: nothing to insert into - not a crash)
            if self.song.tracks.get(t).is_some_and(|x| x.takes_midi_clips())
                && let Some(s) = self.song.tracks[t].slots.iter().position(|x| x.is_none()) {
                    self.new_midi_clip(t, s);
                    return;
                }
        }
        self.status = "Select an empty slot on a MIDI track first.".into();
    }

    pub fn select_neighbor_track(&mut self, dir: i32) {
        // (the tracks shown: one inside a folded group was picked out of sight, and Solo, Arm or
        // Rename then worked on it - #1138)
        let vis = self.visible_tracks();
        // (from a return or the Main track: down goes to the first track, up to the last)
        let next = match self.sel.track() {
            TrackRef::Track(i) if dir > 0 => vis.iter().find(|&&v| v > i).or(vis.first()),
            TrackRef::Track(i) => vis.iter().rev().find(|&&v| v < i).or(vis.last()),
            _ if dir > 0 => vis.first(),
            _ => vis.last(),
        };
        if let Some(&next) = next {
            self.sel.set_track(TrackRef::Track(next));
            self.sel.set_clip(None);
            // (a device number belonged to the old track's chain: another track's device at
            // that number was never picked)
            self.sel.set_device(None);
        }
    }

    const QUANTS: [f64; 9] = [0.125, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

    pub fn step_launch_quant(&mut self, dir: i32) {
        let cur = if self.song.quant > 0.0 { self.song.quant } else if self.saved_quant > 0.0 { self.saved_quant } else { 4.0 };
        // (from a value not in the list, the nearest one: a triplet steps from its neighbour)
        let i = Self::QUANTS.iter().enumerate().min_by(|a, b| (a.1.ln() - cur.ln()).abs().total_cmp(&(b.1.ln() - cur.ln()).abs())).map(|(i, _)| i).unwrap_or(5) as i32;
        self.song.quant = Self::QUANTS[(i + dir).clamp(0, Self::QUANTS.len() as i32 - 1) as usize];
        self.changed();
    }

    pub fn toggle_launch_quant(&mut self) {
        if self.song.quant > 0.0 {
            self.saved_quant = self.song.quant;
            self.song.quant = 0.0;
        } else {
            self.song.quant = if self.saved_quant > 0.0 { self.saved_quant } else { 4.0 };
        }
        self.changed();
    }

    pub fn toggle_audio_engine(&mut self) {
        if self.audio_on {
            self.audio_off();
        } else {
            self.audio_on = true;
            self.engine.restart(self.prefs.output_device.clone());
            self.status = "Audio engine on.".into();
        }
    }

    /// Switches the audio engine off, from the menu, the control bar or Settings.
    pub(crate) fn audio_off(&mut self) {
        self.audio_on = false;
        // (as Stop does it, with the takes put in the Set: it left them open, and the next
        // recording went into them - #1261)
        self.finish_recording();
        self.stop();
        {
            let mut rt = self.engine.lock();
            rt.stop();
            // (every port and channel: nothing is left sounding with the engine off)
            rt.release_midi_out(true);
        }
        self.engine.close();
        self.status = "Audio engine off. Turn it back on from Options.".into();
    }

    /// Save Set As Template: a copy of this Set in the User Library's Templates folder, where
    /// the browser lists it (double-click opens it as a new start).
    pub fn save_template(&mut self) {
        let dir = crate::library::user_library_dir().join("Templates");
        let _ = std::fs::create_dir_all(&dir);
        let base = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "My Template".into());
        let mut p = dir.join(format!("{base}.ablecraft"));
        let mut k = 2;
        while p.exists() {
            p = dir.join(format!("{base} {k}.ablecraft"));
            k += 1;
        }
        match self.write_set(&p) {
            Ok(()) => {
                crate::browser::refresh_folders();
                self.notify(&format!("Saved as a template: User Library > Templates > {}", p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()));
            }
            Err(e) => self.notify(&format!("Could not save the template: {e}")),
        }
    }

    /// Invert Selection: in the open MIDI clip, the selected notes become unselected and the
    /// rest selected.
    pub fn invert_selection(&mut self) {
        let Some(n) = self.sel.clip().and_then(|c| self.clip_ref(c)).map(|c| c.notes.len()) else { return };
        let sel: std::collections::HashSet<usize> = self.sel.notes().iter().copied().collect();
        self.sel.set_notes((0..n).filter(|i| !sel.contains(i)).collect());
        self.detail = crate::app::DetailMode::Clip;
        self.pr_focus = true;
    }

    /// Saves the current Set as the one File > New starts from.
    pub fn save_default_set(&mut self) {
        self.save_default_set_to(&crate::prefs::app_dir().join("Default.ablecraft"));
    }

    /// Save as Default Set, to `p` (a test gives a folder of its own).
    pub(crate) fn save_default_set_to(&mut self, p: &std::path::Path) {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        // (as a save: hosted plug-ins give their state first, so File > New brings them back as
        // they are now; and through `write_set`, which counts the file as written, so a render
        // only the Default Set uses isn't deleted on exit - #755)
        match self.write_set(p) {
            Ok(_) => self.notify("Saved as the default Set. File > New Set starts from it."),
            Err(e) => self.notify(&format!("Could not save the default Set: {e}")),
        }
    }

    pub fn extra_windows(&mut self, ctx: &egui::Context) {
        if self.show_files {
            let mut open = true;
            crate::craftdlg::tool_window(ctx, "files", "File Manager", &mut open, [460.0, 320.0], crate::craftdlg::Place::Middle, |ui| {
                ui.label(egui::RichText::new("Audio files used by this Set").color(DIM()));
                ui.separator();
                let mut any = false;
                egui::ScrollArea::vertical().id_salt("files_list").show(ui, |ui| {
                    // (every sample: clips and take lanes, samplers, kits and zones in racks,
                    // frozen originals - each file once per track)
                    let mut seen = std::collections::HashSet::new();
                    for (name, a) in self.song.audio_refs() {
                        if a.path.is_empty() || !seen.insert((name, a.path.as_str())) {
                            continue;
                        }
                        any = true;
                        let ok = a.data.is_some();
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(if ok { "OK" } else { "Missing" }).color(if ok { GREEN } else { RED }));
                            ui.label(format!("{}  ({})", a.path, name));
                        });
                    }
                });
                if !any {
                    ui.label("This Set doesn't use any audio files.");
                }
            });
            self.show_files = open;
        }
        if self.show_undo_history {
            // (the floating window; the History panel in the bottom area shows the same)
            // (nothing is kept from here - this is drawing code; a change not yet kept shows as
            // a row of its own, and a click goes through the history's door, which keeps it
            // first: the numbers below count it)
            let pending = self.change_pending();
            let (u, r) = self.undo_steps();
            let mut open = true;
            let (done, ahead) = self.undo_history();
            // a click on a step goes back (or forward) to just after it
            let mut go: Option<(bool, usize)> = None;
            let place = crate::craftdlg::Place::At(Align2::RIGHT_TOP, ctx.content_rect().right_top() + vec2(-24.0, 112.0));
            crate::craftdlg::tool_window(ctx, "undo_history", "Undo History", &mut open, [280.0, 320.0], place, |ui| {
                ui.label(egui::RichText::new("Click a step to go back to just after it; greyed steps can be redone.").small().color(crate::theme::g(160)));
                ui.add_space(4.0);
                egui::ScrollArea::vertical().max_height(260.0).stick_to_bottom(true).show(ui, |ui| {
                    // the Set as it was opened, then every step in order
                    // (with the oldest steps let go, the first row is the earliest step kept, not
                    // the Set as it was opened)
                    // (at the undo limit, keeping the change in progress lets go of this row: it
                    // can't be gone back to)
                    let gone = self.pending_lets_go_earliest();
                    let first = if self.undo_dropped > 0 { format!("Earliest kept ({} older let go)", self.undo_dropped) } else { "Set opened".to_string() };
                    let first = if gone { egui::RichText::new(format!("{first} - let go when the change is kept")).color(crate::theme::g(80)) } else { egui::RichText::new(first) };
                    let extra = pending as usize;
                    if ui.selectable_label(done.is_empty() && !pending, first).clicked() && (!done.is_empty() || pending) && !gone {
                        go = Some((true, done.len() + extra));
                    }
                    for (i, n) in done.iter().enumerate() {
                        let current = i + 1 == done.len() && !pending;
                        if ui.selectable_label(current, format!("{}. {n}", i + 1)).clicked() && !current {
                            go = Some((true, done.len() - 1 - i + extra));
                        }
                    }
                    if pending {
                        let _ = ui.selectable_label(true, format!("{}. (change in progress)", done.len() + 1));
                    }
                    // (with a change in progress the steps that could be redone are let go once it
                    // is kept: they can't be clicked)
                    for (j, n) in ahead.iter().enumerate() {
                        let t = egui::RichText::new(format!("{}. {n}", done.len() + extra + j + 1)).color(crate::theme::g(if pending { 80 } else { 110 }));
                        if ui.selectable_label(false, t).clicked() && !pending {
                            go = Some((false, j + 1));
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    // (handled once after the window: the frame lays its body out twice)
                    if ui.add_enabled(u > 0 || pending, egui::Button::new("Undo").min_size(vec2(70.0, 0.0))).clicked() {
                        go = Some((true, 1));
                    }
                    if ui.add_enabled(r > 0 && !pending, egui::Button::new("Redo").min_size(vec2(70.0, 0.0))).clicked() {
                        go = Some((false, 1));
                    }
                    ui.label(egui::RichText::new(format!("{u} back, {r} ahead")).small().color(crate::theme::g(150)));
                });
            });
            if let Some((back, k)) = go {
                self.history_go(back, k);
            }
            self.show_undo_history = open;
        }
    }
}

impl App {
    /// The History panel in `r` (the bottom area, beside the Info View): the Set as it was
    /// opened, then every step taken, newest at the bottom; the current step marked, the steps
    /// that can be redone greyed. A click on a step goes back (or forward) to just after it;
    /// Undo and Redo below.
    pub fn history_view(&mut self, ui: &mut egui::Ui, r: Rect) {
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, crate::theme::rr(2.0), crate::theme::g(54));
        let strip = Rect::from_min_size(r.min, vec2(r.width(), 20.0));
        p.rect_filled(strip, egui::CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, crate::theme::g(70));
        // (nothing is kept from here - this is drawing code, and keeping a change hands the Set
        // to the engine mid-frame; a change not yet kept shows as a row of its own, and a click
        // goes through the history's door, which keeps it first: the numbers count it)
        let pending = self.change_pending();
        let extra = pending as usize;
        let gone = self.pending_lets_go_earliest();
        let (done, ahead) = self.undo_history();
        let (u, rd) = self.undo_steps();
        let dropped = self.undo_dropped;
        p.text(pos2(strip.left() + 7.0, strip.center().y), Align2::LEFT_CENTER, "History", egui::FontId::proportional(12.5), crate::theme::g(222));
        p.text(pos2(strip.right() - 7.0, strip.center().y), Align2::RIGHT_CENTER, format!("{u} back, {rd} ahead"), egui::FontId::proportional(10.5), crate::theme::g(170));
        let foot = Rect::from_min_max(pos2(r.left(), r.bottom() - 26.0), r.max);
        let list = Rect::from_min_max(pos2(r.left() + 2.0, strip.bottom() + 2.0), pos2(r.right() - 2.0, foot.top() - 2.0));
        let mut go: Option<(bool, usize)> = None;
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(list));
        lui.set_clip_rect(list);
        egui::ScrollArea::vertical().id_salt("history_panel").auto_shrink([false, false]).stick_to_bottom(true).show(&mut lui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = ui.available_width();
            let row = |ui: &mut egui::Ui, text: String, current: bool, later: bool| -> egui::Response {
                let (rr, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click());
                let fill = if current { crate::theme::sel_row() } else if resp.hovered() { crate::theme::g(64) } else { Color32::TRANSPARENT };
                ui.painter().rect_filled(rr, 0.0, fill);
                let col = if later { crate::theme::g(120) } else if current { crate::theme::g(255) } else { crate::theme::g(210) };
                ui.painter().with_clip_rect(rr).text(pos2(rr.left() + 6.0, rr.center().y), Align2::LEFT_CENTER, text, egui::FontId::proportional(12.0), col);
                resp
            };
            // (with the oldest steps let go - Settings > File & Folder > Undo steps - the first
            // row is the earliest step kept, not the Set as it was opened)
            // (at the undo limit, keeping the change in progress lets go of this row: greyed,
            // it can't be gone back to)
            let first = if dropped > 0 { format!("Earliest kept ({dropped} older let go)") } else { "Set opened".to_string() };
            let first = if gone { format!("{first} - let go when the change is kept") } else { first };
            if row(ui, first, done.is_empty() && !pending, gone).clicked() && (!done.is_empty() || pending) && !gone {
                go = Some((true, done.len() + extra));
            }
            for (i, n) in done.iter().enumerate() {
                let current = i + 1 == done.len() && !pending;
                if row(ui, format!("{}. {n}", i + 1), current, false).clicked() && !current {
                    go = Some((true, done.len() - 1 - i + extra));
                }
            }
            if pending {
                let _ = row(ui, format!("{}. (change in progress)", done.len() + 1), true, false);
            }
            // (with a change in progress the steps that could be redone are let go once it is
            // kept: they can't be clicked)
            for (j, n) in ahead.iter().enumerate() {
                if row(ui, format!("{}. {n}", done.len() + extra + j + 1), false, true).clicked() && !pending {
                    go = Some((false, j + 1));
                }
            }
        });
        let hr = ui.interact(list, Id::new("history_panel_hint"), Sense::hover());
        self.hint(&hr, "History", "Every step you took, newest at the bottom. Click one to go back to just after it; greyed steps come after the current one and can be redone.");
        // Undo and Redo
        let half = (foot.width() - 12.0) / 2.0;
        let ub = Rect::from_min_size(pos2(foot.left() + 4.0, foot.top() + 3.0), vec2(half, 20.0));
        let rb = Rect::from_min_size(pos2(ub.right() + 4.0, foot.top() + 3.0), vec2(half, 20.0));
        // (greyed, and not answering, with nothing to undo or redo)
        let button = |ui: &mut egui::Ui, id: &str, r: Rect, label: &str, live: bool| -> egui::Response {
            let resp = ui.interact(r, Id::new(id), if live { Sense::click() } else { Sense::hover() });
            let fill = if !live { crate::theme::g(44) } else if resp.hovered() { crate::theme::g(80) } else { crate::theme::g(64) };
            ui.painter().rect_filled(r, crate::theme::rr(3.0), fill);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, label, egui::FontId::proportional(12.0), if live { crate::theme::g(225) } else { crate::theme::g(110) });
            resp
        };
        let ur = button(ui, "history_undo", ub, "Undo", u > 0 || pending);
        let rr = button(ui, "history_redo", rb, "Redo", rd > 0 && !pending);
        self.hint(&ur, "Undo", &format!("Goes one step back ({}).", crate::commands::keys("edit.undo")));
        self.hint(&rr, "Redo", &format!("Goes one step forward again ({}).", crate::commands::keys("edit.redo")));
        if ur.clicked() && (u > 0 || pending) {
            go = Some((true, 1));
        }
        if rr.clicked() && rd > 0 && !pending {
            go = Some((false, 1));
        }
        if let Some((back, k)) = go {
            self.history_go(back, k);
        }
    }
}

/// Continue Playback (#1258).
#[cfg(test)]
mod continue_tests {
    use crate::app::{App, Pending2};

    /// Shift+Space carries on from where playback stopped, not from the insert marker, unless the
    /// position was set since.
    #[test]
    fn continue_playback_goes_on_from_the_stop() {
        type Case = (&'static str, fn(&mut App), f64);
        let ways: [Case; 7] = [
            ("nothing in between", |_| {}, 9.0),
            ("the marker set", |a| a.set_position(4.0), 4.0),
            ("the marker set where it was", |a| a.set_position(2.0), 2.0),
            ("a time selected", |a| a.start_marker = 5.0, 5.0),
            ("Stop pressed again", |a| a.stop_pressed(), 0.0),
            ("Return Play Position", |a| a.set_position(0.0), 0.0),
            ("another Set", |a| a.do_action(Pending2::New), 0.0),
        ];
        for (what, then, from) in ways {
            for stop in ["Space", "Shift+Space", "the Stop button"] {
                let ctx = egui::Context::default();
                let mut app = App::for_tests();
                app.set_position(2.0);
                app.run_command(&ctx, "playback.play");
                app.engine.lock().beat = 9.0;
                match stop {
                    "Space" => {
                        app.run_command(&ctx, "playback.play");
                    }
                    "Shift+Space" => {
                        app.run_command(&ctx, "playback.continue");
                    }
                    _ => app.stop_pressed(),
                };
                assert_eq!(app.engine.lock().beat, 2.0, "back at the marker, as ever");
                app.rv.beat = 2.0;
                then(&mut app);
                app.rv.beat = app.engine.lock().beat;
                app.run_command(&ctx, "playback.continue");
                let rt = app.engine.lock();
                assert!(rt.playing);
                assert_eq!(rt.beat, from, "{what}, stopped by {stop}");
            }
        }
        // stopped again further on: from there; Play starts from the marker
        let mut app = App::for_tests();
        app.play();
        app.engine.lock().beat = 9.0;
        app.stop();
        app.continue_play();
        app.engine.lock().beat = 12.0;
        app.stop();
        app.play();
        assert_eq!(app.engine.lock().beat, 0.0);
        // another Set, the marker at the start in both
        app.engine.lock().beat = 9.0;
        app.stop();
        app.do_action(Pending2::New);
        app.continue_play();
        assert_eq!(app.engine.lock().beat, 0.0, "a new Set");
    }
}

/// The Arm shortcut arms only what the arm buttons can (not a group or a frozen track), and
/// alone, as the buttons do (#616).
#[cfg(test)]
mod arm_shortcut_tests {
    use crate::app::App;
    use crate::model::{TrackKind, TrackRef};

    #[test]
    fn the_arm_shortcut_follows_the_buttons_rules() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let b = app.song.add_track(TrackKind::Midi, 1);
        let g = app.song.group_tracks(&[b]).expect("a group");
        app.finish_edit();
        app.song.tracks[a].arm = true;
        app.sel.set_track(TrackRef::Track(g));
        app.arm_selected();
        assert!(!app.song.tracks[g].arm, "a group isn't armed");
        let b = app.song.tracks.iter().position(|t| !t.is_group && t.uid != app.song.tracks[a].uid).unwrap();
        app.sel.set_track(TrackRef::Track(b));
        app.arm_selected();
        assert!(app.song.tracks[b].arm, "the picked track is armed");
        assert!(!app.song.tracks[a].arm, "and the other lets go");
    }
}

/// Insert MIDI Clip (Ctrl+Shift+M) on a frozen MIDI track adds nothing and leaves its render
/// whole, in the Arrangement and in the Session View (#780).
#[cfg(test)]
mod frozen_insert_tests {
    use crate::app::{App, View};
    use crate::app::ClipSel;
    use crate::model::{ArrClip, Clip, Note, TrackKind, TrackRef};

    /// Insert MIDI Clip checks the track that gets the clip: with an unfrozen audio track's
    /// slot picked and a frozen MIDI track selected, the frozen one is named and left alone;
    /// with a frozen MIDI track's empty slot picked and another MIDI track selected, the message
    /// names the frozen one - it was a nameless "that track is frozen" worked out from another
    /// rule than the one placing the clip (#852).
    #[test]
    fn insert_midi_clip_checks_the_track_that_gets_it() {
        let freeze = |app: &mut App, t: usize, name: &str| {
            app.song.tracks[t].name = name.into();
            app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
            app.song.tracks[t].kind = TrackKind::Audio;
        };
        // (1)
        let mut app = App::for_tests();
        app.view = View::Session;
        let a = app.song.add_track(TrackKind::Audio, 0);
        let b = app.song.add_track(TrackKind::Midi, 1);
        freeze(&mut app, b, "Frozen Keys");
        app.finish_edit();
        let before = serde_json::to_string(&app.song.tracks[b].slots).unwrap();
        app.sel.set_clip(Some(ClipSel::Slot(a, 0)));
        app.sel.set_track(TrackRef::Track(b));
        app.insert_empty_midi_clip();
        assert_eq!(serde_json::to_string(&app.song.tracks[b].slots).unwrap(), before, "the frozen track is left alone");
        assert!(app.status.contains("Frozen Keys") && app.status.contains("frozen"), "{}", app.status);
        // (2)
        let mut app = App::for_tests();
        app.view = View::Session;
        let a = app.song.add_track(TrackKind::Midi, 0);
        let b = app.song.add_track(TrackKind::Midi, 1);
        app.song.tracks[b].name = "Lead".into();
        freeze(&mut app, a, "Frozen Pad");
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(a, 0)));
        app.sel.set_track(TrackRef::Track(b));
        app.insert_empty_midi_clip();
        let landed = app.song.tracks[b].slots.iter().any(|c| c.is_some());
        assert!(landed || app.status.contains("Frozen Pad"), "the clip goes to Lead or the frozen track is named: {}", app.status);
        assert!(!app.status.contains("Lead is frozen"), "{}", app.status);
        assert!(app.song.tracks[a].slots.iter().all(|c| c.is_none()), "nothing on the frozen track");
    }

    #[test]
    fn insert_midi_clip_leaves_a_frozen_track_alone() {
        let td = crate::test_dir::TestDir::new("frozen-insert");
        let mut app = App::for_tests();
        app.path = Some(td.join("Set.ablecraft"));
        let t = app.song.add_track(TrackKind::Midi, 0);
        let synth = app.song.device("subtractive_synth").unwrap();
        app.song.tracks[t].devices = vec![synth];
        let mut c = Clip::midi("c", [0, 0, 0], 8.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 8.0, c));
        app.finish_edit();
        app.freeze_track(t, true);
        assert!(app.song.tracks[t].frozen.is_some());
        let arr = app.song.tracks[t].arrangement.len();
        let slots = app.song.tracks[t].slots.iter().filter(|s| s.is_some()).count();
        for (vn, view) in [("Arrangement", View::Arrange), ("Session", View::Session)] {
            app.view = view;
            app.sel.set_track(TrackRef::Track(t));
            app.sel.set_clip(if view == View::Session { Some(ClipSel::Slot(t, 0)) } else { None });
            app.start_marker = 2.0;
            app.insert_empty_midi_clip();
            assert_eq!(app.song.tracks[t].arrangement.len(), arr, "{vn}: the render is whole");
            assert_eq!(app.song.tracks[t].slots.iter().filter(|s| s.is_some()).count(), slots, "{vn}: no clip in a slot");
            assert!(app.status.contains("frozen"), "{vn}: it says why: {}", app.status);
        }
        // a frozen track that is still a MIDI track (a Set file's, or one an edit left so): no
        // empty clip cut into its render
        let m = app.song.add_track(TrackKind::Midi, 0);
        let mut render = Clip::midi("render", [0, 0, 0], 8.0);
        render.notes.push(Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.song.tracks[m].arrangement.push(ArrClip::new(0.0, 8.0, render));
        app.song.tracks[m].frozen = Some(Box::new(app.song.tracks[m].clone()));
        for (vn, view) in [("Arrangement", View::Arrange), ("Session", View::Session)] {
            app.view = view;
            app.sel.set_track(TrackRef::Track(m));
            app.sel.set_clip(if view == View::Session { Some(ClipSel::Slot(m, 0)) } else { None });
            app.start_marker = 2.0;
            app.insert_empty_midi_clip();
            let a = &app.song.tracks[m].arrangement;
            assert!(a.len() == 1 && a[0].len == 8.0, "{vn}: the render is whole ({} pieces)", a.len());
            assert!(app.song.tracks[m].slots.iter().all(|s| s.is_none()), "{vn}: no clip in a slot");
        }
    }
}
