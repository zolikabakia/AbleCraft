//! Scripts (the Script window, #1045): the person and the AI write and run the same scripts, in
//! Luau (Lua's sandboxed version, through `mlua`). This file is the part with no AbleCraft in it:
//! the engine, the shared text and the colours, so AudioCraft can take it over as it is (its
//! #883). `src/scriptview.rs` connects it to AbleCraft's own actions; `src/scripteditor.rs` draws
//! the window.
//!
//! What a script can reach: Luau's own libraries without the ones that reach outside (no `io`,
//! `os`, `debug`, `require`, `loadstring`, `getfenv`/`setfenv`, `coroutine`), `print`, and one
//! table, `app`, whose functions ask the host to run AbleCraft's actions (the same ones its MCP
//! tools and menus run). Each such call yields the script's coroutine to the host with the
//! action's name and arguments; the host runs it and resumes the script with the answer.
//!
//! Limits: a time budget for the whole run (Luau's interrupt stops it, also in a loop that calls
//! nothing), a memory limit for Luau's heap, a most of calls, and a most of output. A run goes in
//! slices: the interrupt yields when the slice is used up, so the window draws between slices and
//! Stop can be clicked; the script never runs on the audio thread.

use mlua::thread::ThreadStatus;
use mlua::{Lua, LuaOptions, MultiValue, StdLib, Thread, Value as LuaValue, VmState};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The longest script accepted (characters).
pub const MAX_CODE: usize = 256 * 1024;
/// Output lines a run keeps (later ones are counted, not kept), and the longest line.
pub const MAX_OUTPUT: usize = 2_000;
pub const MAX_LINE: usize = 1_000;
/// How deep and how big a value going between a script and AbleCraft may be.
const MAX_DEPTH: usize = 32;
const MAX_NODES: usize = 2_000_000;
/// The most text one call may hand over, in bytes: a string used many times is one string in
/// Luau, but a copy each time out here, past Luau's memory limit (#1074).
const MAX_TEXT: usize = 4 << 20;
/// The most of an error's text that is read and shown, in bytes.
const MAX_ERROR: usize = 16 << 10;
/// How long a script may go on past its slice where it can't pause (inside a `table.sort`
/// comparison, a `string.gsub` function or a metamethod): the window waits meanwhile (#1078).
const MAX_OVERRUN: Duration = Duration::from_millis(250);

/// What a run may use.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Time running (the script's own code and the actions it calls), over all its slices.
    pub time: Duration,
    /// Luau's heap.
    pub memory: usize,
    /// Calls to AbleCraft's actions.
    pub calls: usize,
}

impl Default for Limits {
    fn default() -> Self {
        // (it goes by the clock: the tests, many at once on a busy computer, get more, and those of the
        // limit itself say their own - #1735)
        let secs = if cfg!(test) { 600 } else { 10 };
        Limits { time: Duration::from_secs(secs), memory: 64 << 20, calls: 20_000 }
    }
}

/// Why a script stopped with an error, and on which line of it (from 1).
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptError {
    pub message: String,
    pub line: Option<usize>,
}

/// What a script did when it was resumed.
#[derive(Debug)]
pub enum Step {
    /// It asks for an action (name and arguments, as an MCP tool call takes them); resume it
    /// with the answer.
    Call { name: String, args: Value },
    /// Its slice of time is used up; resume it (with no answer) on a later frame.
    Paused,
    /// It ended.
    Done,
    /// It stopped with an error, ran out of time or memory, or was stopped.
    Failed(ScriptError),
}

/// Why the interrupt stopped a script (its own error message could be caught by a `pcall`).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Halt {
    Time,
    Asked,
    /// It ran on where it can't pause, holding the window.
    Stuck,
}

/// What the script's interrupt and `print` share with the engine.
struct Shared {
    slice_end: Cell<Instant>,
    deadline: Cell<Instant>,
    stop: Cell<bool>,
    halted: Cell<Option<Halt>>,
    /// When this slice first asked the script to pause: asked again long after, it can't.
    pause_asked: Cell<Option<Instant>>,
    prints: RefCell<Vec<String>>,
    /// Lines `print` was asked for past `MAX_OUTPUT`.
    dropped: Cell<usize>,
    time_limit: Duration,
}

/// The first value of every call a script yields (it can't yield anything itself: it has no
/// `coroutine`).
const CALL: &str = "\u{0}call";

/// The Luau run before the script: `app`'s calls, and `print` into the output.
const PRELUDE: &str = r#"
local yield, out, tostring, concat, select, error, pack = coroutine.yield, ...
local CALL, type, ipairs = CALL_MARK, type, ipairs
-- (errors are raised at level 3: the script's line that called app.something, past the
-- function it called and this one; never as a tail call, which would drop a level)
local function ask(name, args)
    if type(name) ~= "string" then error("app.call: give the action's name, such as \"add_track\"", 3) end
    if args ~= nil and type(args) ~= "table" then error("app." .. name .. ": give its settings as a table, such as {track = 0}", 3) end
    local ok, res = yield(CALL, name, args)
    if not ok then error(res, 3) end
    return res
end
local app = {}
app.call = function(name, args) local r = ask(name, args) return r end
for _, name in ipairs(TOOLS) do
    app[name] = function(args) local r = ask(name, args) return r end
end
-- the short forms
app.command = function(id) local r = ask("run_command", {id = id}) return r end
app.info = function() local r = ask("set_info", {}) return r end
function print(...)
    local t = pack(...)
    for i = 1, t.n do t[i] = tostring(t[i]) end
    out(concat(t, "\t", 1, t.n))
end
_G.app = app
"#;

/// A script compiled and ready to run, or running.
pub struct Engine {
    lua: Lua,
    thread: Thread,
    shared: Rc<Shared>,
    /// Time used so far (charged by `resume` and, for the actions it calls, by `charge`).
    used: Duration,
    calls: usize,
    limits: Limits,
    /// It asked for an action and waits for the answer.
    awaiting: bool,
    /// Why the last call was refused here (its settings can't go to AbleCraft), when the answer
    /// waits for the next slice.
    refused: Option<String>,
    finished: bool,
}

