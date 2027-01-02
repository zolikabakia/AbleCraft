//! Gives the Windows program its icon: `assets/icon/ablecraft.res` (the icon in every size, a
//! compiled Windows resource made with the icon by `shots/make_icon.py`) is handed straight to
//! the Microsoft linker, which builds it into ablecraft.exe - no extra crates needed. Other
//! systems take their icon from the window (and, on Linux, from the installed
//! `ablecraft.desktop` entry and icons: see BUILDING.md).
//!
//! It also works out the version the program shows (see `version`) and gathers the licence texts
//! of everything borrowed (see `licences`).
//!
//! (It used to also write the MP3 standard's tables for AbleCraft's own MP3 encoder; MP3 files
//! are now written by craft-audio, and that encoder and its tables were removed.)

use std::path::{Path, PathBuf};
use std::process::Command;

/// One git command's output in `dir`, trimmed (None when git isn't there or fails).
fn git(dir: &str, args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).current_dir(dir).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The version the program shows (`ABLECRAFT_VERSION` in the code): major.minor from Cargo.toml,
/// then the number of commits in the history, so every new commit on main is a higher version
/// with nobody editing a number - the same rule as `tools/version.sh`, which the packaging
/// scripts use. ABLECRAFT_VERSION set in the environment wins; without git, in a folder that is
/// only part of a repository, or in a shallow clone (whose count would be wrong), the version in
/// Cargo.toml.
fn version(dir: &str) -> String {
    println!("cargo:rerun-if-env-changed=ABLECRAFT_VERSION");
    if let Ok(v) = std::env::var("ABLECRAFT_VERSION")
        && !v.trim().is_empty()
    {
        return v.trim().to_string();
    }
    let base = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    // (each only when it is there, as a missing file watched reruns every build)
    for f in watched(dir) {
        println!("cargo:rerun-if-changed={}", f.display());
    }
    counted(dir, &base)
}

/// What a new commit, a new branch or a fuller history changes: HEAD, the branch refs, the packed
/// refs and - in a shallow clone - the list of where it stops, gone once it is made whole (#1183).
pub fn watched(dir: &str) -> Vec<PathBuf> {
    let Some(git_dir) = own_git_dir(dir) else { return vec![] };
    // (in a linked worktree the branch refs and packed refs live in the shared git folder, not
    // the worktree's own, whose HEAD names the branch and doesn't change on a commit: watched
    // there, a new commit never ran this again - #731)
    let common = git(dir, &["rev-parse", "--git-common-dir"]).map(|c| Path::new(dir).join(c));
    let common = common.unwrap_or_else(|| Path::new(&git_dir).to_path_buf());
    let mut v = vec![Path::new(&git_dir).join("HEAD"), common.join("refs/heads"), common.join("packed-refs"), common.join("shallow")];
    v.retain(|f| f.exists());
    v
}

/// The git folder of the repository `dir` is the top of: none when `dir` only lies inside one -
/// a source ZIP unpacked in a home folder kept in git counted that one's commits (#1191).
fn own_git_dir(dir: &str) -> Option<String> {
    git(dir, &["rev-parse", "--show-prefix"]).filter(|p| p.is_empty())?;
    git(dir, &["rev-parse", "--absolute-git-dir"])
}

/// `base` (Cargo.toml's version) with its last part the number of commits in `dir`'s own, whole
/// history; `base` itself without one.
pub fn counted(dir: &str, base: &str) -> String {
    if own_git_dir(dir).is_none() {
        return base.to_string();
    }
    if git(dir, &["rev-parse", "--is-shallow-repository"]).as_deref() != Some("false") {
        println!("cargo:warning=no full git history: the version stays {base}");
        return base.to_string();
    }
    match git(dir, &["rev-list", "--count", "HEAD"]) {
        Some(n) if !n.is_empty() => {
            let major_minor: Vec<&str> = base.split('.').take(2).collect();
            format!("{}.{n}", major_minor.join("."))
        }
        _ => base.to_string(),
    }
}

/// Whether a file's name says it is a licence, copyright or notice text.
fn is_licence_name(name: &str) -> bool {
    let n = name.to_lowercase();
    !n.ends_with(".rs") && ["license", "licence", "copying", "notice", "unlicense", "copyright", "ofl"].iter().any(|w| n.starts_with(w))
}

