//! The Console (View > Console): everything AbleCraft logs - plug-ins loading or failing, the
//! audio device, MIDI ports, files opened - shown live in a window that can be toggled on and
//! off, filtered, searched, copied and saved. Log files on disk are optional (Settings > General,
//! or the Console's own switch); the Console keeps the latest lines either way.

use craft_platform::logs::{AppLogger, Filter, LogNames};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock, PoisonError};

/// How many lines the Console keeps (the oldest go first).
pub const KEEP: usize = 5000;

/// One logged line.
#[derive(Clone, Debug)]
pub struct Line {
    pub level: log::Level,
    pub text: String,
}

struct Ring {
    lines: VecDeque<Line>,
    /// Lines ever added (the window scrolls to the end when this moves).
    added: u64,
}

static RING: Mutex<Ring> = Mutex::new(Ring { lines: VecDeque::new(), added: 0 });

/// Adds a line (the logger calls this for every record it keeps).
///
/// A record of several lines is a row for each: the window counts every row one line high, and a
/// script's error drew ten over the rows around it (#1693).
pub fn push(level: log::Level, text: String) {
    let mut r = RING.lock().unwrap_or_else(PoisonError::into_inner);
    for text in text.split('\n') {
        if r.lines.len() >= KEEP {
            r.lines.pop_front();
        }
        r.lines.push_back(Line { level, text: text.trim_end_matches('\r').to_string() });
        r.added += 1;
    }
}

/// How many lines were ever added (cheap: the window redraws its copy only when it moves).
pub fn added() -> u64 {
    RING.lock().unwrap_or_else(PoisonError::into_inner).added
}

/// A copy of the kept lines.
pub fn lines() -> Vec<Line> {
    RING.lock().unwrap_or_else(PoisonError::into_inner).lines.iter().cloned().collect()
}

/// Empties the Console (log files keep their lines).
pub fn clear() {
    RING.lock().unwrap_or_else(PoisonError::into_inner).lines.clear();
}

/// The logger: craft-libs' file and standard-error logger, with every record it keeps also put
/// in the Console.
struct Tee {
    inner: AppLogger,
}

impl log::Log for Tee {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        self.inner.enabled(metadata)
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.inner.enabled(record.metadata()) {
            return;
        }
        self.inner.log(record);
        let time = craft_platform::logs::timestamp(std::time::SystemTime::now());
        // (the clock part only: hh:mm:ss.mmm)
        let clock = time.split(['T', ' ']).nth(1).unwrap_or(&time).trim_end_matches('Z').to_string();
        push(record.level(), format!("{clock} {:<5} {}: {}", record.level(), record.target(), record.args()));
    }

    fn flush(&self) {
        self.inner.flush();
    }
}

const NAMES: LogNames = LogNames::new("ablecraft");
static LOGGER: OnceLock<Tee> = OnceLock::new();

/// Where log files go.
pub fn log_dir() -> std::path::PathBuf {
    crate::prefs::app_dir().join("logs")
}

/// Installs the logger (filter from `RUST_LOG`, else the default), with a log file when
/// `files` is on. Once per run.
pub fn install(files: bool) {
    let spec = std::env::var("RUST_LOG").ok().filter(|s| !s.trim().is_empty());
    let filter = Filter::parse(spec.as_deref().unwrap_or(&NAMES.default_filter()));
    let max = filter.max();
    let tee = LOGGER.get_or_init(|| Tee { inner: AppLogger::new(NAMES, filter, true) });
    if log::set_logger(tee).is_err() {
        return;
    }
    log::set_max_level(max);
    set_files(files);
}

/// Switches log files on (a fresh file, the older ones kept as before) or off (the current
/// file is closed; the Console keeps showing lines).
pub fn set_files(on: bool) {
    let Some(tee) = LOGGER.get() else { return };
    if on {
        match tee.inner.attach_dir(&log_dir()) {
            Ok(path) => log::info!("AbleCraft {}, log file {}", crate::VERSION, path.display()),
            Err(e) => log::warn!("no log file: {e}"),
        }
    } else {
        tee.inner.stderr_only();
        log::info!("AbleCraft {}: log files are off (the Console keeps the latest lines)", crate::VERSION);
    }
}

/// The Console's filter: which levels show.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Show {
    #[default]
    All,
    Warnings,
    Errors,
}

impl Show {
    pub fn keeps(self, level: log::Level) -> bool {
        match self {
            Show::All => true,
            Show::Warnings => level <= log::Level::Warn,
            Show::Errors => level == log::Level::Error,
        }
    }
}

/// The lines the window shows: those `show` keeps that contain `find` (any case).
pub fn shown<'a>(lines: &'a [Line], show: Show, find: &str) -> Vec<&'a Line> {
    let find = find.trim().to_lowercase();
    lines.iter().filter(|l| show.keeps(l.level) && (find.is_empty() || l.text.to_lowercase().contains(&find))).collect()
}

