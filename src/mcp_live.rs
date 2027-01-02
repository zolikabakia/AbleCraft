//! MCP in the running AbleCraft (Settings > MCP): AI assistants work on the Set that is open,
//! and the person sees each change.
//!
//! The app serves MCP over HTTP on this computer only (`http://127.0.0.1:PORT/mcp`, JSON-RPC 2.0,
//! the "Streamable HTTP" transport answering with plain JSON). Assistants that start a program
//! connect through `ablecraft --mcp-stdio`, a small bridge that forwards each line of stdin to
//! the running app and prints the answers. The tools are the same as `ablecraft --mcp`
//! (src/mcp.rs), plus `transport`; the protocol is craft-libs' `craft-mcp-server`.
//!
//! Guardrails:
//! - off until the person turns it on; only this computer can connect (127.0.0.1, Host and
//!   Origin checked against browser tricks), and every request needs the secret access token;
//! - four permission levels: Read only, Play & navigate, Edit (every edit is undoable), Full
//!   (also opening, saving and exporting files, only inside AbleCraft's MCP folder);
//! - "Ask me before each change": an edit waits for the person's Allow / Deny (declined after a
//!   minute without an answer);
//! - a requests-per-minute limit, size limits on requests, and an activity log of every call.

use crate::app::App;
use craft_mcp_server::{Info, Options, SUPPORTED_VERSIONS, Server, text_result};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// The largest request body accepted: room for the most notes one call may hold (100,000, about 100
/// characters each; at 1 MiB the note limit couldn't be reached - #1691).
pub(crate) const MAX_BODY: usize = 16 << 20;
/// Most messages in one batch.
const MAX_BATCH: usize = 100;
/// The largest request head (request line and headers) accepted.
const MAX_HEAD: usize = 16 * 1024;
/// Connections served at the same time.
const MAX_CONNECTIONS: usize = 8;
/// How long a change may wait for the person's answer.
pub const CONFIRM_TIMEOUT: Duration = Duration::from_secs(60);
/// The version assumed for a request with neither a version header nor a session.
const ASSUMED_VERSION: &str = "2025-03-26";
/// The first version without JSON-RPC batches.
const NO_BATCHES_FROM: &str = "2025-06-18";
/// Sessions remembered at the same time (the oldest is forgotten first).
const MAX_SESSIONS: usize = 64;

/// The permission levels, lowest first: (name, what it allows).
pub const LEVELS: [(&str, &str); 4] = [
    ("Read only", "Assistants can look at the Set (tracks, devices, clips, tempo), see what plays right now and follow your changes as you make them, and change nothing."),
    ("Play & navigate", "Also play, stop and move the playhead, and launch and stop clips and scenes."),
    ("Edit", "Also edit the Set: tracks, devices, clips, notes, mixing, tempo and key. Every change can be undone with Ctrl+Z."),
    ("Full", "Also save the open project to its own file, open Sets, save and export files inside AbleCraft's MCP folder, and freeze, bounce and consolidate (they write audio files beside the Set)."),
];

/// The actions that render audio to a file (into the Set's Samples folder, or AbleCraft's own):
/// Full level, and named as file writes in the Allow window. At Edit level they let an assistant
/// write files in the person's project folder, which Ctrl+Z doesn't take back (#738).
pub const RENDERS_FILES: &[&str] = &["edit.consolidate", "edit.freeze_track", "edit.bounce", "edit.paste_bounced"];

/// The permission level an AbleCraft action (a catalogued command) needs when an assistant
/// runs it, or `None` when assistants may never run it: it needs the person (a dialog, a file
/// picker, typing), quits or closes windows, or changes their setup (the audio engine, the
/// computer keyboard, MIDI and key mapping).
pub fn command_level(id: &str) -> Option<u8> {
    let cmd = crate::commands::COMMANDS.iter().find(|c| c.id == id)?;
    if cmd.label.ends_with("...") || cmd.label.ends_with('\u{2026}') {
        return None;
    }
    if matches!(
        id,
        "file.quit" | "file.close_window" | "view.full_screen" | "view.second_window" | "edit.rename" | "options.midi_map" | "options.key_map" | "options.audio_engine" | "options.computer_keyboard" | "view.search_browser"
        // (arming and recording take the room's sound - the microphone - which no level's text
        // offers; showing the browser puts the typing cursor in its search box, taking the
        // person's next keys)
        | "edit.arm_track" | "playback.record_arrangement" | "playback.record_session" | "navigate.browser"
        // (they change the person's saved settings - the interface zoom, the Clip View's height
        // - which no level offers: #494)
        | "view.zoom_in" | "view.zoom_out" | "view.expand_clip_view"
        // (the Console's place, the Arrangement's header side and Follow are saved settings
        // too: #604)
        | "view.console" | "view.headers_left" | "options.follow" | "view.script"
        // (and the Info View and History panel switches: #649)
        | "view.info" | "view.history_panel"
        // (windows of AbleCraft's own over the person's work, as Settings says: #1764)
        | "view.help_view" | "navigate.help_view" | "view.undo_history"
    ) {
        return None;
    }
    let group = id.split('.').next().unwrap_or("");
    Some(match (group, id) {
        (_, "file.new" | "file.save") => 3,
        (_, id) if RENDERS_FILES.contains(&id) => 3,
        // (it changes the Set - a track's take lanes shown, an undo step - so it is an edit, not
        // a view: #493)
        (_, "view.take_lanes") => 2,
        (_, id) if id.starts_with("options.quantization") || matches!(id, "options.smaller_quantization" | "options.larger_quantization") => 2,
        ("playback" | "view" | "navigate", _) => 1,
        (_, "arrange.zoom_back" | "arrange.zoom_in_time" | "arrange.zoom_out_time" | "arrange.triplet_grid" | "session.launch_selected" | "options.draw_mode" | "options.highlight_scales") => 1,
        ("edit" | "create" | "clip" | "arrange" | "options" | "notes", _) => 2,
        _ => return None,
    })
}

/// The token of an `Authorization: Bearer <token>` header, the scheme in any case (RFC 7235:
/// a client writing `bearer` was refused - #498).
fn bearer_token(header: &str) -> Option<&str> {
    craft_http_server::bearer_token(header.trim().as_bytes()).and_then(|t| std::str::from_utf8(t).ok()).map(str::trim)
}

/// The level a tool call needs (an action's own, for run_command).
pub fn call_level(name: &str, args: &Value) -> Option<u8> {
    if name == "run_command" {
        return command_level(args.get("id").and_then(Value::as_str).unwrap_or(""));
    }
    // (a trial run changes nothing: reading level, and nobody is asked)
    if name == "script_run" && crate::scriptview::is_trial(args) {
        return Some(0);
    }
    crate::mcp::tool_level(name)
}

/// The sessions given out at `initialize`: (session id, protocol version), oldest first.
type Sessions = Arc<Mutex<VecDeque<(String, String)>>>;

fn session_version(sessions: &Sessions, sid: &str) -> Option<String> {
    let list = sessions.lock().ok()?;
    list.iter().find(|(s, _)| same_secret(s, sid)).map(|(_, v)| v.clone())
}

fn add_session(sessions: &Sessions, sid: String, version: &str) {
    if let Ok(mut list) = sessions.lock() {
        list.push_back((sid, version.to_string()));
        while list.len() > MAX_SESSIONS {
            list.pop_front();
        }
    }
}

fn end_session(sessions: &Sessions, sid: &str) -> bool {
    let Ok(mut list) = sessions.lock() else {
        return false;
    };
    let before = list.len();
    list.retain(|(s, _)| !same_secret(s, sid));
    list.len() != before
}

/// One JSON-RPC message (or batch) from a client, with where to send the answer.
pub struct McpRequest {
    pub msg: Value,
    /// `None`: nothing to answer (only notifications).
    pub reply: mpsc::Sender<Option<Value>>,
    /// When it arrived: the HTTP side gives up `http_deadline` after it, and the app neither
    /// runs it nor keeps it waiting for Allow past that (#911).
    pub at: Instant,
}

/// The HTTP server thread; dropping it stops it.
pub struct McpServer {
    pub port: u16,
    stop: Arc<AtomicBool>,
    pub rx: mpsc::Receiver<McpRequest>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for McpServer {
    /// Stops the thread and waits for it (at most one 25 ms nap), so the port is free again
    /// when this returns: a server started next on the same port (a new token) can listen.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl McpServer {
    /// Listen on 127.0.0.1:`port` (0: any free port). `ctx` wakes the app when a request
    /// comes in.
    pub fn start(port: u16, token: String, ctx: Option<egui::Context>) -> Result<McpServer, String> {
        if token.len() < 16 {
            return Err("the access token is missing".into());
        }
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("Could not listen on port {port}: {e}"))?;
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
        listener.set_nonblocking(true).map_err(|e| format!("Could not listen on port {port}: {e}"))?;
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let stop2 = stop.clone();
        let active = Arc::new(AtomicUsize::new(0));
        let token = Arc::new(token);
        let sessions: Sessions = Arc::default();
        // connections over the limit are answered "busy" on a thread of their own, one at a
        // time, so accepting never waits on them (more than 16 waiting: dropped)
        let (busy_tx, busy_rx) = mpsc::sync_channel::<TcpStream>(16);
        std::thread::Builder::new()
            .name("mcp-busy".into())
            .spawn(move || {
                for s in busy_rx {
                    too_busy(s);
                }
            })
            .map_err(|e| e.to_string())?;
        let thread = std::thread::Builder::new()
            .name("mcp-server".into())
            .spawn(move || {
                while !stop2.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, addr)) => {
                            if !addr.ip().is_loopback() {
                                continue;
                            }
                            // all connection threads busy: said, not just dropped (a client
                            // would only see a reset)
                            if active.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
                                let _ = busy_tx.try_send(stream);
                                continue;
                            }
                            // the slot is given back when its guard goes - when the connection
                            // ends, its thread panics, or the thread can't start
                            let slot = ConnSlot::take(&active);
                            let (tx, token, ctx, sessions) = (tx.clone(), token.clone(), ctx.clone(), sessions.clone());
                            let _ = std::thread::Builder::new().name("mcp-conn".into()).spawn(move || {
                                let _slot = slot;
                                serve(stream, &token, port, &tx, ctx.as_ref(), &sessions);
                            });
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(25)),
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(McpServer { port, stop, rx, thread: Some(thread) })
    }
}

/// One of the `MAX_CONNECTIONS` connection slots, held while a connection is served and given
/// back when dropped (also when the thread serving it panics).
struct ConnSlot(Arc<AtomicUsize>);

impl ConnSlot {
    fn take(active: &Arc<AtomicUsize>) -> ConnSlot {
        active.fetch_add(1, Ordering::Relaxed);
        ConnSlot(active.clone())
    }
}

impl Drop for ConnSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// A connection over `MAX_CONNECTIONS`: 503 with a Retry-After, after taking in what the
/// client has sent so far (briefly - this runs on the "busy" thread, one at a time), so the answer isn't
/// lost to a reset.
fn too_busy(mut stream: TcpStream) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
    // the request read past - its headers, then the body its Content-Length gives - within
    // 200 ms and `MAX_HEAD` + `REFUSED_BODY` bytes, so the 503 isn't lost to a reset
    let until = Instant::now() + Duration::from_millis(200);
    let mut head: Vec<u8> = Vec::new();
    let (mut total, mut need) = (0usize, None::<usize>);
    let mut buf = [0u8; 16 * 1024];
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || need.is_some_and(|n| total >= n) || total > MAX_HEAD + REFUSED_BODY {
            break;
        }
        let _ = stream.set_read_timeout(Some(left));
        let n = match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        total += n;
        if need.is_none() && head.len() <= MAX_HEAD {
            head.extend_from_slice(&buf[..n]);
            if let Some(end) = head_end(&head) {
                need = Some(end + content_length(&head[..end]).min(REFUSED_BODY));
            }
        }
    }
    respond(&mut stream, "503 Service Unavailable", "text/plain", "AbleCraft is busy with other assistant connections; try again in a moment", "Retry-After: 1\r\n");
}

/// The socket read with one deadline for the whole request: a client that sends its headers
/// a byte at a time can't hold a connection thread longer than that.
struct Deadline {
    s: TcpStream,
    until: Instant,
}

impl Read for Deadline {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        let _ = self.s.set_read_timeout(Some(left));
        self.s.read(buf)
    }
}

/// How long a client has to send its request's head, and a refused one's body.
const REQUEST_TIME: Duration = Duration::from_secs(10);

/// How long a client with the token has to send a body of `len` bytes: five seconds more for each
/// MiB, so a big request still arrives on a busy computer.
fn body_time(len: usize) -> Duration {
    REQUEST_TIME + Duration::from_secs(5) * len.min(MAX_BODY * 2).div_ceil(1 << 20) as u32
}

/// The most of a refused request's body read before answering (enough for any honest request
/// to get its answer rather than a reset; a client without the token gets no more).
const REFUSED_BODY: usize = 64 * 1024;

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &str, extra: &str) {
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra}\r\n{body}", body.len());
    let _ = stream.flush();
}

fn rpc_error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// Compare without leaking how much matched through timing.
fn same_secret(a: &str, b: &str) -> bool {
    craft_http_server::token_matches(a.as_bytes(), b.as_bytes())
}

/// Is this Host / Origin header this computer (not a web page posing as it)?
fn local_name(v: &str, port: u16, origin: bool) -> bool {
    let v = v.trim().to_ascii_lowercase();
    let host = if origin { v.strip_prefix("http://") } else { Some(v.as_str()) };
    host.is_some_and(|h| craft_http_server::host_matches_loopback(h, port))
}

/// For tests: the ports whose server has queued a request for the app, one entry a request, so a
/// test can wait for its request to be queued instead of guessing a time (#994).
#[cfg(test)]
pub(crate) static QUEUED_ON: std::sync::Mutex<Vec<u16>> = std::sync::Mutex::new(Vec::new());

