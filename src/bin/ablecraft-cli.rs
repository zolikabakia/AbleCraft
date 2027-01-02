//! `ablecraft-cli`: AbleCraft's command-line modes from a Windows console (#839).
//!
//! `ablecraft.exe` is a window program (#800: as a console program Windows opened a command
//! window beside it on every start). cmd and PowerShell decide from a program's kind, before it
//! runs, whether to wait for it: a window program is not waited for, so `ablecraft --stress`
//! returned at once and its exit code was lost. This small console program runs the AbleCraft
//! beside it with the same arguments, passes its output and input through, waits for it and ends
//! with its exit code - and ends it with itself (Ctrl+C, a closed console) when it works without
//! a window (#1086). Elsewhere (Linux, macOS) `ablecraft` itself is used.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The AbleCraft program beside the cli program at `me`: its own name without the "-cli" end
/// (`ablecraft-cli.exe` beside `ablecraft.exe`, as installed;
/// `AbleCraft-0.3.0-windows-x64-cli.exe` beside `AbleCraft-0.3.0-windows-x64.exe`, as
/// downloaded).
fn app_beside(me: &Path) -> Option<PathBuf> {
    let stem = me.file_stem()?.to_str()?;
    let base = stem.strip_suffix("-cli").or_else(|| stem.strip_suffix("-CLI"))?;
    let name = match me.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{base}.{ext}"),
        None => base.to_string(),
    };
    Some(me.with_file_name(name))
}

/// AbleCraft's modes without a window: with one of these, nobody sees it still running once this
/// program is gone.
const WINDOWLESS: [&str; 9] = ["--export", "--docs", "--mcp", "--mcp-stdio", "--make-demo", "--make-demo3", "--stress", "--profile", "--bench"];

/// Ends `child` when this program ends, however it ends: a job object whose processes Windows
/// ends with its last handle, which is this program's. (`ablecraft.exe` is a window program and
/// gets no Ctrl+C from the console: an export or a stress run went on unseen - #1086.) The
/// programs `child` starts are left out of the job. `false` when Windows refuses.
#[cfg(windows)]
fn end_with_me(child: &std::process::Child) -> bool {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(security: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(job: *mut c_void, class: i32, info: *const c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
    }
    /// JOBOBJECT_EXTENDED_LIMIT_INFORMATION: only the limit flags are used, the rest is zero.
    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        times: [i64; 2],
        flags: u32,
        working_set: [usize; 2],
        processes: u32,
        affinity: usize,
        classes: [u32; 2],
        io: [u64; 6],
        memory: [usize; 4],
    }
    const EXTENDED_LIMITS: i32 = 9;
    const SILENT_BREAKAWAY_OK: u32 = 0x1000;
    const KILL_ON_JOB_CLOSE: u32 = 0x2000;
    let limits = Limits { flags: KILL_ON_JOB_CLOSE | SILENT_BREAKAWAY_OK, ..Default::default() };
    // SAFETY: a new job of this program's own, told its limits from a struct of the layout it
    // asks for, and the handle of a child this program holds. The job's handle is never closed
    // here: Windows closes it when this program ends, and that ends the child
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        !job.is_null()
            && SetInformationJobObject(job, EXTENDED_LIMITS, (&raw const limits).cast(), size_of::<Limits>() as u32) != 0
            && AssignProcessToJobObject(job, child.as_raw_handle().cast()) != 0
    }
}

/// (Elsewhere Ctrl+C reaches the child itself.)
#[cfg(not(windows))]
fn end_with_me(_child: &std::process::Child) -> bool {
    true
}

/// A line on the error output; a closed one is no error (as AbleCraft's own `complain` - #1824).
fn complain(line: std::fmt::Arguments) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{line}");
}

