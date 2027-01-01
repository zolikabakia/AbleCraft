//! Title bar and menu bar. (The control bar and status bar live in controlbar.rs.)

use crate::app::{App, ClipSel, Clipboard, DetailMode, Pending2, View};
use crate::model::*;
use egui::{Align2, Color32, FontId, Id, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

#[allow(non_snake_case)]
pub fn HOVER() -> Color32 {
    crate::theme::g(62)
}

/// The Craft suite's popup style (menus, drop-downs, right-click menus) in every theme: the
/// theme's raised panel colour, a hairline border, rounded corners and a soft shadow, rounded
/// highlight rows that take a hint of the accent.
fn craft_menu(style: &mut egui::Style, size: f32) {
    use crate::theme::{g, popup_round, round};
    egui::containers::menu::menu_style(style);
    let v = &mut style.visuals;
    let hover = crate::theme::lerp(g(72), crate::theme::accent(), 0.18);
    // the picked entry of a list (a drop-down's current choice) in the same accent tint as a
    // hovered row, a step stronger: one highlight in every popup and theme
    picked_rows(v);
    v.window_fill = g(48);
    v.panel_fill = g(48);
    v.window_stroke = Stroke::new(1.0, g(72));
    v.window_corner_radius = egui::CornerRadius::same(popup_round());
    v.override_text_color = Some(g(212));
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, g(66));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, g(212));
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, g(212));
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.weak_bg_fill = hover;
    v.widgets.hovered.bg_fill = hover;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, g(255));
    v.widgets.active.weak_bg_fill = g(96);
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.active.fg_stroke = Stroke::new(1.0, g(255));
    v.widgets.open.weak_bg_fill = hover;
    v.widgets.open.bg_stroke = Stroke::NONE;
    v.widgets.open.fg_stroke = Stroke::new(1.0, g(255));
    for w in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.inactive] {
        w.corner_radius = egui::CornerRadius::same(round());
    }
    style.spacing.button_padding = vec2(6.0, 2.0);
    style.spacing.item_spacing = vec2(0.0, 1.0);
    style.spacing.menu_margin = egui::Margin::symmetric(5, 5);
    style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(size));
    style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(size));
}

/// The picked row of a list (a drop-down's current choice, the current step in Undo History, the
/// open lesson): AbleCraft's teal in its own look; in the other themes the theme's accent tint, a
/// step stronger than a hovered row, with text that reads on it. One highlight for every popup
/// and tool window.
pub(crate) fn picked_rows(v: &mut egui::Visuals) {
    use crate::theme::g;
    if crate::theme::is_own() {
        // AbleCraft's own look keeps its teal, as the original's lists show it
        v.selection.bg_fill = crate::widgets::shade(crate::theme::sel(), 0.55);
        v.selection.stroke = Stroke::new(1.0, crate::theme::sel());
    } else {
        let bg = crate::theme::lerp(g(72), crate::theme::accent(), 0.38);
        v.selection.bg_fill = bg;
        // the picked row's text: black or white, whichever reads on it
        v.selection.stroke = Stroke::new(1.0, crate::theme::on_fill(bg));
    }
}

/// The menu bar's drop-down menus (the theme's popup style).
pub(crate) fn light_menu(style: &mut egui::Style) {
    craft_menu(style, 13.5);
}

/// How far a popup entry's text sits from the popup's edge (right-click menus and drop-down
/// lists; the reference right-click menus put every entry at one indent, a tick fitting before
/// it). It comes from the style, so plain buttons, list rows and submenus line up with the
/// catalogued entries.
pub(crate) const POPUP_INDENT: f32 = 18.0;

/// Drop-down popups that hold more than a list (choosers, settings with sliders and rows of
/// choices): the theme's popup look with room between the items.
pub(crate) fn themed_popup(style: &mut egui::Style) {
    craft_menu(style, 13.0);
    style.spacing.item_spacing = vec2(4.0, 3.0);
    style.spacing.button_padding = vec2(POPUP_INDENT, 3.0);
}

/// The same look for the inside of a drop-down list egui opens itself (ComboBox).
pub(crate) fn popup_ui(ui: &mut egui::Ui) {
    let mut st = (**ui.style()).clone();
    themed_popup(&mut st);
    ui.set_style(st);
}

/// Right-click menus (the theme's popup style, a little more compact).
pub(crate) fn dark_menu(style: &mut egui::Style) {
    craft_menu(style, 13.0);
    style.spacing.button_padding = vec2(POPUP_INDENT, 2.0);
}

/// Whether `ui` is inside a right-click menu or drop-down list (their style carries the indent).
fn in_popup(ui: &egui::Ui) -> bool {
    ui.spacing().button_padding.x >= POPUP_INDENT
}

/// A right-click menu entry (dark menus): label on the left, shortcut on the right; greyed
/// when it can't be used. Returns true when chosen.
pub(crate) fn ctx_item(ui: &mut egui::Ui, label: &str, keys: &str, enabled: bool) -> bool {
    ctx_entry(ui, false, label, keys, enabled)
}

/// A right-click menu entry with a tick when `on`.
pub(crate) fn ctx_check(ui: &mut egui::Ui, on: bool, label: &str, keys: &str) -> bool {
    ctx_entry(ui, on, label, keys, true)
}