/// The Luau globals a script must not have: they reach files or load code.
const REMOVED: &[&str] = &["require", "loadstring", "getfenv", "setfenv", "coroutine", "io", "os", "debug", "package", "dofile", "loadfile", "load", "collectgarbage", "newproxy"];

impl Engine {
    /// Compiles `code`. `tools`: the names `app.<name>(...)` calls by (each an action the host
    /// knows). A syntax error comes back with its line.
    pub fn new(code: &str, tools: &[&str], limits: Limits) -> Result<Engine, ScriptError> {
        if code.len() > MAX_CODE {
            return Err(ScriptError { message: format!("the script is {} KB long; the most is {} KB", code.len() / 1024, MAX_CODE / 1024), line: None });
        }
        let fail = |e: mlua::Error| ScriptError { message: format!("the script engine could not start: {e}"), line: None };
        // (the safe libraries only, and of those not os or coroutine: see `REMOVED`)
        let libs = StdLib::TABLE | StdLib::STRING | StdLib::UTF8 | StdLib::BIT | StdLib::MATH | StdLib::BUFFER | StdLib::VECTOR | StdLib::COROUTINE;
        let lua = Lua::new_with(libs, LuaOptions::new()).map_err(fail)?;
        let now = Instant::now();
        let shared = Rc::new(Shared {
            slice_end: Cell::new(now),
            deadline: Cell::new(now + limits.time),
            stop: Cell::new(false),
            halted: Cell::new(None),
            pause_asked: Cell::new(None),
            prints: RefCell::new(Vec::new()),
            dropped: Cell::new(0),
            time_limit: limits.time,
        });
        let g = lua.globals();
        let sh = shared.clone();
        let out = lua
            .create_function(move |_, s: mlua::String| {
                let mut p = sh.prints.borrow_mut();
                if p.len() >= MAX_OUTPUT {
                    sh.dropped.set(sh.dropped.get() + 1);
                } else {
                    p.push(clip_line(&s.to_string_lossy()));
                }
                Ok(())
            })
            .map_err(fail)?;
        g.raw_set("CALL_MARK", CALL).map_err(fail)?;
        let names = lua.create_sequence_from(tools.iter().copied()).map_err(fail)?;
        g.raw_set("TOOLS", names).map_err(fail)?;
        let table = g.get::<mlua::Table>("table").map_err(fail)?;
        let pack = lua.load("return function(...) return {n = select('#', ...), ...} end").eval::<mlua::Function>().map_err(fail)?;
        lua.load(PRELUDE)
            .set_name("=prelude")
            .call::<()>((out, g.get::<LuaValue>("tostring").map_err(fail)?, table.get::<LuaValue>("concat").map_err(fail)?, g.get::<LuaValue>("select").map_err(fail)?, g.get::<LuaValue>("error").map_err(fail)?, pack))
            .map_err(fail)?;
        for k in ["CALL_MARK", "TOOLS"].iter().chain(REMOVED) {
            g.raw_set(*k, LuaValue::Nil).map_err(fail)?;
        }
        // globals and the libraries read-only; a script's own globals stay its own
        lua.sandbox(true).map_err(fail)?;
        let _ = lua.set_memory_limit(limits.memory);
        let sh = shared.clone();
        lua.set_interrupt(move |_| {
            if sh.stop.get() {
                sh.halted.set(Some(Halt::Asked));
                return Err(mlua::Error::runtime("stopped"));
            }
            let now = Instant::now();
            if now >= sh.deadline.get() {
                sh.halted.set(Some(Halt::Time));
                return Err(mlua::Error::runtime("out of time"));
            }
            if now >= sh.slice_end.get() {
                match sh.pause_asked.get() {
                    // (asked before, and still running: a place Luau can't pause in)
                    Some(at) if now.duration_since(at) >= MAX_OVERRUN => {
                        sh.halted.set(Some(Halt::Stuck));
                        return Err(mlua::Error::runtime("can't pause here"));
                    }
                    Some(_) => {}
                    None => sh.pause_asked.set(Some(now)),
                }
                return Ok(VmState::Yield);
            }
            Ok(VmState::Continue)
        });
        let f = lua.load(code).set_name("=script").into_function().map_err(|e| error_of(&e))?;
        let thread = lua.create_thread(f).map_err(fail)?;
        Ok(Engine { lua, thread, shared, used: Duration::ZERO, calls: 0, limits, awaiting: false, refused: None, finished: false })
    }

    /// Runs the script until it asks for an action, its slice (at most `slice`) is used up, it
    /// ends or it fails. `answer`: the answer to the action it asked for last (`Ok`: what the
    /// action gave back; `Err`: why it was refused, raised in the script as an error).
    pub fn resume(&mut self, answer: Option<Result<Value, String>>, slice: Duration) -> Step {
        let until = Instant::now() + slice;
        let mut answer = answer.or_else(|| self.refused.take().map(Err));
        // (a call whose settings can't go to AbleCraft is answered here, in this loop: the script
        // may make the next one at once. Each counts as a call, and one slice end holds for them
        // all - calling itself, a script that caught the errors ran out of stack: #1073)
        loop {
            match self.resume_once(answer.take(), until) {
                Ok(step) => return step,
                Err(why) if Instant::now() >= until => {
                    self.refused = Some(why);
                    return Step::Paused;
                }
                Err(why) => answer = Some(Err(why)),
            }
        }
    }

