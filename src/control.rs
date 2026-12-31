//! The control channel (craft-libs' `craft-automation`): `ablecraft --control <PORT>` (or
//! `ABLECRAFT_CONTROL_PORT`; port 0 picks a free one) opens a local, token-protected server that
//! tests, scripted before/after pictures and agents drive AbleCraft through, one JSON request per
//! line. It prints the address and how to get the token at start.
//!
//! Methods:
//! - craft-automation's input methods: `ui.click`, `ui.move`, `ui.drag`, `ui.wheel`, `ui.key`,
//!   `ui.release`, `ui.focus`, `ui.ime` (answered once AbleCraft has handled the input);
//! - `ui.screenshot {path?, region?}`: a picture of the window (a `path` is written inside
//!   AbleCraft's folder, Automation/; without one the PNG comes back in the reply);
//! - `app.commands`: every catalogued command (id, menu, label, keys);
//! - `app.command {id}`: runs one (`App::run_command`), so everything the menus and shortcuts do
//!   can be done without the window; refused with `busy: true` while any mouse button is down;
//! - `app.state`: the view, tempo, play state and Set name.

use crate::app::App;
use craft_automation::args::{ControlOptions, EnvNames};
use craft_automation::control::{ControlChannel, Reply};
use craft_automation::screenshot::{CaptureGeometry, ScreenshotParams, settle_ms};
use craft_automation::server::{self, Listening};
use craft_ui::runtime::windows::WindowHost;
use serde_json::{Value, json};

/// The port `--control` gave on the command line (set once, before the window opens).
pub static PORT_FLAG: std::sync::OnceLock<u16> = std::sync::OnceLock::new();

/// The running control server and its request queue.
pub struct Control {
    channel: ControlChannel,
    /// (the server runs while this is kept)
    _listening: Listening,
    next_capture: u64,
}

/// What the log says of where the token comes from (`ControlOptions::token_notice`): never the token.
fn log_notice(notice: &str, token: &str) -> String {
    if notice.contains(token) { "a control token was made for this run (printed where AbleCraft was started)".into() } else { notice.into() }
}

/// Starts the server when a port was given (`--control`, else `ABLECRAFT_CONTROL_PORT`).
pub fn start(ctx: &egui::Context, port_flag: Option<u16>) -> Option<Control> {
    let flags = ControlOptions { port: port_flag, ..Default::default() };
    let options = match ControlOptions::resolve(flags, &EnvNames::for_app("ABLECRAFT")) {
        Ok(o) => o,
        Err(e) => {
            log::warn!("ablecraft: {e}");
            return None;
        }
    };
    let port = options.port?;
    let token = match options.server_token() {
        Ok(t) => t,
        Err(e) => {
            log::warn!("ablecraft: control token: {e}");
            return None;
        }
    };
    // (a token made here is for whoever started AbleCraft to read, and lets any program on this
    // computer drive it: never in the log, which is kept in a file and sent with bug reports - #1524)
    let notice = options.token_notice(&token);
    let logged = log_notice(&notice, &token);
    if logged != notice {
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), "ablecraft: {notice}");
    }
    log::info!("ablecraft: {logged}");
    match server::listen(port, token, WindowHost::of(ctx)) {
        Ok((requests, listening)) => {
            log::info!("ablecraft: control server listening on {}", listening.addr);
            Some(Control { channel: ControlChannel::new(requests), _listening: listening, next_capture: 0 })
        }
        Err(e) => {
            log::warn!("ablecraft: the control server could not start: {e}");
            None
        }
    }
}

/// Where `ui.screenshot {path}` may write: AbleCraft's own folder, Automation/ (a path that would
/// leave it is refused).
fn write_shot(path: &str, bytes: &[u8]) -> Result<(), String> {
    let rel = std::path::Path::new(path);
    // (the same rule on every system: no drive letters or backslashes, which Linux would take as
    // parts of a name, and no step out of the folder)
    if path.contains(['\\', ':']) || rel.is_absolute() || rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return Err(format!("{path}: give a plain path inside AbleCraft's Automation folder"));
    }
    let p = crate::files::inside_without_links(&crate::prefs::app_dir().join("Automation"), rel)?;
    crate::files::write_atomic(p, bytes)
}

/// The command catalog as data.
fn commands() -> Value {
    Value::Array(crate::commands::COMMANDS.iter().map(|c| json!({"id": c.id, "menu": c.menu, "label": c.label, "keys": crate::commands::keys(c.id)})).collect())
}