fn ctx_entry(ui: &mut egui::Ui, on: bool, label: &str, keys: &str, enabled: bool) -> bool {
    let dim = crate::theme::g(120);
    // (the indent comes from the popup's style: every kind of entry lines up)
    let b = egui::Button::new(egui::RichText::new(label).size(13.0).color(if enabled { crate::theme::g(222) } else { dim }))
        .shortcut_text(egui::RichText::new(keys).size(12.5).color(if enabled { crate::theme::g(150) } else { dim }))
        .min_size(vec2(280.0, 22.0));
    let r = ui.add_enabled(enabled, b);
    if on {
        let c = pos2(r.rect.left() + POPUP_INDENT / 2.0, r.rect.center().y);
        ui.painter().add(Shape::line(vec![pos2(c.x - 4.0, c.y), pos2(c.x - 1.0, c.y + 3.5), pos2(c.x + 5.0, c.y - 4.0)], Stroke::new(1.6, crate::theme::accent())));
    }
    if r.clicked() {
        ui.close();
        true
    } else {
        false
    }
}

/// Text size of the drop-down menu entries.
const MENU_PT: f32 = 13.5;

/// A menu-bar title at the original's size.
fn bar_label(t: &str) -> egui::RichText {
    egui::RichText::new(t).size(15.0)
}

/// An entry of the menu bar's menus as it shows now (`App::menus_say`).
pub(crate) struct Said {
    pub menu: &'static str,
    pub label: String,
    pub keys: String,
    pub enabled: bool,
    /// Ticked or not, for an entry that is switched on and off.
    pub ticked: Option<bool>,
}

thread_local! {
    /// The entries told so far while the menus are asked what they show (None: they are drawn).
    static SAID: std::cell::RefCell<Option<Vec<Said>>> = const { std::cell::RefCell::new(None) };
}

/// Notes an entry instead of drawing it, when the menus are only asked what they show.
fn said(label: &str, keys: &str, enabled: bool, ticked: Option<bool>) -> bool {
    SAID.with_borrow_mut(|s| s.as_mut().map(|v| v.push(Said { menu: "", label: label.into(), keys: keys.into(), enabled, ticked })).is_some())
}

/// A menu entry with its shortcut on the right. Returns true when chosen.
pub(crate) fn item(ui: &mut egui::Ui, label: &str, keys: &str, enabled: bool) -> bool {
    !said(label, keys, enabled, None) && entry(ui, false, label, keys, enabled)
}

pub(crate) fn check(ui: &mut egui::Ui, on: bool, label: &str, keys: &str) -> bool {
    !said(label, keys, true, Some(on)) && entry(ui, on, label, keys, true)
}

fn entry(ui: &mut egui::Ui, on: bool, label: &str, keys: &str, enabled: bool) -> bool {
    // a menu-bar entry shown in a right-click menu (Insert Track, ...) takes that menu's look
    if in_popup(ui) {
        return ctx_entry(ui, on, label, keys, enabled);
    }
    let b = egui::Button::new(egui::RichText::new(format!("       {label}")).size(MENU_PT))
        .shortcut_text(egui::RichText::new(keys).size(MENU_PT - 1.0).color(if enabled { crate::theme::g(150) } else { crate::theme::g(110) }))
        .min_size(vec2(300.0, 24.0));
    let r = ui.add_enabled(enabled, b);
    if on {
        let c = pos2(r.rect.left() + 16.0, r.rect.center().y);
        let col = if enabled { crate::theme::accent() } else { crate::theme::g(120) };
        ui.painter().add(Shape::line(vec![pos2(c.x - 4.0, c.y), pos2(c.x - 1.0, c.y + 3.5), pos2(c.x + 5.0, c.y - 4.0)], Stroke::new(1.6, col)));
    }
    if r.clicked() {
        ui.close();
        true
    } else {
        false
    }
}

fn sub(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    if SAID.with_borrow(|s| s.is_some()) {
        return add(ui);
    }
    let b = egui::Button::new(egui::RichText::new(format!("       {label}")).size(MENU_PT)).right_text("\u{203A}").min_size(vec2(300.0, 24.0));
    egui::containers::menu::SubMenuButton::from_button(b).config(egui::containers::menu::MenuConfig::new().style(light_menu)).ui(ui, add);
}

impl App {
    // ------------------------------------------------------------ title bar

