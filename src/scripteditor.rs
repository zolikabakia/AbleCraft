//! The Script window's face (View > Script, #1045): docked at the right of the main window or
//! popped out into its own, with Run, Trial Run and Stop, the code editor (Luau in colour, line
//! numbers, who wrote each line, the error's line marked), the output, and saved scripts that run
//! from its Saved menu. The running and the shared text are `src/scriptview.rs` and
//! `src/script.rs`; this file only draws them and passes on what the person does. It works with no
//! AI connected: an assistant's writing shows here as it happens.

use crate::app::App;
use crate::script::Author;
use crate::scriptview::{EXAMPLES, OutKind};
use egui::{Color32, RichText, Sense, vec2};
use std::path::PathBuf;

/// The folder saved scripts go in.
pub fn scripts_dir() -> PathBuf {
    crate::prefs::app_dir().join("Scripts")
}

/// A saved script's file name from what the person typed: letters, digits, spaces, '-' and '_'
/// only, at most 64 characters.
fn file_name(name: &str) -> Option<String> {
    let n: String = name.trim().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(64).collect();
    let n = n.trim().to_string();
    (!n.is_empty()).then_some(n)
}

/// The saved scripts, by name (at most 200).
pub fn saved_scripts() -> Vec<String> {
    saved_in(&scripts_dir())
}

fn saved_in(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|d| d.filter_map(Result::ok).filter_map(|e| e.path().file_name()?.to_str()?.strip_suffix(".luau").map(str::to_string)).collect())
        .unwrap_or_default();
    v.sort_by_key(|n| n.to_lowercase());
    v.truncate(200);
    v
}

/// The file of the listed script `name` in `dir`: by its real name, whatever characters it has
/// (a friend's "Fade (2)" was looked for as "Fade 2" - #1175), as long as it is a plain name
/// that can't lead out of the folder.
fn listed(dir: &std::path::Path, name: &str) -> Option<PathBuf> {
    let file = format!("{name}.luau");
    let plain = !name.contains(['/', '\\', ':', '\0']) && std::path::Path::new(&file).components().count() == 1 && !name.trim().is_empty();
    let p = dir.join(file);
    (plain && p.is_file()).then_some(p)
}

/// Where the script not saved yet is kept between runs.
pub fn draft_path() -> PathBuf {
    crate::prefs::app_dir().join("script-draft.luau")
}

fn read_saved(name: &str) -> Result<String, String> {
    read_in(&scripts_dir(), name)
}

fn read_in(dir: &std::path::Path, name: &str) -> Result<String, String> {
    let p = listed(dir, name).ok_or_else(|| format!("there is no saved script {name}"))?;
    read_text(&p, name)
}

fn read_text(p: &std::path::Path, name: &str) -> Result<String, String> {
    let len = std::fs::metadata(p).map_err(|e| format!("could not open {name}: {e}"))?.len();
    if len as usize > crate::script::MAX_CODE {
        return Err(format!("{name} is {} KB; a script may be at most {} KB", len / 1024, crate::script::MAX_CODE / 1024));
    }
    let bytes = std::fs::read(p).map_err(|e| format!("could not open {name}: {e}"))?;
    Ok(String::from_utf8_lossy(&bytes).replace("\r\n", "\n"))
}

fn write_saved(name: &str, text: &str) -> Result<String, String> {
    write_in(&scripts_dir(), name, text)
}

/// The name a script typed as `name` is saved under in `dir`: a listed one's own, else a plain
/// one made of it.
fn save_name(dir: &std::path::Path, name: &str) -> Option<String> {
    if listed(dir, name.trim()).is_some() { Some(name.trim().to_string()) } else { file_name(name) }
}

fn write_in(dir: &std::path::Path, name: &str, text: &str) -> Result<String, String> {
    let n = save_name(dir, name).ok_or("give the script a name (letters, digits, spaces)")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
    crate::files::write_atomic(dir.join(format!("{n}.luau")), text)?;
    Ok(n)
}

/// The editor's colour for each kind of word, readable on its ground in every theme (#1479).
fn tok_color(k: crate::script::Tok) -> Color32 {
    use crate::script::Tok;
    let col = match k {
        Tok::Plain => crate::widgets::TEXT(),
        Tok::Keyword => Color32::from_rgb(0xF0, 0x8A, 0x3C),
        Tok::Builtin => Color32::from_rgb(0xB9, 0x91, 0xF2),
        Tok::App => Color32::from_rgb(0xE8, 0xC4, 0x4A),
        Tok::Str => Color32::from_rgb(0x8F, 0xC8, 0x6A),
        Tok::Num => Color32::from_rgb(0x6F, 0xB4, 0xEE),
        Tok::Comment => crate::widgets::DIM(),
    };
    crate::theme::ink(col, crate::widgets::WIN())
}
/// The colours of the marks beside the lines each author wrote.
const PERSON_COL: Color32 = Color32::from_rgb(0x4F, 0xB0, 0x7A);
const ASSISTANT_COL: Color32 = Color32::from_rgb(0x9B, 0x7C, 0xF0);

fn author_col(a: Author) -> Color32 {
    match a {
        Author::Person => PERSON_COL,
        Author::Assistant => ASSISTANT_COL,
    }
}

/// The script coloured for the editor (one row per line: no wrapping).
fn highlight(src: &str, font: &egui::FontId) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for (r, k) in crate::script::tokens(src) {
        job.append(&src[r], 0.0, egui::TextFormat { font_id: font.clone(), color: tok_color(k), ..Default::default() });
    }
    job
}

