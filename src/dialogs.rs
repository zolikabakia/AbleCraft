//! Windows on top of the main view: save prompt, recovery, preferences, export, shortcuts,
//! rename, about, and the small pop-up notices.

use crate::app::{App, Pending2, Rename};
use crate::engine::ExportRange;
use crate::widgets::*;
use egui::{Align2, Color32, Key, Rect, Sense, pos2, vec2};

/// Darkens everything behind a question and catches every click there, so nothing behind it
/// can be edited while it is open. Returns true when the darkened area was clicked.
fn modal_backdrop(ctx: &egui::Context, id: &str) -> bool {
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::new(("backdrop", id)))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
            ui.painter().rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
            resp.clicked()
        })
        .inner
}

/// The Groove Pool's Base choices (beats, name), named as the note grids are everywhere else:
/// 1/8T is a third of a beat, 1/16T a sixth. ('1/8T' was 1/6 here: a groove set to it ran on a
/// 1/16-triplet grid - #725.)
pub(crate) const GROOVE_BASES: [(f64, &str); 6] = [(1.0, "1/4"), (0.5, "1/8"), (1.0 / 3.0, "1/8T"), (0.25, "1/16"), (1.0 / 6.0, "1/16T"), (0.125, "1/32")];

#[cfg(test)]
mod groove_base_tests {
    /// Every Groove Pool Base means what the same name means on the note grids (#725).
    #[test]
    fn groove_bases_match_the_note_grids() {
        for (v, name) in super::GROOVE_BASES {
            let grid = crate::clippanel::GRIDS.iter().find(|g| g.0 == name).unwrap_or_else(|| panic!("{name} is a note grid"));
            assert!((grid.1 - v).abs() < 1e-12, "{name}: {v} here, {} on the note grids", grid.1);
        }
    }
}

/// What Network Sync lets others do, said next to the setting.
pub(crate) const NET_SYNC_OPEN: &str = "There is no pairing or password: while it is on, any device on the same network can change the tempo, and with Start/Stop Sync start and stop playback. Switch it off on a network you don't trust.";

impl App {
    /// Key Map mode's list of mappings (like the original's Mapping Browser): key, control,
    /// Min and Max (the range a knob flips over) and a button to take the mapping away.
    fn key_mappings_window(&mut self, ctx: &egui::Context) {
        if !self.key_map_mode && !self.midi_map_mode {
            self.km_win_rect = None;
            return;
        }
        // the same list serves both modes: keys in Key Map mode, MIDI sources in MIDI Map mode
        let midi = self.midi_map_mode;
        // (index, source, target, enabled, range)
        type Row = (usize, String, String, bool, (f32, f32));
        let rows: Vec<Row> = if midi {
            self.song.midi_maps.iter().enumerate().map(|(i, m)| (i, m.src.label(), self.describe_target(m.target), crate::model::target_has_range(m.target), m.range())).collect()
        } else {
            self.song.key_maps.iter().enumerate().map(|(i, m)| (i, m.key.clone(), self.describe_target(m.target), m.has_range(), m.range())).collect()
        };
        let ports: Vec<String> = self.midi_in.as_ref().map(|m| m.ports.clone()).unwrap_or_default();
        let mut drop_row: Option<usize> = None;
        let mut edits: Vec<(usize, f32, f32)> = vec![];
        let title = if midi { "MIDI Mappings" } else { "Key Mappings" };
        let mut rescan = false;
        // (Close leaves the mapping mode)
        let mut open = true;
        let place = crate::craftdlg::Place::At(Align2::LEFT_BOTTOM, ctx.content_rect().left_bottom() + vec2(12.0, -40.0));
        let win = crate::craftdlg::tool_window(ctx, "mappings", title, &mut open, [480.0, 360.0], place, |ui| {
            if midi {
                let txt = if ports.is_empty() { "No MIDI input found. Connect a keyboard or controller, then click Rescan MIDI Inputs.".to_string() } else { format!("MIDI in: {}", ports.join(", ")) };
                ui.label(egui::RichText::new(txt).small().color(crate::theme::g(160)));
                // (here too: it asked for a restart, closing the Set - #1640)
                if ports.is_empty() && crate::craftdlg::button(ui, "Rescan MIDI Inputs") {
                    rescan = true;
                }
            }
            if rows.is_empty() {
                ui.label(if midi { "Click a blue control, then move a knob or hit a pad on your controller." } else { "Click an orange control, then press a key." });
                return;
            }
            egui::Grid::new("keymaps").striped(true).num_columns(5).spacing([12.0, 4.0]).show(ui, |ui| {
                for h in [if midi { "MIDI" } else { "Key" }, "Control", "Min", "Max", ""] {
                    ui.label(egui::RichText::new(h).small().color(crate::theme::g(150)));
                }
                ui.end_row();
                for (i, key, what, ranged, (lo, hi)) in &rows {
                    ui.label(egui::RichText::new(key).strong());
                    ui.label(what);
                    if *ranged {
                        let (mut a, mut b) = (lo * 100.0, hi * 100.0);
                        let ra = ui.add(egui::DragValue::new(&mut a).range(0.0..=100.0).speed(0.5).fixed_decimals(0).suffix(" %"));
                        let rb = ui.add(egui::DragValue::new(&mut b).range(0.0..=100.0).speed(0.5).fixed_decimals(0).suffix(" %"));
                        if ra.changed() || rb.changed() {
                            edits.push((*i, a / 100.0, b / 100.0));
                        }
                    } else {
                        ui.label("");
                        ui.label("");
                    }
                    if ui.small_button("\u{2715}").on_hover_text(if midi { "Unmap this control" } else { "Unmap this key" }).clicked() {
                        drop_row = Some(*i);
                    }
                    ui.end_row();
                }
            });
        });
        if rescan {
            self.rescan_midi();
        }
        // the orange overlay keeps out from under this window
        self.km_win_rect = win;
        if !open {
            self.key_map_mode = false;
            self.midi_map_mode = false;
            self.map_sel = None;
            self.km_win_rect = None;
        }
        for (i, a, b) in edits {
            if midi {
                if let Some(m) = self.song.midi_maps.get_mut(i) {
                    m.lo = Some(a);
                    m.hi = Some(b);
                }
            } else if let Some(m) = self.song.key_maps.get_mut(i) {
                m.lo = Some(a);
                m.hi = Some(b);
            }
            self.changed();
        }
        if let Some(i) = drop_row {
            if midi && i < self.song.midi_maps.len() {
                self.song.midi_maps.remove(i);
                self.changed();
            } else if !midi && i < self.song.key_maps.len() {
                self.song.key_maps.remove(i);
                self.changed();
            }
        }
    }

    pub fn windows(&mut self, ctx: &egui::Context) {
        self.key_map_overlay(ctx);
        self.key_mappings_window(ctx);
        self.save_prompt(ctx);
        self.portable_prompt(ctx);
        self.recover_prompt(ctx);
        self.prefs_window(ctx);
        self.export_window(ctx);
        self.shortcuts_window(ctx);
        self.groove_pool_window(ctx);
        if self.show_about {
            // a craft information dialog (src/craftdlg.rs); Close or Escape closes it
            let heading = format!("AbleCraft {}", crate::app::version_text());
            let lines: [(&str, bool); 6] = [
                ("A clip and timeline based music workstation written in pure Rust.", false),
                ("A pre-release: much works, but it is young - keep copies of Sets you care about.", true),
                ("Most instruments and effects are AbleCraft's own; the Compressor, EQs, Saturator, reverb, Sampler and some others are borrowed from the SoundCraft DSP library, and VST3 / CLAP hosting from its plug-in hosts (MIT OR Apache-2.0).", false),
                ("Window and controls: egui / eframe (the ArtCraft team's fork). Audio: cpal. MIDI ports: midir.", false),
                ("Audio files, MIDI files, SoundFonts, the FFT, filter designs, settings, shortcuts, menus, file dialogs, dialogs and safe saving: the craft-libs libraries (MIT OR Apache-2.0).", false),
                ("Credits and licences for everything borrowed are in the program: Licences opens them as a text.", true),
            ];
            let mut pick = 0;
            crate::craftdlg::carrier("about").show(ctx, |ui| crate::craftdlg::question(ui, "About AbleCraft", &heading, &lines, &["Licences", "Close"], 1, &mut pick));
            if pick == 1 {
                self.open_licences(&crate::prefs::app_dir().join("Licences.txt"));
            }
            if pick == 2 || crate::craftui::escape_pressed(ctx) {
                self.show_about = false;
            }
        }
        self.rename_window(ctx);
    }

    /// The licences inside the program written to `to` and opened in the person's text editor
    /// (#1189).
    fn open_licences(&mut self, to: &std::path::Path) {
        match crate::files::write_atomic(to, crate::LICENCES) {
            Ok(()) => crate::library::open_url(&to.to_string_lossy()),
            Err(e) => self.notify(&format!("Couldn't write the licences to {}: {e}", to.display())),
        }
    }

