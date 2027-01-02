//! AbleCraft: a clip and timeline based music workstation in pure Rust.
// (a window program on Windows: as a console program Windows opened a command window beside
// it on every start from the Start menu or a Set - #800; `attach_parent_console` lets the
// command-line options still print in the terminal they are run from)
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#![allow(deprecated)]
// (the sound code steps through channels and samples by index, reading and writing several
// buffers in step - `io[c][i]` beside a state per channel; that is the clearest form for it,
// and rewriting its loops as iterators would risk the sound the golden tests check for no
// gain. Every other clippy lint stays on.)
#![allow(clippy::needless_range_loop)]

/// AbleCraft's version: major.minor from Cargo.toml, then the number of commits, so every new
/// commit on main is a higher version (worked out by build.rs; `tools/version.sh` gives the
/// packaging scripts the same).
pub const VERSION: &str = env!("ABLECRAFT_VERSION");

/// The licences and credits of everything borrowed, gathered by build.rs: every download holds
/// them, the single .exe too (`--licences`, and About > Licences - #1189).
pub const LICENCES: &str = include_str!(concat!(env!("OUT_DIR"), "/licences.txt"));

/// The build script's own functions, for its tests.
#[cfg(test)]
#[allow(dead_code)]
#[path = "../build.rs"]
mod build_script;

mod actions;
mod als;
mod app;
mod arrange;
mod browser;
mod clippanel;
mod controlbar;
mod detail;
mod devview;
mod dialogs;
mod fx;
mod grain;
mod help;
mod fx2;
mod dsp_common;
// AbleCraft's devices on craft-libs' effects (craft-audio-dsp)
mod craftfx;
mod fx3;
mod fx4;
mod fx5;
mod convo;
mod cycleblend;
mod mp3enc;
mod netsync;
mod convert;
mod icons;
mod inst;
mod kitview;
mod library;
mod menus;
mod midi_in;
mod midi_out;
mod multisamp;
mod mpe;
mod rackview;
mod ride;
mod prefs;
mod engine;
mod model;
mod plugins;
mod session;
mod glkeep;
mod plugkeys;
mod drumbusview;
mod editops;
mod midifile;
mod missing;
mod selkeep;
mod sfz;
mod sf2;
mod bench;
mod demo;
mod desktop;
mod demo_song3;
mod docs;
mod manual_pdf;
mod drumsamp;
mod follow;
mod oversample;
mod par;
mod stemrun;
mod stems;
mod surface;
mod theme;
mod transform;
mod widgets;
#[cfg(test)]
mod testui;
mod zoneview;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod fx_sweep;
mod fft;
mod files;
mod craftui;
mod craftdrag;
mod craftmeter;
mod craftpress;
mod commands;
mod console;
mod command_run;
mod menubar;
mod filedlg;
mod craftdlg;
mod control;
mod places;
mod stress;
mod mcp;
mod mcp_live;
mod script;
mod scripteditor;
mod scriptview;
mod device_about;
mod device_modes;
mod grainview;
mod single;
#[cfg(test)]
mod codec_tests;
#[cfg(test)]
mod effect_tests;
#[cfg(test)]
mod alloc_count;
#[cfg(test)]
mod test_dir;

use std::path::PathBuf;

/// The log: `log::` records go to standard error and to `logs/ablecraft.log` in AbleCraft's
/// folder (the two runs before kept as `.1` and `.2`), and a panic is written to a crash log
/// there too (craft-libs' `craft_platform::logs`). A run started from the desktop menu has no
/// terminal, so without the file its warnings were lost.
fn start_logging() {
    // (every line also goes to View > Console; log files only when Settings keep them)
    console::install(prefs::Prefs::load().keep_log_files);
    craft_platform::logs::crash::install("AbleCraft", crate::VERSION, Some(console::log_dir()));
}

/// Whether a launch in `mode` starts the file log at once: the long runs do. The window starts
/// it only once it knows it opens one (not when it hands its Sets to the running copy), and
/// --mcp only when it serves on its own (not as a bridge) - both turned the logs over, pushing
/// the running window's log out (#688); a --version or --export run never does.
fn logs_from_the_start(mode: &Mode) -> bool {
    !matches!(mode, Mode::Help | Mode::Version | Mode::Licences | Mode::McpStdio | Mode::Export(_) | Mode::Docs(_) | Mode::Window | Mode::Mcp(_))
}

/// What one launch asks for (`parse_args`): a mode, and the options the window uses.
#[derive(Debug, Default, PartialEq)]
struct Cli {
    mode: Mode,
    screenshot: Option<PathBuf>,
    /// Every Set named (the first opens; a running AbleCraft is handed all of them)
    sets: Vec<PathBuf>,
    arrange: bool,
    demo3: bool,
    control: Option<u16>,
    /// `--loop`: export only the loop (the whole arrangement otherwise)
    loop_only: bool,
    /// `--skip-missing`: export although samples or plug-ins of the Set aren't here
    skip_missing: bool,
}

#[derive(Debug, Default, PartialEq)]
enum Mode {
    #[default]
    Window,
    Export(String),
    Docs(String),
    McpStdio,
    Mcp(Option<String>),
    MakeDemo3(String),
    MakeDemo(String),
    Stress(Option<String>),
    Profile(Option<String>),
    Bench(Option<String>),
    Help,
    Version,
    Licences,
}

const USAGE: &str = "ablecraft [SET.ablecraft ...] [--arrangement] [--screenshot OUT.png] [--control PORT] [--demo3] [--export [OUT.wav|.aiff|.flac|.m4a|.ogg|.mp3] [--loop] [--skip-missing]] [--bench [REPORT.md]] [--profile [REPORT.md]] [--docs [DIR]] [--make-demo [DIR]] [--make-demo3 [DIR]] [--stress [REPORT.md]] [--mcp [FOLDER]] [--mcp-stdio] [--version] [--licences] [--help]";

/// Reads every argument before anything is done (so a Set named after `--export` is the one
/// exported). An option's value is the next argument unless that is another option; a value
/// that is required and missing, or an unknown option, is an error (the usage follows). A Set's
/// name is kept as the system gives it: one that isn't valid text (an old disk's `caf\xe9`)
/// opens like any other - reading the line as text ended AbleCraft before it began (#1303).
/// Options and their values are text.
fn parse_args<A: Into<std::ffi::OsString>>(args: impl IntoIterator<Item = A>) -> Result<Cli, String> {
    use std::ffi::OsString;
    let mut cli = Cli::default();
    let mut it = args.into_iter().map(Into::into).peekable();
    let dash = |a: &OsString| a.as_encoded_bytes().starts_with(b"-") && a != "-";
    // (the next argument as this option's value, unless it is another option)
    let value = |it: &mut std::iter::Peekable<_>| -> Result<Option<String>, String> {
        let v: Option<OsString> = it.next_if(|v| !dash(v));
        v.map(|v| v.into_string().map_err(|v| format!("{} isn't valid text: give another name here", v.display()))).transpose()
    };
    let mode = |m: Mode, cli: &mut Cli| -> Result<(), String> {
        if cli.mode != Mode::Window {
            return Err("give one of --export, --docs, --mcp, --mcp-stdio, --make-demo, --make-demo3, --stress, --profile, --bench, --help, --version, --licences at a time".into());
        }
        cli.mode = m;
        Ok(())
    };
    while let Some(a) = it.next() {
        let Some(text) = a.to_str() else {
            if dash(&a) {
                return Err(format!("unknown option {}", a.display()));
            }
            cli.sets.push(PathBuf::from(a));
            continue;
        };
        match text {
            "--screenshot" => cli.screenshot = Some(value(&mut it)?.map(PathBuf::from).ok_or("--screenshot needs a file name")?),
            "--arrangement" => cli.arrange = true,
            // the control channel's port (src/control.rs): 0 picks a free one
            "--control" => cli.control = Some(value(&mut it)?.and_then(|p| p.trim().parse::<u16>().ok()).ok_or("--control needs a port number (0 picks a free one)")?),
            "--demo3" => cli.demo3 = true,
            "--loop" => cli.loop_only = true,
            "--skip-missing" => cli.skip_missing = true,
            "--export" => mode(Mode::Export(value(&mut it)?.unwrap_or_else(|| "export.wav".into())), &mut cli)?,
            "--docs" => mode(Mode::Docs(value(&mut it)?.unwrap_or_else(|| "docs".into())), &mut cli)?,
            "--mcp-stdio" => mode(Mode::McpStdio, &mut cli)?,
            "--mcp" => mode(Mode::Mcp(value(&mut it)?), &mut cli)?,
            "--make-demo3" => mode(Mode::MakeDemo3(value(&mut it)?.unwrap_or_else(|| "demo".into())), &mut cli)?,
            "--make-demo" => mode(Mode::MakeDemo(value(&mut it)?.unwrap_or_else(|| "demo".into())), &mut cli)?,
            "--stress" => mode(Mode::Stress(report_name("--stress", value(&mut it)?)?), &mut cli)?,
            "--profile" => mode(Mode::Profile(report_name("--profile", value(&mut it)?)?), &mut cli)?,
            "--bench" => mode(Mode::Bench(report_name("--bench", value(&mut it)?)?), &mut cli)?,
            "--help" | "-h" => mode(Mode::Help, &mut cli)?,
            "--version" | "-V" => mode(Mode::Version, &mut cli)?,
            "--licences" | "--licenses" => mode(Mode::Licences, &mut cli)?,
            // (older macOS adds a process serial number to a Finder launch)
            s if s.starts_with("-psn_") => {}
            s if s.starts_with('-') && s != "-" => return Err(format!("unknown option {s}")),
            s => cli.sets.push(PathBuf::from(s)),
        }
    }
    options_fit(&cli)?;
    Ok(cli)
}

/// Options the chosen mode wouldn't use are refused, not passed over without a word (#555):
/// --loop, --skip-missing and --demo3 go with --export, which exports one Set (or the demo); --screenshot,
/// --control and --arrangement go with the window; Sets with the window or --export.
fn options_fit(cli: &Cli) -> Result<(), String> {
    let window = cli.mode == Mode::Window;
    let export = matches!(cli.mode, Mode::Export(_));
    if matches!(cli.mode, Mode::Help | Mode::Version) {
        return Ok(());
    }
    if !export && cli.loop_only {
        return Err("--loop goes with --export".into());
    }
    if !export && cli.skip_missing {
        return Err("--skip-missing goes with --export".into());
    }
    if !export && cli.demo3 {
        return Err("--demo3 goes with --export".into());
    }
    if export && cli.demo3 && !cli.sets.is_empty() {
        return Err("--export takes a Set or --demo3, not both".into());
    }
    if export && cli.sets.len() > 1 {
        return Err("--export exports one Set at a time".into());
    }
    if !window {
        for (on, name) in [(cli.screenshot.is_some(), "--screenshot"), (cli.control.is_some(), "--control"), (cli.arrange, "--arrangement")] {
            if on {
                return Err(format!("{name} goes with the window, not with another mode"));
            }
        }
        if !export && !cli.sets.is_empty() {
            return Err(format!("a Set ({}) can't be named with this mode", cli.sets[0].display()));
        }
    }
    Ok(())
}

/// A report's file name for `--stress`, `--profile` or `--bench`: it must end in `.md` or `.txt`.
/// The name is the argument after the option, so `--profile "My Song.ablecraft"` wrote the
/// report over the Set (#687); anything else is refused before a file is touched.
fn report_name(option: &str, v: Option<String>) -> Result<Option<String>, String> {
    match v {
        None => Ok(None),
        Some(name) => {
            let lower = name.to_lowercase();
            if lower.ends_with(".md") || lower.ends_with(".txt") {
                Ok(Some(name))
            } else {
                Err(format!("{option} writes its report to a .md or .txt file, not {name}"))
            }
        }
    }
}

/// The report of a long measuring run, shown on `screen` and written to the file `out` when one is
/// named: the file first, as the screen may be a pipe closed early (`--bench r.md | head`), which lost
/// it after minutes of measuring (#1653). False when it couldn't be written.
fn give_report(out: &Option<String>, report: &str, screen: &mut dyn std::io::Write) -> bool {
    let written = out.as_ref().map(|out| (out, std::fs::write(out, report)));
    let _ = writeln!(screen, "{report}");
    match written {
        Some((out, Err(e))) => {
            complain(format_args!("couldn't write {out}: {e}"));
            false
        }
        Some((out, Ok(()))) => {
            let _ = writeln!(screen, "written to {out}");
            true
        }
        None => true,
    }
}

/// A line on the output; one that is closed (`--help | head -1`) is no error, where `println!` ends
/// the program (#1653).
fn say(line: impl std::fmt::Display) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{line}");
}

/// A line on the error output; one that is closed (`2>&1 | head -1`) is no error: `eprintln!` ends the
/// program there, with its own exit code in place of this one's (#1824).
pub(crate) fn complain(line: impl std::fmt::Display) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{line}");
}

/// `--export OUT`: renders the Set named (wherever it stands on the line), else a demo, and says what
/// was written. A Set that won't open is an error - never the demo exported in its place - and so is
/// one whose samples or plug-ins aren't here, each named, unless `--skip-missing` goes on without
/// them: the file came out with those tracks silent, and the exit code said all was well (#1396).
fn export_set(cli: &Cli, out: &str) -> Result<String, String> {
    let failed = |e: String| format!("export failed: {e}");
    let format = export_format(out).map_err(failed)?;
    let song = match cli.sets.first() {
        // (a Live Set too, as in the window - #1566)
        Some(p) => match app::load_opened(p).map_err(failed)? {
            app::Opened::Set(s, _) => s,
            app::Opened::Live(s, notes) => {
                let left = notes.left_out();
                if !left.is_empty() {
                    complain(format_args!("{}{left}", p.display()));
                }
                s
            }
        },
        None if cli.demo3 => demo_song3::song(),
        None => model::demo_song(),
    };
    // (asked only for what plays in it)
    let mix = missing::in_mix(&song, cli.loop_only.then_some((song.loop_start, song.loop_start + song.loop_len)));
    // (no plug-in scan saved yet: it is made first, and waited for)
    if model::has_hosted(&mix) && !plugins::wait_for_list(PLUGIN_SCAN_MOST) {
        return Err(failed("the first plug-in scan didn't end; start AbleCraft once to see which plug-in holds it up".into()));
    }
    let samples = missing::samples_missing(&mix).into_iter().map(|s| format!("sample not found: {s}"));
    let gone: Vec<String> = samples.chain(missing::plugins_not_installed(&mix).into_iter().map(|p| format!("plug-in not installed: {p}"))).collect();
    if !gone.is_empty() {
        let list = gone.join("\n");
        if !cli.skip_missing {
            return Err(failed(format!("the Set uses what isn't here (--skip-missing exports without it)\n{list}")));
        }
        complain(format_args!("exporting without:\n{list}"));
    }
    // (the whole arrangement unless --loop asks for the loop)
    let range = if cli.loop_only { engine::ExportRange::Loop } else { engine::ExportRange::Whole };
    let mut made = engine::export_with(&song, out, &engine::ExportOpts { sr: 44_100, range, format, ..Default::default() }).map_err(failed)?;
    if cli.skip_missing {
        // (what is left out is said, and no failure)
        for s in std::mem::take(&mut made.silent) {
            complain(format_args!("{s}"));
        }
    }
    made_whole(&made, format!("exported {:.1} s ({}) to {out} ({})", made.secs, if cli.loop_only { "the loop" } else { "the whole arrangement" }, format.label()))
}