/// Answer one HTTP connection: checks, then hand the JSON-RPC message to the app and wait.
fn serve(mut stream: TcpStream, token: &str, port: u16, tx: &mpsc::Sender<McpRequest>, ctx: Option<&egui::Context>, sessions: &Sessions) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let Ok(read_half) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(Deadline { s: read_half, until: Instant::now() + REQUEST_TIME });
    let mut head = 0usize;
    let mut line = String::new();
    // (every line is read through a bound - what is left of `MAX_HEAD`, and one more byte to
    // tell "too long": a client sending bytes with no line break can't make it hold more)
    if reader.by_ref().take(MAX_HEAD as u64 + 1).read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    head += line.len();
    if head > MAX_HEAD {
        return respond(&mut stream, "414 URI Too Long", "text/plain", "", "");
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut headers: Vec<(String, String)> = vec![];
    loop {
        let mut h = String::new();
        match reader.by_ref().take((MAX_HEAD - head) as u64 + 1).read_line(&mut h) {
            Ok(0) | Err(_) => return,
            Ok(n) => head += n,
        }
        if head > MAX_HEAD {
            return respond(&mut stream, "431 Request Header Fields Too Large", "text/plain", "", "");
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let header = |k: &str| headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let len: usize = header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    // the checks that need no body come first: a client without the token gets only a short
    // read of its body (`REFUSED_BODY`, enough for the answer to arrive rather than a reset -
    // refusing with the body unread can reset the connection on Windows), never the whole of it
    let refusal: Option<(&str, &str, &str)> = if !header("host").is_some_and(|h| local_name(h, port, false)) {
        // only this computer: a web page in a browser cannot pose as it (and HTTP/1.1 always
        // names the host)
        Some(("403 Forbidden", "host not allowed", ""))
    } else if header("origin").is_some_and(|o| !local_name(o, port, true)) {
        // (`Origin: null` is a sandboxed frame or a file:// or data: page: web content too)
        Some(("403 Forbidden", "origin not allowed", ""))
    } else if path.split('?').next() != Some("/mcp") {
        Some(("404 Not Found", "AbleCraft's MCP lives at /mcp", ""))
    } else if method != "POST" && method != "DELETE" {
        // no server-sent event stream (GET): AbleCraft never sends requests of its own
        Some(("405 Method Not Allowed", "", "Allow: POST, DELETE\r\n"))
    } else if !header("authorization").and_then(bearer_token).is_some_and(|t| same_secret(t.trim(), token)) {
        Some(("401 Unauthorized", "missing or wrong access token (AbleCraft: Settings > MCP)", "WWW-Authenticate: Bearer\r\n"))
    } else {
        None
    };
    if let Some((status, why, extra)) = refusal {
        let _ = std::io::copy(&mut reader.by_ref().take(len.min(REFUSED_BODY) as u64), &mut std::io::sink());
        return respond(&mut stream, status, "text/plain", why, extra);
    }
    // the body, read whole before any other answer (for the same reason)
    reader.get_mut().until = Instant::now() + body_time(len);
    let body = if len <= MAX_BODY {
        let mut body = vec![0u8; len];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        Some(body)
    } else {
        // (too large to keep: read past it, up to a bound, so the 413 still arrives)
        let _ = std::io::copy(&mut reader.by_ref().take(len.min(MAX_BODY * 2) as u64), &mut std::io::sink());
        None
    };
    if method == "DELETE" {
        return match header("mcp-session-id") {
            Some(sid) if end_session(sessions, sid) => respond(&mut stream, "200 OK", "text/plain", "", ""),
            Some(_) => respond(&mut stream, "404 Not Found", "text/plain", "unknown session", ""),
            None => respond(&mut stream, "400 Bad Request", "text/plain", "Mcp-Session-Id is missing", ""),
        };
    }
    if len == 0 {
        return respond(&mut stream, "411 Length Required", "text/plain", "", "");
    }
    let Some(body) = body else {
        let why = format!("the request is {len} bytes, and AbleCraft takes at most {MAX_BODY} (16 MiB): send it in smaller parts, such as the notes over several calls");
        return respond(&mut stream, "413 Payload Too Large", "text/plain", &why, "");
    };
    let header_version = header("mcp-protocol-version").map(str::to_string);
    if let Some(v) = &header_version
        && !SUPPORTED_VERSIONS.contains(&v.as_str()) {
            let err = rpc_error(&Value::Null, -32600, &format!("unsupported MCP-Protocol-Version {v}; AbleCraft speaks {}", SUPPORTED_VERSIONS.join(", ")));
            return respond(&mut stream, "400 Bad Request", "application/json", &err.to_string(), "");
        }
    if header("content-type").is_some_and(|c| !c.to_ascii_lowercase().starts_with("application/json")) {
        return respond(&mut stream, "415 Unsupported Media Type", "text/plain", "send application/json", "");
    }
    let msg: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => {
            let err = rpc_error(&Value::Null, -32700, &format!("parse error: {e}"));
            return respond(&mut stream, "400 Bad Request", "application/json", &err.to_string(), "");
        }
    };
    let is_init = msg.get("method").and_then(|m| m.as_str()) == Some("initialize");
    // a session id from an earlier run (or one that was ended) is unknown: the assistant starts
    // again with initialize; requests without one are still served
    let session_v = match header("mcp-session-id") {
        Some(sid) if !is_init => match session_version(sessions, sid) {
            Some(v) => Some(v),
            None => {
                let err = rpc_error(&Value::Null, -32001, "unknown or ended session: initialize again");
                return respond(&mut stream, "404 Not Found", "application/json", &err.to_string(), "");
            }
        },
        _ => None,
    };
    let version = header_version.or(session_v).unwrap_or_else(|| ASSUMED_VERSION.to_string());
    if msg.is_array() && version.as_str() >= NO_BATCHES_FROM {
        let err = rpc_error(&Value::Null, -32600, "batches are not part of MCP 2025-06-18 and later: send one message per request");
        return respond(&mut stream, "400 Bad Request", "application/json", &err.to_string(), "");
    }
    let id = msg.get("id").cloned().unwrap_or(Value::Null);
    let msg_kind = msg.clone();
    let (rtx, rrx) = mpsc::channel();
    if tx.send(McpRequest { msg, reply: rtx, at: Instant::now() }).is_err() {
        return respond(&mut stream, "503 Service Unavailable", "text/plain", "", "");
    }
    #[cfg(test)]
    QUEUED_ON.lock().unwrap_or_else(|e| e.into_inner()).push(port);
    if let Some(ctx) = ctx {
        ctx.request_repaint();
    }
    // an edit may wait for the person to allow it
    match rrx.recv_timeout(http_deadline(&msg_kind)) {
        Ok(Some(v)) => {
            let mut extra = String::new();
            if is_init
                && let Some(pv) = v.pointer("/result/protocolVersion").and_then(|x| x.as_str()) {
                    let sid = new_token()[..32].to_string();
                    extra = format!("Mcp-Session-Id: {sid}\r\n");
                    add_session(sessions, sid, pv);
                }
            respond(&mut stream, "200 OK", "application/json", &v.to_string(), &extra)
        }
        Ok(None) => respond(&mut stream, "202 Accepted", "text/plain", "", ""),
        Err(_) => {
            let err = rpc_error(&id, -32000, "AbleCraft did not answer in time");
            respond(&mut stream, "504 Gateway Timeout", "application/json", &err.to_string(), "")
        }
    }
}

/// How long the HTTP side waits for the app's answer to `msg` from its arrival before it says
/// it timed out (504): the app takes it on only within this, so a call told it timed out never
/// runs afterwards and a retry can't run it twice (#911).
fn http_deadline(msg: &Value) -> Duration {
    answer_wait(msg) + Duration::from_secs(15)
}

/// The longest an answer to `msg` can take: a minute for the person's Allow, and for an export
/// (rendered on a worker thread) up to half an hour more.
fn answer_wait(msg: &Value) -> Duration {
    let export = calls_in(msg).iter().any(|(n, _)| n == "export_audio");
    CONFIRM_TIMEOUT + if export { EXPORT_TIMEOUT } else { Duration::ZERO }
}

/// The most changes one message may hold when the person is asked (the Allow window lists
/// them all).
const MAX_ASKED: usize = 8;

/// The longest an assistant's export may render.
const EXPORT_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// A new random access token (64 hex characters).
pub fn new_token() -> String {
    // (32 bytes from the system's random source; only if that fails, the hashed time below)
    let mut b = [0u8; 32];
    if getrandom::fill(&mut b).is_ok() {
        return b.iter().map(|x| format!("{x:02x}")).collect();
    }
    use std::hash::{BuildHasher, Hasher};
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mut out = String::new();
    for i in 0..4u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u128(nanos);
        h.write_u32(std::process::id());
        h.write_usize(&out as *const String as usize);
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

/// What a client remembers between messages: the session given at initialize and the protocol
/// version agreed there (sent back as headers on every later request).
#[derive(Default, Debug, Clone)]
pub struct Link {
    pub session: Option<String>,
    pub version: Option<String>,
}

/// POST one message within `link`'s session; an initialize answer fills `link` in.
pub fn post_in(port: u16, token: &str, body: &str, link: &mut Link) -> Result<(u16, String), String> {
    let mut more = String::new();
    if let Some(s) = &link.session {
        more.push_str(&format!("Mcp-Session-Id: {s}\r\n"));
    }
    if let Some(v) = &link.version {
        more.push_str(&format!("MCP-Protocol-Version: {v}\r\n"));
    }
    // (read before connecting: the server's time for the request runs from then on)
    let wait = answer_wait(&serde_json::from_str(body).unwrap_or(Value::Null)) + Duration::from_secs(30);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|e| format!("cannot reach AbleCraft on port {port}: {e}"))?;
    let _ = s.set_read_timeout(Some(wait));
    write!(
        s,
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nAuthorization: Bearer {token}\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .map_err(|e| e.to_string())?;
    let resp = read_answer(&mut s).map_err(|e| e.to_string())?;
    let (head, body) = resp.split_once("\r\n\r\n").unwrap_or((resp.as_str(), ""));
    let status = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    if status == 200 {
        if let Some(sid) = head.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim().eq_ignore_ascii_case("mcp-session-id").then(|| v.trim().to_string())
        }) {
            link.session = Some(sid);
        }
        if let Some(v) = serde_json::from_str::<Value>(body).ok().and_then(|v| v.pointer("/result/protocolVersion").and_then(|x| x.as_str()).map(str::to_string)) {
            link.version = Some(v);
        }
    }
    Ok((status, body.to_string()))
}

/// The server's whole answer: up to the end its Content-Length gives, however the connection ends then
/// (after a big request Windows can reset it, and the answer, all there, was lost).
fn read_answer(s: &mut impl Read) -> std::io::Result<String> {
    let mut got: Vec<u8> = vec![];
    let mut buf = [0u8; 16 * 1024];
    let mut whole = None;
    while whole.is_none_or(|n| got.len() < n) {
        let n = match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        got.extend_from_slice(&buf[..n]);
        if whole.is_none()
            && let Some(end) = head_end(&got) {
                whole = Some(end + content_length(&got[..end]));
            }
    }
    String::from_utf8(got).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Where an HTTP head ends - past its empty line - once it is all there.
fn head_end(b: &[u8]) -> Option<usize> {
    b.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
}

/// The Content-Length an HTTP head gives (0: none).
fn content_length(head: &[u8]) -> usize {
    String::from_utf8_lossy(head).to_ascii_lowercase().lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0)
}

/// Whether a running AbleCraft has MCP on and answers on its port.
pub fn app_is_listening() -> bool {
    let p = crate::prefs::read_saved();
    p.mcp_enabled && TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], p.mcp_port)), Duration::from_millis(300)).is_ok()
}

/// `ablecraft --mcp-stdio`: newline-delimited JSON-RPC on stdin/stdout, forwarded to the running
/// AbleCraft (its port and token come from the saved settings, read for every message, so
/// turning MCP on or a new token works without restarting the assistant).
pub fn stdio_bridge() -> i32 {
    bridge(std::io::stdin().lock(), std::io::stdout(), || {
        let p = crate::prefs::read_saved();
        p.mcp_enabled.then_some((p.mcp_port, p.mcp_token))
    });
    0
}

/// How many calls the bridge has waiting for their answers at once (less than `MAX_CONNECTIONS`, so
/// another assistant still gets through).
const BRIDGE_CALLS: usize = 6;
/// How long the bridge lets a call be answered before it passes the next one on.
const BRIDGE_HOLD: Duration = Duration::from_millis(250);

/// The bridge: each line of `lines` passed on, each answer written to `out` as a line as it comes.
/// `app`: AbleCraft's port and token, or None with MCP off. Calls answered at once go one after
/// another, so each finds what the one before did; while one waits - a long export, `wait_for_change` -
/// the next are passed on beside it: they weren't read until it was answered, and a ping got none
/// (#1684).
fn bridge(mut lines: impl BufRead, out: impl Write + Send, app: impl Fn() -> Option<(u16, String)> + Sync) {
    let (out, link, app) = (Mutex::new(out), Mutex::new(Link::default()), &app);
    let (out, link) = (&out, &link);
    let open = |l: &Mutex<Link>| l.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let waiting = &AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let mut raw = vec![];
        while {
            raw.clear();
            lines.read_until(b'\n', &mut raw).is_ok_and(|n| n > 0)
        } {
            // (one that isn't text is answered as such, and the next one read: it ended the bridge - #1762)
            let Ok(line) = String::from_utf8(std::mem::take(&mut raw)) else {
                let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
                let _ = writeln!(out, "{}", rpc_error(&Value::Null, -32700, "the message isn't UTF-8 text"));
                let _ = out.flush();
                continue;
            };
            let line = line.trim_end_matches(['\r', '\n']).to_string();
            if line.trim().is_empty() {
                continue;
            }
            let init = serde_json::from_str::<Value>(&line).is_ok_and(|m| m.get("method").and_then(Value::as_str) == Some("initialize"));
            if init {
                *link.lock().unwrap_or_else(|e| e.into_inner()) = Link::default();
            }
            let (done, answered) = mpsc::channel::<()>();
            waiting.fetch_add(1, Ordering::AcqRel);
            let call = Arc::new(line);
            let pass = {
                let call = call.clone();
                move || {
                    let mut l = open(link);
                    let had = l.session.clone();
                    let answer = pass_on(&call, app(), &mut l);
                    {
                        // (what the answer said of the session, unless another began meanwhile)
                        let mut now = link.lock().unwrap_or_else(|e| e.into_inner());
                        if now.session == had {
                            *now = l;
                        }
                    }
                    if let Some(a) = answer {
                        let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
                        let _ = writeln!(out, "{a}");
                        let _ = out.flush();
                    }
                    waiting.fetch_sub(1, Ordering::AcqRel);
                    drop(done);
                }
            };
            match std::thread::Builder::new().name("ablecraft-mcp-bridge".into()).spawn_scoped(scope, pass) {
                // (the others need the session initialize begins; and not too many at once)
                Ok(_) if init => {
                    let _ = answered.recv();
                }
                Ok(_) => {
                    let _ = answered.recv_timeout(BRIDGE_HOLD);
                    while waiting.load(Ordering::Acquire) >= BRIDGE_CALLS {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
                Err(e) => {
                    waiting.fetch_sub(1, Ordering::AcqRel);
                    if let Some(a) = no_answer(&call, &format!("the bridge couldn't start a thread: {e}")) {
                        let _ = writeln!(out.lock().unwrap_or_else(|e| e.into_inner()), "{a}");
                    }
                }
            }
        }
    });
}

/// The bridge's own answer to `line`, which AbleCraft gave none to: `why`, for each request of a batch
/// (which got no answer at all - #1763); none for a notification.
fn no_answer(line: &str, why: &str) -> Option<String> {
    let msg = serde_json::from_str::<Value>(line).ok()?;
    let error = |m: &Value| m.get("id").map(|id| rpc_error(id, -32000, why));
    match msg.as_array() {
        Some(batch) => {
            let all: Vec<Value> = batch.iter().filter_map(error).collect();
            (!all.is_empty()).then(|| Value::Array(all).to_string())
        }
        None => error(&msg).map(|a| a.to_string()),
    }
}

/// One line of the bridge's, passed on to AbleCraft within `link`'s session: what to answer, if
/// anything.
fn pass_on(line: &str, app: Option<(u16, String)>, link: &mut Link) -> Option<String> {
    let Some((port, token)) = app else {
        return no_answer(line, "MCP is off in AbleCraft: turn it on in Settings > MCP");
    };
    let mut r = post_in(port, &token, line, link);
    if matches!(r, Ok((404, _))) && link.session.is_some() {
        // AbleCraft was restarted and does not know the old session: carry on without
        link.session = None;
        r = post_in(port, &token, line, link);
    }
    let is_rpc = |b: &str| serde_json::from_str::<Value>(b).is_ok_and(|v| v.is_array() || v.get("jsonrpc").is_some());
    match r {
        Ok((_, body)) if is_rpc(&body) => Some(body),
        Ok((202, _)) => None,
        Ok((code, body)) => no_answer(line, &format!("AbleCraft answered {code}: {body}")),
        Err(e) => no_answer(line, &format!("{e} (is AbleCraft running with MCP on?)")),
    }
}

/// A change waiting for the person's Allow / Deny.
pub struct McpPending {
    pub msg: Value,
    pub reply: mpsc::Sender<Option<Value>>,
    pub at: Instant,
    pub what: String,
    /// The calls the window lists (name, arguments): what Allow lets through.
    pub asked: Vec<(String, Value)>,
    /// The script the window shows, for a script_run: kept with this question, so a later one
    /// can't change what this one's Allow runs (#1167).
    pub script: Option<String>,
}

/// The app's side of MCP.
#[derive(Default)]
pub struct McpState {
    pub server: Option<McpServer>,
    /// The (port, token) the server was started with.
    pub running_with: Option<(u16, String)>,
    pub status: String,
    /// Recent calls, newest last.
    pub log: VecDeque<String>,
    pub calls: VecDeque<Instant>,
    pub pending: VecDeque<McpPending>,
    /// The person allowed every change until the app closes (or the MCP settings change).
    pub allow_all: bool,
    /// The permission level and "Ask me" setting `allow_all` was given under: changing either
    /// (raising the level, say) ends it.
    pub allow_all_under: (u8, bool),
    /// When to try starting the server again after it could not listen (a port still busy).
    pub retry_at: Option<Instant>,
    /// Exports rendering on worker threads, answered when they finish.
    pub exports: Vec<McpExport>,
    /// An export the call just handled started (its answer comes later).
    started_export: Option<mpsc::Receiver<Result<String, String>>>,
    /// The message being handled is a batch (wait_for_change and export_audio answer later,
    /// so they must come on their own).
    in_batch: bool,
    /// The changes the Allow window listed for the message being handled, which the person
    /// allowed: they (and only they) run without counting toward the per-minute limit; any
    /// other change in it that would need asking is refused (`None`: not a message the person
    /// allowed).
    listed: Option<Vec<(String, Value)>>,
    /// The protocol and the tools (src/mcp.rs), the open Set swapped in for each call.
    studio: Option<Server<crate::mcp::Studio>>,
    /// wait_for_change calls waiting for the person's next change.
    pub waits: Vec<McpWait>,
    /// How many of the edit steps (`edit_gen`) the assistants made: a wait ends on the
    /// person's edits only (#497).
    own_edits: u64,
    /// What the assistants' calls set going that lands later - the transport, and a track's clip
    /// launched or stopped on the beat - with when it was asked: a waiting assistant isn't woken
    /// when it lands (#826). Cleared once it lands, or is given up.
    own_target: Vec<(OwnTarget, Instant)>,
    /// The taskbar was asked to flash for the change waiting now (minimized window).
    pub asked_attention: bool,
    /// The window's context, for the actions run_command runs.
    pub ctx: Option<egui::Context>,
    /// The question the Allow window shows (when it was asked) and since when, in the window's time.
    shown: Option<(Instant, f64)>,
}

/// What an assistant's call set going: the transport playing or not, or a track (by id) to play
/// a scene or none.
#[derive(Clone, Copy, PartialEq, Debug)]
enum OwnTarget {
    Playing(bool),
    Clip(u64, Option<usize>),
}

/// A clip by fixed identity (see `App::clip_key`).
#[derive(Clone, Copy)]
enum ClipKey {
    /// A slot: its track's id, its scene's id and its clip's id (none: an empty slot).
    Slot(u64, u64, Option<u64>),
    Arr(u64, f64, f64, u64),
}

/// The selection before an assistant's call, by identity (`App::selection_keys`).
pub(crate) struct SelKeys {
    track: Option<u64>,
    /// The selected device's id (on the selected track, return or Main): a number alone named
    /// another device once an assistant put one in front - #768.
    device: Option<u64>,
    clip: Option<ClipKey>,
    editor: Option<ClipKey>,
    editor_notes: Option<Vec<crate::model::Note>>,
    /// The Arrangement clips picked with the selected one (Ctrl+click).
    multi: Vec<ClipKey>,
    /// How many picks the person had made (`Selection::picks`).
    picks: u64,
}

/// An export_audio rendering on a worker thread, with a copy of the Set.
pub struct McpExport {
    id: Value,
    what: String,
    rx: mpsc::Receiver<Result<String, String>>,
    reply: mpsc::Sender<Option<Value>>,
}

/// A wait_for_change call waiting for the person.
pub struct McpWait {
    pub msg: Value,
    pub reply: mpsc::Sender<Option<Value>>,
    pub until: Instant,
    snap: LiveSnap,
}

/// What an assistant waiting for a change compares against.
#[derive(Clone, PartialEq)]
struct LiveSnap {
    edits: u64,
    playing: bool,
    /// Each track's playing scene, by the track's fixed id (positions move when tracks are
    /// added or deleted).
    clips: Vec<(u64, Option<usize>)>,
    sel: (String, String),
}

impl LiveSnap {
    /// What changed since `before`, in words (empty when nothing did).
    fn differences(&self, before: &LiveSnap, app: &App) -> Vec<String> {
        let mut out = vec![];
        if self.edits != before.edits {
            out.push(match app.last_change() {
                Some(c) => format!("The Set was edited (last change: {c})."),
                None => "The Set was edited.".to_string(),
            });
        }
        if self.playing != before.playing {
            out.push(if self.playing { "Playback started.".into() } else { "Playback stopped.".into() });
        }
        if self.clips != before.clips {
            for &(uid, now) in &self.clips {
                // (a track added since: it had nothing playing)
                let was = before.clips.iter().find(|(u, _)| *u == uid).and_then(|(_, p)| *p);
                if now != was {
                    let name = app.song.tracks.iter().find(|t| t.uid == uid).map(|t| t.name.clone()).unwrap_or_default();
                    out.push(match now {
                        Some(sc) => format!("{name} plays scene {sc}."),
                        None => format!("{name} stopped its clip."),
                    });
                }
            }
        }
        if self.sel != before.sel && out.is_empty() {
            out.push("The selection moved.".into());
        }
        out
    }
}


/// The tools/call messages in `msg` (one request or a batch): (name, arguments).
fn calls_in(msg: &Value) -> Vec<(String, Value)> {
    let msgs: Vec<&Value> = match msg.as_array() {
        Some(a) => a.iter().collect(),
        None => vec![msg],
    };
    msgs.into_iter()
        .filter(|m| m.get("method").and_then(Value::as_str) == Some("tools/call"))
        .map(|m| {
            let p = m.get("params").cloned().unwrap_or(Value::Null);
            (p.get("name").and_then(Value::as_str).unwrap_or("").to_string(), p.get("arguments").cloned().unwrap_or(Value::Null))
        })
        .collect()
}

/// The answer to a batch of more than `MAX_BATCH` messages: each is answered on the window's
/// thread, so thousands of them in one request held the window up (#1431).
fn too_many(msg: &Value) -> Option<Value> {
    let n = msg.as_array().map_or(0, Vec::len);
    (n > MAX_BATCH).then(|| rpc_error(&Value::Null, -32600, &format!("{n} messages in one request: send at most {MAX_BATCH}")))
}

