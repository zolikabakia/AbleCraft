//! The Script window (View > Script, #1045): one script the person and AI assistants write and
//! run together, in Luau (the engine and the shared text are `src/script.rs`; the window is drawn
//! by `src/scripteditor.rs`).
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

#[cfg(test)]
thread_local! {
    /// For a test: on this thread a slice lasts until the script ends or asks for something, however
    /// slow the computer is just now.
    static WHOLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn slice_len() -> Duration {
    #[cfg(test)]
    if WHOLE.with(|w| w.get()) {
        return Duration::from_secs(600);
    }
    SLICE
}

/// Why a script can't undo.
const ONE_STEP: &str = "a script's edits are one undo step: undo the whole run with Ctrl+Z after it";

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
    /// The last run's error, and the version of the text it is about: its line is marked in the
    /// editor only while the text is still that one (`marked_error`).
    pub error: Option<ScriptError>,
    pub(crate) error_version: u64,
    /// The last run's outcome, in a sentence.
    pub result: Option<String>,
    /// The saved script's name (the Save field).
    pub name: String,
    /// The text the Allow window showed for the run being answered now (`McpPending::script`):
    /// it runs only as shown.
    pub asked: Option<String>,
    /// A run is being started or answered inside an MCP call (that call counts its edits).
    in_mcp: bool,
    /// A note under the toolbar (saved, could not open...).
    pub(crate) note: Option<String>,
    /// The script as it was last saved, opened or put in as an example, and the saved script it
    /// is: another text is unsaved work, not thrown away unasked (#1174).
    pub(crate) saved_text: String,
    pub(crate) saved_name: Option<String>,
    /// What waits for the person's yes, asked in the window: it would throw text away.
    pub(crate) ask: Option<crate::scripteditor::Ask>,
    /// The text version last kept as a draft, and when that was last looked at.
    pub(crate) draft_version: u64,
    pub(crate) draft_at: f64,
}

impl ScriptState {
    /// Another text stands in the editor: what the one before came to isn't said of it (#1636).
    pub(crate) fn new_text(&mut self) {
        (self.error, self.result, self.note) = (None, None, None);
    }

    /// The last run's error, while the script is still the one that ran: after a change its line
    /// number names another line (#1173).
    pub fn marked_error(&self) -> Option<&ScriptError> {
        self.error.as_ref().filter(|_| self.error_version == self.doc.version)
    }
}

/// What a script's commands act on, on its copy of the Set: everything of the App's they read or
/// write besides the Set itself, so nothing of the person's moves while it runs, in a trial run
/// or when it fails (#1075: the captured notes, the grid and the insert marker did).
#[derive(Clone)]
struct Ctx {
    sel: crate::selkeep::Selection,
    view: crate::app::View,
    detail: crate::app::DetailMode,
    clipboard: Option<crate::app::Clipboard>,
    /// The Groove Pool the clipboard's clips name their grooves in.
    clip_pool: Vec<crate::model::PoolGroove>,
    copied_from: Option<crate::app::CopiedFrom>,
    clip_src: Option<u64>,
    arr_sel: Option<(f64, f64, usize, usize)>,
    sel_scene: Option<(usize, crate::model::TrackRef)>,
    sel_locator: Option<usize>,
    head_sel_at: Option<(crate::model::TrackRef, Option<crate::app::ClipSel>)>,
    sel_more: Vec<u64>,
    main_focus: bool,
    start_marker: f64,
    /// The Arrangement's grid: Snap, the adaptive step, the fixed one and whether it is a note value.
    grid: (bool, u8, Option<f64>, bool),
    capture_buf: Vec<crate::app::Played>,
    route_snapshot: Option<Vec<(u64, String)>>,
    /// The Set after the script's last command, for the check that a frozen track's clips stay
    /// (`App::keep_frozen_clips`), and the edits made, for the selection's (src/selkeep.rs).
    committed: crate::model::Song,
    edit_gen: u64,
}

impl ScriptState {
    /// Every sample a running script's copy of the Set and of the clipboard refers to
    /// (`Song::audio_refs_mut`): what the Set is once the script ends.
    pub(crate) fn audio_refs_mut(&mut self, f: &mut dyn FnMut(&mut crate::model::AudioRef)) {
        if let Some(run) = &mut self.run {
            run.studio.song.audio_refs_mut(f);
            run.ctx.committed.audio_refs_mut(f);
            if let Some(cb) = &mut run.ctx.clipboard {
                cb.audio_refs_mut(f);
            }
        }
    }
}

/// What the script itself chose or used: only that reaches the person when it ends (#1168).
#[derive(Default)]
struct Chose {
    picks: bool,
    view: bool,
    grid: bool,
    marker: bool,
    captured: bool,
}