    fn save_prompt(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending.clone() else { return };
        // clicking away closes the question (like Cancel); nothing behind it can be edited
        let clicked_away = modal_backdrop(ctx, "save");
        let name = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled".into());
        let mut choice;
        // a craft question (src/craftdlg.rs): Don't Save, Cancel and Save (the main action);
        // Enter saves, Escape cancels
        let heading = format!("Save changes to \"{name}\" before {}?", match action {
            Pending2::Quit => "closing",
            Pending2::New => "starting a new set",
            _ => "opening another set",
        });
        let mut pick = 0;
        crate::craftdlg::carrier("save").show(ctx, |ui| {
            crate::craftdlg::question(ui, "Save changes?", &heading, &[("Your changes are lost if you don't save them.", true)], &["Don't Save", "Cancel", "Save"], 2, &mut pick);
        });
        choice = match pick {
            1 => 2,
            2 => 3,
            3 => 1,
            _ => 0,
        };
        if choice == 0 && ctx.input(|i| i.key_pressed(Key::Enter)) {
            choice = 1;
        }
        if choice == 0 && crate::craftui::escape_pressed(ctx) {
            choice = 3;
        }
        if clicked_away && choice == 0 {
            choice = 3;
        }
        match choice {
            1 => {
                // saved now: the action runs; asking for a name first: the action runs once it is
                // saved (and not at all when the name is cancelled)
                let asks_name = self.path.is_none();
                match self.save_and_outcome(false, Some(action.clone())) {
                    crate::app::SaveOutcome::Saved => {
                        self.pending = None;
                        self.do_action(action);
                    }
                    // (waiting for a drag to end - this save, not an older one - or asking for a
                    // name: the action runs once it is saved; the question is answered)
                    crate::app::SaveOutcome::Waiting => self.pending = None,
                    crate::app::SaveOutcome::NotSaved if asks_name => self.pending = None,
                    crate::app::SaveOutcome::NotSaved => {}
                }
            }
            2 => {
                // (the changes stay marked until the Set is really replaced: with the file
                // picker cancelled, or a file that won't open, they were counted as saved - #1284)
                self.pending = None;
                self.do_action(action);
            }
            3 => self.pending = None,
            _ => {}
        }
    }

    /// Export Portable Set with plug-ins on returns, groups or Main: a question naming them -
    /// they stay live in the copy and are missing on a computer without them. Export Anyway goes
    /// on to the file dialog; Cancel, Escape or a click away ends it (#713).
    fn portable_prompt(&mut self, ctx: &egui::Context) {
        let Some(live) = self.portable_ask.clone() else { return };
        let clicked_away = modal_backdrop(ctx, "portable");
        let lines: Vec<(&str, bool)> = live.iter().map(|l| (l.as_str(), false)).chain(std::iter::once(("They stay in the copy as they are and are missing on a computer without them.", true))).collect();
        let mut pick = 0;
        crate::craftdlg::carrier("portable").show(ctx, |ui| {
            crate::craftdlg::question(ui, "Export Portable Set?", "These plug-ins are on return tracks, groups, Main or tracks without clips, which can't be frozen:", &lines, &["Cancel", "Export Anyway"], 1, &mut pick);
        });
        let go = pick == 2 || (pick == 0 && ctx.input(|i| i.key_pressed(Key::Enter)));
        let stop = pick == 1 || (pick == 0 && (crate::craftui::escape_pressed(ctx) || clicked_away));
        if go {
            self.portable_ask = None;
            self.export_portable_now();
        } else if stop {
            self.portable_ask = None;
        }
    }

    fn recover_prompt(&mut self, ctx: &egui::Context) {
        let Some(entry) = self.recover.clone() else { return };
        let _ = modal_backdrop(ctx, "recover");
        let when = std::time::SystemTime::now()
            .duration_since(entry.saved)
            .ok()
            .map(|d| {
                let m = d.as_secs() / 60;
                let (n, unit) = if m < 60 { (m, "minute") } else if m < 60 * 48 { (m / 60, "hour") } else { (m / 1440, "day") };
                format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
            })
            .unwrap_or_default();
        
        // a craft question (src/craftdlg.rs): Discard, then Recover (the main action)
        let autosaved = format!("Autosaved {when}.");
        let mut pick = 0;
        crate::craftdlg::carrier("recover").show(ctx, |ui| {
            crate::craftdlg::question(ui, "Recover unsaved work?", "AbleCraft didn't close normally last time, but an autosaved copy of your work was kept.", &[(&autosaved, true)], &["Discard", "Recover"], 1, &mut pick);
        });
        let choice = match pick {
            1 => 2,
            2 => 1,
            _ => 0,
        };
        match choice {
            1 => self.recover_now(),
            2 => self.discard_recovery(),
            _ => {}
        }
    }