    pub fn title_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let r = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, crate::theme::g(32));
        // AbleCraft's logo, top left (the app icon's shapes)
        let m = Rect::from_min_size(pos2(r.left() + 6.0, r.center().y - 8.0), vec2(16.0, 16.0));
        crate::widgets::draw_logo(&p, m);
        let file = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled".into());
        p.text(pos2(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, format!("{file}{} - AbleCraft", if self.modified { "*" } else { "" }), FontId::proportional(15.0), crate::theme::g(200));
        let bw = 46.0;
        let maxed = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut x = r.right() - bw * 3.0;
        for k in 0..3 {
            let br = Rect::from_min_size(pos2(x, r.top()), vec2(bw, r.height()));
            let resp = crate::craftpress::press(ui, Id::new(("winbtn", k)), br, ["Minimize", if maxed { "Restore" } else { "Maximize" }, "Close"][k], crate::craftpress::Kind::Button, None, false);
            if resp.hovered() {
                p.rect_filled(br, 0.0, if k == 2 { Color32::from_rgb(196, 43, 28) } else { crate::theme::g(52) });
            }
            let c = br.center();
            let s = Stroke::new(1.0, crate::theme::g(210));
            match k {
                0 => {
                    p.line_segment([pos2(c.x - 5.0, c.y), pos2(c.x + 5.0, c.y)], s);
                    if resp.clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                }
                1 => {
                    if maxed {
                        p.rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(8.0, 8.0)), crate::theme::rr(1.0), s, StrokeKind::Inside);
                        p.line_segment([pos2(c.x - 3.0, c.y - 4.5), pos2(c.x + 4.5, c.y - 4.5)], s);
                        p.line_segment([pos2(c.x + 4.5, c.y - 4.5), pos2(c.x + 4.5, c.y + 3.0)], s);
                    } else {
                        p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), crate::theme::rr(1.0), s, StrokeKind::Inside);
                    }
                    if resp.clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxed));
                    }
                }
                _ => {
                    p.line_segment([pos2(c.x - 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 5.0)], s);
                    p.line_segment([pos2(c.x + 5.0, c.y - 5.0), pos2(c.x - 5.0, c.y + 5.0)], s);
                    if resp.clicked() {
                        self.request(Pending2::Quit);
                    }
                }
            }
            x += bw;
        }
        let drag = Rect::from_min_max(r.min, pos2(r.right() - bw * 3.0, r.bottom()));
        let resp = crate::craftpress::press(ui, Id::new("titledrag"), drag, "Title Bar", crate::craftpress::Kind::Button, None, true);
        if resp.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if resp.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxed));
        }
    }

    /// Resizing by the window edges (the window draws its own frame).
    pub fn edge_resize(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) || self.screenshot_mode() {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let r = ctx.content_rect();
        let m = 5.0;
        let (l, rt, t, b) = (pos.x - r.left() < m, r.right() - pos.x < m, pos.y - r.top() < m, r.bottom() - pos.y < m);
        use egui::viewport::ResizeDirection as D;
        let dir = match (l, rt, t, b) {
            (true, _, true, _) => D::NorthWest,
            (_, true, true, _) => D::NorthEast,
            (true, _, _, true) => D::SouthWest,
            (_, true, _, true) => D::SouthEast,
            (true, ..) => D::West,
            (_, true, ..) => D::East,
            (_, _, true, _) => D::North,
            (_, _, _, true) => D::South,
            _ => return,
        };
        ctx.set_cursor_icon(match dir {
            D::North | D::South => egui::CursorIcon::ResizeVertical,
            D::East | D::West => egui::CursorIcon::ResizeHorizontal,
            D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
            _ => egui::CursorIcon::ResizeNeSw,
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
        }
    }

    // ------------------------------------------------------------ menus

    pub fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let cfg = egui::containers::menu::MenuConfig::new().style(light_menu);
        let bar_style = |s: &mut egui::Style| {
            egui::containers::menu::menu_style(s);
            s.spacing.button_padding = vec2(6.9, 4.0);
            s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.0));
            s.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, crate::theme::g(215));
            s.visuals.widgets.hovered.weak_bg_fill = HOVER();
            s.visuals.widgets.open.weak_bg_fill = HOVER();
        };
        // (where it is: a click on it doesn't take the note editor's focus - `menu_bar_rect`)
        self.menu_bar_rect = ui.max_rect();
        egui::MenuBar::new().config(cfg).style(bar_style).ui(ui, |ui| {
            for menu in crate::menubar::MENUS {
                ui.menu_button(bar_label(menu), |ui| self.menu_entries(ui, menu));
            }
        });
    }

    /// The entries of the menu bar's menu `menu`.
    pub(crate) fn menu_entries(&mut self, ui: &mut egui::Ui, menu: &str) {
        let has_clip = self.shown_clip().and_then(|c| self.clip_ref(c)).is_some();
        let midi_clip = self.sel.clip().and_then(|c| self.clip_ref(c)).map(|c| !c.is_audio()).unwrap_or(false);
        let arr_clip = matches!(self.shown_clip(), Some(ClipSel::Arr(..)));
        let track_sel = matches!(self.sel.track(), TrackRef::Track(_));
        match menu {
            "File" => self.file_menu(ui, midi_clip),
            "Edit" => self.edit_menu(ui, has_clip, midi_clip, arr_clip, track_sel),
            "Create" => self.create_menu(ui),
            "Playback" => self.playback_menu(ui),
            "View" => self.view_menu(ui),
            "Navigate" => self.navigate_menu(ui),
            "Options" => self.options_menu(ui),
            _ => self.help_menu(ui),
        }
    }

    /// What every menu of the bar shows now, nothing drawn: macOS' own menu bar greys, ticks and words
    /// its items after it (#1644).
    pub(crate) fn menus_say(&mut self, ctx: &egui::Context) -> Vec<Said> {
        let away = Rect::from_min_size(pos2(-9000.0, -9000.0), vec2(400.0, 400.0));
        let mut ui = egui::Ui::new(ctx.clone(), Id::new("menus_say"), egui::UiBuilder::new().max_rect(away).invisible());
        let mut all = vec![];
        for menu in crate::menubar::MENUS {
            SAID.set(Some(vec![]));
            self.menu_entries(&mut ui, menu);
            all.extend(SAID.take().unwrap_or_default().into_iter().map(|s| Said { menu, ..s }));
        }
        all
    }

    fn file_menu(&mut self, ui: &mut egui::Ui, midi_clip: bool) {
        if item(ui, "New Set", &crate::commands::keys("file.new"), true) {
            self.request(Pending2::New);
        }
        if item(ui, "Open Set...", &crate::commands::keys("file.open"), true) {
            self.request(Pending2::Open);
        }
        sub(ui, "Open Recent Set", |ui| {
            if self.prefs.recent.is_empty() {
                item(ui, "No recent Sets", "", false);
            }
            for r in self.prefs.recent.clone() {
                let name = std::path::Path::new(&r).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or(r.clone());
                if item(ui, &name, "", true) {
                    self.request(Pending2::OpenPath(r.into()));
                }
            }
            if !self.prefs.recent.is_empty() {
                ui.separator();
                if item(ui, "Clear List", "", true) {
                    self.prefs.recent.clear();
                    self.prefs.save();
                }
            }
        });
        item(ui, "Close Window", &crate::commands::keys("file.close_window"), false);
        ui.separator();
        if item(ui, "Install Pack...", "", true) {
            self.show_libraries = true;
        }
        if item(ui, "Sound Libraries...", "", true) {
            self.show_libraries = true;
        }
        if item(ui, "Add Folder to Browser...", "", true) {
            self.add_browser_folder();
        }
        ui.separator();
        if item(ui, "Manage Files", "", true) {
            self.show_files = true;
        }
        sub(ui, "Open Set Backups", |ui| {
            if let Some(p) = self.autosave_file() {
                if item(ui, "Autosave (last unsaved work)", "", true) {
                    self.request(Pending2::OpenPath(p));
                }
            } else {
                item(ui, "No backups", "", false);
            }
        });
        ui.separator();
        if item(ui, "Save Set", &crate::commands::keys("file.save"), true) {
            self.save(false);
        }
        if item(ui, "Save Set As...", &crate::commands::keys("file.save_as"), true) {
            self.save(true);
        }
        if item(ui, "Save a Copy...", "", true) {
            self.save_copy();
        }
        if item(ui, "Collect All and Save", "", true) {
            self.collect_all_and_save();
        }
        if item(ui, "Export Portable Set...", "", true) {
            self.export_portable();
        }
        if item(ui, "Locate Missing Samples...", "", true) {
            self.locate_missing_samples();
        }
        if item(ui, "Save Set As Template...", "", true) {
            self.save_template();
        }
        if item(ui, "Save Set As Default Set...", "", true) {
            self.save_default_set();
        }
        ui.separator();
        if item(ui, "Export Audio/Video...", &crate::commands::keys("file.export_audio"), true) {
            self.export();
        }
        if item(ui, "Export MIDI Clip...", "", midi_clip) {
            self.export_midi_clip();
        }
        if item(ui, "Import Audio File...", "", true) {
            self.import_audio();
        }
        ui.separator();
        if item(ui, "Quit", &crate::commands::keys("file.quit"), true) {
            self.request(Pending2::Quit);
        }
    }

    fn edit_menu(&mut self, ui: &mut egui::Ui, has_clip: bool, midi_clip: bool, arr_clip: bool, track_sel: bool) {
        let can_undo = self.can_undo();
        let can_redo = self.can_redo();
        if item(ui, if can_undo { "Undo" } else { "Nothing to Undo" }, &crate::commands::keys("edit.undo"), can_undo) {
            self.undo();
        }
        if item(ui, if can_redo { "Redo" } else { "Nothing to Redo" }, &crate::commands::keys("edit.redo"), can_redo) {
            self.redo();
        }
        ui.separator();
        // (a picked device or picked tracks are copied too - #1155)
        let can_copy = has_clip || self.sel.device().is_some() || (track_sel && self.tracks_picked());
        if item(ui, "Cut", &crate::commands::keys("edit.cut"), can_copy) {
            self.copy(true);
        }
        if item(ui, "Copy", &crate::commands::keys("edit.copy"), can_copy) {
            self.copy(false);
        }
        if item(ui, "Paste", &crate::commands::keys("edit.paste"), self.clipboard.is_some()) {
            self.paste();
        }
        // (what the commands act on: a picked device or scene, on Main and the returns too, and a
        // return track - #1622)
        let picked = self.sel.device().is_some() || self.scene_in_hand().is_some();
        let on_return = matches!(self.sel.track(), TrackRef::Return(_));
        if item(ui, "Duplicate", &crate::commands::keys("edit.duplicate"), has_clip || track_sel || picked || on_return) {
            self.duplicate_selected();
        }
        let time_sel = self.view == crate::app::View::Arrange && self.arr_sel.is_some_and(|s| s.1 - s.0 > 1e-9);
        if item(ui, "Delete", &crate::commands::keys("edit.delete"), has_clip || track_sel || time_sel || picked || (on_return && self.tracks_picked())) {
            // (the notes being edited, else the Arrangement's time selection, as the Delete key -
            // #798)
            self.delete_selection();
        }
        ui.separator();
        if item(ui, "Select All", &crate::commands::keys("edit.select_all"), midi_clip) {
            self.detail = DetailMode::Clip;
            self.select_all();
        }
        if item(ui, "Invert Selection", &crate::commands::keys("edit.invert_selection"), midi_clip) {
            self.invert_selection();
        }
        let time_sel = self.view == View::Arrange && self.arr_sel.is_some_and(|(a, b, _, _)| b - a > 1e-6);
        if item(ui, "Loop Selection", &crate::commands::keys("edit.loop_selection"), arr_clip || time_sel) {
            self.loop_selected_clip();
        }
        ui.separator();
        // (these were greyed although the commands work from the keyboard and the track menu)
        let sel_ti = if let TrackRef::Track(ti) = self.sel.track() { Some(ti) } else { None };
        if item(ui, "Group", &crate::commands::keys("edit.group"), sel_ti.is_some()) {
            self.group_selected_track();
        }
        let sel_group = sel_ti.filter(|&ti| self.song.tracks.get(ti).is_some_and(|t| t.is_group));
        if item(ui, "Ungroup", &crate::commands::keys("edit.ungroup"), sel_group.is_some())
            && let Some(ti) = sel_group {
                self.ungroup(ti);
            }
        ui.separator();
        if item(ui, "Split", &crate::commands::keys("edit.split"), arr_clip) {
            self.split_at_marker();
        }
        if item(ui, "Consolidate", &crate::commands::keys("edit.consolidate"), arr_clip || time_sel) {
            self.consolidate();
        }
        if item(ui, "Rename", &crate::commands::keys("edit.rename"), true) {
            self.rename_selected();
        }
        ui.separator();
        if item(ui, "Solo Track", &crate::commands::keys("edit.solo_track"), track_sel || on_return) {
            self.solo_selected();
        }
        if item(ui, "Arm Track", &crate::commands::keys("edit.arm_track"), track_sel) {
            self.arm_selected();
        }
        ui.separator();
        let freezable = sel_ti.filter(|&ti| self.song.tracks.get(ti).is_some_and(|t| !t.is_group && t.has_clips()));
        let frozen = sel_ti.is_some_and(|ti| self.song.tracks.get(ti).is_some_and(|t| t.frozen.is_some()));
        if frozen {
            if item(ui, "Unfreeze Track", &crate::commands::keys("edit.freeze_track"), true)
                && let Some(ti) = sel_ti {
                    self.unfreeze_track(ti);
                }
        } else if item(ui, "Freeze Track", &crate::commands::keys("edit.freeze_track"), freezable.is_some())
            && let Some(ti) = freezable {
                self.freeze_track(ti, true);
            }
        if item(ui, "Bounce Track in Place", "", freezable.is_some() && !frozen)
            && let Some(ti) = freezable {
                self.freeze_track(ti, false);
            }
        ui.separator();
        // time commands: they work on the loop brace's range, on every track at once
        let arr = self.view == View::Arrange;
        if item(ui, "Cut Time", &crate::commands::keys("edit.cut_time"), arr) {
            self.time_edit("cut");
        }
        if item(ui, "Copy Time", "", arr) {
            self.time_edit("copy");
        }
        let has_time = matches!(self.clipboard, Some(Clipboard::Time(_)));
        if item(ui, "Paste Time", &crate::commands::keys("edit.paste_time"), arr && has_time) {
            self.paste();
        }
        if item(ui, "Duplicate Time", &crate::commands::keys("edit.duplicate_time"), arr) {
            self.time_edit("duplicate");
        }
        if item(ui, "Delete Time", &crate::commands::keys("edit.delete_time"), arr) {
            self.time_edit("delete");
        }
        if item(ui, "Insert Silence", &crate::commands::keys("edit.insert_silence"), arr) {
            self.insert_silence();
        }
        ui.separator();
        let any_clip = self.sel.clip().and_then(|c| self.clip_ref(c)).is_some();
        if item(ui, "Quantize", &crate::commands::keys("edit.quantize"), midi_clip || any_clip) {
            self.quantize_selected();
        }
        if item(ui, "Snap Notes to Scale", "", midi_clip) {
            self.snap_notes_to_scale();
        }
        sub(ui, "Record Quantization", |ui| {
            for (lab, v) in [("No Quantization", 0.0), ("1/4", 1.0), ("1/8", 0.5), ("1/16", 0.25), ("1/32", 0.125)] {
                if check(ui, (self.prefs.record_quant - v).abs() < 1e-9, lab, "") {
                    self.prefs.record_quant = v;
                    self.prefs.save();
                }
            }
        });
    }

    /// Insert Audio / MIDI / Return Track: the Create menu's first entries, also in a track's
    /// right-click menu.
    pub(crate) fn insert_track_items(&mut self, ui: &mut egui::Ui) {
        if item(ui, "Insert Audio Track", &crate::commands::keys("create.audio_track"), true) {
            self.insert_track(TrackKind::Audio);
        }
        if item(ui, "Insert MIDI Track", &crate::commands::keys("create.midi_track"), true) {
            self.insert_track(TrackKind::Midi);
        }
        if item(ui, "Insert Return Track", &crate::commands::keys("create.return_track"), true) {
            self.song.add_return();
            self.song.fix();
            self.changed();
        }
    }

    /// The right-click menu of the empty space beside (Session) or under (Arrangement) the
    /// tracks: new tracks and scenes.
    pub(crate) fn empty_area_menu(&mut self, ui: &mut egui::Ui) {
        self.insert_track_items(ui);
        ui.separator();
        if item(ui, "Insert Scene", &crate::commands::keys("create.scene"), true) {
            self.insert_scene();
        }
        if item(ui, "Capture and Insert Scene", &crate::commands::keys("create.capture_scene"), true) {
            self.capture_scene();
        }
    }

    pub(crate) fn create_menu(&mut self, ui: &mut egui::Ui) {
        // the original's entries in its order; the ones AbleCraft can't do yet are greyed
        self.insert_track_items(ui);
        if item(ui, "Insert Take Lane", &crate::commands::keys("create.take_lane"), matches!(self.sel.track(), TrackRef::Track(_))) {
            self.insert_take_lane();
        }
        ui.separator();
        if item(ui, "Insert Scene", &crate::commands::keys("create.scene"), true) {
            self.insert_scene();
        }
        if item(ui, "Capture and Insert Scene", &crate::commands::keys("create.capture_scene"), true) {
            self.capture_scene();
        }
        if item(ui, "Consolidate Time to New Scene", "", self.view == View::Arrange) {
            self.consolidate_time_to_scene();
        }
        ui.separator();
        if item(ui, "Insert Empty MIDI Clip", &crate::commands::keys("create.midi_clip"), true) {
            self.insert_empty_midi_clip();
        }
        if item(ui, "Capture MIDI", &crate::commands::keys("create.capture_midi"), true) {
            self.capture_midi();
        }
        ui.separator();
        let can_fade = self.can_create_fade();
        if item(ui, "Create Fade", &crate::commands::keys("create.fade"), can_fade) {
            self.create_fade();
        }
        ui.separator();
        let audio_sel = self.sel.clip().and_then(|c| self.clip_ref(c)).is_some_and(|c| c.is_audio());
        if audio_sel {
            sub(ui, "Slice to New MIDI Track", |ui| {
                for (k, (name, _)) in crate::editops::SLICE_BY.iter().enumerate() {
                    if ui.button(*name).clicked() {
                        self.slice_to_new_midi_track(k);
                        ui.close();
                    }
                }
            });
        } else {
            item(ui, "Slice to New MIDI Track", "", false);
        }
        if item(ui, "Convert Harmony to New MIDI Track", "", audio_sel) {
            self.convert_to_midi("harmony");
        }
        if item(ui, "Convert Melody to New MIDI Track", "", audio_sel) {
            self.convert_to_midi("melody");
        }
        if item(ui, "Convert Drums to New MIDI Track", "", audio_sel) {
            self.convert_to_midi("drums");
        }
        if self.stem_run.is_some() {
            if item(ui, "Stop Separating Stems", "", true) {
                self.stop_stems();
            }
        } else if item(ui, "Separate Stems to New Audio Tracks", "", audio_sel) {
            self.separate_stems();
        }
        ui.separator();
        let arr = self.view == View::Arrange;
        if item(ui, "Add Locator", "", arr) {
            self.add_locator();
        }
        if item(ui, "Add Time Signature Change", "", arr) {
            let at = if self.rv.playing { self.rv.beat } else { self.start_marker };
            let bar = self.song.add_sig_change(at);
            self.notify(&format!("Time signature change at bar {}", self.song.bar_info(bar + 1e-7).0 + 1));
            self.changed();
        }
        ui.separator();
        if item(ui, "Import MIDI File...", "", true) {
            self.import_midi_file();
        }
    }

    fn playback_menu(&mut self, ui: &mut egui::Ui) {
        if item(ui, if self.rv.playing { "Stop" } else { "Play" }, &crate::commands::keys("playback.play"), true) {
            self.toggle_play();
        }
        if item(ui, "Continue Playback", &crate::commands::keys("playback.continue"), !self.rv.playing) {
            self.continue_play();
        }
        if item(ui, "Play From Insert Marker", &crate::commands::keys("playback.play_from_insert"), true) {
            self.play_from_marker();
        }
        if item(ui, "Return Play Position to 1.1.1", "", true) {
            self.set_position(0.0);
        }
        if item(ui, "Move Insert Marker To Playhead", &crate::commands::keys("playback.insert_to_playhead"), true) {
            self.start_marker = self.rv.beat.max(0.0);
        }
        ui.separator();
        if item(ui, "Record to Arrangement", &crate::commands::keys("playback.record_arrangement"), true) {
            self.toggle_record();
        }
        if item(ui, "Record to Session", &crate::commands::keys("playback.record_session"), true) {
            self.session_record();
        }
        ui.separator();
        if check(ui, self.metronome, "Metronome", &crate::commands::keys("playback.metronome")) {
            self.metronome = !self.metronome;
        }
        if check(ui, self.click_only_rec, "Hear Metronome Only While Recording", "") {
            self.click_only_rec = !self.click_only_rec;
        }
        sub(ui, "Count-In", |ui| {
            for (n, lab) in [(0, "None"), (1, "1 Bar"), (2, "2 Bars"), (4, "4 Bars")] {
                if check(ui, self.prefs.count_in_bars == n, lab, "") {
                    self.prefs.count_in_bars = n;
                    self.prefs.save();
                }
            }
        });
        ui.separator();
        if item(ui, "Back to Arrangement", &crate::commands::keys("playback.back_to_arrangement"), self.rv.any_override) {
            self.engine.lock().back_to_arrangement();
        }
    }

    fn view_menu(&mut self, ui: &mut egui::Ui) {
        let fs = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
        if check(ui, fs, "Full Screen", &crate::commands::keys("view.full_screen")) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs));
        }
        if check(ui, self.second_window, "Second Window", &crate::commands::keys("view.second_window")) {
            self.second_window = !self.second_window;
        }
        // (everything AbleCraft logs, live: what a plug-in, the audio device or a file did)
        if check(ui, self.prefs.show_console, "Console", &crate::commands::keys("view.console")) {
            self.toggle_console();
        }
        // (scripts the person and AI assistants write and run together: src/scriptview.rs)
        if check(ui, self.prefs.show_script, "Script", &crate::commands::keys("view.script")) {
            self.toggle_script();
        }
        // (layout: the Arrangement's track headers and mixer controls on either side)
        if check(ui, self.prefs.arr_headers_left, "Track Headers on the Left", &crate::commands::keys("view.headers_left")) {
            self.prefs.arr_headers_left = !self.prefs.arr_headers_left;
            self.prefs_dirty = true;
        }
        sub(ui, "Zoom", |ui| {
            // (from the setting, as Ctrl+= does: the window's zoom factor already holds the
            // system's scaling, which counted twice shrank the interface on a 150 % display)
            let z = self.prefs.ui_scale;
            if item(ui, "Zoom In", &crate::commands::keys("view.zoom_in"), true) {
                self.set_ui_zoom(ui.ctx(), z + 0.1);
            }
            if item(ui, "Zoom Out", &crate::commands::keys("view.zoom_out"), true) {
                self.set_ui_zoom(ui.ctx(), z - 0.1);
            }
            if item(ui, "Reset Zoom (100%)", "", true) {
                self.set_ui_zoom(ui.ctx(), 1.0);
            }
        });
        ui.separator();
        if check(ui, self.info_on(), "Info", &crate::commands::keys("view.info")) {
            self.toggle_info_view();
        }
        if item(ui, "Help View", &crate::commands::keys("view.help_view"), true) {
            self.show_shortcuts = true;
        }
        if check(ui, self.show_files, "File Manager", "") {
            self.show_files = !self.show_files;
        }
        if check(ui, self.show_undo_history, "Undo History", &crate::commands::keys("view.undo_history")) {
            self.show_undo_history = !self.show_undo_history;
        }
        if check(ui, self.history_on(), "History Panel", &crate::commands::keys("view.history_panel")) {
            self.toggle_history_panel();
        }
        ui.separator();
        if item(ui, "Toggle Arrangement/Session View", &crate::commands::keys("view.toggle_main_view"), true) {
            self.toggle_view();
        }
        ui.separator();
        let shown = self.show_detail;
        if check(ui, shown && self.detail == DetailMode::Clip, "Clip View", &crate::commands::keys("view.clip_view")) {
            self.show_detail = true;
            self.detail = DetailMode::Clip;
        }
        if check(ui, shown && self.detail == DetailMode::Devices, "Device View", &crate::commands::keys("view.device_view")) {
            self.show_detail = true;
            self.detail = DetailMode::Devices;
        }
        if item(ui, "Toggle Clip/Device View", &crate::commands::keys("view.toggle_detail"), true) {
            self.toggle_detail_mode();
        }
        if item(ui, "Expand Clip View", &crate::commands::keys("view.expand_clip_view"), true) {
            self.expand_detail();
        }
        if item(ui, if shown { "Hide Clip View" } else { "Show Clip View" }, &crate::commands::keys("view.show_clip_view"), true) {
            self.show_detail = !self.show_detail;
        }
        ui.separator();
        for (k, lab, id) in [(0u8, "MIDI Note Editor", "view.clip_notes"), (1, "Envelope Editor", "view.clip_envelopes"), (2, "Expression Editor", "view.clip_expression")] {
            if check(ui, self.clip_tab == k, lab, &crate::commands::keys(id)) {
                self.run_command(ui.ctx(), id);
            }
        }
        ui.separator();
        if check(ui, self.show_browser, "Browser", &crate::commands::keys("view.browser")) {
            self.show_browser = !self.show_browser;
        }
        if item(ui, "Groove Pool", &crate::commands::keys("view.groove_pool"), true) {
            self.show_browser = true;
            self.browser_go("Grooves");
                self.show_groove_pool = true;
        }
        if item(ui, "Tuning", "", true) {
            self.show_browser = true;
            self.browser_go("Tunings");
        }
        ui.separator();
        if item(ui, "Search in Browser", &crate::commands::keys("view.search_browser"), true) {
            self.focus_search(ui.ctx());
        }
        if check(ui, self.browser_tags_on, "Show Filter View", &crate::commands::keys("view.filter_view")) {
            self.browser_tags_on = !self.browser_tags_on;
        }
        ui.separator();
        if check(ui, self.show_mixer, "Mixer", &crate::commands::keys("view.mixer")) {
            self.show_mixer = !self.show_mixer;
        }
        sub(ui, "Mixer Controls", |ui| {
            if check(ui, self.show_io, "In/Out", "") {
                self.show_io = !self.show_io;
            }
            if check(ui, self.show_sends, "Sends", "") {
                self.show_sends = !self.show_sends;
            }
            if check(ui, self.show_xfader, "Crossfader", "") {
                self.show_xfader = !self.show_xfader;
            }
            if check(ui, self.show_delay, "Track Delay", "") {
                self.show_delay = !self.show_delay;
            }
        });
        ui.separator();
        if check(ui, self.show_overview, "Overview", &crate::commands::keys("view.overview")) {
            self.show_overview = !self.show_overview;
        }
        if check(ui, self.automation_mode(), "Automation Mode", &crate::commands::keys("view.automation_mode")) {
            self.toggle_automation_mode();
        }
        ui.separator();
        if check(ui, self.pr_fold == 1, "Fold to Notes", &crate::commands::keys("view.fold_notes")) {
            self.pr_fold = if self.pr_fold == 1 { 0 } else { 1 };
            self.pr_fold_h = None;
            self.sel.set_editor(None);
        }
        if check(ui, self.pr_fold == 2, "Fold to Scale", &crate::commands::keys("view.fold_scale")) {
            self.pr_fold = if self.pr_fold == 2 { 0 } else { 2 };
            self.pr_fold_h = None;
            self.sel.set_editor(None);
        }
    }

    fn navigate_menu(&mut self, ui: &mut egui::Ui) {
        if item(ui, "Session View", &crate::commands::keys("navigate.session"), true) {
            self.view = View::Session;
        }
        if item(ui, "Arrangement View", &crate::commands::keys("navigate.arrangement"), true) {
            self.view = View::Arrange;
        }
        if item(ui, "Clip View", &crate::commands::keys("navigate.clip"), true) {
            self.show_detail = true;
            self.detail = DetailMode::Clip;
        }
        if item(ui, "Device View", &crate::commands::keys("navigate.device"), true) {
            self.show_detail = true;
            self.detail = DetailMode::Devices;
        }
        if item(ui, "Browser", &crate::commands::keys("navigate.browser"), true) {
            self.show_browser = true;
            self.focus_search(ui.ctx());
        }
        if item(ui, "Groove Pool", &crate::commands::keys("navigate.groove_pool"), true) {
            self.show_browser = true;
            self.browser_go("Grooves");
                self.show_groove_pool = true;
        }
        if item(ui, "Help View", &crate::commands::keys("navigate.help_view"), true) {
            self.show_shortcuts = true;
        }
        ui.separator();
        if item(ui, "Previous", "", true) {
            self.select_neighbor_track(-1);
        }
        if item(ui, "Next", "", true) {
            self.select_neighbor_track(1);
        }
        ui.separator();
        if item(ui, "Browser History Back", &crate::commands::keys("navigate.browser_back"), self.browser_hist_i > 0) {
            self.browser_back(-1);
        }
        if item(ui, "Browser History Forward", &crate::commands::keys("navigate.browser_forward"), self.browser_hist_i + 1 < self.browser_hist.len()) {
            self.browser_back(1);
        }
    }

    fn options_menu(&mut self, ui: &mut egui::Ui) {
        // (themes live in Settings > Theme & Colors, as in the original)
        // (as Ctrl+K / Ctrl+M and the control bar: one mode at a time, nothing opened over the
        // controls about to be clicked)
        if check(ui, self.midi_map_mode, "Edit MIDI Map", &crate::commands::keys("options.midi_map")) {
            self.toggle_map_mode(false);
        }
        if check(ui, self.key_map_mode, "Edit Key Map", &crate::commands::keys("options.key_map")) {
            self.toggle_map_mode(true);
        }
        if check(ui, self.keys_on, "Computer MIDI Keyboard", &crate::commands::keys("options.computer_keyboard")) {
            self.keys_on = !self.keys_on;
            self.prefs.computer_keyboard = self.keys_on;
            self.prefs.save();
        }
        if check(ui, self.browser_preview, "Browser File Preview", "") {
            self.browser_preview = !self.browser_preview;
        }
        ui.separator();
        // (AbleCraft follows an outside MIDI clock from Settings > Link, Tempo & MIDI)
        item(ui, "External Sync", "", false);
        if check(ui, self.song.delay_comp, "Delay Compensation", "") {
            self.song.delay_comp = !self.song.delay_comp;
            self.changed();
        }
        ui.separator();
        if item(ui, "Smaller Launch Quantization", &crate::commands::keys("options.smaller_quantization"), true) {
            self.step_launch_quant(-1);
        }
        if item(ui, "Larger Launch Quantization", &crate::commands::keys("options.larger_quantization"), true) {
            self.step_launch_quant(1);
        }
        if check(ui, self.song.quant > 0.0, "Launch Quantization Enabled", &crate::commands::keys("options.quantization_on")) {
            self.toggle_launch_quant();
        }
        ui.separator();
        if check(ui, self.draw_mode, "Draw Mode", &crate::commands::keys("options.draw_mode")) {
            self.draw_mode = !self.draw_mode;
        }
        ui.separator();
        if check(ui, self.highlight_scale, "Highlight Scales", &crate::commands::keys("options.highlight_scales")) {
            self.highlight_scale = !self.highlight_scale;
        }
        if check(ui, self.lock_envelopes, "Lock Envelopes", "") {
            self.lock_envelopes = !self.lock_envelopes;
        }
        if check(ui, self.chase_notes, "Chase MIDI Notes", "") {
            self.chase_notes = !self.chase_notes;
            self.engine.lock().chase = self.chase_notes;
        }
        ui.separator();
        if check(ui, self.audio_on, "Audio Engine On", &crate::commands::keys("options.audio_engine")) {
            self.toggle_audio_engine();
        }
        ui.separator();
        if item(ui, "AI Assistants (MCP)...", &crate::commands::keys("options.mcp"), true) {
            self.show_prefs = true;
            self.prefs_tab = 7;
        }
        if item(ui, "Settings...", &crate::commands::keys("options.settings"), true) {
            self.show_prefs = true;
        }
    }

    fn help_menu(&mut self, ui: &mut egui::Ui) {
        if item(ui, "Built-In Lessons", "", true) {
            self.show_lessons = true;
        }
        if item(ui, "Load Demo Set", "", true) {
            self.request(Pending2::Template(1));
        }
        if item(ui, "Load 3-Minute Demo Song", "", true) {
            self.request(Pending2::Demo3);
        }
        if item(ui, "Open Feature Showcase", "", true) {
            self.request(Pending2::Showcase);
        }
        if item(ui, "Read the AbleCraft Manual...", "", true) {
            self.show_manual = true;
        }
        if item(ui, "Keyboard Shortcuts...", "", true) {
            self.show_shortcuts = true;
        }
        ui.separator();
        item(ui, "Check for Updates...", "", false);
        ui.separator();
        if item(ui, "About AbleCraft...", "", true) {
            self.show_about = true;
        }
    }
}
