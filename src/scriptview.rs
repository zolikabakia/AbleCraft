// ROUND-1-ONLY: the Script window (round 2, src/scripteditor.rs) uses what is unused here yet
#![allow(dead_code)]
//! The Script window (View > Script, #1045): one script the person and AI assistants write and
//! run together, in Luau (the engine and the shared text are `src/script.rs`).
//!
//! Running: the script works on a copy of the open Set. AbleCraft's own actions are its tools -
//! the MCP tools (`src/mcp.rs`) by the same names and settings, and the menu commands through
//! `app.command` - so nothing is written twice. When it ends, its copy becomes the Set as one
//! undo step; an error or Stop throws the copy away, so the Set stays as it was, and a Trial Run
//! always throws it away and lists what would have changed. The engine (the audio thread) gets
//! the Set only then, once. Playing, stopping and launching wait until the script has ended (they
//! aren't undoable); files, the network and programs are out of reach.
//!
//! The run goes on a slice each frame, so the window stays usable and Stop can be clicked. If the
//! person edits the Set while a script runs, the script's result is not applied (it would land
//! over their edit): they run it again.
//!
//! Writing: the person types into the editor, assistants write over MCP (`script_write`); each
//! line remembers who wrote it, and an assistant's write lands only when the person changed
//! nothing since it read the text - else it gets their text back to read first, or puts its
//! version beside theirs.

use crate::app::App;
use crate::script::{Author, Doc, Engine, Limits, ScriptError, Step, Write};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// A frame's share of time for a running script.
const SLICE: Duration = Duration::from_millis(12);

/// The actions a script calls as `app.<name>{...}`: AbleCraft's MCP tools, without the ones that
/// open, save or export files, replace the Set or undo (a run is one undo step of its own).
pub const SCRIPT_TOOLS: &[&str] = &[
    "set_info", "list_sounds", "live_state", "list_commands", "select", "run_command", "transport", "launch", "set_tempo_key", "add_track", "add_device", "set_device_control", "reset_device", "map_modulator", "add_clip", "set_clip_notes", "set_clip", "set_mix",
];

/// script_write's description: how scripts are written, for assistants.
pub const WRITE_HELP: &str = "Write the script in AbleCraft's Script window (Luau, Lua's sandboxed version). The person sees it as you write and can change it; give the version script_read gave you - if the person typed since, nothing is overwritten and you get their text to read first (or send mode \"beside\" to show yours next to theirs). \
In a script, app.<tool>{...} calls AbleCraft's tools by the same names and settings as these MCP tools: app.set_info() (or app.info()) returns the Set as a table (tracks from 0, each with its devices and clips; arrangement_clips with clip, bar, bars, audio, fade_in, fade_out, gain_db, pan; beats_per_bar), app.add_track{...}, app.add_clip{...}, app.set_clip{...}, app.set_mix{...}, app.set_clip_notes{...}, app.select{...}; app.command(id) runs a menu action (list_commands). An edit returns what it did; a refused call raises an error. print(...) writes to the output. \
A run edits a copy of the Set: it becomes one undo step when the script ends, and an error or Stop leaves the Set as it was; playing and launching happen after it ends. No files, network or programs. Example: for _, t in ipairs(app.info().tracks) do app.set_mix{track = t.track, pan = 0} end";

/// Built-in examples (the Saved menu).
pub const EXAMPLES: &[(&str, &str)] = &[
    ("Fade short audio clips and spread them", FADE_AND_SPREAD),
    ("List the tracks and their clips", LIST_TRACKS),
];

/// The example the request named: every audio clip shorter than one bar gets short fades, and
/// they are spread from left to right across the stereo field.
pub const FADE_AND_SPREAD: &str = r#"-- Fade every audio clip shorter than one bar (in the Arrangement)
-- and spread them across the stereo field, from left to right.
local info = app.info()
local short = {}
for _, t in ipairs(info.tracks) do
  for _, c in ipairs(t.arrangement_clips) do
    if c.audio and c.bars < 1 then
      table.insert(short, {track = t.track, clip = c.clip, beats = c.bars * info.beats_per_bar})
    end
  end
end
for i, c in ipairs(short) do
  -- -1 is hard left, 1 hard right; a single clip stays in the middle
  local pan = 0
  if #short > 1 then pan = -1 + 2 * (i - 1) / (#short - 1) end
  local fade = math.min(0.25, c.beats / 4)
  app.set_clip{track = c.track, clip = c.clip, fade_in = fade, fade_out = fade, pan = pan}