    /// One resume of the script's coroutine, its slice ending at `until`; `Err`: it made a call
    /// that is refused, and why (the answer to resume it with).
    fn resume_once(&mut self, answer: Option<Result<Value, String>>, until: Instant) -> Result<Step, String> {
        if self.finished {
            return Ok(Step::Done);
        }
        if self.shared.stop.get() {
            return Ok(self.failed(Halt::Asked));
        }
        let left = self.limits.time.saturating_sub(self.used);
        if left.is_zero() {
            return Ok(self.failed(Halt::Time));
        }
        let now = Instant::now();
        self.shared.deadline.set(now + left);
        self.shared.slice_end.set(until.min(now + left));
        self.shared.pause_asked.set(None);
        let args = match (self.awaiting, answer) {
            (true, Some(Ok(v))) => match to_lua(&self.lua, &v, 0) {
                Ok(v) => MultiValue::from_vec(vec![LuaValue::Boolean(true), v]),
                Err(e) => MultiValue::from_vec(vec![LuaValue::Boolean(false), self.lua_string(&format!("the answer could not be read: {e}"))]),
            },
            (true, Some(Err(why))) => MultiValue::from_vec(vec![LuaValue::Boolean(false), self.lua_string(&why)]),
            (true, None) => MultiValue::from_vec(vec![LuaValue::Boolean(false), self.lua_string("no answer")]),
            (false, _) => MultiValue::new(),
        };
        self.awaiting = false;
        let r = self.thread.resume::<MultiValue>(args);
        self.used += now.elapsed();
        // (an interrupt's stop or time-out caught by the script's own pcall still ends it)
        if let Some(h) = self.shared.halted.get() {
            return Ok(self.failed(h));
        }
        let vals = match r {
            Ok(vals) => vals,
            Err(e) => {
                self.finished = true;
                return Ok(Step::Failed(error_of(&e)));
            }
        };
        match self.thread.status() {
            ThreadStatus::Resumable if vals.len() == 3 && matches!(vals.front(), Some(LuaValue::String(s)) if s.as_bytes() == CALL.as_bytes()) => {}
            ThreadStatus::Resumable => return Ok(Step::Paused),
            _ => {
                self.finished = true;
                return Ok(Step::Done);
            }
        }
        self.calls += 1;
        if self.calls > self.limits.calls {
            self.finished = true;
            return Ok(Step::Failed(ScriptError { message: format!("the script called AbleCraft more than {} times; the most is {}", self.limits.calls, self.limits.calls), line: None }));
        }
        self.awaiting = true;
        let mut size = Size::default();
        let mut it = vals.into_iter().skip(1);
        let name = match it.next() {
            Some(LuaValue::String(s)) => size.text(&s).unwrap_or_default(),
            _ => String::new(),
        };
        // (reading the settings is the script's time too: uncounted, a loop of refused calls with
        // a million numbers each went on for minutes past the limit - #1231)
        let reading = Instant::now();
        let settings = it.next().map(|v| from_lua(v, 0, &mut size));
        self.used += reading.elapsed();
        match settings {
            None | Some(Ok(Value::Null)) => Ok(Step::Call { name, args: Value::Object(Default::default()) }),
            Some(Ok(args)) => Ok(Step::Call { name, args }),
            Some(Err(why)) => Err(format!("app.{}: {why}", clip_line(&name))),
        }
    }

    /// Adds time spent outside the script on its behalf (the action it called).
    pub fn charge(&mut self, d: Duration) {
        self.used += d;
    }

    /// Asks the script to stop: it stops at its next resume, or at once if it is running.
    pub fn stop(&self) {
        self.shared.stop.set(true);
    }

    /// The lines it printed since the last call (and how many it printed past the most kept).
    pub fn take_prints(&self) -> (Vec<String>, usize) {
        (std::mem::take(&mut *self.shared.prints.borrow_mut()), self.shared.dropped.replace(0))
    }

    /// Time used so far.
    pub fn used(&self) -> Duration {
        self.used
    }

    fn lua_string(&self, s: &str) -> LuaValue {
        self.lua.create_string(s).map(LuaValue::String).unwrap_or(LuaValue::Nil)
    }

    fn failed(&mut self, h: Halt) -> Step {
        self.finished = true;
        Step::Failed(ScriptError {
            message: match h {
                Halt::Asked => "Stopped.".into(),
                Halt::Stuck => "The script was stopped: it ran on inside a sort comparison, a gsub function or a metatable function, where it can't pause to let the window work. Do long work outside them.".into(),
                Halt::Time => format!("The script ran out of time (it may run {} s): an endless loop?", self.shared.time_limit.as_secs_f64()),
            },
            line: None,
        })
    }
}

/// A line cut to `MAX_LINE` characters.
fn clip_line(s: &str) -> String {
    if s.chars().count() <= MAX_LINE {
        return s.to_string();
    }
    let mut t: String = s.chars().take(MAX_LINE).collect();
    t.push('\u{2026}');
    t
}

/// An mlua error as the person reads it: the message without Luau's traceback, and the
/// script's line it names.
fn error_of(e: &mlua::Error) -> ScriptError {
    let mut e = e;
    // (the cause of an error raised in a callback or with context)
    loop {
        match e {
            mlua::Error::CallbackError { cause, .. } => e = cause,
            mlua::Error::WithContext { cause, .. } => e = cause,
            _ => break,
        }
    }
    let text = match e {
        mlua::Error::MemoryError(_) => return ScriptError { message: "The script used too much memory and was stopped.".into(), line: None },
        mlua::Error::SyntaxError { message, .. } => message.clone(),
        mlua::Error::RuntimeError(m) => m.clone(),
        other => other.to_string(),
    };
    // (cut first: a script can raise as much text as its memory holds - #1428)
    let mut end = text.len().min(MAX_ERROR);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let text = text[..end].split("\nstack traceback").next().unwrap_or("").trim().to_string();
    let (line, msg) = script_line(&text);
    ScriptError { message: msg, line }
}

/// "script:12: what" → (12, "what"); also with Luau's `[string "script"]:12:` form. The last
/// "script:N:" names the line (an error raised by `error(msg, 2)` carries the caller's).
fn script_line(text: &str) -> (Option<usize>, String) {
    // the line a place at the start of what is left names, and the text after it
    let place = |text: &str| -> Option<(usize, usize)> {
        ["script:", "[string \"script\"]:"].iter().find_map(|tag| {
            // (at its start: a place in the script's own words isn't where it stopped - #1768)
            let from = text.starts_with(tag).then_some(tag.len())?;
            let digits = text[from..].bytes().take_while(u8::is_ascii_digit).count();
            let n = text[from..from + digits].parse::<usize>().ok()?;
            text[from + digits..].starts_with(':').then_some((n, from + digits + 1))
        })
    };
    // (an error passed up again keeps its first place: "script:3: script:9: x"; one after the
    // other in a loop, however many a script puts there - a call each ended AbleCraft: #1428)
    let (mut rest, mut line) = (text.trim(), None);
    while let Some((n, after)) = place(rest) {
        line = Some(n);
        rest = rest[after..].trim();
    }
    (line, rest.to_string())
}