/// What would throw text away, asked in the window first (#1174).
#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    /// An example (by number) in place of the unsaved script.
    Example(usize),
    /// A saved script in its place, and whether to run it.
    Open(String, bool),
    /// The script saved over another saved one of that name.
    SaveOver(String),
    /// The assistant's version, put beside it, in its place (#1285).
    Beside,
}

impl Ask {
    fn question(&self) -> String {
        match self {
            Ask::Example(_) => "Your script isn't saved. Replace it with the example?".into(),
            Ask::Open(n, _) => format!("Your script isn't saved. Replace it with {n}?"),
            Ask::SaveOver(n) => format!("There is another saved script called {n}. Replace that one?"),
            Ask::Beside => "Your script isn't saved. Replace it with the assistant's version?".into(),
        }
    }
}

/// What the window's controls asked for in a frame (done after it is drawn).
#[derive(Default)]
struct Act {
    run: bool,
    trial: bool,
    stop: bool,
    pop: bool,
    close: bool,
    save: bool,
    open: Option<String>,
    run_saved: Option<String>,
    example: Option<usize>,
    use_beside: bool,
    dismiss_beside: bool,
    clear: bool,
    /// The question's answer: Replace, or keep what is there.
    answer: Option<bool>,
}

impl App {
    /// View > Script on or off.
    pub(crate) fn toggle_script(&mut self) {
        self.prefs.show_script = !self.prefs.show_script;
        self.prefs_dirty = true;
    }

    /// The Script window docked at the right of the main window (`script_window` when popped
    /// out).
    pub(crate) fn script_panel(&mut self, ui: &mut egui::Ui) {
        if !self.prefs.show_script || self.prefs.script_popped {
            return;
        }
        let wide = (ui.available_width() * 0.6).max(320.0);
        let mut act = Act::default();
        egui::Panel::right("script")
            .resizable(true)
            .default_size(460.0)
            .size_range(300.0..=wide)
            .frame(egui::Frame::new().fill(crate::widgets::PANEL()).inner_margin(egui::Margin { left: 8, right: 8, top: 6, bottom: 6 }))
            .show(ui, |ui| act = self.script_contents(ui, false));
        self.script_act(act);
    }

    /// The Script window popped out: a window of its own. Closing it hides the window; Dock puts
    /// it back.
    pub(crate) fn script_window(&mut self, ctx: &egui::Context) {
        if !self.prefs.show_script || !self.prefs.script_popped {
            return;
        }
        let mut act = Act::default();
        let closed = crate::console::popped_out(ctx, "Script", [720.0, 640.0], [420.0, 300.0], |ui| act = self.script_contents(ui, true));
        act.close |= closed;
        self.script_act(act);
    }

    /// The editor holds text that is saved nowhere.
    fn script_unsaved(&self) -> bool {
        let t = &self.script.doc.text;
        !t.trim().is_empty() && *t != self.script.saved_text
    }

    /// Puts `text` in the editor as saved work: an example, or the saved script `name`.
    fn script_put(&mut self, text: &str, name: &str, saved: bool) {
        self.script.doc.replace(text);
        self.script.saved_text = self.script.doc.text.clone();
        self.script.saved_name = saved.then(|| name.to_string());
        self.script.name = name.to_string();
        self.script.new_text();
    }

    /// The unsaved script kept on disk now and then and as AbleCraft closes, so closing (or a
    /// crash) loses none of it; nothing unsaved, no draft.
    pub(crate) fn script_keep_draft(&mut self, path: &std::path::Path) {
        if self.script.doc.version == self.script.draft_version {
            return;
        }
        self.script.draft_version = self.script.doc.version;
        if self.script_unsaved() {
            if let Err(e) = crate::files::write_atomic(path, &self.script.doc.text) {
                log::warn!("the script draft could not be kept: {e}");
            }
        } else if path.exists() {
            let _ = std::fs::remove_file(path);
        }
    }

    /// The draft of the last run, back in the editor.
    pub(crate) fn script_load_draft(&mut self, path: &std::path::Path) {
        // (nothing typed yet: a draft that can't be read is left where it is)
        self.script.draft_version = self.script.doc.version;
        if let Some(text) = path.is_file().then(|| read_text(path, "the script draft").ok()).flatten() {
            self.script.doc = crate::script::Doc::new("");
            self.script.doc.person_edit(text);
            self.script.draft_version = self.script.doc.version;
        }
    }

