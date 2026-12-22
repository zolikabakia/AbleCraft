//! Running AbleCraft's catalogued commands (`commands.rs`), and the keyboard's way to them:
//! a press with Ctrl (⌘ on macOS) or Alt is looked up in craft-libs' keymap, in the panel shown
//! (Arrangement or Session), and the command it names runs here. Plain keys and Shift keys stay
//! with `handle_keys`'s own rules (the computer MIDI keyboard's letters, the Play / Record /
//! Metronome / Draw keys chosen in Settings, mapped keys, the arrows and Enter).
//!
//! Each command does what its key did before the move; five keys that the menus showed but that
//! never reached their command (Ctrl+G, Ctrl+Shift+G, Ctrl+Alt+F, Ctrl+Shift+Alt+F and
//! Shift+Alt+T: an earlier branch swallowed them) now work.

use crate::app::{App, ClipSel, DetailMode, Pending2, View};
use crate::model::{TrackKind, TrackRef};
use craft_keymap::{Active, Chord, Key, Lookup, Mods, Platform};

impl App {
    /// A Ctrl/Alt press: true when it ran a catalogued command.
    pub(crate) fn key_command(&mut self, ctx: &egui::Context, key: egui::Key, mods: &egui::Modifiers) -> bool {
        // plain keys: the ones no text or note playing uses (Space, Enter, Home, Delete, the
        // F keys, ?); letters and digits stay with the key handler (the computer MIDI keyboard
        // plays them)
        let plain_ok = matches!(key, egui::Key::Space | egui::Key::Enter | egui::Key::Home | egui::Key::Delete | egui::Key::F9 | egui::Key::F10 | egui::Key::F11 | egui::Key::Questionmark);
        if !(mods.command || mods.ctrl || mods.mac_cmd || mods.alt || plain_ok) {
            return false;
        }
        // (Space and F9 are the catalog's Play and Record only while Settings keeps them so: with
        // another key chosen there, they are free)
        let plain = !(mods.command || mods.ctrl || mods.mac_cmd || mods.alt || mods.shift);
        if plain && ((key == egui::Key::Space && self.prefs.key_play != "Space") || (key == egui::Key::F9 && self.prefs.key_record != "F9")) {
            return false;
        }
        let Some(k) = Key::from_egui(key) else { return false };
        let chord = Chord::new(Mods::from_egui(mods, Platform::current()), k);
        let panel = if self.view_is_arrangement() { "Arrangement" } else { "Session" };
        match crate::commands::keymap().lookup(&chord, false, &Active::panel(panel)) {
            // (a known command takes its key even when it had nothing to do)
            Lookup::Run(c) => self.run_command_at(ctx, &c.id).is_some(),
            _ => false,
        }
    }

    /// Runs command `id`; false for an id it does not know (or one with nothing to do here),
    /// which the assistants and the control channel report as not done (#496).
    pub(crate) fn run_command(&mut self, ctx: &egui::Context, id: &str) -> bool {
        self.run_command_at(ctx, id) == Some(true)
    }

    /// Runs command `id`: None for an id it does not know here, Some(false) for one that had
    /// nothing to act on.
    fn run_command_at(&mut self, ctx: &egui::Context, id: &str) -> Option<bool> {
        // (an edit or create command acted only when it changed something it can change: most
        // return nothing, and #496's fix set `did` in five branches only, so the rest - Undo
        // with nothing to undo, Copy or Duplicate with nothing selected - were reported done
        // - #741)
        let edit = id.starts_with("edit.") || id.starts_with("create.");
        let before = self.act_mark();
        let done = self.run_command_inner(ctx, id)?;
        Some(done && (!edit || self.act_mark() != before))
    }