end
print(("Faded and spread %d clips"):format(#short))
"#;

const LIST_TRACKS: &str = r#"-- Print every track with its clips (changes nothing)
local info = app.info()
print(("%d tracks at %g BPM"):format(#info.tracks, info.tempo))
for _, t in ipairs(info.tracks) do
  print(("%d  %s (%s): %d Session clips, %d Arrangement clips"):format(t.track, t.name, t.kind, #t.session_clips, #t.arrangement_clips))
end
"#;

/// A trial run is asked for (`mode: "trial"`).
pub fn is_trial(args: &Value) -> bool {
    args.get("mode").and_then(Value::as_str).is_some_and(|m| m.trim().eq_ignore_ascii_case("trial"))
}

/// What a line of the output is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OutKind {
    Info,
    Print,
    Change,
    Error,
}

#[derive(Clone, Debug)]
pub struct OutLine {
    pub kind: OutKind,
    pub text: String,
}

/// The window's state, kept by the App.
#[derive(Default)]
pub struct ScriptState {
    pub doc: Doc,
    pub output: Vec<OutLine>,
    /// Output lines past the most kept.
    pub(crate) output_dropped: usize,
    pub run: Option<Box<ScriptRun>>,
    /// The last run's error (its line is marked in the editor).
    pub error: Option<ScriptError>,
    /// The last run's outcome, in a sentence.
    pub result: Option<String>,
    /// The saved script's name (the Save field).
    pub name: String,
    /// The text the person was shown in the Allow window for an assistant's run: it runs only
    /// as shown.
    pub asked: Option<String>,
    /// A run is being started or answered inside an MCP call (that call counts its edits).
    in_mcp: bool,
    /// A note under the toolbar (saved, could not open...).
    pub(crate) note: Option<String>,
}

/// The selection and view a script's commands act on, on its copy of the Set.
struct Ctx {
    sel: crate::selkeep::Selection,
    view: crate::app::View,
    clipboard: Option<crate::app::Clipboard>,
    arr_sel: Option<(f64, f64, usize, usize)>,
    sel_scene: Option<(usize, crate::model::TrackRef)>,
    sel_locator: Option<usize>,
    route_snapshot: Option<Vec<(u64, String)>>,
}

/// A run going on.
pub struct ScriptRun {
    engine: Engine,
    trial: bool,
    by: Author,
    /// The copy of the Set the script edits, in the MCP tools' own holder.
    studio: crate::mcp::Studio,
    ctx: Ctx,
    /// What waits until the script has ended: playing, stopping, launching, view commands.
    later: Vec<(String, Value)>,
    /// What each edit said it did.
    changes: Vec<String>,
    /// The Set's edit count when it started: a change of the person's since means its result
    /// isn't applied.
    start_gen: u64,
    answer: Option<Result<Value, String>>,
    started: Instant,
}

impl ScriptRun {
    /// What the window says while it runs.
    pub fn status(&self) -> String {
        format!("{}: {:.1} s", if self.trial { "Trial run going" } else { "Running" }, self.engine.used().as_secs_f64())
    }
}

impl App {
    /// Adds a line to the output (the most kept: `script::MAX_OUTPUT`).
    pub(crate) fn script_out(&mut self, kind: OutKind, text: impl Into<String>) {
        if self.script.output.len() >= crate::script::MAX_OUTPUT {
            self.script.output_dropped += 1;
            return;
        }
        self.script.output.push(OutLine { kind, text: text.into() });
    }

    /// Starts the script in the editor: `trial` lists what it would change and changes nothing.
    /// `by`: who ran it (the person, or an assistant over MCP).
    pub fn script_start(&mut self, trial: bool, by: Author) -> Result<(), String> {
        if self.script.run.is_some() {
            return Err("a script is running: wait for it, or Stop it".into());
        }
        if !trial && self.person_busy() {
            return Err("the person is in the middle of a change (a drag): run it when that is done".into());
        }
        // a change still waiting to be kept becomes its own step first, so the script's step is
        // its own and starts from the Set as it is
        if self.change_pending() && !self.edit_drag_active() {
            self.settle_edits();
            self.commit_now();
        }
        self.script.output.clear();
        self.script.output_dropped = 0;
        self.script.error = None;
        self.script.result = None;
        let code = self.script.doc.text.clone();
        let engine = match Engine::new(&code, SCRIPT_TOOLS, Limits::default()) {
            Ok(e) => e,
            Err(e) => {
                let said = error_text(&e);
                self.script_out(OutKind::Error, said.clone());
                self.script.result = Some(format!("Not run: {said}"));
                self.script.error = Some(e);
                return Err(said);
            }
        };
        let mut studio = crate::mcp::Studio::live(PathBuf::new());
        studio.song = self.song.clone();
        let ctx = Ctx {
            sel: self.sel.clone(),
            view: self.view,
            clipboard: self.clipboard.clone(),
            arr_sel: self.arr_sel,
            sel_scene: self.sel_scene,
            sel_locator: self.sel_locator,
            route_snapshot: Some(crate::model::route_tags(&self.song)),
        };
        let who = if by == Author::Assistant { " (run by an AI assistant)" } else { "" };
        self.script_out(OutKind::Info, if trial { format!("Trial run{who}: nothing will change.") } else { format!("Running{who}...") });
        self.script.run = Some(Box::new(ScriptRun { engine, trial, by, studio, ctx, later: vec![], changes: vec![], start_gen: self.edit_gen, answer: None, started: Instant::now() }));
        Ok(())
    }

    /// Stop: the run ends now and changes nothing.
    pub fn script_stop(&mut self) {
        if let Some(run) = self.script.run.take() {
            run.engine.stop();
            self.script_finish(run, Err(ScriptError { message: "Stopped.".into(), line: None }));
        }
    }

    /// Each frame (in `logic`, also while minimized): the running script's next slice.
    pub fn script_logic(&mut self, ctx: &egui::Context) {
        if self.script.run.is_some() {
            self.script_slice();
            ctx.request_repaint();
        }
    }

    /// Runs the script for at most a slice: its calls are answered as they come.
    pub(crate) fn script_slice(&mut self) {
        let Some(mut run) = self.script.run.take() else { return };
        let t0 = Instant::now();
        loop {
            let left = SLICE.saturating_sub(t0.elapsed()).max(Duration::from_millis(1));
            let answer = run.answer.take();
            let step = run.engine.resume(answer, left);
            self.script_prints(&run);
            match step {
                Step::Call { name, args } => {
                    let c0 = Instant::now();
                    let r = self.script_call(&mut run, &name, &args);
                    run.engine.charge(c0.elapsed());
                    run.answer = Some(r);
                    if t0.elapsed() >= SLICE {
                        break;
                    }
                }
                Step::Paused => break,
                Step::Done => return self.script_finish(run, Ok(())),
                Step::Failed(e) => return self.script_finish(run, Err(e)),
            }
        }
        self.script.run = Some(run);
    }

    fn script_prints(&mut self, run: &ScriptRun) {
        let (lines, dropped) = run.engine.take_prints();
        for l in lines {
            self.script_out(OutKind::Print, l);
        }
        self.script.output_dropped += dropped;
    }

    /// One action a script asked for, on its copy of the Set: what it gives back, or why not.
    fn script_call(&mut self, run: &mut ScriptRun, name: &str, args: &Value) -> Result<Value, String> {
        if !SCRIPT_TOOLS.contains(&name) {
            return Err(match name {
                "undo" => "a script's edits are one undo step: undo the whole run with Ctrl+Z after it".to_string(),
                "new_set" | "load_demo" | "open_set" | "save_set" | "export_audio" | "save_project" => format!("app.{name}: scripts edit the open Set; they don't open, save or export files, or replace the Set"),
                _ => format!("there is no app.{name} (the actions are app.{})", SCRIPT_TOOLS.join(", app.")),
            });
        }
        match name {
            // what the script reads is its copy, with its own edits in it
            "set_info" => Ok(run.studio.info()),
            "list_sounds" => run.studio.run(name, args).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())),
            // (playing now, and the actions: the app's own)
            "live_state" | "list_commands" => self.mcp_live_tool(name, args).unwrap_or_else(|| Err(format!("app.{name} isn't available"))),
            "select" => self.with_script_ctx(run, |app| app.mcp_live_tool("select", args).unwrap_or_else(|| Err("select isn't available".into()))),
            "transport" => {
                // (checked as the tool checks it; done when the script has ended)
                let mut probe = crate::mcp::Studio::live(PathBuf::new());
                let said = probe.run("transport", args)?;
                run.later.push((name.into(), args.clone()));
                Ok(Value::String(format!("Will be {} when the script has ended.", said.trim_end_matches('.'))))
            }
            "launch" => {
                let action = args.get("action").and_then(Value::as_str).unwrap_or("").trim().to_ascii_lowercase();
                if !matches!(action.as_str(), "clip" | "scene" | "stop_track" | "stop_all") {
                    return Err("action is clip, scene, stop_track or stop_all".into());
                }
                run.later.push((name.into(), args.clone()));
                Ok(Value::String(format!("Will {action} when the script has ended.")))
            }
            "run_command" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                let label = crate::commands::COMMANDS.iter().find(|c| c.id == id).map(|c| c.label).unwrap_or("");
                match crate::mcp_live::command_level(&id) {
                    None if label.is_empty() => Err(format!("there is no action {id:?} (app.list_commands() lists them)")),
                    None => Err(format!("{id} needs the person (a dialog, a file picker or typing), quits, or changes their setup: scripts can't run it")),
                    Some(3) => Err(format!("{id} writes files: scripts can't run it")),
                    Some(_) if matches!(id.as_str(), "edit.undo" | "edit.redo") => Err("a script's edits are one undo step: undo the whole run with Ctrl+Z after it".into()),
                    // an edit: on the script's copy, with its selection
                    Some(2) => {
                        let r = self.with_script_ctx(run, |app| {
                            let dialogs = app.any_dialog_open();
                            let r = app.mcp_live_tool("run_command", args).unwrap_or_else(|| Err("run_command isn't available".into()));
                            if !dialogs && app.any_dialog_open() {
                                app.close_dialogs_opened_by_script();
                                return Err(format!("{id} opened a window that waits for the person: scripts can't run it"));
                            }
                            r
                        });
                        if r.is_ok() {
                            run.changes.push(format!("Ran {label} ({id})."));
                        }
                        r
                    }
                    // playing, the views: after the script has ended
                    Some(_) => {
                        run.later.push((name.into(), args.clone()));
                        Ok(Value::String(format!("Will run {label} ({id}) when the script has ended.")))
                    }
                }
            }
            // the edits: the MCP tools' own code, on the copy
            _ => {
                let r = run.studio.run(name, args);
                // (no undo inside a run: the whole run is one step)
                run.studio.undo.clear();
                if let Ok(t) = &r {
                    run.changes.push(t.clone());
                }
                r.map(Value::String)
            }
        }
    }

    /// Runs `f` with the script's copy of the Set, selection and view in the App's place, so a
    /// command acts on them as it would on the person's; the repairs every edit gets are made,
    /// and everything of the person's is put back. The engine is never handed the copy.
    fn with_script_ctx<R>(&mut self, run: &mut ScriptRun, f: impl FnOnce(&mut App) -> R) -> R {
        fn swap(app: &mut App, run: &mut ScriptRun) {
            std::mem::swap(&mut app.song, &mut run.studio.song);
            std::mem::swap(&mut app.sel, &mut run.ctx.sel);
            std::mem::swap(&mut app.view, &mut run.ctx.view);
            std::mem::swap(&mut app.clipboard, &mut run.ctx.clipboard);
            std::mem::swap(&mut app.arr_sel, &mut run.ctx.arr_sel);
            std::mem::swap(&mut app.sel_scene, &mut run.ctx.sel_scene);
            std::mem::swap(&mut app.sel_locator, &mut run.ctx.sel_locator);
            std::mem::swap(&mut app.route_snapshot, &mut run.ctx.route_snapshot);
        }
        let kept = (self.dirty, self.changes, self.layout_dirty, self.outside_edit, self.edit_gen, self.modified, self.status.clone());
        let syncs = self.engine.syncs();
        swap(self, run);
        self.dirty = false;
        let r = f(self);
        if self.dirty {
            // (the full check: whatever a script does comes from outside)
            self.outside_edit = true;
            self.repair_edit();
        }
        swap(self, run);
        (self.dirty, self.changes, self.layout_dirty, self.outside_edit, self.edit_gen, self.modified, self.status) = kept;
        // (no command a script runs hands the Set on; should one, the engine has the person's
        // Set back at once)
        if self.engine.syncs() != syncs {
            self.engine.sync_song(&self.song);
        }
        r
    }

    /// The run ended (`end`): applied as one undo step, listed (a trial), or thrown away (an
    /// error or Stop).
    fn script_finish(&mut self, mut run: Box<ScriptRun>, end: Result<(), ScriptError>) {
        self.script_prints(&run);
        let secs = run.started.elapsed().as_secs_f64();
        let n = run.changes.len();
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        if let Err(e) = end {
            let said = error_text(&e);
            self.script_out(OutKind::Error, said.clone());
            self.script_out(OutKind::Info, "Nothing was changed: the Set is as it was before the script.");
            self.script.result = Some(if e.message == "Stopped." { "Stopped: nothing was changed.".to_string() } else { format!("Failed: {said} Nothing was changed.") });
            self.script.error = Some(e);
            return;
        }
        if run.trial {
            self.script_out(OutKind::Info, if n == 0 { "It would change nothing in the Set.".to_string() } else { format!("It would make {n} change{}:", plural(n)) });
            for c in std::mem::take(&mut run.changes) {
                self.script_out(OutKind::Change, c);
            }
            for (name, args) in &run.later {
                self.script_out(OutKind::Change, format!("Then: {}", later_words(name, args)));
            }
            self.script_out(OutKind::Info, format!("Trial run done in {secs:.2} s: nothing was changed."));
            self.script.result = Some(format!("Trial run: {n} change{} listed, nothing changed.", plural(n)));
            return;
        }
        // the person edited the Set while it ran: theirs stays, the script's isn't applied
        if self.edit_gen != run.start_gen || self.change_pending() {
            let why = "The Set changed while the script ran, so its changes were not applied (they would have landed over that change). Run it again.";
            self.script_out(OutKind::Error, why);
            self.script.result = Some(why.into());
            return;
        }
        if n > 0 {
            let gen0 = self.edit_gen;
            self.song = std::mem::replace(&mut run.studio.song, crate::model::Song::empty());
            self.sel = run.ctx.sel.clone();
            self.view = run.ctx.view;
            self.arr_sel = run.ctx.arr_sel;
            self.sel_scene = run.ctx.sel_scene;
            self.sel_locator = run.ctx.sel_locator;
            // (the person's clipboard stays theirs; the routes are followed from the Set before
            // the script to the one after it)
            self.outside_edit = true;
            self.changed();
            self.settle_edits();
            self.commit_now();
            let title = if self.script.name.trim().is_empty() { "Script".to_string() } else { format!("Script: {}", self.script.name.trim()) };
            self.name_last_step(title);
            self.validate_selection();
            // (an assistant's run that ended after its MCP call: its step is the assistant's, so
            // an assistant waiting for the person isn't woken by it)
            if run.by == Author::Assistant && !self.script.in_mcp {
                self.mcp_count_own_edits(self.edit_gen.wrapping_sub(gen0));
            }
            for c in std::mem::take(&mut run.changes) {
                self.script_out(OutKind::Change, c);
            }
        }
        for (name, args) in std::mem::take(&mut run.later) {
            let r = match name.as_str() {
                "transport" => {
                    let mut probe = crate::mcp::Studio::live(PathBuf::new());
                    probe.run("transport", &args).inspect(|_| {
                        if let Some((play, bar)) = probe.transport.take() {
                            self.apply_transport(play, bar);
                        }
                    })
                }
                _ => self.mcp_live_tool(&name, &args).unwrap_or_else(|| Err(format!("{name} isn't available"))).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())),
            };
            match r {
                Ok(t) => self.script_out(OutKind::Change, t),
                Err(e) => self.script_out(OutKind::Error, format!("{}: {e}", later_words(&name, &args))),
            }
        }
        let undo = if n > 0 { format!(" One undo step ({}) takes it all back.", crate::commands::keys("edit.undo")) } else { String::new() };
        self.script_out(OutKind::Info, format!("Done in {secs:.2} s: {n} change{}.{undo}", plural(n)));
        self.script.result = Some(format!("Done: {n} change{}.{undo}", plural(n)));
    }

    /// The script tools over MCP (src/mcp_live.rs routes them here).
    pub(crate) fn script_mcp(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        match name {
            "script_read" => {
                let d = &self.script.doc;
                let lines: Vec<Value> = (0..d.text.split('\n').count()).map(|i| d.authors.get(i).copied().flatten().map(|a| json!(a.word())).unwrap_or(Value::Null)).collect();
                Ok(json!({
                    "text": d.text,
                    "version": d.version,
                    "line_authors": lines,
                    "running": self.script.run.is_some(),
                    "name": self.script.name,
                    "beside": d.proposal,
                }))
            }
            "script_write" => {
                let code = args.get("code").and_then(Value::as_str).ok_or("give the whole script as code")?;
                let read = args.get("version").and_then(Value::as_u64);
                let beside = args.get("mode").and_then(Value::as_str).is_some_and(|m| m.trim().eq_ignore_ascii_case("beside"));
                let w = self.script.doc.assistant_write(code, read, beside)?;
                // (the person sees it: the window comes up)
                if !self.prefs.show_script {
                    self.prefs.show_script = true;
                    self.prefs_dirty = true;
                }
                match w {
                    Write::Done { version } => Ok(json!({"written": true, "version": version})),
                    Write::Beside => Ok(json!({"beside": true, "said": "Shown beside the person's script: they choose whether to use it."})),
                    Write::Conflict { version, text } => Err(format!(
                        "The person changed the script since the version you read{}, so nothing was overwritten. It is at version {version} now; read it and write again with that version, or send mode \"beside\" to show yours next to theirs.\n\nThe script as it is now:\n{text}",
                        read.map(|v| format!(" ({v})")).unwrap_or_default()
                    )),
                }
            }
            "script_run" => {
                let trial = is_trial(args);
                // the person allowed it from the Allow window, which showed the script: it runs
                // only as shown
                let asked = self.script.asked.take();
                if !trial && self.mcp_person_allowed() && asked.as_deref() != Some(self.script.doc.text.as_str()) {
                    return Err("the script changed after the person was asked, so it wasn't run: send script_run again to ask about it as it is now".into());
                }
                self.script.in_mcp = true;
                let r = self.script_start(trial, Author::Assistant);
                if r.is_ok() {
                    // (most scripts end within their first slice: answered with their outcome)
                    self.script_slice();
                }
                self.script.in_mcp = false;
                r?;
                Ok(self.script_output_value())
            }
            "script_output" => Ok(self.script_output_value()),
            _ => Err(format!("no tool called {name}")),
        }
    }

    /// The Allow window's view of a script an assistant wants to run: the whole text, which is
    /// what it will run.
    pub(crate) fn script_asked(&mut self) -> String {
        let text = self.script.doc.text.clone();
        self.script.asked = Some(text.clone());
        format!("\n\nThe script (in the Script window), which runs as shown here; its edits are one undo step:\n\n{text}")
    }

    fn script_output_value(&self) -> Value {
        let s = &self.script;
        let from = s.output.len().saturating_sub(200);
        json!({
            "running": s.run.is_some(),
            "result": s.result,
            "error": s.error.as_ref().map(|e| json!({"message": e.message, "line": e.line})),
            "output": s.output[from..].iter().map(|l| format!("{}{}", match l.kind { OutKind::Error => "error: ", OutKind::Change => "change: ", OutKind::Print => "", OutKind::Info => "- " }, l.text)).collect::<Vec<_>>(),
            "lines_not_kept": s.output_dropped + from,
        })
    }

    /// A question or Rename a command opened on a script's copy: shut again (it would act on the
    /// person's Set by the copy's numbers).
    pub(crate) fn close_dialogs_opened_by_script(&mut self) {
        self.pending = None;
        self.renaming = None;
        self.renaming_gen = None;
    }

}