    /// The window's controls, editor and output, docked or in its own window.
    fn script_contents(&mut self, ui: &mut egui::Ui, popped: bool) -> Act {
        let mut act = Act::default();
        let running = self.script.run.is_some();
        ui.horizontal(|ui| {
            if !popped {
                ui.label(RichText::new("Script").strong());
                ui.separator();
            }
            if ui.add_enabled(!running, egui::Button::new("\u{25B6} Run")).on_hover_text("Runs the script: its edits become one undo step; an error or Stop changes nothing").clicked() {
                act.run = true;
            }
            if ui.add_enabled(!running, egui::Button::new("Trial Run")).on_hover_text("Runs the script on a copy and lists what it would change: the Set stays as it is").clicked() {
                act.trial = true;
            }
            if ui.add_enabled(running, egui::Button::new("\u{25A0} Stop")).on_hover_text("Stops the script: nothing it did is kept").clicked() {
                act.stop = true;
            }
            (act.pop, act.close) = crate::console::dock_buttons(ui, popped, "Script window", "at the right", "view.script");
        });
        if let Some(ask) = &self.script.ask {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(ask.question()).color(crate::missing::missing_ink(ui.visuals().panel_fill)));
                if ui.button("Replace").clicked() {
                    act.answer = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    act.answer = Some(false);
                }
            });
        }
        // saved scripts, and who wrote what (on a row of their own: the docked window is narrow)
        ui.horizontal(|ui| {
            ui.menu_button("Saved", |ui| {
                ui.label(RichText::new("Examples").color(crate::widgets::DIM()));
                for (i, (title, _)) in EXAMPLES.iter().enumerate() {
                    if ui.button(*title).on_hover_text("Puts the example in the editor").clicked() {
                        act.example = Some(i);
                        ui.close();
                    }
                }
                ui.separator();
                let saved = saved_scripts();
                if saved.is_empty() {
                    ui.label(RichText::new("No saved scripts yet: name one and click Save").color(crate::widgets::DIM()));
                }
                for n in saved {
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!running, egui::Button::new("\u{25B6}")).on_hover_text(format!("Opens {n} and runs it")).clicked() {
                            act.run_saved = Some(n.clone());
                            ui.close();
                        }
                        if ui.button(&n).on_hover_text("Opens it in the editor").clicked() {
                            act.open = Some(n.clone());
                            ui.close();
                        }
                    });
                }
            })
            .response
            .on_hover_text(format!("Saved scripts (in {}) and examples", scripts_dir().display()));
            ui.add(egui::TextEdit::singleline(&mut self.script.name).desired_width(150.0).hint_text("name"));
            if ui.button("Save").on_hover_text("Saves the script under this name, to run it again from Saved").clicked() {
                act.save = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("assistant").size(11.0).color(crate::widgets::DIM()));
                ui.label(RichText::new("\u{258C}").color(ASSISTANT_COL));
                ui.label(RichText::new("you").size(11.0).color(crate::widgets::DIM()));
                ui.label(RichText::new("\u{258C}").color(PERSON_COL));
            });
        });
        // the run's state
        let status = match &self.script.run {
            Some(r) => r.status(),
            None => self.script.note.clone().or_else(|| self.script.result.clone()).unwrap_or_else(|| "Luau. app.<action>{...} runs AbleCraft's actions; print(...) writes below.".into()),
        };
        let col = if self.script.run.is_none() && (self.script.note.as_ref().is_some_and(|n| n.starts_with("Not run")) || self.script.error.is_some() && self.script.note.is_none()) { crate::theme::ink(crate::widgets::RED, ui.visuals().panel_fill) } else { crate::widgets::DIM() };
        ui.add(egui::Label::new(RichText::new(status).color(col).size(11.0)).truncate());
        // an assistant's version beside the person's
        if let Some(p) = self.script.doc.proposal.clone() {
            egui::Frame::new().stroke(egui::Stroke::new(1.0, ASSISTANT_COL)).inner_margin(egui::Margin::same(6)).corner_radius(3.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("An AI assistant's version, put beside yours (it didn't overwrite your typing)").color(crate::theme::ink(ASSISTANT_COL, ui.visuals().panel_fill)).size(11.0));
                    if ui.button("Use It").on_hover_text("Replaces your script with the assistant's version").clicked() {
                        act.use_beside = true;
                    }
                    if ui.button("Dismiss").clicked() {
                        act.dismiss_beside = true;
                    }
                });
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                egui::ScrollArea::both().id_salt(("script_beside", popped)).max_height(140.0).show(ui, |ui| {
                    ui.add(egui::Label::new(highlight(&p, &font)).extend());
                });
            });
        }
        let out_h = (ui.available_height() * 0.3).clamp(70.0, 240.0);
        let editor_h = (ui.available_height() - out_h - 30.0).max(80.0);
        egui::Frame::new().fill(crate::widgets::WIN()).corner_radius(3.0).show(ui, |ui| {
            ui.set_height(editor_h);
            ui.set_width(ui.available_width());
            self.script_editor(ui, popped);
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Output").strong().size(11.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Clear").clicked() {
                    act.clear = true;
                }
            });
        });
        let row_h = ui.text_style_height(&egui::TextStyle::Monospace);
        let n = self.script.output.len();
        egui::ScrollArea::both().id_salt(("script_output", popped)).auto_shrink([false, false]).stick_to_bottom(true).max_height(out_h).show_rows(ui, row_h, n, |ui, range| {
            for l in &self.script.output[range] {
                let col = match l.kind {
                    OutKind::Error => crate::theme::ink(crate::widgets::RED, ui.visuals().panel_fill),
                    OutKind::Change | OutKind::Print => crate::widgets::TEXT(),
                    OutKind::Info => crate::widgets::DIM(),
                };
                ui.add(egui::Label::new(RichText::new(&l.text).monospace().color(col)).extend());
            }
        });
        act
    }

    /// The code editor: line numbers, who wrote each line, the error's line marked, Luau in
    /// colour. The person's typing goes into the shared text as it is typed.
    fn script_editor(&mut self, ui: &mut egui::Ui, popped: bool) {
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        let row_h = ui.text_style_height(&egui::TextStyle::Monospace);
        let char_w = ui.painter().layout_no_wrap("0".into(), font.clone(), Color32::WHITE).size().x;
        let mut buf = self.script.doc.text.clone();
        let lines = buf.split('\n').count();
        let gutter_w = (lines.to_string().len().max(2) as f32) * char_w + 16.0;
        let err = self.script.marked_error().cloned();
        let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| ui.painter().layout_job(highlight(text.as_str(), &font));
        let mut gutter = None;
        egui::ScrollArea::both().id_salt(("script_editor_scroll", popped)).auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (grect, _) = ui.allocate_exact_size(vec2(gutter_w, (lines as f32 * row_h + 8.0).max(ui.available_height())), Sense::hover());
                let out = egui::TextEdit::multiline(&mut buf)
                    .id(egui::Id::new(("script_editor", popped)))
                    .code_editor()
                    .lock_focus(true)
                    .desired_width(f32::INFINITY)
                    .desired_rows(lines.max(12))
                    .frame(egui::Frame::NONE)
                    .hint_text("-- Write a script here, or ask an AI assistant to.\n-- app.info() reads the Set; app.set_mix{track = 0, pan = -0.5} changes it.")
                    .layouter(&mut layouter)
                    .show(ui);
                gutter = Some((grect, out.galley_pos, out.galley.clone(), out.text_clip_rect));
            });
        });
        // the gutter, drawn from where the editor's rows landed
        if let Some((grect, pos, galley, clip)) = gutter {
            let painter = ui.painter().with_clip_rect(clip.union(grect).intersect(ui.clip_rect()));
            let mut line = 0usize;
            let mut start_row = true;
            let mut mark = None;
            for row in &galley.rows {
                if start_row {
                    let r = row.rect().translate(pos.to_vec2());
                    let y = r.center().y;
                    let marked = err.as_ref().and_then(|e| e.line) == Some(line + 1);
                    if marked {
                        painter.rect_filled(egui::Rect::from_min_max(egui::pos2(grect.left(), r.top()), egui::pos2(ui.max_rect().right(), r.bottom())), 0.0, crate::widgets::RED.gamma_multiply(0.22));
                        painter.circle_filled(egui::pos2(grect.left() + 5.0, y), 3.5, crate::widgets::RED);
                        mark = Some(r);
                    }
                    if let Some(a) = self.script.doc.authors.get(line).copied().flatten() {
                        painter.rect_filled(egui::Rect::from_min_max(egui::pos2(grect.right() - 5.0, r.top()), egui::pos2(grect.right() - 2.0, r.bottom())), 0.0, author_col(a));
                    }
                    // (red on the red tint of its line: moved until it reads - #1494)
                    let ink = if marked { crate::theme::ink(crate::widgets::RED, crate::widgets::mix(crate::widgets::WIN(), crate::widgets::RED, 0.22)) } else { crate::widgets::DIM() };
                    painter.text(egui::pos2(grect.right() - 8.0, y), egui::Align2::RIGHT_CENTER, (line + 1).to_string(), font.clone(), ink);
                    line += 1;
                }
                start_row = row.ends_with_newline;
            }
            // the error's message where the mark is (#1172: it was the row above's)
            if let (Some(e), Some(r)) = (&err, mark) {
                let hit = egui::Rect::from_min_max(egui::pos2(grect.left(), r.top()), egui::pos2(grect.left() + 12.0, r.bottom()));
                let _ = ui.interact(hit, script_err_id(popped), Sense::hover()).on_hover_text(&e.message);
            }
        }
        if buf != self.script.doc.text {
            self.script.doc.person_edit(buf);
            self.script.note = None;
        }
    }

    /// What the window's controls asked for.
    fn script_act(&mut self, act: Act) {
        if act.stop {
            self.script_stop();
        }
        if act.dismiss_beside {
            self.script.doc.proposal = None;
            if self.script.ask == Some(Ask::Beside) {
                self.script.ask = None;
            }
        }
        let mut wants = act.example.map(Ask::Example).or(act.open.map(|n| Ask::Open(n, false))).or(act.run_saved.map(|n| Ask::Open(n, true)));
        if act.save {
            // (by the name it is saved under: as typed, the question named a script that isn't there -
            // #1637; a name that can't be one goes on as it is, and the save says so)
            wants = Some(Ask::SaveOver(save_name(&scripts_dir(), &self.script.name).unwrap_or_else(|| self.script.name.clone())));
        }
        if act.use_beside {
            wants = Some(Ask::Beside);
        }
        if let Some(w) = wants {
            // (what throws text away is asked about first: a script saved nowhere, another saved
            // one of the same name)
            let loses = match &w {
                Ask::Example(_) | Ask::Open(..) | Ask::Beside => self.script_unsaved(),
                Ask::SaveOver(n) => save_name(&scripts_dir(), n).is_some_and(|n| Some(&n) != self.script.saved_name.as_ref() && listed(&scripts_dir(), &n).is_some()),
            };
            self.script.ask = None;
            if loses {
                self.script.ask = Some(w);
            } else {
                self.script_do(w);
            }
        }
        match act.answer {
            Some(true) => {
                if let Some(w) = self.script.ask.take() {
                    self.script_do(w);
                }
            }
            Some(false) => self.script.ask = None,
            None => {}
        }
        if act.run || act.trial {
            self.script_go(act.trial);
        }
        if act.clear {
            self.script.output.clear();
            self.script.output_dropped = 0;
        }
        if act.pop {
            self.prefs.script_popped = !self.prefs.script_popped;
            self.prefs_dirty = true;
        }
        if act.close {
            self.prefs.show_script = false;
            self.prefs_dirty = true;
        }
    }

    /// The person's run; why it can't begin is said in the window and the status line (#1635).
    fn script_go(&mut self, trial: bool) {
        if let Err(e) = self.script_start(trial, Author::Person) {
            self.script.note = Some(format!("Not run: {e}"));
            self.status = e;
        }
    }

    fn script_do(&mut self, w: Ask) {
        match w {
            Ask::Example(i) => {
                let (title, code) = EXAMPLES[i];
                self.script_put(code, title, false);
            }
            Ask::Open(name, run) => match read_saved(&name) {
                Ok(code) => {
                    self.script_put(&code, &name, true);
                    if run {
                        self.script_go(false);
                    }
                }
                Err(e) => self.script.note = Some(e),
            },
            Ask::SaveOver(name) => {
                self.script.note = Some(match write_saved(&name, &self.script.doc.text) {
                    Ok(n) => {
                        self.script.name = n.clone();
                        self.script.saved_text = self.script.doc.text.clone();
                        self.script.saved_name = Some(n.clone());
                        // (the draft kept of it is looked at again)
                        self.script.draft_version = u64::MAX;
                        format!("Saved as {n} (Saved menu).")
                    }
                    Err(e) => e,
                });
            }
            Ask::Beside => {
                self.script.doc.use_proposal();
                self.script.new_text();
            }
        }
    }
}