/// Every licence text under `dir` (at any depth), in order of path.
fn licence_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(list) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if p.is_dir() {
            licence_files(&p, out);
        } else if is_licence_name(&name) || p.parent().and_then(Path::file_name).is_some_and(|f| f == "licenses") {
            out.push(p);
        }
    }
}

/// One text with everything the borrowed code's licences ask to come with a copy: AbleCraft's own
/// licence, ATTRIBUTION.md, then every licence and notice in `vendor/` and the fonts', each once
/// with the names of what it covers. Built into the program (`crate::LICENCES`), so the single
/// .exe, the AppImage and every package carry it (#1189).
///
/// With it, what a build has to look at again: every file read, and each folder in `assets/` that holds
/// one (a font added brings its licence there) - Cargo.lock alone said nothing of them (#1657). So is the
/// whole folder of a library without one, for the day it gets it (#1825). `vendor/` itself isn't - Cargo
/// would go through its 45,000 files at every build: a loose licence added there on its own is noticed by
/// the test that compares what is built in with the folder.
pub fn licences(dir: &str) -> (String, Vec<PathBuf>) {
    let root = Path::new(dir);
    let read = |p: &Path| String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).replace("\r\n", "\n").trim().to_string();
    let rel = |p: &Path| p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/");
    let mut files = vec![];
    licence_files(&root.join("assets"), &mut files);
    let mut watch: Vec<PathBuf> = files.iter().filter_map(|f| f.parent()).map(Path::to_path_buf).collect();
    watch.dedup();
    let mut parts: Vec<PathBuf> = ["vendor", "vendor/crates"].iter().flat_map(|d| std::fs::read_dir(root.join(d)).into_iter().flatten().flatten().map(|e| e.path())).collect();
    parts.sort();
    let mut bare = vec![];
    for p in parts {
        if p.is_file() {
            files.push(p);
        } else if p.file_name().is_some_and(|n| n != "crates") {
            let had = files.len();
            licence_files(&p, &mut files);
            if files.len() == had {
                watch.push(p.clone());
                let toml = read(&p.join("Cargo.toml"));
                let field = |k: &str| toml.lines().find_map(|l| Some(l.strip_prefix(k)?.trim_start().strip_prefix('=')?.trim().trim_matches('"').to_string())).unwrap_or_default();
                bare.push(format!("{}: {} {}", rel(&p), field("license"), field("repository")));
            }
        }
    }
    watch.extend(files.iter().cloned());
    let mut texts: Vec<(String, Vec<String>)> = vec![];
    let mut at = std::collections::HashMap::new();
    for f in files {
        let text = read(&f);
        if text.is_empty() {
            continue;
        }
        let k = *at.entry(text.clone()).or_insert(texts.len());
        if k == texts.len() {
            texts.push((text, vec![]));
        }
        texts[k].1.push(rel(&f));
    }
    let rule = "=".repeat(80);
    let mut out = format!("AbleCraft\n\n{}\n\n{rule}\n{}\n", read(&root.join("LICENSE")), read(&root.join("ATTRIBUTION.md")));
    out.push_str(&format!("\n{rule}\nLibraries without a licence file of their own, with the licence they name (its text is below):\n\n{}\n", bare.join("\n")));
    for (text, whose) in texts {
        out.push_str(&format!("\n{rule}\n{}\n\n{text}\n", whose.join("\n")));
    }
    (out, watch)
}

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    println!("cargo:rustc-env=ABLECRAFT_VERSION={}", version(&dir));
    // (the libraries in vendor/ change with Cargo.lock)
    for f in ["Cargo.lock", "LICENSE", "ATTRIBUTION.md"] {
        println!("cargo:rerun-if-changed={f}");
    }
    let out = std::env::var("OUT_DIR").unwrap_or_default();
    let (texts, read) = licences(&dir);
    std::fs::write(Path::new(&out).join("licences.txt"), texts).expect("the licence texts are written");
    for f in &read {
        println!("cargo:rerun-if-changed={}", f.display());
    }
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