fn main() -> ExitCode {
    let me = std::env::current_exe().unwrap_or_default();
    let Some(app) = app_beside(&me).filter(|p| p.exists()) else {
        complain(format_args!("ablecraft-cli: AbleCraft isn't beside it ({})", app_beside(&me).map(|p| p.display().to_string()).unwrap_or_else(|| me.display().to_string())));
        return ExitCode::from(2);
    };
    // (standard input, output and error are the console's, handed to AbleCraft as they are)
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let unseen = args.iter().any(|a| WINDOWLESS.iter().any(|w| a == w));
    let run = Command::new(&app).args(args).spawn().and_then(|mut child| {
        // (a window with an unsaved Set stays open: it isn't ended with the console)
        if unseen && !end_with_me(&child) {
            complain(format_args!("ablecraft-cli: Ctrl+C here won't stop AbleCraft (Task Manager does)"));
        }
        child.wait()
    });
    match run {
        Ok(st) => match st.code() {
            Some(c) => ExitCode::from(u8::try_from(c).unwrap_or(1)),
            None => ExitCode::from(1),
        },
        Err(e) => {
            complain(format_args!("ablecraft-cli: couldn't start {}: {e}", app.display()));
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::app_beside;
    use std::path::Path;

    #[test]
    fn it_finds_the_ablecraft_beside_it() {
        assert_eq!(app_beside(Path::new("C:/Program Files/AbleCraft/ablecraft-cli.exe")).unwrap(), Path::new("C:/Program Files/AbleCraft/ablecraft.exe"));
        assert_eq!(app_beside(Path::new("D:/dl/AbleCraft-0.3.0-windows-x64-cli.exe")).unwrap(), Path::new("D:/dl/AbleCraft-0.3.0-windows-x64.exe"));
        assert_eq!(app_beside(Path::new("/opt/ablecraft-cli")).unwrap(), Path::new("/opt/ablecraft"));
        assert!(app_beside(Path::new("C:/x/other.exe")).is_none());
    }

    /// The modes without a window are the ones AbleCraft's own argument check names (but those
    /// that only print and end).
    #[test]
    fn it_knows_the_modes_without_a_window() {
        let main = include_str!("../main.rs");
        let line = main.lines().find(|l| l.contains("Err(\"give one of --export")).expect("the list in main.rs");
        let named: Vec<&str> = line.split([' ', ',']).filter(|w| w.starts_with("--") && !["--help", "--version", "--licences"].contains(w)).collect();
        assert_eq!(named, super::WINDOWLESS);
    }

    /// A child tied to a program ends when that program is ended, as Ctrl+C ends it (#1086).
    /// (This test program run again as the parent, which starts a child that lasts and waits.)
    #[cfg(windows)]
    #[test]
    fn the_child_ends_with_the_program() {
        use std::io::BufRead;
        use std::process::{Command, Stdio};
        const PARENT: &str = "ABLECRAFT_CLI_TEST_PARENT";
        if std::env::var_os(PARENT).is_some() {
            let mut c = Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
            println!("child {} {}", c.id(), super::end_with_me(&c));
            let _ = c.wait();
            return;
        }
        let me = std::env::current_exe().unwrap();
        let mut parent = Command::new(me).args(["--exact", "tests::the_child_ends_with_the_program", "--nocapture"]).env(PARENT, "1").stdout(Stdio::piped()).spawn().unwrap();
        let line = std::io::BufReader::new(parent.stdout.take().unwrap()).lines().map_while(Result::ok).find(|l| l.contains("child ")).expect("the child's id");
        let words: Vec<&str> = line.split("child ").nth(1).unwrap().split(' ').collect();
        assert_eq!(words[1].trim(), "true", "tied");
        let runs = || {
            let o = Command::new("tasklist").args(["/FI", &format!("PID eq {}", words[0]), "/NH"]).output().unwrap();
            String::from_utf8_lossy(&o.stdout).to_lowercase().contains("ping")
        };
        assert!(runs(), "it runs while the program does");
        parent.kill().unwrap();
        let _ = parent.wait();
        let ended = (0..50).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            !runs()
        });
        assert!(ended, "it went on after the program ended");
    }
}