    pub(crate) fn prefs_window(&mut self, ctx: &egui::Context) {
        // the page area's width and height (points), the same for every page
        const SETTINGS_PAGE: [f32; 2] = [560.0, 470.0];
        if !self.show_prefs {
            return;
        }
        let mut open = true;
        let mut changed = false;
        // (a performance setting changed this frame)
        let mut perf = false;
        let mut restart: Option<Option<String>> = None;
        // a craft panel (src/craftdlg.rs) in AbleCraft's colours: its pages stay AbleCraft's layout;
        // Close or Escape closes it
        let mut settings_closed = false;
        crate::craftdlg::carrier("settings").show(ctx, |ui| {
            crate::craftdlg::panel(ui, "Settings", &mut settings_closed, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(160.0);
                    // the original's tab names, in its order (the numbers are the tab ids)
                    for (i, t, icon) in [
                        (0, "Display & Input", &crate::icons::MONITOR),
                        (4, "Theme & Colors", &crate::icons::PALETTE),
                        (1, "Audio", &crate::icons::SPEAKER),
                        (6, "Link, Tempo & MIDI", &crate::icons::PIANO),
                        (2, "File & Folder", &crate::icons::FOLDER),
                        (5, "Plug-Ins", &crate::icons::PLUG),
                        (3, "Record, Warp & Launch", &crate::icons::RECORD),
                        (7, "MCP (AI assistants)", &crate::icons::ASSISTANT),
                    ] {
                        let (r, resp) = ui.allocate_exact_size(vec2(158.0, 28.0), Sense::CLICK);
                        let sel = self.prefs_tab == i;
                        let fill = if sel { crate::theme::sel_row() } else if resp.hovered() { crate::theme::g(64) } else { Color32::TRANSPARENT };
                        ui.painter().rect_filled(r, crate::theme::rr(3.0), fill);
                        if sel {
                            ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(0.0, 6.0), vec2(3.0, r.height() - 12.0)), 1.5, ACCENT());
                        }
                        let col = if sel { crate::theme::g(255) } else { TEXT() };
                        crate::icons::draw(ui.painter(), Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(15.0, 15.0)), icon, if sel { ACCENT() } else { ICON() });
                        ui.painter().text(pos2(r.left() + 31.0, r.center().y), Align2::LEFT_CENTER, t, egui::FontId::proportional(12.5), col);
                        if resp.clicked() {
                            self.prefs_tab = i;
                        }
                    }
                });
                ui.separator();
                // one size for every page, so the window neither grows nor moves when the page
                // changes; a long page scrolls inside it
                ui.vertical(|ui| {
                    ui.set_width(SETTINGS_PAGE[0]);
                    ui.set_height(SETTINGS_PAGE[1]);
                    egui::ScrollArea::vertical().id_salt(("settings_page", self.prefs_tab)).max_height(SETTINGS_PAGE[1]).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(SETTINGS_PAGE[0] - 14.0);
                    match self.prefs_tab {
                        7 => changed |= self.mcp_prefs(ui),
                        0 => {
                            ui.heading("Display & Input");
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Zoom (interface size)");
                                // (a craft slider, in steps of 10 %; Reset puts it back to 100 %)
                                let now = (self.prefs.ui_scale * 100.0) as f64;
                                let mut z = crate::craftdlg::slider(ui, "zoom", "Zoom", now, 60.0..=200.0, "%").map(|z| (z / 10.0).round() * 10.0);
                                if (now - 100.0).abs() > 0.5 && crate::craftdlg::button(ui, "Reset") {
                                    z = Some(100.0);
                                }
                                if let Some(z) = z.filter(|z| (z - now).abs() > 1e-6) {
                                    self.prefs.ui_scale = z as f32 / 100.0;
                                    App::apply_zoom(ctx, self.prefs.ui_scale);
                                    changed = true;
                                }
                            });
                            // (what is on, not only the switch: hidden with the bottom panel it is off here,
                            // and ticking it brings it back)
                            // (History in its place for lack of room: unticked here, and ticking
                            // brings it back first)
                            let mut info = self.info_on() && !(self.history_first && self.history_shown && !self.info_shown);
                            if crate::craftdlg::toggle(ui, &mut info, "Show the Info View (help for what is under the pointer)") {
                                self.set_info_view(info);
                                changed = true;
                            }
                            changed |= crate::craftdlg::toggle(ui, &mut self.prefs.follow, "Follow the playhead in the arrangement");
                            ui.horizontal(|ui| {
                                ui.label("New MIDI clip length");
                                if let Some(v) = crate::craftdlg::num(ui, "New MIDI clip length", self.prefs.default_clip_bars, 0.25..=64.0, "bars") {
                                    self.prefs.default_clip_bars = v;
                                    changed = true;
                                }
                            });
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("Graphics (hardware acceleration)").strong());
                            ui.horizontal(|ui| {
                                let ways = [craft_ui::contract::Entry::new(0u8, "OpenGL"), craft_ui::contract::Entry::new(1u8, "DirectX / Vulkan / Metal")];
                                changed |= crate::craftdlg::segments(ui, "Graphics", &mut self.prefs.graphics, &ways);
                            })
                            .response
                            .on_hover_text("OpenGL draws on the graphics card and works almost everywhere. DirectX / Vulkan / Metal draws through wgpu with the system's newest graphics interface (DirectX 12 or Vulkan on Windows, Metal on a Mac, Vulkan on Linux); it can be smoother on some cards.");
                            ui.label(egui::RichText::new("Takes effect the next time AbleCraft starts. If the window stays black, start once with OpenGL again by deleting the graphics line in AbleCraft's config.toml.").small().color(DIM()));
                        }
                        1 => {
                            ui.heading("Audio");
                            ui.add_space(6.0);
                            // the output and input devices in one grid, so their choosers start at
                            // the same place (each row had its own label width - the input's
                            // padded with spaces - so they didn't line up). Each chooser keeps
                            // the width its entries need: CraftLibs' picker sizes itself by them.
                            let mut new_in: Option<Option<String>> = None;
                            egui::Grid::new("audio_devices").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                                ui.label("Output device");
                                // (the rescan button right beside the output chooser)
                                ui.horizontal(|ui| {
                                    // (craft picker: the system default, then every device found)
                                    let mut outs = vec![craft_ui::contract::Entry::new(None::<String>, "System default")];
                                    outs.extend(self.outputs.iter().map(|d| craft_ui::contract::Entry::new(Some(d.clone()), d.clone())));
                                    if crate::craftdlg::pick(ui, "Output device", &mut self.prefs.output_device, &outs) {
                                        restart = Some(self.prefs.output_device.clone());
                                    }
                                    if crate::craftdlg::button_hint(ui, "\u{21BB}", "Look for devices again") {
                                        self.outputs = crate::engine::list_outputs();
                                        self.inputs = None;
                                    }
                                });
                                ui.end_row();
                                // the sound card input audio tracks record from (Ext. In)
                                ui.label("Input device");
                                let mut ins = vec![craft_ui::contract::Entry::new(None::<String>, "System default")];
                                // (listed once, and again with the rescan button: not every frame)
                                if self.inputs.is_none() {
                                    self.inputs = Some(crate::engine::list_inputs());
                                }
                                ins.extend(self.inputs.clone().unwrap_or_default().into_iter().map(|d| craft_ui::contract::Entry::new(Some(d.clone()), d)));
                                let mut chosen = self.prefs.input_device.clone();
                                if crate::craftdlg::pick(ui, "Input device", &mut chosen, &ins) {
                                    new_in = Some(chosen);
                                }
                                ui.end_row();
                            });
                            if let Some(choice) = new_in {
                                self.prefs.input_device = choice.clone();
                                self.engine.input_choice = choice;
                                // reopened on the new device as soon as a track wants it
                                self.engine.stop_input();
                                self.input_failed = false;
                                changed = true;
                            }
                            // (from the read-only view: no lock on the engine every frame)
                            let sr = self.rv.sr;
                            egui::Grid::new("audio_info").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                                ui.label(egui::RichText::new("Playing through").color(DIM()));
                                ui.label(&self.engine.device_name);
                                ui.end_row();
                                ui.label(egui::RichText::new("Sample rate").color(DIM()));
                                ui.label(format!("{sr:.0} Hz"));
                                ui.end_row();
                                ui.label(egui::RichText::new("Output channels").color(DIM()));
                                ui.label(format!("{} ({})", self.engine.channels, if self.engine.channels >= 2 { "stereo" } else { "mono device: left and right are mixed" }));
                                ui.end_row();
                                ui.label(egui::RichText::new("Engine load").color(DIM()));
                                ui.label(format!("{:.0}%", self.rv.load));
                                ui.end_row();
                                // recorded audio is moved earlier by the measured input and
                                // output latency; this adds to it (or takes from it)
                                let lat_ms = self.rv.rec_latency as f64 * 1000.0 / sr.max(1.0) as f64;
                                ui.label(egui::RichText::new("Overall latency").color(DIM()));
                                ui.label(format!("{lat_ms:.1} ms (recordings are moved earlier by this)"));
                                ui.end_row();
                                ui.label(egui::RichText::new("Driver Error Compensation").color(DIM()));
                                let dc = ui.horizontal(|ui| crate::craftdlg::num(ui, "Driver Error Compensation", self.prefs.driver_comp_ms as f64, -100.0..=100.0, "ms"));
                                dc.response.on_hover_text("If recordings still land late (or early), set how far: positive moves them earlier");
                                if let Some(v) = dc.inner {
                                    self.prefs.driver_comp_ms = v as f32;
                                    changed = true;
                                }
                                ui.end_row();
                            });
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("Performance").strong());
                            ui.horizontal(|ui| {
                                ui.label("Processing threads");
                                let auto = crate::engine::perf::auto_threads();
                                let cores = crate::engine::perf::cores();
                                let mut choices = vec![craft_ui::contract::Entry::new(0u8, format!("Automatic ({auto})")), craft_ui::contract::Entry::new(1u8, "1 (the audio thread alone)")];
                                // (the count in use is always offered, even when saved on a computer
                                // with more cores than this one - #535)
                                let now = self.prefs.threads;
                                let counts = [2u8, 4, 6, 8, 12, 16, 24, 32, 48, 64];
                                for v in counts {
                                    if (v as usize) <= cores.max(2) || v == now {
                                        choices.push(craft_ui::contract::Entry::new(v, v.to_string()));
                                    }
                                }
                                if now > 1 && !counts.contains(&now) {
                                    choices.push(craft_ui::contract::Entry::new(now, now.to_string()));
                                }
                                perf |= crate::craftdlg::pick(ui, "Processing threads", &mut self.prefs.threads, &choices);
                            });
                            perf |= crate::craftdlg::toggle(ui, &mut self.prefs.rest_effects, "Silent effects rest (skip effects whose tail has died away)");
                            perf |= crate::craftdlg::toggle(ui, &mut self.prefs.flush_denormals, "Treat tiny numbers as zero (keeps fading tails cheap)");
                            ui.label(egui::RichText::new("Tracks are shared over the threads when no sidechain or track-to-track audio ties them together. See docs/performance.md for measured numbers.").small().color(DIM()));
                            // (applied when one of them changed, not every frame the page shows - #536)
                            if perf {
                                self.prefs.apply_performance();
                                changed = true;
                            }
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                // (Settings closed the engine alone: a take was lost, and the menu
                                // still showed it on - #1394)
                                if crate::craftdlg::button(ui, if self.audio_on { "Turn audio off" } else { "Turn audio on" }) {
                                    if self.audio_on {
                                        self.audio_off();
                                    } else {
                                        restart = Some(self.prefs.output_device.clone());
                                    }
                                }
                                if crate::craftdlg::button(ui, "Test tone (left, then right)") {
                                    self.test_tone();
                                }
                            });
                        }
                        6 => {
                            ui.heading("Link, Tempo & MIDI");
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new("MIDI inputs").strong());
                            ui.label(egui::RichText::new(crate::commands::in_text("Notes from a ticked input play the monitored or armed MIDI tracks; its knobs and pads work what MIDI Map mode (Ctrl+M) tied them to.")).small().color(crate::theme::g(160)));
                            ui.add_space(4.0);
                            let ports: Vec<String> = self.midi_in.as_ref().map(|m| m.ports.clone()).unwrap_or_default();
                            if ports.is_empty() {
                                ui.label("No MIDI input found. Connect a keyboard or controller, then click Rescan.");
                            }
                            for name in &ports {
                                ui.horizontal(|ui| {
                                    let mut on = !self.prefs.midi_off.contains(name);
                                    if crate::craftdlg::toggle(ui, &mut on, name) {
                                        if on {
                                            self.prefs.midi_off.retain(|n| n != name);
                                        } else {
                                            self.prefs.midi_off.push(name.clone());
                                        }
                                        changed = true;
                                    }
                                    // Mackie Control: a control surface (faders, knobs, buttons,
                                    // transport) instead of notes
                                    let mut surf = self.prefs.surface_in.contains(name);
                                    if crate::craftdlg::toggle_hint(ui, &mut surf, "Mackie Control", "A control surface speaking the Mackie Control protocol: its eight faders, knobs and Rec / Solo / Mute / Select buttons work eight tracks (Bank and Channel buttons move along), its master fader Main, its transport and jog wheel the play position. Its lights and motor faders follow AbleCraft through the output port of the same name.") {
                                        if surf {
                                            self.prefs.surface_in.push(name.clone());
                                        } else {
                                            self.prefs.surface_in.retain(|n| n != name);
                                        }
                                        changed = true;
                                    }
                                    // Pad Grid: an 8 x 8 grid launching the Session View's clips
                                    let mut grid = self.prefs.grid_in.contains(name);
                                    if crate::craftdlg::toggle_hint(ui, &mut grid, "Pad Grid", "A grid of 8 x 8 pads in its note / programmer layout (pad = 10 x row + column): the pads launch the Session View's clips (an empty pad stops its track), the right-hand buttons the scenes, the arrows move the grid; the pads light up by what their clips do, through the output port of the same name.") {
                                        if grid {
                                            self.prefs.grid_in.push(name.clone());
                                        } else {
                                            self.prefs.grid_in.retain(|n| n != name);
                                        }
                                        changed = true;
                                    }
                                    // Sync: follow this input's MIDI clock (tempo, start, stop)
                                    let mut sync = self.prefs.sync_in.contains(name);
                                    if crate::craftdlg::toggle_hint(ui, &mut sync, "Sync", "Follow this input's MIDI clock: its tempo, Start, Continue, Stop and song position") {
                                        if sync {
                                            self.prefs.sync_in.push(name.clone());
                                        } else {
                                            self.prefs.sync_in.retain(|n| n != name);
                                        }
                                        changed = true;
                                    }
                                });
                            }
                            ui.add_space(6.0);
                            if crate::craftdlg::button(ui, "Rescan MIDI Inputs") {
                                self.rescan_midi();
                            }
                            // MPE: each note on its own channel (2-16) with its own bend, slide
                            // and pressure - only from a controller that plays that way
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("MPE input");
                                let entries = [craft_ui::contract::Entry::new(0u8, "Auto"), craft_ui::contract::Entry::new(1u8, "On"), craft_ui::contract::Entry::new(2u8, "Off")];
                                changed |= crate::craftdlg::segments(ui, "MPE input", &mut self.prefs.mpe_input, &entries);
                            });
                            let seen = if self.mpe_ports.values().any(|m| m.announced) { " (an MPE controller has announced itself)" } else { "" };
                            ui.label(egui::RichText::new(format!("Auto: notes on channels 2-16 carry their own expression once the controller sends its MPE setup message (remembered for that port across restarts){seen}. On: always. Off: channels 2-16 are ordinary channels (their pitch bend bends the whole instrument)."))
                                .small()
                                .color(crate::theme::g(160)));
                            ui.add_space(12.0);
                            ui.label(egui::RichText::new("MIDI outputs").strong());
                            ui.label(egui::RichText::new("A MIDI track without an instrument plays an external synth when its MIDI To names the synth's port (the channel goes underneath). Sync sends MIDI clock, start and stop to that port so drum machines and sequencers follow the tempo.").small().color(crate::theme::g(160)));
                            ui.add_space(4.0);
                            if self.midi_out_ports.is_empty() {
                                ui.label("No MIDI output found.");
                            }
                            let outs = self.midi_out_ports.clone();
                            let mut clock_changed = false;
                            for name in &outs {
                                ui.horizontal(|ui| {
                                    ui.label(name);
                                    let mut sync = self.prefs.clock_out.contains(name);
                                    if crate::craftdlg::toggle(ui, &mut sync, "Sync") {
                                        if sync {
                                            self.prefs.clock_out.push(name.clone());
                                        } else {
                                            self.prefs.clock_out.retain(|n| n != name);
                                        }
                                        clock_changed = true;
                                        changed = true;
                                    }
                                });
                            }
                            // (handed to the engine when a Sync toggle changed, not every frame)
                            if clock_changed {
                                self.apply_clock_ports();
                            }
                            ui.add_space(12.0);
                            ui.label(egui::RichText::new("Network Sync").strong());
                            ui.label(egui::RichText::new("Other copies of AbleCraft on the same network (or this computer) share one tempo and keep their beats in step within a bar; a change of tempo in any of them reaches all. With Start/Stop Sync, starting or stopping in one starts or stops the others too.").small().color(crate::theme::g(160)));
                            // (said plainly: there is no pairing or password - #8)
                            ui.label(egui::RichText::new(NET_SYNC_OPEN).small().color(crate::theme::g(160)));
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                changed |= crate::craftdlg::toggle(ui, &mut self.prefs.net_sync, "Network Sync");
                                changed |= ui.add_enabled(self.prefs.net_sync, egui::Checkbox::new(&mut self.prefs.net_start_stop, "Start/Stop Sync")).changed();
                            });
                            if let Some(ns) = self.netsync.as_ref() {
                                let st = ns.state();
                                let txt = match (&st.error, st.peers) {
                                    (Some(e), _) => format!("Not connected: {e}"),
                                    (None, 0) => "Connected to 0 other copies".to_string(),
                                    (None, 1) => "Connected to 1 other copy".to_string(),
                                    (None, n) => format!("Connected to {n} other copies"),
                                };
                                ui.label(egui::RichText::new(txt).color(DIM()));
                            }
                        }
                        2 => {
                            ui.heading("File & Folder");
                            ui.add_space(6.0);
                            changed |= crate::craftdlg::toggle(ui, &mut self.prefs.autosave, "Autosave unsaved changes");
                            ui.horizontal(|ui| {
                                ui.label("Every");
                                // (greyed while Autosave is off)
                                let on = self.prefs.autosave;
                                if let Some(v) = ui.add_enabled_ui(on, |ui| crate::craftdlg::num(ui, "Autosave every", self.prefs.autosave_secs as f64, 10.0..=1800.0, "s")).inner {
                                    self.prefs.autosave_secs = v.round() as u32;
                                    changed = true;
                                }
                            });
                            let place = match &self.recovery {
                                Some(store) => format!("Autosaves go to {}", store.dir().display()),
                                None => "No folder for autosaves could be opened: nothing is autosaved.".into(),
                            };
                            ui.label(egui::RichText::new(place).color(DIM()).size(10.5));
                            changed |= crate::craftdlg::toggle(ui, &mut self.prefs.ask_save_on_close, "Ask to save changes before closing, opening or starting a new set");
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Sample folder");
                                let d = self.sample_dir.as_ref().map(|d| d.display().to_string()).unwrap_or_else(|| "none".into());
                                ui.label(egui::RichText::new(d).color(DIM()));
                                if crate::craftdlg::button(ui, "Change...") {
                                    self.ask_file_any_set(craft_dialogs::FileDialog::folder(), |app, _, d| {
                                        app.prefs.sample_dir = Some(d.to_string_lossy().into());
                                        app.set_sample_dir(d);
                                        app.prefs.save();
                                    });
                                }
                            });
                            // where AbleCraft keeps its things: each can be moved, or put back
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new("Locations").strong());
                            let mut moved = false;
                            // (a Change... click asks for the folder; the answer moves that place)
                            let mut pick_location: Option<usize> = None;
                            egui::Grid::new("locations").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
                                for k in 0..3usize {
                                    let (label, now) = match k {
                                        0 => ("Core Library", crate::library::library_dir()),
                                        1 => ("User Library", crate::library::user_library_dir()),
                                        _ => ("Autosaves", crate::prefs::autosave_dir()),
                                    };
                                    ui.label(label);
                                    ui.label(egui::RichText::new(now.display().to_string()).color(DIM()).size(10.5));
                                    ui.horizontal(|ui| {
                                        let slot = match k {
                                            0 => &mut self.prefs.core_library_dir,
                                            1 => &mut self.prefs.user_library_dir,
                                            _ => &mut self.prefs.autosave_dir,
                                        };
                                        if crate::craftdlg::button(ui, "Change...") {
                                            pick_location = Some(k);
                                        }
                                        if ui.add_enabled(slot.is_some(), egui::Button::new("Default")).on_hover_text("Back to AbleCraft's own folder").clicked() {
                                            *slot = None;
                                            moved = true;
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                            if moved {
                                crate::prefs::set_locations(&self.prefs);
                                crate::library::ensure_user_library();
                                changed = true;
                            }
                            if let Some(k) = pick_location {
                                self.ask_file_any_set(craft_dialogs::FileDialog::folder(), move |app, _, d| {
                                    let chosen = Some(d.to_string_lossy().into());
                                    match k {
                                        0 => app.prefs.core_library_dir = chosen,
                                        1 => app.prefs.user_library_dir = chosen,
                                        _ => app.prefs.autosave_dir = chosen,
                                    }
                                    crate::prefs::set_locations(&app.prefs);
                                    crate::library::ensure_user_library();
                                    app.prefs.save();
                                });
                            }
                            // (the folder picked is opened at the next start: this run's copies stay together in
                            // the one it began with - #1639)
                            // (or the chosen one couldn't be opened as it started: nothing new about it - #1852)
                            let chosen = crate::prefs::autosave_dir();
                            if let Some(store) = self.recovery.as_ref().filter(|s| s.dir() != chosen) {
                                let why = if self.autosaves_lost.as_ref() == Some(&chosen) { "The Autosaves folder couldn't be opened when AbleCraft started. Until it is started with that folder there again," } else { "The new Autosaves folder is used from the next start of AbleCraft; until then" };
                                ui.label(egui::RichText::new(format!("{why} autosaves go to {}.", store.dir().display())).color(crate::missing::missing_ink(ui.visuals().panel_fill)).size(10.5));
                            }
                            ui.label(egui::RichText::new("A new Core Library folder gets AbleCraft's sounds made in it the next time AbleCraft starts; the files already in the old one stay there.").color(DIM()).size(10.5));
                            // Undo
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.label("Undo steps kept");
                                let ul = ui.horizontal(|ui| crate::craftdlg::num(ui, "Undo steps kept", self.prefs.undo_limit as f64, 10.0..=2000.0, ""));
                                ul.response.on_hover_text("How many changes Undo can go back (more keeps more memory)");
                                if let Some(v) = ul.inner {
                                    self.prefs.undo_limit = v.round() as u32;
                                    changed = true;
                                }
                            });
                            // the browser's Places: folders of samples, kits and presets
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new("Folders in the browser (Places)").strong());
                            ui.label(egui::RichText::new("Samples, kits (also .adg / .adv rack presets) and presets in these folders show in the browser.").color(DIM()).size(10.5));
                            let mut gone: Option<usize> = None;
                            for (k, f) in self.prefs.places.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(f);
                                    if crate::craftdlg::button(ui, "Remove") {
                                        gone = Some(k);
                                    }
                                });
                            }
                            if let Some(k) = gone {
                                let f = self.prefs.places[k].clone();
                                self.remove_place(&f);
                                changed = true;
                            }
                            if crate::craftdlg::button(ui, "Add Folder...") {
                                self.ask_file_any_set(craft_dialogs::FileDialog::folder(), |app, _, d| {
                                    let s = d.to_string_lossy().to_string();
                                    if !app.prefs.places.contains(&s) {
                                        app.prefs.places.push(s);
                                        app.prefs.save();
                                    }
                                });
                            }
                        }
                        4 => {
                            ui.heading("Theme & Colors");
                            ui.add_space(2.0);
                            ui.label(egui::RichText::new("AbleCraft's own colours, or a theme shared with the other Craft apps. A click switches at once.").color(DIM()));
                            ui.add_space(6.0);
                            let mut pick = None;
                            // like AudioCraft's theme picker: a preview card per theme, the dark ones
                            // in one group and the light ones in another
                            egui::ScrollArea::vertical().max_height(330.0).auto_shrink([false, false]).show(ui, |ui| {
                                for (title, dark) in [("Dark themes", true), ("Light themes", false)] {
                                    ui.label(egui::RichText::new(title).color(DIM()).size(11.0));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                                        for i in (0..crate::theme::count()).filter(|&i| crate::theme::dark_at(i) == dark) {
                                            if crate::theme::card(ui, i, crate::theme::current() == i).clicked() {
                                                pick = Some(i);
                                            }
                                        }
                                    });
                                    ui.add_space(6.0);
                                }
                            });
                            if let Some(i) = pick {
                                self.set_theme(ctx, i);
                            }
                            ui.add_space(6.0);
                            egui::Grid::new("theme_trims").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                                // craft sliders; Reset puts each back to its default
                                ui.label("Brightness");
                                let now_b = (self.prefs.brightness * 100.0) as f64;
                                let mut b = None;
                                ui.horizontal(|ui| {
                                    b = crate::craftdlg::slider(ui, "brightness", "Brightness", now_b, -100.0..=100.0, "%");
                                    if now_b.abs() > 0.5 && crate::craftdlg::button(ui, "Reset") {
                                        b = Some(0.0);
                                    }
                                });
                                ui.end_row();
                                ui.label("Color Saturation");
                                let now_s = (self.prefs.saturation * 100.0) as f64;
                                let mut s = None;
                                ui.horizontal(|ui| {
                                    s = crate::craftdlg::slider(ui, "saturation", "Color Saturation", now_s, 0.0..=150.0, "%");
                                    if (now_s - 100.0).abs() > 0.5 && crate::craftdlg::button(ui, "Reset") {
                                        s = Some(100.0);
                                    }
                                });
                                ui.end_row();
                                if b.is_some() || s.is_some() {
                                    if let Some(b) = b {
                                        self.prefs.brightness = b as f32 / 100.0;
                                    }
                                    if let Some(s) = s {
                                        self.prefs.saturation = s as f32 / 100.0;
                                    }
                                    crate::theme::set_adjust(self.prefs.brightness, self.prefs.saturation);
                                    crate::theme::apply(ctx);
                                    changed = true;
                                }
                            });
                        }
                        5 => {
                            ui.heading("Plug-Ins");
                            ui.add_space(6.0);
                            let n = crate::plugins::list().len();
                            ui.label(if crate::plugins::hosting_disabled() {
                                "Plug-in hosting is switched off (ABLECRAFT_NO_PLUGIN_SCAN).".to_string()
                            } else if crate::plugins::first_scan_running() {
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                                "Looking for CLAP and VST3 plug-ins in the system's plug-in folders...".to_string()
                            } else {
                                format!("{n} CLAP and VST3 plug-ins found in the system's plug-in folders.")
                            });
                            ui.add_space(6.0);
                            // which folders are scanned: the standard ones and the person's own
                            let mut refold = false;
                            refold |= crate::craftdlg::toggle(ui, &mut self.prefs.plugin_std_dirs, "Scan the system's standard CLAP / VST3 folders");
                            ui.label(egui::RichText::new("Your own plug-in folders").strong());
                            let mut gone: Option<usize> = None;
                            for (k, f) in self.prefs.plugin_dirs.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(f);
                                    if crate::craftdlg::button(ui, "Remove") {
                                        gone = Some(k);
                                    }
                                });
                            }
                            if let Some(k) = gone {
                                self.prefs.plugin_dirs.remove(k);
                                refold = true;
                            }
                            if crate::craftdlg::button(ui, "Add Folder...") {
                                // (a new folder is scanned once it is chosen, as Rescan does)
                                self.ask_file_any_set(craft_dialogs::FileDialog::folder(), |app, _, d| {
                                    let s = d.to_string_lossy().to_string();
                                    if !app.prefs.plugin_dirs.contains(&s) {
                                        app.prefs.plugin_dirs.push(s);
                                        app.prefs.save();
                                        crate::plugins::set_folders(app.prefs.plugin_std_dirs, &app.prefs.plugin_dirs);
                                        // (on a thread of its own: it loads every plug-in - #737)
                                        app.notify(if crate::plugins::rescan_in_background() { "Rescanning plug-ins..." } else { "A plug-in scan is already running" });
                                    }
                                });
                            }
                            if refold {
                                crate::plugins::set_folders(self.prefs.plugin_std_dirs, &self.prefs.plugin_dirs);
                                changed = true;
                            }
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Rescan Plug-Ins");
                                if crate::craftdlg::button(ui, "Rescan") || refold {
                                    crate::plugins::set_folders(self.prefs.plugin_std_dirs, &self.prefs.plugin_dirs);
                                    // (on a thread of its own: it loads every plug-in, a hanging one too - #737)
                                    self.notify(if crate::plugins::rescan_in_background() { "Rescanning plug-ins..." } else { "A plug-in scan is already running" });
                                }
                            });
                        }
                        _ => {
                            ui.heading("Record, Warp & Launch");
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Count-in");
                                let counts = [(0u32, "None"), (1, "1 Bar"), (2, "2 Bars"), (4, "4 Bars")].map(|(n, l)| craft_ui::contract::Entry::new(n, l));
                                changed |= crate::craftdlg::segments(ui, "Count-in", &mut self.prefs.count_in_bars, &counts);
                            });
                            ui.horizontal(|ui| {
                                ui.label("Record quantization");
                                // (a value saved that the list doesn't offer, such as 1/32 from the Edit menu, stays shown)
                                let mut quants: Vec<craft_ui::contract::Entry<f64>> = [(0.0, "None"), (0.25, "1/16"), (0.5, "1/8"), (1.0, "1/4")].into_iter().map(|(n, l)| craft_ui::contract::Entry::new(n, l)).collect();
                                if ![0.0, 0.25, 0.5, 1.0].iter().any(|q: &f64| (q - self.prefs.record_quant).abs() < 1e-9) {
                                    quants.push(craft_ui::contract::Entry::new(self.prefs.record_quant, format!("1/{:.0}", 4.0 / self.prefs.record_quant.max(1e-9))));
                                }
                                changed |= crate::craftdlg::segments(ui, "Record quantization", &mut self.prefs.record_quant, &quants);
                            });
                            ui.label(egui::RichText::new("Pulls notes you record onto the beat grid you choose.").color(DIM()).size(10.5));
                            ui.horizontal(|ui| {
                                ui.label("Metronome volume");
                                let now = (self.prefs.click_vol * 100.0) as f64;
                                // (the same range as the metronome's own popup)
                                let mut v = crate::craftdlg::slider(ui, "click_vol", "Metronome volume", now, 0.0..=200.0, "%");
                                if (now - 100.0).abs() > 0.5 && crate::craftdlg::button(ui, "Reset") {
                                    v = Some(100.0);
                                }
                                if let Some(v) = v {
                                    self.prefs.click_vol = v as f32 / 100.0;
                                    changed = true;
                                }
                            });
                            changed |= crate::craftdlg::toggle(ui, &mut self.keys_on, "Computer MIDI keyboard");
                            ui.horizontal(|ui| {
                                // (the octave as the C it starts on: C-2 to C8)
                                ui.label("Keyboard octave  C");
                                if let Some(v) = crate::craftdlg::num(ui, "Keyboard octave", self.octave as f64, -2.0..=8.0, "") {
                                    self.octave = v.round() as i32;
                                    changed = true;
                                }
                                ui.label("Velocity");
                                if let Some(v) = crate::craftdlg::num(ui, "Velocity", self.velocity as f64, 1.0..=127.0, "") {
                                    self.velocity = v.round() as u8;
                                    changed = true;
                                }
                            });
                            ui.add_space(8.0);
                            ui.separator();
                            ui.label("Control key assignments (letters are shortcuts when the computer keyboard is off)");
                            let keys = ["Space", "F5", "F6", "F7", "F8", "F9", "F10", "O", "B", "A"];
                            for (label, value) in [
                                ("Play / Stop", &mut self.prefs.key_play),
                                ("Record", &mut self.prefs.key_record),
                                ("Metronome", &mut self.prefs.key_metronome),
                                ("Draw Mode", &mut self.prefs.key_draw),
                            ] {
                                ui.horizontal(|ui| {
                                    ui.label(label);
                                    // (a key saved that the list no longer offers stays shown)
                                    let mut entries: Vec<craft_ui::contract::Entry<String>> = keys.iter().map(|k| craft_ui::contract::Entry::new(k.to_string(), *k)).collect();
                                    if !keys.contains(&value.as_str()) {
                                        entries.insert(0, craft_ui::contract::Entry::new(value.clone(), value.clone()));
                                    }
                                    changed |= crate::craftdlg::pick(ui, label, value, &entries);
                                });
                            }
                        }
                    }
                    });
                });
            });
            });
        });
        if settings_closed || crate::craftui::escape_pressed(ctx) {
            open = false;
        }
        if let Some(c) = restart {
            self.audio_on = true;
            self.engine.restart(c);
            if let Some(e) = self.engine.error.take() {
                self.notify(&e);
            } else {
                let n = self.engine.device_name.clone();
                self.notify(&format!("Audio output: {n}"));
            }
            let song = self.song.clone();
            self.engine.sync_song(&song);
            changed = true;
        }
        if changed {
            self.prefs.computer_keyboard = self.keys_on;
            self.prefs.keyboard_octave = self.octave;
            self.prefs.keyboard_velocity = self.velocity;
            self.prefs.save();
        }
        if !open {
            self.show_prefs = false;
            // (the inputs listed again when Settings opens next: one plugged in meanwhile showed
            // only after Rescan - #698)
            self.inputs = None;
            self.prefs.save();
        }
    }

    /// A short beep on the left, then on the right, through the browser preview.
    pub fn test_tone(&mut self) {
        let sr = 48_000.0f32;
        let n = (sr * 0.35) as usize;
        let mut l = vec![0.0f32; n * 2];
        let mut r = vec![0.0f32; n * 2];
        for i in 0..n {
            let env = (1.0 - i as f32 / n as f32).min(i as f32 / 200.0).min(1.0) * 0.4;
            let v = (i as f32 / sr * 660.0 * std::f32::consts::TAU).sin() * env;
            l[i] = v;
            r[n + i] = v;
        }
        let data = std::sync::Arc::new(crate::model::AudioData::new(sr, vec![l, r]));
        // (a copy of the handle kept here: when the engine drops its own, the audio isn't freed
        // in the callback - #294; the last one is let go when another tone replaces it)
        self.test_tone_keep = Some(data.clone());
        self.engine.lock().preview = Some((data, 0.0));
    }

    fn export_window(&mut self, ctx: &egui::Context) {
        if !self.show_export {
            return;
        }
        let mut go = false;
        let mut close = false;
        // (each range's bars and seconds, by the signature changes and the tempo lane: by the first
        // bar and the Set's own tempo, a slower part was promised too short - #1414)
        // (a part of a bar as one: a loop of a beat was "0 bars" - #1855)
        let length = |s: f64, e: f64| (((self.song.bar_of(e) - self.song.bar_of(s)) * 100.0).round().max(1.0) / 100.0, crate::model::secs_between(&self.song, s, e));
        let whole = length(0.0, self.song.arrangement_end().max(self.song.bar_info(0.0).2));
        let looped = length(self.song.loop_start, self.song.loop_start + self.song.loop_len);
        // a craft form (src/craftdlg.rs) in AbleCraft's colours; Escape cancels
        use crate::engine::ExportFormat;
        use craft_ui::contract::Entry;
        let o = &mut self.export_opts;
        crate::craftdlg::carrier("export").show(ctx, |ui| {
            crate::craftdlg::form(ui, "Export Audio", "Export...", &mut go, &mut close, |ui| {
                crate::craftdlg::choice(ui, "Render", &mut o.range, &[Entry::new(ExportRange::Whole, "Whole song"), Entry::new(ExportRange::Loop, "Loop region")]);
                let (bars, secs) = match o.range {
                    ExportRange::Whole => whole,
                    ExportRange::Loop => looped,
                };
                let secs = secs + o.tail_secs as f64;
                crate::craftdlg::note_row(ui, "Length", &format!("{bars} {}, {secs:.1} s with the tail", if bars == 1.0 { "bar" } else { "bars" }));
                let rates: Vec<Entry<u32>> = [44_100u32, 48_000, 88_200, 96_000].iter().map(|r| Entry::new(*r, format!("{r} Hz"))).collect();
                crate::craftdlg::select(ui, "Sample rate", &mut o.sr, &rates);
                let formats: Vec<Entry<ExportFormat>> = ExportFormat::ALL.iter().map(|f| Entry::new(*f, f.label())).collect();
                crate::craftdlg::select(ui, "Format", &mut o.format, &formats);
                if o.format.lossy() {
                    // AAC, Ogg Vorbis and MP3 have a bit rate instead of a bit depth
                    let rates = o.format.bit_rates();
                    if !rates.contains(&o.kbps) {
                        o.kbps = 320.min(*rates.last().unwrap_or(&320));
                    }
                    let kbps: Vec<Entry<u32>> = rates.iter().map(|k| Entry::new(*k, format!("{k} kbps"))).collect();
                    crate::craftdlg::choice(ui, "Bit rate", &mut o.kbps, &kbps);
                    let made = o.format.rate_for(o.sr);
                    if made != o.sr {
                        crate::craftdlg::note_row(ui, "", &format!("{} is made at {made} Hz", o.format.label()));
                    }
                } else {
                    let mut depths = vec![Entry::new(16u16, "16"), Entry::new(24, "24")];
                    if o.format.float_ok() {
                        depths.push(Entry::new(32, "32 float"));
                    } else if o.bits > 24 {
                        o.bits = 24;
                    }
                    crate::craftdlg::choice(ui, "Bit depth", &mut o.bits, &depths);
                }
                crate::craftdlg::number(ui, "Tail", &mut o.tail_secs, 0.0..=10.0, "s");
                crate::craftdlg::check(ui, "Normalize", "Raise the loudest peak to just under 0 dB", &mut o.normalize);
                crate::craftdlg::choice(ui, "Tracks", &mut o.stems, &[Entry::new(false, "Main mix"), Entry::new(true, "Main mix and each track")]);
            });
        });
        if go {
            self.show_export = false;
            self.export_now();
        }
        if close || crate::craftui::escape_pressed(ctx) {
            self.show_export = false;
        }
    }

    /// The Groove Pool: the Set's grooves with the original's per-groove settings (Base,
    /// Quantize, Timing, Random, Velocity), how many clips use each, and the Global Amount.
    fn groove_pool_window(&mut self, ctx: &egui::Context) {
        if !self.show_groove_pool {
            return;
        }
        let mut open = true;
        let mut changed = false;
        let mut remove: Option<usize> = None;
        let uses: Vec<usize> = (0..self.song.groove_pool.len())
            .map(|i| {
                self.song.tracks.iter().map(|t| t.slots.iter().flatten().filter(|c| c.groove == Some(i)).count() + t.arrangement.iter().filter(|a| a.clip.groove == Some(i)).count()).sum()
            })
            .collect();
        crate::craftdlg::tool_window(ctx, "groove_pool", "Groove Pool", &mut open, [620.0, 260.0], crate::craftdlg::Place::Middle, |ui| {
            if self.song.groove_pool.is_empty() {
                ui.label("No grooves yet. Double-click a groove in the browser's Grooves section (or pick one in a MIDI clip's Groove chooser) to bring it in; Extract Groove(s) on a clip adds its feel here too.");
            }
            let bases = GROOVE_BASES;
            egui::Grid::new("groove_pool").striped(true).num_columns(8).spacing([12.0, 6.0]).show(ui, |ui| {
                for h in ["Groove", "Base", "Quantize", "Timing", "Random", "Velocity", "Clips", ""] {
                    ui.label(egui::RichText::new(h).color(crate::theme::g(150)).small());
                }
                ui.end_row();
                for (i, pg) in self.song.groove_pool.iter_mut().enumerate() {
                    ui.label(&pg.groove.name);
                    let cur = bases.iter().find(|b| (b.0 - pg.base).abs() < 1e-6).map(|b| b.1).unwrap_or("1/16");
                    egui::ComboBox::from_id_salt(("gp_base", i)).selected_text(cur).width(56.0).show_ui(ui, |ui| {
                        for (v, n) in bases {
                            if ui.selectable_label((v - pg.base).abs() < 1e-6, n).clicked() {
                                pg.base = v;
                                changed = true;
                            }
                        }
                    });
                    for v in [&mut pg.quantize, &mut pg.timing, &mut pg.random, &mut pg.velocity] {
                        let mut pct = *v * 100.0;
                        if ui.add(egui::DragValue::new(&mut pct).range(0.0..=100.0).speed(0.5).suffix(" %")).changed() {
                            *v = pct / 100.0;
                            changed = true;
                        }
                    }
                    ui.label(uses.get(i).copied().unwrap_or(0).to_string());
                    if ui.small_button("Remove").on_hover_text("Takes the groove out of the pool; clips using it play straight again").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Global Amount");
                let mut pct = self.song.groove_amount * 100.0;
                if ui.add(egui::DragValue::new(&mut pct).range(0.0..=130.0).speed(0.5).suffix(" %")).on_hover_text("Scales every groove's Timing, Random and Velocity at once").changed() {
                    self.song.groove_amount = pct / 100.0;
                    changed = true;
                }
            });
        });
        if let Some(i) = remove {
            self.remove_pool_groove(i);
        }
        if changed {
            self.changed();
        }
        if !open {
            self.show_groove_pool = false;
        }
    }

    /// Help View: every menu command's shortcut, by menu, from the command catalog
    /// (src/commands.rs, craft-keymap), then the keys that are not menu commands.
    fn shortcuts_window(&mut self, ctx: &egui::Context) {
        if !self.show_shortcuts {
            return;
        }
        let other: &[(&str, &str)] = &[
            ("+ / -  (Shift: time)", "Zoom the open editor"),
            ("Alt+Up / Down", "Note editor: velocity up / down"),
            ("Ctrl+arrows", "Note editor: pick the next note (in time / of the same pitch)"),
            ("Ctrl+Wheel or Alt+Wheel", "Note editor: make the rows higher or lower"),
            ("Shift + zoom scroll", "Note editor: make the rows longer or shorter"),
            ("A W S E D F T G Y H U J K", "Play notes (Computer MIDI Keyboard on)"),
            ("Z / X", "Octave down / up"),
            ("C / V", "Velocity down / up"),
            ("Q", "Hot-swap the selected device"),
        ];
        crate::craftdlg::tool_window(ctx, "shortcuts", "Keyboard Shortcuts", &mut self.show_shortcuts, [460.0, 560.0], crate::craftdlg::Place::Middle, |ui| {
            egui::ScrollArea::vertical().id_salt("shortcuts_list").show(ui, |ui| {
                egui::Grid::new("keys").striped(true).num_columns(2).spacing([20.0, 4.0]).show(ui, |ui| {
                    let mut menu = "";
                    for c in crate::commands::COMMANDS {
                        if c.menu != menu {
                            menu = c.menu;
                            ui.label(egui::RichText::new(menu).strong());
                            ui.end_row();
                        }
                        ui.label(egui::RichText::new(crate::commands::keys(c.id)).color(ACCENT()).monospace());
                        ui.label(c.label);
                        ui.end_row();
                    }
                    ui.label(egui::RichText::new("Other keys").strong());
                    ui.end_row();
                    for (k, d) in other {
                        ui.label(egui::RichText::new(crate::commands::in_text(k)).color(ACCENT()).monospace());
                        ui.label(*d);
                        ui.end_row();
                    }
                });
            });
        });
    }

    pub(crate) fn rename_window(&mut self, ctx: &egui::Context) {
        let Some((what, mut text)) = self.renaming.clone() else {
            self.renaming_gen = None;
            return;
        };
        // (its target is held by its place: an assistant's edit or an undo meanwhile could put
        // something else there, so the dialog closes, saying so; the count is taken once the
        // edit that opened it, if any, has gone through)
        match self.renaming_gen {
            None if !self.dirty => self.renaming_gen = Some(self.own_edits()),
            Some(g) if g != self.own_edits() => {
                self.renaming = None;
                self.renaming_gen = None;
                self.notify("The Set changed while the Rename dialog was open: nothing was renamed.");
                return;
            }
            _ => {}
        }
        let mut done = false;
        let mut cancel = false;
        let title = if matches!(what, Rename::TrackInfo(_) | Rename::ClipInfo(_) | Rename::DeviceInfo(..)) { "Edit Info Text" } else { "Rename" };
        // a craft dialog (src/craftdlg.rs) in AbleCraft's colours: Enter in the field accepts,
        // Escape (in the field, or anywhere once it lost the focus) cancels
        let sink = egui::Id::new("focus_sink");
        crate::craftdlg::carrier("rename").show(ctx, |ui| {
            let mut keys = (false, false);
            crate::craftdlg::form(ui, title, "OK", &mut done, &mut cancel, |ui| {
                keys = crate::craftdlg::name_field(ui, if title == "Rename" { "Name" } else { "Info text" }, &mut text, sink);
            });
            done |= keys.0;
            cancel |= keys.1;
        });
        cancel |= crate::craftui::escape_pressed(ctx);
        if done {
            match what {
                Rename::Track(r) => {
                    if let Some(t) = self.song.track_mut(r) {
                        t.name = text;
                    }
                }
                Rename::Scene(s) => {
                    if let Some(sc) = self.song.scenes.get_mut(s) {
                        sc.name = text;
                    }
                }
                Rename::Locator(i) => {
                    if let Some(l) = self.song.locators.get_mut(i) {
                        l.name = text;
                    }
                }
                Rename::Clip(sel) => {
                    if let Some(c) = self.clip_mut(sel) {
                        c.name = text;
                    }
                }
                Rename::Device(tr, uid) => {
                    if let Some(d) = self.song.track_mut(tr).and_then(|t| t.devices.iter_mut().find(|d| d.uid == uid)) {
                        // a device's name is its preset name; clearing it shows the device's own name
                        d.preset = text.trim().to_string();
                    }
                }
                Rename::TrackInfo(tr) => {
                    if let Some(t) = self.song.track_mut(tr) {
                        t.info = text.trim().to_string();
                    }
                }
                Rename::ClipInfo(sel) => {
                    if let Some(c) = self.clip_mut(sel) {
                        c.info = text.trim().to_string();
                    }
                }
                Rename::DeviceInfo(tr, uid) => {
                    if let Some(d) = self.song.track_mut(tr).and_then(|t| t.devices.iter_mut().find(|d| d.uid == uid)) {
                        d.info = text.trim().to_string();
                    }
                }
            }
            self.changed();
            self.renaming = None;
            self.renaming_gen = None;
        } else if cancel {
            self.renaming = None;
            self.renaming_gen = None;
        } else {
            self.renaming = Some((what, text));
        }
    }

    /// A short notice in the corner that fades away.
    pub fn draw_toast(&mut self, ctx: &egui::Context, now: f64) {
        let Some((msg, t0)) = self.toast.clone() else { return };
        let t0 = if t0 < 0.0 {
            self.toast = Some((msg.clone(), now));
            now
        } else {
            t0
        };
        let age = now - t0;
        // (a long message stays longer: a second more for every 20 letters past 60)
        let stay = 2.0 + (msg.chars().count().saturating_sub(60) as f64 / 20.0).min(10.0);
        if age > stay + 0.6 {
            self.toast = None;
            return;
        }
        let alpha = if age > stay { (1.0 - (age - stay) / 0.6) as f32 } else { 1.0 };
        let screen = ctx.content_rect();
        let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("toast")));
        // (its text in lines, and the box as big as they are: on one line, all past the window's
        // edge couldn't be read - #1478)
        let col = Color32::from_rgba_unmultiplied(235, 235, 235, (255.0 * alpha) as u8);
        let text = lp.layout(msg, small(), col, (screen.width() - 56.0).clamp(60.0, 496.0));
        let size = text.size() + vec2(24.0, 12.0);
        let r = Rect::from_min_size(pos2(screen.right() - size.x - 16.0, screen.bottom() - 32.0 - size.y), size);
        lp.rect_filled(r, crate::theme::rr(4.0), Color32::from_rgba_unmultiplied(60, 60, 60, (235.0 * alpha) as u8));
        lp.rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), crate::theme::rr(1.0), Color32::from_rgba_unmultiplied(255, 168, 38, (255.0 * alpha) as u8));
        lp.galley(r.min + vec2(10.0, 6.0), text, col);
    }
}

