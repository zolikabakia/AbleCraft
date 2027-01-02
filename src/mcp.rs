//! `ablecraft --mcp [FOLDER]`: AbleCraft as an MCP server (Model Context Protocol) over standard
//! input and output, on craft-libs' `craft-mcp-server` (JSON-RPC 2.0; MCP 2025-06-18, and the
//! older 2025-03-26 and 2024-11-05 when a client asks for them). An AI assistant that starts it
//! (Claude Desktop, an IDE...) can build a Set: tracks with AbleCraft's own sounds, clips and
//! notes in the Session and the Arrangement, mixing, the tempo and key, undo, and saving and
//! exporting audio.
//!
//! The Set lives in this process; nothing is drawn. Files are written only inside FOLDER
//! (default: AbleCraft's folder, `MCP/`), by plain relative names, and Sets are opened only from
//! there too. Standard output carries only the protocol; the log goes to standard error and the
//! log file.

use crate::model::*;
use craft_mcp_server::{Effect, Info, Options, Server, Tools, object, string, text_result, tool};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The furthest bar an assistant may place a clip at (add_clip): about half an hour at 120 BPM
/// in 4/4 (an export is held to `MAX_EXPORT_MINUTES` besides, whatever the tempo).
const MAX_BAR: f64 = 998.0;

/// The longest Arrangement an assistant may export, in minutes (stereo; a 5.1 Set a third).
const MAX_EXPORT_MINUTES: f64 = 20.0;

/// The Set an assistant works on, its undo steps, and the folder it may write in.
pub struct Studio {
    pub(crate) song: Song,
    pub(crate) undo: Vec<Song>,
    dir: PathBuf,
    /// Working on the Set open in the app (src/mcp_live.rs) rather than one of its own: the
    /// app swaps its Set in for each call, keeps the undo steps, and plays what `transport` asks.
    pub(crate) live: bool,
    /// The last call changed or replaced the Set.
    pub(crate) changed: bool,
    /// What the last `transport` call asked for: play (true) or stop, and a bar to move to.
    pub(crate) transport: Option<(Option<bool>, Option<f64>)>,
    /// The last call replaced the Set (new_set, load_demo, open_set): the app then keeps it as
    /// an unsaved Set with no file (so Ctrl+S never writes it over the person's), and the Set
    /// before as an undo step.
    pub(crate) replaced: bool,
}

/// The permission level each tool needs: 0 read only, 1 play & navigate, 2 edit, 3 files
/// (opening, saving, exporting); `None` for a tool AbleCraft doesn't have.
pub fn tool_level(name: &str) -> Option<u8> {
    Some(match name {
        "set_info" | "list_sounds" | "live_state" | "wait_for_change" | "list_commands" => 0,
        // (the Script window, src/scriptview.rs: reading it and its output changes nothing; a
        // trial run changes nothing either - src/mcp_live.rs call_level)
        "script_read" | "script_output" => 0,
        // (run_command: each action has its own level - src/mcp_live.rs command_level)
        "transport" | "launch" | "select" | "run_command" => 1,
        "new_set" | "load_demo" | "set_tempo_key" | "add_track" | "add_device" | "set_device_control" | "reset_device" | "map_modulator" | "add_clip" | "set_clip_notes" | "set_clip" | "set_mix" | "undo" => 2,
        // (writing the person's script, and running it: a script edits the Set, at most as an
        // Edit-level assistant can - it can't reach files)
        "script_write" | "script_run" => 2,
        "open_set" | "save_set" | "export_audio" | "save_project" => 3,
        _ => return None,
    })
}

/// Runs the server on standard input and output until the client closes it.
pub fn serve(dir: PathBuf) -> std::io::Result<()> {
    serve_lines(dir, std::io::stdin().lock(), std::io::stdout())
}

/// `serve`, reading from `lines` and answering to `out`. A line may be as long as what the open AbleCraft
/// takes: the notes a call may have at most fill more than half of it (#1766).
fn serve_lines(dir: PathBuf, lines: impl std::io::BufRead, out: impl std::io::Write) -> std::io::Result<()> {
    let info = Info { name: "ablecraft", title: "AbleCraft", version: crate::VERSION, max_line: crate::mcp_live::MAX_BODY };
    let options = Options { tool_errors_as_results: true, ..Default::default() };
    Server::new(info, Studio::new(dir)).with_options(options).serve(lines, out)
}

/// Every tool's listing, the running app's included.
static DEFS: std::sync::LazyLock<Vec<Value>> = std::sync::LazyLock::new(|| Studio::live(PathBuf::new()).list());

/// `args` checked against `name`'s listing - unknown, missing or wrongly typed settings are
/// refused, never ignored - for the calls that don't pass through the server's own check: a
/// script's and the live tools' (#1076). An empty Luau table reads as an object: it is taken as
/// the empty list where a list belongs.
pub fn checked_args(name: &str, args: &Value) -> Result<Value, String> {
    let mut a = if args.is_null() { json!({}) } else { args.clone() };
    if let (Some(o), Some(def)) = (a.as_object_mut(), DEFS.iter().find(|d| d["name"] == name)) {
        for (k, v) in o.iter_mut() {
            if def["inputSchema"]["properties"][k.as_str()]["type"] == "array" && v.as_object().is_some_and(|o| o.is_empty()) {
                *v = json!([]);
            }
        }
    }
    craft_mcp_server::check_arguments(&DEFS, name, &a)?;
    Ok(a)
}

/// What an answer says of the `notes` written past the end of their clip `c`, which are never heard (#1761).
fn past_the_end(notes: &[crate::model::Note], c: &Clip) -> String {
    let end = if c.looping { c.length } else { crate::model::clip_end(c) };
    match notes.iter().filter(|n| n.start >= end).count() {
        0 => String::new(),
        k => format!(" {k} of them start after the clip's end, beat {end}, and aren't heard: give bars, its length, to have them played."),
    }
}

/// Setting `k` of `args`, a number that counts from 0 (a track, device, scene or clip), if one is
/// given. One below 0 is refused: taken as none given, it changed the first device, or another clip
/// (#1517).
pub(crate) fn from_zero(args: &Value, k: &str) -> Result<Option<usize>, String> {
    match args.get(k) {
        None | Some(Value::Null) => Ok(None),
        // (a script's whole numbers may come as 2.0)
        Some(v) => match v.as_u64().or_else(|| v.as_f64().filter(|f| *f >= 0.0 && f.fract() == 0.0).map(|f| f as u64)) {
            Some(n) => Ok(Some(n as usize)),
            None => Err(format!("{k} is {v}: it counts from 0")),
        },
    }
}

/// The Session clip (a scene) or the Arrangement clip `args` names; both at once are refused, as one of
/// them would be passed over without a word (#1518).
pub(crate) fn scene_or_clip(args: &Value) -> Result<(Option<usize>, Option<usize>), String> {
    match (from_zero(args, "scene")?, from_zero(args, "clip")?) {
        (Some(_), Some(_)) => Err("give a scene (a Session clip) or a clip number (an Arrangement clip), not both".into()),
        which => Ok(which),
    }
}

/// A name an assistant or a script gives a track or clip, if any: at most 256 characters.
fn given_name(a: &Value) -> Result<Option<String>, String> {
    let n = a.get("name").and_then(Value::as_str);
    if n.is_some_and(|n| n.chars().count() > 256) {
        return Err("a name may be at most 256 characters".into());
    }
    Ok(n.map(str::to_string))
}

/// One of a few words, listed in the tool's schema: any other is refused with the choices, not
/// taken as the default (#1077).
fn choice(desc: &str, of: &[&str]) -> Value {
    json!({"type": "string", "description": desc, "enum": of})
}

fn int(desc: &str) -> Value {
    json!({"type": "integer", "description": desc})
}
fn num(desc: &str) -> Value {
    json!({"type": "number", "description": desc})
}

const KEYS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// A preset (instrument, effect or drum kit) by name, any case.
fn find_preset(name: &str) -> Option<&'static Preset> {
    INSTRUMENT_PRESETS.iter().chain(EFFECT_PRESETS).chain(DRUM_PRESETS).find(|p| p.0.eq_ignore_ascii_case(name.trim()))
}

/// A device from a preset name or a device kind (`subtractive_synth`, `room_reverb`...).
fn make_device(s: &mut Song, what: &str) -> Result<Device, String> {
    if let Some(p) = find_preset(what) {
        let mut d = s.device(p.1).ok_or_else(|| format!("{what}: its device is missing"))?;
        apply_preset(&mut d, p);
        return Ok(d);
    }
    s.device(what.trim()).ok_or_else(|| format!("no sound or device called {what:?} (see list_sounds)"))
}

/// A relative file name inside the writable folder (no drive, no `..`).
fn inside(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let rel = Path::new(name);
    if name.trim().is_empty() || name.contains(['\\', ':']) || rel.is_absolute() || rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return Err(format!("{name}: give a plain file name; files are written inside {}", dir.display()));
    }
    crate::files::inside_without_links(dir, rel)
}

/// An export_audio call, checked: where it goes and how. The running app renders it on a worker
/// thread with a copy of the Set (src/mcp_live.rs), so its window keeps answering.
pub struct ExportJob {
    pub path: PathBuf,
    pub opts: crate::engine::ExportOpts,
}

/// Checks an export_audio call against the Set (the name inside the MCP folder, the format, an
/// Arrangement to render) and makes its folder.
pub fn export_job(dir: &Path, song: &Song, a: &Value) -> Result<ExportJob, String> {
    let name = a.get("file").and_then(Value::as_str).unwrap_or_default();
    let p = inside(dir, name)?;
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let format = match ext.as_str() {
        "m4a" | "aac" => crate::engine::ExportFormat::Aac,
        "aif" => crate::engine::ExportFormat::Aiff,
        e => crate::engine::ExportFormat::from_key(e).ok_or("the file name ends in .wav, .aiff, .flac, .m4a, .ogg or .mp3")?,
    };
    if song.arrangement_end() <= 0.0 {
        return Err("the Arrangement is empty: place clips with add_clip and a bar first".into());
    }
    // the whole render is held in memory while it is made (about 23 MB a stereo minute at
    // 48 kHz): an assistant's export is held to a length that fits comfortably
    // (as the render plays it: through the Song Tempo lane - from the Set's tempo alone, a lane
    // slowing it down let a render many times the limit through - #650)
    let minutes = crate::model::secs_between(song, 0.0, song.arrangement_end().max(song.bar_len())) / 60.0;
    let most = MAX_EXPORT_MINUTES * if song.surround { 2.0 / 6.0 } else { 1.0 };
    if minutes > most {
        return Err(format!("the Arrangement is {minutes:.0} minutes long; an assistant's export may be at most {most:.0} minutes (the person can export longer with File > Export Audio)"));
    }
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    Ok(ExportJob { path: p, opts: crate::engine::ExportOpts { sr: 48_000, format, kbps: 256, ..Default::default() } })
}

/// How many of `arr`'s clips a clip from `start` to `end` would cover whole (replaced) and
/// overlap in part (cut): for the reply, before `Track::replace_range` places it.
fn covered(arr: &[ArrClip], start: f64, end: f64) -> (usize, usize) {
    let inside = |x: &ArrClip| x.start >= start - 1e-9 && x.start + x.len <= end + 1e-9;
    let overlaps = |x: &ArrClip| x.start < end - 1e-9 && x.start + x.len > start + 1e-9;
    (arr.iter().filter(|x| inside(x)).count(), arr.iter().filter(|x| overlaps(x) && !inside(x)).count())
}

impl ExportJob {
    /// Renders `song` to the file (slow: seconds to minutes).
    pub fn run(&self, song: &Song) -> Result<String, String> {
        self.run_by(song, None)
    }