    fn run_command_inner(&mut self, ctx: &egui::Context, id: &str) -> Option<bool> {
        let mut did = true;
        let arr = self.view_is_arrangement();
        let sel_ti = if let TrackRef::Track(ti) = self.sel.track() { Some(ti) } else { None };
        match id {
            // File
            "file.new" => self.request_new(),
            "file.open" => self.request_open(),
            "file.save" => {
                // (done when it saved, or when it asks for a name - a Set with no file yet; a
                // save that failed is reported as not done: assistants and scripts were told it
                // ran - #710)
                let asks = self.path.is_none();
                did = self.save(false) || asks;
            }
            "file.save_as" => {
                self.save(true);
            }
            "file.export_audio" => self.export(),
            "file.quit" => self.request_quit(),
            // Edit
            "edit.undo" => self.undo(),
            "edit.redo" => self.redo(),
            "edit.cut" => self.copy(true),
            "edit.copy" => self.copy(false),
            "edit.paste" => self.paste(),
            "edit.duplicate" => self.duplicate_selected(),
            "edit.select_all" => self.select_all(),
            "edit.invert_selection" => self.invert_selection(),
            "edit.loop_selection" => self.loop_selected_clip(),
            "edit.group" => self.group_selected_track(),
            "edit.ungroup" => {
                if let Some(ti) = sel_ti.filter(|&ti| self.song.tracks.get(ti).is_some_and(|t| t.is_group)) {
                    self.ungroup(ti);
                } else {
                    did = false;
                }
            }
            // in the Session View a selected slot's stop button comes and goes; elsewhere it splits
            "edit.split" => self.split_or_stop_button(),
            "edit.consolidate" if arr => self.consolidate(),
            "edit.rename" => self.rename_selected(),
            "edit.freeze_track" => {
                if let Some(ti) = sel_ti {
                    if self.song.tracks.get(ti).is_some_and(|t| t.frozen.is_some()) {
                        self.unfreeze_track(ti);
                    } else if self.song.tracks.get(ti).is_some_and(|t| !t.is_group && (!t.arrangement.is_empty() || t.slots.iter().any(Option::is_some))) {
                        self.freeze_track(ti, true);
                    } else {
                        did = false;
                    }
                } else {
                    did = false;
                }
            }
            // the time commands work in the Arrangement; elsewhere their keys cut, paste, duplicate
            "edit.cut_time" if arr => self.time_edit("cut"),
            "edit.cut_time" => self.copy(true),
            // (the time commands only in the Arrangement, as the menu shows them)
            "edit.paste_time" if arr && matches!(self.clipboard, Some(crate::app::Clipboard::Time(_))) => self.paste(),
            "edit.paste_time" if !arr => self.paste(),
            "edit.duplicate_time" if arr => self.time_edit("duplicate"),
            "edit.duplicate_time" => self.duplicate_selected(),
            "edit.delete_time" if arr => self.time_edit("delete"),
            "edit.insert_silence" if arr => self.insert_silence(),
            "edit.quantize" => self.quantize_selected(),
            // Create
            "create.audio_track" => {
                self.insert_track(TrackKind::Audio);
            }
            "create.midi_track" => {
                self.insert_track(TrackKind::Midi);
            }
            "create.return_track" => self.insert_return_track(),
            "create.take_lane" => self.insert_take_lane(),
            "create.scene" => self.insert_scene(),
            "create.capture_scene" => self.capture_scene(),
            "create.midi_clip" => self.insert_empty_midi_clip(),
            "create.capture_midi" => self.capture_midi(),
            "create.fade" => {
                let audio = matches!(self.sel.clip(), Some(ClipSel::Arr(ti, ci)) if self.song.tracks.get(ti).and_then(|t| t.arrangement.get(ci)).is_some_and(|a| a.clip.is_audio()));
                if audio {
                    self.create_fade();
                } else {
                    did = false;
                }
            }
            // Playback
            "playback.play_from_insert" => {
                // (stopped, the playhead already waits at the insert marker: a stop then would
                // send it home and play from the Set's start - #805)
                self.stop_if_playing();
                self.play();
            }
            "playback.insert_to_playhead" => self.marker_to_playhead(),
            "playback.record_session" => self.session_record(),
            // View
            "view.second_window" => self.second_window = !self.second_window,
            "view.zoom_in" => {
                let z = self.prefs.ui_scale + 0.1;
                self.set_ui_zoom(ctx, z);
            }
            "view.zoom_out" => {
                let z = self.prefs.ui_scale - 0.1;
                self.set_ui_zoom(ctx, z);
            }
            "view.help_view" | "navigate.help_view" => self.show_shortcuts = true,
            "view.undo_history" => self.show_undo_history = !self.show_undo_history,
            "view.history_panel" => self.toggle_history_panel(),
            "view.clip_view" | "navigate.clip" => self.show_detail_mode(true),
            "view.device_view" | "navigate.device" => self.show_detail_mode(false),
            "view.expand_clip_view" => self.expand_detail(),
            "view.show_clip_view" => self.show_detail = !self.show_detail,
            "view.browser" => self.show_browser = !self.show_browser,
            "view.console" => self.toggle_console(),
            "view.headers_left" => {
                self.prefs.arr_headers_left = !self.prefs.arr_headers_left;
                self.prefs_dirty = true;
            }
            "view.groove_pool" | "navigate.groove_pool" => self.show_groove_pool_in_browser(),
            "view.search_browser" | "navigate.browser" => self.focus_search(ctx),
            "view.filter_view" => self.browser_tags_on = !self.browser_tags_on,
            "view.mixer" => self.show_mixer = !self.show_mixer,
            "view.overview" => self.show_overview = !self.show_overview,
            // Navigate
            "navigate.session" => self.show_main_view(false),
            "navigate.arrangement" => self.show_main_view(true),
            "navigate.browser_back" => self.browser_back(-1),
            "navigate.browser_forward" => self.browser_back(1),
            // Options
            "options.midi_map" => self.toggle_map_mode(false),
            "options.key_map" => self.toggle_map_mode(true),
            // Ctrl+1 / 2 / 4: in the Arrangement its grid (narrower, wider, snap); elsewhere
            // launch quantization
            "options.smaller_quantization" if arr => self.arr_grid_step(true),
            "options.smaller_quantization" => self.step_launch_quant(-1),
            "options.larger_quantization" if arr => self.arr_grid_step(false),
            "options.larger_quantization" => self.step_launch_quant(1),
            "options.quantization_on" if arr => self.toggle_arr_snap(),
            "options.quantization_on" => self.toggle_launch_quant(),
            "options.audio_engine" => self.toggle_audio_engine(),
            "options.settings" => self.show_prefs = true,
            // Settings on its MCP page (src/mcp_live.rs)
            "options.mcp" => {
                self.show_prefs = true;
                self.prefs_tab = 7;
            }
            // The commands below have plain keys, which stay with `handle_keys`'s own rules; they
            // run here when chosen from the native macOS menu bar (or by automation), doing what
            // their in-window menu entries do.
            "edit.delete" => self.delete_selection(),
            "edit.solo_track" => self.solo_selected(),
            "edit.arm_track" => self.arm_selected(),
            "playback.play" => self.toggle_play(),
            // (Shift+Space while playing stops, as it always did)
            "playback.continue" => {
                if self.rv.playing {
                    self.stop();
                } else {
                    self.continue_play();
                }
            }
            "playback.go_home" => self.set_position(0.0),
            "session.launch_selected" => {
                // (a slot left selected in the Session View isn't launched from the Arrangement)
                if let Some(ClipSel::Slot(t, s)) = self.sel.clip().filter(|_| self.view == View::Session) {
                    self.launch_clip(t, s);
                } else if let Some(s) = self.picked_scene().filter(|_| self.view == View::Session) {
                    self.launch_scene(s);
                } else {
                    did = false;
                }
            }
            "view.show_io" => self.show_io = !self.show_io,
            "view.show_sends" => self.show_sends = !self.show_sends,
            "view.show_returns" => self.show_returns = !self.show_returns,
            "arrange.zoom_in_time" => self.arr_zoom = (self.arr_zoom * 1.25).min(400.0),
            "arrange.zoom_out_time" => self.arr_zoom = (self.arr_zoom / 1.25).max(1.5),
            "options.quantization_none" | "options.quantization_16th" | "options.quantization_8th" | "options.quantization_quarter" | "options.quantization_bar" => {
                let (name, q) = match id {
                    "options.quantization_none" => ("None", 0.0),
                    // (the control bar's "1 Bar": the engine waits for the bar lines of the
                    // signature in force, so it is not a beat count fixed when pressed)
                    "options.quantization_bar" => ("1 Bar", 4.0),
                    "options.quantization_quarter" => ("1/4", 1.0),
                    "options.quantization_8th" => ("1/8", 0.5),
                    _ => ("1/16", 0.25),
                };
                self.song.quant = q;
                self.status = format!("Launch quantization: {name}");
                self.changed();
            }
            "view.clip_notes" => self.clip_tab = 0,
            "view.clip_envelopes" => self.clip_tab = 1,
            "view.clip_expression" => self.clip_tab = 2,
            "options.follow" => {
                self.prefs.follow = !self.prefs.follow;
                self.status = format!("Follow {}", if self.prefs.follow { "on" } else { "off" });
            }
            "playback.record_arrangement" => self.toggle_record(),
            "playback.metronome" => self.metronome = !self.metronome,
            "playback.back_to_arrangement" => self.engine.lock().back_to_arrangement(),
            "view.full_screen" => {
                let fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs));
            }
            "view.info" => self.toggle_info_view(),
            "view.toggle_main_view" => self.toggle_view(),
            "view.toggle_detail" => self.toggle_detail_mode(),
            "view.automation_mode" => self.toggle_automation_mode(),
            "view.fold_notes" => self.toggle_fold(1),
            "view.fold_scale" => self.toggle_fold(2),
            "options.computer_keyboard" => {
                self.keys_on = !self.keys_on;
                self.prefs.computer_keyboard = self.keys_on;
                self.prefs.save();
            }
            "options.draw_mode" => self.draw_mode = !self.draw_mode,
            "options.highlight_scales" => self.highlight_scale = !self.highlight_scale,
            "help.about" => self.show_about = true,
            // the right-click menus' own commands
            "edit.bounce" => self.bounce_to_new_track(),
            "edit.paste_bounced" => self.paste_bounced_audio(),
            "arrange.triplet_grid" => {
                self.arr_triplet = !self.arr_triplet;
                self.status = format!("Triplet grid {}", if self.arr_triplet { "on" } else { "off" });
            }
            "arrange.zoom_back" => {
                if let Some((z, s)) = self.arr_zoom_back.take() {
                    self.arr_zoom = z;
                    self.arr_scroll = s;
                }
            }
            "view.take_lanes" => self.toggle_take_lanes(),
            // (only while working in the note editor with notes picked: else the key is left to
            // the others)
            "notes.toggle_active" => {
                if !(self.detail == DetailMode::Clip && self.show_detail && self.pr_focus && self.toggle_notes_active()) {
                    return None;
                }
            }
            // the selected Session clip's own commands (its right-click menu shows their keys)
            "clip.crop" | "clip.follow_chain" => {
                // (with no Session clip picked the key is left to the key handler, as before)
                let Some(ClipSel::Slot(t, s)) = self.sel.clip() else { return None };
                if id == "clip.crop" {
                    if self.song.tracks.get(t).and_then(|tr| tr.slots.get(s)).and_then(|c| c.as_ref()).is_some_and(|c| c.is_audio()) {
                        return None;
                    }
                    self.crop_session_clip(t, s);
                } else {
                    self.follow_action_chain(t, s);
                }
            }
            _ => return None,
        }
        Some(did)
    }
}