/// How long `--export` waits for the first plug-in scan.
const PLUGIN_SCAN_MOST: std::time::Duration = std::time::Duration::from_secs(600);

/// `said` of the export `made`; an error when a device crashed in it, gave broken sound or couldn't be
/// made: the file is there, with its part missing, and exit code 0 passed it on as whole (#1487, #1564).
fn made_whole(made: &engine::Exported, said: String) -> Result<String, String> {
    if made.trouble.is_empty() && made.silent.is_empty() { Ok(said) } else { Err(made.say(&said)) }
}

/// `--make-demo3 DIR`: `song` (the 3-minute demo) as a Set file and a rendered AAC (M4A) file.
fn write_demo3(dir: &str, song: &model::Song) -> Result<String, String> {
    let dir = PathBuf::from(dir);
    let set = dir.join("AbleCraft 3-Minute Demo.ablecraft");
    let audio = dir.join("AbleCraft 3-Minute Demo.m4a");
    let _ = std::fs::create_dir_all(&dir);
    let failed = |e: String| format!("couldn't write the demo: {e}");
    serde_json::to_string(song).map_err(|e| e.to_string()).and_then(|t| files::write_atomic(&set, t)).map_err(failed)?;
    let opts = engine::ExportOpts { sr: 48_000, format: engine::ExportFormat::Aac, kbps: 256, tail_secs: 0.0, ..Default::default() };
    let made = engine::export_with(song, &audio.to_string_lossy(), &opts).map_err(failed)?;
    made_whole(&made, format!("wrote {} and {} ({:.1} s, peak {:.1} dB)", set.display(), audio.display(), made.secs, made.peak))
}

/// The window's App with the first of `sets` open. The others are said - in the window and on the
/// terminal - whichever way this launch came to open a window: only a picture's said so (#1397).
fn window_app(cc: &eframe::CreationContext, screenshot: Option<PathBuf>, sets: &[PathBuf], arrange: bool) -> app::App {
    let shot = screenshot.is_some();
    let mut a = app::App::new(cc, screenshot, sets.first().cloned(), arrange);
    if let Some(more) = app::sets_left_out(sets) {
        complain(format_args!("ablecraft: {more}"));
        log::warn!("{more}");
        if !shot {
            a.notify(&format!("{}. {more}", a.status));
        }
    }
    a
}

/// The export's file format from its name: .m4a/.aac is AAC, .aif/.aiff AIFF, and the keys
/// the export dialog knows; anything else is refused (not written as WAV under another name).
fn export_format(out: &str) -> Result<engine::ExportFormat, String> {
    let ext = std::path::Path::new(out).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "m4a" | "aac" => Ok(engine::ExportFormat::Aac),
        "aif" => Ok(engine::ExportFormat::Aiff),
        e => engine::ExportFormat::from_key(e).ok_or_else(|| format!("{out}: give a name ending in .wav, .aiff, .flac, .m4a, .ogg or .mp3")),
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn AttachConsole(process: u32) -> i32;
    fn CreateMutexW(security: *const std::ffi::c_void, owned: i32, name: *const u16) -> *mut std::ffi::c_void;
    fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
    fn SetStdHandle(which: u32, to: *mut std::ffi::c_void) -> i32;
}

/// On Windows, a window program started from a terminal writes to that terminal: it attaches
/// to its parent's console - unless its output and its errors both go somewhere already (a pipe, as
/// an assistant's `--mcp` has, or a file). What goes somewhere keeps going there: with only `> FILE`
/// errors were shown nowhere, and `2> FILE` left the file empty (#1662). Elsewhere output goes
/// there already.
fn attach_parent_console() {
    #[cfg(windows)]
    {
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        // (standard input, output and errors)
        const HANDLES: [u32; 3] = [-10i32 as u32, -11i32 as u32, -12i32 as u32];
        // SAFETY: plain calls with no preconditions; AttachConsole fails harmlessly when the
        // parent has no console, and the handles set are the ones this process was given
        unsafe {
            let given = HANDLES.map(|k| (k, GetStdHandle(k))).map(|(k, h)| (k, h, !h.is_null() && h as isize != -1));
            if !given[1].2 || !given[2].2 {
                AttachConsole(ATTACH_PARENT_PROCESS);
                for (k, h, _) in given.into_iter().filter(|g| g.2) {
                    SetStdHandle(k, h);
                }
            }
        }
    }
}

/// The names every running AbleCraft holds on Windows, for the uninstaller to see that one runs
/// (`RunningMutexes` in tools/ablecraft-setup.iss): in this session, and in any other one.
#[cfg(any(windows, test))]
const RUNNING_MUTEXES: [&str; 2] = ["AbleCraft-running", "Global\\AbleCraft-running"];

/// Shows the uninstaller that AbleCraft runs, until this process ends (#1188).
fn mark_running() {
    #[cfg(windows)]
    for name in RUNNING_MUTEXES {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: a name ending in 0 that lives through the call; the handle is kept open on
        // purpose (the system closes it with the process), and one that couldn't be made is fine
        unsafe {
            let _ = CreateMutexW(std::ptr::null(), 0, wide.as_ptr());
        }
    }
}

fn main() -> eframe::Result<()> {
    mark_running();
    // (the computer's cores looked up once, before any audio runs - #822)
    engine::perf::init();
    attach_parent_console();
    let cli = match parse_args(std::env::args_os().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            complain(format_args!("ablecraft: {e}"));
            complain(USAGE);
            std::process::exit(2);
        }
    };
    if logs_from_the_start(&cli.mode) {
        start_logging();
    }
    if let Some(p) = cli.control {
        let _ = control::PORT_FLAG.set(p);
    }
    let fail = |msg: String| -> ! {
        complain(format_args!("{msg}"));
        plugins::finish(1);
        std::process::exit(1);
    };
    match &cli.mode {
        // (on Linux: the .ablecraft file type and the menu entry, when they aren't set up yet)
        Mode::Window => desktop::register_in_background(),
        Mode::Help => {
            say(format_args!("AbleCraft {}", app::version_text()));
            say(USAGE);
            return Ok(());
        }
        Mode::Version => {
            say(format_args!("AbleCraft {}", app::version_text()));
            return Ok(());
        }
        // (a pipe closed early - `--licences | head` - is no error)
        Mode::Licences => {
            let _ = std::io::Write::write_all(&mut std::io::stdout(), LICENCES.as_bytes());
            return Ok(());
        }
        // a bridge for assistants that start a program: stdin/stdout to the running AbleCraft's
        // MCP server (Settings > MCP; src/mcp_live.rs)
        Mode::McpStdio => std::process::exit(mcp_live::stdio_bridge()),
        // an MCP server for AI assistants on stdin/stdout (src/mcp.rs); files go in FOLDER
        Mode::Mcp(folder) => {
            // with AbleCraft open and MCP on (Settings > MCP), the assistant works live on
            // the open project; otherwise on a Set of its own
            if folder.is_none() && mcp_live::app_is_listening() {
                std::process::exit(mcp_live::stdio_bridge());
            }
            // (the file log only for a server of its own: a bridge turned the logs over - #688)
            start_logging();
            let dir = folder.as_ref().map(PathBuf::from).unwrap_or_else(|| prefs::app_dir().join("MCP"));
            if let Err(e) = mcp::serve(dir) {
                log::error!("the MCP server stopped: {e}");
                // (a server that could not start or broke off is an error to the assistant)
                fail(format!("the MCP server stopped: {e}"));
            }
            plugins::finish(0);
            return Ok(());
        }
        Mode::Export(out) => {
            match export_set(&cli, out) {
                Ok(said) => say(said),
                Err(e) => fail(e),
            }
            plugins::finish(0);
            return Ok(());
        }
        // the manual's Device Reference, written from the devices (see src/docs.rs)
        Mode::Docs(dir) => {
            match docs::write_reference(std::path::Path::new(dir)) {
                Ok(p) => say(format_args!("wrote {}", p.display())),
                Err(e) => fail(format!("couldn't write the reference: {e}")),
            }
            // (and the whole manual as a PDF beside it)
            let pdf = std::path::Path::new(dir).join("AbleCraft-Manual.pdf");
            match manual_pdf::write_manual(&pdf) {
                Ok(()) => say(format_args!("wrote {}", pdf.display())),
                Err(e) => fail(format!("couldn't write the manual PDF: {e}")),
            }
            return Ok(());
        }
        // the 3-minute demo song as a Set file and a rendered AAC (M4A) file in DIR
        Mode::MakeDemo3(dir) => {
            match write_demo3(dir, &demo_song3::song()) {
                Ok(said) => say(said),
                Err(e) => fail(e),
            }
            plugins::finish(0);
            return Ok(());
        }
        // the Feature Showcase as a Set file (see src/demo.rs)
        Mode::MakeDemo(dir) => {
            match demo::write_showcase(std::path::Path::new(dir)) {
                Ok(p) => say(format_args!("wrote {}", p.display())),
                Err(e) => fail(format!("couldn't write the showcase: {e}")),
            }
            plugins::finish(0);
            return Ok(());
        }
        // the stress test (see src/stress.rs): a problem found, or a report not written, is a
        // failure (exit code 1)
        Mode::Stress(out) => {
            let report = stress::run();
            let written = give_report(out, &report, &mut std::io::stdout());
            let code = if report.contains("**Problem:**") || !written { 1 } else { 0 };
            plugins::finish(code);
            std::process::exit(code);
        }
        // every device's own cost (see src/bench.rs)
        Mode::Profile(out) => {
            let report = bench::device_profile(std::env::var("ABLECRAFT_PROFILE_ONLY").ok().as_deref());
            let code = if give_report(out, &report, &mut std::io::stdout()) { 0 } else { 1 };
            plugins::finish(code);
            std::process::exit(code);
        }
        // the engine's before / after numbers (see src/bench.rs)
        Mode::Bench(out) => {
            // (ABLECRAFT_BENCH_UI: the interface part alone, for quick rounds of measuring)
            let report = if std::env::var_os("ABLECRAFT_BENCH_UI").is_some() { bench::ui_frames() } else { bench::run() + &bench::ui_frames() };
            let code = if give_report(out, &report, &mut std::io::stdout()) { 0 } else { 1 };
            plugins::finish(code);
            std::process::exit(code);
        }
    }
    let Cli { screenshot, sets, arrange: view_arrange, .. } = cli;

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("AbleCraft")
        // the app's id: Linux desktops match the window to `ablecraft.desktop` (and its icon)
        // by it, and X11 names the window's class after it
        .with_app_id("ablecraft")
        .with_inner_size([1440.0, 880.0])
        .with_min_inner_size([900.0, 560.0])
        // AbleCraft draws its own dark title bar, like the original
        .with_decorations(false);
    // AbleCraft's own icon (a clip launcher grid), for the taskbar, the window switcher and
    // the title bar where the system shows one
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    // one AbleCraft at a time (src/single.rs): with one already running, this launch hands it
    // every Set named and ends (pictures, ABLECRAFT_MULTI=1, and a launch asking for a control
    // port or a view - a script's, which the running copy couldn't honour - start a copy of
    // their own)
    let scripted = control::PORT_FLAG.get().is_some() || view_arrange;
    // (the window's file log starts once this launch opens a window: one that only hands its
    // Sets to the running copy turned the logs over, pushing that window's log out - #688)
    let mut logging = false;
    if screenshot.is_none() && std::env::var_os("ABLECRAFT_MULTI").is_none() {
        // (a script's launch never hands over - it runs beside a running copy - but with none
        // running it is the copy later launches hand their Sets to)
        match if scripted { single::claim_or_run_beside() } else { single::claim(&sets) } {
            single::Start::Handed => return Ok(()),
            single::Start::Beside => {
                start_logging();
                logging = true;
                log::info!("another AbleCraft runs: this launch runs beside it");
            }
            single::Start::First(intake) => {
                start_logging();
                logging = true;
                single::keep(intake);
            }
        }
    }
    if !logging {
        start_logging();
    }
    // (macOS: a Set double-clicked in Finder, opened with AbleCraft or dropped on its Dock icon
    // arrives as an Apple event, not on the command line - caught from before the window opens,
    // the launch's own event too - #428; into this window's intake on every path that opens
    // one: a copy beside another, or with ABLECRAFT_MULTI, had none and dropped it - #700)
    // (kept until the window closes: the Apple-event handlers stay registered while it lives)
    #[cfg(target_os = "macos")]
    let _apple_events = craft_platform::open::apple_events::install(single::own_intake());
    if screenshot.is_some() {
        // match the reference window so pictures compare like for like
        viewport = viewport.with_inner_size([2558.0, 1378.0]).with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    // Settings > Display & Input > Graphics: OpenGL, or DirectX / Vulkan / Metal through wgpu
    // (both draw on the graphics card; pictures for checks always use OpenGL)
    // (ABLECRAFT_GRAPHICS=wgpu or =opengl picks one for a run, pictures included)
    // (the names in any case; an unknown one is said and the setting decides)
    let by_setting = || screenshot.is_none() && prefs::Prefs::load().graphics == 1;
    let env = std::env::var("ABLECRAFT_GRAPHICS").ok();
    let (wgpu, known) = graphics_choice(env.as_deref(), by_setting);
    if !known {
        complain(format_args!("ablecraft: ABLECRAFT_GRAPHICS={} is not known (wgpu, directx, vulkan, metal or opengl): the Graphics setting decides", env.as_deref().unwrap_or("").trim()));
    }
    let renderer = if wgpu { eframe::Renderer::Wgpu } else { eframe::Renderer::Glow };
    let shots = screenshot.is_some();
    let shot_saved = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saved = shot_saved.clone();
    #[allow(unused_mut)]
    // (Ctrl+C, Ctrl+X and Ctrl+V come in as keys, so they reach AbleCraft's Copy, Cut and Paste;
    // the window's default turned them into text-clipboard events that never got there. Text
    // fields get them back as such from handle_keys.)
    let mut options = eframe::NativeOptions { viewport, renderer, clipboard_shortcuts: false, ..Default::default() };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    let result = eframe::run_native(
        "AbleCraft",
        options,
        Box::new(move |cc| {
            let mut app = window_app(cc, screenshot, &sets, view_arrange);
            app.shot_saved = saved;
            Ok(Box::new(app))
        }),
    );
    // DirectX / Vulkan / Metal couldn't start (a virtual machine, Remote Desktop, an old card):
    // the Graphics setting goes back to OpenGL, so the next start opens - else every start would
    // fail the same way, with no window. Only for the renderer's own start-up error, and only
    // when the setting chose it (another window error leaves the person's choice alone)
    if let Err(e) = &result {
        complain(format_args!("AbleCraft couldn't open its window: {e}"));
        if reset_graphics(env.is_some(), known, wgpu, shots, matches!(e, eframe::Error::Wgpu(_))) {
            let mut p = prefs::Prefs::load();
            if p.graphics == 1 {
                p.graphics = 0;
                p.save();
                complain(format_args!("Graphics set back to OpenGL: start AbleCraft again"));
            }
        }
    }
    // following the borrowed AudioCraft pattern: every plug-in instance was dropped with the app;
    // release the VST3 factories and run each module's exit on the main thread, and when a
    // plug-in binary was ever loaded, end the process without running the plug-ins' DLL detach
    // code (some deadlock there) - logged first, and with code 1 when the window failed
    if let Err(e) = &result {
        log::error!("AbleCraft couldn't open its window: {e}");
    }
    // (a picture asked for and not written is a failure too, as an export is: a script went on as if
    // it were there - #1654)
    let no_picture = shots && result.is_ok() && !shot_saved.load(std::sync::atomic::Ordering::SeqCst);
    if no_picture {
        complain(format_args!("ablecraft: no picture was saved"));
    }
    let code = i32::from(result.is_err() || no_picture);
    plugins::finish(code);
    if no_picture {
        std::process::exit(code);
    }
    result
}