    /// `run`, stopped (an error) once `deadline` passes.
    pub fn run_by(&self, song: &Song, deadline: Option<std::time::Instant>) -> Result<String, String> {
        let x = crate::engine::export_by(song, &self.path.to_string_lossy(), &self.opts, deadline)?;
        Ok(x.say(&format!("Exported {:.1} s ({}) to {}, peak {:.1} dB", x.secs, self.opts.format.label(), self.path.display(), x.peak)) + ".")
    }
}
/// The most notes one call writes, and the most a clip holds after it (each edit keeps a copy of
/// the Set for undo: an assistant's floods would use up the memory).
const MAX_CALL_NOTES: usize = 100_000;
/// The most notes, clips and tracks (returns counted) an assistant's edits may bring a Set to,
/// and the most notes kept in all its undo steps together (#769).
const MAX_SET_NOTES: usize = 1_000_000;
const MAX_SET_CLIPS: usize = 20_000;
const MAX_SET_TRACKS: usize = 512;
const MAX_UNDO_NOTES: usize = 2_000_000;

/// A Set's size: its notes, clips and tracks (returns counted; takes' clips counted too).
fn set_size(s: &Song) -> (usize, usize, usize) {
    let (mut notes, mut clips) = (0, 0);
    for t in s.tracks.iter().chain(s.returns.iter()) {
        let all = t.slots.iter().flatten().chain(t.arrangement.iter().map(|a| &a.clip)).chain(t.takes.iter().flat_map(|k| k.clips.iter().map(|a| &a.clip)));
        for c in all {
            notes += c.notes.len();
            clips += 1;
        }
    }
    (notes, clips, s.tracks.len() + s.returns.len())
}
/// The most effects one `add_track` takes, and the most devices a track holds.
const MAX_CALL_EFFECTS: usize = 32;
const MAX_TRACK_DEVICES: usize = 64;

/// The call's `notes` ([{pitch, start, length, velocity}], beats), for add_clip and
/// set_clip_notes; none when it has none.
fn parse_notes(a: &Value) -> Result<Vec<Note>, String> {
    let list = match a.get("notes") {
        None | Some(Value::Null) => return Ok(vec![]),
        // (a `notes` that isn't a list was read as none, and the clip's notes were erased - #1076)
        Some(v) => v.as_array().ok_or("notes is a list, such as [{pitch, start, length, velocity}]")?,
    };
    if list.len() > MAX_CALL_NOTES {
        return Err(format!("{} notes in one call: at most {MAX_CALL_NOTES}", list.len()));
    }
    list.iter()
        .map(|n| {
            if let Some(k) = n.as_object().and_then(|o| o.keys().find(|k| !matches!(k.as_str(), "pitch" | "start" | "length" | "velocity"))) {
                return Err(format!("a note has no {k:?}: it takes pitch, start, length and velocity"));
            }
            // (one given as text, or anything but a number, is refused: "start": "4" was read as no
            // start, and every note landed on the clip's first beat - #1232)
            let g = |k: &str| match n.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v.as_f64().map(Some).ok_or_else(|| format!("a note's {k} is a number, not {v}")),
            };
            let pitch = g("pitch")?.ok_or("each note needs a pitch (MIDI number, 60 = middle C)")?;
            let start = g("start")?.unwrap_or(0.0);
            let len = g("length")?.unwrap_or(1.0);
            // (within the Arrangement's reach - MAX_BAR bars of up to 16 beats: a start or length
            // of 1e300 was taken, and start + length overflowed - #495)
            let reach = (MAX_BAR + 1.0) * 16.0;
            if !(0.0..=127.0).contains(&pitch) || !(start.is_finite() && start >= 0.0 && len.is_finite() && len > 0.0 && start + len <= reach) {
                return Err(format!("a note out of range: {n}"));
            }
            Ok(Note { pitch: pitch as u8, start, len, vel: g("velocity")?.unwrap_or(100.0).clamp(1.0, 127.0) as u8, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false })
        })
        .collect()
}

impl Studio {
    pub fn new(dir: PathBuf) -> Self {
        Self { song: crate::demo_song3::song(), undo: vec![], dir, live: false, changed: false, transport: None, replaced: false }
    }

    /// A Studio for the app's own Set (swapped in for each call).
    pub fn live(dir: PathBuf) -> Self {
        Self { song: Song::empty(), undo: vec![], dir, live: true, changed: false, transport: None, replaced: false }
    }

    /// `track`, refusing a frozen one (its devices come back as they were at Unfreeze): for the
    /// tools that change a track's devices or clips.
    fn editable_track(&self, args: &Value) -> Result<usize, String> {
        let ti = self.track(args)?;
        if self.song.tracks.get(ti).is_some_and(|t| t.frozen.is_some()) {
            return Err(format!("track {ti} is frozen: unfreeze it first (its devices come back as they were, and a change made now would be lost)"));
        }
        Ok(ti)
    }

    fn track(&self, args: &Value) -> Result<usize, String> {
        let i = from_zero(args, "track")?.ok_or("give a track number (from set_info, 0 is the first)")?;
        if i < self.song.tracks.len() { Ok(i) } else { Err(format!("there is no track {i}: the Set has {}", self.song.tracks.len())) }
    }

    /// Keeps `before` as an undo step (at most 100 are kept, and no more than
    /// `MAX_UNDO_NOTES` notes in them all, so memory stays bounded - #769) and marks the Set
    /// changed.
    fn keep_for_undo(&mut self, before: Song) {
        self.undo.push(before);
        if self.undo.len() > 100 {
            let extra = self.undo.len() - 100;
            self.undo.drain(..extra);
        }
        let mut total: usize = self.undo.iter().map(|s| set_size(s).0).sum();
        while self.undo.len() > 1 && total > MAX_UNDO_NOTES {
            total -= set_size(&self.undo[0]).0;
            self.undo.remove(0);
        }
        self.changed = true;
    }

    /// Replaces the Set with `song`; the old one is an undo step.
    fn replace_song(&mut self, song: Song) {
        let before = std::mem::replace(&mut self.song, song);
        self.keep_for_undo(before);
        self.replaced = true;
    }

    /// Keeps the Set as it is for `undo`, then edits it.
    fn edit(&mut self, f: impl FnOnce(&mut Song) -> Result<String, String>) -> Result<String, String> {
        let before = self.song.clone();
        match f(&mut self.song) {
            Ok(msg) => {
                // (an edit that makes the Set bigger than an assistant may make it is taken back:
                // the caps per call let 100 calls build tens of GB - #769; one that shrinks a Set
                // already past them is fine)
                let (now, was) = (set_size(&self.song), set_size(&before));
                let over = [(now.0, was.0, MAX_SET_NOTES, "notes"), (now.1, was.1, MAX_SET_CLIPS, "clips"), (now.2, was.2, MAX_SET_TRACKS, "tracks")]
                    .into_iter()
                    .find(|(n, w, max, _)| n > max && n > w);
                if let Some((n, _, max, what)) = over {
                    self.song = before;
                    return Err(format!("that would make the Set too big for an assistant to edit: {n} {what} (at most {max})"));
                }
                self.keep_for_undo(before);
                self.song.sanitize();
                Ok(msg)
            }
            Err(e) => {
                self.song = before;
                Err(e)
            }
        }
    }