/// A JSON value as a Luau value (objects as tables with string keys, arrays from 1).
fn to_lua(lua: &Lua, v: &Value, depth: usize) -> mlua::Result<LuaValue> {
    if depth > MAX_DEPTH {
        return Err(mlua::Error::runtime("too deeply nested"));
    }
    Ok(match v {
        Value::Null => LuaValue::Nil,
        Value::Bool(b) => LuaValue::Boolean(*b),
        Value::Number(n) => LuaValue::Number(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => LuaValue::String(lua.create_string(s)?),
        Value::Array(a) => {
            let t = lua.create_table_with_capacity(a.len(), 0)?;
            for (i, x) in a.iter().enumerate() {
                t.raw_set(i + 1, to_lua(lua, x, depth + 1)?)?;
            }
            LuaValue::Table(t)
        }
        Value::Object(o) => {
            let t = lua.create_table_with_capacity(0, o.len())?;
            for (k, x) in o {
                t.raw_set(k.as_str(), to_lua(lua, x, depth + 1)?)?;
            }
            LuaValue::Table(t)
        }
    })
}

/// How much of a call's settings has been read: its values, and the bytes of its text.
#[derive(Default)]
struct Size {
    nodes: usize,
    text: usize,
}

impl Size {
    /// A Luau string copied out, while the call's text is within `MAX_TEXT`.
    fn text(&mut self, s: &mlua::String) -> Result<String, String> {
        self.text = self.text.saturating_add(s.as_bytes().len());
        if self.text > MAX_TEXT {
            return Err(format!("the settings hold more than {} MB of text", MAX_TEXT >> 20));
        }
        Ok(s.to_string_lossy())
    }
}

/// A Luau value as JSON: a table with keys 1..n is an array, any other an object; numbers must
/// be finite; functions and other things a script holds can't go.
fn from_lua(v: LuaValue, depth: usize, size: &mut Size) -> Result<Value, String> {
    size.nodes += 1;
    if depth > MAX_DEPTH || size.nodes > MAX_NODES {
        return Err("the settings are too big or too deeply nested".into());
    }
    let num = |f: f64| serde_json::Number::from_f64(f).map(Value::Number).ok_or_else(|| "a number is not finite (NaN or infinite)".to_string());
    Ok(match v {
        LuaValue::Nil => Value::Null,
        LuaValue::Boolean(b) => Value::Bool(b),
        LuaValue::Integer(i) => Value::from(i),
        LuaValue::Number(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => Value::from(f as i64),
        LuaValue::Number(f) => num(f)?,
        LuaValue::String(s) => Value::String(size.text(&s)?),
        LuaValue::Table(t) => {
            let n = t.raw_len();
            let mut pairs: Vec<(LuaValue, LuaValue)> = Vec::new();
            for kv in t.pairs::<LuaValue, LuaValue>() {
                pairs.push(kv.map_err(|e| e.to_string())?);
                if pairs.len() > MAX_NODES {
                    return Err("the settings are too big".into());
                }
            }
            let is_seq = |k: &LuaValue| match k {
                LuaValue::Integer(i) => *i >= 1 && (*i as usize) <= n,
                LuaValue::Number(f) => f.fract() == 0.0 && *f >= 1.0 && (*f as usize) <= n,
                _ => false,
            };
            if n > 0 && pairs.len() == n && pairs.iter().all(|(k, _)| is_seq(k)) {
                let mut out = vec![Value::Null; n];
                for (k, x) in pairs {
                    let i = match k {
                        LuaValue::Integer(i) => i as usize,
                        LuaValue::Number(f) => f as usize,
                        _ => continue,
                    };
                    out[i - 1] = from_lua(x, depth + 1, size)?;
                }
                Value::Array(out)
            } else {
                let mut o = serde_json::Map::new();
                for (k, x) in pairs {
                    let key = match k {
                        LuaValue::String(s) => size.text(&s)?,
                        LuaValue::Integer(i) => i.to_string(),
                        LuaValue::Number(f) => f.to_string(),
                        _ => return Err("a table key must be a name or a number".into()),
                    };
                    o.insert(key, from_lua(x, depth + 1, size)?);
                }
                Value::Object(o)
            }
        }
        other => return Err(format!("a {} can't be passed to AbleCraft", other.type_name())),
    })
}

/// Who wrote a line of the script.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Author {
    Person,
    Assistant,
}

impl Author {
    pub fn word(self) -> &'static str {
        match self {
            Author::Person => "person",
            Author::Assistant => "assistant",
        }
    }
}

/// What an assistant's write did.
#[derive(Debug, PartialEq)]
pub enum Write {
    /// The text is the assistant's version now.
    Done { version: u64 },
    /// The person changed the text since the version the assistant read: nothing was
    /// overwritten. Here is the text as it is now.
    Conflict { version: u64, text: String },
    /// Put beside the person's text, for them to use or dismiss.
    Beside,
}

/// The script both write into: its text, who last wrote each line, and a version that goes up
/// with every change, so an assistant's write never lands over what the person typed since it
/// last read the text.
#[derive(Clone, Debug)]
pub struct Doc {
    pub text: String,
    /// One per line of `text`: who changed it last.
    pub authors: Vec<Option<Author>>,
    pub version: u64,
    /// The version of the person's latest change.
    pub person_version: u64,
    /// An assistant's version that met a change of the person's, shown beside theirs.
    pub proposal: Option<String>,
}

impl Default for Doc {
    fn default() -> Self {
        Doc::new("")
    }
}

impl Doc {
    pub fn new(text: &str) -> Doc {
        // (counted from the time now, so a version read from an earlier document - before a restart,
        // or before New - is never one of this one's: counted from 0, an old 400 passed for newer
        // than what the person had typed since - #1228)
        let version = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Doc { text: text.to_string(), authors: vec![None; line_count(text)], version, person_version: 0, proposal: None }
    }

    /// The person's editor changed the text.
    pub fn person_edit(&mut self, new: String) {
        if new == self.text {
            return;
        }
        self.set(new, Author::Person);
        self.person_version = self.version;
    }