impl App {
    /// Logic phase: finished pictures are answered, then the waiting requests run.
    pub(crate) fn control_logic(&mut self, ctx: &egui::Context) {
        let Some(mut c) = self.control.take() else { return };
        let host = WindowHost::of(ctx);
        let viewport = host.current();
        if let Some(facts) = host.screenshot_facts(viewport) {
            c.channel.captures.note_geometry(viewport, CaptureGeometry::from_facts(facts, None));
        }
        let finished = c.channel.captures.drain(craft_ui::runtime::motion::now(), None);
        c.channel.finish_captures(finished, &mut write_shot);
        let settle = settle_ms(ctx.global_style().animation_time);
        while let Some(req) = c.channel.next_request() {
            let reply = match craft_automation::synthetic::input_method(&req.method, &req.params, &host, viewport, &|_, p| Some(p)) {
                Some(Ok(())) => Reply::AfterInput,
                Some(Err(e)) => Reply::from_result(Err(e)),
                None => match req.method.as_str() {
                    "ui.screenshot" => match ScreenshotParams::from_params(&req.params) {
                        Ok(p) => {
                            c.next_capture += 1;
                            Reply::screenshot(c.next_capture, p, viewport)
                        }
                        Err(e) => Reply::from_result(Err(e)),
                    },
                    "app.commands" => Reply::from_result(Ok(commands())),
                    // (with any mouse button down no command runs - whoever holds it: the person's
                    // drag would take it into their step, and a script's own is no exception. A
                    // reply a script can tell apart: `busy: true`)
                    "app.command" if self.pointer_down => Reply::Done(json!({"ok": false, "busy": true, "error": "a mouse button is down (a change may be in progress); nothing was done - try again once it is released"})),
                    "app.command" => {
                        let id = req.params.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                        let ran = self.run_command(ctx, &id);
                        Reply::from_result(command_answer(&id, ran))
                    }
                    "app.state" => Reply::from_result(Ok(self.control_state())),
                    other => Reply::from_result(Err(format!("unknown method {other}"))),
                },
            };
            c.channel.settle(req, reply, None, settle);
        }
        self.control = Some(c);
    }

    /// End of the UI phase: due pictures are taken, and input that this pass handled is answered.
    pub(crate) fn control_ui(&mut self, ctx: &egui::Context) {
        let Some(c) = self.control.as_mut() else { return };
        let host = WindowHost::of(ctx);
        c.channel.captures.note_pass();
        let finished = c.channel.captures.issue(&host, craft_ui::runtime::motion::now(), None);
        c.channel.finish_captures(finished, &mut write_shot);
        c.channel.poll_input(&host);
    }

    fn control_state(&self) -> Value {
        json!({
            "view": if self.view == crate::app::View::Arrange { "arrangement" } else { "session" },
            "tempo": self.song.tempo,
            "playing": self.rv.playing,
            "set": self.path.as_ref().map(|p| p.display().to_string()),
            "modified": self.modified,
            "tracks": self.song.tracks.len(),
        })
    }
}

/// The answer to `app.command`: a command that exists but has nothing to act on here - no clip
/// selected, another view - is told apart from an id that doesn't exist (#446).
fn command_answer(id: &str, ran: bool) -> Result<Value, String> {
    let known = crate::commands::COMMANDS.iter().any(|c| c.id == id);
    if ran {
        Ok(json!(null))
    } else if known {
        Err(format!("{id:?} can't run here: it has nothing to act on (select what it works on, or switch to the view it belongs to)"))
    } else {
        Err(format!("unknown command {id:?} (see app.commands)"))
    }
}

#[cfg(test)]
mod command_answer_tests {
    use super::*;

    /// A listed command with nothing to act on says so; only an id not in the list is unknown
    /// (#446).
    #[test]
    fn a_known_command_is_not_called_unknown() {
        let id = crate::commands::COMMANDS[0].id;
        assert!(command_answer(id, true).is_ok());
        let e = command_answer(id, false).unwrap_err();
        assert!(e.contains("can't run here") && !e.contains("unknown"), "{e}");
        let e = command_answer("no.such.command", false).unwrap_err();
        assert!(e.contains("unknown command"), "{e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The token AbleCraft makes itself is said to whoever started it, not in the log, which is kept
    /// in a file and sent along with bug reports (#1524). The whole start is run: what it logs goes
    /// through `log_notice` alone.
    #[test]
    fn the_token_made_here_is_not_logged() {
        let options = ControlOptions { port: Some(0), ..Default::default() };
        let token = options.server_token().unwrap();
        assert!(token.len() >= 16);
        let notice = options.token_notice(&token);
        assert!(notice.contains(&token), "{notice}");
        let logged = log_notice(&notice, &token);
        assert!(!logged.contains(&token) && logged.contains("token"), "{logged}");
        assert_eq!(log_notice("the token is ABLECRAFT_CONTROL_TOKEN's", &token), "the token is ABLECRAFT_CONTROL_TOKEN's");
        let start = include_str!("control.rs").split("pub fn start(").nth(1).unwrap().split("\n}").next().unwrap();
        let logs: Vec<&str> = start.lines().filter(|l| l.contains("log::") && (l.contains("token") || l.contains("notice") || l.contains("logged"))).map(str::trim).collect();
        assert_eq!(logs, ["log::warn!(\"ablecraft: control token: {e}\");", "log::info!(\"ablecraft: {logged}\");"]);
    }

    /// Pictures are written only inside AbleCraft's Automation folder.
    #[test]
    fn pictures_stay_in_the_automation_folder() {
        for bad in ["../x.png", "/tmp/x.png", "C:\\x.png", "a/../../x.png"] {
            assert!(write_shot(bad, b"").is_err(), "{bad} must be refused");
        }
    }

    /// The command list holds every catalogued command, with its keys.
    #[test]
    fn the_command_list_is_the_catalog() {
        let list = commands();
        let arr = list.as_array().unwrap();
        assert_eq!(arr.len(), crate::commands::COMMANDS.len());
        assert!(arr.iter().any(|c| c["id"] == "file.save" && c["keys"] != ""));
    }
}