/// The folder an assistant's files go in (AbleCraft's MCP folder; a test's own folder in tests).
fn mcp_dir() -> std::path::PathBuf {
    #[cfg(test)]
    if let Some(d) = TEST_MCP_DIR.with(|d| d.borrow().clone()) {
        return d;
    }
    crate::prefs::app_dir().join("MCP")
}

#[cfg(test)]
thread_local! {
    /// A test's own folder for the assistant's files, so no test writes in the real one.
    pub(crate) static TEST_MCP_DIR: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// A tools/call answer with an error the assistant can read.
fn tool_error(m: &Value, why: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": m.get("id").cloned().unwrap_or(Value::Null), "result": text_result(why, true)})
}

/// Answer a waiting message (one request or a batch) with the same refusal for each request.
fn refuse(msg: &Value, why: &str) -> Option<Value> {
    match msg.as_array() {
        Some(batch) => {
            let out: Vec<Value> = batch.iter().filter(|m| m.get("id").is_some() && m.get("method").is_some()).map(|m| tool_error(m, why)).collect();
            (!out.is_empty()).then_some(Value::Array(out))
        }
        None => Some(tool_error(msg, why)),
    }
}

/// What Ctrl+Z can do about a waiting change, for the Allow window: a file written stays
/// written; a replaced Set comes back, but no longer tied to its file; the rest undoes.
fn undo_note(msg: &Value) -> &'static str {
    let calls = calls_in(msg);
    let command = |want: &str| calls.iter().any(|(n, a)| n == "run_command" && a.get("id").and_then(Value::as_str) == Some(want));
    // (File > New closes the Set for an empty one - asking first about unsaved changes - and
    // keeps no undo step for it, unlike the new_set tool)
    if command("file.new") {
        return "It replaces your Set with a new, empty one (you're asked to save changes first); Ctrl+Z can't bring yours back.";
    }
    let writes = calls.iter().any(|(n, a)| {
        matches!(n.as_str(), "save_set" | "export_audio" | "save_project") || (n == "run_command" && a.get("id").and_then(Value::as_str).is_some_and(|id| id.starts_with("file.") || RENDERS_FILES.contains(&id)))
    });
    if writes {
        return "It writes a file, which Ctrl+Z can't take back.";
    }
    if calls.iter().any(|(n, _)| matches!(n.as_str(), "new_set" | "load_demo" | "open_set")) {
        return "It replaces your Set: Ctrl+Z brings yours back, but unsaved and no longer tied to its file (save it with File > Save As).";
    }
    // (after an undo, Ctrl+Z takes one more of the person's own steps - #1765)
    if calls.last().is_some_and(|(n, _)| n == "undo") || (command("edit.undo") && calls.last().is_some_and(|(n, _)| n == "run_command")) {
        return "It undoes the last change: Edit > Redo brings that back.";
    }
    "It can be undone with Ctrl+Z."
}

/// The changes of a waiting message, described short, for the log.
fn short_list(asked: &[(String, Value)]) -> String {
    asked.iter().map(|(n, a)| describe_call(n, a)).collect::<Vec<_>>().join("; ")
}

/// A short readable description of a tool call for the log: its arguments cut to 90
/// characters.
fn describe_call(name: &str, args: &Value) -> String {
    describe_call_upto(name, args, 90)
}

/// A tool call described with all its arguments, for the Allow window: what Allow approves
/// is all there to read.
fn describe_call_full(name: &str, args: &Value) -> String {
    describe_call_upto(name, args, usize::MAX)
}

fn describe_call_upto(name: &str, args: &Value, most: usize) -> String {
    let what = match name {
        "set_info" => "look at the Set",
        "list_sounds" => "list the sounds",
        "transport" => "play, stop or move the playhead",
        "new_set" => "replace the Set with an empty one",
        "load_demo" => "replace the Set with a demo",
        "open_set" => "open a Set file",
        "set_tempo_key" => "change the tempo or key",
        "add_track" => "add a track",
        "add_device" => "add a device",
        "set_device_control" => "change a device control",
        "add_clip" => "write a clip",
        "set_mix" => "change a track's mix",
        "undo" => "undo the last change",
        "save_set" => "save the Set to a file",
        "export_audio" => "export audio to a file",
        "set_clip_notes" => "write a clip's notes",
        "live_state" => "look at what is playing",
        "wait_for_change" => "wait for your next change",
        "launch" => "launch or stop clips",
        "save_project" => "save the project",
        "list_commands" => "list the actions",
        "map_modulator" => "map a modulator",
        "reset_device" => "reset a device to its defaults",
        "select" => "select",
        "set_clip" => "change a clip",
        "script_read" => "read the script",
        "script_write" => "write the script",
        "script_run" if crate::scriptview::is_trial(args) => "trial-run the script (changes nothing)",
        "script_run" => "run the script in the Script window",
        "script_output" => "read the script's output",
        "run_command" => {
            let id = args.get("id").and_then(Value::as_str).unwrap_or("?");
            return match crate::commands::COMMANDS.iter().find(|c| c.id == id) {
                Some(c) => format!("run \"{}\" ({id})", c.label),
                None => format!("run {id}"),
            };
        }
        _ => name,
    };
    let a: String = args.as_object().filter(|o| !o.is_empty()).map(|_| args.to_string()).unwrap_or_default().chars().take(most).collect();
    if a.is_empty() { what.to_string() } else { format!("{what}  {a}") }
}

/// hh:mm:ss of the local day (for the activity log).
fn clock_now() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

impl App {
    /// One request the HTTP side handed over. One whose HTTP wait has run out is answered as
    /// timed out and changes nothing; a change waiting for Allow is timed from its arrival, not
    /// from when the app took it (#911: the app 20 s behind, Allow clicked at 58 s, ran a change
    /// the assistant had been told timed out, and its retry ran it twice).
    pub(crate) fn mcp_take(&mut self, req: McpRequest) {
        if req.at.elapsed() >= http_deadline(&req.msg) {
            self.mcp_log("timed out before AbleCraft could take it: nothing changed".into());
            let _ = req.reply.send(refuse(&req.msg, "AbleCraft did not answer in time: nothing was changed"));
            return;
        }
        // (before the Allow window lists it, and before it is taken apart)
        if let Some(why) = too_many(&req.msg) {
            self.mcp_log("refused: too many messages in one request".into());
            let _ = req.reply.send(Some(why));
            return;
        }
        // wait_for_change answers later, when the person changes something
        if let Some(secs) = self.mcp_wait_request(&req.msg) {
            match secs {
                Ok(secs) => {
                    let snap = self.live_snapshot();
                    self.mcp.waits.push(McpWait { msg: req.msg, reply: req.reply, until: Instant::now() + Duration::from_secs_f64(secs), snap });
                }
                Err(why) => {
                    let _ = req.reply.send(Some(tool_error(&req.msg, &why)));
                }
            }
            return;
        }
        match self.mcp_waits_for_person(&req.msg) {
            // (more changes in one message than the Allow window can show: refused whole,
            // never allowed on the strength of a part)
            Some(asked) if asked.len() > MAX_ASKED => {
                let why = format!("this message holds {} changes that need the person's Allow; send at most {MAX_ASKED} at a time", asked.len());
                self.mcp_log(format!("refused: {why}"));
                let _ = req.reply.send(refuse(&req.msg, &why));
            }
            Some(asked) => {
                // (in full in the window; cut short in the log)
                let mut what = asked.iter().map(|(n, a)| describe_call_full(n, a)).collect::<Vec<_>>().join("\n");
                // a script to run: the window shows it whole, and it runs only as shown (src/scriptview.rs)
                let script = asked.iter().any(|(n, _)| n == "script_run").then(|| self.script.doc.text.clone());
                if let Some(text) = &script {
                    what.push_str(&format!("\n\nThe script (in the Script window), which runs as shown here; its edits are one undo step:\n\n{text}"));
                }
                self.mcp_log(format!("waiting for you: {}", asked.iter().map(|(n, a)| describe_call(n, a)).collect::<Vec<_>>().join("; ")));
                self.mcp.pending.push_back(McpPending { msg: req.msg, reply: req.reply, at: req.at, what, asked, script });
            }
            None => self.mcp_answer(req.msg, req.reply, None),
        }
    }