/// The small steps the commands above share (each what its key did before).
impl App {
    fn view_is_arrangement(&self) -> bool {
        self.view == View::Arrange
    }

    fn request_new(&mut self) {
        self.request(Pending2::New);
    }

    fn request_open(&mut self) {
        self.request(Pending2::Open);
    }

    fn request_quit(&mut self) {
        self.request(Pending2::Quit);
    }

    /// Ctrl+E: a selected Session slot's stop button (outside the Clip View), else Split.
    fn split_or_stop_button(&mut self) {
        match self.sel.clip() {
            Some(ClipSel::Slot(t, s)) if self.view == View::Session && self.detail != DetailMode::Clip => self.toggle_stop_button(t, s),
            _ => self.split_at_marker(),
        }
    }

    fn insert_return_track(&mut self) {
        self.song.add_return();
        self.song.fix();
        self.changed();
    }

    fn marker_to_playhead(&mut self) {
        self.start_marker = self.rv.beat.max(0.0);
    }

    /// Shows the Clip View (`clip`) or the Device View.
    fn show_detail_mode(&mut self, clip: bool) {
        self.show_detail = true;
        self.detail = if clip { DetailMode::Clip } else { DetailMode::Devices };
    }

    fn show_groove_pool_in_browser(&mut self) {
        self.show_browser = true;
        self.browser_go("Grooves");
        self.show_groove_pool = true;
    }