/// The Set in a number, to tell whether a script changed anything in it.
fn print_of(s: &crate::model::Song) -> u64 {
    struct Into(std::collections::hash_map::DefaultHasher);
    impl std::io::Write for Into {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            std::hash::Hasher::write(&mut self.0, b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut h = Into(Default::default());
    let _ = serde_json::to_writer(&mut h, s);
    std::hash::Hasher::finish(&h.0)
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
    chose: Chose,
    /// How many captured MIDI events there were at the start (a script's Capture MIDI uses them).
    captured: usize,
    /// The script's text version, for its error's mark, and its name.
    version: u64,
    name: String,
    /// It ended, and waits for the person to let go of a drag before its result is applied.
    ended: bool,
    /// The Set's edit count when it started: a change of the person's since means its result
    /// isn't applied.
    start_gen: u64,
    /// The Set's tempo when it started.
    start_tempo: f64,
    answer: Option<Result<Value, String>>,
    started: Instant,
}

impl ScriptRun {
    /// What the window says while it runs.
    pub fn status(&self) -> String {
        if self.ended {
            return "Done: applied when you let go of the mouse button".into();
        }
        format!("{}: {:.1} s", if self.trial { "Trial run going" } else { "Running" }, self.engine.used().as_secs_f64())
    }
}

impl App {
    /// Adds a line to the output (the most kept: `script::MAX_OUTPUT`). In a full list what the
    /// script did and why it stopped takes the place of what it printed, the oldest first, and
    /// an error or the outcome that of a change: thousands of printed lines hid them (#1287).
    pub(crate) fn script_out(&mut self, kind: OutKind, text: impl Into<String>) {
        // (a line each: the list draws every entry one row high - #1171)
        for line in text.into().split('\n') {
            if self.script.output.len() >= crate::script::MAX_OUTPUT {
                self.script.output_dropped += 1;
                let gives_way: &[OutKind] = match kind {
                    OutKind::Print => &[],
                    OutKind::Change => &[OutKind::Print],
                    OutKind::Info | OutKind::Error => &[OutKind::Print, OutKind::Change],
                };
                let Some(old) = gives_way.iter().find_map(|k| self.script.output.iter().position(|l| l.kind == *k)) else { continue };
                self.script.output.remove(old);
            }
            self.script.output.push(OutLine { kind, text: line.trim_end_matches('\r').to_string() });
        }
    }

    /// Starts the script in the editor: `trial` lists what it would change and changes nothing.
    /// `by`: who ran it (the person, or an assistant over MCP).
    pub fn script_start(&mut self, trial: bool, by: Author) -> Result<(), String> {
        // (what the window said of an earlier run, or of one that didn't start: an assistant's run that
        // worked left it there - #1838)
        self.script.note = None;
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
                self.script.error_version = self.script.doc.version;
                return Err(said);
            }
        };
        // (what the plug-ins are set to now, not when the Set last asked them: a patch picked in
        // a plug-in's own window counted as the default, and reset_device did nothing - #1493)
        self.keep_hosted_states();
        let mut studio = crate::mcp::Studio::live(PathBuf::new());
        studio.song = self.song.clone();
        // (picks made since the last frame are kept by identity first, as each frame does)
        self.keep_selection();
        let frozen = self.song.tracks.iter().any(|t| t.frozen.is_some());
        let ctx = Ctx {
            sel: self.sel.clone(),
            view: self.view,
            detail: self.detail,
            clipboard: self.clipboard.clone(),
            clip_pool: self.clip_pool.clone(),
            copied_from: self.copied_from.clone(),
            clip_src: self.clip_src,
            arr_sel: self.arr_sel,
            sel_scene: self.sel_scene,
            sel_locator: self.sel_locator,
            head_sel_at: self.head_sel_at,
            sel_more: self.sel_more.clone(),
            main_focus: self.main_focus,
            start_marker: self.start_marker,
            grid: self.grid_now(),
            capture_buf: self.capture_buf.clone(),
            route_snapshot: Some(crate::model::route_tags(&self.song)),
            committed: if frozen { self.song.clone() } else { crate::model::Song::empty() },
            edit_gen: self.edit_gen,
        };
        let who = if by == Author::Assistant { " (run by an AI assistant)" } else { "" };
        self.script_out(OutKind::Info, if trial { format!("Trial run{who}: nothing will change.") } else { format!("Running{who}...") });
        self.script.run = Some(Box::new(ScriptRun {
            engine,
            trial,
            by,
            studio,
            ctx,
            later: vec![],
            changes: vec![],
            chose: Chose::default(),
            captured: self.capture_buf.len(),
            version: self.script.doc.version,
            name: self.script.name.trim().to_string(),
            ended: false,
            start_gen: self.own_edits(),
            start_tempo: self.song.tempo,
            answer: None,
            started: Instant::now(),
        }));
        Ok(())
    }

    /// Stop: the run ends now and changes nothing.
    pub fn script_stop(&mut self) {
        self.script_stop_because("Stopped.");
    }

    /// Stop, with why in the output.
    pub(crate) fn script_stop_because(&mut self, why: &str) {
        if let Some(run) = self.script.run.take() {
            run.engine.stop();
            self.script_finish(run, Err(ScriptError { message: why.into(), line: None }));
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
        if run.ended {
            return self.script_end(run);
        }
        let (t0, slice) = (Instant::now(), slice_len());
        loop {
            let left = slice.saturating_sub(t0.elapsed()).max(Duration::from_millis(1));
            let answer = run.answer.take();
            let step = run.engine.resume(answer, left);
            self.script_prints(&run);
            match step {
                Step::Call { name, args } => {
                    let c0 = Instant::now();
                    let r = self.script_call(&mut run, &name, &args);
                    run.engine.charge(c0.elapsed());
                    run.answer = Some(r);
                    if t0.elapsed() >= slice {
                        break;
                    }
                }
                Step::Paused => break,
                Step::Done => return self.script_end(run),
                Step::Failed(e) => return self.script_finish(run, Err(e)),
            }
        }
        self.script.run = Some(run);
    }

    /// The script came to its end: its result is applied, once the person holds no drag (the
    /// clip or track under the mouse is held by its number, which the script may have moved -
    /// #1160).
    fn script_end(&mut self, mut run: Box<ScriptRun>) {
        if !run.trial && self.person_busy() {
            run.ended = true;
            self.script.run = Some(run);
            return;
        }
        self.script_finish(run, Ok(()));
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
                "undo" => crate::commands::in_text(ONE_STEP),
                "new_set" | "load_demo" | "open_set" | "save_set" | "export_audio" | "save_project" => format!("app.{name}: scripts edit the open Set; they don't open, save or export files, or replace the Set"),
                _ => format!("there is no app.{name} (the actions are app.{})", SCRIPT_TOOLS.join(", app.")),
            });
        }
        // (a misspelt or missing setting is an error on the script's line, as over MCP - #1076)
        let args = &crate::mcp::checked_args(name, args)?;
        match name {
            // what the script reads is its copy, with its own edits in it
            "set_info" => Ok(run.studio.info()),
            "list_sounds" => run.studio.run(name, args).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())),
            // (playing now, and the actions: the app's own)
            "live_state" | "list_commands" => self.mcp_live_tool(name, args).unwrap_or_else(|| Err(format!("app.{name} isn't available"))),
            "select" => self.with_script_ctx(run, |app| app.mcp_live_tool("select", args).unwrap_or_else(|| Err("select isn't available".into()))).0,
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
                    Some(_) if matches!(id.as_str(), "edit.undo" | "edit.redo") => Err(crate::commands::in_text(ONE_STEP)),
                    // an edit: on the script's copy, with its selection
                    Some(2) => {
                        let (r, edited) = self.with_script_ctx(run, |app| {
                            let dialogs = app.any_dialog_open();
                            let r = app.mcp_live_tool("run_command", args).unwrap_or_else(|| Err("run_command isn't available".into()));
                            if !dialogs && app.any_dialog_open() {
                                app.close_dialogs_opened_by_script();
                                return Err(format!("{id} opened a window that waits for the person: scripts can't run it"));
                            }
                            r
                        });
                        // (a command that only picked or copied something isn't a change - #1169)
                        if r.is_ok() && edited {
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
                // (what the script picked stays the same clip and track across the edit, by
                // identity, as an assistant's edit keeps the person's - #1161)
                let picked = self.with_script_ctx(run, |app| app.selection_keys()).0;
                run.studio.changed = false;
                let r = run.studio.run(name, args);
                // (no undo inside a run: the whole run is one step)
                run.studio.undo.clear();
                if let Ok(t) = &r
                    && run.studio.changed {
                        run.changes.push(t.clone());
                        let chose = std::mem::take(&mut run.chose);
                        self.with_script_ctx(run, |app| {
                            app.edit_gen += 1;
                            app.restore_selection(picked);
                            app.validate_selection();
                        });
                        run.chose = chose;
                    }
                r.map(Value::String)
            }
        }
    }

    /// Runs `f` with the script's copy of the Set and everything commands work with (`Ctx`) in
    /// the App's place, so a command acts on them as it would on the person's; the repairs every
    /// edit gets are made, and everything of the person's is put back. The engine is never handed
    /// the copy, nor moved. Gives back what `f` did and whether it edited the Set.
    fn with_script_ctx<R>(&mut self, run: &mut ScriptRun, f: impl FnOnce(&mut App) -> R) -> (R, bool) {
        fn swap(app: &mut App, run: &mut ScriptRun) {
            use std::mem::swap;
            let c = &mut run.ctx;
            swap(&mut app.song, &mut run.studio.song);
            swap(&mut app.sel, &mut c.sel);
            swap(&mut app.view, &mut c.view);
            swap(&mut app.detail, &mut c.detail);
            swap(&mut app.clipboard, &mut c.clipboard);
            swap(&mut app.clip_pool, &mut c.clip_pool);
            swap(&mut app.copied_from, &mut c.copied_from);
            swap(&mut app.clip_src, &mut c.clip_src);
            swap(&mut app.arr_sel, &mut c.arr_sel);
            swap(&mut app.sel_scene, &mut c.sel_scene);
            swap(&mut app.sel_locator, &mut c.sel_locator);
            swap(&mut app.head_sel_at, &mut c.head_sel_at);
            swap(&mut app.sel_more, &mut c.sel_more);
            swap(&mut app.main_focus, &mut c.main_focus);
            swap(&mut app.start_marker, &mut c.start_marker);
            swap(&mut app.arr_snap, &mut c.grid.0);
            swap(&mut app.arr_adapt, &mut c.grid.1);
            swap(&mut app.arr_fixed, &mut c.grid.2);
            swap(&mut app.arr_fixed_note, &mut c.grid.3);
            swap(&mut app.capture_buf, &mut c.capture_buf);
            swap(&mut app.route_snapshot, &mut c.route_snapshot);
            swap(&mut app.committed, &mut c.committed);
            swap(&mut app.edit_gen, &mut c.edit_gen);
        }
        let kept = (self.dirty, self.changes, self.layout_dirty, self.outside_edit, self.modified, self.time_edit_settle, self.status.clone(), self.toast.take());
        let syncs = self.engine.syncs();
        swap(self, run);
        self.dirty = false;
        self.time_edit_settle = false;
        self.on_script_copy = true;
        self.keep_selection();
        let was = (self.sel.clone(), self.arr_sel, self.sel_scene, self.sel_locator, self.head_sel_at, self.sel_more.clone());
        let was_view = self.view;
        let was_grid = self.grid_now();
        let was_at = (self.start_marker, self.capture_buf.len());
        let r = f(self);
        let edited = self.dirty;
        if edited {
            // (the full check: whatever a script does comes from outside)
            self.outside_edit = true;
            self.repair_edit();
            self.edit_gen += 1;
            // (a time edit moves a frozen track's render, which is right once: the next command
            // is checked against the Set as it is now - #1159)
            if self.song.tracks.iter().any(|t| t.frozen.is_some()) {
                self.committed = self.song.clone();
            }
        }
        let c = &mut run.chose;
        c.picks |= !was.0.same(&self.sel) || (was.1, was.2, was.3, was.4) != (self.arr_sel, self.sel_scene, self.sel_locator, self.head_sel_at) || was.5 != self.sel_more;
        c.view |= was_view != self.view;
        c.grid |= was_grid != self.grid_now();
        c.marker |= was_at.0 != self.start_marker;
        c.captured |= was_at.1 != self.capture_buf.len();
        self.on_script_copy = false;
        swap(self, run);
        (self.dirty, self.changes, self.layout_dirty, self.outside_edit, self.modified, self.time_edit_settle, self.status, self.toast) = kept;
        // (no command a script runs hands the Set on; should one, the engine has the person's
        // Set back at once)
        if self.engine.syncs() != syncs {
            self.engine.sync_song(&self.song);
        }
        (r, edited)
    }

    /// The run ended (`end`): applied as one undo step, listed (a trial), or thrown away (an
    /// error or Stop).
    fn script_finish(&mut self, run: Box<ScriptRun>, end: Result<(), ScriptError>) {
        let (version, name) = (run.version, run.name.clone());
        self.script_outcome(run, end);
        // (another text stands in the editor by now: whose outcome it is - it was said of an example that
        // had never run - #1840)
        if version != self.script.doc.version
            && let Some(r) = &mut self.script.result {
                *r = format!("{}, as it was when it was started: {r}", if name.is_empty() { "The script" } else { &name });
            }
    }

    fn script_outcome(&mut self, mut run: Box<ScriptRun>, end: Result<(), ScriptError>) {
        self.script_prints(&run);
        let secs = run.started.elapsed().as_secs_f64();
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        if let Err(e) = end {
            let said = error_text(&e);
            self.script_out(OutKind::Error, said.clone());
            self.script_out(OutKind::Info, "Nothing was changed: the Set is as it was before the script.");
            self.script.result = Some(if e.message == "Stopped." { "Stopped: nothing was changed.".to_string() } else { format!("Failed: {said} Nothing was changed.") });
            self.script.error = Some(e);
            self.script.error_version = run.version;
            return;
        }
        // (what it did is told by the Set, not by how many edits answered: one that set what was
        // set already, or changes that cancel out, are no change and no undo step - #1169)
        if !run.changes.is_empty() && print_of(&self.song) == print_of(&run.studio.song) {
            run.changes.clear();
        }
        let n = run.changes.len();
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
        let edited_since = self.own_edits() != run.start_gen || self.change_pending();
        if n > 0 && edited_since {
            let why = "The Set changed while the script ran, so its changes were not applied (they would have landed over that change). Run it again.";
            self.script_out(OutKind::Error, why);
            self.script.result = Some(why.into());
            return;
        }
        if n > 0 {
            let gen0 = self.edit_gen;
            // (the person's own picks, as they are now, stay on what they picked, by identity)
            self.keep_selection();
            let scene = self.sel_scene.and_then(|(s, t)| Some((self.song.scenes.get(s)?.id, t)));
            // (a tempo followed meanwhile from a clock or another copy stays, unless the script set
            // one of its own - #1277)
            let tempo = self.song.tempo;
            self.song = std::mem::replace(&mut run.studio.song, crate::model::Song::empty());
            if self.song.tempo == run.start_tempo {
                self.song.tempo = tempo;
            }
            // (the routes are followed from the Set before the script to the one after it; a
            // frozen track's clips were checked after each of its commands)
            self.outside_edit = true;
            self.time_edit_settle = true;
            let steps = self.history_pos();
            self.changed();
            self.settle_edits();
            self.commit_now();
            let title = if run.name.is_empty() { "Script".to_string() } else { format!("Script: {}", run.name) };
            // (a run that left the Set as it was made no step to name)
            if steps != self.history_pos() {
                self.name_last_step(title);
            }
            self.keep_selection();
            self.sel_scene = scene.and_then(|(id, t)| Some((self.song.scenes.iter().position(|s| s.id == id)?, t)));
            // (an assistant's run that ended after its MCP call: its step is the assistant's, so
            // an assistant waiting for the person isn't woken by it)
            if run.by == Author::Assistant && !self.script.in_mcp {
                self.mcp_count_own_edits(self.edit_gen.wrapping_sub(gen0));
            }
            for c in std::mem::take(&mut run.changes) {
                self.script_out(OutKind::Change, c);
            }
        }
        // what the script itself picked, moved or used reaches the person; the rest stays as
        // they have it now (the clipboard always does)
        if run.chose.picks && !edited_since {
            self.sel = run.ctx.sel.clone();
            self.arr_sel = run.ctx.arr_sel;
            self.sel_scene = run.ctx.sel_scene;
            self.sel_locator = run.ctx.sel_locator;
            self.head_sel_at = run.ctx.head_sel_at;
            self.sel_more = std::mem::take(&mut run.ctx.sel_more);
            self.main_focus = run.ctx.main_focus;
        }
        if run.chose.view {
            self.view = run.ctx.view;
        }
        if run.chose.grid {
            (self.arr_snap, self.arr_adapt, self.arr_fixed, self.arr_fixed_note) = run.ctx.grid;
        }
        if run.chose.captured {
            let used = run.captured.min(self.capture_buf.len());
            self.capture_buf.drain(..used);
        }
        if run.chose.marker {
            self.start_marker = run.ctx.start_marker;
            let mut rt = self.engine.lock();
            if !rt.playing {
                rt.locate(run.ctx.start_marker);
            }
        }
        self.validate_selection();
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
                if matches!(w, Write::Done { .. }) {
                    self.script.new_text();
                }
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
pub(crate) mod tests {
    use super::*;
    use crate::model::{ArrClip, AudioRef, Clip, Song, TrackKind};

    /// The Set as text, to compare whole.
    fn shot(s: &Song) -> String {
        serde_json::to_string(s).unwrap_or_default()
    }

    /// An app with a small Set of two MIDI tracks, its first state kept as a step.
    pub(crate) fn app_with_set() -> App {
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

    pub(crate) fn output(app: &App) -> String {
        app.script.output.iter().map(|l| format!("{:?}: {}\n", l.kind, l.text)).collect()
    }

    /// A script that asks for Undo is told which keys undo it, a Mac's on a Mac (#1904).
    #[test]
    fn a_script_is_told_the_computers_own_undo_keys() {
        let mut app = app_with_set();
        crate::commands::as_on_a_mac(|| run(&mut app, "app.run_command{id = \"edit.undo\"}", false));
        assert!(output(&app).contains("the whole run with \u{2318}Z after it"), "{}", output(&app));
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
            // (that it comes back at all: how soon is the computer's business)
            app.script_slice();
            assert!(app.script.run.is_some(), "still running");
        }
        app.script_stop();
        assert!(app.script.run.is_none());
        assert_eq!(shot(&app.song), before);
        assert!(output(&app).contains("Stopped."), "{}", output(&app));
    }

    /// Long enough to take several slices.
    const BUSY: &str = "local n = 0\nfor i = 1, 2e7 do n += 1 end\n";

    /// A script still running when another Set is opened is stopped: its result, a copy of the
    /// Set before, never lands in the new one (#1139).
    #[test]
    fn opening_another_set_stops_the_script() {
        let mut app = app_with_set();
        app.script.doc.replace(&format!("{BUSY}app.set_tempo_key{{tempo = 99}}\n"));
        app.script_start(false, Author::Person).unwrap();
        app.script_slice();
        assert!(app.script.run.is_some());
        let mut other = Song::empty();
        other.tempo = 133.0;
        app.open_for_tests(other);
        finish(&mut app);
        assert_eq!((app.song.tempo, app.song.tracks.len()), (133.0, 0), "the new Set stays");
        assert!(output(&app).contains("another Set was opened"), "{}", output(&app));
    }

    /// Nothing of the person's outside the Set moves in a trial run, or a run that fails: the
    /// captured notes, the grid, the insert marker and the transport, the clipboard with the
    /// grooves of what is on it (#1075).
    #[test]
    fn a_trial_run_leaves_the_persons_state_alone() {
        let mut app = app_with_set();
        app.view = crate::app::View::Arrange;
        app.song.tracks[0].arrangement.push(ArrClip::new(8.0, 4.0, Clip::midi("c", [0, 0, 0], 4.0)));
        app.changed();
        app.finish_edit();
        app.capture_buf = vec![(None, 60, true, 100, 0.0, 0), (None, 60, false, 0, 0.5, 0)];
        app.set_position(3.0);
        // (a clip copied in another Set, with the groove it was made with)
        app.clip_pool = vec![crate::model::PoolGroove::new(crate::model::swing_groove("Theirs", 0.25, 66.0))];
        let code = "app.command('create.capture_midi')\napp.command('options.quantization_on')\napp.command('options.smaller_quantization')\napp.select{track = 0, clip = 0}\napp.command('edit.copy')\napp.command('edit.paste')\n";
        let state = |a: &App| (a.capture_buf.clone(), a.arr_snap, a.arr_adapt, a.arr_fixed, a.start_marker, a.engine.lock().beat, a.clipboard.is_none(), a.clip_pool.iter().map(|g| g.groove.name.clone()).collect::<Vec<_>>(), a.clip_src, a.sel.clip().is_none());
        let before = state(&app);
        run(&mut app, code, true);
        assert!(app.script.error.is_none(), "{}", output(&app));
        assert!(output(&app).contains("Capture MIDI"), "{}", output(&app));
        assert_eq!(state(&app), before, "a trial run");
        run(&mut app, &format!("{code}error('no')\n"), false);
        assert_eq!(state(&app), before, "a run that failed");
        // run for real, what it used and moved is used and moved
        run(&mut app, code, false);
        assert!(app.script.error.is_none(), "{}", output(&app));
        assert!(app.capture_buf.is_empty() && !app.arr_snap && app.start_marker != 3.0);
        assert!(app.clipboard.is_none() && app.clip_pool[0].groove.name == "Theirs", "the clipboard is always the person's");
    }

    /// A misspelt setting is an error on the script's line, and nothing is changed: the clip's
    /// notes were erased (#1076).
    #[test]
    fn a_misspelt_setting_stops_the_script() {
        let mut app = app_with_set();
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        app.changed();
        app.finish_edit();
        let before = shot(&app.song);
        run(&mut app, "print('first')\napp.set_clip_notes{track = 0, clip = 0, note = {{pitch = 62}}}\n", false);
        let e = app.script.error.as_ref().expect("an error");
        assert!(e.line == Some(2) && e.message.contains("notes"), "{e:?}");
        assert_eq!(shot(&app.song), before, "the clip keeps its note");
    }

    /// A script that ends while the person holds a drag waits for them to let go: the clip under
    /// the mouse is held by its number (#1160).
    #[test]
    fn a_result_waits_for_the_persons_drag() {
        let mut app = app_with_set();
        app.script.doc.replace(&format!("{BUSY}app.set_tempo_key{{tempo = 99}}\n"));
        app.script_start(false, Author::Person).unwrap();
        app.pointer_down = true;
        app.drag = Some(crate::arrange::Drag::LoopStart);
        assert!(app.person_busy());
        for _ in 0..2_000 {
            app.script_slice();
            if app.script.run.as_ref().is_some_and(|r| r.ended) {
                break;
            }
        }
        assert!(app.script.run.is_some(), "it waits");
        assert_ne!(app.song.tempo, 99.0);
        app.pointer_down = false;
        app.drag = None;
        app.script_slice();
        assert!(app.script.run.is_none());
        assert_eq!(app.song.tempo, 99.0, "{}", output(&app));
    }

    /// What a script selected stays the same clip when its next edit puts another before it
    /// (#1161).
    #[test]
    fn a_scripts_pick_stays_the_same_clip() {
        let mut app = app_with_set();
        let clip = |n: &str| Clip::midi(n, [0, 0, 0], 4.0);
        app.song.tracks[0].arrangement = vec![ArrClip::new(16.0, 4.0, clip("first")), ArrClip::new(32.0, 4.0, clip("second"))];
        app.changed();
        app.finish_edit();
        run(&mut app, "app.select{track = 0, clip = 1, view = 'arrangement'}\napp.add_clip{track = 0, name = 'new', bar = 0, bars = 1}\napp.command('edit.delete')\n", false);
        assert!(app.script.error.is_none(), "{}", output(&app));
        let left: Vec<&str> = app.song.tracks[0].arrangement.iter().map(|a| a.clip.name.as_str()).collect();
        assert_eq!(left, ["new", "first"], "the clip picked is the one deleted");
    }

    /// The view and picks the person made while a script ran stay theirs, on the same track by
    /// identity, unless the script picked something itself; then the script's are taken, also
    /// when it changed nothing in the Set (#1168, #1169).
    #[test]
    fn the_persons_picks_stay_unless_the_script_picked() {
        let mut app = app_with_set();
        app.script.doc.replace(&format!("app.add_track{{name = 'x'}}\n{BUSY}"));
        app.sel.set_track(crate::model::TrackRef::Track(0));
        app.script_start(false, Author::Person).unwrap();
        app.script_slice();
        app.view = crate::app::View::Arrange;
        app.sel.set_track(crate::model::TrackRef::Track(1));
        finish(&mut app);
        assert_eq!(app.song.tracks.len(), 3, "{}", output(&app));
        assert!(app.view == crate::app::View::Arrange && app.sel.track() == crate::model::TrackRef::Track(1), "the person's");
        // a script that only picks: no step, no change, and its pick is there
        let steps = app.undo_steps().0;
        app.modified = false;
        run(&mut app, "app.select{track = 2, view = 'session'}\n", false);
        assert!(app.sel.track() == crate::model::TrackRef::Track(2) && app.view == crate::app::View::Session);
        assert!(app.undo_steps().0 == steps && !app.modified);
        assert!(output(&app).contains("0 changes"), "{}", output(&app));
    }

    /// Whether a script changed something is told by the Set: Select All, a copy, or an edit
    /// that sets what was set already is no change - no undo step, Redo kept (#1169).
    #[test]
    fn a_script_that_changes_nothing_adds_no_step() {
        let mut app = app_with_set();
        app.song.tempo = 140.0;
        app.changed();
        app.finish_edit();
        app.undo();
        let steps = app.undo_steps();
        assert_eq!(steps.1, 1);
        run(&mut app, "app.select{track = 0}\napp.command('edit.select_all')\napp.set_mix{track = 0, volume_db = 0, pan = 0}\napp.set_tempo_key{tempo = 120}\n", false);
        assert!(app.script.error.as_ref().is_none_or(|e| e.message.contains("nothing to do")), "{}", output(&app));
        run(&mut app, "app.set_mix{track = 0, volume_db = 0, pan = 0}\napp.set_tempo_key{tempo = 90}\napp.set_tempo_key{tempo = 120}\n", false);
        assert!(output(&app).contains("0 changes"), "{}", output(&app));
        assert_eq!(app.undo_steps(), steps, "Undo and Redo as they were");
    }

    /// Time a script inserts or deletes moves a frozen track's render with the rest, also when
    /// only its tail is moved, through the script's later commands and when it is applied
    /// (#1159).
    #[test]
    fn a_scripts_time_edit_moves_frozen_tracks_too() {
        let mut app = app_with_set();
        let mut render = Clip::midi("render", [0, 0, 0], 16.0);
        render.audio = Some(AudioRef { path: "render.wav".into(), data: None });
        app.song.tracks[0].frozen = Some(Box::new(app.song.tracks[0].clone()));
        app.song.tracks[0].kind = TrackKind::Audio;
        // (the render's tail: past the end of the kept original, which has no clips there)
        app.song.tracks[0].arrangement = vec![ArrClip::new(32.0, 4.0, render)];
        app.song.tracks[1].arrangement = vec![ArrClip::new(32.0, 4.0, Clip::midi("m", [0, 0, 0], 4.0))];
        app.song.loop_start = 16.0;
        app.song.loop_len = 4.0;
        app.view = crate::app::View::Arrange;
        app.changed();
        app.finish_edit();
        run(&mut app, "app.command('edit.delete_time')\napp.command('create.audio_track')\napp.set_tempo_key{tempo = 99}\n", false);
        assert!(app.script.error.is_none(), "{}", output(&app));
        let at = |name: &str| app.song.tracks.iter().flat_map(|t| &t.arrangement).find(|a| a.clip.name == name).map(|a| a.start);
        assert_eq!((at("render"), at("m")), (Some(28.0), Some(28.0)), "both moved: {}", output(&app));
    }

    /// Printed text with line breaks is a row each in the output list (#1171).
    #[test]
    fn printed_line_breaks_are_rows() {
        let mut app = app_with_set();
        run(&mut app, "print('a\\nb\\nc')", false);
        assert!(app.script.output.iter().all(|l| !l.text.contains('\n')));
        assert!(app.script.output.iter().filter(|l| l.kind == OutKind::Print).count() == 3);
        run(&mut app, "for i = 1, 3000 do print('x\\ny') end", false);
        assert_eq!(app.script.output.len(), crate::script::MAX_OUTPUT, "the most kept counts rows");
    }

    /// A script that prints thousands of lines still shows what it changes, how it ended and why
    /// it failed: they take the place of printed lines (#1287).
    #[test]
    fn a_full_output_still_says_what_happened() {
        let prints = "for i = 1, 3000 do print('line ' .. i) end\n";
        let kinds = |app: &App, k: OutKind| app.script.output.iter().filter(|l| l.kind == k).map(|l| l.text.clone()).collect::<Vec<_>>();
        for trial in [true, false] {
            let mut app = app_with_set();
            run(&mut app, &format!("{prints}app.add_track{{name = 'After the lines'}}\nprint('late')"), trial);
            assert_eq!(app.script.output.len(), crate::script::MAX_OUTPUT);
            assert!(kinds(&app, OutKind::Change).iter().any(|t| t.contains("After the lines")), "trial {trial}: {:?}", kinds(&app, OutKind::Change));
            assert!(kinds(&app, OutKind::Info).last().is_some_and(|t| t.contains("one in ")), "trial {trial}: {:?}", kinds(&app, OutKind::Info));
            // every line is counted: kept, or said to be left out
            let printed = kinds(&app, OutKind::Print).len() + app.script.output_dropped;
            assert_eq!(printed, 3001, "trial {trial}");
        }
        let mut app = app_with_set();
        run(&mut app, &format!("{prints}app.set_mix{{track = 42}}"), false);
        assert!(kinds(&app, OutKind::Error).iter().any(|t| t.contains("no track 42")), "{:?}", kinds(&app, OutKind::Error));
        assert!(kinds(&app, OutKind::Info).iter().any(|t| t.contains("Nothing was changed")));
        // full of changes alone, the outcome still comes in and a change more doesn't
        app.script.output = vec![OutLine { kind: OutKind::Change, text: "c".into() }; crate::script::MAX_OUTPUT];
        app.script_out(OutKind::Change, "one more");
        app.script_out(OutKind::Info, "the end");
        assert_eq!(app.script.output.len(), crate::script::MAX_OUTPUT);
        assert_eq!(app.script.output.last().map(|l| l.text.as_str()), Some("the end"));
        assert!(!app.script.output.iter().any(|l| l.text == "one more"));
    }

    /// Two runs asked for, the script rewritten in between: each Allow runs only the script its
    /// own question showed (#1167).
    #[test]
    fn each_allow_runs_only_the_script_it_showed() {
        use crate::mcp_live::McpRequest;
        // (the answers asked for here are those of a script that ended within its first slice: on a busy
        // computer that took longer than 12 ms now and then)
        WHOLE.with(|w| w.set(true));
        let mut app = app_with_set();
        app.prefs.mcp_level = 2;
        app.prefs.mcp_confirm = true;
        let tracks = app.song.tracks.len();
        let ask = |app: &mut App| {
            let (tx, rx) = std::sync::mpsc::channel();
            app.mcp_take(McpRequest { msg: json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "script_run", "arguments": {}}}), reply: tx, at: Instant::now() });
            rx
        };
        app.script_mcp("script_write", &json!({"code": "print('harmless')"})).unwrap();
        let first = ask(&mut app);
        let v = app.script.doc.version;
        app.script_mcp("script_write", &json!({"code": "app.add_track{name = 'B'}", "version": v})).unwrap();
        let second = ask(&mut app);
        assert!(app.mcp.pending.front().unwrap().what.contains("harmless"));
        app.mcp_decide(2);
        let answer = first.try_recv().unwrap().unwrap().to_string();
        assert!(answer.contains("changed after the person was asked"), "{answer}");
        assert_eq!(app.song.tracks.len(), tracks, "B never ran on the first Allow");
        assert!(app.mcp.pending.front().unwrap().what.contains("name = 'B'"));
        app.mcp_decide(2);
        let answer = second.try_recv().unwrap().unwrap().to_string();
        assert!(answer.contains("Done: 1 change"), "{answer}");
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

    /// A version an assistant read from an earlier document - before AbleCraft was started again,
    /// or one there never was - doesn't let it write over what the person typed since (#1228).
    #[test]
    fn a_version_from_before_a_restart_is_a_conflict() {
        let call = |app: &mut App, name: &str, args: Value| {
            let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})).unwrap_or(Value::Null);
            r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string()
        };
        let typed = |edits: usize| {
            let mut app = app_with_set();
            app.prefs.mcp_level = 2;
            app.prefs.mcp_confirm = false;
            for k in 0..edits {
                app.script.doc.person_edit(format!("print({k})"));
            }
            app
        };
        let read = |app: &mut App| serde_json::from_str::<Value>(&call(app, "script_read", json!({}))).unwrap()["version"].as_u64().unwrap();
        let mut before = typed(40);
        let old = read(&mut before);
        std::thread::sleep(std::time::Duration::from_millis(100));
        // (after the restart: 30 edits of the person's, then 20 of the assistant's beyond them)
        let mut app = typed(30);
        for k in 0..20 {
            let v = app.script.doc.version;
            app.script.doc.assistant_write(&format!("print({k}) -- both"), Some(v), false).unwrap();
        }
        let text = app.script.doc.text.clone();
        let ahead = read(&mut app) + 5;
        for (what, v) in [("before the restart", old), ("never had", ahead)] {
            let msg = call(&mut app, "script_write", json!({"code": "print('over')", "version": v}));
            assert_eq!(app.script.doc.text, text, "{what}: {msg}");
        }
        let now = read(&mut app);
        call(&mut app, "script_write", json!({"code": "print('over')", "version": now}));
        assert_eq!(app.script.doc.text, "print('over')", "the version it has now writes");
    }

    /// A tempo followed from outside while a script runs is no edit of the person's: the
    /// script's changes are applied, and the tempo stays - unless the script set one (#1277).
    #[test]
    fn a_followed_tempo_doesnt_stop_a_scripts_changes() {
        for (code, tempo) in [("app.add_track{name = 'A'}", 97.0), ("app.set_tempo_key{tempo = 140}", 140.0)] {
            let mut app = app_with_set();
            let tracks = app.song.tracks.len();
            app.script.doc.replace(code);
            app.script_start(false, Author::Person).unwrap();
            assert!(app.tempo_outside_history(97.0));
            finish(&mut app);
            assert!(app.song.tempo == tempo && (tempo == 140.0 || app.song.tracks.len() == tracks + 1), "{code}: {} BPM\n{}", app.song.tempo, output(&app));
        }
    }

    /// An assistant's script follows its permission level: at Read only it can't run one (a
    /// trial it can); at Edit with "Ask me" the run waits for Allow, whose window shows the whole
    /// script, and a script changed after asking isn't run; allowed, it runs as one step.
    #[test]
    fn an_assistants_script_follows_the_permission_level() {
        use crate::mcp_live::McpRequest;
        WHOLE.with(|w| w.set(true));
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