    pub(crate) fn info(&self) -> Value {
        let s = &self.song;
        // (as the ruler counts them, past time signature changes too - #1341)
        let bars = s.bar_of(s.arrangement_end());
        let placed = |a: &ArrClip| (s.bar_of(a.start), s.bar_of(a.start + a.len) - s.bar_of(a.start));
        // (a clip's steady pan: its Pan envelope when that is one level, as set_clip makes it)
        let pan = |c: &Clip| c.envelopes.iter().find(|l| l.target == AutoTarget::Pan).filter(|l| l.points.windows(2).all(|w| (w[0].value - w[1].value).abs() < 1e-6)).and_then(|l| l.points.first()).map(|p| (p.value * 2.0 - 1.0) as f64);
        let tracks: Vec<Value> = s
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                json!({
                    "track": i,
                    "name": t.name,
                    "kind": if t.kind == TrackKind::Audio { "audio" } else { "midi" },
                    "devices": t.devices.iter().map(|d| d.display_name()).collect::<Vec<_>>(),
                    "volume_db": t.volume_db,
                    "session_clips": t.slots.iter().enumerate().filter_map(|(k, c)| c.as_ref().map(|c| json!({"scene": k, "name": c.name, "bars": crate::model::clip_end(c) / s.bar_len(), "notes": c.notes.len(), "audio": c.is_audio(), "gain_db": c.gain_db, "pan": pan(c)}))).collect::<Vec<_>>(),
                    // (numbered in order on the track, from 0: the `clip` number set_clip_notes and
                    // set_clip take; fades in beats)
                    "arrangement_clips": t.arrangement.iter().enumerate().map(|(k, a)| json!({"clip": k, "bar": placed(a).0, "bars": placed(a).1, "name": a.clip.name, "notes": a.clip.notes.len(), "audio": a.clip.is_audio(), "fade_in": a.fade_in, "fade_out": a.fade_out, "gain_db": a.clip.gain_db, "pan": pan(&a.clip)})).collect::<Vec<_>>(),
                })
            })
            .collect();
        json!({
            "tempo": s.tempo,
            // (a bar's length in beats, for the fades and notes given in beats; and where in the
            // Arrangement it changes)
            "beats_per_bar": s.bar_len(),
            "signature_changes": s.sig_changes.iter().map(|c| json!({"bar": s.bar_of(c.beat), "signature": format!("{}/{}", c.num, c.den), "beats_per_bar": s.bar_info(c.beat).2})).collect::<Vec<_>>(),
            "key": KEYS[(s.key as usize) % 12],
            "scale": s.scale_name().to_lowercase(),
            "length_bars": bars,
            // (as it plays, through the Song Tempo lane - #1083)
            "length_seconds": crate::model::secs_between(s, 0.0, s.arrangement_end()),
            "scenes": s.scenes.iter().map(|sc| sc.name.clone()).collect::<Vec<_>>(),
            "tracks": tracks,
            "main_devices": s.master.devices.iter().map(|d| d.display_name()).collect::<Vec<_>>(),
            "undo_steps": self.undo.len(),
        })
    }

    pub(crate) fn run(&mut self, name: &str, a: &Value) -> Result<String, String> {
        let text = |k: &str| a.get(k).and_then(Value::as_str).map(str::to_string);
        let f = |k: &str| a.get(k).and_then(Value::as_f64);
        match name {
            "set_info" => Ok(serde_json::to_string_pretty(&self.info()).unwrap_or_default()),
            "list_sounds" => {
                let names = |l: &[Preset]| l.iter().map(|p| p.0).collect::<Vec<_>>();
                let kinds: Vec<&str> = crate::fx::all_devices().iter().map(|i| i.id).collect();
                Ok(json!({"instruments": names(INSTRUMENT_PRESETS), "effects": names(EFFECT_PRESETS), "drum_kits": names(DRUM_PRESETS), "device_kinds": kinds, "drum_notes": "36 kick, 38 snare, 39 clap, 42 closed hat, 46 open hat, 45/48/50 toms, 49 crash"}).to_string())
            }
            "new_set" => {
                self.replace_song(Song::empty());
                if let Some(t) = f("tempo") {
                    self.song.tempo = clamp_tempo(t);
                }
                Ok("A new, empty Set (no tracks yet; two returns: reverb and delay).".into())
            }
            "load_demo" => {
                let which = text("which").unwrap_or_default();
                let song = if which == "small" { demo_song() } else { crate::demo_song3::song() };
                self.replace_song(song);
                Ok(format!("Loaded the {} demo.", if which == "small" { "small" } else { "3-minute" }))
            }
            "open_set" => {
                // (only from the MCP folder, like every file an assistant touches)
                let p = inside(&self.dir, &text("path").unwrap_or_default())?;
                if !p.is_file() {
                    return Err(format!("there is no {} (Sets are opened from {})", p.display(), self.dir.display()));
                }
                // (what it uses that isn't here: an export of it is silent there - #1396)
                let (song, note) = if crate::app::is_live_set(&p) {
                    crate::als::load_als(&p).map(|(s, left)| (s, left.left_out()))?
                } else {
                    let s = crate::app::load_set(&p)?;
                    let note = crate::missing::opening_note(&s);
                    (s, note)
                };
                self.replace_song(song);
                Ok(format!("Opened {}{note}.", p.display()))
            }
            // (with nothing to change it is refused, as set_clip does: it made an undo step that undid
            // nothing - #1686)
            "set_tempo_key" if f("tempo").is_none() && text("key").is_none() && text("scale").is_none() => Err("give what to change: tempo, key or scale".into()),
            "set_tempo_key" => self.edit(|s| {
                if let Some(t) = f("tempo") {
                    s.tempo = clamp_tempo(t);
                }
                if let Some(k) = text("key") {
                    let k = KEYS.iter().position(|n| n.eq_ignore_ascii_case(k.trim())).ok_or(format!("{k}: a key is one of {}", KEYS.join(" ")))?;
                    s.key = k as _;
                }
                if let Some(sc) = text("scale") {
                    // (any scale the Set can have, by the name set_info gives it - #1342)
                    let k = crate::model::SCALES.iter().position(|x| x.0.eq_ignore_ascii_case(sc.trim()));
                    s.scale = k.ok_or_else(|| format!("{sc}: a scale is one of {}", crate::model::SCALES.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")))? as _;
                    s.scale_on = true;
                }
                Ok(format!("Tempo {} BPM, key {} {}.", s.tempo, KEYS[(s.key as usize) % 12], s.scale_name().to_lowercase()))
            }),
            "add_track" => {
                let kind = if text("kind").as_deref() == Some("audio") { TrackKind::Audio } else { TrackKind::Midi };
                let sound = text("sound");
                // (each a name: one that isn't was left out without a word - #1232)
                let effects = a.get("effects").and_then(Value::as_array).into_iter().flatten().map(|x| x.as_str().map(str::to_string).ok_or_else(|| format!("effects is a list of names, not {x}"))).collect::<Result<Vec<String>, String>>()?;
                if effects.len() > MAX_CALL_EFFECTS {
                    return Err(format!("{} effects: at most {MAX_CALL_EFFECTS} on a new track", effects.len()));
                }
                let tname = given_name(a)?;
                self.edit(|s| {
                    let i = s.add_track(kind, s.tracks.len());
                    if let Some(n) = tname {
                        s.tracks[i].name = n;
                    }
                    // (by the interface's rules: an instrument only on a MIDI track, MIDI effects
                    // before it - a case they refuse is an error the assistant reads)
                    if let Some(snd) = sound {
                        let d = make_device(s, &snd)?;
                        s.tracks[i].put_device(d, None, &[])?;
                    }
                    for e in effects {
                        let d = make_device(s, &e)?;
                        s.tracks[i].put_device(d, None, &[])?;
                    }
                    Ok(format!("Added track {i} ({}).", s.tracks[i].name))
                })
            }
            "add_device" => {
                let ti = self.editable_track(a)?;
                // (a frozen track's devices come back at Unfreeze as they were: an edit to
                // them now would be lost)
                let what = text("device").unwrap_or_default();
                self.edit(|s| {
                    if s.tracks[ti].devices.len() >= MAX_TRACK_DEVICES {
                        return Err(format!("track {ti} holds {MAX_TRACK_DEVICES} devices already: that is the most"));
                    }
                    let d = make_device(s, &what)?;
                    let n = d.display_name();
                    let at = s.tracks[ti].put_device(d, None, &[])?;
                    Ok(format!("Added {n} to track {ti} as device {at}."))
                })
            }
            "set_device_control" => {
                let ti = self.editable_track(a)?;
                let di = from_zero(a, "device")?.unwrap_or(0);
                let id = text("control").unwrap_or_default();
                let v = f("value").ok_or("give a value")? as f32;
                self.edit(|s| {
                    let d = s.tracks[ti].devices.get_mut(di).ok_or(format!("track {ti} has no device {di}"))?;
                    let info = d.info().ok_or("that device has no controls")?;
                    let p = info.params.iter().find(|p| p.id == id).ok_or_else(|| format!("{id}: the controls are {}", info.params.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")))?;
                    let v = v.clamp(p.min.min(p.max), p.max.max(p.min));
                    let pid = p.id;
                    d.set(pid, v);
                    Ok(format!("{} {pid} = {v}", d.display_name()))
                })
            }
            "add_clip" => {
                let ti = self.editable_track(a)?;
                // (not on a frozen track, which plays its render: as the Arrangement refuses it -
                // the notes weren't heard, and Unfreeze lost them or left the render out of date -
                // #709)
                // (MIDI clips only: set_clip_notes refuses audio clips, so add_clip doesn't make them)
                let t = &self.song.tracks[ti];
                if t.kind == TrackKind::Audio {
                    return Err(format!("track {ti} ({}) is an audio track: MIDI clips go on MIDI tracks", t.name));
                }
                if t.is_group {
                    return Err(format!("track {ti} ({}) is a group track: clips go on the tracks inside it", t.name));
                }
                // positions and lengths in range: a far bar or a vast length would make an
                // Arrangement that takes hours (or all the memory) to export
                let finite = |k: &str| match f(k) {
                    Some(v) if !v.is_finite() => Err(format!("{k} must be a number")),
                    v => Ok(v),
                };
                let bars = finite("bars")?.unwrap_or(4.0).clamp(0.25, 256.0);
                let at_bar = finite("bar")?;
                if let Some(b) = at_bar.filter(|b| *b > MAX_BAR) {
                    return Err(format!("bar {b} is too far: the Arrangement goes up to bar {MAX_BAR}"));
                }
                // (turned into 0, it replaced what is at the start - #1759)
                if let Some(b) = at_bar.filter(|b| *b < 0.0) {
                    return Err(format!("bar is {b}: it counts from 0"));
                }
                let length_bars = finite("length_bars")?;
                let cname = given_name(a)?.unwrap_or_else(|| "Clip".into());
                let notes = parse_notes(a)?;
                let scene = from_zero(a, "scene")?;
                if scene.is_some() && at_bar.is_some() {
                    return Err("give a scene (Session View) or a bar (Arrangement), not both".into());
                }
                // (taken without a word, it changed nothing - #1688)
                if scene.is_some() && length_bars.is_some() {
                    return Err("length_bars is how long the clip plays in the Arrangement: in a scene give bars, the clip's own length".into());
                }
                self.edit(|s| {
                    // (in the Arrangement, bars as they are there)
                    let long = |bars: f64| at_bar.filter(|_| scene.is_none()).map_or(bars * s.bar_len(), |b| s.bar_beat(b + bars) - s.bar_beat(b));
                    let mut c = Clip::midi(&cname, s.tracks[ti].color, long(bars));
                    c.notes = notes;
                    let count = c.notes.len();
                    let past = past_the_end(&c.notes, &c);
                    match (scene, at_bar) {
                        (Some(sc), _) => {
                            while s.scenes.len() <= sc && s.scenes.len() < 256 {
                                s.scenes.push(Scene::new(format!("{}", s.scenes.len() + 1)));
                            }
                            s.sanitize();
                            // (what was there is named, as in the Arrangement - #1687)
                            let was = s.tracks[ti].slots.get_mut(sc).ok_or("too many scenes")?.replace(c);
                            let was = was.map(|c| format!("; it replaced the clip {} there", c.name)).unwrap_or_default();
                            Ok(format!("Put {cname} ({count} notes) in scene {sc} of track {ti}{was}.{past}"))
                        }
                        (None, Some(b)) => {
                            let start = s.bar_beat(b);
                            // (it ends by the Arrangement's last bar)
                            let len = long(length_bars.unwrap_or(bars).clamp(0.25, (MAX_BAR + 1.0 - b).max(0.25)));
                            // only the time the new clip takes is cleared, as comping does: clips
                            // that reach past it are cut at its edges and keep the rest
                            let (removed, cut) = covered(&s.tracks[ti].arrangement, start, start + len);
                            s.tracks[ti].put_clip(ArrClip::new(start, len, c));
                            let mut also = vec![];
                            if removed > 0 {
                                also.push(format!("replaced {removed} clip{} it covered", if removed == 1 { "" } else { "s" }));
                            }
                            if cut > 0 {
                                also.push(format!("shortened or split {cut} clip{} it overlapped", if cut == 1 { "" } else { "s" }));
                            }
                            if !also.is_empty() {
                                return Ok(format!("Placed {cname} ({count} notes) on track {ti} at bar {b}; {}.{past}", also.join(", ")));
                            }
                            Ok(format!("Placed {cname} ({count} notes) on track {ti} at bar {b}.{past}"))
                        }
                        _ => Err("give a scene (Session View) or a bar (Arrangement)".into()),
                    }
                })
            }
            "set_clip" => {
                // (a frozen track plays its render: its clips change only with Unfreeze - #709)
                let ti = self.editable_track(a)?;
                let (scene, arr) = scene_or_clip(a)?;
                // every number checked before anything changes
                let finite = |k: &str| match f(k) {
                    Some(v) if !v.is_finite() => Err(format!("{k} must be a number")),
                    v => Ok(v),
                };
                let (gain, fin, fout, pan) = (finite("gain_db")?, finite("fade_in")?, finite("fade_out")?, finite("pan")?);
                let cname = given_name(a)?;
                let active = a.get("active").and_then(Value::as_bool);
                if gain.is_none() && fin.is_none() && fout.is_none() && pan.is_none() && cname.is_none() && active.is_none() {
                    return Err("give what to change: name, active, gain_db, fade_in, fade_out or pan".into());
                }
                self.edit(|s| {
                    let t = &mut s.tracks[ti];
                    let (c, fades) = match (scene, arr) {
                        (Some(sc), _) => (t.slots.get_mut(sc).and_then(|c| c.as_mut()).ok_or(format!("track {ti} has no clip in scene {sc}"))?, None),
                        (None, Some(k)) => {
                            let a = t.arrangement.get_mut(k).ok_or(format!("track {ti} has no Arrangement clip {k} (set_info lists them in order)"))?;
                            (&mut a.clip, Some((&mut a.fade_in, &mut a.fade_out, &mut a.fade_in_from, &mut a.fade_out_to, a.len)))
                        }
                        _ => return Err("give a scene (Session View) or a clip number (the track's Arrangement clips, in order)".into()),
                    };
                    let mut said = vec![];
                    if let Some(n) = cname {
                        c.name = n;
                        said.push(format!("named {}", c.name));
                    }
                    // (as the 0 key does: a deactivated clip doesn't play - #1521)
                    if let Some(on) = active {
                        c.active = on;
                        said.push(if on { "activated" } else { "deactivated" }.into());
                    }
                    if let Some(g) = gain {
                        if !c.is_audio() {
                            return Err(format!("{} is a MIDI clip: gain is for audio clips", c.name));
                        }
                        // (the clip panel's range)
                        c.gain_db = (g as f32).clamp(-48.0, 24.0);
                        said.push(format!("gain {:.1} dB", c.gain_db));
                    }
                    if let Some(p) = pan {
                        // a steady pan for the clip: its Pan envelope, one level (the clip view's
                        // Envelopes tab shows it and can bend it)
                        let v = ((p.clamp(-1.0, 1.0) + 1.0) * 0.5) as f32;
                        c.envelopes.retain(|l| l.target != AutoTarget::Pan);
                        c.envelopes.push(AutoLane { target: AutoTarget::Pan, points: vec![AutoPoint { beat: 0.0, value: v, curve: 0.0 }], unlinked: 0.0 });
                        said.push(format!("pan {:.2}", v * 2.0 - 1.0));
                    }
                    if fin.is_some() || fout.is_some() {
                        let audio = c.is_audio();
                        let name = c.name.clone();
                        let Some((fi, fo, from, to, len)) = fades else {
                            return Err("fades are for audio clips in the Arrangement (give its clip number)".into());
                        };
                        if !audio {
                            return Err(format!("{name} is a MIDI clip: fades are for audio clips"));
                        }
                        // in beats, as the clip's corners drag them: each within the clip, and
                        // the two never overlapping (the one given takes only the room the other
                        // leaves); from and to silence
                        if let Some(v) = fin {
                            let other = fout.map(|o| o.clamp(0.0, len)).unwrap_or(*fo);
                            *fi = v.clamp(0.0, (len - other).max(0.0));
                            *from = 0.0;
                        }
                        if let Some(v) = fout {
                            *fo = v.clamp(0.0, (len - *fi).max(0.0));
                            *to = 0.0;
                        }
                        said.push(format!("fades {:.3} and {:.3} beats", *fi, *fo));
                    }
                    Ok(format!("Clip {}: {}.", c.name, said.join(", ")))
                })
            }
            "set_mix" => {
                let ti = self.track(a)?;
                let on = a.get("mute").and_then(Value::as_bool);
                if ["volume_db", "pan", "send_a", "send_b"].iter().all(|k| f(k).is_none()) && on.is_none() {
                    return Err("give what to change: volume_db, pan, mute, send_a or send_b".into());
                }
                self.edit(|s| {
                    let t = &mut s.tracks[ti];
                    if let Some(v) = f("volume_db") {
                        t.volume_db = (v as f32).clamp(-70.0, 6.0);
                    }
                    if let Some(p) = f("pan") {
                        t.pan = (p as f32).clamp(-1.0, 1.0);
                    }
                    if let Some(m) = on {
                        t.mute = m;
                    }
                    for (k, key) in ["send_a", "send_b"].iter().enumerate() {
                        if let Some(v) = f(key) {
                            *t.sends.get_mut(k).ok_or_else(|| format!("{key}: the Set has no return track {}", ["A", "B"][k]))? = (v as f32).clamp(0.0, 1.0);
                        }
                    }
                    Ok(format!("{}: {:.1} dB, pan {:.2}{}", t.name, t.volume_db, t.pan, if t.mute { ", muted" } else { "" }))
                })
            }
            "undo" => match self.undo.pop() {
                Some(prev) => {
                    self.song = prev;
                    self.changed = true;
                    Ok("Undone.".into())
                }
                None => Err("nothing to undo".into()),
            },
            "save_set" => {
                let mut name = text("file").unwrap_or_default().trim().to_string();
                // (no name, or only the ending: a hidden ".ablecraft" file nobody asked for)
                let stem = name.rsplit('/').next().unwrap_or("");
                if stem.is_empty() || stem.eq_ignore_ascii_case(".ablecraft") {
                    return Err("give the Set a file name, such as song or mixes/song".into());
                }
                if !name.to_lowercase().ends_with(".ablecraft") {
                    name.push_str(".ablecraft");
                }
                let p = inside(&self.dir, &name)?;
                // a name with a folder (mixes/song) makes the folder, as export_audio does
                if let Some(dir) = p.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
                }
                let body = serde_json::to_string(&self.song).map_err(|e| e.to_string())?;
                crate::files::write_atomic(&p, body)?;
                Ok(format!("Saved {} (open it in AbleCraft with File > Open).", p.display()))
            }
            "export_audio" => {
                let job = export_job(&self.dir, &self.song, a)?;
                job.run(&self.song)
            }
            "reset_device" => {
                let ti = self.editable_track(a)?;
                let di = from_zero(a, "device")?.ok_or("give the device's number on the track")?;
                // (a look first: a device with nothing to reset, or at its defaults already, is
                // not an edit and adds no undo step)
                let mut probe = self.song.tracks[ti].devices.get(di).cloned().ok_or(format!("track {ti} has no device {di}"))?;
                match crate::library::reset_device(&mut probe) {
                    crate::library::Reset::Nothing => return Err(format!("{} has no controls to reset (a plug-in that isn't installed, say)", probe.display_name())),
                    crate::library::Reset::Already => return Ok(format!("{} is at its defaults already; nothing changed.", probe.display_name())),
                    crate::library::Reset::Done { .. } => {}
                }
                self.edit(|s| {
                    let d = s.tracks[ti].devices.get_mut(di).ok_or(format!("track {ti} has no device {di}"))?;
                    let done = crate::library::reset_device(d);
                    let saved = matches!(done, crate::library::Reset::Done { saved: true });
                    Ok(format!("{} reset to {}.", d.display_name(), if saved { "the person's saved default" } else { "its defaults" }))
                })
            }
            "map_modulator" => {
                let ti = self.editable_track(a)?;
                let mi = from_zero(a, "modulator")?.ok_or("give the modulator's device number on the track")?;
                let di = from_zero(a, "device")?;
                let ctl = text("control");
                self.edit(|s| {
                    let t = &mut s.tracks[ti];
                    let m = t.devices.get(mi).ok_or(format!("track {ti} has no device {mi}"))?;
                    if !crate::fx::is_modulator(&m.kind) {
                        return Err(format!("device {mi} ({}) is not a modulator (LFO, Envelope Follower, Envelope MIDI, Expression Control, Shaper MIDI)", m.display_name()));
                    }
                    let Some(di) = di else {
                        t.devices[mi].mod_target = None;
                        t.devices[mi].mod_more.clear();
                        return Ok(format!("{} moves nothing now.", t.devices[mi].display_name()));
                    };
                    let target = t.devices.get(di).ok_or(format!("track {ti} has no device {di}"))?;
                    // (as the device panel offers: not the modulator itself, nor another
                    // modulator - an LFO on its own rate, or two moving each other, could be
                    // made only here - #767)
                    if di == mi {
                        return Err(format!("a modulator can't move itself: pick another device than {mi}"));
                    }
                    if crate::fx::is_modulator(&target.kind) {
                        return Err(format!("device {di} ({}) is a modulator: modulators move other devices' controls, not each other", target.display_name()));
                    }
                    let info = target.info().ok_or("that device has no controls")?;
                    let id = ctl.unwrap_or_default();
                    // (a control's number is kept in one byte: past the 256th it would wrap round
                    // onto another control - the panel's `mappable_controls`)
                    let Some((k, _)) = crate::detail::mappable_controls(info.params).find(|(_, p)| p.id == id) else {
                        return Err(match info.params.iter().position(|p| p.id == id) {
                            Some(k) => format!("{id} is control {} of this plug-in; a modulator can reach its first 256 controls", k + 1),
                            None => format!("{id}: the controls are {}", info.params.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")),
                        });
                    };
                    let k = k as usize;
                    let (uid, tname, pname) = (target.uid, target.display_name(), info.params[k].name);
                    let add = a.get("add").and_then(Value::as_bool).unwrap_or(false);
                    let m = &mut t.devices[mi];
                    if add && m.mod_target.is_some() {
                        if !m.mod_targets().contains(&(uid, k as u8)) {
                            m.mod_more.push((uid, k as u8));
                        }
                    } else {
                        m.mod_target = Some((uid, k as u8));
                        m.mod_more.clear();
                    }
                    Ok(format!("{} now moves {tname}: {pname}.", m.display_name()))
                })
            }
            "set_clip_notes" => {
                let ti = self.editable_track(a)?;
                // (nor its notes changed: #709)
                let new = parse_notes(a)?;
                let add = text("mode").is_some_and(|m| m.eq_ignore_ascii_case("add"));
                let (scene, arr) = scene_or_clip(a)?;
                // (held to 256 bars as add_clip does: 1e12 was taken - #495)
                // (and up to a quarter of a bar: less was dropped without a word - #1689)
                let bars = f("bars").filter(|b| b.is_finite()).map(|b| b.clamp(0.25, 256.0));
                self.edit(|s| {
                    // (an Arrangement clip's bars as long as they are where it lies, and the room
                    // it has there)
                    let lies = arr.filter(|_| scene.is_none()).and_then(|k| s.tracks[ti].arrangement.get(k)).map(|a| a.start);
                    let (bar, from) = lies.map_or((s.bar_len(), 0.0), |b| (s.bar_info(b).2, s.bar_of(b)));
                    let long = bars.map(|b| lies.map_or(b * bar, |at| s.bar_beat(from + b) - at));
                    let last = s.bar_beat(MAX_BAR + 1.0);
                    let t = &mut s.tracks[ti];
                    let c = match (scene, arr) {
                        (Some(sc), _) => t.slots.get_mut(sc).and_then(|c| c.as_mut()).ok_or(format!("track {ti} has no clip in scene {sc}"))?,
                        (None, Some(k)) => t.arrangement.get_mut(k).map(|a| &mut a.clip).ok_or(format!("track {ti} has no Arrangement clip {k} (set_info lists them in order)"))?,
                        _ => return Err("give a scene (Session View) or a clip number (the track's Arrangement clips, in order)".into()),
                    };
                    if c.is_audio() {
                        return Err("that is an audio clip: notes go in MIDI clips".into());
                    }
                    if !add {
                        c.notes.clear();
                    }
                    let count = new.len();
                    if c.notes.len() + count > MAX_CALL_NOTES {
                        return Err(format!("{} would hold {} notes: at most {MAX_CALL_NOTES} in a clip", c.name, c.notes.len() + count));
                    }
                    let said_of = new.clone();
                    c.notes.extend(new);
                    c.notes.sort_by(|x, y| x.start.total_cmp(&y.start).then(x.pitch.cmp(&y.pitch)));
                    if let Some(l) = long {
                        crate::model::set_clip_len(c, l);
                    }
                    let mut said = format!("{} {count} notes in {} ({} in all).", if add { "Added" } else { "Wrote" }, c.name, c.notes.len());
                    said.push_str(&past_the_end(&said_of, c));
                    // (an Arrangement clip given bars plays them there too: its place in the
                    // Arrangement kept its old length, so notes past it were never heard - #740;
                    // what it then covers is cleared or cut, as add_clip does)
                    if let (Some(long), None, Some(k)) = (long, scene, arr) {
                        let arrv = &mut t.arrangement;
                        let mut me = arrv.remove(k);
                        let start = me.start;
                        let room = (last - start).max(0.25 * bar);
                        // (what it plays from its Start marker and where it is placed in it, to its end)
                        let len = if me.clip.looping { long } else { (crate::model::once_len(&me.clip) - me.offset).max(0.25 * bar) }.min(room);
                        me.len = len;
                        let (removed, cut) = covered(arrv, start, start + len);
                        t.put_clip(me);
                        said.push_str(&format!(" It plays {} bars in the Arrangement", s.bar_of(start + len) - s.bar_of(start)));
                        if removed > 0 {
                            said.push_str(&format!("; replaced {removed} clip{} it now covers", if removed == 1 { "" } else { "s" }));
                        }
                        if cut > 0 {
                            said.push_str(&format!("; shortened or split {cut} clip{} it now overlaps", if cut == 1 { "" } else { "s" }));
                        }
                        said.push('.');
                    }
                    Ok(said)
                })
            }
            "transport" if self.live => {
                let play = match text("action").as_deref().map(str::trim) {
                    Some(a) if a.eq_ignore_ascii_case("play") => Some(true),
                    Some(a) if a.eq_ignore_ascii_case("stop") => Some(false),
                    Some(a) if !a.is_empty() => return Err(format!("{a}: the action is play or stop")),
                    _ => None,
                };
                let bar = f("bar").filter(|b| b.is_finite()).map(|b| b.clamp(0.0, 9998.0));
                if play.is_none() && bar.is_none() {
                    return Err("give an action (play or stop), a bar, or both".into());
                }
                self.transport = Some((play, bar));
                let mut said = vec![];
                if let Some(b) = bar {
                    said.push(format!("moved to bar {b} (counted from 0)"));
                }
                if let Some(p) = play {
                    said.push(if p { "playing".to_string() } else { "stopped".to_string() });
                }
                Ok(format!("{}.", said.join(", ")))
            }
            // (the live tools are answered by the running app, src/mcp_live.rs)
            "live_state" | "wait_for_change" | "launch" | "save_project" | "list_commands" | "run_command" | "select" | "script_read" | "script_write" | "script_run" | "script_output" => Err("only the running AbleCraft can do this (Settings > MCP)".into()),
            other => Err(format!("no tool called {other}")),
        }
    }
}

impl Tools for Studio {
    fn instructions(&self) -> String {
        if self.live {
            return format!(
                "AbleCraft, a music workstation. You work on the Set open in AbleCraft: the person sees every change and can undo it with {}, and some changes wait for them to allow it. \
                 What you may do depends on the permission they chose in Settings > MCP (a refused call says which one it needs). \
                 Tracks are numbered from 0 (set_info lists them). Sounds are AbleCraft's own presets (list_sounds). \
                 Clips go in the Session View (a scene) or the Arrangement (a bar); notes are MIDI pitches, start and length in beats (a 4/4 bar is 4 beats). \
                 It is live: transport plays, stops and moves the playhead, launch starts and stops clips and scenes, live_state tells what is playing now, and wait_for_change waits for the person's next edit or move so you can work along with them. \
                 For a whole edit at once (loops, conditions) write a Luau script into the Script window with script_write and run it with script_run: the person sees it and can change it, and its edits are one undo step. \
                 save_project saves the open Set to its own file; other files are written inside {}.",
                crate::commands::in_text("Ctrl+Z"),
                self.dir.display()
            );
        }
        format!(
            "AbleCraft, a music workstation. You work on one Set in memory (it starts as the 3-minute demo song; new_set empties it). \
             Tracks are numbered from 0 (set_info lists them). Sounds are AbleCraft's own presets (list_sounds). \
             Clips go in the Session View (a scene) or the Arrangement (a bar); notes are MIDI pitches, start and length in beats (a 4/4 bar is 4 beats). \
             export_audio renders the Arrangement. Files are written inside {}.",
            self.dir.display()
        )
    }

    fn list(&mut self) -> Vec<Value> {
        let note = json!({"type": "object", "properties": {"pitch": int("MIDI note, 60 = middle C"), "start": num("beats from the clip's start"), "length": num("beats"), "velocity": int("1-127")}, "required": ["pitch"]});
        let mut v = vec![
            tool("set_info", "Set info", "The Set: tempo, key, length, scenes, and every track with its devices and clips.", object(json!({}), &[]), Effect::ReadOnly),
            tool("list_sounds", "List sounds", "Every instrument, effect and drum kit preset by name, and the device kinds.", object(json!({}), &[]), Effect::ReadOnly),
            tool("new_set", "New Set", "Replace the Set with an empty one.", object(json!({"tempo": num("BPM")}), &[]), Effect::Replaces),
            tool("load_demo", "Load demo", "Replace the Set with a demo: \"3-minute\" (default) or \"small\".", object(json!({"which": choice("3-minute (default) or small", &["3-minute", "small"])}), &[]), Effect::Replaces),
            tool("open_set", "Open Set", "Replace the Set with a saved one (.ablecraft or a Live Set .als) from the MCP folder.", object(json!({"path": string("the file's name inside the MCP folder (a subfolder may be given: mixes/song.ablecraft)")}), &["path"]), Effect::Replaces),
            tool("set_tempo_key", "Tempo and key", "Set the tempo, key (C, C#, ... B) and scale (major, minor, Dorian, ... as set_info names it).", object(json!({"tempo": num("BPM"), "key": string("C, C#, D ... B"), "scale": string("major, minor, or another scale by its name")}), &[]), Effect::Edits),
            tool("add_track", "Add track", "Add a track with an instrument (a preset name such as \"Sub Bass\", or a drum kit) and effects.", object(json!({"name": string("its name"), "kind": choice("midi (default) or audio", &["midi", "audio"]), "sound": string("an instrument or drum kit preset"), "effects": {"type": "array", "items": {"type": "string"}, "description": "effect presets or device kinds"}}), &[]), Effect::Edits),
            tool("add_device", "Add device", "Add an instrument or effect (preset name or device kind) at the end of a track's chain.", object(json!({"track": int("track number"), "device": string("preset name or device kind")}), &["track", "device"]), Effect::Edits),
            tool("set_device_control", "Set a control", "Set one control of a track's device (an error lists the control ids).", object(json!({"track": int("track number"), "device": int("device number on the track, from 0"), "control": string("control id"), "value": num("the value, in the control's own units")}), &["track", "device", "control", "value"]), Effect::Edits),
            tool("add_clip", "Add clip", "Write a MIDI clip with notes into a Session scene, or place it in the Arrangement at a bar (it loops to fill length_bars).", object(json!({"track": int("track number"), "name": string("clip name"), "bars": num("the clip's own length in bars (default 4)"), "notes": {"type": "array", "items": note}, "scene": int("a Session scene"), "bar": num("an Arrangement bar, from 0"), "length_bars": num("how long it plays in the Arrangement")}), &["track"]), Effect::Edits),
            tool("reset_device", "Reset a device", "Put every control of a track's device back to its defaults (the person's saved default for that device, if they saved one), as its Reset to Defaults does. Its sample and mappings stay.", object(json!({"track": int("track number"), "device": int("device number on the track, from 0")}), &["track", "device"]), Effect::Edits),
            tool("map_modulator", "Map a modulator", "Point a modulator (an LFO, Envelope Follower... on the track) at a control of another device on the same track, as Map does: it then moves that control. add keeps its other targets; leave device out to unmap it.", object(json!({"track": int("track number"), "modulator": int("the modulator's device number on the track"), "device": int("the device to move"), "control": string("that device's control id (an error lists them)"), "add": {"type": "boolean", "description": "keep the modulator's other targets"}}), &["track", "modulator"]), Effect::Edits),
            tool("set_mix", "Mix a track", "A track's volume (dB), pan (-1..1), mute, and sends to the reverb (send_a) and delay (send_b), 0..1.", object(json!({"track": int("track number"), "volume_db": num("-70..6"), "pan": num("-1..1"), "mute": {"type": "boolean"}, "send_a": num("0..1"), "send_b": num("0..1")}), &["track"]), Effect::Edits),
            tool("undo", "Undo", "Undo the last change.", object(json!({}), &[]), Effect::Edits),
        ];
        let clip_note = json!({"type": "object", "properties": {"pitch": int("MIDI note, 60 = middle C"), "start": num("beats from the clip's start"), "length": num("beats"), "velocity": int("1-127")}, "required": ["pitch"]});
        v.push(tool("set_clip", "Change a clip", "Change an existing clip: its name, whether it is active (a deactivated clip doesn't play), an audio clip's gain (dB, -48..24), a steady pan (-1 left..1 right, as a flat Pan clip envelope), and an Arrangement audio clip's fades (fade_in and fade_out in beats, held within the clip and never overlapping). A Session clip by scene, an Arrangement clip by its number on the track (set_info lists them, with their fades).", object(json!({"track": int("track number"), "scene": int("a Session scene"), "clip": int("an Arrangement clip of the track, from 0"), "name": string("its new name"), "active": {"type": "boolean", "description": "false deactivates the clip, true activates it again"}, "gain_db": num("an audio clip's gain, -48..24 dB"), "pan": num("-1 (left) .. 1 (right)"), "fade_in": num("beats"), "fade_out": num("beats")}), &["track"]), Effect::Edits));
        v.push(tool("set_clip_notes", "Write a clip's notes", "Replace (or add to, with mode \"add\") the notes of an existing MIDI clip: a Session clip by scene, or an Arrangement clip by its number on the track (set_info lists them in order). bars changes the clip's length.", object(json!({"track": int("track number"), "scene": int("a Session scene"), "clip": int("an Arrangement clip of the track, from 0"), "notes": {"type": "array", "items": clip_note}, "mode": choice("replace (default) or add", &["replace", "add"]), "bars": num("the clip's new length in bars")}), &["track", "notes"]), Effect::Edits));
        if self.live {
            v.push(tool("live_state", "What is playing now", "The live state of the open Set: playing or not, the position (bar and beat), tempo, loop, recording, the selected track and clip, which Session clip each track plays or has queued, each track's level, and whether the Set has unsaved changes.", object(json!({}), &[]), Effect::ReadOnly));
            v.push(tool("wait_for_change", "Wait for the person", "Waits (up to `seconds`, 1-30, default 10) until the person edits the Set, starts or stops playback, or launches clips, then says what changed and the live state - to follow along in real time.", object(json!({"seconds": num("how long to wait at most, 1-30")}), &[]), Effect::ReadOnly));
            v.push(tool("launch", "Launch clips and scenes", "In the Session View: launch a clip (action \"clip\" with track and scene), a whole scene (\"scene\"), stop a track (\"stop_track\") or stop every clip (\"stop_all\"). Launches follow the Set's launch quantization, like clicking.", object(json!({"action": string("clip, scene, stop_track or stop_all"), "track": int("track number"), "scene": int("scene number, from 0")}), &["action"]), Effect::Edits));
            v.push(tool("list_commands", "List actions", "Every action AbleCraft's menus and keys have (id, title, menu, keys) that assistants may run, with the permission each needs. Run one with run_command; many act on the selection (pick it with select).", object(json!({}), &[]), Effect::ReadOnly));
            v.push(tool("run_command", "Run an action", "Run one of AbleCraft's actions by its id from list_commands - as choosing it from the menu or pressing its keys does. Actions that need the person (a dialog, a file picker, typing) or quit are not offered.", object(json!({"id": string("the action's id, e.g. edit.duplicate, view.toggle_main_view")}), &["id"]), Effect::Edits));
            v.push(tool("select", "Select", "Select a track (and a clip in it: a Session scene or an Arrangement clip number), or pick a scene, or switch between the Session and Arrangement views - what actions such as Duplicate or Delete then work on.", object(json!({"track": int("track number"), "scene": int("a Session scene"), "clip": int("an Arrangement clip of the track, from 0"), "view": string("session or arrangement")}), &[]), Effect::Edits));
            v.push(tool("save_project", "Save the project", "Save the open Set to its own file (as File > Save). It must have been saved once by the person: assistants never choose where files go.", object(json!({}), &[]), Effect::Files));
            v.push(tool("transport", "Play, stop, move", "Play or stop the Set, and move the playhead to an Arrangement bar (from 0).", object(json!({"action": string("play or stop"), "bar": num("an Arrangement bar, from 0")}), &[]), Effect::Edits));
            // the Script window (src/scriptview.rs): one script the person and assistants share
            v.push(tool("script_read", "Read the script", "The script in AbleCraft's Script window, which you and the person write together: its text, its version (give it to script_write), who wrote each line (person or assistant), whether it is running, and the version you put beside the person's, if any.", object(json!({}), &[]), Effect::ReadOnly));
            v.push(tool("script_write", "Write the script", crate::scriptview::WRITE_HELP, object(json!({"code": string("the whole script (Luau)"), "version": int("the version script_read gave you"), "mode": choice("replace (default), or beside: shown next to the person's text for them to use", &["replace", "beside"])}), &["code"]), Effect::Edits));
            v.push(tool("script_run", "Run the script", "Run the script in the Script window, as its Run button does: its edits become one undo step, and an error or Stop puts everything back. mode \"trial\" lists what it would change and changes nothing. A script that takes longer than a moment goes on running: read script_output.", object(json!({"mode": choice("run (default) or trial", &["run", "trial"])}), &[]), Effect::Edits));
            v.push(tool("script_output", "Read the script's output", "The Script window's output: what the last run printed and changed, its error and the line it was on, and whether it is still running.", object(json!({}), &[]), Effect::ReadOnly));
        }
        v.extend([
            tool("save_set", "Save Set", "Save the Set as an .ablecraft file (a plain name, written in AbleCraft's MCP folder).", object(json!({"file": string("file name")}), &["file"]), Effect::Files),
            tool("export_audio", "Export audio", "Render the Arrangement to an audio file: .wav, .aiff, .flac, .m4a (AAC), .ogg or .mp3 (a plain name, written in the MCP folder).", object(json!({"file": string("file name with its extension")}), &["file"]), Effect::Files),
        ]);
        v
    }

    fn call(&mut self, name: &str, args: &Value) -> Value {
        match self.run(name, args) {
            Ok(t) => text_result(t, false),
            Err(e) => text_result(e, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ablecraft --mcp` takes a call as long as the open AbleCraft does (#1766).
    #[test]
    fn a_long_call_is_taken() {
        let dir = crate::test_dir::TestDir::new("mcp-1766");
        for (size, taken) in [(9usize << 20, true), (17 << 20, false)] {
            let line = json!({"jsonrpc": "2.0", "id": 7, "method": "ping", "params": {"x": "y".repeat(size)}}).to_string();
            let mut out = vec![];
            serve_lines(dir.to_path_buf(), std::io::Cursor::new(format!("{line}\n")), &mut out).unwrap();
            let a: Value = serde_json::from_str(String::from_utf8(out).unwrap().lines().next().unwrap()).unwrap();
            assert_eq!(a["id"] == 7 && a["result"].is_object(), taken, "{size}: {a}");
        }
    }

    fn rpc(server: &mut Server<Studio>, id: u64, method: &str, params: Value) -> Value {
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
        serde_json::from_str(&server.handle_line(&line).unwrap_or_default()).unwrap_or(Value::Null)
    }

    /// An assistant's export is measured as it plays, through the Song Tempo lane: a Set at 999
    /// BPM to beat 3,996 is 4 minutes, but slowed to 20 BPM by its lane far longer - refused, not
    /// rendered into gigabytes of memory (#650).
    #[test]
    fn an_export_is_measured_through_the_tempo_lane() {
        let dir = crate::test_dir::TestDir::new("mcp-650");
        let mut s = Song::empty();
        s.tempo = 999.0;
        let t = s.add_track(crate::model::TrackKind::Midi, 0);
        s.tracks[t].arrangement.push(crate::model::ArrClip::new(0.0, 3_996.0, crate::model::Clip::midi("long", [0, 0, 0], 3_996.0)));
        let args = json!({"file": "mix.wav"});
        assert!(export_job(&dir, &s, &args).is_ok(), "4 minutes at 999 BPM");
        s.master.auto.push(crate::model::tempo_lane(&[(0.0, 999.0, 0.0), (4.0, 20.0, 0.0)]));
        let r = export_job(&dir, &s, &args);
        let e = r.err().expect("slowed to 20 BPM it is far too long");
        assert!(e.contains("minutes long"), "{e}");
    }

    /// A modulator can't be mapped past a plug-in's 256th control: the number is kept in one
    /// byte, and control 300 wrapped round onto control 44 (#364).
    #[test]
    fn a_modulator_maps_only_the_first_256_controls() {
        // a stand-in hosted plug-in with 300 controls (tests load no real plug-in)
        let base = crate::fx::info("stereo_utility").unwrap();
        let params: Vec<soundcraft_dsp::ParamInfo> = (1..=300)
            .map(|i| soundcraft_dsp::ParamInfo { id: Box::leak(format!("p{i}").into_boxed_str()), name: "Control", ..base.params[0].clone() })
            .collect();
        let id = "clap:test.three-hundred-controls";
        let info: &'static soundcraft_dsp::PluginInfo = Box::leak(Box::new(soundcraft_dsp::PluginInfo { id, params: Box::leak(params.into_boxed_slice()), ..base.clone() }));
        crate::plugins::STAND_IN.lock().unwrap().push(info);
        let dir = crate::test_dir::TestDir::new("mcp-364");
        let sinfo = Info { name: "ablecraft", title: "AbleCraft", version: "test", max_line: 1 << 20 };
        let mut sv = Server::new(sinfo, Studio::new(dir.to_path_buf())).with_options(Options { tool_errors_as_results: true, ..Default::default() });
        rpc(&mut sv, 1, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}));
        let call = |sv: &mut Server<Studio>, id: u64, name: &str, args: Value| {
            let r = rpc(sv, id, "tools/call", json!({"name": name, "arguments": args}));
            (r["result"]["isError"].as_bool().unwrap_or(false), r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string())
        };
        assert!(!call(&mut sv, 2, "new_set", json!({})).0);
        assert!(!call(&mut sv, 3, "add_track", json!({"name": "Keys", "effects": ["Wide Chorus"]})).0);
        assert!(!call(&mut sv, 4, "add_device", json!({"track": 0, "device": "mod_lfo"})).0);
        // the chorus stands in for the hosted plug-in
        let n = sv.tools().song.tracks[0].devices.len();
        let fx = (0..n).find(|&i| !crate::fx::is_modulator(&sv.tools().song.tracks[0].devices[i].kind) && sv.tools().song.tracks[0].devices[i].info().is_some_and(|i| !i.is_instrument)).unwrap();
        sv.tools().song.tracks[0].devices[fx].kind = id.into();
        let uid = sv.tools().song.tracks[0].devices[fx].uid;
        let (err, msg) = call(&mut sv, 5, "map_modulator", json!({"track": 0, "modulator": n - 1, "device": fx, "control": "p300"}));
        assert!(err && msg.contains("first 256"), "{msg}");
        assert_eq!(sv.tools().song.tracks[0].devices[n - 1].mod_target, None, "nothing mapped");
        let (err, msg) = call(&mut sv, 6, "map_modulator", json!({"track": 0, "modulator": n - 1, "device": fx, "control": "p256"}));
        assert!(!err, "{msg}");
        assert_eq!(sv.tools().song.tracks[0].devices[n - 1].mod_target, Some((uid, 255)));
        crate::plugins::STAND_IN.lock().unwrap().retain(|i| i.id != id);
    }

    /// A client starts a session, lists the tools, builds a short song from nothing and exports
    /// it; files stay inside the folder.
    #[test]
    fn an_assistant_builds_and_exports_a_song() {
        let dir = crate::test_dir::TestDir::new("mcp");
        let info = Info { name: "ablecraft", title: "AbleCraft", version: "test", max_line: 1 << 20 };
        let mut sv = Server::new(info, Studio::new(dir.to_path_buf())).with_options(Options { tool_errors_as_results: true, ..Default::default() });
        let init = rpc(&mut sv, 1, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}));
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert!(sv.handle_line(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string()).is_none());
        let tools = rpc(&mut sv, 2, "tools/list", json!({}));
        assert_eq!(tools["result"]["tools"].as_array().map(Vec::len), Some(18));
        let call = |sv: &mut Server<Studio>, id: u64, name: &str, args: Value| {
            let r = rpc(sv, id, "tools/call", json!({"name": name, "arguments": args}));
            (r["result"]["isError"].as_bool().unwrap_or(false), r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string())
        };
        assert!(!call(&mut sv, 3, "new_set", json!({"tempo": 100})).0);
        assert!(!call(&mut sv, 4, "add_track", json!({"name": "Keys", "sound": "warm tine piano", "effects": ["Wide Chorus"]})).0);
        let notes: Vec<Value> = [57, 60, 64].iter().map(|p| json!({"pitch": p, "start": 0, "length": 3.5})).collect();
        let (err, msg) = call(&mut sv, 5, "add_clip", json!({"track": 0, "name": "Chord", "bars": 1, "notes": notes, "bar": 0, "length_bars": 2}));
        assert!(!err, "{msg}");
        let (err, msg) = call(&mut sv, 6, "add_clip", json!({"track": 0, "notes": [{"pitch": 300}], "bar": 0}));
        assert!(err && msg.contains("out of range"), "{msg}");
        let (err, msg) = call(&mut sv, 7, "add_track", json!({"sound": "No Such Sound"}));
        assert!(err && msg.contains("list_sounds"), "{msg}");
        assert_eq!(sv.tools().song.tracks.len(), 1, "a failed edit leaves the Set as it was");
        // an LFO mapped to the chorus's first control moves it (and a non-modulator can't map)
        assert!(!call(&mut sv, 30, "add_device", json!({"track": 0, "device": "mod_lfo"})).0);
        let n = sv.tools().song.tracks[0].devices.len();
        let ctl = sv.tools().song.tracks[0].devices[1].info().unwrap().params[0].id;
        let (err, msg) = call(&mut sv, 31, "map_modulator", json!({"track": 0, "modulator": n - 1, "device": 1, "control": ctl}));
        assert!(!err, "{msg}");
        let chorus_uid = sv.tools().song.tracks[0].devices[1].uid;
        assert_eq!(sv.tools().song.tracks[0].devices[n - 1].mod_target, Some((chorus_uid, 0)));
        assert!(call(&mut sv, 32, "map_modulator", json!({"track": 0, "modulator": 1, "device": 0, "control": ctl})).0);
        // an existing clip's notes are rewritten (and a clip that isn't there is refused)
        let (err, msg) = call(&mut sv, 20, "set_clip_notes", json!({"track": 0, "clip": 0, "notes": [{"pitch": 48, "start": 0}]}));
        assert!(!err, "{msg}");
        assert_eq!(sv.tools().song.tracks[0].arrangement[0].clip.notes.len(), 1);
        let (err, _) = call(&mut sv, 21, "set_clip_notes", json!({"track": 0, "clip": 5, "notes": []}));
        assert!(err);
        // a vast clip or a note past the Arrangement's reach is refused or held in (#495)
        let (err, msg) = call(&mut sv, 23, "set_clip_notes", json!({"track": 0, "clip": 0, "notes": [{"pitch": 60, "start": 1e300, "length": 1e300}]}));
        assert!(err && msg.contains("out of range"), "{msg}");
        let (err, msg) = call(&mut sv, 24, "set_clip_notes", json!({"track": 0, "clip": 0, "bars": 1e12, "notes": [{"pitch": 60, "start": 0}]}));
        assert!(!err, "{msg}");
        let bar = sv.tools().song.bar_len();
        assert!(sv.tools().song.tracks[0].arrangement[0].clip.length <= 256.0 * bar + 1e-9, "held to 256 bars");
        assert!(!call(&mut sv, 25, "undo", json!({})).0);
        assert!(!call(&mut sv, 22, "undo", json!({})).0);
        let (err, msg) = call(&mut sv, 8, "export_audio", json!({"file": "../escape.wav"}));
        assert!(err && msg.contains("plain file name"), "{msg}");
        let (err, msg) = call(&mut sv, 9, "export_audio", json!({"file": "song.m4a"}));
        assert!(!err, "{msg}");
        assert!(dir.join("song.m4a").is_file());
        let (err, _) = call(&mut sv, 10, "save_set", json!({"file": "song"}));
        assert!(!err);
        let back = crate::app::load_set(&dir.join("song.ablecraft")).unwrap();
        assert_eq!(back.tracks[0].arrangement[0].clip.notes.len(), 3);
        assert!(!call(&mut sv, 11, "undo", json!({})).0);
    }

    /// Nor over many calls: an edit that brings the Set past its total of notes is refused (and
    /// taken back), and the undo steps together hold no more than MAX_UNDO_NOTES notes (#769).
    #[test]
    fn many_calls_cant_flood_the_set_or_the_undo() {
        let td = crate::test_dir::TestDir::new("mcp-total");
        let mut st = Studio::new(td.join("mcp"));
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        st.run("add_track", &json!({"name": "Keys"})).unwrap();
        let ti = st.song.tracks.len() - 1;
        let note = |k: usize| Note { pitch: 60, start: k as f64 * 0.001, len: 0.001, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        // a Set already just under the total, in clips of 100,000 notes
        let full = |n: usize| {
            let mut c = Clip::midi("full", [0, 0, 0], 4.0);
            c.notes = (0..n).map(note).collect();
            c
        };
        for _ in 0..9 {
            st.song.tracks[ti].arrangement.push(ArrClip::new(0.0, 4.0, full(MAX_CALL_NOTES)));
        }
        st.song.tracks[ti].arrangement.push(ArrClip::new(0.0, 4.0, full(MAX_CALL_NOTES - 10)));
        // (the new notes go in a clip of their own, far under its own cap)
        st.song.tracks[ti].arrangement.push(ArrClip::new(4.0, 4.0, full(0)));
        let k = st.song.tracks[ti].arrangement.len() - 1;
        let before = set_size(&st.song).0;
        let notes: Vec<Value> = (0..20).map(|i| json!({"pitch": 62, "start": i as f64 * 0.1})).collect();
        let msg = st.run("set_clip_notes", &json!({"track": ti, "clip": k, "mode": "add", "notes": notes})).unwrap_err();
        assert!(msg.contains("too big") && msg.contains("notes"), "{msg}");
        assert_eq!(set_size(&st.song).0, before, "taken back");
        // the undo steps: a Set of 300,000 notes edited ten times keeps no more than the budget
        st.song.tracks[ti].arrangement = vec![ArrClip::new(0.0, 4.0, full(MAX_CALL_NOTES)), ArrClip::new(0.0, 4.0, full(MAX_CALL_NOTES)), ArrClip::new(0.0, 4.0, full(MAX_CALL_NOTES))];
        st.undo.clear();
        for k in 0..10 {
            st.run("set_tempo_key", &json!({"tempo": 100 + k})).unwrap();
        }
        let kept: usize = st.undo.iter().map(|s| set_size(s).0).sum();
        assert!(kept <= MAX_UNDO_NOTES && !st.undo.is_empty(), "{} undo steps hold {kept} notes", st.undo.len());
    }

    /// A settings tool with nothing to change is refused, and leaves no undo step (#1686); a clip put in a
    /// slot names the one it replaced (#1687); `length_bars` in a scene is refused, not left out (#1688);
    /// and a very short `bars` is a quarter of a bar for both note tools (#1689).
    #[test]
    fn an_assistant_is_told_what_happened() {
        let dir = crate::test_dir::TestDir::new("mcp-1686");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        st.run("add_track", &json!({"name": "Keys"})).unwrap();
        let t = st.song.tracks.len() - 1;
        st.run("add_clip", &json!({"track": t, "scene": 0, "name": "Bass", "bars": 1})).unwrap();
        let steps = st.undo.len();
        for (tool, args) in [("set_tempo_key", json!({})), ("set_mix", json!({"track": t})), ("set_clip", json!({"track": t, "scene": 0}))] {
            let e = st.run(tool, &args).unwrap_err();
            assert!(e.contains("give what to change"), "{tool}: {e}");
        }
        let e = st.run("add_clip", &json!({"track": t, "scene": 0, "length_bars": 8})).unwrap_err();
        assert!(e.contains("length_bars") && e.contains("bars"), "{e}");
        assert_eq!(st.undo.len(), steps, "no undo step for what was refused");
        // (each on its own is enough)
        for (tool, args) in [("set_tempo_key", json!({"key": "D"})), ("set_tempo_key", json!({"scale": "minor"})), ("set_mix", json!({"track": t, "mute": false})), ("set_mix", json!({"track": t, "pan": 0.5}))] {
            st.run(tool, &args).unwrap_or_else(|e| panic!("{tool} {args}: {e}"));
        }
        let said = st.run("add_clip", &json!({"track": t, "scene": 0, "name": "Lead", "bars": 1})).unwrap();
        assert!(said.contains("replaced") && said.contains("Bass"), "{said}");
        let said = st.run("add_clip", &json!({"track": t, "scene": 1, "name": "Pad", "bars": 0.125})).unwrap();
        assert!(!said.contains("replaced"), "{said}");
        let short = st.song.tracks[t].slots[1].as_ref().unwrap().length;
        st.run("set_clip_notes", &json!({"track": t, "scene": 0, "notes": [], "bars": 0.125})).unwrap();
        assert_eq!((short, st.song.tracks[t].slots[0].as_ref().unwrap().length), (1.0, 1.0));
        // a send the Set has no return for
        st.song.returns.truncate(1);
        st.song.fix();
        assert!(st.run("set_mix", &json!({"track": t, "send_b": 0.5})).unwrap_err().contains("no return track B"));
    }

    /// An assistant can't flood the Set in one call: effects on a new track, devices on a track,
    /// notes in a call and in a clip are capped, each with an error it reads (#361).
    #[test]
    fn one_call_cant_flood_the_set() {
        let dir = crate::test_dir::TestDir::new("mcp4");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        let many: Vec<&str> = vec!["mod_lfo"; MAX_CALL_EFFECTS + 1];
        assert!(st.run("add_track", &json!({"effects": many})).unwrap_err().contains("at most"));
        st.run("add_track", &json!({"name": "Keys"})).unwrap();
        let t = st.song.tracks.len() - 1;
        for _ in 0..MAX_TRACK_DEVICES {
            if st.run("add_device", &json!({"track": t, "device": "eq_three"})).is_err() {
                break;
            }
        }
        assert!(st.song.tracks[t].devices.len() <= MAX_TRACK_DEVICES);
        assert!(st.run("add_device", &json!({"track": t, "device": "eq_three"})).is_err());
        let notes: Vec<serde_json::Value> = (0..MAX_CALL_NOTES + 1).map(|_| json!({"pitch": 60})).collect();
        assert!(st.run("add_clip", &json!({"track": t, "bar": 0, "bars": 1, "notes": notes})).unwrap_err().contains("at most"));
    }

    /// An assistant's devices go where the interface would put them: an instrument only on a
    /// MIDI track and in the old one's place, MIDI effects before it; a case the interface
    /// refuses is an error, with nothing left half-made (#194).
    #[test]
    fn devices_go_where_the_interface_puts_them() {
        let dir = crate::test_dir::TestDir::new("mcp3");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        let n = st.song.tracks.len();
        // an audio track with a synth is refused, and no track is left behind
        assert!(st.run("add_track", &json!({"kind": "audio", "sound": "subtractive_synth"})).unwrap_err().contains("MIDI track"));
        assert_eq!(st.song.tracks.len(), n);
        st.run("add_track", &json!({"name": "Keys", "sound": "subtractive_synth", "effects": ["room_reverb"]})).unwrap();
        let t = st.song.tracks.len() - 1;
        // a second instrument takes the first one's place; an arpeggiator goes before it
        st.run("add_device", &json!({"track": t, "device": "duo_synth"})).unwrap();
        st.run("add_device", &json!({"track": t, "device": "midi_arp"})).unwrap();
        let kinds: Vec<&str> = st.song.tracks[t].devices.iter().map(|d| d.kind.as_str()).collect();
        assert_eq!(kinds, vec!["midi_arp", "duo_synth", "room_reverb"]);
    }

    /// set_info's length in seconds follows the Song Tempo lane, as playback does: half the
    /// tempo, twice the length (#1083).
    #[test]
    fn set_infos_length_follows_the_tempo_lane() {
        let dir = crate::test_dir::TestDir::new("mcp-1083");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        st.run("add_track", &json!({"name": "Keys"})).unwrap();
        st.run("add_clip", &json!({"track": 0, "bar": 0, "bars": 30})).unwrap();
        assert!((st.info()["length_seconds"].as_f64().unwrap() - 60.0).abs() < 0.01);
        st.song.master.auto.push(crate::model::tempo_lane(&[(0.0, 60.0, 0.0)]));
        let secs = st.info()["length_seconds"].as_f64().unwrap();
        assert!((secs - 120.0).abs() < 0.5, "{secs}");
    }

    /// A note's value given as text (or anything but a number), and an effect that isn't a name,
    /// is refused, saying which, and nothing is changed: they were read as none given, and every
    /// note landed on the first beat (#1232).
    #[test]
    fn wrongly_typed_values_in_a_list_are_refused() {
        let dir = crate::test_dir::TestDir::new("mcp-1232");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({})).unwrap();
        st.run("add_track", &json!({"name": "Keys"})).unwrap();
        st.run("add_clip", &json!({"track": 0, "bar": 0, "bars": 1, "notes": [{"pitch": 60}]})).unwrap();
        let before = serde_json::to_string(&st.song).unwrap();
        for (key, note) in [("pitch", json!({"pitch": "60"})), ("start", json!({"pitch": 64, "start": "4"})), ("length", json!({"pitch": 64, "length": [2]})), ("velocity", json!({"pitch": 64, "velocity": true}))] {
            for (tool, more) in [("set_clip_notes", json!({"track": 0, "clip": 0})), ("add_clip", json!({"track": 0, "bar": 2, "bars": 1}))] {
                let mut args = more;
                args["notes"] = json!([{"pitch": 62}, note]);
                let args = checked_args(tool, &args).unwrap_or(args);
                let e = st.run(tool, &args).expect_err(key);
                assert!(e.contains(key) && e.contains("number"), "{tool}, {key}: {e}");
            }
        }
        for effects in [json!(["chorus", 5]), json!([{"name": "chorus"}])] {
            let e = st.run("add_track", &json!({"name": "FX", "effects": effects})).expect_err("effects");
            assert!(e.contains("effects"), "{e}");
        }
        assert_eq!(serde_json::to_string(&st.song).unwrap(), before, "nothing was written");
        st.run("set_clip_notes", &json!({"track": 0, "clip": 0, "notes": [{"pitch": 64, "start": 2, "length": 0.5, "velocity": 90}]})).unwrap();
        st.run("add_track", &json!({"name": "FX", "effects": ["chorus"]})).unwrap();
    }

    /// A misspelt, missing or unknown setting is refused with the ones there are, a mode or kind
    /// AbleCraft doesn't have too, and nothing is taken as "none" (#1076, #1077).
    #[test]
    fn misspelt_settings_are_refused() {
        for (name, args, said) in [
            ("set_clip_notes", json!({"track": 0, "clip": 0, "note": []}), "notes"),
            ("set_clip_notes", json!({"track": 0, "clip": 0, "notes": [], "mode": "append"}), "add"),
            ("set_mix", json!({"track": 0, "volume": -6}), "volume_db"),
            ("select", json!({"track": "1"}), "integer"),
            ("script_run", json!({"mode": "dry_run"}), "trial"),
            ("add_track", json!({"kind": "Audio track"}), "audio"),
            ("script_write", json!({"code": "x", "mode": "besides"}), "beside"),
        ] {
            let e = checked_args(name, &args).expect_err(name);
            assert!(e.contains(said), "{name}: {e}");
        }
        assert_eq!(checked_args("set_clip_notes", &json!({"track": 0, "clip": 0, "notes": {}})), Ok(json!({"track": 0, "clip": 0, "notes": []})), "an empty Luau table is an empty list");
        assert_eq!(checked_args("live_state", &Value::Null), Ok(json!({})));
        let dir = crate::test_dir::TestDir::new("mcp-1076");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({})).unwrap();
        st.run("add_track", &json!({"name": "Keys"})).unwrap();
        st.run("add_clip", &json!({"track": 0, "bar": 0, "bars": 1, "notes": [{"pitch": 60}]})).unwrap();
        for notes in [json!("60"), json!({"pitch": 61}), json!([{"pitch": 61, "vel": 80}])] {
            assert!(st.run("set_clip_notes", &json!({"track": 0, "clip": 0, "notes": notes})).is_err(), "{notes}");
        }
        assert_eq!(st.song.tracks[0].arrangement[0].clip.notes.len(), 1, "the clip's note stays");
        assert!(st.run("add_track", &json!({"name": "n".repeat(300)})).is_err());
    }

    /// A frozen track takes no new clip or notes from an assistant, as the Arrangement refuses
    /// them: it plays its render, and Unfreeze lost them (#709).
    #[test]
    fn a_frozen_track_takes_no_clips_or_notes() {
        let dir = crate::test_dir::TestDir::new("mcp-709");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        st.run("add_track", &json!({"name": "Keys", "sound": "subtractive_synth"})).unwrap();
        let t = st.song.tracks.len() - 1;
        st.run("add_clip", &json!({"track": t, "name": "Riff", "bar": 0, "bars": 1, "notes": [{"pitch": 60}]})).unwrap();
        st.song.tracks[t].frozen = Some(Box::new(st.song.tracks[t].clone()));
        let before = st.song.tracks[t].arrangement.len();
        let e = st.run("add_clip", &json!({"track": t, "name": "More", "bar": 2, "bars": 1, "notes": [{"pitch": 62}]})).unwrap_err();
        assert!(e.contains("frozen"), "{e}");
        let e = st.run("set_clip_notes", &json!({"track": t, "bar": 0, "notes": [{"pitch": 64}]})).unwrap_err();
        assert!(e.contains("frozen"), "{e}");
        assert_eq!(st.song.tracks[t].arrangement.len(), before, "nothing added");
        assert_eq!(st.song.tracks[t].arrangement[0].clip.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), [60], "nothing changed");
    }

    /// map_modulator refuses what the device panel doesn't offer: a modulator onto itself, onto
    /// another modulator; onto another device's control it still maps (#767).
    #[test]
    fn map_modulator_refuses_itself_and_other_modulators() {
        let dir = crate::test_dir::TestDir::new("mcp-767");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        st.run("add_track", &json!({"name": "Keys", "sound": "subtractive_synth"})).unwrap();
        let t = st.song.tracks.len() - 1;
        st.run("add_device", &json!({"track": t, "device": "mod_lfo"})).unwrap();
        st.run("add_device", &json!({"track": t, "device": "mod_lfo"})).unwrap();
        let lfos: Vec<usize> = st.song.tracks[t].devices.iter().enumerate().filter(|(_, d)| d.kind == "mod_lfo").map(|(i, _)| i).collect();
        let synth = st.song.tracks[t].devices.iter().position(|d| d.kind == "subtractive_synth").unwrap();
        let (a, b) = (lfos[0], lfos[1]);
        let rate = st.song.tracks[t].devices[a].info().unwrap().params[0].id;
        let e = st.run("map_modulator", &json!({"track": t, "modulator": a, "device": a, "control": rate})).unwrap_err();
        assert!(e.contains("itself"), "{e}");
        let e = st.run("map_modulator", &json!({"track": t, "modulator": a, "device": b, "control": rate})).unwrap_err();
        assert!(e.contains("is a modulator"), "{e}");
        assert!(st.song.tracks[t].devices[a].mod_target.is_none(), "nothing mapped");
        let ctl = st.song.tracks[t].devices[synth].info().unwrap().params[0].id;
        st.run("map_modulator", &json!({"track": t, "modulator": a, "device": synth, "control": ctl})).unwrap();
        assert!(st.song.tracks[t].devices[a].mod_target.is_some(), "another device's control is still mapped");
    }

    /// set_clip_notes with bars on an Arrangement clip makes it play those bars there - not only
    /// the clip longer inside its old place - cutting what it now overlaps, and says so (#740).
    #[test]
    fn set_clip_notes_bars_reach_the_arrangement() {
        let dir = crate::test_dir::TestDir::new("mcp-740");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        st.run("add_track", &json!({"name": "Keys", "sound": "subtractive_synth"})).unwrap();
        let t = st.song.tracks.len() - 1;
        let bar = st.song.bar_len();
        st.run("add_clip", &json!({"track": t, "name": "Riff", "bar": 0, "bars": 1, "length_bars": 1, "notes": [{"pitch": 60}]})).unwrap();
        st.run("add_clip", &json!({"track": t, "name": "Later", "bar": 2, "bars": 1, "length_bars": 1, "notes": [{"pitch": 62}]})).unwrap();
        let notes: Vec<Value> = (4..16).map(|b| json!({"pitch": 64, "start": b})).collect();
        let msg = st.run("set_clip_notes", &json!({"track": t, "clip": 0, "bars": 4, "notes": notes})).unwrap();
        let riff = st.song.tracks[t].arrangement.iter().find(|a| a.clip.name == "Riff").expect("the clip");
        assert!((riff.len - 4.0 * bar).abs() < 1e-9, "it plays four bars in the Arrangement: {}", riff.len / bar);
        assert!(!st.song.tracks[t].arrangement.iter().any(|a| a.clip.name == "Later"), "the clip it now covers is replaced");
        assert!(msg.contains("4 bars in the Arrangement") && msg.contains("replaced 1 clip"), "{msg}");
    }

    /// set_clip_notes with bars on a clip that doesn't loop and has an End marker plays the new
    /// bars: its End marker moves with its length - the clip stopped at the old marker, and the
    /// notes after it weren't heard (#841). In the Arrangement and in a Session slot.
    #[test]
    fn set_clip_notes_bars_move_the_end_marker() {
        let dir = crate::test_dir::TestDir::new("mcp-841");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        st.run("add_track", &json!({"name": "Keys", "sound": "subtractive_synth"})).unwrap();
        let t = st.song.tracks.len() - 1;
        let bar = st.song.bar_len();
        st.run("add_clip", &json!({"track": t, "name": "Riff", "bar": 0, "bars": 1, "length_bars": 1, "notes": [{"pitch": 60}]})).unwrap();
        st.run("add_clip", &json!({"track": t, "name": "Slot", "scene": 0, "bars": 1, "notes": [{"pitch": 60}]})).unwrap();
        // both made not to loop, with an End marker at the end of their one bar
        let tr = &mut st.song.tracks[t];
        for c in [&mut tr.arrangement[0].clip, tr.slots[0].as_mut().unwrap()] {
            (c.looping, c.end_marker) = (false, bar);
        }
        let notes: Vec<Value> = (4..16).map(|b| json!({"pitch": 64, "start": b})).collect();
        let msg = st.run("set_clip_notes", &json!({"track": t, "clip": 0, "bars": 4, "notes": notes})).unwrap();
        let riff = st.song.tracks[t].arrangement.iter().find(|a| a.clip.name == "Riff").expect("the clip");
        assert!(crate::model::clip_end(&riff.clip) >= 4.0 * bar - 1e-9, "it plays to its new end: {}", crate::model::clip_end(&riff.clip));
        let heard = crate::editops::arr_clip_notes(riff).iter().filter(|n| n.pitch == 64).count();
        assert_eq!(heard, 12, "every new note is heard");
        assert!(msg.contains("4 bars in the Arrangement"), "{msg}");
        st.run("set_clip_notes", &json!({"track": t, "scene": 0, "bars": 4, "notes": notes})).unwrap();
        let slot = st.song.tracks[t].slots[0].as_ref().unwrap();
        assert!((crate::model::clip_end(slot) - 4.0 * bar).abs() < 1e-9, "the slot's clip plays four bars: {}", crate::model::clip_end(slot) / bar);
    }

    /// A clip placed over part of another cuts only the time it takes; Set files with a folder
    /// are written, nameless ones refused; replacing the Set keeps at most 100 undo steps; the
    /// live instructions have no runs of spaces.
    #[test]
    fn edits_take_only_what_they_need() {
        let dir = crate::test_dir::TestDir::new("mcp2");
        let mut st = Studio::new(dir.to_path_buf());
        st.run("new_set", &json!({"tempo": 120})).unwrap();
        // a frozen track's devices can't be changed - Unfreeze would drop the change (#362)
        let ft = st.song.add_track(TrackKind::Audio, 0);
        st.song.tracks[ft].frozen = Some(Box::new(st.song.tracks[ft].clone()));
        assert!(st.run("add_device", &json!({"track": ft, "device": "Room Reverb"})).unwrap_err().contains("frozen"));
        st.song.tracks.remove(ft);
        // a name that is no scale is refused, not taken as major (#367)
        assert!(st.run("set_tempo_key", &json!({"scale": "aeolian"})).is_err());
        assert!(st.run("set_tempo_key", &json!({"scale": " Minor "})).unwrap().contains("minor"));
        st.run("add_track", &json!({"name": "Keys"})).unwrap();
        let bar = st.song.bar_len();
        st.run("add_clip", &json!({"track": 0, "name": "Long", "bar": 0, "bars": 16, "notes": [{"pitch": 60}]})).unwrap();
        let msg = st.run("add_clip", &json!({"track": 0, "name": "Short", "bar": 3, "bars": 1, "length_bars": 1})).unwrap();
        assert!(msg.contains("split 1 clip"), "{msg}");
        let spans: Vec<(f64, f64, String)> = st.song.tracks[0].arrangement.iter().map(|a| (a.start / bar, (a.start + a.len) / bar, a.clip.name.clone())).collect();
        assert_eq!(spans, vec![(0.0, 3.0, "Long".into()), (3.0, 4.0, "Short".into()), (4.0, 16.0, "Long".into())]);
        // saving: a folder in the name is made; no name is refused (no hidden ".ablecraft")
        st.run("save_set", &json!({"file": "mixes/song"})).unwrap();
        assert!(dir.join("mixes").join("song.ablecraft").is_file());
        assert!(st.run("save_set", &json!({"file": ""})).is_err());
        assert!(st.run("save_set", &json!({"file": ".ablecraft"})).is_err());
        assert!(!dir.join(".ablecraft").exists());
        // a cut leaves no fades at the cut: only the clip's own ends keep theirs
        st.song.tracks[0].arrangement.retain(|a| a.clip.name == "Long" && a.start < 1.0);
        st.song.tracks[0].arrangement[0].len = 16.0 * bar;
        st.song.tracks[0].arrangement[0].fade_in = 0.5;
        st.song.tracks[0].arrangement[0].fade_out = 0.5;
        st.run("add_clip", &json!({"track": 0, "bar": 3, "bars": 1, "length_bars": 1})).unwrap();
        let fades: Vec<(f64, f64)> = st.song.tracks[0].arrangement.iter().map(|a| (a.fade_in, a.fade_out)).collect();
        assert_eq!(fades, vec![(0.5, 0.0), (0.0, 0.0), (0.0, 0.5)]);
        // far or vast clips are refused or held to the Arrangement's end
        assert!(st.run("add_clip", &json!({"track": 0, "bar": 1e12, "length_bars": 1e12})).is_err());
        st.run("add_clip", &json!({"track": 0, "bar": 990, "length_bars": 1e12})).unwrap();
        // (far too long to export: at 120 BPM that is about 33 minutes)
        let msg = st.run("export_audio", &json!({"file": "long.wav"})).unwrap_err();
        assert!(msg.contains("at most 20 minutes"), "{msg}");
        let last = st.song.tracks[0].arrangement.last().unwrap();
        assert!((last.start + last.len) / bar <= MAX_BAR + 1.0 + 1e-9);
        // MIDI clips only on MIDI tracks
        st.run("add_track", &json!({"name": "Vox", "kind": "audio"})).unwrap();
        let msg = st.run("add_clip", &json!({"track": 1, "bar": 0})).unwrap_err();
        assert!(msg.contains("audio track"), "{msg}");
        // Sets open only from the MCP folder
        assert!(st.run("open_set", &json!({"path": dir.join("mixes").join("song.ablecraft").to_string_lossy()})).is_err());
        st.run("open_set", &json!({"path": "mixes/song.ablecraft"})).unwrap();
        assert!(st.replaced);
        for _ in 0..120 {
            st.run("new_set", &json!({})).unwrap();
        }
        assert_eq!(st.undo.len(), 100);
        st.live = true;
        assert!(!st.instructions().contains("  "), "{}", st.instructions());
        // (the keys of the person's computer - #1922)
        crate::commands::as_on_a_mac(|| assert!(st.instructions().contains("can undo it with \u{2318}Z, and"), "{}", st.instructions()));
    }
}