    /// The Arrangement (`arrangement`) or the Session View.
    fn show_main_view(&mut self, arrangement: bool) {
        self.view = if arrangement { View::Arrange } else { View::Session };
    }

    /// Ctrl+K (`key`) or Ctrl+M: the Key Map or MIDI Map mode on or off; the other one off.
    pub(crate) fn toggle_map_mode(&mut self, key: bool) {
        if key {
            self.key_map_mode = !self.key_map_mode;
            self.midi_map_mode = false;
        } else {
            self.midi_map_mode = !self.midi_map_mode;
            self.key_map_mode = false;
            // (the notes held now end: the mode takes the keys' messages, note-offs too, so a
            // note held as it went on sounded until it was off and the key played again - #677)
            if self.midi_map_mode {
                self.release_live_notes();
            }
        }
        self.map_sel = None;
    }

    fn toggle_arr_snap(&mut self) {
        self.arr_snap = !self.arr_snap;
        self.status = format!("Snap to grid {}", if self.arr_snap { "on" } else { "off" });
    }
}

impl App {
    /// Fold to Notes (1) or to Scale (2) on, or off when it is already on.
    fn toggle_fold(&mut self, fold: u8) {
        self.pr_fold = if self.pr_fold == fold { 0 } else { fold };
        self.pr_fold_h = None;
        self.sel.set_editor(None);
    }
}

