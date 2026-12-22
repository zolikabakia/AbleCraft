//! `ablecraft-cli`: AbleCraft's command-line modes from a Windows console (#839).
//!
//! `ablecraft.exe` is a window program (#800: as a console program Windows opened a command
//! window beside it on every start). cmd and PowerShell decide from a program's kind, before it
//! runs, whether to wait for it: a window program is not waited for, so `ablecraft --stress`
//! returned at once and its exit code was lost. This small console program runs the AbleCraft
//! beside it with the same arguments, passes its output and input through, waits for it and ends
//! with its exit code. Elsewhere (Linux, macOS) `ablecraft` itself is used.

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

fn main() -> ExitCode {
    let me = std::env::current_exe().unwrap_or_default();
    let Some(app) = app_beside(&me).filter(|p| p.exists()) else {
        eprintln!("ablecraft-cli: AbleCraft isn't beside it ({})", app_beside(&me).map(|p| p.display().to_string()).unwrap_or_else(|| me.display().to_string()));
        return ExitCode::from(2);
    };
    // (standard input, output and error are the console's, handed to AbleCraft as they are)
    match Command::new(&app).args(std::env::args_os().skip(1)).status() {
        Ok(st) => match st.code() {
            Some(c) => ExitCode::from(u8::try_from(c).unwrap_or(1)),
            None => ExitCode::from(1),
        },
        Err(e) => {
            eprintln!("ablecraft-cli: couldn't start {}: {e}", app.display());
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
}