    /// An assistant writes the whole text. `read`: the version it read the text at. Unless
    /// `beside`, it lands only when the person changed nothing since then; else it is a
    /// conflict and the text stays the person's.
    pub fn assistant_write(&mut self, new: &str, read: Option<u64>, beside: bool) -> Result<Write, String> {
        if new.len() > MAX_CODE {
            return Err(format!("the script is {} KB long; the most is {} KB", new.len() / 1024, MAX_CODE / 1024));
        }
        if beside {
            self.proposal = Some(new.to_string());
            return Ok(Write::Beside);
        }
        let person_changed = match read {
            // (nor from a version this text never had)
            Some(v) => self.person_version > v || v > self.version,
            // (no version read: only into a script the person never wrote in)
            None => self.person_version > 0 && !self.text.trim().is_empty(),
        };
        if person_changed {
            return Ok(Write::Conflict { version: self.version, text: self.text.clone() });
        }
        self.set(new.to_string(), Author::Assistant);
        Ok(Write::Done { version: self.version })
    }

    /// The person takes the assistant's version put beside theirs (its lines stay marked as
    /// the assistant's).
    pub fn use_proposal(&mut self) {
        if let Some(p) = self.proposal.take() {
            self.set(p, Author::Assistant);
            self.person_version = self.version;
        }
    }

    /// The whole text replaced (a saved script opened): nobody's lines. (An assistant's version put
    /// beside was for the script before: Use It put it over this one - #1519.)
    pub fn replace(&mut self, text: &str) {
        self.proposal = None;
        self.text = text.to_string();
        self.authors = vec![None; line_count(text)];
        self.version += 1;
        self.person_version = self.version;
    }

    fn set(&mut self, new: String, who: Author) {
        self.authors = line_authors(&self.text, &self.authors, &new, who);
        self.text = new;
        self.version += 1;
    }
}

fn line_count(s: &str) -> usize {
    s.split('\n').count()
}