/// A Settings check box is named by its text for screen readers, and a click on the text ticks
/// it: the box was drawn without a name, its text beside it on its own (#927).
#[cfg(test)]
mod settings_check_tests {
    use crate::app::App;

    #[test]
    fn a_click_on_a_settings_check_boxs_text_ticks_it() {
        let mut app = App::for_tests();
        app.show_prefs = true;
        let before = app.prefs.follow;
        let mut h = crate::testui::Harness::new(1200.0, 900.0);
        let mut view = |ui: &mut egui::Ui| app.prefs_window(&ui.ctx().clone());
        let text = "Follow the playhead in the arrangement";
        // (the page settles first: what shows above the row can still change for a few frames)
        let mut r = None;
        for _ in 0..20 {
            h.frame(vec![], &mut view);
            // (the box and its label are both named by the text: the label is the wide one)
            let now = h.find_all(text).into_iter().max_by(|a, b| a.width().total_cmp(&b.width()));
            if now.is_some() && now == r {
                break;
            }
            r = now;
        }
        let r = r.unwrap_or_else(|| panic!("named in the tree: {:?}", h.labels()));
        // on the text itself, well right of the box
        h.click(egui::pos2(r.right() - 20.0, r.center().y), false, &mut view);
        drop(view);
        assert_ne!(app.prefs.follow, before, "the click on its text ticked it");
    }
}