/// The renderer ABLECRAFT_GRAPHICS asks for (its name in any case), else the Graphics setting
/// (`setting`: whether it chose DirectX / Vulkan / Metal); and whether the value was known.
fn graphics_choice(env: Option<&str>, setting: impl Fn() -> bool) -> (bool, bool) {
    match env.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("wgpu" | "directx" | "dx12" | "vulkan" | "metal") => (true, true),
        Some("opengl" | "gl" | "glow") => (false, true),
        Some(_) => (setting(), false),
        None => (setting(), true),
    }
}

/// Whether a window that failed to open puts the Graphics setting back to OpenGL: only when
/// the setting chose DirectX / Vulkan / Metal (no ABLECRAFT_GRAPHICS, or one not known, which
/// leaves the choice to the setting - #482), not for a screenshot run, and only for the
/// renderer's own start-up error (#86, #229) - else every start fails the same way (#553).
fn reset_graphics(env_set: bool, known: bool, wgpu: bool, shots: bool, err_is_wgpu: bool) -> bool {
    let by_setting = wgpu && (!env_set || !known);
    by_setting && !shots && err_is_wgpu
}

/// The app icon, built into the program (assets/icon/ablecraft-256.png).
fn app_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory_with_format(include_bytes!("../assets/icon/ablecraft-256.png"), image::ImageFormat::Png).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

#[cfg(test)]
mod icon_tests {
    #[test]
    fn the_app_icon_is_built_in_and_square() {
        let icon = super::app_icon().expect("icon decodes");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        // the corners are see-through (a rounded tile), the middle isn't
        assert_eq!(icon.rgba[3], 0);
        let mid = ((128 * 256) + 128) * 4;
        assert_eq!(icon.rgba[mid + 3], 255);
    }
}

#[cfg(test)]
mod packaging_tests {
    use super::*;
    use crate::test_dir::repo_text;