#[cfg(test)]
mod tests {
    use craft_keymap::{Active, Chord, Key, Lookup, Mods, Platform};

    fn run(keys: (bool, bool, bool, Key), panel: &str) -> Option<String> {
        let (cmd, alt, shift, key) = keys;
        let chord = Chord::new(Mods { cmd, ctrl: false, alt, shift }, key);
        match crate::commands::keymap().lookup(&chord, false, &Active::panel(panel)) {
            Lookup::Run(c) => Some(c.id),
            _ => None,
        }
    }

    /// Play From Insert Marker pressed while stopped plays from the insert marker, not from the
    /// Set's start (#805: the stop it ran first sent a stopped playhead home).
    #[test]
    fn play_from_insert_while_stopped_starts_at_the_marker() {
        let ctx = egui::Context::default();
        let mut app = crate::app::App::for_tests();
        let marker = 16.0 * app.song.bar_len();
        app.set_position(marker);
        assert!(!app.engine.lock().playing);
        assert!(app.run_command(&ctx, "playback.play_from_insert"));
        let rt = app.engine.lock();
        assert!(rt.playing, "it plays");
        assert_eq!(rt.beat, marker, "from the insert marker, not the Set's start");
    }

    /// No command an assistant may run changes the person's saved settings: each is run on a
    /// fresh window and the settings compared (#494, #604, and the Info View and History
    /// panel switches - #649).
    #[test]
    fn assistant_commands_leave_the_saved_settings_alone() {
        let ctx = egui::Context::default();
        let mut changed = vec![];
        for c in crate::commands::COMMANDS.iter() {
            // (File's save and new need the person's answers or write files: not run here)
            if crate::mcp_live::command_level(c.id).is_none() || c.id.starts_with("file.") {
                continue;
            }
            let mut app = crate::app::App::for_tests();
            app.prefs_dirty = false;
            let before = app.prefs.clone();
            app.run_command(&ctx, c.id);
            if app.prefs != before || app.prefs_dirty {
                changed.push(c.id);
            }
        }
        assert!(changed.is_empty(), "an assistant could change saved settings with: {changed:?}");
    }

