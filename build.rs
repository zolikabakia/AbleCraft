//! Gives the Windows program its icon: `assets/icon/ablecraft.res` (the icon in every size, a
//! compiled Windows resource made with the icon by `shots/make_icon.py`) is handed straight to
//! the Microsoft linker, which builds it into ablecraft.exe - no extra crates needed. Other
//! systems take their icon from the window (and, on Linux, from the installed
//! `ablecraft.desktop` entry and icons: see BUILDING.md).
//!
//! It also works out the version the program shows (see `version`).
//!
//! (It used to also write the MP3 standard's tables for AbleCraft's own MP3 encoder; MP3 files
//! are now written by craft-audio, and that encoder and its tables were removed.)

use std::path::Path;
use std::process::Command;

/// One git command's output in `dir`, trimmed (None when git isn't there or fails).
fn git(dir: &str, args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).current_dir(dir).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The version the program shows (`ABLECRAFT_VERSION` in the code): major.minor from Cargo.toml,
/// then the number of commits in the history, so every new commit on main is a higher version
/// with nobody editing a number - the same rule as `tools/version.sh`, which the packaging
/// scripts use. ABLECRAFT_VERSION set in the environment wins; without git, or in a shallow
/// clone (whose count would be wrong), the version in Cargo.toml.
fn version(dir: &str) -> String {
    println!("cargo:rerun-if-env-changed=ABLECRAFT_VERSION");
    if let Ok(v) = std::env::var("ABLECRAFT_VERSION")
        && !v.trim().is_empty()
    {
        return v.trim().to_string();
    }
    let base = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let Some(git_dir) = git(dir, &["rev-parse", "--absolute-git-dir"]) else { return base };
    // (in a linked worktree the branch refs and packed refs live in the shared git folder, not
    // the worktree's own, whose HEAD names the branch and doesn't change on a commit: watched
    // there, a new commit never ran this again - #731)
    let common = git(dir, &["rev-parse", "--git-common-dir"]).map(|c| {
        let c = Path::new(&c);
        if c.is_absolute() { c.to_path_buf() } else { Path::new(dir).join(c) }
    });
    let common = common.unwrap_or_else(|| Path::new(&git_dir).to_path_buf());
    // (a new commit or branch runs this again: HEAD, the branch refs and the packed refs are
    // watched - each only when it is there, as a missing file watched reruns every build)
    let watched = [Path::new(&git_dir).join("HEAD"), common.join("refs/heads"), common.join("packed-refs")];
    for f in watched {
        if f.exists() {
            println!("cargo:rerun-if-changed={}", f.display());
        }
    }
    if git(dir, &["rev-parse", "--is-shallow-repository"]).as_deref() != Some("false") {
        println!("cargo:warning=no full git history: the version stays {base}");
        return base;
    }
    match git(dir, &["rev-list", "--count", "HEAD"]) {
        Some(n) if !n.is_empty() => {
            let major_minor: Vec<&str> = base.split('.').take(2).collect();
            format!("{}.{n}", major_minor.join("."))
        }
        _ => base,
    }
}

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    println!("cargo:rustc-env=ABLECRAFT_VERSION={}", version(&dir));
    let res = Path::new(&dir).join("assets").join("icon").join("ablecraft.res");
    // (the file watched when it is there; when it is missing, its folder - the file coming back
    // runs this script again (#591), where watching the missing file itself would run it on
    // every build)
    println!("cargo:rerun-if-changed=build.rs");
    if res.is_file() {
        println!("cargo:rerun-if-changed=assets/icon/ablecraft.res");
    } else {
        println!("cargo:rerun-if-changed=assets/icon");
    }
    if !target.contains("windows") {
        return;
    }
    // (said, not silently left out: a Windows program without its icon)
    if !target.contains("msvc") {
        println!("cargo:warning=AbleCraft gets its icon only from the Microsoft linker (an msvc target); this {target} build has none");
    } else if res.is_file() {
        println!("cargo:rustc-link-arg-bins={}", res.display());
    } else {
        println!("cargo:warning=assets/icon/ablecraft.res is missing: this build has no icon (make it with shots/make_icon.py)");
    }
}