    /// The routine `head` ("function X", "procedure X") of the Windows setup script, up to its end.
    fn routine<'a>(iss: &'a str, head: &str) -> &'a str {
        iss.split(head).nth(1).and_then(|s| s.split("\nend;").next()).unwrap_or_else(|| panic!("the setup has no {head}"))
    }

    /// The repo packer copies only what `build-files.txt` lists; a checkout of that must build.
    /// Every file and folder the build reads has to be on the list (the person's GitHub copy
    /// once lacked `docs/`, which the manual is built from, and didn't build).
    #[test]
    fn the_packing_list_holds_everything_the_build_reads() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // (a packed copy may leave the list itself out: nothing to check then)
        let Some(list) = repo_text("build-files.txt") else { return };
        let listed: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!')).map(|l| l.trim_end_matches('/')).collect();
        let covered = |path: &str| listed.iter().any(|l| path == *l || path.starts_with(&format!("{l}/")));
        for needed in ["Cargo.toml", "Cargo.lock", ".cargo/config.toml", "build.rs", "src", "vendor/crates", "vendor/soundcraft-dsp", "vendor/soundcraft-clap-host", "vendor/soundcraft-vst3-host", "BUILDING.md", "build-linux.sh"] {
            assert!(covered(needed), "build-files.txt leaves out {needed}");
        }
        // every file the code builds in (include_str! / include_bytes!, the manual's chapters)
        let mut checked = 0;
        for dir in ["src", "vendor/soundcraft-dsp/src", "vendor/soundcraft-clap-host/src", "vendor/soundcraft-vst3-host/src"] {
            let mut stack = vec![root.join(dir)];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                        continue;
                    }
                    if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                        continue;
                    }
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    let mut refs: Vec<std::path::PathBuf> = vec![];
                    for key in ["include_str!(\"", "include_bytes!(\""] {
                        for part in text.split(key).skip(1) {
                            if let Some(rel) = part.split('"').next() {
                                refs.push(p.parent().unwrap().join(rel));
                            }
                        }
                    }
                    for part in text.split("chapter!(\"").skip(1) {
                        if let Some(file) = part.split('"').nth(2) {
                            refs.push(p.parent().unwrap().join("../docs").join(file));
                        }
                    }
                    for r in refs {
                        let Ok(abs) = r.canonicalize() else { panic!("{} builds in {}, which is missing", p.display(), r.display()) };
                        let rel = abs.strip_prefix(root.canonicalize().unwrap()).unwrap().to_string_lossy().replace('\\', "/");
                        assert!(covered(&rel), "{rel} is built in but build-files.txt leaves it out");
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 20, "only {checked} built-in files found");
    }

    /// Removing the settings at uninstall (Windows) keeps the folders in AbleCraft's own folder
    /// that hold recordings, renders and sounds a Set saved elsewhere may use, and doesn't
    /// delete the whole folder: a take recorded before its Set had a file went with it (#690).
    #[test]
    fn uninstall_keeps_the_audio_sets_may_use() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let iss = repo_text("tools/ablecraft-setup.iss").expect("the setup script");
        let mut src = String::new();
        for f in std::fs::read_dir(root.join("src")).unwrap().flatten() {
            if f.path().extension().is_some_and(|x| x == "rs") {
                src.push_str(&std::fs::read_to_string(f.path()).unwrap_or_default());
            }
        }
        let kept = |name: &str| iss.contains(&format!("CompareText(Name, '{name}') = 0"));
        // (and what the person made: their scripts, the one still being written, their default
        // Set - #1184, #1305)
        for name in ["Recorded", "Frozen", "Bounced", "Sliced", "Consolidated", "Separated", "SoundFonts", "Showcase", "Core Library", "MCP", "Scripts", "script-draft.luau", "Default.ablecraft"] {
            // (directly, or through `App::render_dir`, which writes `app_dir().join(sub)`)
            let written = src.contains(&format!("app_dir().join(\"{name}\")")) || src.contains(&format!("render_dir(\"{name}\")"));
            assert!(written, "{name}: no longer a folder AbleCraft writes - update this list");
            assert!(kept(name), "the uninstaller deletes {name}, which Sets may use");
        }
        // (and the settings themselves still go)
        for name in ["Autosave", "User Library", "logs"] {
            assert!(!kept(name), "{name} is kept at uninstall");
        }
        assert!(!iss.contains("DelTree(ExpandConstant('{userappdata}\\AbleCraft')"), "the whole folder is deleted");
    }

    /// The uninstaller sees a running AbleCraft by a name each one holds, and asks for it to be
    /// closed before anything is taken away (#1188).
    #[test]
    fn the_uninstaller_asks_for_a_running_ablecraft_to_be_closed() {
        let iss = repo_text("tools/ablecraft-setup.iss").expect("the setup script");
        assert!(iss.contains(&format!("RunningMutexes = '{}';", RUNNING_MUTEXES.join(","))), "the names the program holds");
        let ask = routine(&iss, "function InitializeUninstall");
        assert!(ask.contains("CheckForMutexes(RunningMutexes)") && ask.contains("MB_OKCANCEL"), "{ask}");
        // (the first thing the program does; its line's own start is looked for, which no test has)
        let main = repo_text("src/main.rs").expect("this file");
        let main = main.split("\nfn main() -> eframe::Result<()> {\n").nth(1).expect("the program's start");
        assert!(main.trim_start().starts_with("mark_running();"), "main holds the names: {}", main.lines().next().unwrap_or(""));
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> *mut std::ffi::c_void;
            }
            mark_running();
            for name in RUNNING_MUTEXES {
                let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
                // SAFETY: a plain query (SYNCHRONIZE) by a name ending in 0
                assert!(!unsafe { OpenMutexW(0x0010_0000, 0, wide.as_ptr()) }.is_null(), "{name} is held");
            }
        }
    }

    /// Installed into another folder than last time, the setup takes the old copy and its
    /// uninstaller away once the new one is in, never the folder it just installed into (#1187).
    #[test]
    fn the_setup_takes_the_old_copy_from_another_folder_away() {
        let iss = repo_text("tools/ablecraft-setup.iss").expect("the setup script");
        let start = routine(&iss, "function InitializeSetup");
        assert!(start.find("'InstallDir', OldDir").expect("the old folder is read") < start.find("Exit;").unwrap(), "in a silent update too: {start}");
        let step = routine(&iss, "procedure CurStepChanged");
        let same = step.find("if not Moved() then\n    Exit;").expect("the same folder is left alone");
        for gone in ["DeleteFile(Old + 'ablecraft.exe')", "DeleteFile(Old + 'ablecraft-cli.exe')", "DeleteFile(OldUninstaller)"] {
            assert!(same < step.find(gone).unwrap_or_else(|| panic!("{gone} is missing")), "{step}");
        }
        // both programs are asked to close first, and each that is still there is named (#1307)
        let close = routine(&iss, "procedure RegisterExtraCloseApplicationsResources");
        let told = step.split("RemoveDir(OldDir);").nth(1).expect("the folder goes last");
        for exe in ["ablecraft.exe", "ablecraft-cli.exe"] {
            assert!(close.contains(&format!("RegisterExtraCloseApplicationsResource(False, AddBackslash(OldDir) + '{exe}');")), "{exe}: {close}");
            assert!(told.contains(&format!("if FileExists(Old + '{exe}') then\n    Left := ")), "{exe}: {told}");
        }
        assert!(told.contains("if (Left <> '') and not WizardSilent() then\n    MsgBox(") && told.contains("+ Left, mbInformation"), "{told}");
        assert!(step.contains("CurStep <> ssPostInstall") && !step.contains("DelTree"), "after the new copy is in, and only AbleCraft's own files: {step}");
    }

    /// Moved to another folder with their boxes unticked, the file type and the desktop shortcut
    /// that opened the old copy open the new one: each entry is written when its task is ticked or
    /// it names the old folder, which is looked up before anything changes (#1308).
    #[test]
    fn what_opened_the_old_copy_opens_the_new_one() {
        let iss = repo_text("tools/ablecraft-setup.iss").expect("the setup script");
        let entries: Vec<&str> = iss.lines().filter(|l| l.contains("Software\\Classes\\") && l.starts_with("Root:")).collect();
        assert_eq!(entries.len(), 4, "the file type's entries: {entries:?}");
        assert!(entries.iter().all(|l| l.ends_with("Check: OpensSets") && !l.contains("Tasks:")), "{entries:?}");
        let shortcut = iss.lines().find(|l| l.starts_with("Name: \"{autodesktop}\\AbleCraft\"")).expect("the shortcut");
        assert!(shortcut.ends_with("Check: WantsShortcut"), "{shortcut}");
        assert!(routine(&iss, "function OpensSets").contains("Result := WizardIsTaskSelected('assoc') or (SetsOpenOld and Moved());"));
        assert!(routine(&iss, "function WantsShortcut").contains("Result := WizardIsTaskSelected('desktopicon') or (ShortcutOpensOld and Moved());"));
        // (in the same folder an unticked box means no, and what the last setup made is taken away: the file
        // type went on as if it were ticked - #1866. Not where nobody saw the boxes, and never another
        // program's file type)
        assert!(routine(&iss, "function Moved").contains("Result := (OldDir <> '') and not SameFolder(OldDir, ExpandConstant('{app}'));"));
        let take = routine(&iss, "procedure TakeUnticked");
        assert!(take.find("if WizardSilent() then\n    Exit;").unwrap() < take.find("RegDelete").unwrap(), "{take}");
        assert!(take.contains("if SetsOpenOld and not OpensSets() then") && take.contains("(Kind = 'AbleCraft.Set') then\n      RegDeleteValue(ModeRoot(), 'Software\\Classes\\.ablecraft', '');") && take.contains("RegDeleteKeyIncludingSubkeys(ModeRoot(), 'Software\\Classes\\AbleCraft.Set');"), "{take}");
        assert!(take.contains("if ShortcutOpensOld and ShortcutWasTicked and not WantsShortcut() then\n    DeleteFile(ExpandConstant('{autodesktop}\\AbleCraft.lnk'));"), "{take}");
        let step = routine(&iss, "procedure CurStepChanged");
        assert!(step.find("TakeUnticked();").unwrap() < step.find("not Moved()").unwrap(), "{step}");
        let find = routine(&iss, "procedure FindWhatOpensOld");
        assert!(find.contains("AddBackslash(OldDir) + 'ablecraft.exe'") && find.contains("ModeRoot(), 'Software\\Classes\\AbleCraft.Set\\shell\\open\\command'") && find.contains("{autodesktop}\\AbleCraft.lnk"), "{find}");
        let start = routine(&iss, "function InitializeSetup");
        let looked = start.find("FindWhatOpensOld();").expect("looked up as the setup starts");
        assert!(start.find("'InstallDir', OldDir").unwrap() < looked && looked < start.find("Exit;").unwrap(), "in a silent update too: {start}");
        // (a shortcut the person copied to the desktop themselves is nobody else's to take away: only one whose
        // task the last setup recorded as ticked goes, and that is read before this setup writes its own - #1916)
        let ticked = start.find("ShortcutWasTicked := RegQueryStringValue(ModeRoot(), UninstallKey, 'Inno Setup: Selected Tasks', ticked)\n    and (Pos(',desktopicon,', ',' + Lowercase(ticked) + ',') > 0);").expect("the last setup's tasks");
        assert!(ticked < start.find("Exit;").unwrap(), "{start}");
        assert_eq!((iss.matches("ShortcutWasTicked :=").count(), iss.matches("{autodesktop}\\AbleCraft.lnk'));").count()), (1, 1), "set and taken away in one place each");
        assert!(iss.contains("\nName: \"desktopicon\";"), "the task by that name");
        let id = iss.lines().find_map(|l| l.strip_prefix("AppId={")).expect("the setup's id");
        assert!(iss.contains(&format!("UninstallKey = 'Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{id}_is1';")), "where Inno Setup records the install {id}");
    }

    /// Every job that builds reads what an earlier run built of vendor/ before it builds, under a
    /// name no other job or system shares, and keeps it at its end; the review's tests only read what
    /// Build's keep. A cache is only ever taken whole, for the same name (#1306).
    #[test]
    fn every_building_job_keeps_what_it_built_of_vendor() {
        let (Some(build), Some(review)) = (repo_text(".github/workflows/build.yml"), repo_text(".github/workflows/review.yml")) else { return };
        let job = |yml: &str, name: &str| {
            let rest = yml.split(&format!("\n  {name}:\n")).nth(1).unwrap_or_else(|| panic!("the job {name}")).to_string();
            rest.lines().take_while(|l| l.is_empty() || l.starts_with("   ")).map(|l| format!("{l}\n")).collect::<String>()
        };
        let reads = "      - uses: ./.github/actions/vendor-cache\n        with:\n          name: ";
        let mut names = vec![];
        for (yml, name, keeps) in [(&build, "macos", true), (&build, "linux", true), (&build, "windows", true), (&build, "tests", true), (&review, "review", true), (&review, "tests", false)] {
            let j = job(yml, name);
            let steps: Vec<&str> = j.split("\n      - ").collect();
            let read = j.find(reads).unwrap_or_else(|| panic!("{name} reads no cache: {j}"));
            assert!(j.find("dtolnay/rust-toolchain").unwrap() < read, "{name}: the Rust its name tells of is in first");
            let builds = ["cargo clippy", "cargo test", "sh build-linux.sh", "sh tools/package-macos.sh", "sh tools/package-windows.sh"];
            assert!(builds.iter().filter_map(|b| j.find(b)).min().expect("it builds") > read, "{name} reads it before it builds");
            names.push(j[read + reads.len()..].lines().next().unwrap().to_string());
            let last = steps.last().unwrap();
            assert_eq!(last.starts_with("uses: ./.github/actions/vendor-cache\n") && last.contains("\n          save: true"), keeps, "{name}: {last}");
            assert_eq!(j.matches("save: true").count(), usize::from(keeps), "{name}");
        }
        assert_eq!(names, ["macos-${{ matrix.arch }}", "linux", "windows", "tests-${{ matrix.runner }}", "review", "tests-ubuntu-24.04"]);
        let action = repo_text(".github/actions/vendor-cache/action.yml").expect("the action");
        assert_eq!((action.matches("path: target\n").count(), action.matches("key: ${{ env.VENDOR_CACHE }}\n").count()), (2, 2), "read and kept alike: {action}");
        assert!(!action.contains("\n        restore-keys:"), "never another vendor/'s: {action}");
        assert_eq!(action.matches("inputs.save == 'true' && env.VENDOR_CACHE_HIT != 'true' && github.ref == 'refs/heads/main'").count(), 2, "only main keeps any: {action}");
        // GitHub's own step, like every other one from outside, is pinned to a commit
        for yml in [&build, &review, &action] {
            for used in yml.lines().filter_map(|l| l.trim_start().trim_start_matches("- ").strip_prefix("uses: ")).filter(|u| !u.starts_with("./")) {
                let commit = used.split('@').nth(1).and_then(|c| c.split(' ').next()).unwrap_or("");
                assert!(commit.len() == 40 && commit.bytes().all(|c| c.is_ascii_hexdigit()), "{used}");
            }
        }
    }

    /// What tools/ci-cache.sh keeps, tried with Cargo on a small project laid out like this one: in a
    /// new checkout with the kept `target/`, the crates in vendor/ - one by its path, one from
    /// crates.io with a build script - aren't compiled again and AbleCraft is. Its name is another
    /// one as soon as a file in vendor/ changes, which Cargo itself doesn't see (#1306).
    #[test]
    fn a_kept_build_spares_vendor_and_never_ablecraft() {
        let Some(script) = repo_text("tools/ci-cache.sh") else { return };
        let dir = crate::test_dir::TestDir::new("ci-cache");
        let d = dir.path();
        let put = |f: &str, text: &str| {
            let f = d.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, text).unwrap();
        };
        let run = |exe: &str, args: &[&str], ci: bool| {
            let mut c = std::process::Command::new(exe);
            // (GitHub's jobs ask Cargo for colours, whose codes would split the lines looked for here)
            c.args(args).current_dir(d).env("ImageOS", "one").env("ImageVersion", "20261201.1").env("CARGO_TERM_COLOR", "never").env_remove("GITHUB_ACTIONS");
            for v in ["CARGO_TARGET_DIR", "CARGO_BUILD_TARGET", "CARGO_INCREMENTAL", "RUSTFLAGS"] {
                c.env_remove(v);
            }
            if ci {
                c.env("GITHUB_ACTIONS", "true");
            }
            c.output().ok().map(|o| (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)))
        };
        // (a Windows without Git's sh can't run the script; GitHub's has it)
        if cfg!(windows) && run("sh", &["-c", "command -v find && command -v git"], false).is_none_or(|r| !r.0) {
            return;
        }
        let ok = |exe: &str, args: &[&str]| {
            let (ok, said) = run(exe, args, true).unwrap_or_else(|| panic!("{exe} runs"));
            assert!(ok, "{exe} {args:?}: {said}");
            said
        };
        put("tools/ci-cache.sh", &script);
        put("Cargo.toml", "[package]\nname = \"ablecraft\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nnear = { path = \"vendor/near\" }\nfar = \"1\"\n\n[workspace]\n");
        put(".cargo/config.toml", "[source.crates-io]\nreplace-with = \"vendored-sources\"\n\n[source.vendored-sources]\ndirectory = \"vendor/crates\"\n");
        put(".gitignore", "target/\n");
        put("build.rs", "fn main() {}\n");
        put("src/main.rs", "fn main() { println!(\"{}\", near::n() + far::n()) }\n");
        let krate = |at: &str, name: &str| {
            put(&format!("{at}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nedition = \"2021\"\nbuild = \"build.rs\"\n"));
            put(&format!("{at}/build.rs"), "fn main() { println!(\"cargo:rerun-if-changed=src\") }\n");
            put(&format!("{at}/src/lib.rs"), "pub fn n() -> i32 { 1 }\n");
        };
        krate("vendor/near", "near");
        krate("vendor/crates/far", "far");
        put("vendor/crates/far/.cargo-checksum.json", "{\"files\":{}}");
        ok("cargo", &["generate-lockfile", "--offline"]);
        ok("git", &["init", "-q"]);
        let commit = || {
            ok("git", &["add", "-A"]);
            ok("git", &["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-qm", "x"]);
        };
        commit();
        let key = |job: &str| ok("sh", &["tools/ci-cache.sh", "key", job]).trim().to_string();
        let first = key("linux");
        // the first run
        ok("sh", &["tools/ci-cache.sh", "settle"]);
        let build = || ok("cargo", &["build", "--release", "--offline", "--locked", "-v"]);
        let said = build();
        assert!(["near", "far", "ablecraft"].iter().all(|c| said.contains(&format!("Compiling {c} v"))), "{said}");
        put("target/doc/x.html", "x");
        assert!(!run("sh", &["tools/ci-cache.sh", "trim"], false).unwrap().0 && d.join("target/doc").exists(), "a person's own build folder is left alone");
        ok("sh", &["tools/ci-cache.sh", "trim"]);
        let mut kept = vec![];
        let mut dirs = vec![d.join("target")];
        while let Some(at) = dirs.pop() {
            for e in std::fs::read_dir(at).unwrap().flatten() {
                kept.push(e.path().strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/"));
                if e.path().is_dir() {
                    dirs.push(e.path());
                }
            }
        }
        assert!(kept.iter().all(|f| !f.contains("ablecraft") && !f.contains("target/doc") && !f.contains("incremental")), "{kept:?}");
        assert!(["libnear", "libfar"].iter().all(|l| kept.iter().any(|f| f.starts_with("target/release/") && f.contains(&format!("/{l}")))), "{kept:?}");
        // the next run: every file written anew, a while later
        std::thread::sleep(std::time::Duration::from_millis(1100));
        for f in ["vendor", "src", "build.rs", "Cargo.toml"].map(|f| d.join(f)) {
            if f.is_dir() { std::fs::remove_dir_all(&f) } else { std::fs::remove_file(&f) }.unwrap();
        }
        ok("git", &["checkout", "-q", "--", "."]);
        assert_eq!(key("linux"), first, "the same vendor/, the same cache");
        ok("sh", &["tools/ci-cache.sh", "settle"]);
        let said = build();
        assert!(["near", "far"].iter().all(|c| said.contains(&format!("Fresh {c} v"))) && !said.contains("Compiling near") && !said.contains("Compiling far"), "{said}");
        assert!(said.contains("Compiling ablecraft v"), "{said}");
        // the name: AbleCraft's own code doesn't change it; vendor/, the job and the system do
        put("src/main.rs", "fn main() { println!(\"{}\", near::n() - far::n()) }\n");
        commit();
        assert_eq!(key("linux"), first);
        assert_ne!(key("windows"), first);
        // (the system's name, or a new version of it with other C and C++ tools - #1399)
        for v in ["ImageOS", "ImageVersion"] {
            assert_ne!(ok("sh", &["-c", &format!("{v}=two sh tools/ci-cache.sh key linux")]).trim(), first, "{v}");
        }
        put("vendor/crates/far/src/lib.rs", "pub fn n() -> i32 { 2 }\n");
        commit();
        let second = key("linux");
        assert_ne!(second, first, "a vendored file changed, its version not");
        put("Cargo.toml", &(std::fs::read_to_string(d.join("Cargo.toml")).unwrap() + "\n[profile.release]\nopt-level = 1\n"));
        commit();
        assert_ne!(key("linux"), second);
    }

    /// `sh ARGS` in `dir`, with `env`: whether it ended well and what it printed. None on a Windows
    /// without Git's sh (GitHub's has it).
    fn sh(dir: &std::path::Path, args: &[&str], env: &[(&str, &str)]) -> Option<(bool, String)> {
        let run = |args: &[&str]| {
            let out = std::process::Command::new("sh").args(args).current_dir(dir).envs(env.iter().copied()).output().ok()?;
            Some((out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)))
        };
        if cfg!(windows) && run(&["-c", "command -v sed && command -v tr && command -v uname"]).is_none_or(|r| !r.0) {
            return None;
        }
        Some(run(args).expect("sh runs"))
    }

    /// The annotation of a failed build holds the compiler's error, its file and line - also when
    /// Cargo prints in colour, as it does in GitHub's jobs (#1398) - and never a colour code.
    #[test]
    fn a_failed_builds_errors_are_shown() {
        let Some(script) = repo_text("tools/show-build-errors.sh") else { return };
        let dir = crate::test_dir::TestDir::new("errors-1398");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"broken\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n").unwrap();
        std::fs::write(dir.join("src/main.rs"), "fn main() { let _: i32 = \"text\"; }\n").unwrap();
        std::fs::write(dir.join("show.sh"), script).unwrap();
        for colour in ["always", "never"] {
            let out = std::process::Command::new("cargo").args(["check", "--offline"]).current_dir(dir.path()).env("CARGO_TERM_COLOR", colour).env_remove("CARGO_TARGET_DIR").output().expect("cargo runs");
            assert!(!out.status.success());
            // (as the jobs' `2>&1 | tee build.log` keeps it, and more after it than the end shows)
            let more: String = (0..40).map(|k| format!("line {k}\n")).collect();
            std::fs::write(dir.join("build.log"), [&out.stdout[..], &out.stderr[..], more.as_bytes()].concat()).unwrap();
            for own in ["LNK", "ld: |clang: error"] {
                let Some((ok, said)) = sh(dir.path(), &["show.sh", own], &[]) else { return };
                assert!(ok && said.lines().count() == 2, "{said}");
                let errors = said.lines().next().unwrap();
                assert!(errors.starts_with("::error title=Errors::") && errors.contains("mismatched types"), "{colour}: {errors}");
                assert!(errors.contains("main.rs:1:26") && !said.contains('\u{1b}'), "{colour}: {errors}");
            }
        }
    }

    /// The Linux packages are made only of a program that has their version: one built some commits
    /// ago is refused, before anything is packed (#1400).
    #[test]
    fn an_older_build_isnt_packed_as_a_new_version() {
        let (Some(pack), Some(version)) = (repo_text("tools/package-appimage.sh"), repo_text("tools/version.sh")) else { return };
        let dir = crate::test_dir::TestDir::new("pack-1400");
        for d in ["tools", "target/release"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        std::fs::write(dir.join("tools/package-appimage.sh"), pack).unwrap();
        std::fs::write(dir.join("tools/version.sh"), version).unwrap();
        // (a program that says a version as AbleCraft does)
        let program = |says: &str| std::fs::write(dir.join("target/release/ablecraft"), format!("#!/bin/sh\necho \"{says}\"\n")).unwrap();
        program("x");
        let Some(_) = sh(dir.path(), &["-c", "chmod +x target/release/ablecraft"], &[]) else { return };
        let run = |v: &str| sh(dir.path(), &["tools/package-appimage.sh"], &[("ABLECRAFT_VERSION", v), ("CARGO_TARGET_DIR", "target")]).unwrap();
        for (built, packed, fits) in [("AbleCraft 1.0.1500", "1.0.1510", false), ("AbleCraft 1.0.1510", "1.0.1510", true), ("AbleCraft 0.3.7 (alpha)", "0.3.7", true), ("", "1.0.1510", false)] {
            program(built);
            let (ok, said) = run(packed);
            // (one that fits goes on to the pictures, which aren't here)
            assert!(!ok && said.contains("build first") != fits, "{built:?} as {packed}: {said}");
        }
        assert!(format!("AbleCraft {}", app::version_text()).starts_with(&format!("AbleCraft {VERSION}")), "as the program says it");
    }

    /// The review's last step, run as GitHub runs it with a `gh` of the test's own: the fix list of
    /// a branch that is gone is left alone, and any other is updated - also when GitHub gives no
    /// answer about the branch (#1310).
    #[test]
    #[cfg(unix)]
    fn a_deleted_branchs_fix_list_stays_closed() {
        let Some(yml) = repo_text(".github/workflows/review.yml") else { return };
        let step = yml.split("- name: Update this branch's fix-list issue").nth(1).and_then(|s| s.split("\n        run: |\n").nth(1)).expect("the step");
        let script: String = step.lines().take_while(|l| l.is_empty() || l.starts_with("          ")).map(|l| format!("{}\n", l.trim_start_matches("          "))).collect();
        let run = |branch: &str, answer: &str| {
            let dir = crate::test_dir::TestDir::new("review-1310");
            let gh = dir.join("gh");
            crate::test_dir::write_program(&gh, format!("#!/bin/sh\necho \"$*\" >> calls.txt\ncase \"$1 $2\" in\n  api*) {answer} ;;\n  'issue list') echo 7 ;;\nesac\n"));
            let path = format!("{}:{}", dir.path().display(), std::env::var("PATH").unwrap_or_default());
            let out = std::process::Command::new("bash").args(["-e", "-c", &script]).current_dir(dir.path()).env("PATH", path).env("BRANCH", branch).env("GH_REPO", "o/r").output().expect("bash runs");
            assert!(out.status.success(), "{branch}: {}", String::from_utf8_lossy(&out.stderr));
            std::fs::read_to_string(dir.join("calls.txt")).unwrap()
        };
        let gone = run("fix/a#1", "echo 'gh: Not Found (HTTP 404)' >&2; exit 1");
        assert_eq!(gone, "api repos/o/r/git/ref/heads/fix/a%231\n", "only asked");
        for answer in ["exit 0", "echo 'gh: Bad gateway (HTTP 502)' >&2; exit 1"] {
            let there = run("fix/b", answer);
            assert!(there.contains("issue edit 7 --body-file review-report.md") && there.contains("issue reopen 7"), "{answer}: {there}");
        }
    }

    /// Every download carries the licences of what it is built from: they are inside the program -
    /// AbleCraft's own, the credits, and one for every vendored library (#1189).
    #[test]
    fn the_program_holds_every_licence() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let text = |f: &str| repo_text(f).unwrap_or_else(|| panic!("{f} is missing"));
        for f in ["LICENSE", "ATTRIBUTION.md", "assets/fonts/OFL-Inter.txt", "vendor/SOUNDCRAFT-LICENSE-MIT", "vendor/crates/luau0-src/LICENSE", "vendor/crates/mlua/LICENSE", "vendor/craft-libs/LICENSE-MIT", "vendor/craft-libs/vendor/linesweeper/LICENSE-MIT", "vendor/craft-libs/vendor/skrifa/LICENSE-MIT", "vendor/craft-libs/vendor/simplecss/LICENSE-MIT", "vendor/craft-libs/vendor/usvg/LICENSE-MIT", "vendor/craft-libs/vendor/kurbo/LICENSE-MIT"] {
            assert!(LICENCES.contains(text(f).trim()), "{f} isn't in it");
        }
        for d in std::fs::read_dir(root.join("vendor/crates")).unwrap().flatten().filter(|d| d.path().is_dir()) {
            let name = format!("vendor/crates/{}", d.file_name().to_string_lossy());
            assert!(LICENCES.contains(&format!("{name}/")) || LICENCES.contains(&format!("{name}: ")), "{name} has no licence in it");
        }
        assert_eq!(parse_args(["--licences".to_string()]).unwrap().mode, Mode::Licences);
    }

    /// Every licence text the program is built with runs the build script again when it changes, and a
    /// font added beside another does; nothing that isn't there is watched, which would run it on every
    /// build (#1657).
    #[test]
    fn a_changed_licence_is_built_in() {
        let td = crate::test_dir::TestDir::new("licences-1657");
        let put = |f: &str, text: &str| {
            let p = td.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        put("assets/fonts/OFL-One.txt", "the font's");
        put("assets/fonts/One.ttf", "");
        put("vendor/SOUNDCRAFT-LICENSE-MIT", "the sounds'");
        put("vendor/crates/a/LICENSE", "a's");
        put("vendor/crates/a/src/lib.rs", "");
        put("vendor/crates/b/Cargo.toml", "license = \"MIT\"");
        let (text, files) = build_script::licences(&td.path().to_string_lossy());
        assert!(["the font's", "the sounds'", "a's", "vendor/crates/b: MIT"].iter().all(|t| text.contains(t)), "{text}");
        let mut names: Vec<String> = files.iter().map(|f| f.strip_prefix(td.path()).unwrap().to_string_lossy().replace('\\', "/")).collect();
        names.sort();
        // (a library without one: its whole folder, where it is put when it comes - #1825)
        assert_eq!(names, ["assets/fonts", "assets/fonts/OFL-One.txt", "vendor/SOUNDCRAFT-LICENSE-MIT", "vendor/crates/a/LICENSE", "vendor/crates/b"]);
        // the real ones, each said to Cargo by the script's `main`
        let root = env!("CARGO_MANIFEST_DIR");
        let (text, files) = build_script::licences(root);
        assert!(text == LICENCES, "a licence came, went or changed since this was built: save build.rs again and build");
        assert!(files.iter().all(|f| f.exists()) && files.iter().any(|f| f.ends_with("OFL-Inter.txt")) && files.len() > 100, "{}", files.len());
        let main = repo_text("build.rs").unwrap();
        assert!(main.contains("for f in &read {\n        println!(\"cargo:rerun-if-changed={}\", f.display());"));
    }

    /// A folder with a git history of its own counts its commits; one that only lies inside a
    /// repository - a source ZIP unpacked in a home folder kept in git - keeps Cargo.toml's
    /// version (#1191). And the list that says where a shallow clone stops is watched, so
    /// making the clone whole runs the build script again (#1183).
    #[test]
    fn the_version_counts_only_its_own_whole_history() {
        let td = crate::test_dir::TestDir::new("version-1191");
        let outer = td.path().to_path_buf();
        let inner = outer.join("unpacked");
        std::fs::create_dir_all(inner.join("tools")).unwrap();
        std::fs::create_dir_all(outer.join("tools")).unwrap();
        for d in [&outer, &inner] {
            std::fs::write(d.join("Cargo.toml"), "[package]\nname = \"x\"\nversion = \"1.2.0\"\n").unwrap();
            std::fs::copy(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/version.sh"), d.join("tools/version.sh")).unwrap();
        }
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(&outer).output().is_ok_and(|o| o.status.success());
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q"]);
        for n in ["one", "two", "three"] {
            git(&["commit", "-q", "--allow-empty", "-m", n]);
        }
        let s = |p: &std::path::Path| p.to_string_lossy().to_string();
        assert_eq!(build_script::counted(&s(&outer), "1.2.0"), "1.2.3");
        assert_eq!(build_script::counted(&s(&inner), "1.2.0"), "1.2.0", "the folder around it isn't its history");
        assert!(build_script::watched(&s(&inner)).is_empty());
        // the packages' script by the same rule (where there is a shell)
        for (d, want) in [(&outer, "1.2.3"), (&inner, "1.2.0")] {
            if let Ok(o) = std::process::Command::new("sh").arg("tools/version.sh").current_dir(d).env_remove("ABLECRAFT_VERSION").output() {
                assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), want, "{}", String::from_utf8_lossy(&o.stderr));
            }
        }
        let shallow = |v: Vec<std::path::PathBuf>| v.iter().any(|f| f.ends_with("shallow"));
        assert!(!shallow(build_script::watched(&s(&outer))), "a missing file watched would run it every build");
        std::fs::write(outer.join(".git/shallow"), "").unwrap();
        assert!(shallow(build_script::watched(&s(&outer))));
    }

    /// With only clang++ there, the Linux build uses it: the check passed and the build then
    /// asked for `c++`; a compiler named in CXX counts, one that isn't there is said (#1192).
    #[cfg(target_os = "linux")]
    #[test]
    fn the_linux_build_uses_the_cpp_compiler_that_is_there() {
        let td = crate::test_dir::TestDir::new("build-linux-1192");
        let bin = td.path().join("bin");
        std::fs::create_dir_all(td.path().join("vendor/crates")).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::copy(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build-linux.sh"), td.path().join("build-linux.sh")).unwrap();
        let tool = |name: &str, text: &str| {
            crate::test_dir::write_program(&bin.join(name), format!("#!/bin/sh\n{text}\n"));
        };
        tool("cargo", "echo \"CXX=$CXX\"");
        for t in ["cc", "pkg-config", "clang++", "my++"] {
            tool(t, "exit 0");
        }
        tool("dirname", "echo \"${1%/*}\"");
        let run = |cxx: Option<&str>| {
            let mut c = std::process::Command::new("/bin/sh");
            c.arg(td.path().join("build-linux.sh")).env("PATH", &bin).env_remove("CXX");
            if let Some(x) = cxx {
                c.env("CXX", x);
            }
            let o = c.output().expect("sh runs");
            (o.status.success(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
        };
        let (ok, out) = run(None);
        assert!(ok && out.contains("CXX=clang++"), "{out}");
        let (ok, out) = run(Some("my++ -O1"));
        assert!(ok && out.contains("CXX=my++ -O1"), "{out}");
        let (ok, out) = run(Some("gone++"));
        assert!(!ok && out.contains("C++ compiler is missing"), "{out}");
    }

    /// The Review workflow's runs never cancel each other across kinds: a deleted tag never
    /// joins a branch of the same name (the ref type is in a deletion's group - #434), and a
    /// deletion's group never matches a push's (each kind has its own prefix - #565).
    #[test]
    fn review_runs_of_different_refs_never_cancel_each_other() {
        let Some(yml) = repo_text(".github/workflows/review.yml") else { return };
        let group = yml.lines().find(|l| l.trim_start().starts_with("group: review-")).expect("the review group");
        assert!(group.contains("format('delete-{0}-{1}', github.event.ref_type, github.event.ref)"), "a deletion's group names the ref type, behind its own prefix: {group}");
        assert!(group.contains("format('run-{0}', github.ref_name)"), "a push's group has a prefix of its own: {group}");
    }

    /// An all-users uninstall, run elevated, doesn't offer to delete the settings: there
    /// {userappdata} is the administrator's folder, not the user's (#760).
    #[test]
    fn an_all_users_uninstall_leaves_each_users_settings() {
        let Some(iss) = repo_text("tools/ablecraft-setup.iss") else { return };
        let step = routine(&iss, "procedure CurUninstallStepChanged");
        let admin = step.find("IsAdminInstallMode()").expect("the all-users case is told apart");
        let remove = step.find("RemoveSettings(").expect("the settings can still be removed");
        assert!(admin < remove, "the all-users case comes first and doesn't reach RemoveSettings: {step}");
        assert!(step[admin..remove].contains("else if"), "RemoveSettings only in the other case: {step}");
    }

    /// The setup tells of the install it will update from its own mode's key only (all users:
    /// HKLM, this user: HKCU), as its [Registry] section writes it: it read both, and a per-user
    /// setup spoke of updating the all-users copy, then installed a second (#931).
    #[test]
    fn the_setup_reads_its_own_modes_install() {
        let Some(iss) = repo_text("tools/ablecraft-setup.iss") else { return };
        let f = routine(&iss, "function InstalledVersion");
        let root = routine(&iss, "function ModeRoot");
        assert!(f.contains("ModeRoot()") && root.contains("IsAdminInstallMode()"), "the mode decides: {f}{root}");
        assert_eq!(f.matches("RegQueryStringValue(").count(), 1, "one key read, the mode's: {f}");
        assert!(iss.contains("Root: HKA; Subkey: \"Software\\AbleCraft\"; ValueType: string; ValueName: \"Version\""), "written under the mode's own key");
    }

    /// Every vendored crate still has every file its `.cargo-checksum.json` lists. A copy once
    /// lost `vendor/crates/cc/src/target/` (a folder named like build output): Windows kept
    /// building from its cache, but a fresh Linux build stopped on the missing files.
    #[test]
    fn every_vendored_crate_is_whole() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/crates");
        let Ok(dirs) = std::fs::read_dir(&root) else { return };
        let (mut crates, mut missing) = (0, Vec::new());
        for d in dirs.flatten() {
            let Ok(text) = std::fs::read_to_string(d.path().join(".cargo-checksum.json")) else { continue };
            let json: serde_json::Value = serde_json::from_str(&text).expect("checksum file parses");
            crates += 1;
            for f in json["files"].as_object().into_iter().flat_map(|m| m.keys()) {
                if !d.path().join(f).is_file() {
                    missing.push(format!("{}/{f}", d.file_name().to_string_lossy()));
                }
            }
        }
        assert!(crates > 100, "only {crates} vendored crates found");
        assert!(missing.is_empty(), "vendored files missing: {missing:?}");
    }

    /// The macOS app, signed with the hardened runtime (CI's ad-hoc identity too), may run
    /// plug-ins that compile code as they run: without the JIT entitlements they failed or
    /// crashed AbleCraft (#733). The package script checks the signed app as well.
    #[test]
    fn the_macos_app_may_run_plug_ins_that_compile_code() {
        let Some(sh) = repo_text("tools/package-macos.sh") else { return };
        let plist = sh.split("entitlements.plist\" <<EOF").nth(1).and_then(|p| p.split("</plist>").next()).expect("the entitlements");
        for key in ["device.audio-input", "cs.disable-library-validation", "cs.allow-jit", "cs.allow-unsigned-executable-memory"] {
            assert!(plist.contains(&format!("<key>com.apple.security.{key}</key><true/>")), "the entitlements lack {key}");
            assert!(sh.matches(key).count() >= 2, "the signed app isn't checked for {key}");
        }
    }

    /// Everything in the Mac app is compiled for the oldest macOS it says it runs on: Cargo gives the number
    /// to every build script and the linker, the package says the same one, and GitHub's kept builds go by
    /// the file it stands in (#1858).
    #[test]
    fn the_macos_app_is_built_for_the_system_it_names() {
        let (Some(config), Some(sh), Some(cache)) = (repo_text(".cargo/config.toml"), repo_text("tools/package-macos.sh"), repo_text("tools/ci-cache.sh")) else { return };
        let env = config.split("\n[env]\n").nth(1).expect("what Cargo sets");
        assert!(env.starts_with("MACOSX_DEPLOYMENT_TARGET = \"11.0\"\n"), "{env}");
        let (Some(set), Some(build)) = (sh.find("\nexport MACOSX_DEPLOYMENT_TARGET=\"$MIN_MACOS\"\n"), sh.find("\n    cargo build ")) else { panic!("{sh}") };
        assert!(set < build && sh.contains("<key>LSMinimumSystemVersion</key><string>$MIN_MACOS</string>"));
        assert!(cache.contains("git rev-parse HEAD:vendor HEAD:.cargo "));
        // (the number as the script reads it)
        let line = sh.lines().find(|l| l.starts_with("MIN_MACOS=")).expect("read from Cargo's file");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        if let Some((_, said)) = self::sh(root, &["-c", &format!("{line}; echo \"$MIN_MACOS\"")], &[]) {
            assert_eq!(said.trim(), "11.0");
        }
    }

    /// What goes into the Linux packages has Unix line endings in every checkout (#1867): the menu entry and
    /// the file type are copied in as they are.
    #[test]
    fn the_linux_files_have_unix_line_endings() {
        let Some(rules) = repo_text(".gitattributes") else { return };
        assert!(rules.lines().any(|l| l == "assets/linux/* text eol=lf"), "{rules}");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/linux");
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            assert!(!std::fs::read(f.path()).unwrap().contains(&b'\r'), "{:?}: check it out again", f.file_name());
        }
    }

    /// The packing tools are fetched again after a fault, and never waited for without end (#1868): run with
    /// a `curl` that fails or not, and says what it was given.
    #[test]
    fn a_fault_while_fetching_isnt_the_end() {
        let Some(pack) = repo_text("tools/package-appimage.sh") else { return };
        let start = pack.find("fetch_checked() {").expect("the function");
        let fetch = &pack[start..start + pack[start..].find("\n}\n").unwrap() + 3];
        let dir = crate::test_dir::TestDir::new("fetch-1868");
        let run = |end: u8| {
            let script = format!("curl() {{ echo \"curl $*\"; for a; do case $was in -o) printf x > \"$a\" ;; esac; was=$a; done; return {end}; }}\n{fetch}\nfetch_checked tool http://x 2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881 cache/tool\n");
            sh(dir.path(), &["-c", &script], &[])
        };
        let Some((ok, said)) = run(22) else { return };
        assert!(!ok && said.contains("couldn't be fetched") && !dir.join("cache/tool").exists() && !dir.join("cache/tool.part").exists(), "{said}");
        let (ok, said) = run(0).unwrap();
        assert!(ok && dir.join("cache/tool").exists(), "{said}");
        for flag in ["--retry 5", "--retry-all-errors", "--connect-timeout 20", "--max-time 300"] {
            assert!(said.contains(flag), "{flag}: {said}");
        }
    }

    /// A release never comes out without the manual PDF its notes promise: CI's Linux build
    /// asks for it (REQUIRE_MANUAL), and the AppImage script fails without it then (#734).
    #[test]
    fn a_release_needs_its_manual() {
        let (Some(yml), Some(sh)) = (repo_text(".github/workflows/build.yml"), repo_text("tools/package-appimage.sh")) else { return };
        let linux = yml.split("\n  linux:").nth(1).and_then(|j| j.split("\n  windows:").next()).expect("the Linux job");
        assert!(linux.contains("REQUIRE_MANUAL: \"1\""), "the Linux build asks for the manual");
        let manual = sh.split("--docs").nth(1).expect("the manual step");
        assert!(manual.contains("REQUIRE_MANUAL") && manual.contains("exit 1"), "no PDF fails the build when it's asked for");
    }

    /// The AppImage is packed with a pinned runtime, fetched as appimagetool is - checked against
    /// its SHA-256 for each architecture - and handed to the tool, which fetched the moving
    /// "continuous" runtime itself, unchecked (#939); CI's log shows the tool fetched none.
    #[test]
    fn the_appimage_runtime_is_pinned_and_checked() {
        let (Some(sh), Some(yml)) = (repo_text("tools/package-appimage.sh"), repo_text(".github/workflows/build.yml")) else { return };
        let pack = sh.lines().find(|l| l.contains("\"$TOOL\" --appimage-extract-and-run")).expect("the packing line");
        assert!(pack.contains("--runtime-file \"$RUNTIME\""), "the runtime is handed to the tool: {pack}");
        assert!(sh.contains("fetch_checked \"the AppImage runtime") && sh.contains("RUNTIME_SHA=") && !sh.contains("releases/download/continuous"), "fetched pinned and checked");
        assert_eq!(sh.matches("RUNTIME_SHA=").count(), 2, "a hash for each architecture");
        assert!(yml.contains("downloading runtime"), "CI checks the tool fetched no runtime");
    }

    /// The build script watches the branch refs where git keeps them in a linked worktree too
    /// (the shared git folder), so a new commit there updates the version shown (#731).
    #[test]
    fn the_version_follows_commits_in_a_worktree() {
        let Some(b) = repo_text("build.rs") else { return };
        assert!(b.contains("\"--git-common-dir\""), "the shared git folder is asked for");
        assert!(b.contains("common.join(\"refs/heads\")") && b.contains("common.join(\"packed-refs\")"), "the branch refs are watched there");
        assert!(b.contains("Path::new(&git_dir).join(\"HEAD\")"), "HEAD in the worktree's own folder");
    }

    /// The check scripts' own test runs with every push, on Windows (where a fault in their letters
    /// shows) and on Linux, and a failure of it holds the release back (#1917).
    #[test]
    fn the_check_scripts_own_test_runs_on_github() {
        let Some(yml) = repo_text(".github/workflows/build.yml") else { return };
        let tests = yml.split("\n  tests:\n").nth(1).and_then(|r| r.split("\n  release:\n").next()).expect("the tests' job");
        let step = tests.split("\n      - ").find(|s| s.contains("tools/mcp-check-test.py")).expect("a step that runs it");
        assert!(step.contains("\n        run: |\n          \"$(command -v python || command -v python3)\" tools/mcp-check-test.py"), "{step}");
        assert!(!step.contains("continue-on-error"), "{step}");
        // (left out on the Macs alone)
        assert_eq!(step.lines().find_map(|l| l.trim().strip_prefix("if: ")), Some("runner.os != 'macOS'"), "{step}");
        let on = tests.lines().find(|l| l.trim_start().starts_with("runner: [")).expect("the systems");
        assert!(on.contains("windows-latest") && on.contains("ubuntu-"), "{on}");
        assert!(yml.contains("\n    needs: [macos, linux, windows, tests]\n"), "the release waits for it");
        assert!(repo_text("tools/mcp-check-test.py").is_some(), "the test is there");
    }

    /// A re-run of an older Build run, or one started by hand, never cancels a newer push's
    /// build: each build job's group takes the run's own id then (#693).
    #[test]
    fn a_re_run_never_cancels_a_newer_build() {
        let Some(yml) = repo_text(".github/workflows/build.yml") else { return };
        let groups: Vec<&str> = yml.lines().filter(|l| l.trim_start().starts_with("group: build-")).collect();
        assert!(groups.len() >= 4, "the build jobs' groups: {groups:?}");
        for g in groups {
            assert!(g.contains("github.run_attempt != '1'") && g.contains("github.event_name != 'push'") && g.contains("github.run_id"), "{g}");
        }
    }

    /// Every workflow reads as YAML: a one-line value that isn't quoted can't hold ": " (YAML
    /// takes it for a key), which made GitHub refuse the whole Build workflow when a step's
    /// error words ('ld: ...') were put on its `run:` line (#901).
    #[test]
    fn no_plain_workflow_value_holds_a_colon_and_space() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let Ok(dir) = std::fs::read_dir(root.join(".github/workflows")) else { return };
        for f in dir.flatten().map(|f| f.path()).chain([root.join(".github/actions/vendor-cache/action.yml")]) {
            let Ok(yml) = std::fs::read_to_string(&f) else { continue };
            for (n, l) in yml.lines().enumerate() {
                let t = l.trim_start().trim_start_matches("- ");
                if t.starts_with('#') {
                    continue;
                }
                let Some((key, v)) = t.split_once(": ") else { continue };
                // (only a plain one-line value: not a block, quoted, flow or comment)
                let v = v.split(" #").next().unwrap_or("").trim();
                if key.contains(' ') || v.is_empty() || v.starts_with(['"', '\'', '[', '{', '|', '>', '&', '*', '!']) {
                    continue;
                }
                assert!(!v.contains(": "), "{}:{}: quote this value: {l}", f.display(), n + 1);
            }
        }
    }

    /// The build of a commit that already has a release, run again, sets the release's Latest
    /// mark by the same rule as a new release (Latest only while the commit is the branch's
    /// newest): only `gh release create` got it (#930).
    #[test]
    fn a_rebuilt_release_gets_its_latest_mark() {
        let Some(yml) = repo_text(".github/workflows/build.yml") else { return };
        let job = yml.split("\n  release:").nth(1).expect("the release job");
        assert!(job.contains("run: sh tools/release.sh") && job.contains("            tools/release.sh\n"), "the job runs the script, and checks it out");
        assert!(job.contains("group: release-${{ github.sha }}"), "a commit's release waits only for its own: in one group for the branch, an older run started again dropped the newest one's (#1185)");
        let Some(publish) = repo_text("tools/release.sh") else { return };
        let again = publish.split("gh release upload").nth(1).and_then(|r| r.split("else").next()).expect("the branch for a release that exists");
        assert!(again.contains("gh release edit \"$T\" \"$LATEST\""), "its Latest mark is set: {again}");
        let new = publish.split("gh release create").nth(1).expect("the branch for a new release");
        assert!(new.lines().next().is_some_and(|l| l.contains("\"$LATEST\"")), "a new release's mark too");
    }

    /// tools/release.sh with a stand-in for `gh`: GitHub not answering is asked again, and ends
    /// the job rather than taking the commit for an older one (#1190); a release left a draft by
    /// an interrupted run is published by the next (#1186).
    #[cfg(unix)]
    #[test]
    fn a_release_is_published_and_marked_or_the_job_fails() {
        let run = |newest: &str, failures: u32, exists: bool| -> (bool, Vec<String>) {
            let td = crate::test_dir::TestDir::new("release-sh");
            let d = td.path();
            for f in ["out", "bin", "tools"] {
                std::fs::create_dir_all(d.join(f)).unwrap();
            }
            for f in ["release.sh", "version.sh"] {
                std::fs::copy(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools").join(f), d.join("tools").join(f)).unwrap();
            }
            std::fs::write(d.join("out/setup.exe"), "x").unwrap();
            std::fs::write(d.join("fail"), failures.to_string()).unwrap();
            if exists {
                std::fs::write(d.join("exists"), "").unwrap();
            }
            let gh = "#!/bin/sh\necho \"$*\" >> log\ncase \"$1 $2\" in\n\"release view\") [ -e exists ];;\napi*) n=$(cat fail)\n[ \"$n\" = 0 ] || { echo $((n - 1)) > fail; echo 'HTTP 502' >&2; exit 1; }\necho \"$NEWEST\";;\nesac\n";
            crate::test_dir::write_program(&d.join("bin/gh"), gh);
            let path = format!("{}:{}", d.join("bin").display(), std::env::var("PATH").unwrap_or_default());
            let o = std::process::Command::new("sh")
                .arg("tools/release.sh")
                .current_dir(d)
                .envs([("PATH", path.as_str()), ("NEWEST", newest), ("RETRY_WAIT", "0"), ("ABLECRAFT_VERSION", "1.2.3")])
                .envs([("GITHUB_REPOSITORY", "o/r"), ("GITHUB_REF_NAME", "main"), ("GITHUB_SHA", "0123456789abcdef")])
                .output()
                .expect("sh runs");
            let log = std::fs::read_to_string(d.join("log")).unwrap_or_default();
            (o.status.success(), log.lines().filter(|l| !l.starts_with("api") && !l.starts_with("release view")).map(str::to_string).collect())
        };
        let me = "0123456789abcdef";
        let (ok, did) = run(me, 0, false);
        assert!(ok && did.len() == 1 && did[0].starts_with("release create v1.2.3-0123456 out/setup.exe --target 0123456789abcdef --latest --title"), "{did:?}");
        let (ok, did) = run("another", 0, false);
        assert!(ok && did[0].contains(" --latest=false "), "an older commit: {did:?}");
        let (ok, did) = run(me, 2, false);
        assert!(ok && did[0].contains(" --latest "), "GitHub answers at the third try: {did:?}");
        let (ok, did) = run(me, 99, false);
        assert!(!ok && did.is_empty(), "no answer: the job fails and releases nothing: {did:?}");
        let (ok, did) = run(me, 0, true);
        assert!(ok, "{did:?}");
        assert_eq!(did, ["release upload v1.2.3-0123456 out/setup.exe --clobber", "release edit v1.2.3-0123456 --latest --draft=false"]);
    }

    /// The fix list never calls a failed clippy clean: with errors only outside this project's
    /// code (a vendored crate that stopped compiling) it says clippy failed, not "0 lint
    /// findings" (#691). (Skipped where no Python runs.)
    #[test]
    fn a_clippy_that_failed_outside_the_code_is_not_called_clean() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let script = root.join(".github/review-report.py");
        if !script.is_file() {
            return;
        }
        let Some(py) = ["python3", "python"].into_iter().find(|p| std::process::Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success())) else { return };
        let td = crate::test_dir::TestDir::new("review-report");
        let json = td.path().join("clippy.json");
        let vendored = r#"{"reason":"compiler-message","message":{"level":"error","message":"cannot find type","code":null,"spans":[{"is_primary":true,"file_name":"vendor/crates/x/src/lib.rs","line_start":3}],"children":[]}}"#;
        std::fs::write(&json, format!("{vendored}\n")).unwrap();
        let report = |status: &str| {
            let out = std::process::Command::new(py).arg("-I").arg(&script).arg(&json).env("CLIPPY_STATUS", status).env_remove("GITHUB_REPOSITORY").output().expect("python runs");
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).to_string()
        };
        let failed = report("101");
        assert!(failed.contains("**clippy failed** (status 101)") && !failed.contains("lint findings"), "{failed}");
        let clean = report("0");
        assert!(clean.contains("**0 lint findings**"), "{clean}");
        // (an entry is one line, whatever line breaks the compiler's words have - #1871)
        let own = r#"{"reason":"compiler-message","message":{"level":"error","message":"the trait `X`\nisn't there","code":null,"spans":[{"is_primary":true,"file_name":"src/a.rs","line_start":3}],"children":[{"level":"help","message":"the following other types implement trait `X`:\n  A\n  B","spans":[]}]}}"#;
        std::fs::write(&json, format!("{own}\n")).unwrap();
        let listed = report("101");
        let entry = listed.lines().find(|l| l.starts_with("- [ ] ")).unwrap_or_else(|| panic!("{listed}"));
        assert!(entry.ends_with(": the trait `X` isn't there (fix: the following other types implement trait `X`: A B)"), "{entry}");
        std::fs::write(&json, format!("{vendored}\n")).unwrap();
        // (both links hold a branch's own name, whatever is in it - #1676)
        let out = std::process::Command::new(py).arg("-I").arg(&script).arg(&json).env("GITHUB_REPOSITORY", "me/it").env("GITHUB_REF_NAME", "fix/#1400 100%").output().expect("python runs");
        let said = String::from_utf8_lossy(&out.stdout).to_string();
        let links: Vec<&str> = said.split("](").skip(1).filter_map(|l| l.split(')').next()).filter(|l| l.contains("/blob/")).collect();
        assert!(links.len() >= 2 && links[..2].iter().all(|l| l.starts_with("https://github.com/me/it/blob/fix/%231400%20100%25/")), "{links:?}");
    }

    /// A script that goes to its own folder isn't led elsewhere by the person's CDPATH (#1664).
    #[test]
    fn every_script_goes_to_its_own_folder() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut checked = 0;
        for dir in ["", "tools", "assets/linux"] {
            let Ok(files) = std::fs::read_dir(root.join(dir)) else { continue };
            for f in files.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|f| f.ends_with(".sh")) {
                let name = if dir.is_empty() { f } else { format!("{dir}/{f}") };
                let text = repo_text(&name).unwrap();
                let Some(goes) = text.find("cd \"$(dirname \"$0\")") else { continue };
                assert!(text[..goes].lines().any(|l| l == "unset CDPATH"), "{name}");
                checked += 1;
            }
        }
        // (a packed copy may leave the scripts out)
        assert!(checked == 0 || checked >= 7, "{checked} scripts");
    }

    /// Every job of the workflows ends by itself when something in it hangs (#1675).
    #[test]
    fn every_job_has_a_time_limit() {
        for file in [".github/workflows/build.yml", ".github/workflows/review.yml"] {
            let Some(text) = repo_text(file) else { continue };
            let jobs = text.split("\njobs:\n").nth(1).expect("jobs");
            let mut all: Vec<(&str, Option<u32>)> = vec![];
            for l in jobs.lines() {
                if let Some(name) = l.strip_prefix("  ").and_then(|l| l.strip_suffix(':')).filter(|n| !n.starts_with([' ', '#'])) {
                    all.push((name, None));
                } else if let Some(m) = l.strip_prefix("    timeout-minutes:") {
                    all.last_mut().unwrap().1 = m.trim().parse().ok();
                }
            }
            assert!(all.len() >= 3 && all.iter().all(|j| j.1.is_some_and(|m| (1..=120).contains(&m))), "{file}: {all:?}");
        }
    }

    /// The Linux check fails when the MCP server refuses a call, and passes when all is well (#1665):
    /// run with a stand-in for AbleCraft that answers as told.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_linux_check_sees_a_refused_call() {
        let td = crate::test_dir::TestDir::new("feature-check");
        let program = td.join("ablecraft");
        let stand_in = r#"#!/bin/sh