/// Settings (its Audio and Link, Tempo & MIDI pages) and the control bar read the sample rate,
/// the recording latency and the clock ports, and the browser the preview's place, without the
/// engine's lock: drawn while another
/// thread holds the lock, a frame doesn't wait for it (#82, #290).
#[cfg(test)]
mod lock_free_tests {
    use crate::app::App;

    /// How long `f` takes while another thread holds the engine's lock (a long block, a sync).
    fn while_locked(rt: std::sync::Arc<std::sync::Mutex<crate::engine::Rt>>, f: impl FnOnce()) -> std::time::Duration {
        let (held, release) = (std::sync::mpsc::channel(), std::sync::mpsc::channel::<()>());
        let holder = std::thread::spawn(move || {
            let _g = rt.lock();
            let _ = held.0.send(());
            let _ = release.1.recv_timeout(std::time::Duration::from_millis(1500));
        });
        let _ = held.1.recv();
        let t0 = std::time::Instant::now();
        f();
        let took = t0.elapsed();
        let _ = release.0.send(());
        let _ = holder.join();
        took
    }

    /// How long one frame of `draw` takes while another thread holds the engine's lock.
    fn frame_while_locked(app: &mut App, draw: &mut dyn FnMut(&mut App, &mut egui::Ui)) -> std::time::Duration {
        let ctx = egui::Context::default();
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 1000.0));
        // (one frame first, unlocked: what is made once is made then)
        ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| draw(app, ui)).textures_delta.clear();
        while_locked(app.engine.rt.clone(), || ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| draw(app, ui)).textures_delta.clear())
    }

    #[test]
    fn settings_and_the_control_bar_wait_for_no_lock() {
        let mut app = App::for_tests();
        app.show_prefs = true;
        for tab in [1u8, 6] {
            app.prefs_tab = tab as _;
            let took = frame_while_locked(&mut app, &mut |a, ui| a.prefs_window(ui.ctx()));
            assert!(took < std::time::Duration::from_millis(700), "Settings page {tab} waited for the engine: {took:?}");
        }
        let took = frame_while_locked(&mut app, &mut |a, ui| {
            let ctx = ui.ctx().clone();
            a.control_bar(ui, &ctx)
        });
        assert!(took < std::time::Duration::from_millis(700), "the control bar waited for the engine: {took:?}");
        // the browser's preview waveform, with its playhead, while the preview plays
        let data = std::sync::Arc::new(crate::model::AudioData::new(48_000.0, vec![vec![0.25f32; 48_000]]));
        app.browser_wave = Some(("kick.wav".into(), data.clone()));
        app.browser_sel = Some("kick.wav".into());
        app.rv.preview = (std::sync::Arc::as_ptr(&data) as usize, 12_000.0);
        let took = frame_while_locked(&mut app, &mut |a, ui| a.browser(ui));
        assert!(took < std::time::Duration::from_millis(700), "the browser's preview waited for the engine: {took:?}");
    }

    /// Holding Nudge Up while the engine holds its lock: the control bar's frame doesn't wait
    /// for it, and the nudge reaches the engine - it took the lock every frame the button was
    /// held, against the control bar's no-wait rule (#758; #82, #290).
    #[test]
    fn a_held_nudge_waits_for_no_lock() {
        let mut app = App::for_tests();
        let mut h = crate::testui::Harness::new(1600.0, 200.0);
        let mut view = |ui: &mut egui::Ui| {
            let ctx = ui.ctx().clone();
            app.control_bar(ui, &ctx)
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let at = h.rect_of(egui::Id::new(("cb_nudge", 1i32))).expect("Nudge Up").center();
        let press = crate::testui::button(at, true);
        h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
        h.frame(vec![press], &mut view);
        drop(view);
        let rt = app.engine.rt.clone();
        let mut view = |ui: &mut egui::Ui| {
            let ctx = ui.ctx().clone();
            app.control_bar(ui, &ctx)
        };
        let took = while_locked(rt, || {
            h.frame(vec![], &mut view);
        });
        assert!(took < std::time::Duration::from_millis(700), "the held Nudge waited for the engine: {took:?}");
        let nudge = app.engine.readout().nudge();
        assert!((nudge - 1.04).abs() < 1e-9, "the nudge reached the engine: {nudge}");
    }

    /// The Audio page applies the performance settings only when one of them changes, not on
    /// every frame it shows (#536).
    #[test]
    fn the_audio_page_applies_performance_only_on_a_change() {
        let mut app = App::for_tests();
        app.show_prefs = true;
        app.prefs_tab = 1;
        let ctx = egui::Context::default();
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
        let before = crate::prefs::PERF_APPLIED.with(|n| n.get());
        for _ in 0..10 {
            ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| app.prefs_window(ui.ctx())).textures_delta.clear();
        }
        assert!(app.show_prefs && app.prefs_tab == 1, "the Audio page stayed open");
        assert_eq!(crate::prefs::PERF_APPLIED.with(|n| n.get()) - before, 0, "applied while nothing changed");
    }

    /// The Audio page asks the system for its audio inputs once while it shows, not every frame
    /// (#167): the list is kept until the rescan button.
    #[test]
    fn the_audio_page_lists_the_inputs_once() {
        let mut app = App::for_tests();
        app.show_prefs = true;
        app.prefs_tab = 1;
        app.inputs = None;
        let ctx = egui::Context::default();
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
        let before = crate::engine::INPUTS_LISTED.with(|n| n.get());
        for _ in 0..10 {
            ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| app.prefs_window(ui.ctx())).textures_delta.clear();
        }
        assert!(app.show_prefs && app.prefs_tab == 1, "the Audio page stayed open");
        assert_eq!(crate::engine::INPUTS_LISTED.with(|n| n.get()) - before, 1, "listed once over 10 frames");
        // closed (Escape) and opened again: listed afresh, so an input plugged in meanwhile shows
        // without Rescan (#698)
        let escape = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        ctx.run_ui(egui::RawInput { screen_rect: Some(area), events: vec![escape], ..Default::default() }, |ui| app.prefs_window(ui.ctx())).textures_delta.clear();
        assert!(!app.show_prefs, "Escape closed Settings");
        app.show_prefs = true;
        for _ in 0..3 {
            ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| app.prefs_window(ui.ctx())).textures_delta.clear();
        }
        assert_eq!(crate::engine::INPUTS_LISTED.with(|n| n.get()) - before, 2, "listed again when Settings opened again");
    }
}