    /// Keep the server in step with Settings and answer requests. Runs in every pass's logic
    /// step, also while the window is minimized, so assistants work in real time; the Allow /
    /// Deny window (`mcp_confirm_window`) is drawn in the window's own pass.
    pub fn mcp_logic(&mut self, ctx: &egui::Context) {
        if self.mcp.ctx.is_none() {
            self.mcp.ctx = Some(ctx.clone());
        }
        let want = if self.prefs.mcp_enabled {
            if self.prefs.mcp_token.len() < 16 {
                self.prefs.mcp_token = new_token();
                self.prefs.save();
            }
            Some((self.prefs.mcp_port, self.prefs.mcp_token.clone()))
        } else {
            None
        };
        if self.mcp.running_with != want {
            // (requests already queued for the old server are refused in words, not left to
            // time out - #500)
            if let Some(s) = self.mcp.server.take() {
                for req in s.rx.try_iter() {
                    let _ = req.reply.send(refuse(&req.msg, "the MCP settings changed"));
                }
            }
            self.mcp.allow_all = false;
            // waiting changes are answered: the settings they were asked under are gone
            for p in std::mem::take(&mut self.mcp.pending) {
                let _ = p.reply.send(refuse(&p.msg, "the MCP settings changed"));
            }
            for w in std::mem::take(&mut self.mcp.waits) {
                let _ = w.reply.send(refuse(&w.msg, "the MCP settings changed"));
            }
            self.mcp.status = "Off".into();
            // (a failed start is tried again below, every 2 s, until it listens or the settings
            // change: being recorded here doesn't mean it is running)
            self.mcp.retry_at = want.as_ref().map(|_| Instant::now());
            self.mcp.running_with = want.clone();
        }
        if let (Some((port, token)), None, Some(at)) = (&want, &self.mcp.server, self.mcp.retry_at) {
            if Instant::now() >= at {
                match McpServer::start(*port, token.clone(), Some(ctx.clone())) {
                    Ok(s) => {
                        self.mcp.status = format!("Listening on http://127.0.0.1:{}/mcp", s.port);
                        self.mcp.server = Some(s);
                        self.mcp.retry_at = None;
                    }
                    Err(e) => {
                        self.mcp.status = format!("{e} (trying again)");
                        self.mcp.retry_at = Some(Instant::now() + Duration::from_secs(2));
                    }
                }
            }
            if self.mcp.server.is_none() {
                ctx.request_repaint_after(Duration::from_secs(2));
            }
        }
        // asking switched off: the changes that waited for the person go ahead, in order
        if !self.prefs.mcp_confirm && !self.mcp.pending.is_empty() {
            while let Some(p) = self.mcp.pending.pop_front() {
                // (the person didn't see these: they count toward the per-minute limit)
                self.mcp_log(format!("asking is off: {}", short_list(&p.asked)));
                self.mcp_answer(p.msg, p.reply, None);
            }
        }
        // exports rendering on worker threads: answered as they finish
        if !self.mcp.exports.is_empty() {
            let mut keep = Vec::new();
            for e in std::mem::take(&mut self.mcp.exports) {
                match e.rx.try_recv() {
                    Ok(r) => {
                        self.mcp_log(match &r {
                            Ok(_) => format!("{}  ok", e.what),
                            Err(why) => format!("{}  failed: {why}", e.what),
                        });
                        let result = match r {
                            Ok(t) => text_result(t, false),
                            Err(why) => text_result(why, true),
                        };
                        let _ = e.reply.send(Some(json!({"jsonrpc": "2.0", "id": e.id, "result": result})));
                    }
                    Err(mpsc::TryRecvError::Empty) => keep.push(e),
                    Err(mpsc::TryRecvError::Disconnected) => {
                        let _ = e.reply.send(Some(json!({"jsonrpc": "2.0", "id": e.id, "result": text_result("the export stopped without finishing", true)})));
                    }
                }
            }
            self.mcp.exports = keep;
            if !self.mcp.exports.is_empty() {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        // "Allow all" holds only for the permission and asking it was given under
        if self.mcp.allow_all && self.mcp.allow_all_under != (self.prefs.mcp_level.min(3), self.prefs.mcp_confirm) {
            self.mcp.allow_all = false;
            self.mcp_log("\"Allow all\" ended: the permission or asking setting changed".into());
        }
        let incoming: Vec<McpRequest> = match &self.mcp.server {
            Some(s) => s.rx.try_iter().collect(),
            None => vec![],
        };
        for req in incoming {
            self.mcp_take(req);
        }
        // unanswered for a minute: declined
        while self.mcp.pending.front().is_some_and(|p| p.at.elapsed() > CONFIRM_TIMEOUT) {
            if let Some(p) = self.mcp.pending.pop_front() {
                self.mcp_log(format!("declined (no answer): {}", short_list(&p.asked)));
                let _ = p.reply.send(refuse(&p.msg, "the person did not answer in time"));
            }
        }
        // (what an assistant set going is ticked off as it lands, waiting or not: left standing,
        // it took the person's own Play later for the assistant's - #1082)
        if !self.mcp.own_target.is_empty() {
            let now = self.live_snapshot();
            self.absorb_own(&now);
        }
        // waiting assistants: answered at the person's next change, or when their time is up
        if !self.mcp.waits.is_empty() {
            let now = self.live_snapshot();
            let mut keep = Vec::new();
            for w in std::mem::take(&mut self.mcp.waits) {
                let what = now.differences(&w.snap, self);
                if what.is_empty() && Instant::now() < w.until {
                    keep.push(w);
                    continue;
                }
                let said = if what.is_empty() { "Nothing changed while waiting.".to_string() } else { what.join(" ") };
                self.mcp_log(format!("wait_for_change  {said}"));
                let body = json!({"changed": !what.is_empty(), "what": said, "state": self.live_state()});
                let id = w.msg.get("id").cloned().unwrap_or(Value::Null);
                let _ = w.reply.send(Some(json!({"jsonrpc": "2.0", "id": id, "result": {"content": [{"type": "text", "text": body.to_string()}], "structuredContent": body, "isError": false}})));
            }
            self.mcp.waits = keep;
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if !self.mcp.pending.is_empty() {
            // minimized: the taskbar asks for the person's attention (the question shows in the window)
            if ctx.input(|i| i.viewport().minimized.unwrap_or(false)) && !self.mcp.asked_attention {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
                self.mcp.asked_attention = true;
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        } else {
            self.mcp.asked_attention = false;
        }
    }

    /// A wait_for_change call: how long it may wait (or why it may not), `None` for anything else.
    fn mcp_wait_request(&mut self, msg: &Value) -> Option<Result<f64, String>> {
        if msg.is_array() {
            return None;
        }
        let (name, args) = calls_in(msg).into_iter().next()?;
        if name != "wait_for_change" {
            return None;
        }
        // (its settings checked as every tool's are: misspelt, the wait was 10 s without a word - #1520)
        let checked = self.mcp_allowed(&name, &args).and_then(|_| crate::mcp::checked_args(&name, &args));
        Some(checked.map(|args| args.get("seconds").and_then(Value::as_f64).filter(|s| s.is_finite()).unwrap_or(10.0).clamp(1.0, 30.0)))
    }

    /// What the engine is set to do: play or not, and each track's clip - the one queued to
    /// launch (or none, to stop) before the one playing now.
    fn engine_intent(&self) -> (bool, Vec<(u64, Option<usize>)>) {
        let rt = self.engine.lock();
        let clips = rt
            .tracks
            .iter()
            .map(|(u, tr)| {
                let to = match tr.queued {
                    Some((crate::engine::Pending::Launch(s), _)) => Some(s),
                    Some((crate::engine::Pending::Stop, _)) => None,
                    None => tr.playing.map(|p| p.slot),
                };
                (*u, to)
            })
            .collect();
        (rt.playing, clips)
    }

    /// After an assistant's call: what it set going (`intent0` was the engine's intent before
    /// it) is kept as its own targets, and a selection it changed is taken into every waiting
    /// snapshot - a waiting assistant isn't woken by its own doings (#826).
    fn note_own(&mut self, intent0: (bool, Vec<(u64, Option<usize>)>), sel0: (String, String)) {
        let (playing, clips) = self.engine_intent();
        let now = Instant::now();
        if playing != intent0.0 {
            self.mcp.own_target.retain(|(t, _)| !matches!(t, OwnTarget::Playing(_)));
            self.mcp.own_target.push((OwnTarget::Playing(playing), now));
        }
        for (u, to) in clips {
            let was = intent0.1.iter().find(|(x, _)| *x == u).and_then(|(_, t)| *t);
            if to != was {
                self.mcp.own_target.retain(|(t, _)| !matches!(t, OwnTarget::Clip(x, _) if *x == u));
                self.mcp.own_target.push((OwnTarget::Clip(u, to), now));
            }
        }
        let sel = self.live_snapshot().sel;
        if sel != sel0 {
            for w in self.mcp.waits.iter_mut() {
                w.snap.sel = sel.clone();
            }
        }
    }

    /// The assistants' own targets that have landed by `now` are taken into every waiting
    /// snapshot (and forgotten), so they wake no wait; one given up - the launch neither queued
    /// nor playing any more, or a minute old - is forgotten without. Every field of `LiveSnap`
    /// an assistant's call can set going goes through here (#826).
    fn absorb_own(&mut self, now: &LiveSnap) {
        if self.mcp.own_target.is_empty() {
            return;
        }
        let (runs, intent) = self.engine_intent();
        let targets = std::mem::take(&mut self.mcp.own_target);
        for (t, at) in targets {
            let landed = match t {
                OwnTarget::Playing(p) => now.playing == p,
                OwnTarget::Clip(u, to) => now.clips.iter().find(|(x, _)| *x == u).map(|(_, c)| *c) == Some(to),
            };
            if landed {
                for w in self.mcp.waits.iter_mut() {
                    match t {
                        OwnTarget::Playing(p) => w.snap.playing = p,
                        OwnTarget::Clip(u, to) => match w.snap.clips.iter_mut().find(|(x, _)| *x == u) {
                            Some(c) => c.1 = to,
                            None => w.snap.clips.push((u, to)),
                        },
                    }
                }
                continue;
            }
            let given_up = at.elapsed() > Duration::from_secs(60)
                || matches!(t, OwnTarget::Playing(p) if p != runs)
                || matches!(t, OwnTarget::Clip(u, to) if intent.iter().find(|(x, _)| *x == u).map(|(_, c)| *c) != Some(to));
            if !given_up {
                self.mcp.own_target.push((t, at));
            }
        }
    }

    /// What can change under an assistant's feet: the Set, playback and the playing clips.
    fn live_snapshot(&self) -> LiveSnap {
        // (from the read-only view, as the clips are: no lock ten times a second while waiting)
        let playing = self.rv.playing;
        let clips = self.song.tracks.iter().map(|t| (t.uid, self.rv.tracks.get(&t.uid).and_then(|v| v.playing.map(|p| p.slot)))).collect();
        LiveSnap { edits: self.edit_gen.wrapping_sub(self.mcp.own_edits), playing, clips, sel: (format!("{:?}", self.sel.track()), format!("{:?}", self.sel.clip())) }
    }

    /// The live state of the open Set, for live_state and wait_for_change.
    pub fn live_state(&self) -> Value {
        let s = &self.song;
        let (playing, beat) = (self.rv.playing, self.rv.beat);
        // (as the ruler counts, past time signature changes too - #1341)
        let (bar, bar_start, _) = s.bar_info(beat);
        let (num, den) = s.sig_at(beat);
        let db = |v: f32| if v > 1e-6 { (20.0 * (v as f64).log10() * 10.0).round() / 10.0 } else { -120.0 };
        let tracks: Vec<Value> = s
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let v = self.rv.tracks.get(&t.uid);
                let level = self.meters.get(&t.uid).map(|m| db(m[0].max(m[1]))).unwrap_or(-120.0);
                let queued = v.and_then(|v| {
                    v.queued.map(|(q, _)| match q {
                        crate::engine::Pending::Launch(sc) => json!({"launch": sc}),
                        crate::engine::Pending::Stop => json!("stop"),
                    })
                });
                json!({
                    "track": i,
                    "name": t.name,
                    "playing_scene": v.and_then(|v| v.playing.map(|p| p.slot)),
                    "queued": queued,
                    "mute": t.mute,
                    "solo": t.solo,
                    "level_db": level,
                })
            })
            .collect();
        let sel_clip = self.sel.clip().map(|c| match c {
            crate::app::ClipSel::Slot(t, sc) => json!({"track": t, "scene": sc}),
            crate::app::ClipSel::Arr(t, k) => json!({"track": t, "arrangement_clip": k}),
        });
        let sel_track = match self.sel.track() {
            crate::model::TrackRef::Track(i) => json!(i),
            r => json!(format!("{r:?}")),
        };
        json!({
            "playing": playing,
            // (bars counted from 0, as every tool's `bar` input and answer; the beat within the
            // bar from 1, as a count-in says it)
            "bar": bar,
            "beat_in_bar": ((beat - bar_start) * 100.0).round() / 100.0 + 1.0,
            "tempo": s.tempo,
            "signature": format!("{num}/{den}"),
            "loop": {"on": s.loop_on, "start_bar": s.bar_of(s.loop_start), "length_bars": s.bar_of(s.loop_start + s.loop_len) - s.bar_of(s.loop_start)},
            "recording": self.record,
            "selected_track": sel_track,
            "selected_clip": sel_clip,
            "scenes": s.scenes.len(),
            "tracks": tracks,
            "set_file": self.path.as_ref().map(|p| p.display().to_string()),
            "unsaved_changes": self.modified,
            "last_change": self.last_change(),
        })
    }

    /// The live tools only the running app has: live_state, launch, save_project.
    pub(crate) fn mcp_live_tool(&mut self, name: &str, args: &Value) -> Option<Result<Value, String>> {
        Some(match name {
            // the Script window (src/scriptview.rs)
            "script_read" | "script_write" | "script_run" | "script_output" => self.script_mcp(name, args),
            "live_state" => Ok(self.live_state()),
            // (on its own it is answered at the person's next change, in mcp_logic)
            "wait_for_change" => Err("send wait_for_change on its own, not in a batch: it answers at the person's next change".into()),
            "launch" => {
                let action = args.get("action").and_then(Value::as_str).unwrap_or("").trim().to_ascii_lowercase();
                let (track, scene) = match (crate::mcp::from_zero(args, "track"), crate::mcp::from_zero(args, "scene")) {
                    (Ok(t), Ok(s)) => (t, s),
                    (Err(e), _) | (_, Err(e)) => return Some(Err(e)),
                };
                let n = self.song.tracks.len();
                let ns = self.song.scenes.len();
                match action.as_str() {
                    "clip" => match (track, scene) {
                        (Some(t), Some(sc)) if t < n && sc < ns => {
                            let (name, uid) = (self.song.tracks[t].name.clone(), self.song.tracks[t].uid);
                            match self.song.tracks[t].slots.get(sc).and_then(Option::as_ref).map(|c| c.active) {
                                // (said as it is: "Launched" for silence - #1430)
                                Some(false) => Err(format!("the clip of {name} in scene {sc} is deactivated, so it doesn't play: activate it first (set_clip with active: true)")),
                                Some(true) => {
                                    let stops = self.engine.lock().toggles_off(uid, sc);
                                    self.launch_clip(t, sc);
                                    Ok(json!(if stops {
                                        format!("Stopping {name} in scene {sc}: its clip is in Toggle mode and was playing.")
                                    } else {
                                        format!("Launched {name} in scene {sc}.")
                                    }))
                                }
                                None => Err(format!("track {t} has no clip in scene {sc}")),
                            }
                        }
                        _ => Err(format!("give a track (0-{}) and a scene (0-{})", n.saturating_sub(1), ns.saturating_sub(1))),
                    },
                    "scene" => match scene {
                        Some(sc) if sc < ns => {
                            self.launch_scene(sc);
                            Ok(json!(format!("Launched scene {sc} ({}).", self.song.scenes[sc].name)))
                        }
                        _ => Err(format!("give a scene, 0-{}", ns.saturating_sub(1))),
                    },
                    "stop_track" => match track {
                        Some(t) if t < n => {
                            let uid = self.song.tracks[t].uid;
                            self.stop_track_or_group(uid);
                            Ok(json!(format!("Stopped {}.", self.song.tracks[t].name)))
                        }
                        _ => Err(format!("give a track, 0-{}", n.saturating_sub(1))),
                    },
                    "stop_all" => {
                        // (slot takes finish first - #675)
                        self.stop_all_clips();
                        Ok(json!("Stopped every clip."))
                    }
                    _ => Err("action is clip, scene, stop_track or stop_all".into()),
                }
            }
            "list_commands" => {
                let level = self.prefs.mcp_level.min(3);
                let list: Vec<Value> = crate::commands::COMMANDS
                    .iter()
                    .filter_map(|c| {
                        let need = command_level(c.id)?;
                        Some(json!({"id": c.id, "title": c.label, "menu": c.menu, "keys": crate::commands::keys(c.id), "needs": LEVELS[need as usize].0, "allowed": need <= level}))
                    })
                    .collect();
                Ok(json!({"permission": LEVELS[level as usize].0, "commands": list}))
            }
            "run_command" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                if id == "file.save" && self.path.is_none() {
                    return Some(Err("this Set has no file yet: the person saves it once (File > Save); assistants never choose where files go".into()));
                }
                let Some(ctx) = self.mcp.ctx.clone() else { return Some(Err("AbleCraft's window isn't ready yet".into())) };
                let dialog_before = self.any_dialog_open();
                if !self.run_command(&ctx, &id) {
                    return Some(Err(format!("{id} has nothing to do right now (check the selection with live_state)")));
                }
                ctx.request_repaint();
                let label = crate::commands::COMMANDS.iter().find(|c| c.id == id).map(|c| c.label).unwrap_or("");
                if !dialog_before && self.any_dialog_open() {
                    Ok(json!(format!("Ran {label} ({id}); it opened a window in AbleCraft that waits for the person.")))
                } else {
                    Ok(json!(format!("Ran {label} ({id}).")))
                }
            }
            "select" => {
                // every argument is checked before anything changes: a refused call leaves the
                // view and the selection as they were
                let view = match args.get("view").and_then(Value::as_str) {
                    Some(v) => match v.trim().to_ascii_lowercase().as_str() {
                        "session" => Some(crate::app::View::Session),
                        "arrangement" => Some(crate::app::View::Arrange),
                        other => return Some(Err(format!("{other}: the view is session or arrangement"))),
                    },
                    None => None,
                };
                let n = self.song.tracks.len();
                let ns = self.song.scenes.len();
                let (track, (scene, clip)) = match (crate::mcp::from_zero(args, "track"), crate::mcp::scene_or_clip(args)) {
                    (Ok(t), Ok(c)) => (t, c),
                    (Err(e), _) | (_, Err(e)) => return Some(Err(e)),
                };
                match (track, scene, clip) {
                    (Some(t), _, _) if t >= n => return Some(Err(format!("there is no track {t}: the Set has {n}"))),
                    (_, Some(sc), _) if sc >= ns => return Some(Err(format!("there is no scene {sc}: the Set has {ns}"))),
                    (None, _, Some(_)) => return Some(Err("a clip number needs its track (the track's Arrangement clips, in order)".into())),

                    (Some(t), None, Some(k)) if k >= self.song.tracks[t].arrangement.len() => return Some(Err(format!("track {t} has no Arrangement clip {k}"))),
                    _ => {}
                }
                if let Some(v) = view {
                    self.view = v;
                }
                let track_before = self.sel.track();
                match (track, scene, clip) {
                    (Some(t), Some(sc), _) => {
                        self.sel.set_track(crate::model::TrackRef::Track(t));
                        // (an empty slot too, as a click picks it: what came next went to another one - #1760)
                        self.sel.set_clip(Some(crate::app::ClipSel::Slot(t, sc)));
                    }
                    (Some(t), None, Some(k)) => {
                        self.sel.set_track(crate::model::TrackRef::Track(t));
                        self.sel.set_clip(Some(crate::app::ClipSel::Arr(t, k)));
                    }
                    (Some(t), None, None) => {
                        self.sel.set_track(crate::model::TrackRef::Track(t));
                        self.sel.set_clip(None);
                    }
                    // a scene alone: picked in the Session View, as clicking its name does (it was
                    // noted beside the clip still picked, which Delete then took - #1429)
                    (None, Some(sc), _) => {
                        if view.is_none() {
                            self.view = crate::app::View::Session;
                        }
                        self.main_focus = true;
                        self.sel.set_device(None);
                        self.pick_scene(sc);
                    }
                    _ => {}
                }
                // a track or clip picked lets go of the time selection, the clips picked with
                // another and the picked locator, as a click on it does: a following Delete or
                // Duplicate acted on those instead of what was just selected (#971)
                if track.is_some() {
                    self.arr_sel = None;
                    if !self.sel.multi().is_empty() {
                        self.sel.set_multi(vec![]);
                    }
                    self.sel_locator = None;
                    // (a scene picked before is let go of too, as a click on a track does)
                    self.sel_scene = None;
                }
                // another track: the device number belonged to the old track's chain (Delete
                // would remove a device on this one)
                if self.sel.track() != track_before {
                    self.sel.set_device(None);
                }
                Ok(json!(format!("Selected: {:?}, clip {:?}.", self.sel.track(), self.sel.clip())))
            }
            "save_project" if self.edit_drag_active() => Err("The person is in the middle of a change; try again in a moment.".into()),
            "save_project" => match self.path.clone() {
                Some(p) => {
                    self.settle_edits();
                    if self.save(false) {
                        Ok(json!(format!("Saved {}.", p.display())))
                    } else {
                        Err("AbleCraft could not save the Set (see its notice)".into())
                    }
                }
                None => Err("this Set has no file yet: the person saves it once (File > Save); assistants never choose where files go".into()),
            },
            _ => return None,
        })
    }


    /// A clip by fixed identity: its track's id, where it is (its scene, or its start and
    /// length in the Arrangement) and the clip's own id - positions move when an assistant adds,
    /// cuts or reorders, and a new clip put in the same place has another id.
    fn clip_key(&self, c: crate::app::ClipSel) -> Option<ClipKey> {
        Some(match c {
            crate::app::ClipSel::Slot(t, sc) => {
                let tr = self.song.tracks.get(t)?;
                ClipKey::Slot(tr.uid, self.song.scenes.get(sc)?.id, tr.slots.get(sc)?.as_ref().map(|c| c.id))
            }
            crate::app::ClipSel::Arr(t, k) => {
                let tr = self.song.tracks.get(t)?;
                let a = tr.arrangement.get(k)?;
                ClipKey::Arr(tr.uid, a.start, a.len, a.clip.id)
            }
        })
    }

    /// The clip `k` names now, if it is still there whole and is the same clip (a clip cut in
    /// two is neither piece; a clip replaced in its place is not the one that was there).
    fn clip_from_key(&self, k: ClipKey) -> Option<crate::app::ClipSel> {
        let ti = |uid: u64| self.song.tracks.iter().position(|t| t.uid == uid);
        match k {
            ClipKey::Slot(uid, scene, id) => {
                let t = ti(uid)?;
                let slots = &self.song.tracks[t].slots;
                // its clip wherever it is on the track now
                if let Some(at) = id.and_then(|id| slots.iter().position(|c| c.as_ref().is_some_and(|c| c.id == id))) {
                    return Some(crate::app::ClipSel::Slot(t, at));
                }
                // else its cell (found by the scene's id, so scenes added or removed above move
                // it) while the cell is empty - a cut clip's place to paste back into; a cell the
                // assistant filled is not the person's pick
                let s = self.song.scenes.iter().position(|sc| sc.id == scene)?;
                slots.get(s).is_some_and(|c| c.is_none()).then_some(crate::app::ClipSel::Slot(t, s))
            }
            ClipKey::Arr(uid, start, len, id) => {
                let t = ti(uid)?;
                let k = self.song.tracks[t].arrangement.iter().position(|a| a.clip.id == id && (a.start - start).abs() < 1e-9 && (a.len - len).abs() < 1e-9)?;
                Some(crate::app::ClipSel::Arr(t, k))
            }
        }
    }

    /// The selected track and clip, and the clip the note editor shows with its notes, by
    /// identity.
    pub(crate) fn selection_keys(&self) -> SelKeys {
        let track = match self.sel.track() {
            crate::model::TrackRef::Track(t) => self.song.tracks.get(t).map(|t| t.uid),
            _ => None,
        };
        let clip = self.sel.clip().and_then(|c| self.clip_key(c));
        let editor_notes = self.sel.editor().and_then(|c| self.clip_ref(c)).map(|c| c.notes.clone());
        let multi = self.sel.multi().iter().filter_map(|&(t, k)| self.clip_key(crate::app::ClipSel::Arr(t, k))).collect();
        let device = self.sel.device().and_then(|k| self.song.track(self.sel.track())?.devices.get(k)).map(|d| d.uid);
        SelKeys { track, device, clip, editor: self.sel.editor().and_then(|c| self.clip_key(c)), editor_notes, multi, picks: self.sel.picks() }
    }

    /// After an assistant's change: the same track and clip selected (by identity, not
    /// position), or none when the clip is gone, was cut or was replaced - never another clip
    /// in its place, where the person's next note edits would land.
    pub(crate) fn restore_selection(&mut self, k: SelKeys) {
        if let Some(uid) = k.track {
            match self.song.tracks.iter().position(|t| t.uid == uid) {
                Some(t) => self.sel.set_track(crate::model::TrackRef::Track(t)),
                // the selected track is gone: Main, and no device - never the track that moved
                // into its place, where the next device or paste would land
                None => {
                    self.sel.set_track(crate::model::TrackRef::Master);
                    self.sel.set_device(None);
                }
            }
        }
        // the selected device: the same one, wherever it moved in its chain, or none when it is
        // gone - never the device now at its old number, which the next Delete would remove (#768)
        if let Some(du) = k.device {
            let at = self.song.track(self.sel.track()).and_then(|t| t.devices.iter().position(|d| d.uid == du));
            self.sel.set_device(at);
        }
        if self.sel.clip().is_some() {
            self.sel.set_clip(k.clip.and_then(|c| self.clip_from_key(c)));
        }
        if self.sel.editor().is_some() {
            self.sel.set_editor(k.editor.and_then(|c| self.clip_from_key(c)));
        }
        // the clips picked with it too: each the same clip it was, or let go (never another
        // clip in its place, which the next Delete or move would hit)
        self.sel.set_multi(k
            .multi
            .iter()
            .filter_map(|&c| match self.clip_from_key(c) {
                Some(crate::app::ClipSel::Arr(t, i)) => Some((t, i)),
                _ => None,
            })
            .collect());
        // the picked notes are numbers into the editor's clip: when its notes were rewritten
        // (even as many as before) they would name other notes
        let now = self.sel.editor().and_then(|c| self.clip_ref(c)).map(|c| &c.notes);
        if now != k.editor_notes.as_ref() {
            self.sel.notes_mut().clear();
        }
        // (put back, not picked: counted as a pick, it took the locator the person had picked - #1207)
        self.sel.put_back(k.picks);
    }
    fn mcp_log(&mut self, s: String) {
        self.mcp.log.push_back(format!("{}  {s}", clock_now()));
        while self.mcp.log.len() > 200 {
            self.mcp.log.pop_front();
        }
    }

    /// The changes in a message that must wait for the person ("Ask me before each change"),
    /// each described - every one of them, so Allow lets through only what the window listed.
    /// `None` when nothing needs asking.
    fn mcp_waits_for_person(&self, msg: &Value) -> Option<Vec<(String, Value)>> {
        if !self.prefs.mcp_confirm || self.mcp.allow_all {
            return None;
        }
        let level = self.prefs.mcp_level.min(3);
        // (writing the script changes no Set, never lands over the person's typing, and shows in
        // the Script window as it is written: running it is what asks)
        let asked: Vec<(String, Value)> = calls_in(msg).into_iter().filter(|(name, args)| name != "script_write" && call_level(name, args).is_some_and(|l| l >= 2 && l <= level)).collect();
        (!asked.is_empty()).then_some(asked)
    }

    /// The Allow / Deny window for a waiting change (drawn in the window's pass).
    pub fn mcp_confirm_window(&mut self, ctx: &egui::Context) {
        let Some(p) = self.mcp.pending.front() else {
            return;
        };
        let (what, asked_at) = (p.what.clone(), p.at);
        let left = CONFIRM_TIMEOUT.saturating_sub(p.at.elapsed()).as_secs();
        let more = self.mcp.pending.len() - 1;
        let when = format!("{} Declined in {left} s if you don't answer.{}", crate::commands::in_text(undo_note(&p.msg)), if more > 0 { format!(" ({more} more waiting)") } else { String::new() });
        // (one message may hold several changes: each is listed, and Allow is for all of them)
        let n = p.asked.len();
        let intro = if n > 1 { format!("An AI assistant connected over MCP wants to make these {n} changes together:") } else { "An AI assistant connected over MCP wants to:".to_string() };
        let mut choice = 0usize;
        crate::craftdlg::carrier("mcp_confirm").show(ctx, |ui| {
            // (every change with all its arguments, scrolling when long: Allow approves all of it)
            crate::craftdlg::question_detail(
                ui,
                "AI assistant request",
                &intro,
                Some(what.as_str()),
                &[(when.as_str(), true)],
                &["Deny", "Allow all until AbleCraft closes", "Allow"],
                2,
                &mut choice,
            );
        });
        // (the next request comes up with its buttons where the last one's were, answered or out of
        // time: a click meant for that one allowed this, which nobody had read. A click counts only
        // once the question has stood there for half a second - #1516)
        let now = ctx.input(|i| i.time);
        let since = match self.mcp.shown {
            Some((id, since)) if id == asked_at => since,
            _ => {
                self.mcp.shown = Some((asked_at, now));
                now
            }
        };
        if choice > 0 && now - since >= 0.5 {
            self.mcp_decide(choice - 1);
        }
    }

    /// Answer the oldest waiting change: 0 deny, 1 allow all until AbleCraft closes, 2 allow.
    pub fn mcp_decide(&mut self, c: usize) {
        let Some(p) = self.mcp.pending.pop_front() else {
            return;
        };
        if c == 0 {
            self.mcp_log(format!("denied: {}", short_list(&p.asked)));
            let _ = p.reply.send(refuse(&p.msg, "the person declined this change"));
            return;
        }
        if c == 1 {
            self.mcp.allow_all = true;
            self.mcp.allow_all_under = (self.prefs.mcp_level.min(3), self.prefs.mcp_confirm);
        }
        self.mcp_log(format!("allowed: {}", short_list(&p.asked)));
        self.script.asked = p.script;
        self.mcp_answer(p.msg, p.reply, Some(p.asked));
        self.script.asked = None;
        // "Allow all" covers the changes already waiting too, in the order they came - but the
        // window showed only the first, so the rest count toward the per-minute limit
        if c == 1 {
            while let Some(p) = self.mcp.pending.pop_front() {
                self.mcp_log(format!("allowed (all): {}", short_list(&p.asked)));
                self.mcp_answer(p.msg, p.reply, None);
            }
        }
    }

    /// Handles `msg` and sends its answer; an export started by it answers when it finishes.
    /// `listed`: the changes the Allow window showed and the person allowed (see
    /// `McpState::listed`).
    fn mcp_answer(&mut self, msg: Value, reply: mpsc::Sender<Option<Value>>, listed: Option<Vec<(String, Value)>>) {
        self.mcp.listed = listed;
        let a = self.mcp_handle(&msg);
        self.mcp.listed = None;
        match self.mcp.started_export.take() {
            Some(rx) => {
                let what = calls_in(&msg).into_iter().next().map(|(n, a)| describe_call(&n, &a)).unwrap_or_default();
                self.mcp.exports.push(McpExport { id: msg.get("id").cloned().unwrap_or(Value::Null), what, rx, reply });
            }
            None => {
                let _ = reply.send(a);
            }
        }
    }

    /// Answer one JSON-RPC message or batch (`None` for notifications only).
    pub fn mcp_handle(&mut self, msg: &Value) -> Option<Value> {
        if let Some(batch) = msg.as_array() {
            if batch.is_empty() {
                return Some(rpc_error(&Value::Null, -32600, "empty batch"));
            }
            if let Some(why) = too_many(msg) {
                return Some(why);
            }
            self.mcp.in_batch = true;
            let out: Vec<Value> = batch.iter().filter_map(|m| self.mcp_one(m)).collect();
            self.mcp.in_batch = false;
            return (!out.is_empty()).then_some(Value::Array(out));
        }
        self.mcp_one(msg)
    }

    /// One message; an assistant's change becomes a step of its own at once (it doesn't wait
    /// for the frame's end, where it could join a change the person starts) - unless the
    /// person's own change is still in progress (a drag): then theirs is kept first if it can be.
    fn mcp_one(&mut self, m: &Value) -> Option<Value> {
        if self.change_pending() && !self.edit_drag_active() {
            self.settle_edits();
            self.commit_now();
        }
        if !self.person_busy() {
            let gen0 = self.edit_gen;
            let (intent0, sel0) = (self.engine_intent(), self.live_snapshot().sel);
            let r = self.mcp_one_call(m);
            self.note_own(intent0, sel0);
            if self.dirty {
                // (whatever an assistant changed gets the full check before the engine has it;
                // a call that only read leaves the flag alone)
                self.outside_edit = true;
                self.settle_edits();
                self.commit_now();
            }
            // (the assistant's own steps: an assistant waiting for the person isn't woken by them)
            self.mcp.own_edits = self.mcp.own_edits.wrapping_add(self.edit_gen.wrapping_sub(gen0));
            return r;
        }
        // the person holds a drag: only calls that read run; anything that could change the
        // Set, play, record, select or move the view is refused before it runs - nothing done,
        // nothing to take back, and the answer is true (a retry can't launch a scene twice).
        // Nothing is settled either: the person's drag (a column width too) stays theirs.
        if let Some((name, args)) = calls_in(m).into_iter().next() {
            // (a call with no level is never allowed: it goes on to get that refusal, not Busy)
            if call_level(&name, &args).is_some_and(|l| l > 0) {
                self.mcp_log(format!("{}  busy", describe_call(&name, &args)));
                return m.get("id").map(|id| json!({"jsonrpc": "2.0", "id": id, "result": text_result("The person is in the middle of a change, so nothing was done. Try again in a moment.", true)}));
            }
        }
        self.mcp_one_call(m)
    }

    fn mcp_one_call(&mut self, m: &Value) -> Option<Value> {
        let dir = mcp_dir();
        if m.get("method").and_then(Value::as_str) == Some("initialize") {
            self.mcp_log("an assistant connected".into());
        }
        // (every request counts toward the per-minute limit, also one that calls no tool: the
        // tool list is long to make - #1431; notifications are dropped unanswered, and connecting
        // is never refused)
        let method = m.get("method").and_then(Value::as_str).unwrap_or("");
        if method != "tools/call" && m.get("id").is_some()
            && let Err(why) = self.mcp_count()
            && method != "initialize" {
                return Some(rpc_error(&m["id"], -32000, &why));
            }
        if let Some((name, args)) = calls_in(m).into_iter().next() {
            if let Err(why) = self.mcp_allowed(&name, &args) {
                self.mcp_log(format!("{}  refused: {why}", describe_call(&name, &args)));
                return Some(tool_error(m, &why));
            }
            // (every tool's settings checked against its listing, also the ones answered here
            // without the server's own check - #1076 - Undo's too: "steps: 5" undid one and said
            // "Undone." - #1520; a tool AbleCraft doesn't have is the server's to refuse)
            let args = match crate::mcp::checked_args(&name, &args) {
                Ok(a) => a,
                Err(why) if crate::mcp::tool_level(&name).is_some() => {
                    self.mcp_log(format!("{}  failed: {why}", describe_call(&name, &args)));
                    return Some(tool_error(m, &why));
                }
                Err(_) => args,
            };
            // undo is the app's own, so it steps back through the person's changes too
            if name == "undo" {
                // (through the history's one door: an edit not yet kept is kept as a step and
                // undone; the answer says what happened)
                let (text, err) = match self.history_go_assistant(true, 1) {
                    crate::app::HistoryMove::Moved(_) => ("Undone.", false),
                    crate::app::HistoryMove::Nothing => ("Nothing to undo.", true),
                    crate::app::HistoryMove::Busy => ("The person is in the middle of a change; try again in a moment.", true),
                };
                self.mcp_log(format!("{}  {text}", describe_call(&name, &args)));
                return Some(json!({"jsonrpc": "2.0", "id": m.get("id").cloned().unwrap_or(Value::Null), "result": text_result(text, err)}));
            }
            if let Some(r) = self.mcp_live_tool(&name, &args) {
                let id = m.get("id").cloned().unwrap_or(Value::Null);
                self.mcp_log(match &r {
                    Ok(_) => format!("{}  ok", describe_call(&name, &args)),
                    Err(e) => format!("{}  failed: {e}", describe_call(&name, &args)),
                });
                let result = match r {
                    Ok(Value::String(t)) => text_result(t, false),
                    Ok(v) => json!({"content": [{"type": "text", "text": v.to_string()}], "structuredContent": v, "isError": false}),
                    Err(e) => text_result(e, true),
                };
                return Some(json!({"jsonrpc": "2.0", "id": id, "result": result}));
            }
            // an export is checked here and rendered on a worker thread with a copy of the Set,
            // so the window keeps answering; mcp_logic sends its answer when it is done
            if name == "export_audio" {
                if self.mcp.in_batch {
                    return Some(tool_error(m, "send export_audio on its own, not in a batch: it renders in the background and answers when it is done"));
                }
                // one export at a time: each holds a copy of the Set and its whole render
                if let Some(e) = self.mcp.exports.first() {
                    let why = format!("an export is still rendering ({}); try again when it has answered", e.what);
                    self.mcp_log(format!("{}  refused: {why}", describe_call(&name, &args)));
                    return Some(tool_error(m, &why));
                }
                // (hosted plug-ins are made on the interface's thread - VST3 and CLAP expect it -
                // and the render makes its own on a worker: refused, with the way that works)
                if crate::model::has_hosted(&self.song) {
                    let why = "this Set has hosted plug-ins (VST3, CLAP), which an assistant's export can't render safely: export it from File > Export Audio";
                    self.mcp_log(format!("{}  refused: {why}", describe_call(&name, &args)));
                    return Some(tool_error(m, why));
                }
                let _ = std::fs::create_dir_all(&dir);
                let job = match crate::mcp::export_job(&dir, &self.song, &args) {
                    Ok(mut j) => {
                        j.opts.xfader = self.song.xfader;
                        j
                    }
                    Err(e) => {
                        self.mcp_log(format!("{}  failed: {e}", describe_call(&name, &args)));
                        return Some(tool_error(m, &e));
                    }
                };
                let song = self.song.clone();
                let (tx, rx) = mpsc::channel();
                if let Err(e) = std::thread::Builder::new().name("mcp-export".into()).spawn(move || {
                    // (stopped once nobody waits for its answer any more: a render past that kept
                    // every later export refused, and filled memory nobody collected)
                    let _ = tx.send(job.run_by(&song, Some(std::time::Instant::now() + EXPORT_TIMEOUT)));
                }) {
                    return Some(tool_error(m, &format!("could not start the export: {e}")));
                }
                self.mcp_log(format!("{}  rendering", describe_call(&name, &args)));
                self.mcp.started_export = Some(rx);
                return None;
            }
            // (a plug-in's patch as it is now, for Reset to compare its saved default with)
            if name == "reset_device" {
                self.keep_hosted_states();
            }
            if name == "save_set" {
                let _ = std::fs::create_dir_all(&dir);
                // (each hosted plug-in's patch as it is now, as File > Save takes it - not the one
                // from the last save)
                let mut song = std::mem::replace(&mut self.song, crate::model::Song::empty());
                self.take_hosted_states(&mut song);
                self.song = song;
            }
        }
        // (this Set beside the call while something is recorded, in case another takes its place)
        let recorded_into = self.recording_now().then(|| self.song.clone());
        // the selection by fixed identity, to find it again after the call moved clips about
        let sel_before = self.selection_keys();
        let sv = self.mcp.studio.get_or_insert_with(|| {
            let info = Info { name: "ablecraft", title: "AbleCraft", version: crate::VERSION, max_line: MAX_BODY };
            Server::new(info, crate::mcp::Studio::live(dir)).with_options(Options { tool_errors_as_results: true, ..Default::default() })
        });
        // the open Set goes in for the call and comes back out (edited or not)
        {
            let st = sv.tools();
            std::mem::swap(&mut st.song, &mut self.song);
            st.changed = false;
            st.transport = None;
            st.replaced = false;
        }
        let reply = sv.handle(m.clone());
        let st = sv.tools();
        std::mem::swap(&mut st.song, &mut self.song);
        st.song = crate::model::Song::empty();
        st.undo.clear();
        let changed = st.changed;
        let transport = st.transport.take();
        let replaced = std::mem::take(&mut st.replaced);
        if replaced {
            // (what was being recorded belongs to the Set before, which Ctrl+Z brings back - #1264;
            // only now that another is in: a file that isn't there ended the recording - #1340)
            if let Some(before) = recorded_into {
                let next = std::mem::replace(&mut self.song, before);
                self.finish_recording();
                self.song = next;
            }
            // another Set (new_set, load_demo, open_set): the person's Set is kept as an undo
            // step (Ctrl+Z brings it back), the new one is unsaved and has no file - so Ctrl+S
            // asks where to save it rather than writing it over the person's file, and closing
            // asks to save it. Playback stops and the screen starts afresh (selection, insert
            // marker...) through the same reset File > New and Open use.
            self.fresh_set_view();
            self.plugins_anew_kept();
            if self.path.take().is_some() {
                self.notify(&crate::commands::in_text("An assistant replaced the Set. Ctrl+Z brings yours back; save it with File > Save As (it is no longer tied to its file)."));
            }
            self.changed_outside_history();
            self.changed();
        } else if changed {
            self.restore_selection(sel_before);
            self.validate_selection();
            self.changed();
        }
        if let Some((play, bar)) = transport {
            self.apply_transport(play, bar);
        }
        if let Some((name, args)) = calls_in(m).into_iter().next() {
            let failed = reply.as_ref().and_then(|r| r.pointer("/result/isError")).and_then(Value::as_bool).unwrap_or(false);
            let said = reply.as_ref().and_then(|r| r.pointer("/result/content/0/text")).and_then(Value::as_str).unwrap_or("").chars().take(120).collect::<String>();
            self.mcp_log(if failed { format!("{}  failed: {said}", describe_call(&name, &args)) } else { format!("{}  ok", describe_call(&name, &args)) });
        }
        reply
    }

    /// The message being answered is one the person allowed from the Allow window.
    pub(crate) fn mcp_person_allowed(&self) -> bool {
        self.mcp.listed.is_some()
    }

    /// Edit steps an assistant made outside its call (a script it ran that ended later): they
    /// wake no assistant waiting for the person.
    pub(crate) fn mcp_count_own_edits(&mut self, n: u64) {
        self.mcp.own_edits = self.mcp.own_edits.wrapping_add(n);
    }

    /// What a `transport` call asked for (play or stop, a bar to move to), done: for assistants,
    /// and for a script once it has ended (src/scriptview.rs).
    pub(crate) fn apply_transport(&mut self, play: Option<bool>, bar: Option<f64>) {
        if let Some(b) = bar {
            self.set_position(self.song.bar_beat(b));
        }
        match play {
            Some(true) if !self.engine.lock().playing => self.play(),
            // (stopping a stopped transport leaves the playhead where it is - at the bar just
            // given - not sent home as a second press of Stop does: #804)
            Some(false) => self.stop(),
            _ => {}
        }
    }

    /// The rate limit and the permission level for one tool call.
    fn mcp_allowed(&mut self, name: &str, args: &Value) -> Result<(), String> {
        // a change the person allowed is theirs: the limit is for what assistants send unasked.
        // Only the changes the Allow window listed are; reads in the same message count as
        // usual, and a change it didn't list (one the permission level allowed only after the
        // window opened, say) isn't run at all - unless "Allow all" is on now
        let mut shown = false;
        if let Some(list) = self.mcp.listed.as_mut()
            && call_level(name, args).is_some_and(|l| l >= 2) {
                match list.iter().position(|(n, a)| n == name && a == args) {
                    Some(k) => {
                        list.remove(k);
                        shown = true;
                    }
                    None if !self.mcp.allow_all => return Err("this change wasn't in the list the person was shown and allowed, so it wasn't run; send it again to be asked".into()),
                    None => {}
                }
            }
        let level = self.prefs.mcp_level.min(3);
        // (a tool AbleCraft doesn't have is answered by the protocol: "no such tool")
        let need = match call_level(name, args) {
            Some(l) => l,
            None if name == "run_command" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                return Err(if crate::commands::COMMANDS.iter().any(|c| c.id == id) {
                    format!("{id} is not offered to assistants: it needs the person (a dialog, a file picker or typing), quits, or changes their setup")
                } else {
                    format!("there is no action {id:?} (list_commands lists them)")
                });
            }
            None => 0,
        };
        if need > level {
            return Err(format!("this needs the \"{}\" permission; AbleCraft allows \"{}\" (Settings > MCP)", LEVELS[need as usize].0, LEVELS[level as usize].0));
        }
        // the per-minute limit: only calls that may run and that the person wasn't asked about
        // count (a refused call or an allowed change doesn't use it up)
        if shown { Ok(()) } else { self.mcp_count() }
    }