mkdir -p "$ABLECRAFT_HOME/logs"
echo started > "$ABLECRAFT_HOME/logs/ablecraft.log"
case "$1" in
    --mcp)
        mkdir -p "$2"
        echo x > "$2/linux.ogg"
        echo x > "$2/linux.ablecraft"
        while read -r line; do
            [ "$HANG" != mcp ] || sleep 60
            id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
            [ -n "$id" ] || continue
            if [ "$id" = "$REFUSE" ]; then
                echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"error\":{\"code\":-32602,\"message\":\"no such tool\"}}"
            else
                echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":{}}"
            fi
        done ;;
    --make-demo3) mkdir -p "$2" ;;
    --demo3) echo x > "$3"; echo exported; case "$3" in *.flac) echo "disk full" >&2; exit "${EXPORTED:-0}" ;; esac ;;
    --stress) [ "$HANG" != stress ] || sleep 60; echo x > "$2" ;;
    --screenshot) case "$2" in *.png) echo x > "$2" ;; *) [ "$HANG" != picture ] || sleep 60; exit "${SAVED:-1}" ;; esac ;;
esac
"#;
        crate::test_dir::write_program(&program, stand_in);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for (refused, saved, want) in [("", "1", true), ("3", "1", false), ("4", "1", false), ("", "0", false)] {
            let (program, tmp) = (program.to_string_lossy().into_owned(), td.path().to_string_lossy().into_owned());
            let (ok, said) = sh(root, &["tools/linux-feature-check.sh", &program], &[("REFUSE", refused), ("SAVED", saved), ("TMPDIR", &tmp)]).unwrap();
            assert_eq!(ok, want, "call {refused:?} refused, a lost picture's exit code {saved}: {said}");
            assert_eq!(said.contains("FAIL: MCP: a call was refused"), !refused.is_empty(), "{said}");
            assert_eq!(said.contains("FAIL: a picture that couldn't be saved"), saved == "0", "{said}");
        }
        // (an export that fails after it began its file - #1860 - and what hangs, or ends otherwise than
        // AbleCraft's own refusal - #1861)
        let (program, tmp) = (program.to_string_lossy().into_owned(), td.path().to_string_lossy().into_owned());
        for (env, fails) in [(("EXPORTED", "1"), "export to .flac ended with 1: disk full"), (("HANG", "picture"), "a picture that couldn't be saved ended with 124, not 1"), (("SAVED", "139"), "a picture that couldn't be saved ended with 139, not 1"), (("HANG", "mcp"), "MCP: the server ended with 124"), (("HANG", "stress"), "--stress reported a problem (ended with 124)")] {
            let (ok, said) = sh(root, &["tools/linux-feature-check.sh", &program], &[env, ("TMPDIR", &tmp), ("CHECK_LIMIT", "2")]).unwrap();
            assert!(!ok && said.contains(&format!("FAIL: {fails}\n")) && !said.contains("all checks passed"), "{env:?}: {said}");
        }
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;
    use crate::test_dir::repo_text;

    fn p(a: &[&str]) -> Result<Cli, String> {
        parse_args(a.iter().map(|s| s.to_string()))
    }

    /// `--export` of a Set whose samples aren't here writes nothing, names every one and fails; with
    /// `--skip-missing` it goes on without them. It wrote those tracks silent and said all was well
    /// (#1396).
    #[test]
    fn an_export_names_the_samples_it_hasnt_got() {
        let dir = crate::test_dir::TestDir::new("export-1396");
        let mut s = model::Song::empty();
        let t = s.add_track(model::TrackKind::Audio, 0);
        for (k, name) in ["drums1396.wav", "bass1396.wav"].into_iter().enumerate() {
            let mut c = model::Clip::midi(name, [0, 0, 0], 1.0);
            c.audio = Some(model::AudioRef { path: dir.join(name).to_string_lossy().into(), data: None });
            s.tracks[t].arrangement.push(model::ArrClip::new(k as f64, 1.0, c));
        }
        let set = dir.join("song.ablecraft").to_string_lossy().to_string();
        std::fs::write(&set, serde_json::to_string(&s).unwrap()).unwrap();
        let out = dir.join("mix.wav").to_string_lossy().to_string();
        let run = |more: &[&str]| {
            let cli = p(&[&["--export", &out, &set], more].concat()).unwrap();
            let Mode::Export(out) = &cli.mode else { panic!("{cli:?}") };
            export_set(&cli, out)
        };
        let e = run(&[]).unwrap_err();
        assert!(e.contains("drums1396.wav") && e.contains("bass1396.wav") && e.contains("--skip-missing"), "{e}");
        assert!(!std::path::Path::new(&out).exists(), "nothing written");
        let said = run(&["--skip-missing"]).unwrap();
        assert!(said.starts_with("exported") && std::path::Path::new(&out).is_file(), "{said}");
        assert!(p(&["--skip-missing"]).is_err(), "only with --export");
        // (main runs this and nothing else for it, and an error ends it with code 1)
        let main = repo_text("src/main.rs").expect("this file");
        let arm = main.split(concat!("Mode::Export(out) =", "> {")).nth(1).and_then(|a| a.split("plugins::finish(0)").next()).expect("main's part for it");
        assert!(arm.contains("export_set(&cli, out)") && arm.contains("Err(e) => fail(e)") && arm.lines().count() < 8, "{arm}");
    }

    /// `song` saved as `name` in `dir` and exported to mix.wav there with `more` options, as main does.
    fn exported(dir: &crate::test_dir::TestDir, name: &str, song: &str, more: &[&str]) -> Result<String, String> {
        let (set, out) = (dir.join(name).to_string_lossy().to_string(), dir.join("mix.wav").to_string_lossy().to_string());
        std::fs::write(&set, song).unwrap();
        let cli = p(&[&["--export", &out, &set], more].concat()).unwrap();
        let Mode::Export(out) = &cli.mode else { panic!("{cli:?}") };
        export_set(&cli, out)
    }

    /// An export where a plug-in couldn't be made fails and names it and its track, also one the last
    /// scan still had, or with scanning off (#1564); `--skip-missing` goes on without it. The first
    /// scan is waited for before anything is called missing (#1565).
    #[test]
    fn an_export_names_the_plug_in_that_didnt_load() {
        let dir = crate::test_dir::TestDir::new("export-1564");
        let mut s = model::Song::empty();
        let t = s.add_track(model::TrackKind::Midi, 0);
        s.tracks[t].name = "Strings".into();
        s.tracks[t].arrangement.push(model::ArrClip::new(0.0, 1.0, model::Clip::midi("c", [0, 0, 0], 1.0)));
        let waited = || plugins::WAITED_FOR_LIST.with(|n| n.get());
        let run = |s: &model::Song, more: &[&str]| exported(&dir, "song.ablecraft", &serde_json::to_string(s).unwrap(), more);
        let said = run(&s, &[]);
        assert!(said.as_ref().is_ok_and(|x| !x.contains("not all")) && waited() == 0, "{said:?}");
        let mut d = s.device("stereo_utility").unwrap();
        (d.kind, d.plugin) = ("clap:test.gone-1564".into(), Some(model::PluginTag { name: "Gone Synth".into(), vendor: String::new(), format: "CLAP".into() }));
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![model::Chain { devices: vec![d.clone()], ..Default::default() }];
        for dev in [d.clone(), rack] {
            s.tracks[t].devices = vec![dev];
            let before = waited();
            let e = run(&s, &[]).unwrap_err();
            assert!(e.contains("Gone Synth") && e.contains("on Strings"), "{e}");
            assert_eq!(waited(), before + 1, "the first scan is waited for");
            assert!(run(&s, &["--skip-missing"]).is_ok_and(|x| x.starts_with("exported")));
        }
        // (switched off, it isn't missed)
        d.on = false;
        s.tracks[t].devices = vec![d];
        assert!(run(&s, &[]).is_ok());
    }

    /// A Live Set is exported as it is opened in the window (#1566).
    #[test]
    fn an_export_takes_a_live_set() {
        let dir = crate::test_dir::TestDir::new("export-1566");
        let set = r#"<Ableton><LiveSet><Tracks><MidiTrack Id="1"><Name><EffectiveName Value="Keys"/></Name><DeviceChain/></MidiTrack></Tracks></LiveSet></Ableton>"#;
        let said = exported(&dir, "Song.als", set, &[]);
        assert!(said.as_ref().is_ok_and(|s| s.starts_with("exported")) && dir.join("mix.wav").is_file(), "{said:?}");
        assert!(exported(&dir, "Broken.als", "<Ableton>", &[]).is_err());
    }

    /// Only a sample that plays in the arrangement holds an export up: not one of an old take, a
    /// Session clip, a clip switched off or a frozen track's original (#1567).
    #[test]
    fn an_export_misses_only_what_would_play() {
        let dir = crate::test_dir::TestDir::new("export-1567");
        let clip = |name: &str| {
            let mut c = model::Clip::midi(name, [0, 0, 0], 1.0);
            c.audio = Some(model::AudioRef { path: dir.join(name).to_string_lossy().into(), data: None });
            c
        };
        let run = |s: &model::Song| exported(&dir, "song.ablecraft", &serde_json::to_string(s).unwrap(), &[]);
        let mut s = model::Song::empty();
        let t = s.add_track(model::TrackKind::Audio, 0);
        engine::write_render(&[0.1; 9_600], &dir.join("here.wav").to_string_lossy(), 48_000).unwrap();
        let placed = |c: model::Clip| model::ArrClip::new(0.0, 1.0, c);
        let mut original = s.tracks[t].clone();
        original.arrangement = vec![placed(clip("original.wav"))];
        let track = &mut s.tracks[t];
        track.arrangement = vec![placed(clip("here.wav")), model::ArrClip::new(1.0, 1.0, model::Clip { active: false, ..clip("off.wav") })];
        track.slots = vec![Some(clip("slot.wav"))];
        track.takes = vec![model::TakeLane { clips: vec![placed(clip("take.wav"))], ..Default::default() }];
        track.frozen = Some(Box::new(original));
        let said = run(&s);
        assert!(said.is_ok(), "{said:?}");
        s.tracks[t].arrangement[1].clip.active = true;
        let e = run(&s).unwrap_err();
        assert!(e.contains("off.wav") && !["original", "slot", "take"].iter().any(|n| e.contains(&format!("{n}.wav"))), "{e}");
        // a device that is off - on its own, in a rack that is, or in a rack that isn't - with its sample
        // gone; on, it is asked for
        s.tracks[t].arrangement[1].clip.active = false;
        let m = s.add_track(model::TrackKind::Midi, 1);
        let mut sampler = s.device("sampler").unwrap();
        sampler.sample = clip("device.wav").audio;
        for (rack_on, on) in [(None, false), (Some(false), true), (Some(true), false), (None, true), (Some(true), true)] {
            let mut d = sampler.clone();
            d.on = on;
            if let Some(rack_on) = rack_on {
                let mut rack = s.device("rack").unwrap();
                (rack.on, rack.chains) = (rack_on, vec![model::Chain { devices: vec![d], ..Default::default() }]);
                d = rack;
            }
            s.tracks[m].devices = vec![d];
            let said = run(&s);
            if on && rack_on != Some(false) {
                assert!(said.as_ref().is_err_and(|e| e.contains("device.wav")), "in a rack {rack_on:?}, on {on}: {said:?}");
            } else {
                assert!(said.is_ok(), "in a rack {rack_on:?}, on {on}: {said:?}");
            }
        }
    }

    /// What is muted holds no export up: a track, those in a muted group, a rack's chain, a drum pad -
    /// unless another track listens to it - nor what lies outside `--loop`; a plug-in there isn't
    /// missed afterwards either (#1591).
    #[test]
    fn an_export_misses_nothing_that_is_muted() {
        let dir = crate::test_dir::TestDir::new("export-1591");
        let gone = || Some(model::AudioRef { path: dir.join("gone1591.wav").to_string_lossy().into(), data: None });
        let run = |s: &model::Song, more: &[&str]| exported(&dir, "song.ablecraft", &serde_json::to_string(s).unwrap(), more);
        let clip = || {
            let mut c = model::Clip::midi("old", [0, 0, 0], 1.0);
            c.audio = gone();
            model::ArrClip::new(0.0, 1.0, c)
        };
        let base = || {
            let mut s = model::Song::empty();
            let t = s.add_track(model::TrackKind::Audio, 0);
            s.tracks[t].name = "Old idea".into();
            s.add_track(model::TrackKind::Audio, 1);
            s
        };
        let check = |s: &model::Song, ok: bool, what: &str| {
            let said = run(s, &[]);
            assert_eq!(said.is_ok(), ok, "{what}: {said:?}");
        };
        let mut s = base();
        s.tracks[0].arrangement = vec![clip()];
        check(&s, false, "heard");
        s.tracks[0].mute = true;
        check(&s, true, "muted");
        let mut plug = s.device("stereo_utility").unwrap();
        (plug.kind, plug.plugin) = ("clap:test.gone-1591".into(), Some(model::PluginTag { name: "Gone Synth".into(), vendor: String::new(), format: "CLAP".into() }));
        s.tracks[0].devices = vec![plug];
        check(&s, true, "its plug-in");
        s.tracks[0].mute = false;
        s.tracks[0].arrangement.clear();
        check(&s, false, "the plug-in heard");
        // another track hears it
        let mut s = base();
        (s.tracks[0].arrangement, s.tracks[0].mute) = (vec![clip()], true);
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(s.tracks[0].uid);
        s.tracks[1].devices = vec![comp];
        check(&s, false, "muted, a sidechain");
        s.tracks[1].devices.clear();
        s.tracks[1].input = model::track_tag(0, &s.tracks[0]);
        check(&s, false, "muted, an input");
        // in a muted group, with and without a send of its own
        let mut s = base();
        s.tracks[0].arrangement = vec![clip()];
        s.tracks[1].is_group = true;
        s.tracks[1].mute = true;
        s.tracks[0].group = Some(s.tracks[1].uid);
        check(&s, true, "in a muted group");
        s.tracks[0].sends = vec![0.5];
        check(&s, false, "in a muted group, sent to a return");
        // another one soloed, or a return; its send to one that is, and one that listens to it; Solo as Cue
        // (#1747)
        let mut s = base();
        s.tracks[0].arrangement = vec![clip()];
        s.tracks[1].solo = true;
        check(&s, true, "another track soloed");
        s.tracks[0].sends = vec![0.5];
        check(&s, true, "another track soloed, sent to a return that isn't");
        s.cue_mode = true;
        check(&s, false, "Solo as Cue");
        s.cue_mode = false;
        s.tracks[0].solo = true;
        check(&s, false, "both soloed");
        (s.tracks[0].solo, s.tracks[1].solo) = (false, false);
        s.returns = vec![model::Track { uid: 99_000, solo: true, ..s.master.clone() }];
        check(&s, false, "sent to the soloed return");
        s.tracks[0].sends = vec![0.0];
        check(&s, true, "a return soloed it sends nothing to");
        s.returns.clear();
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(s.tracks[0].uid);
        (s.tracks[1].devices, s.tracks[1].solo) = (vec![comp], true);
        check(&s, false, "the soloed one's sidechain");
        // a rack's chain, a drum pad
        let mut s = base();
        let t = s.add_track(model::TrackKind::Midi, 0);
        let mut sampler = s.device("sampler").unwrap();
        sampler.sample = gone();
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![model::Chain { devices: vec![sampler], ..Default::default() }];
        let mut kit = s.device("drum_kit").unwrap();
        kit.pads = vec![None; fx::KIT_PADS];
        kit.pad_mix = vec![model::PadMix::default(); fx::KIT_PADS];
        kit.pads[36] = gone();
        for muted in [false, true] {
            rack.chains[0].mute = muted;
            kit.pad_mix[36].mute = muted;
            for d in [&rack, &kit] {
                s.tracks[t].devices = vec![d.clone()];
                check(&s, muted, &format!("{} muted {muted}", d.kind));
            }
        }
        // (or the others soloed - #1782)
        rack.chains[0].mute = false;
        kit.pad_mix[36].mute = false;
        rack.chains.push(model::Chain::default());
        for (other, own) in [(true, false), (true, true), (false, false)] {
            (rack.chains[1].solo, kit.pad_mix[38].solo) = (other, other);
            (rack.chains[0].solo, kit.pad_mix[36].solo) = (own, own);
            for d in [&rack, &kit] {
                s.tracks[t].devices = vec![d.clone()];
                check(&s, other && !own, &format!("{}: another soloed {other}, itself {own}", d.kind));
            }
        }
        // outside the loop
        let mut s = base();
        s.tracks[0].arrangement = vec![clip()];
        for (from, ok) in [(0.0, false), (0.5, false), (1.0, true)] {
            (s.loop_start, s.loop_len) = (from, 4.0);
            let said = run(&s, &["--loop"]);
            assert_eq!(said.is_ok(), ok, "a loop from {from}: {said:?}");
        }
    }

    /// `--export` and `--make-demo3` of a Set with a device that crashes, or gives sound that is no
    /// number, name it and its track and fail; the file is there, without that part. They said all was
    /// well (#1487).
    #[test]
    fn an_export_says_what_crashed() {
        use plugins::stand_in;
        stand_in::register();
        let dir = crate::test_dir::TestDir::new("export-1487");
        for (state, says) in [(&b"plays"[..], None), (stand_in::BREAKS, Some("crashed")), (stand_in::NO_NUMBER, Some("broken sound"))] {
            let mut s = model::Song::empty();
            let t = s.add_track(model::TrackKind::Audio, 0);
            s.tracks[t].name = "Strings".into();
            let mut c = model::Clip::midi("tone", [0, 0, 0], 4.0);
            let tone: Vec<f32> = (0..96_000).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
            let wav = dir.join("tone.wav").to_string_lossy().to_string();
            engine::write_render(&tone, &wav, 48_000).unwrap();
            c.audio = Some(model::AudioRef { path: wav, data: None });
            s.tracks[t].arrangement.push(model::ArrClip::new(0.0, 4.0, c));
            let mut d = s.device("stereo_utility").unwrap();
            (d.kind, d.state) = (stand_in::ID.into(), Some(state.to_vec()));
            s.tracks[t].devices = vec![d];
            let set = dir.join("song.ablecraft").to_string_lossy().to_string();
            std::fs::write(&set, serde_json::to_string(&s).unwrap()).unwrap();
            let out = dir.join("mix.wav").to_string_lossy().to_string();
            // (the stand-in is in no list of plug-ins here)
            let cli = p(&["--export", &out, &set, "--skip-missing"]).unwrap();
            let folder = dir.join("demo").to_string_lossy().to_string();
            for r in [export_set(&cli, &out), write_demo3(&folder, &s)] {
                match says {
                    None => assert!(r.as_ref().is_ok_and(|said| !said.contains("not all")), "{r:?}"),
                    Some(what) => assert!(r.as_ref().is_err_and(|e| e.contains(what) && e.contains("on Strings")), "{what}: {r:?}"),
                }
            }
            assert!(std::path::Path::new(&out).is_file() && dir.join("demo/AbleCraft 3-Minute Demo.m4a").is_file(), "written");
        }
        // (an error of either ends the program with code 1)
        let main = repo_text("src/main.rs").expect("this file");
        for call in [concat!("match export_", "set(&cli, out) {"), concat!("match write_", "demo3(dir, &demo_song3::song()) {")] {
            let arm: String = main.split(call).nth(1).unwrap_or_else(|| panic!("{call}")).split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(arm.starts_with(concat!("Ok(said) => say", "(said), Err(e) => fail(e),")), "{call}");
        }
    }

    /// Several Sets named: the first opens and the others are said in the window, however it came to
    /// open (#1397); one alone says nothing more. A Live Set opens this way too.
    #[test]
    fn sets_that_dont_open_are_said() {
        let dir = crate::test_dir::TestDir::new("sets-1397");
        let sets: Vec<PathBuf> = ["a1397", "b1397", "c1397"].map(|n| dir.join(format!("{n}.ablecraft"))).into();
        for s in &sets {
            std::fs::write(s, serde_json::to_string(&model::Song::empty()).unwrap()).unwrap();
        }
        let live = dir.join("live1397.als");
        std::fs::write(&live, r#"<Ableton><LiveSet><Tracks><MidiTrack Id="1"><Name><EffectiveName Value="From Live"/></Name><DeviceChain/></MidiTrack></Tracks></LiveSet></Ableton>"#).unwrap();
        let open = |sets: &[PathBuf]| window_app(&eframe::CreationContext::_new_kittest(egui::Context::default()), None, sets, false);
        let a = open(&sets);
        assert!(a.path.as_ref() == Some(&sets[0]) && a.status.contains("a1397"), "{}", a.status);
        assert!(a.status.contains("b1397.ablecraft") && a.status.contains("c1397.ablecraft"), "{}", a.status);
        assert!(!open(&sets[..1]).status.contains("1397.ablecraft."), "one alone");
        let a = open(&[live, sets[1].clone()]);
        assert!(a.song.tracks[0].name == "From Live" && a.path.is_none() && a.status.contains("b1397"), "{}", a.status);
        // (every window is made by this)
        let main = repo_text("src/main.rs").expect("this file");
        assert_eq!(main.matches(concat!("app::App::", "new(")).count(), 1, "in window_app alone");
    }

    /// A Set whose name isn't valid text is opened as it is named; an option or an option's value
    /// that isn't is a normal error (#1303).
    #[test]
    fn a_name_that_isnt_text_is_no_crash() {
        use std::ffi::OsString;
        #[cfg(unix)]
        let odd = |before: &str| {
            use std::os::unix::ffi::OsStringExt;
            OsString::from_vec([before.as_bytes(), b"caf\xe9.ablecraft"].concat())
        };
        #[cfg(windows)]
        let odd = |before: &str| {
            use std::os::windows::ffi::OsStringExt;
            let wide: Vec<u16> = before.encode_utf16().chain([0xD800]).chain(".ablecraft".encode_utf16()).collect();
            OsString::from_wide(&wide)
        };
        assert!(odd("").to_str().is_none());
        let sets = |a: Vec<OsString>| parse_args(a).map(|c| c.sets);
        assert_eq!(sets(vec![odd("")]), Ok(vec![PathBuf::from(odd(""))]));
        assert_eq!(sets(vec!["--export".into(), "out.wav".into(), odd("")]), Ok(vec![PathBuf::from(odd(""))]));
        assert!(sets(vec!["--mcp".into(), odd("")]).is_err_and(|e| e.contains("isn't valid text")));
        assert!(sets(vec![odd("--")]).is_err_and(|e| e.contains("unknown option")));
        // and the program itself reads its line that way
        let main = include_str!("main.rs");
        let (read, crashes) = (concat!("parse_args(std::env::", "args_os()"), concat!("std::env::", "args()"));
        assert!(main.contains(read) && !main.contains(crashes));
    }

    /// Every argument is read before anything runs: a Set after --export is the one exported
    /// (#88); an option never takes another option as its value (#185); typos and a missing
    /// value are errors (#92); every Set named is kept (#187); --loop asks for the loop (#300).
    #[test]
    fn arguments_are_read_whole() {
        let c = p(&["--export", "out.wav", "song.ablecraft"]).unwrap();
        assert_eq!(c.mode, Mode::Export("out.wav".into()));
        assert_eq!(c.sets, vec![PathBuf::from("song.ablecraft")]);
        assert!(!c.loop_only, "the whole arrangement by default");
        assert!(p(&["--export", "o.wav", "--loop"]).unwrap().loop_only);
        let c = p(&["--export", "--demo3"]).unwrap();
        assert_eq!(c.mode, Mode::Export("export.wav".into()), "--demo3 is not the file name");
        assert!(c.demo3);
        assert!(p(&["--screenshoot", "x.png"]).is_err(), "a typo is refused");
        assert!(p(&["--screenshot"]).is_err(), "a missing value is refused");
        assert!(p(&["--control", "--arrangement"]).is_err());
        assert!(p(&["-psn_0_1234"]).unwrap().sets.is_empty(), "the Finder's argument is ignored");
        assert_eq!(p(&["a.ablecraft", "b.ablecraft"]).unwrap().sets.len(), 2);
        assert!(p(&["--export", "a.wav", "--docs"]).is_err(), "one mode at a time");
    }

    /// The error for two modes at once names every mode, and the usage lists --help (#556).
    #[test]
    fn the_two_modes_error_names_every_mode() {
        let e = p(&["--docs", "--stress"]).unwrap_err();
        for m in ["--export", "--docs", "--mcp", "--mcp-stdio", "--make-demo", "--make-demo3", "--stress", "--profile", "--bench", "--help", "--version", "--licences"] {
            assert!(e.contains(m), "{m} named: {e}");
        }
        assert!(super::USAGE.contains("--help"));
    }

    /// Options the chosen mode wouldn't use are refused, not passed over (#555).
    #[test]
    fn options_that_dont_apply_are_refused() {
        assert!(p(&["--loop"]).is_err(), "--loop without --export");
        assert!(p(&["--demo3"]).is_err());
        assert!(p(&["--export", "o.wav", "--demo3", "song.ablecraft"]).is_err(), "a Set and the demo");
        assert!(p(&["a.ablecraft", "b.ablecraft", "--export", "mix.wav"]).is_err(), "two Sets to one export");
        assert!(p(&["--stress", "--screenshot", "x.png"]).is_err());
        assert!(p(&["--bench", "--control", "0"]).is_err());
        assert!(p(&["--docs", "d", "--arrangement"]).is_err());
        // a Set named after a report option is never taken for the report's name (#687)
        for opt in ["--profile", "--bench", "--stress"] {
            assert!(p(&[opt, "a.ablecraft"]).is_err(), "{opt} a.ablecraft");
            assert!(p(&[opt, "song.als"]).is_err(), "{opt} song.als");
            assert!(p(&[opt, "r.md", "a.ablecraft"]).is_err(), "{opt} r.md a.ablecraft");
            assert!(p(&[opt, "r.md"]).is_ok() && p(&[opt, "R.TXT"]).is_ok() && p(&[opt]).is_ok(), "{opt}'s own report names");
        }
        // (what does fit)
        assert!(p(&["a.ablecraft", "--arrangement", "--screenshot", "x.png", "--control", "0"]).is_ok());
        assert!(p(&["--export", "o.wav", "--loop", "a.ablecraft"]).is_ok());
        assert!(p(&["--help", "--loop"]).is_ok(), "help is always shown");
    }

    /// A window launch and --mcp don't turn the logs over before they know they run on their own
    /// (a launch handing its Sets over, an MCP bridge - #688); the long runs log from the start.
    #[test]
    fn only_runs_of_their_own_turn_the_logs_over() {
        assert!(!logs_from_the_start(&Mode::Window), "a window launch waits for the claim");
        assert!(!logs_from_the_start(&Mode::Mcp(None)), "--mcp waits until it serves on its own");
        for m in [Mode::Version, Mode::Help, Mode::McpStdio, Mode::Export("x.wav".into()), Mode::Docs("d".into())] {
            assert!(!logs_from_the_start(&m), "{m:?} never logs to the files");
        }
        assert!(logs_from_the_start(&Mode::Stress(None)), "a long run logs from the start");
    }

    /// An export name with an unknown ending is refused, not written as WAV (#301).
    #[test]
    fn export_names_must_say_a_format() {
        assert!(export_format("mix.flc").is_err());
        assert!(export_format("mix.mp4").is_err());
        assert!(export_format("mix.wav").is_ok() && export_format("mix.m4a").is_ok() && export_format("mix.aif").is_ok());
    }
}