/// The window's own state (kept by the App).
#[derive(Default)]
pub struct ConsoleState {
    pub show: Show,
    pub find: String,
    /// The copy shown, and the line count it was taken at.
    pub copy: Vec<Line>,
    pub copied_at: u64,
    pub follow: bool,
}

/// A docked window popped out into one of its own (the Console, the Script window), drawn by
/// `draw`; true when the person closed it.
pub(crate) fn popped_out(ctx: &egui::Context, name: &str, size: [f32; 2], least: [f32; 2], mut draw: impl FnMut(&mut egui::Ui)) -> bool {
    let vid = egui::ViewportId::from_hash_of(("ablecraft_popped", name));
    let builder = egui::ViewportBuilder::default().with_title(format!("AbleCraft - {name}")).with_inner_size(size).with_min_inner_size(least);
    ctx.show_viewport_immediate(vid, builder, |ui, _class| {
        // (this window's own Ctrl+C, Ctrl+X and Ctrl+V: the main window's reach only its fields)
        if ui.ctx().text_edit_focused() {
            crate::app::clipboard_keys(ui.ctx(), crate::app::clipboard_text);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(crate::widgets::PANEL()).inner_margin(egui::Margin::same(8)))
            .show(ui, |ui| draw(ui));
        ui.ctx().input(|i| i.viewport().close_requested())
    })
}

/// The buttons at the right of such a window's toolbar: Pop Out or Dock, and when docked the
/// × that hides it. `place`: where it docks; `id`: its command. Gives back (pop or dock, hide).
pub(crate) fn dock_buttons(ui: &mut egui::Ui, popped: bool, name: &str, place: &str, id: &str) -> (bool, bool) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let close = !popped && ui.button("\u{00D7}").on_hover_text(format!("Hide the {name} ({})", crate::commands::keys(id))).clicked();
        let (label, hint) = if popped { ("Dock", format!("Puts the {name} back in the main window, {place}")) } else { ("Pop Out", format!("Opens the {name} in a window of its own, which can go anywhere")) };
        (ui.button(label).on_hover_text(hint).clicked(), close)
    })
    .inner
}

impl crate::app::App {
    /// View > Console on or off.
    pub(crate) fn toggle_console(&mut self) {
        self.prefs.show_console = !self.prefs.show_console;
        self.prefs_dirty = true;
    }

    /// View > Console docked: a strip above the status bar (its top edge drags to resize it), so
    /// it covers nothing - a floating window over the menus and the control bar kept them from
    /// being clicked. Popped out (its button), it is a window of its own instead
    /// (`console_window`). Drawn while `show_console` is on, before the views take the rest.
    pub(crate) fn console_panel(&mut self, ui: &mut egui::Ui) {
        if !self.prefs.show_console || self.prefs.console_popped {
            return;
        }
        let tall = (ui.available_height() * 0.5).max(120.0);
        let mut act = ConsoleAct::default();
        egui::Panel::bottom("console")
            .resizable(true)
            .default_size(200.0)
            .size_range(90.0..=tall)
            .frame(egui::Frame::new().fill(crate::widgets::PANEL()).inner_margin(egui::Margin { left: 10, right: 8, top: 4, bottom: 4 }))
            .show(ui, |ui| act = self.console_contents(ui, false));
        self.console_act(act);
    }

    /// View > Console popped out: a window of its own, which can go anywhere (another screen
    /// too). Closing it hides the Console; its Dock button puts it back in the main window.
    pub(crate) fn console_window(&mut self, ctx: &egui::Context) {
        if !self.prefs.show_console || !self.prefs.console_popped {
            return;
        }
        let mut act = ConsoleAct::default();
        let closed = popped_out(ctx, "Console", [900.0, 360.0], [420.0, 160.0], |ui| act = self.console_contents(ui, true));
        act.close |= closed;
        self.console_act(act);
    }