    /// One more request toward the per-minute limit, or why it is over it.
    fn mcp_count(&mut self) -> Result<(), String> {
        let limit = self.prefs.mcp_rate_per_min.max(1) as usize;
        let now = Instant::now();
        while self.mcp.calls.front().is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60)) {
            self.mcp.calls.pop_front();
        }
        if self.mcp.calls.len() >= limit {
            return Err(format!("too many requests: at most {limit} a minute (AbleCraft: Settings > MCP)"));
        }
        self.mcp.calls.push_back(now);
        Ok(())
    }

    /// The text to paste into an assistant's settings to connect it to AbleCraft.
    pub fn mcp_client_config(&self) -> String {
        let exe = crate::desktop::program_file().map(|p| p.display().to_string()).unwrap_or_else(|| "ablecraft".into());
        serde_json::to_string_pretty(&json!({"mcpServers": {"ablecraft": {"command": exe, "args": ["--mcp-stdio"]}}})).unwrap_or_default()
    }

    /// Settings > MCP (AI assistants): let assistants connect, with the guardrails.
    pub fn mcp_prefs(&mut self, ui: &mut egui::Ui) -> bool {
        use egui::RichText;
        let dim = crate::widgets::DIM();
        let mut changed = false;
        ui.heading("MCP (AI assistants)");
        ui.add_space(6.0);
        ui.label(RichText::new("AI assistants that speak the Model Context Protocol work live on the project you have open: they see what plays and follow your changes as you make them, and - if you allow it - play, launch clips, edit and save, while you watch and keep working. Only programs on this computer that know the access token can connect.").color(dim));
        ui.add_space(4.0);
        if crate::craftdlg::toggle(ui, &mut self.prefs.mcp_enabled, "Allow AI assistants to connect (MCP server)") {
            changed = true;
            if self.prefs.mcp_enabled && self.prefs.mcp_token.len() < 16 {
                self.prefs.mcp_token = new_token();
            }
        }
        ui.add_enabled_ui(self.prefs.mcp_enabled, |ui| {
            ui.horizontal(|ui| {
                ui.label("Port (this computer only)");
                if let Some(v) = crate::craftdlg::num(ui, "MCP port", self.prefs.mcp_port as f64, 1024.0..=65535.0, "") {
                    self.prefs.mcp_port = v.round() as u16;
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Access token");
                let shown = token_preview(&self.prefs.mcp_token);
                ui.label(RichText::new(shown).monospace().color(dim));
                if crate::craftdlg::button(ui, "Copy") {
                    ui.ctx().copy_text(self.prefs.mcp_token.clone());
                }
                if crate::craftdlg::button(ui, "New token") {
                    self.prefs.mcp_token = new_token();
                    changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Assistants may");
                let entries: Vec<craft_ui::contract::Entry<u8>> = LEVELS.iter().enumerate().map(|(i, (n, _))| craft_ui::contract::Entry::new(i as u8, *n)).collect();
                changed |= crate::craftdlg::segments(ui, "Assistants may", &mut self.prefs.mcp_level, &entries);
            });
            ui.label(RichText::new(crate::commands::in_text(LEVELS[self.prefs.mcp_level.min(3) as usize].1)).color(dim).size(10.5));
            changed |= crate::craftdlg::toggle(ui, &mut self.prefs.mcp_confirm, "Ask me before each change");
            ui.horizontal(|ui| {
                ui.label("Most requests a minute");
                if let Some(v) = crate::craftdlg::num(ui, "Most requests a minute", self.prefs.mcp_rate_per_min as f64, 5.0..=600.0, "") {
                    self.prefs.mcp_rate_per_min = v.round().max(1.0) as u32;
                    changed = true;
                }
            });
            ui.label(RichText::new("Assistants never quit AbleCraft, open its dialogs (but for the question to save your changes before a new Set) or other programs, or choose where files go: they save and export only inside AbleCraft's MCP folder.").color(dim).size(10.5));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Status");
                let st = if self.mcp.status.is_empty() { "Off" } else { self.mcp.status.as_str() };
                ui.label(RichText::new(st).color(dim));
            });
            ui.horizontal(|ui| {
                if crate::craftdlg::button(ui, "Copy assistant setup") {
                    ui.ctx().copy_text(self.mcp_client_config());
                    self.notify("Copied the assistant setup: paste it into the assistant's MCP settings");
                }
                if crate::craftdlg::button(ui, "Copy address") {
                    ui.ctx().copy_text(format!("http://127.0.0.1:{}/mcp", self.prefs.mcp_port));
                    self.notify("Copied the MCP address: send the token as \"Authorization: Bearer <token>\"");
                }
                if crate::craftdlg::button(ui, "Open MCP Folder") {
                    let dir = crate::prefs::app_dir().join("MCP");
                    let _ = std::fs::create_dir_all(&dir);
                    if let Err(e) = craft_platform::open::open_external(&dir.display().to_string()) {
                        self.notify(&format!("Couldn't open the folder: {e}"));
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Recent activity").strong());
            egui::Frame::NONE.fill(crate::theme::g(40)).corner_radius(crate::theme::rr(3.0)).inner_margin(6.0).show(ui, |ui| {
                ui.set_min_size(egui::vec2(ui.available_width(), 96.0));
                egui::ScrollArea::vertical().id_salt("mcp_log").max_height(96.0).stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    if self.mcp.log.is_empty() {
                        ui.label(RichText::new("Nothing yet.").color(dim));
                    }
                    for l in self.mcp.log.iter().rev().take(60).collect::<Vec<_>>().into_iter().rev() {
                        ui.label(RichText::new(l.as_str()).monospace().size(10.5));
                    }
                });
            });
        });
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A live tool's settings are checked over MCP too: `select` with its track as text said
    /// "Selected" and selected nothing (#1076).
    #[test]
    fn a_live_tool_refuses_a_misspelt_setting() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        app.sel.set_track(crate::model::TrackRef::Track(0));
        let mut select = |args: Value| {
            let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "select", "arguments": args}}));
            (r.map(|v| v.to_string()).unwrap_or_default(), app.sel.track())
        };
        let (said, track) = select(json!({"track": "1"}));
        assert!(said.contains("\"isError\":true") && said.contains("integer"), "{said}");
        assert!(track == crate::model::TrackRef::Track(0));
        let (said, track) = select(json!({"track": 1}));
        assert!(!said.contains("\"isError\":true") && track == crate::model::TrackRef::Track(1), "{said}");
    }

    /// `select` with a scene alone picks it as a click on it does: the clip, the time selection
    /// and the locator picked before let go, and Delete and Duplicate then mean the scene (#1429).
    #[test]
    fn an_assistants_scene_is_what_delete_takes() {
        use crate::app::{ClipSel, View};
        use crate::model::TrackRef;
        // what was picked before, in the view it was picked in
        type Before = fn(&mut App);
        let before: [(&str, Before); 5] = [
            ("a clip", |a| a.sel.set_clip(Some(ClipSel::Slot(0, 0)))),
            ("a time selection", |a| (a.view, a.arr_sel) = (View::Arrange, Some((0.0, 8.0, 0, 0)))),
            ("Arrangement clips", |a| {
                a.view = View::Arrange;
                a.sel.set_clip(Some(ClipSel::Arr(0, 0)));
                a.sel.set_multi(vec![(0, 1)]);
            }),
            ("a locator", |a| (a.view, a.sel_locator) = (View::Arrange, Some(0))),
            ("a device", |a| (a.main_focus, a.view) = (a.sel.device().is_some(), View::Session)),
        ];
        for (what, pick) in before {
            for (id, rows) in [("edit.delete", vec!["1", "2", "4"]), ("edit.duplicate", vec!["1", "2", "Chorus", "Chorus", "5"])] {
                let mut app = App::for_tests();
                (app.prefs.mcp_level, app.prefs.mcp_confirm) = (3, false);
                app.song = crate::model::Song::empty();
                let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
                while app.song.scenes.len() > 4 {
                    app.song.delete_scene(4);
                }
                while app.song.scenes.len() < 4 {
                    app.insert_scene();
                }
                for (k, sc) in app.song.scenes.iter_mut().enumerate() {
                    sc.name = (k + 1).to_string();
                }
                app.song.scenes[2].name = "Chorus".into();
                app.song.scenes[2].tempo = Some(99.0);
                let clip = |n: &str| crate::model::Clip::midi(n, [0, 0, 0], 4.0);
                app.song.fix();
                for (s, n) in [(0, "a"), (2, "c")] {
                    app.song.tracks[t].slots[s] = Some(clip(n));
                }
                for at in [0.0, 8.0] {
                    app.song.tracks[t].arrangement.push(crate::model::ArrClip::new(at, 4.0, clip("arr")));
                }
                let d = crate::model::Device::new(app.song.uid(), "room_reverb").unwrap();
                app.song.tracks[t].devices.push(d);
                app.song.locators.push(crate::model::Locator { beat: 4.0, name: "L".into() });
                app.song.fix();
                app.changed();
                app.finish_edit();
                app.sel.set_track(TrackRef::Track(t));
                app.sel.set_device(Some(0));
                pick(&mut app);
                app.mcp.ctx = Some(egui::Context::default());
                let mut ask = |name: &str, args: Value| app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})).unwrap().to_string();
                let said = ask("select", json!({"scene": 2}));
                assert!(!said.contains("\"isError\":true"), "{said}");
                let said = ask("run_command", json!({"id": id}));
                assert!(!said.contains("\"isError\":true"), "{said}");
                let names: Vec<&str> = app.song.scenes.iter().map(|s| s.name.as_str()).collect();
                // (the scene below keeps a number of its own, moved with its row)
                let rows: Vec<&str> = if id == "edit.delete" { vec!["1", "2", "3"] } else { rows };
                assert_eq!(names, rows, "{what}, {id}");
                let tr = &app.song.tracks[t];
                let clips: Vec<&str> = tr.slots.iter().map(|c| c.as_ref().map_or("", |c| c.name.as_str())).collect();
                assert_eq!(clips, if id == "edit.delete" { vec!["a", "", ""] } else { vec!["a", "", "c", "c", ""] }, "{what}, {id}");
                if id == "edit.duplicate" {
                    assert_eq!(app.song.scenes[3].tempo, Some(99.0));
                    assert_ne!(tr.slots[2].as_ref().unwrap().id, tr.slots[3].as_ref().unwrap().id);
                }
                assert_eq!((app.song.tracks.len(), tr.devices.len(), tr.arrangement.len(), app.song.locators.len()), (1, 1, 2, 1), "{what}, {id}");
                // (nor does it wait in the Arrangement for the next Delete there)
                assert!(app.arr_sel.is_none() && app.sel_locator.is_none() && app.sel.multi().is_empty(), "{what} is let go");
            }
        }
    }

    /// A tool called over MCP: whether it answered with an error, and what it said.
    fn tool(app: &mut App, name: &str, args: Value) -> (bool, String) {
        let said = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})).unwrap().to_string();
        (said.contains("\"isError\":true"), said)
    }

    /// An assistant allowed everything in a Set with one track: an LFO moving a reverb, a clip in
    /// scene 0 and two in the Arrangement.
    fn assisted() -> App {
        let mut app = App::for_tests();
        (app.prefs.mcp_level, app.prefs.mcp_confirm) = (3, false);
        app.mcp.ctx = Some(egui::Context::default());
        app.song = crate::model::Song::empty();
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        app.song.fix();
        let devs: Vec<crate::model::Device> = ["subtractive_synth", "room_reverb", "mod_lfo"].iter().map(|k| app.song.device(k).unwrap()).collect();
        let clip = |n: &str| crate::model::Clip::midi(n, [0, 0, 0], 4.0);
        let tr = &mut app.song.tracks[t];
        tr.devices = devs;
        tr.devices[2].mod_target = Some((tr.devices[1].uid, 0));
        tr.slots[0] = Some(clip("session"));
        tr.arrangement = vec![crate::model::ArrClip::new(0.0, 4.0, clip("one")), crate::model::ArrClip::new(8.0, 4.0, clip("two"))];
        app.song.fix();
        app.changed();
        app.finish_edit();
        app
    }

    /// An empty Session slot selected is the one what comes next goes to, as after a click on it (#1760).
    #[test]
    fn an_empty_slot_can_be_selected() {
        let mut app = assisted();
        while app.song.scenes.len() < 5 {
            app.song.scenes.push(crate::model::Scene::new("s"));
        }
        app.song.fix();
        app.finish_edit();
        let ok = |app: &mut App, name: &str, args: Value| {
            let (bad, said) = tool(app, name, args);
            assert!(!bad, "{said}");
        };
        ok(&mut app, "select", json!({"track": 0, "scene": 0, "view": "session"}));
        ok(&mut app, "run_command", json!({"id": "edit.copy"}));
        ok(&mut app, "select", json!({"track": 0, "scene": 3}));
        assert_eq!(app.sel.clip(), Some(crate::app::ClipSel::Slot(0, 3)));
        ok(&mut app, "run_command", json!({"id": "edit.paste"}));
        let names = |app: &App| app.song.tracks[0].slots.iter().map(|c| c.as_ref().map_or("", |c| c.name.as_str()).to_string()).collect::<Vec<_>>();
        assert_eq!(names(&app)[..5], ["session", "", "", "session", ""]);
        ok(&mut app, "select", json!({"track": 0, "scene": 2}));
        tool(&mut app, "run_command", json!({"id": "edit.duplicate"}));
        assert_eq!(app.song.tracks.len(), 1, "no track copied");
    }

    /// Notes that start past their clip's end are named in the answer, in a scene, in the Arrangement
    /// and written into a clip there is; those inside it aren't (#1761).
    #[test]
    fn notes_past_the_clips_end_are_named() {
        let mut app = assisted();
        let notes: Vec<Value> = (0..32).map(|k| json!({"pitch": 60, "start": k})).collect();
        for (name, args, late) in [
            ("add_clip", json!({"track": 0, "bar": 20, "notes": notes}), 16),
            ("add_clip", json!({"track": 0, "bar": 0, "notes": notes}), 16),
            ("add_clip", json!({"track": 0, "scene": 1, "notes": notes, "bars": 7}), 4),
            ("add_clip", json!({"track": 0, "scene": 1, "notes": notes, "bars": 8}), 0),
            ("set_clip_notes", json!({"track": 0, "scene": 0, "notes": notes}), 28),
            ("set_clip_notes", json!({"track": 0, "scene": 0, "notes": [{"pitch": 62, "start": 1}], "mode": "add"}), 0),
            ("set_clip_notes", json!({"track": 0, "scene": 0, "notes": notes, "bars": 8}), 0),
        ] {
            let (bad, said) = tool(&mut app, name, args.clone());
            assert!(!bad, "{said}");
            assert_eq!(said.contains("aren't heard"), late > 0, "{args}: {said}");
            assert!(late == 0 || said.contains(&format!(" {late} of them start after the clip's end")), "{args}: {said}");
        }
    }

    /// AbleCraft's own windows aren't opened by an assistant at any level, and aren't offered (#1764).
    #[test]
    fn assistants_open_no_windows() {
        let mut app = assisted();
        for id in ["view.help_view", "navigate.help_view", "view.undo_history"] {
            let (bad, said) = tool(&mut app, "run_command", json!({"id": id}));
            assert!(bad && !app.any_dialog_open(), "{id}: {said}");
            assert!(!tool(&mut app, "list_commands", json!({})).1.contains(id), "{id}");
        }
        // (nor by any other action that may run, beside File's)
        for c in crate::commands::COMMANDS.iter().filter(|c| command_level(c.id).is_some() && !c.id.starts_with("file.")) {
            let mut app = assisted();
            tool(&mut app, "run_command", json!({"id": c.id}));
            assert!(!app.any_dialog_open(), "{}", c.id);
        }
    }

    /// The Allow window says how to take an undo back: Ctrl+Z takes one more step (#1765).
    #[test]
    fn taking_an_undo_back_is_redo() {
        let call = |name: &str, args: Value| json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
        let undone = [call("undo", json!({})), call("run_command", json!({"id": "edit.undo"})), json!([call("add_track", json!({})), call("undo", json!({}))])];
        for m in undone {
            assert!(undo_note(&m).contains("Redo") && !undo_note(&m).contains("Ctrl+Z"), "{m}: {}", undo_note(&m));
        }
        for m in [call("redo", json!({})), call("run_command", json!({"id": "edit.redo"})), call("add_track", json!({}))] {
            assert!(undo_note(&m).contains("Ctrl+Z"), "{m}: {}", undo_note(&m));
        }
    }

    /// A number below 0 where one counts from 0 is refused by every tool: taken as not given, it
    /// changed the first device, unmapped the modulator, or put the clip somewhere else (#1517).
    #[test]
    fn a_number_below_zero_is_refused() {
        let mut app = assisted();
        let set = |app: &App| serde_json::to_string(&app.song).unwrap();
        let was = (set(&app), app.sel.track(), app.sel.clip());
        for (name, args) in [
            ("set_device_control", json!({"track": 0, "device": -1, "control": "decay", "value": 1.0})),
            ("set_device_control", json!({"track": -1, "device": 0, "control": "decay", "value": 1.0})),
            ("map_modulator", json!({"track": 0, "modulator": 2, "device": -1, "control": "decay"})),
            ("map_modulator", json!({"track": 0, "modulator": -1, "device": 1, "control": "decay"})),
            ("reset_device", json!({"track": 0, "device": -1})),
            ("add_clip", json!({"track": 0, "scene": -1, "bar": 4})),
            // (put at the start, over the clip there - #1759)
            ("add_clip", json!({"track": 0, "bar": -2, "bars": 4, "notes": [{"pitch": 60, "start": 0}]})),
            ("add_clip", json!({"track": 0, "bar": -0.25})),
            ("add_clip", json!({"track": 0, "scene": -1})),
            ("set_clip", json!({"track": 0, "scene": -1, "clip": 0, "name": "X"})),
            ("set_clip", json!({"track": 0, "scene": 0, "clip": -1, "name": "X"})),
            ("set_clip_notes", json!({"track": 0, "scene": 0, "clip": -1, "notes": [{"pitch": 60, "start": 0}]})),
            ("launch", json!({"action": "clip", "track": 0, "scene": -1})),
            ("launch", json!({"action": "stop_track", "track": -1})),
            ("select", json!({"track": 0, "scene": -1})),
            ("select", json!({"track": 0, "clip": -1})),
            ("select", json!({"track": -1})),
        ] {
            let (err, said) = tool(&mut app, name, args.clone());
            assert!(err && said.contains("counts from 0"), "{name} {args}: {said}");
            assert!((set(&app), app.sel.track(), app.sel.clip()) == was, "{name} {args} changed nothing");
        }
        // (left out is still left out, and a script's 2.0 is 2)
        assert!(!tool(&mut app, "map_modulator", json!({"track": 0, "modulator": 2})).0);
        assert!(app.song.tracks[0].devices[2].mod_target.is_none());
        assert_eq!((crate::mcp::from_zero(&json!({"a": 2.0}), "a"), crate::mcp::from_zero(&json!({}), "a")), (Ok(Some(2)), Ok(None)));
    }

    /// A scene and an Arrangement clip (or bar) in one call are refused, not one of them passed over
    /// without a word (#1518).
    #[test]
    fn a_scene_and_an_arrangement_clip_at_once_are_refused() {
        let mut app = assisted();
        let was = serde_json::to_string(&app.song).unwrap();
        for (name, args) in [
            ("set_clip_notes", json!({"track": 0, "scene": 0, "clip": 1, "notes": [{"pitch": 60, "start": 0}]})),
            ("set_clip", json!({"track": 0, "scene": 0, "clip": 1, "name": "X"})),
            ("add_clip", json!({"track": 0, "scene": 1, "bar": 4, "name": "X"})),
            ("select", json!({"track": 0, "scene": 0, "clip": 1})),
        ] {
            let (err, said) = tool(&mut app, name, args);
            assert!(err && said.contains("not both"), "{name}: {said}");
            assert_eq!(serde_json::to_string(&app.song).unwrap(), was, "{name}");
        }
        assert!(!tool(&mut app, "set_clip", json!({"track": 0, "clip": 1, "name": "X"})).0);
        assert_eq!(app.song.tracks[0].arrangement[1].clip.name, "X");
    }

    /// Undo's and wait_for_change's settings are checked as every tool's are: "steps: 5" undid one
    /// step and said it was done, a misspelt "seconds" waited 10 s (#1520).
    #[test]
    fn undo_and_waiting_check_their_settings() {
        let mut app = assisted();
        assert!(!tool(&mut app, "set_clip", json!({"track": 0, "clip": 1, "name": "X"})).0);
        app.finish_edit();
        let (err, said) = tool(&mut app, "undo", json!({"steps": 5}));
        assert!(err && said.contains("steps"), "{said}");
        assert_eq!(app.song.tracks[0].arrangement[1].clip.name, "X", "nothing undone");
        assert!(!tool(&mut app, "undo", json!({})).0);
        assert_eq!(app.song.tracks[0].arrangement[1].clip.name, "two");
        for (args, right) in [(json!({"second": 30}), false), (json!({"seconds": "30"}), false), (json!({"seconds": 30}), true), (json!({}), true)] {
            let (tx, rx) = std::sync::mpsc::channel();
            app.mcp_take(McpRequest { msg: json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "wait_for_change", "arguments": args}}), reply: tx, at: Instant::now() });
            let said = rx.try_recv().ok().flatten().map(|v| v.to_string());
            assert_eq!(said.is_none(), right, "{args}: {said:?}");
            assert!(said.is_none_or(|s| s.contains("\"isError\":true") && s.contains("second")));
        }
    }

    /// What a refused launch tells the assistant to do works: set_clip activates the clip (#1521).
    #[test]
    fn a_deactivated_clip_can_be_activated() {
        let mut app = assisted();
        assert!(!tool(&mut app, "set_clip", json!({"track": 0, "scene": 0, "active": false})).0);
        assert!(!app.song.tracks[0].slots[0].as_ref().unwrap().active);
        let launch = json!({"action": "clip", "track": 0, "scene": 0});
        let (err, said) = tool(&mut app, "launch", launch.clone());
        assert!(err && said.contains("set_clip with active: true"), "{said}");
        let (err, said) = tool(&mut app, "set_clip", json!({"track": 0, "scene": 0, "active": true}));
        assert!(!err && said.contains("activated"), "{said}");
        assert!(!tool(&mut app, "launch", launch).0);
        assert!(!tool(&mut app, "set_clip", json!({"track": 0, "clip": 1, "active": false})).0);
        assert!(!app.song.tracks[0].arrangement[1].clip.active);
    }

    /// A click counts for the question that was on screen: when the next one comes up in its place -
    /// the first answered, or out of time - a second click there allowed what nobody had read (#1516).
    #[test]
    fn a_double_click_allows_one_request_only() {
        for (late, answer) in [(false, "Allow"), (false, "Deny"), (true, "Allow")] {
            let mut app = assisted();
            app.prefs.mcp_confirm = true;
            let ask = |app: &mut App, name: &str, at: Instant| {
                let (tx, rx) = std::sync::mpsc::channel();
                app.mcp_take(McpRequest { msg: json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "set_clip", "arguments": {"track": 0, "clip": 0, "name": name}}}), reply: tx, at });
                rx
            };
            // (the keys of this computer, a Mac's on a Mac - #1904)
            if !late && answer == "Allow" {
                let _rx = ask(&mut app, "Keys", Instant::now());
                let mut h = crate::testui::Harness::new(1200.0, 900.0);
                crate::commands::as_on_a_mac(|| (0..3).for_each(|_| h.frame(vec![], &mut |ui: &mut egui::Ui| app.mcp_confirm_window(&ui.ctx().clone()))));
                assert!(h.painted.iter().any(|t| t.contains("It can be undone with \u{2318}Z.")), "{:?}", h.painted);
                app.mcp.pending.clear();
            }
            // (about to run out of time, or not)
            let first = if late { Instant::now() - CONFIRM_TIMEOUT + Duration::from_secs(1) } else { Instant::now() };
            let _one = ask(&mut app, "First", first);
            let _two = ask(&mut app, "Second", Instant::now());
            let mut h = crate::testui::Harness::new(1200.0, 900.0);
            let draw = |app: &mut App, h: &mut crate::testui::Harness, events: Vec<egui::Event>| h.frame(events, &mut |ui: &mut egui::Ui| app.mcp_confirm_window(&ui.ctx().clone()));
            // (0.05 s a frame: there long enough to be read)
            for _ in 0..12 {
                draw(&mut app, &mut h, vec![]);
            }
            // (where the answer's button is now)
            let click = |app: &mut App, h: &mut crate::testui::Harness| {
                let at = h.find(answer).unwrap_or_else(|| panic!("{:?}", h.labels())).center();
                draw(app, h, vec![egui::Event::PointerMoved(at), crate::testui::button(at, true)]);
                draw(app, h, vec![crate::testui::button(at, false)]);
            };
            if late {
                // its time runs out just before the click
                std::thread::sleep(Duration::from_millis(1_100));
                app.mcp_logic(&h.ctx.clone());
                assert_eq!(app.mcp.pending.len(), 1);
                draw(&mut app, &mut h, vec![]);
            } else {
                click(&mut app, &mut h);
                assert_eq!(app.mcp.pending.len(), 1, "the first is answered");
                assert_eq!(app.song.tracks[0].arrangement[0].clip.name, if answer == "Allow" { "First" } else { "one" });
            }
            click(&mut app, &mut h);
            assert_eq!(app.mcp.pending.len(), 1, "late {late}, {answer}: the second still asks");
            assert_ne!(app.song.tracks[0].arrangement[0].clip.name, "Second");
            for _ in 0..12 {
                draw(&mut app, &mut h, vec![]);
            }
            click(&mut app, &mut h);
            assert!(app.mcp.pending.is_empty(), "and is answered once read");
            assert_eq!(app.song.tracks[0].arrangement[0].clip.name == "Second", answer == "Allow");
        }
    }

    /// `launch` tells what happens: a deactivated clip is refused, and a clip in Toggle mode that
    /// plays is said to stop (#1430).
    #[test]
    fn launch_says_what_it_does() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        app.song = crate::model::Song::empty();
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        app.song.fix();
        let clip = || crate::model::Clip::midi("c", [0, 0, 0], 4.0);
        app.song.tracks[t].slots[0] = Some(crate::model::Clip { active: false, ..clip() });
        app.song.tracks[t].slots[1] = Some(crate::model::Clip { launch_mode: crate::model::LaunchMode::Toggle, ..clip() });
        app.song.tracks[t].slots[2] = Some(clip());
        app.changed();
        app.finish_edit();
        let launch = |app: &mut App, scene: usize| {
            let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "launch", "arguments": {"action": "clip", "track": t, "scene": scene}}})).unwrap();
            (r["result"]["isError"] == json!(true), r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string())
        };
        let (bad, said) = launch(&mut app, 0);
        assert!(bad && said.contains("deactivated"), "{said}");
        assert!(!app.engine.lock().playing, "nothing started");
        for (scene, says) in [(1, "Launched"), (1, "Stopping"), (2, "Launched"), (2, "Launched")] {
            let (bad, said) = launch(&mut app, scene);
            assert!(!bad && said.starts_with(says), "{said}");
            app.engine.lock().render(48_000 * 3);
        }
    }

    /// Thousands of messages in one request are refused at once, and requests that call no tool
    /// count toward the per-minute limit (#1431).
    #[test]
    fn a_huge_batch_is_refused() {
        let mut app = App::for_tests();
        app.prefs.mcp_rate_per_min = 20;
        let list = |id: usize| json!({"jsonrpc": "2.0", "id": id, "method": "tools/list"});
        // over the server's way in, as a request comes from HTTP
        let (tx, rx) = mpsc::channel();
        app.mcp_take(McpRequest { msg: Value::Array((0..20_000).map(list).collect()), reply: tx, at: Instant::now() });
        let r = rx.try_recv().expect("answered at once").expect("an answer");
        assert!(r["error"]["message"].as_str().unwrap().contains("at most 100"), "{r}");
        // within one batch and one by one, the limit is the same one the tools count toward
        let r = app.mcp_handle(&Value::Array((0..30).map(list).collect())).unwrap();
        let listed = r.as_array().unwrap().iter().filter(|m| m["result"]["tools"].is_array()).count();
        assert_eq!(listed, 20);
        assert!(r[29]["error"]["message"].as_str().unwrap().contains("too many requests"), "{}", r[29]);
        let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "live_state", "arguments": {}}})).unwrap();
        assert!(r.to_string().contains("too many requests"), "{r}");
        // (an assistant can always connect)
        let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}});
        assert!(app.mcp_handle(&hello).unwrap()["result"]["serverInfo"].is_object());
    }

    /// Run from its AppImage, the setup to paste into an assistant names the AppImage, not the
    /// mount that goes when AbleCraft closes (#1080). (This test program run again, with the
    /// variable an AppImage sets.)
    #[test]
    fn the_assistants_setup_names_the_appimage() {
        const INSIDE: &str = "ABLECRAFT_TEST_IN_APPIMAGE";
        const APPIMAGE: &str = "/home/me/AbleCraft.AppImage";
        if std::env::var_os(INSIDE).is_some() {
            let setup: Value = serde_json::from_str(&App::for_tests().mcp_client_config()).unwrap();
            assert_eq!(setup["mcpServers"]["ablecraft"]["command"], APPIMAGE);
            return;
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "mcp_live::tests::the_assistants_setup_names_the_appimage"])
            .envs([(INSIDE, "1"), ("APPIMAGE", APPIMAGE)])
            .env_remove("APPDIR")
            .output()
            .expect("the tests run again");
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
    }

    /// The Allow window says what Ctrl+Z can and can't do for each kind of change.
    #[test]
    fn the_allow_window_tells_what_can_be_undone() {
        let call = |name: &str, args: Value| json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
        assert!(undo_note(&call("export_audio", json!({"file": "a.wav"}))).contains("can't"));
        assert!(undo_note(&call("save_set", json!({"file": "a"}))).contains("can't"));
        assert!(undo_note(&call("run_command", json!({"id": "file.save"}))).contains("can't"));
        assert!(undo_note(&call("new_set", json!({}))).contains("Save As"));
        assert_eq!(undo_note(&call("add_track", json!({}))), "It can be undone with Ctrl+Z.");
    }

    /// Freeze, Bounce and Consolidate render audio files beside the Set: an assistant needs
    /// Full permission for them, not Edit, and the Allow window says they write a file (#738).
    #[test]
    fn rendering_to_a_file_needs_full_permission() {
        let call = |name: &str, args: Value| json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
        for id in RENDERS_FILES {
            assert!(crate::commands::COMMANDS.iter().any(|c| c.id == *id), "{id} is a command");
            assert_eq!(command_level(id), Some(3), "{id} needs Full");
            assert!(undo_note(&call("run_command", json!({"id": id}))).contains("writes a file"), "{id} is said to write a file");
        }
        // an ordinary edit still needs Edit
        assert_eq!(command_level("edit.duplicate"), Some(2));
    }

    /// "New token": the old server is dropped and a new one starts on the same port in the
    /// same frame - the drop frees the port first, so the new one listens. (Tried again for a
    /// while: another test asking for any free port at that moment can be given this one and
    /// hold it briefly - #994.)
    #[test]
    fn a_restarted_server_gets_its_port_back() {
        let first = McpServer::start(0, "a".repeat(32), None).expect("listens");
        let port = first.port;
        drop(first);
        let since = Instant::now();
        let second = loop {
            match McpServer::start(port, "b".repeat(32), None) {
                Err(_) if since.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(20)),
                r => break r,
            }
        };
        assert!(second.is_ok(), "{:?}", second.err());
    }

    #[test]
    fn only_this_computer_names_pass() {
        assert!(local_name("127.0.0.1:4000", 4000, false));
        assert!(local_name("http://localhost:4000", 4000, true));
        assert!(!local_name("https://evil.example", 4000, true));
        assert!(!local_name("evil.example:4000", 4000, false));
        assert!(!local_name("localhost:4000", 4000, true), "an origin needs its scheme");
        // (the check is CraftLibs': what AbleCraft relies on, held here for the next version)
        // (every address of this computer itself, which answers nobody else's: all of 127.x.x.x and ::1
        // in any spelling, with the port and without - #1732)
        for name in ["LOCALHOST", " 127.0.0.1 ", "[::1]:4000", "[::1]", "127.0.0.2", "127.0.0.2:4000", "127.255.255.254:4000", "[0:0:0:0:0:0:0:1]:4000", "[0:0:0:0:0:0:0:1]"] {
            assert!(local_name(name, 4000, false), "{name}");
            assert!(local_name(&format!("http://{}", name.trim()), 4000, true), "http://{name}");
        }
        for name in ["", ":4000", "localhost:4001", "127.0.0.1.evil.example", "localhost.evil.example:4000", "evil.example@localhost:4000", "192.168.0.2:4000", "0.0.0.0:4000", "null", "::1", "126.255.255.255:4000", "128.0.0.1:4000", "127.0.0.2:4001", "127.1:4000", "[::2]:4000", "[::ffff:192.168.0.2]:4000", "[0:0:0:0:0:0:0:1]:4001"] {
            assert!(!local_name(name, 4000, false), "{name}");
            assert!(!local_name(&format!("http://{name}"), 4000, true), "http://{name}");
        }
        assert!(same_secret("abc", "abc"));
        for (a, b) in [("abc", "abd"), ("abc", "ab"), ("ab", "abc"), ("", "abc")] {
            assert!(!same_secret(a, b), "{a} {b}");
        }
    }

    /// A request from web content (`Origin: null`) or without a Host is refused before the
    /// token is even looked at.
    #[test]
    fn null_origins_and_missing_hosts_are_refused() {
        use std::io::{Read, Write};
        let token = new_token();
        let sv = McpServer::start(0, token.clone(), None).expect("listens");
        let status = |head: &str| {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", sv.port)).expect("connects");
            let _ = s.write_all(format!("POST /mcp HTTP/1.1\r\n{head}Authorization: Bearer {token}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}").as_bytes());
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out.lines().next().unwrap_or_default().to_string()
        };
        let host = format!("Host: 127.0.0.1:{}\r\n", sv.port);
        assert!(status(&format!("{host}Origin: null\r\n")).contains("403"), "Origin: null");
        assert!(status("").contains("403"), "no Host");
        drop(sv);
    }

    /// Tokens and session ids are 32 random bytes from the system, written in hex.
    #[test]
    fn tokens_are_random_hex() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    /// File > New reads as replacing the Set (with no undo), not as writing a file.
    #[test]
    fn new_set_by_command_is_described_as_replacing() {
        let msg = json!({"method": "tools/call", "params": {"name": "run_command", "arguments": {"id": "file.new"}}});
        assert!(undo_note(&msg).starts_with("It replaces your Set"), "{}", undo_note(&msg));
        let save = json!({"method": "tools/call", "params": {"name": "run_command", "arguments": {"id": "file.save"}}});
        assert!(undo_note(&save).starts_with("It writes a file"));
    }

    /// The HTTP server answers only with the token, and hands the message to the app.
    #[test]
    fn the_server_wants_the_token_and_hands_messages_on() {
        let token = new_token();
        let sv = McpServer::start(0, token.clone(), None).expect("listens");
        let port = sv.port;
        let worker = std::thread::spawn(move || {
            if let Ok(req) = sv.rx.recv_timeout(Duration::from_secs(10)) {
                let id = req.msg.get("id").cloned().unwrap_or(Value::Null);
                let _ = req.reply.send(Some(json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": "2025-06-18"}})));
            }
            sv
        });
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}).to_string();
        let (code, _) = post_in(port, "wrong-token-wrong-token", &body, &mut Link::default()).expect("answers");
        assert_eq!(code, 401);
        let mut link = Link::default();
        let (code, answer) = post_in(port, &token, &body, &mut link).expect("answers");
        assert_eq!(code, 200, "{answer}");
        assert!(link.session.is_some(), "initialize starts a session");
        drop(worker.join());
    }

    /// What the bridge writes for `lines`, AbleCraft being `server`.
    fn bridged(lines: &[Value], port: u16, token: &str) -> Vec<Value> {
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        let mut out: Vec<u8> = vec![];
        bridge(std::io::Cursor::new(text), &mut out, || Some((port, token.to_string())));
        String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    /// A line that isn't UTF-8 gets an error and the next ones are answered (#1762); each request of a
    /// batch gets one where AbleCraft can't be reached and with MCP off (#1763).
    #[test]
    fn the_bridge_answers_what_it_cannot_pass_on() {
        let ping = |id: u64| json!({"jsonrpc": "2.0", "id": id, "method": "ping"});
        let batch = json!([ping(3), {"jsonrpc": "2.0", "method": "notifications/initialized"}, ping(4)]);
        let quiet = json!([{"jsonrpc": "2.0", "method": "notifications/initialized"}]);
        let mut text = format!("{}\r\n", ping(1)).into_bytes();
        text.extend(b"{\"jsonrpc\": \"2.0\", \"id\": 9, \"method\": \"Gr\xfc\xdfe\"}\n\n");
        text.extend(format!("{batch}\n{quiet}\n{}", ping(2)).bytes());
        // (a port nobody listens on any more)
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        for (app, why) in [(Some((port, "token".to_string())), "is AbleCraft running"), (None, "MCP is off")] {
            let mut out: Vec<u8> = vec![];
            bridge(std::io::Cursor::new(text.clone()), &mut out, || app.clone());
            let got: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
            let single = |id: u64| got.iter().any(|a| a["id"] == id && a["error"]["message"].as_str().unwrap().contains(why));
            assert!(got.len() == 4 && single(1) && single(2), "{got:?}");
            assert!(got.iter().any(|a| a["id"].is_null() && a["error"]["code"] == -32700), "{got:?}");
            let all = got.iter().find_map(|a| a.as_array()).expect("the batch's answers");
            assert_eq!(all.iter().map(|a| a["id"].as_u64().unwrap()).collect::<Vec<_>>(), [3, 4]);
            assert!(all.iter().all(|a| a["error"]["message"].as_str().unwrap().contains(why)), "{all:?}");
        }
    }

    /// The stdio bridge passes calls on while one waits for its answer: a ping sent during a long export
    /// is answered first, and the export when it is done (#1684). Calls answered at once keep their order.
    #[test]
    fn the_bridge_answers_others_while_one_waits() {
        let token = new_token();
        let sv = McpServer::start(0, token.clone(), None).expect("listens");
        let port = sv.port;
        let call = |id: u64, method: &str| json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"protocolVersion": "2025-06-18"}});
        let worker = std::thread::spawn(move || {
            // (the export is answered only once all the others were)
            let (mut export, mut seen) = (None, vec![]);
            while seen.len() < 7 {
                let Ok(req) = sv.rx.recv_timeout(Duration::from_secs(60)) else { break };
                let id = req.msg["id"].as_u64().unwrap();
                seen.push(id);
                if id == 2 {
                    export = Some(req);
                } else {
                    let _ = req.reply.send(Some(json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": "2025-06-18"}})));
                }
            }
            if let Some(req) = export {
                let _ = req.reply.send(Some(json!({"jsonrpc": "2.0", "id": 2, "result": {}})));
            }
            (sv, seen)
        });
        let lines: Vec<Value> = std::iter::once(call(1, "initialize")).chain((2..8).map(|id| call(id, "ping"))).collect();
        let ids: Vec<u64> = bridged(&lines, port, &token).iter().map(|a| a["id"].as_u64().unwrap()).collect();
        let (sv, seen) = worker.join().unwrap();
        assert_eq!(seen[0], 1, "the session first: {seen:?}");
        // (the last ping's answer and the export's are sent at the same moment)
        assert!(ids.iter().position(|id| *id == 2) >= Some(5), "the others didn't wait for it: {ids:?}");
        let mut all = ids.clone();
        all.sort_unstable();
        assert_eq!(all, [1, 2, 3, 4, 5, 6, 7], "each answered once");
        drop(sv);
        // (with nobody there each call still gets an answer)
        let gone = bridged(&lines[1..3], port, &token);
        assert!(gone.len() == 2 && gone.iter().all(|a| a["error"]["message"].as_str().unwrap().contains("is AbleCraft running")), "{gone:?}");
    }

    /// As many notes as a call may hold get through, and a request past the size limit is told what the
    /// limit is - through the bridge too (#1691).
    #[test]
    fn a_request_past_the_limit_says_the_limit() {
        let token = new_token();
        let sv = McpServer::start(0, token.clone(), None).expect("listens");
        let port = sv.port;
        let worker = std::thread::spawn(move || {
            let n = sv.rx.recv_timeout(Duration::from_secs(60)).map(|req| {
                let _ = req.reply.send(Some(json!({"jsonrpc": "2.0", "id": 1, "result": {}})));
                req.msg["params"]["arguments"]["notes"].as_array().map_or(0, Vec::len)
            });
            (sv, n)
        });
        let notes: Vec<Value> = (0..100_000).map(|k| json!({"pitch": 60 + k % 12, "start": k as f64 * 0.123_456_789_012, "length": 0.123_456_789_012_345, "velocity": 100})).collect();
        let dense = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "set_clip_notes", "arguments": {"notes": notes}}});
        let got = bridged(&[dense], port, &token);
        assert!(got.len() == 1 && got[0]["result"].is_object(), "{got:?}");
        let (sv, n) = worker.join().unwrap();
        assert_eq!(n, Ok(100_000));
        let huge = json!({"jsonrpc": "2.0", "id": 9, "method": "ping", "params": {"x": "y".repeat(MAX_BODY)}});
        let got = bridged(&[huge], port, &token);
        let said = got[0]["error"]["message"].as_str().unwrap_or_default();
        assert!(said.contains("413") && said.contains("16 MiB") && said.contains("smaller parts"), "{got:?}");
        drop(sv);
    }

    /// An answer that is all there counts, though the connection is reset after it, as Windows now and
    /// then does after a big request (#1691); one cut off does not.
    #[test]
    fn an_answer_is_whole_when_its_length_is_there() {
        struct Reset<'a>(std::collections::VecDeque<&'a [u8]>);
        impl Read for Reset<'_> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let Some(b) = self.0.pop_front() else { return Err(std::io::ErrorKind::ConnectionReset.into()) };
                buf[..b.len()].copy_from_slice(b);
                Ok(b.len())
            }
        }
        let text = b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nbody";
        for cut in [3, 19, 38, 40] {
            let (a, b) = text.split_at(cut);
            assert_eq!(read_answer(&mut Reset([a, b].into())).unwrap().as_bytes(), text, "in two parts, at {cut}");
            assert!(read_answer(&mut Reset([a].into())).is_err(), "cut off at {cut}");
        }
    }

    /// A big request that takes longer than ten seconds to arrive is still answered (#1691).
    #[test]
    fn a_big_request_may_arrive_slowly() {
        let token = new_token();
        let sv = McpServer::start(0, token.clone(), None).expect("listens");
        let port = sv.port;
        let worker = std::thread::spawn(move || {
            if let Ok(req) = sv.rx.recv_timeout(Duration::from_secs(60)) {
                let _ = req.reply.send(Some(json!({"jsonrpc": "2.0", "id": 1, "result": {}})));
            }
            sv
        });
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "ping", "params": {"x": "y".repeat(3 << 20)}}).to_string();
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        write!(s, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();
        let (first, rest) = body.split_at(body.len() / 2);
        s.write_all(first.as_bytes()).unwrap();
        std::thread::sleep(REQUEST_TIME + Duration::from_millis(500));
        let sent = s.write_all(rest.as_bytes());
        let mut got = String::new();
        let read = s.read_to_string(&mut got);
        assert!(got.starts_with("HTTP/1.1 200"), "{sent:?} {read:?} {got:?}");
        drop(worker.join().unwrap());
    }

    /// Every action is either offered to assistants at a level or held back on purpose: those
    /// that need the person (a dialog, typing) or quit never run; looking needs less than
    /// editing, which needs less than starting a new Set.
    #[test]
    fn every_action_has_a_level_or_is_held_back() {
        assert_eq!(command_level("file.quit"), None);
        assert_eq!(command_level("file.open"), None, "a file picker needs the person");
        assert_eq!(command_level("edit.rename"), None, "typing needs the person");
        assert_eq!(command_level("no.such.action"), None);
        // (the microphone and the person's typing stay theirs)
        for id in ["edit.arm_track", "playback.record_arrangement", "playback.record_session", "navigate.browser", "view.search_browser"] {
            assert_eq!(command_level(id), None, "{id} is held back");
        }
        let lv = |id| command_level(id).unwrap_or(9);
        assert!(lv("view.toggle_main_view") < lv("edit.duplicate") && lv("edit.duplicate") < lv("file.new"));
        let offered = crate::commands::COMMANDS.iter().filter(|c| command_level(c.id).is_some()).count();
        // (seven in ten or more: the floor was four fifths until #604 held back three more commands that
        // change saved settings, and three quarters until #1764 the three that open a window - each held
        // back on purpose, as listed above)
        assert!(offered * 10 >= crate::commands::COMMANDS.len() * 7, "most actions are offered ({offered})");
        for c in crate::commands::COMMANDS {
            if c.label.ends_with("...") {
                assert_eq!(command_level(c.id), None, "{} opens a dialog", c.id);
            }
        }
    }

    /// Every tool AbleCraft lists has a permission level, and looking needs less than editing,
    /// which needs less than writing files.
    #[test]
    fn every_tool_has_a_level_in_order() {
        let mut st = crate::mcp::Studio::live(std::env::temp_dir());
        use craft_mcp_server::Tools;
        for t in st.list() {
            let name = t["name"].as_str().unwrap_or("");
            assert!(crate::mcp::tool_level(name).is_some(), "{name} has no level");
        }
        let lv = |n| crate::mcp::tool_level(n).unwrap_or(9);
        assert!(lv("set_info") < lv("transport") && lv("transport") < lv("add_clip") && lv("add_clip") < lv("save_set"));
    }
}