#[cfg(test)]
mod report_tests {
    /// A report that can't be written is said to have failed (the long runs then exit with 1),
    /// not passed over (#186).
    #[test]
    fn an_unwritable_report_fails() {
        let dir = crate::test_dir::TestDir::new("report");
        let mut screen = vec![];
        let good = super::give_report(&Some(dir.join("r.md").to_string_lossy().to_string()), "ok", &mut screen);
        let bad = super::give_report(&Some(dir.join("no folder").join("r.md").to_string_lossy().to_string()), "ok", &mut screen);
        assert!(good && !bad);
        assert!(super::give_report(&None, "printed only", &mut screen));
        let shown = String::from_utf8(screen).unwrap();
        assert!(shown.starts_with("ok\nwritten to ") && shown.ends_with("\nok\nprinted only\n"), "{shown}");
    }

    /// A report shown on a pipe that closes early is in its file all the same, and nothing the command
    /// line prints ends the program there (#1653).
    #[test]
    fn a_closed_pipe_loses_no_report() {
        /// A pipe nobody reads; whether the file was there by the first thing written.
        struct Closed(std::path::PathBuf, Option<bool>);
        impl std::io::Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                self.1.get_or_insert(self.0.is_file());
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
        }
        let dir = crate::test_dir::TestDir::new("report-pipe");
        let file = dir.join("r.md");
        let mut pipe = Closed(file.clone(), None);
        assert!(super::give_report(&Some(file.to_string_lossy().to_string()), "measured", &mut pipe));
        assert_eq!(pipe.1, Some(true), "the file first");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "measured");
        // (in the program's own text: what it says, and what it complains of - #1824)
        for (file, lines) in [("src/main.rs", 500), ("src/app.rs", 5_000), ("src/bin/ablecraft-cli.rs", 50)] {
            let text = crate::test_dir::program_text(file).expect("the program's own text");
            assert!(text.lines().count() > lines, "{file}");
            assert_eq!(text.matches("println!(").count(), 0, "{file}: printed past `say` and `complain`");
        }
    }

    /// ABLECRAFT_GRAPHICS is read in any case and knows the renderers' names; another value is
    /// said, and the Graphics setting decides (#188).
    #[test]
    fn the_graphics_variable_is_read_in_any_case() {
        use super::graphics_choice as g;
        assert_eq!(g(Some("WGPU"), || false), (true, true));
        assert_eq!(g(Some(" Vulkan "), || false), (true, true));
        assert_eq!(g(Some("OpenGL"), || true), (false, true));
        assert_eq!(g(Some("vulkn"), || true), (true, false), "a typo: the setting's DirectX");
        assert_eq!(g(Some("vulkn"), || false), (false, false));
        assert_eq!(g(None, || true), (true, true));
    }

    /// The Graphics setting goes back to OpenGL only when it chose DirectX and DirectX failed
    /// to start, outside screenshot runs (#553).
    #[test]
    fn only_a_failed_directx_start_by_the_setting_resets_it() {
        use super::reset_graphics as r;
        // (env set, known, wgpu, screenshot run, the error is the renderer's)
        assert!(r(false, true, true, false, true), "no variable: the setting chose it");
        assert!(r(true, false, true, false, true), "an unknown value leaves it to the setting");
        assert!(!r(true, true, true, false, true), "ABLECRAFT_GRAPHICS=wgpu chose it, not the setting");
        assert!(!r(false, true, false, false, true), "OpenGL was in use");
        assert!(!r(false, true, true, true, true), "a screenshot run");
        assert!(!r(false, true, true, false, false), "another window error");
    }
}