    /// The Console's own row of controls and its lines, docked or in its window.
    pub(crate) fn console_contents(&mut self, ui: &mut egui::Ui, popped: bool) -> ConsoleAct {
        let now = added();
        if now != self.console.copied_at {
            self.console.copy = lines();
            self.console.copied_at = now;
        }
        let mut act = ConsoleAct { files: self.prefs.keep_log_files, ..Default::default() };
        ui.horizontal(|ui| {
            if !popped {
                ui.label(egui::RichText::new("Console").strong());
                ui.separator();
            }
            ui.label("Show");
            egui::ComboBox::from_id_salt(("console_show", popped))
                .selected_text(match self.console.show {
                    Show::All => "Everything",
                    Show::Warnings => "Warnings and errors",
                    Show::Errors => "Errors",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.console.show, Show::All, "Everything");
                    ui.selectable_value(&mut self.console.show, Show::Warnings, "Warnings and errors");
                    ui.selectable_value(&mut self.console.show, Show::Errors, "Errors");
                });
            ui.label("Find");
            ui.add(egui::TextEdit::singleline(&mut self.console.find).desired_width(160.0).hint_text("text in a line"));
            ui.checkbox(&mut self.console.follow, "Follow").on_hover_text("Keeps the newest line in view");
            if ui.button("Copy").on_hover_text("Copies the lines shown").clicked() {
                let text: String = shown(&self.console.copy, self.console.show, &self.console.find).iter().map(|l| format!("{}\n", l.text)).collect();
                ui.ctx().copy_text(text);
            }
            if ui.button("Save...").on_hover_text("Saves the lines shown to a text file").clicked() {
                act.save = true;
            }
            if ui.button("Clear").on_hover_text("Empties the Console (log files keep their lines)").clicked() {
                clear();
                self.console.copy.clear();
            }
            ui.checkbox(&mut act.files, "Keep log files").on_hover_text(format!("Also writes everything to a log file in {} (the last few runs are kept)", log_dir().display()));
            (act.pop, act.close) = dock_buttons(ui, popped, "Console", "above the status bar", "view.console");
        });
        ui.separator();
        let rows = shown(&self.console.copy, self.console.show, &self.console.find);
        let row_h = ui.text_style_height(&egui::TextStyle::Monospace);
        let mut area = egui::ScrollArea::both().id_salt(("console_lines", popped)).auto_shrink([false, false]);
        if self.console.follow {
            area = area.stick_to_bottom(true);
        }
        // (only the lines in view are laid out: thousands of lines cost nothing)
        area.show_rows(ui, row_h, rows.len(), |ui, range| {
            for l in &rows[range] {
                let ground = ui.visuals().panel_fill;
                let col = match l.level {
                    log::Level::Error => crate::theme::ink(crate::widgets::RED, ground),
                    log::Level::Warn => crate::missing::missing_ink(ground),
                    log::Level::Info => crate::widgets::TEXT(),
                    _ => crate::widgets::DIM(),
                };
                ui.add(egui::Label::new(egui::RichText::new(&l.text).monospace().color(col)).extend());
            }
        });
        act
    }

    /// What the Console's controls asked for this frame.
    fn console_act(&mut self, act: ConsoleAct) {
        if act.files != self.prefs.keep_log_files {
            self.prefs.keep_log_files = act.files;
            self.prefs_dirty = true;
            set_files(act.files);
        }
        if act.save {
            let text: String = shown(&self.console.copy, self.console.show, &self.console.find).iter().map(|l| format!("{}\n", l.text)).collect();
            self.save_console_text(text);
        }
        if act.pop {
            self.prefs.console_popped = !self.prefs.console_popped;
            self.prefs_dirty = true;
        }
        if act.close {
            self.prefs.show_console = false;
            self.prefs_dirty = true;
        }
    }
}

/// What the Console's controls asked for in a frame (applied after it is drawn).
#[derive(Default)]
pub(crate) struct ConsoleAct {
    files: bool,
    save: bool,
    pop: bool,
    close: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Console keeps the newest lines up to its limit, and its filter and search pick lines.
    #[test]
    fn the_console_keeps_the_newest_lines_and_finds_them() {
        let lines: Vec<Line> = vec![
            Line { level: log::Level::Info, text: "plug-in scan: 3 CLAP plug-ins".into() },
            Line { level: log::Level::Warn, text: "Surge XT: editor unsupported".into() },
            Line { level: log::Level::Error, text: "audio device lost".into() },
        ];
        assert_eq!(shown(&lines, Show::All, "").len(), 3);
        assert_eq!(shown(&lines, Show::Warnings, "").len(), 2);
        assert_eq!(shown(&lines, Show::Errors, "").iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), vec!["audio device lost"]);
        assert_eq!(shown(&lines, Show::All, "SURGE").len(), 1);
        // (a record of three lines is three rows, each one line high - #1693)
        let before = added();
        push(log::Level::Error, "script: first\r\nsecond\nthird".into());
        assert_eq!(added(), before + 3);
        let three: Vec<String> = super::lines().iter().rev().take(3).rev().map(|l| l.text.clone()).collect();
        assert!(super::lines().iter().all(|l| !l.text.contains(['\n', '\r'])));
        assert_eq!(three, ["script: first", "second", "third"]);
        let before = added();
        for i in 0..KEEP + 10 {
            push(log::Level::Debug, format!("line {i}"));
        }
        let kept = super::lines();
        assert!(kept.len() <= KEEP);
        assert!(added() >= before + KEEP as u64 + 10);
        assert!(kept.iter().any(|l| l.text == format!("line {}", KEEP + 9)), "the newest line is kept");
        assert!(!kept.iter().any(|l| l.text == "line 0"), "the oldest went");
    }
}