/// An error for the output: "Line 12: what".
fn error_text(e: &ScriptError) -> String {
    match e.line {
        Some(l) => format!("Line {l}: {}", e.message),
        None => e.message.clone(),
    }
}

/// What a waiting action will do, in words.
fn later_words(name: &str, args: &Value) -> String {
    match name {
        "run_command" => {
            let id = args.get("id").and_then(Value::as_str).unwrap_or("?");
            let label = crate::commands::COMMANDS.iter().find(|c| c.id == id).map(|c| c.label).unwrap_or(id);
            format!("run {label} ({id})")
        }
        "transport" => format!("transport {args}"),
        "launch" => format!("launch {args}"),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ArrClip, AudioRef, Clip, Song, TrackKind};

    /// The Set as text, to compare whole.
    fn shot(s: &Song) -> String {
        serde_json::to_string(s).unwrap_or_default()
    }

    /// An app with a small Set of two MIDI tracks, its first state kept as a step.
    fn app_with_set() -> App {
        let mut app = App::for_tests();
        app.mcp.ctx = Some(egui::Context::default());
        app.song = Song::empty();
        app.song.add_track(TrackKind::Midi, 0);
        app.song.add_track(TrackKind::Midi, 1);
        app.song.fix();
        app.changed();
        app.finish_edit();
        app
    }

    /// The script in the editor run to its end, slice by slice as the frames run it.
    fn run(app: &mut App, code: &str, trial: bool) {
        app.script.doc.replace(code);
        app.script_start(trial, Author::Person).expect("it starts");
        finish(app);
    }

    fn finish(app: &mut App) {
        for _ in 0..100_000 {
            if app.script.run.is_none() {
                return;
            }
            app.script_slice();
        }
        panic!("the script never ended");
    }

    fn output(app: &App) -> String {
        app.script.output.iter().map(|l| format!("{:?}: {}\n", l.kind, l.text)).collect()
    }

    /// A script's edits - tool calls and a menu command - are one undo step: one Undo puts the
    /// whole Set back as it was, and one Redo brings the script's result back.
    #[test]
    fn a_scripts_edits_undo_in_one_step() {
        let mut app = app_with_set();
        let before = shot(&app.song);
        let steps = app.undo_steps().0;
        run(&mut app, "app.set_tempo_key{tempo = 97}\nfor i = 1, 3 do app.add_track{name = 'Added ' .. i} end\napp.set_mix{track = 0, pan = -0.5}\napp.select{track = 0}\napp.command('create.midi_track')\n", false);
        assert!(app.script.error.is_none(), "{}", output(&app));
        assert_eq!(app.song.tracks.len(), 6, "{}", output(&app));
        assert_eq!(app.song.tempo, 97.0);
        assert_eq!(app.undo_steps().0, steps + 1, "one undo step");
        assert_eq!(app.last_change(), Some("Script"));
        let after = shot(&app.song);
        app.undo();
        assert_eq!(shot(&app.song), before, "one Undo takes it all back");
        app.redo();
        assert_eq!(shot(&app.song), after);
    }

    /// An error halfway leaves the Set as it was: no step, nothing changed, the error's line
    /// marked; a refused action is such an error too.
    #[test]
    fn an_error_halfway_leaves_the_set_as_it_was() {
        let mut app = app_with_set();
        let before = shot(&app.song);
        let steps = app.undo_steps().0;
        run(&mut app, "app.add_track{name = 'One'}\napp.set_tempo_key{tempo = 80}\napp.set_mix{track = 99, pan = 1}\napp.add_track{name = 'Never'}\n", false);
        assert_eq!(shot(&app.song), before, "the Set is as it was");
        assert_eq!(app.undo_steps().0, steps, "no undo step");
        let err = app.script.error.clone().expect("the error");
        assert_eq!(err.line, Some(3), "{err:?}");
        assert!(err.message.contains("no track 99"), "{err:?}");
        assert!(output(&app).contains("Nothing was changed"), "{}", output(&app));
        // a script's own error (not an action's) the same
        run(&mut app, "app.add_track{name = 'One'}\nlocal x = nil\nprint(x.y)\n", false);
        assert_eq!(shot(&app.song), before);
        assert_eq!(app.script.error.as_ref().and_then(|e| e.line), Some(3));
    }

    /// A trial run lists what would change and changes nothing: the Set, the history and the
    /// engine stay as they were; what would play afterwards is listed, not played.
    #[test]
    fn a_trial_run_changes_nothing() {
        let mut app = app_with_set();
        let before = shot(&app.song);
        let (steps, syncs, gen0) = (app.undo_steps().0, app.engine.syncs(), app.edit_gen);
        run(&mut app, "app.add_track{name = 'Bass', sound = 'Sub Bass'}\napp.set_mix{track = 1, volume_db = -6}\napp.command('create.scene')\napp.transport{action = 'play'}\n", true);
        assert!(app.script.error.is_none(), "{}", output(&app));
        assert_eq!(shot(&app.song), before);
        assert_eq!((app.undo_steps().0, app.engine.syncs(), app.edit_gen), (steps, syncs, gen0));
        assert!(!app.engine.lock().playing, "nothing played");
        let out = output(&app);
        assert!(out.contains("It would make 3 changes") && out.contains("Added track 2 (Bass)") && out.contains("Insert Scene") && out.contains("Then: transport"), "{out}");
        assert!(out.contains("nothing was changed"), "{out}");
    }

    /// The example the request named: every audio clip shorter than one bar gets fades and the
    /// clips are spread across the stereo field, left to right; longer clips and MIDI clips stay
    /// as they were; one undo step.
    #[test]
    fn the_example_fades_short_audio_clips_and_spreads_them() {
        let mut app = App::for_tests();
        app.song = Song::empty();
        let bar = app.song.bar_len();
        let audio = |name: &str, len: f64| {
            let mut c = Clip::midi(name, [0, 0, 0], len);
            c.audio = Some(AudioRef { path: format!("{name}.wav"), data: None });
            c
        };
        let (a, b, m) = (app.song.add_track(TrackKind::Audio, 0), app.song.add_track(TrackKind::Audio, 1), app.song.add_track(TrackKind::Midi, 2));
        app.song.tracks[a].arrangement = vec![ArrClip::new(0.0, bar * 0.5, audio("hit", bar * 0.5)), ArrClip::new(bar, bar * 2.0, audio("loop", bar * 2.0))];
        app.song.tracks[b].arrangement = vec![ArrClip::new(0.0, bar * 0.25, audio("tick", bar * 0.25)), ArrClip::new(bar * 2.0, bar * 0.75, audio("snap", bar * 0.75))];
        app.song.tracks[m].arrangement = vec![ArrClip::new(0.0, bar * 0.5, Clip::midi("notes", [0, 0, 0], bar * 0.5))];
        app.song.fix();
        app.changed();
        app.finish_edit();
        let steps = app.undo_steps().0;
        let before = shot(&app.song);
        run(&mut app, FADE_AND_SPREAD, false);
        assert!(app.script.error.is_none(), "{}", output(&app));
        assert!(output(&app).contains("Faded and spread 3 clips"), "{}", output(&app));
        let pan_of = |c: &Clip| c.envelopes.iter().find(|l| l.target == crate::model::AutoTarget::Pan).map(|l| l.points[0].value * 2.0 - 1.0);
        let find = |name: &str| app.song.tracks.iter().flat_map(|t| t.arrangement.iter()).find(|x| x.clip.name == name).expect(name).clone();
        // the three short audio clips, in order: hard left, middle, hard right; faded
        for (name, pan) in [("hit", -1.0), ("tick", 0.0), ("snap", 1.0)] {
            let x = find(name);
            assert!(x.fade_in > 0.0 && x.fade_out > 0.0 && x.fade_in + x.fade_out <= x.len + 1e-9, "{name}: {} {}", x.fade_in, x.fade_out);
            assert!((pan_of(&x.clip).expect("a pan") - pan).abs() < 1e-6, "{name}");
        }
        // the long one and the MIDI clip are as they were
        for name in ["loop", "notes"] {
            let x = find(name);
            assert_eq!((x.fade_in, x.fade_out, pan_of(&x.clip)), (0.0, 0.0, None), "{name}");
        }
        assert_eq!(app.undo_steps().0, steps + 1);
        app.undo();
        assert_eq!(shot(&app.song), before);
    }

    /// The audio engine never sees the script's working copy: nothing is handed to it while
    /// the script runs (commands included), and the result is handed over once, at the end.
    #[test]
    fn the_engine_gets_the_result_once() {
        let mut app = app_with_set();
        app.script.doc.replace("for i = 1, 5 do app.add_track{name = 'T' .. i} end\napp.select{track = 0}\napp.command('edit.duplicate')\nlocal n = 0\nfor i = 1, 2e7 do n += 1 end\napp.set_tempo_key{tempo = 101}\n");
        let syncs = app.engine.syncs();
        app.script_start(false, Author::Person).unwrap();
        let mut slices = 0;
        while app.script.run.is_some() {
            app.script_slice();
            slices += 1;
            if app.script.run.is_some() {
                assert_eq!(app.engine.syncs(), syncs, "nothing reaches the engine during the run");
            }
        }
        assert!(app.script.error.is_none(), "{}", output(&app));
        assert!(slices > 1, "it ran over several slices");
        assert!(app.engine.syncs() > syncs, "the result reached the engine");
        assert!(app.engine.syncs() <= syncs + 2, "once (and a repair at most)");
        assert_eq!(app.song.tempo, 101.0);
    }

    /// An endless loop doesn't hold the window: each slice gives it back quickly, the Set stays
    /// as it was, and Stop ends the run at once with nothing changed.
    #[test]
    fn an_endless_loop_keeps_the_window_usable_and_stop_ends_it() {
        let mut app = app_with_set();
        let before = shot(&app.song);
        app.script.doc.replace("app.add_track{name = 'X'}\nwhile true do end\n");
        app.script_start(false, Author::Person).unwrap();
        for _ in 0..5 {
            let t0 = Instant::now();
            app.script_slice();
            assert!(t0.elapsed() < Duration::from_millis(250), "a slice gives the window back: {:?}", t0.elapsed());
            assert!(app.script.run.is_some(), "still running");
        }
        app.script_stop();
        assert!(app.script.run.is_none());
        assert_eq!(shot(&app.song), before);
        assert!(output(&app).contains("Stopped."), "{}", output(&app));
    }

    /// The person edits the Set while a script runs: their edit stays, and the script's result
    /// is not applied over it.
    #[test]
    fn the_persons_edit_during_a_run_is_kept() {
        let mut app = app_with_set();
        app.script.doc.replace("local n = 0\nfor i = 1, 3e7 do n += 1 end\napp.set_tempo_key{tempo = 99}\n");
        app.script_start(false, Author::Person).unwrap();
        app.script_slice();
        assert!(app.script.run.is_some(), "still running after a slice");
        app.song.tempo = 150.0;
        app.changed();
        app.finish_edit();
        finish(&mut app);
        assert_eq!(app.song.tempo, 150.0, "the person's edit stays");
        assert!(output(&app).contains("not applied"), "{}", output(&app));
    }

    /// Through `app`, files, the person's setup and undo are out of reach too: saving,
    /// exporting, opening, File menu commands and Undo are refused (and nothing changes).
    #[test]
    fn files_and_programs_are_out_of_reach_through_app() {
        let mut app = app_with_set();
        let before = shot(&app.song);
        for (code, said) in [
            ("app.call('save_set', {file = 'x'})", "don't open, save or export"),
            ("app.call('export_audio', {file = 'x.wav'})", "don't open, save or export"),
            ("app.call('open_set', {path = 'x.ablecraft'})", "don't open, save or export"),
            ("app.command('file.save')", "writes files"),
            ("app.command('file.open')", "needs the person"),
            ("app.command('edit.freeze_track')", "writes files"),
            ("app.command('options.audio_engine')", "needs the person"),
            ("app.command('edit.undo')", "one undo step"),
            ("app.call('undo', {})", "one undo step"),
            ("app.call('no_such_tool', {})", "there is no app.no_such_tool"),
        ] {
            run(&mut app, code, false);
            let e = app.script.error.clone().unwrap_or_else(|| panic!("{code}: refused"));
            assert!(e.message.contains(said), "{code}: {e:?}");
            assert_eq!(shot(&app.song), before, "{code}");
        }
        // (where save_set and export_audio would have written)
        let mcp = crate::prefs::app_dir().join("MCP");
        assert!(!mcp.join("x.ablecraft").exists() && !mcp.join("x.wav").exists());
    }

    /// An assistant's script follows its permission level: at Read only it can't run one (a
    /// trial it can); at Edit with "Ask me" the run waits for Allow, whose window shows the whole
    /// script, and a script changed after asking isn't run; allowed, it runs as one step.
    #[test]
    fn an_assistants_script_follows_the_permission_level() {
        use crate::mcp_live::McpRequest;
        let mut app = app_with_set();
        let call = |app: &mut App, name: &str, args: Value| {
            let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})).unwrap_or(Value::Null);
            (r["result"]["isError"].as_bool().unwrap_or(false), r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string())
        };
        let tracks = app.song.tracks.len();
        app.prefs.mcp_level = 0;
        app.prefs.mcp_confirm = false;
        let (err, _) = call(&mut app, "script_write", json!({"code": "app.add_track{name = 'AI'}", "version": 0}));
        assert!(err, "writing needs Edit");
        app.script.doc.replace("app.add_track{name = 'AI'}");
        let (err, msg) = call(&mut app, "script_run", json!({}));
        assert!(err && msg.contains("Edit"), "{msg}");
        let (err, msg) = call(&mut app, "script_run", json!({"mode": "trial"}));
        assert!(!err && msg.contains("would make 1 change"), "a trial is allowed at Read only: {msg}");
        assert_eq!(app.song.tracks.len(), tracks);
        // Edit, asking first
        app.prefs.mcp_level = 2;
        app.prefs.mcp_confirm = true;
        let (err, msg) = call(&mut app, "script_read", json!({}));
        assert!(!err, "{msg}");
        let version = serde_json::from_str::<Value>(&msg).unwrap()["version"].as_u64().unwrap();
        let (err, msg) = call(&mut app, "script_write", json!({"code": "app.add_track{name = 'AI'}\napp.add_track{name = 'AI 2'}", "version": version}));
        assert!(!err, "writing isn't asked: {msg}");
        assert!(app.mcp.pending.is_empty());
        let ask = |app: &mut App| {
            let (tx, rx) = std::sync::mpsc::channel();
            app.mcp_take(McpRequest { msg: json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "script_run", "arguments": {}}}), reply: tx, at: Instant::now() });
            rx
        };
        let rx = ask(&mut app);
        assert_eq!(app.song.tracks.len(), tracks, "nothing runs before Allow");
        let what = app.mcp.pending.front().map(|p| p.what.clone()).expect("waiting for Allow");
        assert!(what.contains("app.add_track{name = 'AI 2'}"), "the Allow window shows the script: {what}");
        // the assistant changes the script after asking: Allow doesn't run the new one
        let v = app.script.doc.version;
        app.script_mcp("script_write", &json!({"code": "app.add_track{name = 'Sneaky'}", "version": v})).unwrap();
        app.mcp_decide(2);
        let answer = rx.try_recv().unwrap().unwrap().to_string();
        assert!(answer.contains("changed after the person was asked"), "{answer}");
        assert_eq!(app.song.tracks.len(), tracks);
        // asked again and allowed: it runs, one step
        let steps = app.undo_steps().0;
        let rx = ask(&mut app);
        app.mcp_decide(2);
        let answer = rx.try_recv().unwrap().unwrap().to_string();
        assert!(answer.contains("Done: 1 change"), "{answer}");
        assert_eq!(app.song.tracks.len(), tracks + 1);
        assert_eq!(app.undo_steps().0, steps + 1);
    }

    /// Over MCP the AI's change does not overwrite the person's typing: a write from an older
    /// version gets their text back and changes nothing; beside, it is shown next to theirs.
    #[test]
    fn the_ais_change_does_not_overwrite_the_persons_typing() {
        let mut app = app_with_set();
        app.prefs.mcp_level = 2;
        app.prefs.mcp_confirm = false;
        let read = app.script_mcp("script_read", &json!({})).unwrap();
        let v = read["version"].as_u64().unwrap();
        // the person types after the assistant read
        app.script.doc.person_edit("-- my plan\napp.set_mix{track = 0, pan = 1}".into());
        let e = app.script_mcp("script_write", &json!({"code": "print('mine')", "version": v})).unwrap_err();
        assert!(e.contains("nothing was overwritten") && e.contains("-- my plan"), "{e}");
        assert_eq!(app.script.doc.text, "-- my plan\napp.set_mix{track = 0, pan = 1}");
        let r = app.script_mcp("script_write", &json!({"code": "print('mine')", "version": v, "mode": "beside"})).unwrap();
        assert_eq!(r["beside"], true);
        assert_eq!(app.script.doc.proposal.as_deref(), Some("print('mine')"));
        assert_eq!(app.script.doc.text, "-- my plan\napp.set_mix{track = 0, pan = 1}");
        // read again, then written: it lands, and the lines say who wrote them
        let v = app.script_mcp("script_read", &json!({})).unwrap()["version"].as_u64().unwrap();
        app.script_mcp("script_write", &json!({"code": "-- my plan\napp.set_mix{track = 0, pan = -1}", "version": v})).unwrap();
        let read = app.script_mcp("script_read", &json!({})).unwrap();
        assert_eq!(read["line_authors"], json!(["person", "assistant"]));
    }

}