/// The authors of `new`'s lines: a line kept from `old` keeps its author, a changed or new
/// one is `who`'s. (The lines the two share at the start and the end are kept; between them, the
/// longest run in common, when it is small enough to find quickly.)
fn line_authors(old: &str, old_authors: &[Option<Author>], new: &str, who: Author) -> Vec<Option<Author>> {
    let a: Vec<&str> = old.split('\n').collect();
    let b: Vec<&str> = new.split('\n').collect();
    let author = |i: usize| old_authors.get(i).copied().flatten();
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (am, bm) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    let mut out: Vec<Option<Author>> = (0..pre).map(author).collect();
    if am.len() * bm.len() <= 4_000_000 {
        // the longest common run of lines, from the end
        let (n, m) = (am.len(), bm.len());
        let mut t = vec![0u32; (n + 1) * (m + 1)];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                t[i * (m + 1) + j] = if am[i] == bm[j] { t[(i + 1) * (m + 1) + j + 1] + 1 } else { t[(i + 1) * (m + 1) + j].max(t[i * (m + 1) + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while j < m {
            if i < n && am[i] == bm[j] {
                out.push(author(pre + i));
                i += 1;
                j += 1;
            } else if i < n && t[(i + 1) * (m + 1) + j] >= t[i * (m + 1) + j + 1] {
                i += 1;
            } else {
                out.push(Some(who));
                j += 1;
            }
        }
    } else {
        out.extend(bm.iter().map(|_| Some(who)));
    }
    out.extend((a.len() - suf..a.len()).map(author));
    out
}

/// The kinds of words the editor colours.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tok {
    Plain,
    Keyword,
    Builtin,
    /// `app` and its calls.
    App,
    Str,
    Num,
    Comment,
}

const KEYWORDS: &[&str] = &["and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while", "continue"];
const BUILTINS: &[&str] = &["print", "math", "string", "table", "utf8", "bit32", "buffer", "vector", "ipairs", "pairs", "next", "select", "type", "typeof", "tostring", "tonumber", "error", "assert", "pcall", "xpcall", "unpack", "rawget", "rawset", "rawequal", "rawlen", "setmetatable", "getmetatable"];

/// Splits Luau source into coloured pieces (byte ranges). Unfinished strings and comments run
/// to the end of their line (or of the text), as the editor shows them while they are typed.
pub fn tokens(src: &str) -> Vec<(std::ops::Range<usize>, Tok)> {
    let b = src.as_bytes();
    let mut out: Vec<(std::ops::Range<usize>, Tok)> = Vec::new();
    let mut i = 0;
    // "[[" or "[==[" at `at`: the closing bracket
    let long = |at: usize| -> Option<String> {
        if b.get(at) != Some(&b'[') {
            return None;
        }
        let eq = b[at + 1..].iter().take_while(|&&c| c == b'=').count();
        (b.get(at + 1 + eq) == Some(&b'[')).then(|| format!("]{}]", "=".repeat(eq)))
    };
    while i < b.len() {
        let c = b[i];
        let start = i;
        let kind = if c == b'-' && b.get(i + 1) == Some(&b'-') {
            i += 2;
            match long(i) {
                Some(close) => i = src[i..].find(&close).map(|k| i + k + close.len()).unwrap_or(b.len()),
                None => i = src[i..].find('\n').map(|k| i + k).unwrap_or(b.len()),
            }
            Tok::Comment
        } else if c == b'"' || c == b'\'' || c == b'`' {
            i += 1;
            while i < b.len() && b[i] != c && b[i] != b'\n' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i = (i + 1).min(b.len());
            Tok::Str
        } else if let Some(close) = long(i) {
            i = src[i..].find(&close).map(|k| i + k + close.len()).unwrap_or(b.len());
            Tok::Str
        } else if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || b[i] == b'_' || ((b[i] == b'+' || b[i] == b'-') && matches!(b[i - 1], b'e' | b'E'))) {
                i += 1;
            }
            Tok::Num
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let w = &src[start..i];
            let after_dot = start > 0 && b[start - 1] == b'.' && (start < 2 || b[start - 2] != b'.');
            // (a name after `app.`: the dot was coloured as app's already)
            let app_call = after_dot && matches!(out.last(), Some((r, Tok::App)) if r.end == start);
            if w == "app" || app_call {
                Tok::App
            } else if after_dot {
                Tok::Plain
            } else if KEYWORDS.contains(&w) {
                Tok::Keyword
            } else if BUILTINS.contains(&w) {
                Tok::Builtin
            } else {
                Tok::Plain
            }
        } else if c == b'.' && matches!(out.last(), Some((r, Tok::App)) if r.end == i) && b.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic() || *n == b'_') {
            // (the dot of `app.name`)
            i += 1;
            Tok::App
        } else {
            // (a whole character, never half of one)
            i += src[i..].chars().next().map(char::len_utf8).unwrap_or(1);
            Tok::Plain
        };
        match out.last_mut() {
            Some((r, k)) if *k == kind && r.end == start => r.end = i,
            _ => out.push((start..i, kind)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `code` to its end, answering each call with `answer`; the steps' calls, and the end.
    fn run_with(code: &str, limits: Limits, mut answer: impl FnMut(&str, &Value) -> Result<Value, String>) -> (Vec<(String, Value)>, Step, Engine) {
        let mut e = Engine::new(code, &["add_track", "set_info", "set_mix"], limits).expect("it compiles");
        let mut calls = vec![];
        let mut reply = None;
        loop {
            match e.resume(reply.take(), Duration::from_millis(5)) {
                Step::Call { name, args } => {
                    reply = Some(answer(&name, &args));
                    calls.push((name, args));
                }
                Step::Paused => {}
                end => return (calls, end, e),
            }
        }
    }

    /// A script's calls reach the host with their settings, and the host's answers come back:
    /// tables as tables, a refusal as an error on the line that called.
    #[test]
    fn calls_go_to_the_host_and_answers_come_back() {
        let code = "local info = app.info()\nfor i, t in ipairs(info.tracks) do\n  app.set_mix{track = t.track, pan = (i - 1) / 2}\nend\nprint('tracks', #info.tracks)\napp.add_track{name = 'Bad'}\n";
        let (calls, end, e) = run_with(code, Limits::default(), |name, _| match name {
            "set_info" => Ok(serde_json::json!({"tracks": [{"track": 0}, {"track": 1}]})),
            "add_track" => Err("no room".into()),
            _ => Ok(Value::String("ok".into())),
        });
        let names: Vec<&str> = calls.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["set_info", "set_mix", "set_mix", "add_track"]);
        assert_eq!(calls[2].1, serde_json::json!({"track": 1, "pan": 0.5}));
        match end {
            Step::Failed(err) => {
                assert_eq!(err.line, Some(6), "{err:?}");
                assert!(err.message.contains("no room"), "{err:?}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(e.take_prints().0, ["tracks\t2"]);
    }

    /// An error whose text is one place after another, a million of them, is an error like any
    /// other: each was a call deeper, and AbleCraft ended with the Set unsaved (#1428).
    #[test]
    fn a_huge_error_is_only_an_error() {
        for code in ["error(string.rep('script:1:', 1000000))", "error(string.rep('script:1: ', 900000) .. 'x', 0)", "error(string.rep('[string \"script\"]:1:', 400000))", "error(string.rep('\u{e9}', 4000000))"] {
            // (on a small stack, as the window's thread is on Windows)
            let end = std::thread::Builder::new().stack_size(1 << 20).spawn(move || run_with(code, Limits::default(), |_, _| Ok(Value::Null)).1).unwrap().join().unwrap();
            match end {
                Step::Failed(err) => {
                    assert_eq!(err.line, Some(1), "{code}: {}", err.message.chars().take(80).collect::<String>());
                    assert!(err.message.len() <= MAX_ERROR, "{code}: {}", err.message.len());
                }
                other => panic!("{code}: {other:?}"),
            }
        }
        // (a place in the script's own words isn't where it stopped, and nothing of them is lost - #1768)
        let code = "\n\n\nerror('could not use the result of script:3: no clips')";
        match run_with(code, Limits::default(), |_, _| Ok(Value::Null)).1 {
            Step::Failed(err) => assert_eq!((err.line, err.message.as_str()), (Some(4), "could not use the result of script:3: no clips")),
            other => panic!("{other:?}"),
        }
        let code = "local ok, e = pcall(function() error('first') end)\nerror(e, 0)";
        assert!(matches!(run_with(code, Limits::default(), |_, _| Ok(Value::Null)).1, Step::Failed(err) if err.line == Some(1) && err.message == "first"));
        // (the innermost place is still the line named)
        assert_eq!(script_line("script:3: script:9: x"), (Some(9), "x".into()));
        assert_eq!(script_line("[string \"script\"]:12: bad"), (Some(12), "bad".into()));
        assert_eq!(script_line("script: no place"), (None, "script: no place".into()));
    }

    /// An endless loop is stopped by the time limit, in slices that each give the window back;
    /// a pcall can't keep it going; and Stop ends a script that is still running.
    #[test]
    fn an_endless_loop_is_stopped() {
        let limits = Limits { time: Duration::from_millis(300), ..Default::default() };
        let mut e = Engine::new("while true do end", &[], limits).unwrap();
        let mut pauses = 0;
        let end = loop {
            match e.resume(None, Duration::from_millis(10)) {
                Step::Paused => pauses += 1,
                other => break other,
            }
        };
        // (each gives the window back; how many fit into the limit is the computer's business)
        assert!(pauses >= 1, "it ran in slices: {pauses}");
        assert!(matches!(&end, Step::Failed(err) if err.message.contains("out of time")), "{end:?}");
        // a pcall around the loop catches the error, but the run still ends
        let mut e = Engine::new("while true do pcall(function() while true do end end) end", &[], limits).unwrap();
        let end = loop {
            match e.resume(None, Duration::from_millis(10)) {
                Step::Paused => {}
                other => break other,
            }
        };
        assert!(matches!(&end, Step::Failed(err) if err.message.contains("out of time")), "{end:?}");
        // Stop
        let mut e = Engine::new("local n = 0 while true do n += 1 end", &[], Limits::default()).unwrap();
        assert!(matches!(e.resume(None, Duration::from_millis(5)), Step::Paused));
        e.stop();
        assert!(matches!(e.resume(None, Duration::from_millis(5)), Step::Failed(err) if err.message == "Stopped."));
    }

    /// A script that takes all the memory it can is stopped at the limit (the program's own
    /// memory stays safe), with a message saying so.
    #[test]
    fn a_memory_hog_is_stopped() {
        let limits = Limits { memory: 16 << 20, ..Default::default() };
        let (_, end, _) = run_with("local t = {}\nwhile true do t[#t + 1] = string.rep('x', 100000) .. #t end", limits, |_, _| Ok(Value::Null));
        assert!(matches!(&end, Step::Failed(err) if err.message.contains("too much memory")), "{end:?}");
        // a pcall can't swallow it for good either: the loop ends with the limit still reached
        let (_, end, _) = run_with("local t = {}\nwhile true do pcall(function() t[#t + 1] = string.rep('y', 100000) .. #t end) end", Limits { time: Duration::from_secs(2), ..limits }, |_, _| Ok(Value::Null));
        assert!(matches!(&end, Step::Failed(_)), "{end:?}");
    }

    /// Files, the network, programs and loading code are out of reach: the globals that would
    /// give them are gone, and the libraries can't be changed to bring them back.
    #[test]
    fn files_network_and_programs_are_out_of_reach() {
        for (code, what) in [
            ("return require('x')", "require"),
            ("return loadstring('return 1')()", "loadstring"),
            ("return io.open('x')", "io"),
            ("return os.execute('calc')", "os"),
            ("return os.remove('x')", "os"),
            ("return debug.getinfo(1)", "debug"),
            ("return getfenv(1)", "getfenv"),
            ("return load('return 1')", "load"),
            ("return dofile('x')", "dofile"),
            ("return coroutine.yield('\\0call', 'add_track', {})", "coroutine"),
            ("string.rep = nil", "a read-only library"),
            ("collectgarbage('collect')", "collectgarbage"),
        ] {
            let (calls, end, _) = run_with(code, Limits::default(), |_, _| Ok(Value::Null));
            assert!(calls.is_empty(), "{what}: no call got through");
            assert!(matches!(end, Step::Failed(_)), "{what}: refused, got {end:?}");
        }
        // what scripts do need still works
        let (_, end, e) = run_with("print(math.floor(2.5), string.upper('a'), #table.concat({'x','y'}), utf8.char(65))", Limits::default(), |_, _| Ok(Value::Null));
        assert!(matches!(end, Step::Done), "{end:?}");
        assert_eq!(e.take_prints().0, ["2\tA\t2\tA"]);
    }

    /// Calls whose settings can't go to AbleCraft, caught and made again and again, don't use up
    /// the stack: each is answered in turn, counts as a call, and the slice still ends (#1073).
    #[test]
    fn refused_calls_dont_use_up_the_stack() {
        // (on a small stack, where nesting would show early)
        let run = || {
            let mut e = Engine::new("while true do pcall(app.set_mix, {track = print}) end", &["set_mix"], Limits { calls: 200_000, ..Default::default() }).unwrap();
            let mut paused = 0;
            loop {
                let t0 = Instant::now();
                match e.resume(None, Duration::from_millis(5)) {
                    Step::Paused => paused += 1,
                    Step::Failed(err) => return (paused, err.message),
                    other => panic!("{other:?}"),
                }
                assert!(t0.elapsed() < Duration::from_secs(2), "the slice ends");
            }
        };
        let (paused, why) = std::thread::Builder::new().stack_size(1 << 20).spawn(run).unwrap().join().unwrap();
        assert!(paused > 0, "it ran in slices");
        assert!(why.contains("more than 200000 times") || why.contains("out of time"), "{why}");
    }

    /// One long string put in the settings many times is refused before it is copied out each
    /// time: it costs Luau nothing, but took the computer's memory out here (#1074).
    #[test]
    fn a_calls_text_is_limited() {
        let code = "local s = string.rep('x', 1e6)\nlocal t = {}\nfor i = 1, 60 do t[i] = s end\napp.set_mix{track = 0, x = t}";
        let (calls, end, _) = run_with(code, Limits::default(), |_, _| Ok(Value::Null));
        assert!(calls.is_empty(), "the call never reached AbleCraft");
        assert!(matches!(&end, Step::Failed(err) if err.message.contains("MB of text") && err.line == Some(4)), "{end:?}");
        // (keys count too)
        let (_, end, _) = run_with("local t = {}\nfor i = 1, 9 do t[string.rep('k', 600000) .. i] = 1 end\napp.set_mix(t)", Limits::default(), |_, _| Ok(Value::Null));
        assert!(matches!(&end, Step::Failed(err) if err.message.contains("MB of text")), "{end:?}");
    }

    /// A loop where Luau can't pause (a sort comparison) is ended soon after its slice, not at
    /// the time limit: the window waits meanwhile (#1078).
    #[test]
    fn a_loop_that_cant_pause_gives_the_window_back() {
        for code in ["table.sort({2, 1}, function(a, b) while true do end end)", "string.gsub('x', 'x', function() while true do end end)", "local t = setmetatable({}, {__index = function() while true do end end})\nprint(t.x)"] {
            let mut e = Engine::new(code, &[], Limits::default()).unwrap();
            // (on a busy computer a slice can end before the loop is reached, as the first one here, of no
            // time, does in the sort and the gsub: the script goes on in the next - #1919)
            let mut slice = Duration::ZERO;
            let end = loop {
                let t0 = Instant::now();
                let step = e.resume(None, slice);
                assert!(t0.elapsed() < Duration::from_secs(3), "{code}: {:?}", t0.elapsed());
                if !matches!(step, Step::Paused) {
                    break step;
                }
                slice = Duration::from_millis(10);
            };
            assert!(matches!(&end, Step::Failed(err) if err.message.contains("can't pause")), "{code}: {end:?}");
        }
        // (a sort that is only a little long is fine)
        let (_, end, _) = run_with("local t = {}\nfor i = 1, 5000 do t[i] = (i * 7919) % 50021 end\ntable.sort(t, function(a, b) return a < b end)\nprint(t[1])", Limits::default(), |_, _| Ok(Value::Null));
        assert!(matches!(end, Step::Done), "{end:?}");
    }

    /// Too many calls end the run; a value that can't go to AbleCraft is an error in the script.
    #[test]
    fn calls_and_values_are_limited() {
        let (calls, end, _) = run_with("for i = 1, 100 do app.set_mix{track = 0} end", Limits { calls: 10, ..Default::default() }, |_, _| Ok(Value::Null));
        assert_eq!(calls.len(), 10);
        assert!(matches!(&end, Step::Failed(err) if err.message.contains("more than 10")), "{end:?}");
        let (calls, end, _) = run_with("app.set_mix{track = 0, pan = 0/0}", Limits::default(), |_, _| Ok(Value::Null));
        assert!(calls.is_empty());
        assert!(matches!(&end, Step::Failed(err) if err.message.contains("not finite") && err.line == Some(1)), "{end:?}");
        let (_, end, _) = run_with("app.set_mix{track = print}", Limits::default(), |_, _| Ok(Value::Null));
        assert!(matches!(&end, Step::Failed(err) if err.message.contains("function")), "{end:?}");
    }

    /// A syntax error names its line before anything runs.
    #[test]
    fn a_syntax_error_names_its_line() {
        let err = Engine::new("local x = 1\nif x then\nprint(x)\n", &[], Limits::default()).err().expect("an error");
        assert!(err.line.is_some_and(|l| l >= 3), "{err:?}");
        assert_eq!(script_line("script:12: script:9: boom"), (Some(9), "boom".into()));
        assert_eq!(script_line("[string \"script\"]:4: x"), (Some(4), "x".into()));
    }

    /// The assistant's write never overwrites what the person typed since it read the text: it
    /// gets the person's text back to read first, or puts its version beside; lines keep who
    /// wrote them.
    #[test]
    fn the_assistants_write_does_not_overwrite_the_persons_typing() {
        let mut d = Doc::new("");
        d.person_edit("local a = 1\nprint(a)".into());
        let read = d.version;
        // the assistant read it, changed the second line: it lands
        assert_eq!(d.assistant_write("local a = 1\nprint(a * 2)", Some(read), false), Ok(Write::Done { version: read + 1 }));
        assert_eq!(d.authors, [Some(Author::Person), Some(Author::Assistant)]);
        // the person types; the assistant writes from the version it read before
        let read = d.version;
        d.person_edit("local a = 1\nprint(a * 2)\n-- mine".into());
        let w = d.assistant_write("print('all mine')", Some(read), false).unwrap();
        assert_eq!(w, Write::Conflict { version: d.version, text: "local a = 1\nprint(a * 2)\n-- mine".into() });
        assert_eq!(d.text, "local a = 1\nprint(a * 2)\n-- mine", "the person's typing stays");
        // no version given: only into a script the person never wrote in
        assert!(matches!(d.assistant_write("x", None, false).unwrap(), Write::Conflict { .. }));
        // beside it: shown next to theirs, taken only when they choose it
        assert_eq!(d.assistant_write("print('all mine')", Some(read), true), Ok(Write::Beside));
        assert_eq!(d.text, "local a = 1\nprint(a * 2)\n-- mine");
        d.use_proposal();
        assert_eq!(d.text, "print('all mine')");
        assert_eq!(d.authors, [Some(Author::Assistant)]);
        // the assistant may write over its own lines from an older read
        let read = d.version;
        d.assistant_write("print(1)", Some(read), false).unwrap();
        assert!(matches!(d.assistant_write("print(2)", Some(read), false).unwrap(), Write::Done { .. }));
    }

    /// The time taken reading a call's settings counts towards the script's limit, whether the
    /// call is refused for them or goes on: a million numbers in each call took far longer than
    /// the script itself, and the limit never came (#1231).
    #[test]
    fn reading_a_calls_settings_counts_as_the_scripts_time() {
        for (args, refused) in [("{a = t, b = print}", true), ("{a = t}", false)] {
            // (one table built once, then asked with again and again)
            let code = format!("local t = {{}}\nfor i = 1, 60000 do t[i] = i end\nfor i = 1, 40 do pcall(app.set_mix, {args}) end");
            let t0 = Instant::now();
            let mut outside = Duration::ZERO;
            let mut e = Engine::new(&code, &["set_mix"], Limits::default()).unwrap();
            let (mut reply, mut calls) = (None, 0);
            loop {
                match e.resume(reply.take(), Duration::from_secs(5)) {
                    Step::Call { args, .. } => {
                        // (letting go of what was read is the host's)
                        let t = Instant::now();
                        drop(args);
                        reply = Some(Ok(Value::Null));
                        calls += 1;
                        outside += t.elapsed();
                    }
                    Step::Paused => {}
                    Step::Done => break,
                    end => panic!("{args}: {end:?}"),
                }
            }
            assert_eq!(calls == 0, refused, "{args}");
            let whole = t0.elapsed() - outside;
            assert!(e.used() > whole.mul_f64(0.6), "{args}: {:?} counted of {whole:?}", e.used());
        }
    }

    /// The editor's colours: keywords, strings, comments, numbers and `app`'s calls.
    #[test]
    fn the_editor_colours_luau() {
        let src = "local n = 1.5e3 -- count\nprint(\"hi\", app.add_track{}) --[[ long\n]] x = [[s]]";
        let kinds: Vec<(&str, Tok)> = tokens(src).into_iter().filter(|(_, k)| *k != Tok::Plain).map(|(r, k)| (&src[r], k)).collect();
        assert_eq!(
            kinds,
            [("local", Tok::Keyword), ("1.5e3", Tok::Num), ("-- count", Tok::Comment), ("print", Tok::Builtin), ("\"hi\"", Tok::Str), ("app.add_track", Tok::App), ("--[[ long\n]]", Tok::Comment), ("[[s]]", Tok::Str)]
                .iter()
                .map(|(s, k)| (*s, *k))
                .collect::<Vec<_>>()
        );
        // every byte covered once, on character boundaries, also with non-ASCII text
        let src = "print('héllo') -- ünïcode\n\"open";
        let t = tokens(src);
        assert_eq!(t.first().map(|(r, _)| r.start), Some(0));
        assert!(t.windows(2).all(|w| w[0].0.end == w[1].0.start));
        assert_eq!(t.last().map(|(r, _)| r.end), Some(src.len()));
        assert!(t.iter().all(|(r, _)| src.is_char_boundary(r.start) && src.is_char_boundary(r.end)));
    }
}