/// Settings > MCP's glimpse of the token: its first 8 characters (not bytes - a hand-edited
/// token with other letters would cut one in half and crash), or "(none yet)".
fn token_preview(token: &str) -> String {
    if token.len() > 8 { format!("{}\u{2026}", token.chars().take(8).collect::<String>()) } else { "(none yet)".into() }
}

#[cfg(test)]
mod token_preview_tests {
    /// A token of letters wider than a byte is cut between characters (#33).
    #[test]
    fn a_token_with_wide_letters_is_shown() {
        assert_eq!(super::token_preview("abcdefghijkl"), "abcdefgh\u{2026}");
        assert_eq!(super::token_preview("\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}"), "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{2026}");
        assert_eq!(super::token_preview("short"), "(none yet)");
    }
}

/// 'Play & navigate' changes neither the Set nor the person's settings (#493, #494); the token
/// is read whatever the case of 'Bearer' (#498).
#[cfg(test)]
mod level_tests {
    use super::*;

    #[test]
    fn view_commands_that_edit_or_save_need_more() {
        assert_eq!(command_level("view.take_lanes"), Some(2), "an undoable edit");
        for id in ["view.zoom_in", "view.zoom_out", "view.expand_clip_view", "view.console", "view.headers_left", "options.follow", "view.info", "view.history_panel", "view.script"] {
            assert_eq!(command_level(id), None, "{id} saves the person's settings");
        }
        assert_eq!(command_level("view.mixer"), Some(1));
        assert_eq!(bearer_token("Bearer abc"), Some("abc"));
        assert_eq!(bearer_token("bearer abc"), Some("abc"));
        assert_eq!(bearer_token("BEARER  abc "), Some("abc"));
        assert_eq!(bearer_token("Basic abc"), None);
        assert_eq!(bearer_token("Bearerabc"), None);
    }
}