    /// Save run as a command says whether it saved: a write that failed is reported as not done
    /// (assistants and scripts were told it ran - #710).
    #[test]
    fn a_failed_save_is_reported_as_not_done() {
        let dir = crate::test_dir::TestDir::new("save-710");
        let ctx = egui::Context::default();
        let mut app = crate::app::App::for_tests();
        // a "folder" that is a file: the write fails
        std::fs::write(dir.join("blocker"), b"a file").unwrap();
        app.path = Some(dir.join("blocker").join("Set.ablecraft"));
        assert!(!app.run_command(&ctx, "file.save"), "the failed save is reported as not done");
        app.path = Some(dir.join("Set.ablecraft"));
        assert!(app.run_command(&ctx, "file.save"), "a save that worked is done");
        assert!(dir.join("Set.ablecraft").is_file());
    }

    /// The keys reach the commands their menu entries name, in the panel shown.
    #[test]
    fn keys_reach_their_commands() {
        let (c, a, s) = (true, true, true);
        // (Ctrl, Alt, Shift, key), the view, the command
        type Case = ((bool, bool, bool, Key), &'static str, &'static str);
        let cases: &[Case] = &[
            ((c, false, false, Key::S), "Session", "file.save"),
            ((c, false, s, Key::S), "Session", "file.save_as"),
            ((c, false, false, Key::I), "Arrangement", "edit.insert_silence"),
            ((c, false, false, Key::I), "Session", "create.scene"),
            // the keys the menus showed but the key handler never reached
            ((c, false, false, Key::G), "Arrangement", "edit.group"),
            ((c, false, s, Key::G), "Arrangement", "edit.ungroup"),
            ((c, a, false, Key::F), "Arrangement", "create.fade"),
            ((c, a, s, Key::F), "Session", "edit.freeze_track"),
            ((false, a, s, Key::T), "Session", "create.take_lane"),
            ((c, false, false, Key::Equals), "Session", "view.zoom_in"),
            ((c, false, false, Key::Plus), "Session", "view.zoom_in"),
            ((false, a, false, Key::Num1), "Arrangement", "navigate.session"),
            ((c, a, false, Key::Num6), "Session", "view.groove_pool"),
            ((c, false, false, Key::Comma), "Session", "options.settings"),
        ];
        for (keys, panel, want) in cases {
            assert_eq!(run(*keys, panel).as_deref(), Some(*want), "{keys:?} in the {panel}");
        }
        // a command's second keys find it too
        assert_eq!(run((c, false, s, Key::Z), "Session").as_deref(), Some("edit.redo"), "Ctrl+Shift+Z is Redo's second keys");
        // the keys that used to be handled outside the catalog (round 26)
        for (keys, want) in [
            ((false, false, false, Key::Home), "playback.go_home"),
            ((false, false, false, Key::Enter), "session.launch_selected"),
            ((false, false, false, Key::Space), "playback.play"),
            ((false, false, s, Key::Space), "playback.continue"),
            ((false, false, false, Key::F9), "playback.record_arrangement"),
            ((c, a, false, Key::I), "view.show_io"),
            ((c, false, false, Key::Num9), "options.quantization_bar"),
            ((false, a, s, Key::F), "options.follow"),
            ((false, a, s, Key::Num2), "view.clip_envelopes"),
        ] {
            assert_eq!(run(keys, "Session").as_deref(), Some(want), "{keys:?}");
        }
        let _ = Platform::current();
    }

    /// Every catalogued command whose keys use Ctrl or Alt has a case in `run_command` (only
    /// Close Window, greyed in the menu too, has nothing to run).
    #[test]
    fn every_ctrl_or_alt_command_runs() {
        // (the code only, not these tests: an id named in a test passed with its case gone - #447)
        let all = include_str!("command_run.rs");
        let src = all.split("#[cfg(test)]").next().unwrap_or(all);
        for c in crate::commands::COMMANDS {
            let modified = c.keys.split('|').any(|k| k.contains("Ctrl+") || k.contains("Alt+"));
            if modified && c.id != "file.close_window" {
                assert!(src.contains(&format!("\"{}\"", c.id)), "{} ({}) has no case in run_command", c.id, c.keys);
            }
        }
    }
}