/// Where the error's message shows under the pointer.
fn script_err_id(popped: bool) -> egui::Id {
    egui::Id::new(("script_err", popped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scriptview::tests::{app_with_set, output};

    /// Picking an example or a saved script over unsaved text, and saving over another script,
    /// ask first; and unsaved text is back after a restart (#1174).
    #[test]
    fn unsaved_text_is_not_thrown_away_unasked() {
        let mut app = app_with_set();
        app.script.doc.person_edit("-- a long script".into());
        app.script_act(Act { example: Some(0), ..Default::default() });
        assert_eq!(app.script.doc.text, "-- a long script", "still there");
        assert_eq!(app.script.ask, Some(Ask::Example(0)));
        app.script_act(Act { answer: Some(false), ..Default::default() });
        assert_eq!((app.script.ask.clone(), app.script.doc.text.as_str()), (None, "-- a long script"));
        // kept as a draft, and back at the next start
        let dir = crate::test_dir::TestDir::new("script-draft");
        let path = dir.join("draft.luau");
        app.script_keep_draft(&path);
        let mut next = app_with_set();
        next.script_load_draft(&path);
        assert_eq!(next.script.doc.text, "-- a long script");
        assert!(next.script_unsaved());
        // a yes replaces it; the example is not unsaved work, so another goes in unasked, and the
        // draft is gone
        app.script_act(Act { example: Some(0), ..Default::default() });
        app.script_act(Act { answer: Some(true), ..Default::default() });
        assert_eq!(app.script.doc.text, EXAMPLES[0].1);
        app.script_act(Act { example: Some(1), ..Default::default() });
        assert_eq!(app.script.doc.text, EXAMPLES[1].1);
        app.script_keep_draft(&path);
        assert!(!path.exists());
    }

    /// A Run that can't begin - a drag still held - says why in the window, for the text there, a try
    /// and a saved script alike; the next that begins takes the line away (#1635).
    #[test]
    fn a_run_that_cannot_begin_says_why() {
        std::fs::create_dir_all(scripts_dir()).unwrap();
        let file = scripts_dir().join("held-1635.luau");
        std::fs::write(&file, "print('hello')").unwrap();
        for (what, act) in [("Run", Act { run: true, ..Default::default() }), ("a saved script", Act { run_saved: Some("held-1635".into()), ..Default::default() })] {
            let mut app = app_with_set();
            app.pointer_down = true;
            app.drag = Some(crate::arrange::Drag::LoopStart);
            app.script_act(act);
            let note = app.script.note.clone().unwrap_or_default();
            assert!(app.script.run.is_none() && note.starts_with("Not run: ") && note.len() > 20, "{what}: {note:?} {}", app.status);
            assert!(note.ends_with(&app.status), "{what}: {}", app.status);
            (app.pointer_down, app.drag) = (false, None);
            app.script_act(Act { run: true, ..Default::default() });
            assert!(app.script.run.is_some() && app.script.note.is_none(), "{what}: {:?}", app.script.note);
        }
        std::fs::remove_file(&file).unwrap();
    }

    /// A run that can't begin is said in red, a script that doesn't compile as one held up (#1837); a
    /// saved script's note isn't; and an assistant's run that works takes what was said away (#1838).
    #[test]
    fn a_refused_run_is_red_until_the_next_one() {
        let mut app = app_with_set();
        let line = |app: &mut App, starts: &str| {
            let mut h = crate::testui::Harness::new(900.0, 600.0);
            for _ in 0..2 {
                h.frame(vec![], &mut |ui: &mut egui::Ui| app.script_panel(ui));
            }
            let red = crate::theme::ink(crate::widgets::RED, h.ctx.global_style().visuals.panel_fill);
            h.inks.iter().find(|t| t.0.starts_with(starts)).map(|t| t.1 == red)
        };
        app.prefs.show_script = true;
        app.script.doc.replace("local x =");
        app.script_act(Act { run: true, ..Default::default() });
        assert!(app.script.error.is_some());
        assert_eq!(line(&mut app, "Not run: "), Some(true), "{:?}", app.script.note);
        app.script.doc.replace("print('hello')");
        app.pointer_down = true;
        app.drag = Some(crate::arrange::Drag::LoopStart);
        app.script_act(Act { run: true, ..Default::default() });
        (app.pointer_down, app.drag) = (false, None);
        assert_eq!(line(&mut app, "Not run: "), Some(true), "held up: {:?}", app.script.note);
        // the assistant runs it
        app.script_start(false, Author::Assistant).unwrap();
        for _ in 0..1_000 {
            app.script_slice();
        }
        assert_eq!(line(&mut app, "Not run: "), None);
        let result = app.script.result.clone().expect("how it went");
        assert_eq!(line(&mut app, &result), Some(false));
        app.script.note = Some("Saved as hello".into());
        assert_eq!(line(&mut app, "Saved as"), Some(false));
    }

    /// Another script put in the editor leaves no result of the one before standing (#1636).
    #[test]
    fn a_new_script_has_no_result_yet() {
        let mut app = app_with_set();
        app.script.doc.replace("error('no')");
        app.script_start(false, Author::Person).unwrap();
        for _ in 0..2_000 {
            app.script_slice();
            if app.script.run.is_none() {
                break;
            }
        }
        assert!(app.script.result.is_some() && app.script.error.is_some(), "it failed");
        app.script_act(Act { example: Some(0), ..Default::default() });
        app.script_act(Act { answer: Some(true), ..Default::default() });
        assert_eq!(app.script.doc.text, EXAMPLES[0].1);
        assert!(app.script.result.is_none() && app.script.error.is_none());
    }

    /// What a script came to isn't said of another put in the editor while it ran: it names the one that ran,
    /// and so does its undo step (#1840). After Use It nothing stands over the new text (#1841).
    #[test]
    fn a_result_names_the_script_it_is_of() {
        for (code, want) in [("for i = 1, 3e6 do end error('no')", "Failed"), ("for i = 1, 3e6 do end app.add_track{name = 'X'}", "Done")] {
            for other in [true, false] {
                let mut app = app_with_set();
                app.script.doc.replace(code);
                app.script.name = "First".into();
                app.script_start(false, Author::Person).unwrap();
                if other {
                    app.script_act(Act { example: Some(0), ..Default::default() });
                    app.script_act(Act { answer: Some(true), ..Default::default() });
                    assert!(app.script.run.is_some() && app.script.doc.text == EXAMPLES[0].1, "still running");
                }
                for _ in 0..20_000 {
                    app.script_slice();
                    if app.script.run.is_none() {
                        break;
                    }
                }
                let said = app.script.result.clone().expect("how it went");
                assert!(said.contains(want) && said.starts_with("First, as it was") == other, "{said}");
                assert_eq!(app.script.marked_error().is_some(), !other && want == "Failed");
                if want == "Done" {
                    assert_eq!(app.undo_history().0.last().map(String::as_str), Some("Script: First"));
                }
            }
        }
        for own in [true, false] {
            let mut app = app_with_set();
            app.script.doc.person_edit("error('no')".into());
            app.script_start(false, Author::Person).unwrap();
            for _ in 0..2_000 {
                app.script_slice();
            }
            app.script.note = Some("Saved".into());
            assert!(app.script.result.is_some() && app.script.error.is_some());
            if own {
                app.script.doc.assistant_write("print('yes')", None, true).unwrap();
                app.script_act(Act { use_beside: true, ..Default::default() });
                app.script_act(Act { answer: Some(true), ..Default::default() });
            } else {
                // (or the assistant's version goes right in)
                let version = app.script.doc.version;
                app.script_mcp("script_write", &serde_json::json!({"code": "print('yes')", "version": version})).unwrap();
            }
            assert_eq!(app.script.doc.text, "print('yes')");
            assert!(app.script.result.is_none() && app.script.error.is_none() && app.script.note.is_none());
        }
    }

    /// The question before a script is saved over names the file it replaces, however the name was
    /// typed (#1637).
    #[test]
    fn saving_over_names_the_script_there() {
        std::fs::create_dir_all(scripts_dir()).unwrap();
        let file = scripts_dir().join("over 1637.luau");
        std::fs::write(&file, "-- there").unwrap();
        let mut app = app_with_set();
        app.script.doc.person_edit("-- new".into());
        app.script.name = "over (1637)".into();
        app.script_act(Act { save: true, ..Default::default() });
        assert_eq!(app.script.ask, Some(Ask::SaveOver("over 1637".into())));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "-- there", "asked first");
        app.script_act(Act { answer: Some(true), ..Default::default() });
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "-- new");
        std::fs::remove_file(&file).unwrap();
    }

    /// In every theme: the code's words, what a script prints, its error and the question before
    /// text is replaced all read on their ground (#1479, #1480) - the Console's warnings and errors
    /// too.
    #[test]
    fn the_script_window_reads_in_every_theme() {
        use crate::script::Tok;
        let was = crate::theme::current();
        for i in 0..crate::theme::count() {
            let mut app = app_with_set();
            // (after the app is made: making one sets its own preferences' theme)
            crate::theme::set(i);
            assert_eq!(crate::theme::is_dark(), crate::theme::dark_at(i));
            let name = crate::theme::full_name(i);
            app.script.doc.person_edit("local a = app.tracks() -- c\nprint(\"text\", 12)".into());
            app.script.output = [(OutKind::Print, "printed"), (OutKind::Error, "an error"), (OutKind::Change, "a change")].map(|(kind, text)| crate::scriptview::OutLine { kind, text: text.into() }).into();
            app.script.ask = Some(Ask::Example(0));
            let mut h = crate::testui::Harness::new(500.0, 700.0);
            crate::theme::apply(&h.ctx);
            for _ in 0..2 {
                h.frame(vec![], &mut |ui: &mut egui::Ui| {
                    app.script_contents(ui, false);
                });
            }
            let ground = h.ctx.global_style().visuals.panel_fill;
            let reads = |text: &str, on: Color32| {
                // (a word of the code is a piece of its own; the hint below names "print" too)
                let piece = h.inks.iter().find(|t| t.0 == text).or_else(|| h.inks.iter().find(|t| t.0.contains(text)));
                let ink = piece.unwrap_or_else(|| panic!("{name}: {text} in {:?}", h.painted)).1;
                assert!(crate::theme::contrast(ink, on) >= 4.49, "{name}: {text}: {ink:?} on {on:?}");
            };
            for text in ["printed", "an error", "a change", Ask::Example(0).question().as_str()] {
                reads(text, ground);
            }
            for text in ["local", "\"text\"", "12", "print"] {
                reads(text, crate::widgets::WIN());
            }
            // (the number of the line with the error, on that line's tint - #1494)
            app.script.error = Some(crate::script::ScriptError { message: "no such thing".into(), line: Some(2) });
            app.script.error_version = app.script.doc.version;
            h.frame(vec![], &mut |ui: &mut egui::Ui| {
                app.script_contents(ui, false);
            });
            let tint = crate::widgets::mix(crate::widgets::WIN(), crate::widgets::RED, 0.22);
            let number = h.inks.iter().find(|t| t.0 == "2").unwrap_or_else(|| panic!("{:?}", h.painted)).1;
            assert!(number != crate::widgets::DIM() && crate::theme::contrast(number, tint) >= 4.49, "{name}: the error's line: {number:?} on {tint:?}");
            for t in [Tok::Keyword, Tok::Builtin, Tok::App, Tok::Str, Tok::Num] {
                assert!(crate::theme::contrast(tok_color(t), crate::widgets::WIN()) >= 4.49, "{name}");
            }
            // (every test's lines come into the one Console, 5000 at once now and then: found by a word
            // of their own, and logged again when they were pushed out before they were drawn)
            app.console.find = "ink1479".into();
            for _ in 0..20 {
                crate::console::push(log::Level::Error, "ink1479 went wrong".into());
                crate::console::push(log::Level::Warn, "ink1479 a warning".into());
                h.frame(vec![], &mut |ui: &mut egui::Ui| {
                    app.console_contents(ui, false);
                });
                if h.shows("ink1479 went wrong") && h.shows("ink1479 a warning") {
                    break;
                }
            }
            let reads = |text: &str| {
                let ink = h.inks.iter().find(|t| t.0 == text).unwrap_or_else(|| panic!("{name}: {text} in {:?}", h.painted)).1;
                assert!(crate::theme::contrast(ink, ground) >= 4.49, "{name}: {text}: {ink:?} on {ground:?}");
            };
            reads("ink1479 went wrong");
            reads("ink1479 a warning");
        }
        crate::theme::set(was);
    }

    /// Use It on an assistant's version asks before it takes the place of a script saved nowhere;
    /// Cancel keeps both, Replace puts it in, and a saved script is replaced unasked (#1285).
    #[test]
    fn use_it_asks_before_it_replaces_unsaved_work() {
        fn frame(app: &mut App, h: &mut crate::testui::Harness, label: &str) {
            let mut view = |ui: &mut egui::Ui| {
                let act = app.script_contents(ui, false);
                app.script_act(act);
            };
            h.frame(vec![], &mut view);
            if !label.is_empty() {
                assert!(h.click_label(label, &mut view), "{label}: {:?}", h.labels());
            }
            h.frame(vec![], &mut view);
        }
        let mut app = app_with_set();
        let mut h = crate::testui::Harness::new(900.0, 700.0);
        app.script.doc.person_edit("-- a long script".into());
        app.script.doc.proposal = Some("print('theirs')".into());
        frame(&mut app, &mut h, "Use It");
        assert_eq!(app.script.doc.text, "-- a long script", "still there");
        assert!(h.painted.iter().any(|t| t.contains("Replace it with the assistant's version?")), "{:?}", h.painted);
        frame(&mut app, &mut h, "Cancel");
        assert_eq!((app.script.doc.text.as_str(), app.script.doc.proposal.is_some(), &app.script.ask), ("-- a long script", true, &None));
        // (dismissed while the question stands: nothing left to ask about)
        let theirs = app.script.doc.proposal.clone();
        frame(&mut app, &mut h, "Use It");
        frame(&mut app, &mut h, "Dismiss");
        assert_eq!((app.script.doc.text.as_str(), &app.script.ask), ("-- a long script", &None));
        app.script.doc.proposal = theirs;
        frame(&mut app, &mut h, "Use It");
        frame(&mut app, &mut h, "Replace");
        assert_eq!((app.script.doc.text.as_str(), app.script.doc.proposal.is_some()), ("print('theirs')", false));
        // a script that is saved is replaced at once
        app.script_put("-- saved", "saved", true);
        app.script.doc.proposal = Some("print('more')".into());
        frame(&mut app, &mut h, "Use It");
        assert_eq!((app.script.doc.text.as_str(), &app.script.ask), ("print('more')", &None));
    }

    /// An assistant's version put beside a script goes when another one is opened - an example, or a
    /// saved one: Use It put it over that one, unasked (#1519).
    #[test]
    fn a_version_put_beside_goes_with_its_script() {
        for asked in [false, true] {
            for example in [false, true] {
                let mut app = app_with_set();
                app.script_put("print('A')", "A", true);
                if asked {
                    app.script.doc.person_edit("print('mine')".into());
                }
                assert_eq!(app.script.doc.assistant_write("print('for A')", None, true), Ok(crate::script::Write::Beside));
                if asked {
                    app.script_act(Act { use_beside: true, ..Default::default() });
                    assert_eq!(app.script.ask, Some(Ask::Beside));
                }
                let there = if example {
                    app.script_act(Act { example: Some(0), ..Default::default() });
                    if asked {
                        app.script_act(Act { answer: Some(true), ..Default::default() });
                    }
                    EXAMPLES[0].1
                } else {
                    app.script_put("print('B')", "B", true);
                    app.script.ask = None;
                    "print('B')"
                };
                let mut h = crate::testui::Harness::new(900.0, 700.0);
                h.frame(vec![], &mut |ui: &mut egui::Ui| {
                    app.script_contents(ui, false);
                });
                assert!(h.find("Use It").is_none(), "nothing left to use: {:?}", h.labels());
                app.script_act(Act { use_beside: true, ..Default::default() });
                assert_eq!((app.script.doc.text.as_str(), &app.script.ask), (there, &None));
            }
        }
    }

    /// A listed script is opened by its real file name, and saved back under it (#1175).
    #[test]
    fn a_listed_script_opens_by_its_real_name() {
        let dir = crate::test_dir::TestDir::new("scripts-1175");
        std::fs::write(dir.join("Fade (2).luau"), "print('two')").unwrap();
        std::fs::write(dir.join("Fade 2.luau"), "print('other')").unwrap();
        for n in saved_in(&dir) {
            read_in(&dir, &n).unwrap_or_else(|e| panic!("{n}: {e}"));
        }
        assert_eq!(read_in(&dir, "Fade (2)").unwrap(), "print('two')");
        assert_eq!(write_in(&dir, "Fade (2)", "print('new')").unwrap(), "Fade (2)");
        assert_eq!(read_in(&dir, "Fade 2").unwrap(), "print('other')", "the other script is untouched");
        for bad in ["../Fade 2", "..", "", "a/b", "C:x"] {
            assert!(read_in(&dir, bad).is_err(), "{bad}");
        }
    }

    /// The error's message is under the pointer on the marked line (#1172), and the mark goes
    /// once the text is another one (#1173).
    #[test]
    fn the_error_shows_on_its_line_until_the_text_changes() {
        let mut app = app_with_set();
        app.script.doc.replace("local a = 1\nlocal b = 2\napp.set_mix{track = 42}\nlocal c = 3\n");
        app.script_start(false, Author::Person).unwrap();
        while app.script.run.is_some() {
            app.script_slice();
        }
        assert_eq!(app.script.marked_error().and_then(|e| e.line), Some(3));
        let mut h = crate::testui::Harness::new(900.0, 700.0);
        let mut row_h = 0.0;
        for _ in 0..3 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| {
                row_h = ui.text_style_height(&egui::TextStyle::Monospace);
                app.script_editor(ui, false);
            });
        }
        let hit = h.rect_of(script_err_id(false)).expect("the hover area");
        // (the third row: two whole rows above it in the editor)
        assert!(hit.top() >= 2.0 * row_h - 0.5 && hit.top() < 3.0 * row_h + 4.0, "on line 3: {hit:?}, rows of {row_h}");
        app.script.doc.person_edit("-- new\nlocal a = 1\nlocal b = 2\napp.set_mix{track = 42}\nlocal c = 3\n".into());
        assert!(app.script.marked_error().is_none(), "line 3 is another line now");
    }

    /// Ctrl+C, Ctrl+X and Ctrl+V reach a text field of any window as clipboard events (#1170).
    #[test]
    fn clipboard_keys_reach_the_window_being_drawn() {
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        let ctx = egui::Context::default();
        let mut got = vec![];
        let input = egui::RawInput { events: vec![key(egui::Key::C), key(egui::Key::X), key(egui::Key::V)], ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            crate::app::clipboard_keys(ui.ctx(), || Some("a\r\nb".into()));
            got = ui.ctx().input(|i| i.events.clone());
        });
        out.textures_delta.clear();
        assert!(got.contains(&egui::Event::Copy) && got.contains(&egui::Event::Cut) && got.contains(&egui::Event::Paste("a\nb".into())), "{got:?}");
        // (and the popped-out windows ask for it: their shell)
        assert!(include_str!("console.rs").contains("crate::app::clipboard_keys(ui.ctx(), crate::app::clipboard_text)"));
    }

    /// The window: Run runs the editor's script and its output shows; the line numbers are
    /// drawn; a failing script marks its line and says what went wrong; Trial Run and Stop are
    /// there to click.
    #[test]
    fn the_window_runs_the_script_and_marks_its_error() {
        let mut app = app_with_set();
        app.prefs.show_script = true;
        let mut h = crate::testui::Harness::new(900.0, 700.0);
        app.script.doc.replace("print('hello from the script')\napp.add_track{name = 'From the window'}\n");
        let mut view = |ui: &mut egui::Ui| {
            let act = app.script_contents(ui, false);
            app.script_act(act);
            app.script_logic(&ui.ctx().clone());
        };
        h.frame(vec![], &mut view);
        assert!(h.find("\u{25B6} Run").is_some() && h.find("Trial Run").is_some() && h.find("\u{25A0} Stop").is_some(), "{:?}", h.labels());
        assert!(h.painted.iter().any(|t| t == "1") && h.painted.iter().any(|t| t == "2"), "line numbers");
        assert!(h.click_label("\u{25B6} Run", &mut view));
        for _ in 0..5 {
            h.frame(vec![], &mut view);
        }
        drop(view);
        assert!(app.song.tracks.iter().any(|t| t.name == "From the window"), "{}", output(&app));
        assert!(output(&app).contains("hello from the script"));
        app.script.doc.replace("local a = 1\napp.set_mix{track = 42}\n");
        let mut view = |ui: &mut egui::Ui| {
            let act = app.script_contents(ui, false);
            app.script_act(act);
            app.script_logic(&ui.ctx().clone());
        };
        assert!(h.click_label("\u{25B6} Run", &mut view));
        for _ in 0..5 {
            h.frame(vec![], &mut view);
        }
        assert!(h.painted.iter().any(|t| t.contains("Line 2") && t.contains("no track 42")), "the error is said: {:?}", h.painted);
        drop(view);
        assert_eq!(app.script.error.as_ref().and_then(|e| e.line), Some(2));
    }

    /// Saved scripts: saved under a plain name, listed, and opened again; a name can't leave
    /// the Scripts folder.
    #[test]
    fn saved_scripts_come_back() {
        let dir = crate::test_dir::TestDir::new("scripts-saved");
        let n = write_in(&dir, "../Fade them!", "print(1)").unwrap();
        assert_eq!(n, "Fade them");
        assert!(dir.join("Fade them.luau").is_file(), "inside the folder");
        assert_eq!(saved_in(&dir), ["Fade them"]);
        assert_eq!(read_in(&dir, "Fade them").unwrap(), "print(1)");
        assert!(write_in(&dir, "../..", "x").is_err());
        assert!(read_in(&dir, "nothing").is_err());
    }
}