/// A request still queued when the server restarts (a new token here) is answered with a
/// refusal in words, not left to time out (#500).
#[cfg(test)]
mod restart_tests {
    use super::*;

    #[test]
    fn queued_requests_are_refused_when_the_server_restarts() {
        use std::io::{Read, Write};
        let mut app = App::for_tests();
        app.prefs.mcp_enabled = true;
        app.prefs.mcp_port = 0;
        let ctx = egui::Context::default();
        app.mcp_logic(&ctx);
        let port = app.mcp.server.as_ref().expect("listening").port;
        let token = app.prefs.mcp_token.clone();
        let client = std::thread::spawn(move || {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).expect("connects");
            let body = r#"{"jsonrpc":"2.0","id":7,"method":"tools/list"}"#;
            let _ = s.write_all(format!("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        });
        // (the request is queued for the app, which doesn't look before the restart: waited
        // for, not a fixed time that a loaded machine overran - #994)
        let since = Instant::now();
        while !QUEUED_ON.lock().unwrap_or_else(|e| e.into_inner()).contains(&port) {
            assert!(since.elapsed() < Duration::from_secs(30), "the request was never queued");
            std::thread::sleep(Duration::from_millis(5));
        }
        app.prefs.mcp_token = new_token();
        app.mcp_logic(&ctx);
        let out = client.join().unwrap();
        assert!(out.contains("settings changed"), "{out}");
        assert!(!out.contains("504"), "{out}");
    }
}

/// An assistant's own edits don't end a wait_for_change; the person's do (#497).
#[cfg(test)]
mod wait_tests {
    use super::*;

    /// A request the app takes only after the HTTP side has told the assistant it timed out
    /// changes nothing and answers so; one waiting for Allow is timed from its arrival (#911: run
    /// late, it added a track the assistant had been told timed out, and the retry added another).
    #[test]
    fn a_request_past_its_deadline_changes_nothing() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        app.prefs.mcp_confirm = false;
        let tracks = app.song.tracks.len();
        let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "add_track", "arguments": {"name": "Late"}}});
        let (tx, rx) = std::sync::mpsc::channel();
        let late = Instant::now() - http_deadline(&msg) - Duration::from_secs(1);
        app.mcp_take(McpRequest { msg: msg.clone(), reply: tx, at: late });
        assert_eq!(app.song.tracks.len(), tracks, "no track added");
        let answer = rx.try_recv().expect("answered").expect("a reply").to_string();
        assert!(answer.contains("did not answer in time"), "{answer}");
        // in time it runs
        let (tx, rx) = std::sync::mpsc::channel();
        app.mcp_take(McpRequest { msg: msg.clone(), reply: tx, at: Instant::now() });
        assert_eq!(app.song.tracks.len(), tracks + 1, "added: {:?}", rx.try_recv());
        // waiting for Allow: timed from when it arrived
        app.prefs.mcp_confirm = true;
        let (tx, _rx) = std::sync::mpsc::channel();
        let arrived = Instant::now() - Duration::from_secs(30);
        app.mcp_take(McpRequest { msg, reply: tx, at: arrived });
        assert_eq!(app.mcp.pending.back().map(|p| p.at), Some(arrived), "the Allow wait counts from its arrival");
    }

    /// An assistant's Play that landed with no wait open is done with: the person's Play later
    /// wakes a wait (#1082).
    #[test]
    fn the_persons_play_after_an_assistants_wakes_a_wait() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        let ctx = egui::Context::default();
        let show = |app: &mut App| {
            app.engine.lock().render(4_800);
            app.read_engine(0.0);
            app.mcp_logic(&ctx);
        };
        app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "transport", "arguments": {"action": "play"}}}));
        show(&mut app);
        app.stop();
        show(&mut app);
        let (tx, rx) = std::sync::mpsc::channel();
        let snap = app.live_snapshot();
        app.mcp.waits.push(McpWait { msg: json!({"jsonrpc": "2.0", "id": 9}), reply: tx, until: Instant::now() + Duration::from_secs(30), snap });
        app.play();
        show(&mut app);
        let answer = rx.try_recv().expect("woken").expect("a reply").to_string();
        assert!(answer.contains("Playback started"), "{answer}");
    }

    /// A wait_for_change isn't woken by the assistant's own doings - a scene it launched on the
    /// beat landing during the wait, a selection it made during the wait - but is by the
    /// person's own launch (#826: only the assistant's edit steps were left out).
    #[test]
    fn a_wait_ends_on_the_persons_doings_not_the_assistants() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        app.song = crate::model::Song::empty();
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        for sc in 0..4 {
            let mut c = crate::model::Clip::midi(&format!("c{sc}"), [0, 0, 0], 4.0);
            c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
            while app.song.tracks[t].slots.len() <= sc {
                app.song.tracks[t].slots.push(None);
            }
            app.song.tracks[t].slots[sc] = Some(c);
        }
        app.song.quant = 4.0;
        app.song.fix();
        app.finish_edit();
        app.sync_engine_now();
        app.play();
        let ctx = egui::Context::default();
        let call = |app: &mut App, name: &str, args: Value| app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}));
        // past the next bar line, with the window's view brought up to date
        let past_the_bar = |app: &mut App| {
            app.engine.lock().render(48_000 * 3);
            app.read_engine(0.0);
        };
        let wait = |app: &mut App| {
            let (tx, rx) = std::sync::mpsc::channel();
            let snap = app.live_snapshot();
            app.mcp.waits.push(McpWait { msg: json!({"jsonrpc": "2.0", "id": 9}), reply: tx, until: Instant::now() + Duration::from_secs(30), snap });
            rx
        };
        past_the_bar(&mut app);
        // the assistant launches scene 2 on the beat, then waits; the launch lands
        let r = call(&mut app, "launch", json!({"action": "scene", "scene": 2}));
        let rx = wait(&mut app);
        past_the_bar(&mut app);
        assert_eq!(app.rv.tracks.get(&app.song.tracks[t].uid).and_then(|v| v.playing.map(|p| p.slot)), Some(2), "scene 2 plays: {r:?}");
        app.mcp_logic(&ctx);
        assert!(rx.try_recv().is_err(), "the assistant's own launch doesn't wake its wait");
        // during the wait the assistant selects something: still no wake
        call(&mut app, "select", json!({"track": t, "scene": 1}));
        app.mcp_logic(&ctx);
        assert!(rx.try_recv().is_err(), "nor its own selection");
        // the person launches scene 3: that wakes it
        app.launch_clip(t, 3);
        past_the_bar(&mut app);
        app.mcp_logic(&ctx);
        assert!(rx.try_recv().is_ok(), "the person's launch wakes the wait");
    }

    /// With the person's time selection over two tracks, an assistant's `select` of one
    /// Arrangement clip and then Delete takes that clip only: the time selection stayed,
    /// and Delete cut the range instead (#971).
    #[test]
    fn an_assistants_select_lets_go_of_the_time_selection() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        app.view = crate::app::View::Arrange;
        app.song = crate::model::Song::empty();
        let (a, b) = (app.song.add_track(crate::model::TrackKind::Midi, 0), app.song.add_track(crate::model::TrackKind::Midi, 1));
        for t in [a, b] {
            for at in [0.0, 8.0] {
                app.song.tracks[t].arrangement.push(crate::model::ArrClip::new(at, 4.0, crate::model::Clip::midi("c", [0, 0, 0], 4.0)));
            }
        }
        app.song.fix();
        app.changed();
        app.finish_edit();
        app.arr_sel = Some((0.0, 12.0, a, b));
        let call = |app: &mut App, name: &str, args: Value| app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}));
        call(&mut app, "select", json!({"track": b, "clip": 1}));
        // (then Delete, what edit.delete runs)
        app.delete_selection();
        app.finish_edit();
        let starts = |t: usize| app.song.tracks[t].arrangement.iter().map(|c| c.start).collect::<Vec<f64>>();
        assert_eq!(starts(a), vec![0.0, 8.0], "the other track untouched");
        assert_eq!(starts(b), vec![0.0], "only the selected clip went");
    }

    /// transport {action: stop, bar: 8} while stopped leaves the playhead at bar 8, as it
    /// answers, and a plain stop while stopped leaves it where it was (#804: the stop after the
    /// move sent a stopped playhead home).
    #[test]
    fn a_stop_with_a_bar_while_stopped_keeps_the_bar() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        let call = |app: &mut App, args: Value| app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "transport", "arguments": args}}));
        let r = call(&mut app, json!({"action": "stop", "bar": 8}));
        let bar8 = 8.0 * app.song.bar_len();
        assert_eq!(app.engine.lock().beat, bar8, "the playhead is at bar 8: {r:?}");
        assert_eq!(app.start_marker, bar8);
        let r = call(&mut app, json!({"action": "stop"}));
        assert_eq!(app.engine.lock().beat, bar8, "a plain stop while stopped leaves it there: {r:?}");
    }

    #[test]
    fn a_wait_ends_on_the_persons_edits_only() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        let before = app.live_snapshot();
        let tracks = app.song.tracks.len();
        let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "add_track", "arguments": {"kind": "midi"}}}));
        assert_eq!(app.song.tracks.len(), tracks + 1, "{r:?}");
        assert!(app.live_snapshot().edits == before.edits, "the assistant's edit is not the person's");
        app.song.tempo += 1.0;
        app.dirty = true;
        app.finish_edit();
        assert!(app.live_snapshot().edits != before.edits, "the person's edit ends the wait");
    }

    /// A device selected, then an assistant puts a MIDI effect in front of it: the same device
    /// stays selected at its new place, not the one now at its old number (#768).
    #[test]
    fn the_selected_device_stays_through_an_assistants_edit() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        let synth = app.song.device("subtractive_synth").unwrap();
        let verb = app.song.device("room_reverb").unwrap();
        let vu = verb.uid;
        app.song.tracks[t].devices = vec![synth, verb];
        app.finish_edit();
        app.sel.set_track(crate::model::TrackRef::Track(t));
        app.sel.set_device(Some(1));
        let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "add_device", "arguments": {"track": t, "device": "midi_arp"}}}));
        assert_eq!(app.song.tracks[t].devices[0].kind, "midi_arp", "the arpeggiator went in front: {r:?}");
        let k = app.sel.device().expect("a device still selected");
        assert_eq!(app.song.tracks[t].devices[k].uid, vu, "the reverb is still the selected device");
    }

    /// An assistant's export of a Set with a hosted plug-in is refused, with the way that works
    /// (the render would make the plug-in off the interface's thread, from stale state) (#196).
    #[test]
    fn an_export_with_hosted_plugins_is_refused() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        let mut d = app.song.device("compressor").unwrap();
        d.kind = "clap:com.example.fx".into();
        app.song.tracks[0].devices.push(d);
        app.finish_edit();
        let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "export_audio", "arguments": {"file": "mix.wav"}}}));
        let text = r.as_ref().map(|v| v.to_string()).unwrap_or_default();
        assert!(text.contains("File > Export Audio") && text.contains("hosted plug-ins"), "refused, with the way that works: {text}");
        assert!(app.mcp.exports.is_empty(), "no export started");
    }

    /// In live mode an assistant's `save_set` saves each hosted plug-in's patch as it is now,
    /// taken from its running instance - not the one from the last save (#195).
    #[test]
    fn an_assistants_save_keeps_the_plugins_patch_as_it_is_now() {
        use crate::plugins::stand_in;
        stand_in::register();
        let td = crate::test_dir::TestDir::new("mcp-live-save");
        TEST_MCP_DIR.with(|d| *d.borrow_mut() = Some(td.path().to_path_buf()));
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        let mut d = app.song.device("stereo_utility").unwrap();
        d.kind = stand_in::ID.into();
        let uid = d.uid;
        app.song.tracks[0].devices.push(d);
        app.finish_edit();
        app.sync_engine_now();
        let now = app.engine.lock().hosted_state(uid).expect("the stand-in runs");
        let r = app.mcp_handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "save_set", "arguments": {"file": "mix"}}}));
        let text = r.as_ref().map(|v| v.to_string()).unwrap_or_default();
        TEST_MCP_DIR.with(|d| *d.borrow_mut() = None);
        assert!(!text.contains("\"isError\":true"), "saved: {text}");
        let saved: crate::model::Song = serde_json::from_str(&std::fs::read_to_string(td.join("mix.ablecraft")).expect("the saved Set")).unwrap();
        let state = saved.all_tracks().flat_map(|t| t.devices.iter()).find(|d| d.uid == uid).and_then(|d| d.state.clone());
        assert_eq!(state, Some(now), "the patch as it is now");
    }
}

