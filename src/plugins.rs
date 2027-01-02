//! Bridge to the vendored SoundCraft plug-in hosts (from the person's AudioCraft/SoundCraft
//! project, MIT OR Apache-2.0): third-party CLAP and VST3 plug-ins load as ordinary
//! [`soundcraft_dsp::Plugin`] devices, exactly like the built-ins, so the engine, the device
//! panel and the presets treat them the same way. Plug-in ids are `clap:<id>` / `vst3:<id>`.
//!
//! Instances are created on the UI thread (VST3 and CLAP expect activation there): every
//! creation path goes through the engine's `sync` or the browser, both on the UI thread.
//!
//! Tests never load the machine's real plug-ins: hosting is off under `cfg(test)` and the
//! hosts search an empty temporary folder. `ABLECRAFT_NO_PLUGIN_SCAN=1` turns hosting off;
//! `ABLECRAFT_PLUGIN_PATH` (a PATH-style list) replaces the standard plug-in folders.

use soundcraft_dsp::{Plugin, PluginInfo};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// Set once a hosted (CLAP/VST3) binary has been loaded into this process.
pub static HOSTED_LOADED: AtomicBool = AtomicBool::new(false);

/// Hosting of third-party plug-ins is off in tests (they must never load the machine's real
/// plug-ins) and when `ABLECRAFT_NO_PLUGIN_SCAN=1` is set.
pub fn hosting_disabled() -> bool {
    static D: OnceLock<bool> = OnceLock::new();
    *D.get_or_init(|| {
        cfg!(test)
            || std::env::var("ABLECRAFT_NO_PLUGIN_SCAN")
                .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
                .unwrap_or(false)
    })
}

/// The folders to scan instead of the standard CLAP/VST3 folders: `ABLECRAFT_PLUGIN_PATH`
/// (a PATH-style list), or none at all in tests. `None` means the standard folders.
pub fn search_override() -> Option<Vec<PathBuf>> {
    if cfg!(test) {
        // (no folder: nothing is left behind each run - #582 - and there is no shared folder
        // someone else could make first and put a plug-in in - #589)
        return Some(Vec::new());
    }
    let v = std::env::var_os("ABLECRAFT_PLUGIN_PATH")?;
    Some(std::env::split_paths(&v).filter(|p| !p.as_os_str().is_empty()).collect())
}

/// Apply the search-folder policy to both hosts (once per process): the test / environment
/// override, else the folders chosen in Settings (the standard ones and the person's own).
pub fn configure() {
    configure_in(&CONFIGURED, search_override(), || {
        let p = crate::prefs::Prefs::load();
        (p.plugin_std_dirs, p.plugin_dirs)
    });
}

/// `configure` with its once-flag, override and saved folders given (for the test). The flag is
/// set outside any `get_or_init`: `set_folders` sets it too, and setting a OnceLock from inside
/// its own initialisation waits for itself - the first plug-in scan or plug-in added froze
/// AbleCraft for good.
fn configure_in(done: &OnceLock<()>, over: Option<Vec<PathBuf>>, saved: impl FnOnce() -> (bool, Vec<String>)) {
    if done.get().is_some() {
        return;
    }
    if let Some(dirs) = over {
        let _ = done.set(());
        soundcraft_clap_host::set_search_paths(Some(dirs.clone()));
        keep_vst3_dirs(Some(dirs.clone()));
        soundcraft_vst3_host::set_search_paths(Some(dirs));
    } else {
        let (std, extra) = saved();
        set_folders_in(done, None, std, &extra);
    }
}

/// Set once the hosts have their folders: by `configure` from the saved settings, or by
/// `set_folders` (a change in Settings, not saved yet - `configure` must not put the old ones back).
static CONFIGURED: OnceLock<()> = OnceLock::new();

/// Which folders the hosts scan: the standard CLAP / VST3 folders (when `std`) and `extra`.
pub fn set_folders(std: bool, extra: &[String]) {
    set_folders_in(&CONFIGURED, search_override(), std, extra);
}

fn set_folders_in(done: &OnceLock<()>, over: Option<Vec<PathBuf>>, std: bool, extra: &[String]) {
    if over.is_some() {
        return;
    }
    let _ = done.set(());
    // (other folders: what wasn't found may be there)
    LIST.looked.store(false, Ordering::Release);
    if std && extra.is_empty() {
        soundcraft_clap_host::set_search_paths(None);
        keep_vst3_dirs(None);
        soundcraft_vst3_host::set_search_paths(None);
        return;
    }
    let extra: Vec<PathBuf> = extra.iter().map(PathBuf::from).collect();
    let mut clap: Vec<PathBuf> = if std { soundcraft_clap_host::scan::default_search_paths() } else { vec![] };
    let mut vst3: Vec<PathBuf> = if std { soundcraft_vst3_host::scan::default_search_paths() } else { vec![] };
    clap.extend(extra.iter().cloned());
    vst3.extend(extra);
    soundcraft_clap_host::set_search_paths(Some(clap));
    keep_vst3_dirs(Some(vst3.clone()));
    soundcraft_vst3_host::set_search_paths(Some(vst3));
}

/// The VST3 folders the host was given (None: the standard ones), kept for the scan's own
/// one-by-one loading: it went through the standard folders whatever was set, and so loaded a
/// plug-in the person had kept out (#602).
static VST3_DIRS: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);

fn keep_vst3_dirs(dirs: Option<Vec<PathBuf>>) {
    if let Ok(mut g) = VST3_DIRS.lock() {
        *g = dirs;
    }
}

/// The folders the VST3 host scans now.
fn vst3_scan_dirs() -> Vec<PathBuf> {
    VST3_DIRS.lock().ok().and_then(|g| g.clone()).unwrap_or_else(soundcraft_vst3_host::scan::default_search_paths)
}

/// True once a hosted plug-in binary was loaded into this process.
pub fn hosted_loaded() -> bool {
    HOSTED_LOADED.load(Ordering::Acquire)
}

/// Gate every call that may load a plug-in binary.
fn allow_hosting() -> Result<(), String> {
    if hosting_disabled() {
        return Err("plug-in hosting is disabled (ABLECRAFT_NO_PLUGIN_SCAN or a test run)".into());
    }
    configure();
    guard_scans();
    HOSTED_LOADED.store(true, Ordering::Release);
    Ok(())
}

/// A plug-in that hangs (or crashes AbleCraft) while a scan loads it kept that scan from ever
/// ending: no list was saved, and every start scanned - and hung on it - again (#652). So each
/// scan notes on disk which bundle it is loading (`scan_guard::note`), and once per run, before
/// the first scan, a bundle still noted - one a scan never came back from - goes on a saved list
/// that every scan leaves out (`scan_guard::take_hung`). Rescan clears it, to try them again.
fn guard_scans() {
    static GUARDED: OnceLock<()> = OnceLock::new();
    GUARDED.get_or_init(|| {
        let skip = scan_guard::take_hung(&crate::prefs::app_dir());
        set_skipped(skip);
        soundcraft_clap_host::set_load_watch(Some(|p| scan_guard::note(&crate::prefs::app_dir(), "clap", p)));
        soundcraft_vst3_host::set_load_watch(Some(vst3_watch));
    });
}

fn vst3_watch(p: Option<&std::path::Path>) {
    scan_guard::note(&crate::prefs::app_dir(), "vst3", p);
}

/// The bundles left out of every scan, here and in both hosts.
static SKIPPED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

fn set_skipped(skip: Vec<PathBuf>) {
    soundcraft_clap_host::set_skipped(skip.clone());
    soundcraft_vst3_host::set_skipped(skip.clone());
    if let Ok(mut g) = SKIPPED.lock() {
        *g = skip;
    }
}

fn skipped() -> Vec<PathBuf> {
    SKIPPED.lock().map(|g| g.clone()).unwrap_or_default()
}

/// The notes a scan keeps on disk (in AbleCraft's folder `dir`) of the bundle it is loading, and
/// the list of bundles left out (#652).
mod scan_guard {
    use std::path::{Path, PathBuf};

    const HOSTS: [&str; 2] = ["clap", "vst3"];

    /// This copy's note of the bundle a scan of `host` is loading: one file per copy (by process
    /// id), so a second copy can tell a live copy's scan from a crashed one, and never takes away
    /// another copy's note (#825: one shared file had no owner).
    fn marker(dir: &Path, host: &str, pid: u32) -> PathBuf {
        dir.join(format!("plugin-scan-{host}-{pid}.loading"))
    }

    /// The file a copy keeps locked while it runs (the system lets go of it when the copy ends,
    /// a crash too): its notes are a live scan's while the lock is held.
    fn lock_file(dir: &Path, pid: u32) -> PathBuf {
        dir.join(format!("plugin-scan-{pid}.lock"))
    }

    fn skip_file(dir: &Path) -> PathBuf {
        dir.join("plugin-skip.json")
    }

    /// The locks this copy holds, by folder.
    static HELD: std::sync::Mutex<Vec<(PathBuf, std::fs::File)>> = std::sync::Mutex::new(Vec::new());

    /// Takes this copy's lock in `dir` (once; it is held until the copy ends).
    fn hold_lock(dir: &Path) {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if held.iter().any(|(d, _)| d == dir) {
            return;
        }
        let _ = std::fs::create_dir_all(dir);
        if let Ok(f) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(lock_file(dir, std::process::id()))
            && f.try_lock().is_ok() {
                held.push((dir.to_path_buf(), f));
            }
    }

    /// Whether copy `pid`'s notes are a live scan's: its lock is held (by it).
    fn owner_alive(dir: &Path, pid: u32) -> bool {
        if pid == std::process::id() {
            return true;
        }
        let Ok(f) = std::fs::OpenOptions::new().write(true).open(lock_file(dir, pid)) else { return false };
        matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock))
    }

    /// The folders whose copy is quitting (`quitting`): the scan thread, still running until the
    /// forced exit, writes no new note there - one written after `quitting` took the fresh note
    /// away was found by the next start with its owner gone, and a bundle that never hung was
    /// left out of every scan (#1037). The lock is held around each note's write and the quit,
    /// so neither can come between the other's check and its file.
    static QUIT: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

    /// A scan of `host` ("clap", "vst3") is about to load bundle `p` (`Some`), or is through.
    pub fn note(dir: &Path, host: &str, p: Option<&Path>) {
        let m = marker(dir, host, std::process::id());
        match p {
            Some(p) => {
                let quit = QUIT.lock().unwrap_or_else(|e| e.into_inner());
                if quit.iter().any(|d| d == dir) {
                    return;
                }
                hold_lock(dir);
                let _ = std::fs::write(&m, p.to_string_lossy().as_bytes());
            }
            None => {
                let _ = std::fs::remove_file(&m);
            }
        }
    }

    /// The bundles to leave out: the saved list, plus a bundle a scan was loading when its copy
    /// ended without coming back (its note still there, its lock let go - moved onto the list,
    /// the note and the lock file taken away). A live copy's scan is left alone.
    pub fn take_hung(dir: &Path) -> Vec<PathBuf> {
        let mut hung: Vec<String> = vec![];
        let entries: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
        for m in &entries {
            let Some(name) = m.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
            let Some(mid) = name.strip_prefix("plugin-scan-").and_then(|n| n.strip_suffix(".loading")) else { continue };
            // (an older AbleCraft's note, of no copy: its owner has gone)
            let owner = match mid.split_once('-') {
                Some((host, pid)) if HOSTS.contains(&host) => pid.parse::<u32>().ok(),
                _ if HOSTS.contains(&mid) => None,
                _ => continue,
            };
            if owner.is_some_and(|pid| owner_alive(dir, pid)) {
                continue;
            }
            if let Ok(p) = std::fs::read_to_string(m) {
                let p = p.trim().to_string();
                if !p.is_empty() {
                    log::warn!("plug-in scan: {p} never finished loading last time (it hung or crashed the scan): left out of scans until Rescan");
                    hung.push(p);
                }
            }
            let _ = std::fs::remove_file(m);
            if let Some(pid) = owner {
                let _ = std::fs::remove_file(lock_file(dir, pid));
            }
        }
        // the lock files copies that have gone left behind: one a run, for good (#1685). (Not one made
        // just now: its copy may be about to lock it)
        for f in &entries {
            let pid = f.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("plugin-scan-")?.strip_suffix(".lock")?.parse::<u32>().ok());
            let old = || std::fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age >= LOCK_SETTLED);
            if pid.is_some_and(|pid| !owner_alive(dir, pid)) && old() {
                let _ = std::fs::remove_file(f);
            }
        }
        // (the list read again right before it is written: another copy may have added to it)
        let mut skip: Vec<String> = std::fs::read_to_string(skip_file(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut changed = false;
        for p in hung {
            if !skip.contains(&p) {
                skip.push(p);
                changed = true;
            }
        }
        if changed && let Ok(t) = serde_json::to_string_pretty(&skip) {
            let _ = crate::files::write_atomic(skip_file(dir), t);
        }
        skip.into_iter().map(PathBuf::from).collect()
    }

    /// Rescan: the bundles left out are tried again.
    pub fn forget(dir: &Path) {
        let _ = std::fs::remove_file(skip_file(dir));
    }

    /// How old a lock file is before it can be one left behind.
    pub const LOCK_SETTLED: std::time::Duration = std::time::Duration::from_secs(60);

    /// How long a bundle may take to load before an orderly quit counts it as hung.
    pub const HUNG_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

    /// An orderly quit: this copy's note of the bundle it was loading goes when that load began
    /// less than `HUNG_AFTER` ago - the quit cut it short, it didn't hang - so the next start
    /// doesn't leave the bundle out of every scan (the note, kept, did - #739). A load going on
    /// longer is kept: that bundle hung. Other copies' notes are theirs (#825).
    pub fn quitting(dir: &Path) {
        // (from here on the scan writes no new note in `dir` - #1037)
        let mut quit = QUIT.lock().unwrap_or_else(|e| e.into_inner());
        if !quit.iter().any(|d| d == dir) {
            quit.push(dir.to_path_buf());
        }
        for host in HOSTS {
            let m = marker(dir, host, std::process::id());
            let fresh = std::fs::metadata(&m).and_then(|md| md.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < HUNG_AFTER);
            if fresh {
                let _ = std::fs::remove_file(&m);
            }
        }
        // (and this copy's lock with them: only a note that stays - a bundle that hung - needs an owner
        // to be looked for)
        if HOSTS.iter().all(|host| !marker(dir, host, std::process::id()).exists()) {
            let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(k) = held.iter().position(|(d, _)| d == dir) {
                drop(held.remove(k));
                let _ = std::fs::remove_file(lock_file(dir, std::process::id()));
            }
        }
    }

    /// For tests: the names a copy `pid` uses in `dir` (its note for `host`, its lock file).
    #[cfg(test)]
    pub fn names(dir: &Path, host: &str, pid: u32) -> (PathBuf, PathBuf) {
        (marker(dir, host, pid), lock_file(dir, pid))
    }
}

/// Whether `id` names a hosted plug-in rather than a built-in device.
pub fn is_hosted(id: &str) -> bool {
    id.starts_with(soundcraft_clap_host::ID_PREFIX) || id.starts_with(soundcraft_vst3_host::ID_PREFIX)
}

/// Whether ids `a` and `b` name the same plug-in: the same id, or a VST3 class id in the other
/// byte order (Windows writes them differently from Linux and macOS, so a Set made on one names
/// the plug-in the other way round).
pub fn same_plugin(a: &str, b: &str) -> bool {
    a == b || (a.starts_with(soundcraft_vst3_host::ID_PREFIX) && soundcraft_vst3_host::same_class(a, b))
}

/// Whether plug-in `id` is in this computer's plug-in list (by `same_plugin`).
pub fn listed(id: &str) -> bool {
    list().iter().any(|e| same_plugin(id, &e.id))
}

/// One plug-in found by a scan.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginEntry {
    pub id: String,
    pub name: String,
    pub vendor: String,
    /// "CLAP" or "VST3".
    pub format: &'static str,
    /// "Instrument" or an effect family ("Reverb", "Filter and EQ", ...).
    pub category: &'static str,
    /// The plug-in file (or bundle) it was found in, and its version, when the scan said.
    pub path: String,
    pub version: String,
}

/// The names the browser shows for the plug-ins: a name two or more plug-ins share gets its
/// format after it ("Comp (VST3)"), and when that is shared too, the folder its file sits in
/// ("Comp (VST3, Plugins)"), so two copies can be told apart.
pub fn plugin_labels(list: &[PluginEntry]) -> Vec<String> {
    let key = |e: &PluginEntry| e.name.to_lowercase();
    let folder = |e: &PluginEntry| {
        let p = std::path::Path::new(&e.path);
        // (a VST3 bundle sits in a folder of its own: the one above the bundle names the place)
        p.parent().and_then(|d| d.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
    };
    list.iter()
        .map(|e| {
            let same: Vec<&PluginEntry> = list.iter().filter(|o| key(o) == key(e)).collect();
            if same.len() < 2 {
                return e.name.clone();
            }
            let same_fmt = same.iter().filter(|o| o.format == e.format).count();
            if same_fmt < 2 {
                return format!("{} ({})", e.name, e.format);
            }
            // (the first thing that tells it from the others; where two differ in none, its whole path)
            let by: [&dyn Fn(&PluginEntry) -> String; 4] = [
                &folder,
                &|e| if e.version.is_empty() { String::new() } else { format!("v{}", e.version) },
                &|e| e.id.rsplit(':').next().unwrap_or("").chars().take(8).collect(),
                &|e| e.id.rsplit(':').next().unwrap_or("").to_string(),
            ];
            let alone = |by: &dyn Fn(&PluginEntry) -> String| {
                let mine = by(e);
                (!mine.is_empty() && same.iter().filter(|o| o.format == e.format && by(o) == mine).count() < 2).then_some(mine)
            };
            let tail = by.iter().find_map(|by| alone(by)).unwrap_or_else(|| e.path.clone());
            format!("{} ({}, {tail})", e.name, e.format)
        })
        .collect()
}

/// Where a plug-in comes from, for the browser's hover text.
pub fn plugin_origin(e: &PluginEntry) -> String {
    let mut s = format!("{} plug-in", e.format);
    if !e.vendor.is_empty() {
        s.push_str(&format!(" by {}", e.vendor));
    }
    if !e.version.is_empty() {
        s.push_str(&format!(", version {}", e.version));
    }
    if e.path.is_empty() {
        s.push_str(". Its file isn't known yet - Options > Rescan Plug-Ins finds it.");
    } else {
        s.push_str(&format!(". Loaded from: {}", e.path));
    }
    s
}

/// Opens the folder holding `path` in the system's file browser, with the file picked where the
/// system can.
/// (craft-libs' `reveal`: Explorer, Finder, or the Linux file manager over D-Bus with a fallback.
/// It can wait up to 2 s for D-Bus on Linux, so it runs on a thread of its own.)
pub fn show_in_folder(path: &str) {
    let p = std::path::PathBuf::from(path);
    std::thread::spawn(move || {
        if let Err(e) = craft_platform::open::reveal(&p) {
            log::warn!("couldn't show {} in its folder: {e}", p.display());
        }
    });
}

pub(crate) fn cat_name(c: soundcraft_dsp::Category) -> &'static str {
    use soundcraft_dsp::Category::*;
    match c {
        Eq => "Filter and EQ",
        Dynamics => "Amplitude and Compression",
        PitchShift => "Time and Pitch",
        Reverb => "Reverb",
        Delay => "Delay and Echo",
        Modulation => "Modulation",
        Harmonic | Dither | Other => "Special",
        Instrument => "Instrument",
    }
}

/// Scan the standard CLAP and VST3 folders (loads plug-in binaries' entry points; no instances).
/// Instruments are included: AbleCraft has instrument tracks for them.
pub fn scan_hosted(rescan: bool) -> Vec<PluginEntry> {
    let mut v = vec![];
    if allow_hosting().is_err() {
        return v;
    }
    // (Rescan tries the bundles left out after hanging a scan again - #652)
    if rescan {
        scan_guard::forget(&crate::prefs::app_dir());
        set_skipped(vec![]);
    }
    // (each step logged with its time: a plug-in that hangs while it loads is named in the log)
    let t0 = std::time::Instant::now();
    log::info!("plug-in scan: CLAP folders");
    let clap = if rescan { soundcraft_clap_host::rescan() } else { soundcraft_clap_host::scan() };
    log::info!("plug-in scan: {} CLAP plug-ins in {:.1} s", clap.len(), t0.elapsed().as_secs_f64());
    {
        // (the bundles left out stay out here too, and each load is noted first - #652)
        let skip = skipped();
        for b in soundcraft_vst3_host::scan::find_bundles(&vst3_scan_dirs()).into_iter().filter(|b| !skip.contains(b)) {
            let t = std::time::Instant::now();
            log::info!("plug-in scan: loading {}", b.display());
            vst3_watch(Some(&b));
            let r = soundcraft_vst3_host::load_bundle(&b);
            log::info!("plug-in scan: {} {} in {:.1} s", b.display(), if r.is_ok() { "read" } else { "failed" }, t.elapsed().as_secs_f64());
        }
        vst3_watch(None);
    }
    for d in clap {
        v.push(PluginEntry { id: d.id, name: d.name, vendor: d.vendor, format: "CLAP", category: cat_name(d.category), path: d.path.to_string_lossy().to_string(), version: d.version });
    }
    let vst = if rescan { soundcraft_vst3_host::rescan() } else { soundcraft_vst3_host::scan() };
    for d in vst {
        v.push(PluginEntry { id: d.id, name: d.name, vendor: d.vendor, format: "VST3", category: cat_name(d.category), path: d.path.to_string_lossy().to_string(), version: d.version });
    }
    v.sort_by(|a, b| a.format.cmp(b.format).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    save_list(&v);
    if let Ok(mut g) = LIST.list.lock() {
        *g = Some(v.clone());
    }
    v
}

/// The plug-in list from the last scan, kept beside the preferences: the browser shows it at
/// start-up without loading any plug-in (loading every plug-in made opening slow); a plug-in
/// itself loads only when it is used.
fn list_path() -> Option<std::path::PathBuf> {
    Some(crate::prefs::app_dir().join("plugin-list.json"))
}

fn save_list(v: &[PluginEntry]) {
    if cfg!(test) {
        return;
    }
    let Some(p) = list_path() else { return };
    let rows: Vec<serde_json::Value> = v
        .iter()
        .map(|e| serde_json::json!({"id": e.id, "name": e.name, "vendor": e.vendor, "format": e.format, "category": e.category, "path": e.path, "version": e.version}))
        .collect();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = crate::files::write_atomic(&p, serde_json::Value::Array(rows).to_string());
}

/// The plug-in list saved by the last scan (no plug-in is loaded to read it).
pub fn saved_list() -> Option<Vec<PluginEntry>> {
    if hosting_disabled() {
        return None;
    }
    let txt = std::fs::read_to_string(list_path()?).ok()?;
    let rows: Vec<serde_json::Value> = serde_json::from_str(&txt).ok()?;
    let fixed = |s: &str, known: &[&'static str], fallback: &'static str| -> &'static str {
        known.iter().find(|k| **k == s).copied().unwrap_or(fallback)
    };
    const FORMATS: &[&str] = &["CLAP", "VST3"];
    const CATS: &[&str] = &[
        "Filter and EQ",
        "Amplitude and Compression",
        "Time and Pitch",
        "Reverb",
        "Delay and Echo",
        "Modulation",
        "Special",
        "Instrument",
    ];
    let v: Vec<PluginEntry> = rows
        .iter()
        .filter_map(|r| {
            let id = r.get("id")?.as_str()?.to_string();
            is_hosted(&id).then(|| PluginEntry {
                id,
                name: r.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                vendor: r.get("vendor").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                format: fixed(r.get("format").and_then(|x| x.as_str()).unwrap_or(""), FORMATS, "VST3"),
                category: fixed(r.get("category").and_then(|x| x.as_str()).unwrap_or(""), CATS, "Special"),
                path: r.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                version: r.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            })
        })
        .collect();
    Some(v)
}

/// The plug-ins to show in the browser: the last scan's saved list, read without loading any
/// plug-in. With none saved (a first start, or the list deleted), the first scan - which loads
/// every plug-in binary - runs on a thread of its own and the list is empty until it ends: it
/// ran in a frame, so the window froze for the whole scan, and for good on a plug-in that hangs
/// while it loads (#652).
pub fn list() -> Vec<PluginEntry> {
    #[cfg(test)]
    if let Some(v) = LIST_HERE.with(|l| l.borrow().clone()) {
        return v;
    }
    list_in(&LIST, || if hosting_disabled() { Some(vec![]) } else { saved_list() }, || scan_hosted(false))
}

/// `list`, once there is one: with none saved the first scan is waited for, `most` at the longest
/// (false then) - for a program run that makes a file and ends, where `list` is empty and every
/// plug-in "not installed" (#1565).
pub fn wait_for_list(most: std::time::Duration) -> bool {
    #[cfg(test)]
    WAITED_FOR_LIST.with(|n| n.set(n.get() + 1));
    list();
    ended_in(&LIST, most)
}

/// Whether the scan of `st` ended within `most` (or none runs).
fn ended_in(st: &PluginList, most: std::time::Duration) -> bool {
    let from = std::time::Instant::now();
    while st.scanning.load(Ordering::Acquire) {
        if from.elapsed() >= most {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    true
}

#[cfg(test)]
thread_local! {
    /// For a test: on this thread hosting is on and these are the plug-ins found.
    pub(crate) static LIST_HERE: std::cell::RefCell<Option<Vec<PluginEntry>>> = const { std::cell::RefCell::new(None) };
    /// For a test: how often this thread asked for `wait_for_list`.
    pub(crate) static WAITED_FOR_LIST: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Whether the first plug-in scan (see `list`) is still running.
pub fn first_scan_running() -> bool {
    #[cfg(test)]
    if SCAN_RUNNING_HERE.with(|r| r.get()) {
        return true;
    }
    LIST.scanning.load(Ordering::Acquire)
}

#[cfg(test)]
thread_local! {
    /// For a test: on this thread the first scan counts as running.
    pub(crate) static SCAN_RUNNING_HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What `create` says while the first scan runs (the plug-in is made once it ends).
pub const WAITING_FOR_SCAN: &str = "waiting for the plug-in scan to finish";

/// The plug-in list read or scanned last, and whether the first scan runs.
struct PluginList {
    list: std::sync::Mutex<Option<Vec<PluginEntry>>>,
    scanning: std::sync::atomic::AtomicBool,
    /// How many plug-ins the last rescan found, not yet said (`usize::MAX`: none).
    found: std::sync::atomic::AtomicUsize,
    /// Whether the folders were looked through again for a plug-in the list hasn't got (`reach`).
    looked: std::sync::atomic::AtomicBool,
}

impl PluginList {
    const fn new() -> Self {
        Self { list: std::sync::Mutex::new(None), scanning: std::sync::atomic::AtomicBool::new(false), found: std::sync::atomic::AtomicUsize::new(usize::MAX), looked: std::sync::atomic::AtomicBool::new(false) }
    }

    /// `take_rescan_done` for this list.
    fn take_found(&self) -> Option<usize> {
        let n = self.found.swap(usize::MAX, Ordering::AcqRel);
        (n != usize::MAX).then_some(n)
    }
}

static LIST: PluginList = PluginList::new();

/// `list` for `st`: `saved` reads the saved list, `scan` makes one (on a thread of its own).
fn list_in(st: &'static PluginList, saved: impl FnOnce() -> Option<Vec<PluginEntry>>, scan: fn() -> Vec<PluginEntry>) -> Vec<PluginEntry> {
    // (kept in memory after the first read: the browser and Settings ask every frame, and a
    // file read and parse each time made the window stutter; a scan replaces it)
    if let Some(v) = st.list.lock().ok().and_then(|g| g.clone()) {
        return v;
    }
    if st.scanning.load(Ordering::Acquire) {
        return vec![];
    }
    if let Some(v) = saved() {
        if let Ok(mut g) = st.list.lock() {
            *g = Some(v.clone());
        }
        return v;
    }
    if st.scanning.swap(true, Ordering::AcqRel) {
        return vec![];
    }
    spawn_scan(st, "scan", scan, false);
    vec![]
}

/// The scan on a thread of its own, named "plug-in {what}", the scanning flag (already set by
/// the caller) cleared when it ends: how many it found is there to say (`say`), and the list is its own. A
/// scan that panics leaves an empty list, not one that waits for good. False, the flag cleared
/// and the reason logged, when the thread couldn't start.
fn spawn_scan(st: &'static PluginList, what: &str, scan: fn() -> Vec<PluginEntry>, say: bool) -> bool {
    let started = std::thread::Builder::new().name(format!("plug-in {what}")).spawn(move || {
        let v = std::panic::catch_unwind(scan).unwrap_or_default();
        if say {
            st.found.store(v.len(), Ordering::Release);
        }
        if let Ok(mut g) = st.list.lock() {
            *g = Some(v);
        }
        st.scanning.store(false, Ordering::Release);
    });
    if let Err(e) = started {
        log::warn!("couldn't start the plug-in {what}: {e}");
        st.scanning.store(false, Ordering::Release);
        return false;
    }
    true
}

/// Rescan Plug-Ins (Settings, a folder added): the scan - which loads every plug-in binary,
/// the bundles left out for hanging an earlier scan too - runs on a thread of its own, under the
/// same "scanning" flag as the first scan, so plug-ins wait (`create`, `info`) while it runs and
/// it never runs beside another scan. It ran in the Settings frame and could freeze the window
/// for good, and beside the first scan fought it for the hosts and was overwritten by its older
/// list (#737). False when a scan already runs. `take_rescan_done` gives how many it found.
pub fn rescan_in_background() -> bool {
    rescan_in(&LIST, || scan_hosted(true))
}


/// The background rescan that ended since last asked: how many plug-ins it found.
pub fn take_rescan_done() -> Option<usize> {
    LIST.take_found()
}

/// `rescan_in_background` for `st`, with `scan` making the list.
fn rescan_in(st: &'static PluginList, scan: fn() -> Vec<PluginEntry>) -> bool {
    if st.scanning.swap(true, Ordering::AcqRel) {
        return false;
    }
    spawn_scan(st, "rescan", scan, true)
}

/// Whether this run has a window, which a scan must never hold up (see `reach`).
static WINDOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// This run has a window: from now on no folder is scanned where a plug-in is made.
pub fn in_window() {
    WINDOW.store(true, Ordering::Release);
}

/// What is asked of a plug-in's host before the plug-in is: whether it scanned its folders, and to take
/// one plug-in from its bundle alone.
#[derive(Clone, Copy)]
struct Host {
    scanned: fn() -> bool,
    know: fn(&str, &std::path::Path) -> bool,
}

/// That a plug-in can be taken from its host without the host scanning every folder first. Only `reach`
/// gives one, and `load` and `read_table`, which ask the hosts, want one: nothing gets to them past
/// `reach` (#1745).
#[derive(Debug, PartialEq)]
struct Reached(());

fn host_of(id: &str) -> Host {
    if id.starts_with(soundcraft_clap_host::ID_PREFIX) {
        Host { scanned: || soundcraft_clap_host::cached().is_some(), know: soundcraft_clap_host::know }
    } else {
        Host { scanned: || soundcraft_vst3_host::cached().is_some(), know: soundcraft_vst3_host::know }
    }
}

/// Sees to it that plug-in `id` can be made without its host scanning every folder first, which it does
/// when it hasn't yet: with 200 plug-ins installed the window stood still until all were loaded, for the
/// first one used in each run (#1587). The list (its `entry`) says which bundle it is in, and only that
/// one is loaded. One that isn't there - moved, or installed since - is looked for by a scan on a thread
/// of its own, once: it waits for that as for the first scan (`create`, `App::plugin_scan_frame`).
/// Without a window (`window`) the host may take its time, as the caller waits for the sound.
fn reach(id: &str, host: Host, window: bool, st: &'static PluginList, entry: Option<PluginEntry>, scan: fn() -> Vec<PluginEntry>) -> Result<Reached, String> {
    if (host.scanned)() || entry.is_some_and(|e| !e.path.is_empty() && (host.know)(id, std::path::Path::new(&e.path))) || !window {
        return Ok(Reached(()));
    }
    if st.looked.swap(true, Ordering::AcqRel) {
        return Err("not found: Options > Rescan Plug-Ins looks for it again".into());
    }
    if !st.scanning.swap(true, Ordering::AcqRel) {
        spawn_scan(st, "scan", scan, false);
    }
    Err(WAITING_FOR_SCAN.into())
}

/// `reach` for this run's hosts and list.
fn reach_here(id: &str) -> Result<Reached, String> {
    let entry = list().into_iter().find(|e| same_plugin(id, &e.id));
    // (with no list saved that began the first scan)
    if first_scan_running() {
        return Err(WAITING_FOR_SCAN.into());
    }
    reach(id, host_of(id), WINDOW.load(Ordering::Acquire), &LIST, entry, || scan_hosted(false))
}

/// A hosted plug-in's parameter table (loads the plug-in binary the first time).
pub fn info(id: &str) -> Option<&'static PluginInfo> {
    #[cfg(test)]
    if let Some(i) = STAND_IN.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|i| i.id == id) {
        return Some(*i);
    }
    if !is_hosted(id) {
        return None;
    }
    // (a table read before - with hosting allowed - answers at once, a scan running or not:
    // during a Rescan every loaded plug-in read as missing and its controls stopped working - #912)
    if let Some(i) = info_seen(id) {
        return Some(i);
    }
    // (the host isn't asked while a scan holds its registry: see `create` - #708)
    if first_scan_running() || allow_hosting().is_err() {
        return None;
    }
    let reached = reach_here(id).ok()?;
    read_info(id, |id| read_table(id, reached))
}

/// Plug-in `id`'s table from its host.
fn read_table(id: &str, _: Reached) -> Option<&'static PluginInfo> {
    if id.starts_with(soundcraft_clap_host::ID_PREFIX) { soundcraft_clap_host::plugin_info(id) } else { soundcraft_vst3_host::plugin_info(id) }
}

/// Plug-in `id`'s table from its host (`read`), kept under the id asked for: a Set made on
/// another system names a VST3 class the other way round, and under the host's own id the table
/// was never found again (#1084).
fn read_info(id: &str, read: impl FnOnce(&str) -> Option<&'static PluginInfo>) -> Option<&'static PluginInfo> {
    let i = read(id)?;
    remember_info(id, i);
    Some(i)
}

/// The hosted plug-ins' parameter tables read so far (each read once from its host; they live
/// for the whole run).
static INFO_SEEN: std::sync::Mutex<Vec<(String, &'static PluginInfo)>> = std::sync::Mutex::new(Vec::new());

fn info_seen(id: &str) -> Option<&'static PluginInfo> {
    INFO_SEEN.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|(k, _)| k == id).map(|(_, i)| *i)
}

fn remember_info(id: &str, i: &'static PluginInfo) {
    let mut seen = INFO_SEEN.lock().unwrap_or_else(|p| p.into_inner());
    if !seen.iter().any(|(k, _)| k == id) {
        seen.push((id.to_string(), i));
    }
}

#[cfg(test)]
mod info_seen_tests {
    /// A table is found again under the id the Set uses, though its host gives another (#1084).
    #[test]
    fn a_table_is_kept_under_the_id_asked_for() {
        let i = crate::fx::info("stereo_utility").unwrap();
        assert!(super::read_info("vst3:other-byte-order-1084", |_| Some(i)).is_some());
        assert!(super::info_seen("vst3:other-byte-order-1084").is_some_and(|x| std::ptr::eq(x, i)));
        assert!(super::info_seen(i.id).is_none());
    }
}

/// Stand-in hosted plug-ins' parameter tables for the tests, which load no real plug-in.
#[cfg(test)]
pub(crate) static STAND_IN: std::sync::Mutex<Vec<&'static PluginInfo>> = std::sync::Mutex::new(Vec::new());

/// Stand-in hosted plug-ins' running instances for the tests (`create` makes them): by id.
#[cfg(test)]
pub(crate) static STAND_IN_MAKE: std::sync::Mutex<Vec<(&'static str, MakeStandIn)>> = std::sync::Mutex::new(Vec::new());

/// Makes one running instance of a stand-in plug-in (tests).
#[cfg(test)]
pub(crate) type MakeStandIn = fn() -> Made;

/// A stand-in hosted plug-in for the tests: plays as Utility, and has a state of its own (what
/// a real plug-in keeps beyond its controls - a patch): each instance starts with a patch named
/// by its number, so a new instance can be told from one given an old one's patch. The patch
/// `SILENT` plays nothing, so a render tells which patch it was played with.
#[cfg(test)]
pub(crate) mod stand_in {
    use soundcraft_dsp::{Plugin, PluginInfo};

    /// The stand-in's id (a CLAP id, so it counts as hosted).
    pub const ID: &str = "clap:test.stand-in-with-a-patch";
    pub const SILENT: &[u8] = b"silent";
    /// Its code panics when it plays.
    pub const BREAKS: &[u8] = b"breaks";
    /// It gives sound that is no number.
    pub const NO_NUMBER: &[u8] = b"no number";

    thread_local!(static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

    /// How many stand-ins this thread has made.
    pub fn made() -> usize {
        MADE.with(|m| m.get())
    }

    struct StandIn(Box<dyn Plugin>, Vec<u8>);
    impl Plugin for StandIn {
        fn info(&self) -> &'static PluginInfo {
            info()
        }
        fn prepare(&mut self, sr: f32, max_block: usize, channels: usize) {
            self.0.prepare(sr, max_block, channels)
        }
        fn reset(&mut self) {
            self.0.reset()
        }
        fn set_param(&mut self, id: &str, value: f32) -> bool {
            self.0.set_param(id, value)
        }
        fn param(&self, id: &str) -> Option<f32> {
            self.0.param(id)
        }
        fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
            self.0.process(io, frames);
            if self.1 == SILENT {
                io.iter_mut().for_each(|c| c.fill(0.0));
            }
            assert!(self.1 != BREAKS, "a plug-in made to break by a test");
            if self.1 == NO_NUMBER {
                io.iter_mut().for_each(|c| c.fill(f32::NAN));
            }
        }
        fn save_state(&mut self) -> Option<Vec<u8>> {
            Some(self.1.clone())
        }
        fn load_state(&mut self, data: &[u8]) -> bool {
            self.1 = data.to_vec();
            true
        }
    }

    fn info() -> &'static PluginInfo {
        static INFO: std::sync::OnceLock<&'static PluginInfo> = std::sync::OnceLock::new();
        INFO.get_or_init(|| Box::leak(Box::new(PluginInfo { id: ID, ..crate::fx::info("stereo_utility").expect("Utility").clone() })))
    }

    fn make() -> super::Made {
        let n = MADE.with(|m| m.replace(m.get() + 1)) + 1;
        (Box::new(StandIn(crate::fx::create("stereo_utility").expect("Utility"), format!("patch {n}").into_bytes())), None)
    }

    /// A running stand-in with the patch `patch`, as if it had been picked in its own window.
    pub fn with_patch(patch: &[u8]) -> Box<dyn Plugin> {
        Box::new(StandIn(crate::fx::create("stereo_utility").expect("Utility"), patch.to_vec()))
    }

    /// Makes the stand-in known (its controls and its running instance); idempotent.
    pub fn register() {
        known(info(), make);
    }

    fn known(info: &'static PluginInfo, make: super::MakeStandIn) {
        let mut infos = super::STAND_IN.lock().unwrap_or_else(|p| p.into_inner());
        if !infos.iter().any(|i| i.id == info.id) {
            infos.push(info);
        }
        let mut makers = super::STAND_IN_MAKE.lock().unwrap_or_else(|p| p.into_inner());
        if !makers.iter().any(|(i, _)| *i == info.id) {
            makers.push((info.id, make));
        }
    }

    /// A stand-in that holds the sound up by its `look` control (samples), which is its patch too
    /// (`patch`). As a CLAP plug-in's, a new latency counts from the next `prepare`, which it asks
    /// for (#1736).
    pub mod ahead {
        use super::super::{Asks, Made};
        use soundcraft_dsp::{ParamInfo, Plugin, PluginInfo, Taper, Unit};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

        pub const ID: &str = "clap:test.stand-in-that-looks-ahead";
        /// The `look` with which it asks for a restart again and again, whatever it gets.
        pub const NEVER_CONTENT: f32 = 4_799.0;
        /// The `look` with which it refuses to start (#1900).
        pub const REFUSES: f32 = 4_798.0;

        thread_local!(static STARTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

        /// How many times `f` has one of these started (or started again), on this thread.
        pub fn starts<T>(f: impl FnOnce() -> T) -> (usize, T) {
            let before = STARTS.with(|s| s.get());
            let t = f();
            (STARTS.with(|s| s.get()) - before, t)
        }

        /// Its patch with `look` at `samples`.
        pub fn patch(samples: f32) -> Vec<u8> {
            samples.to_le_bytes().to_vec()
        }

        /// `patch` for one that asks for a call on the main thread first, and for its restart from there.
        pub fn patch_that_calls(samples: f32) -> Vec<u8> {
            [patch(samples), vec![1]].concat()
        }

        #[derive(Default)]
        struct Flag {
            restart: AtomicBool,
            call: AtomicBool,
            refused: AtomicBool,
            refusal: AtomicBool,
        }
        impl Asks for Flag {
            fn service_here(&self) {
                if self.call.swap(false, Relaxed) {
                    self.restart.store(true, Relaxed);
                }
            }
            fn restart_wanted(&self) -> bool {
                self.restart.load(Relaxed)
            }
            fn refused(&self) -> bool {
                self.refused.load(Relaxed)
            }
            fn take_refusal(&self) -> bool {
                self.refusal.swap(false, Relaxed)
            }
        }

        struct Ahead {
            look: f32,
            /// What it was started with: the samples that come out first.
            line: Vec<Vec<f32>>,
            asks: Arc<Flag>,
            calls: bool,
        }
        impl Ahead {
            fn ask(&self) {
                if self.look as usize != self.line[0].len() || self.look == NEVER_CONTENT {
                    if self.calls { &self.asks.call } else { &self.asks.restart }.store(true, Relaxed);
                }
            }
        }
        impl Plugin for Ahead {
            fn info(&self) -> &'static PluginInfo {
                info()
            }
            fn prepare(&mut self, _sr: f32, max_block: usize, _channels: usize) {
                STARTS.with(|s| s.set(s.get() + 1));
                let refuses = self.look == REFUSES;
                if !self.asks.refused.swap(refuses, Relaxed) && refuses {
                    self.asks.refusal.store(true, Relaxed);
                }
                // (room for what a block brings, so that playing asks for no memory)
                self.line = vec![vec![0.0; if refuses { 0 } else { self.look as usize }]; 2];
                self.line.iter_mut().for_each(|l| l.reserve(max_block));
                self.asks.restart.store(false, Relaxed);
            }
            fn reset(&mut self) {}
            fn set_param(&mut self, id: &str, value: f32) -> bool {
                assert!(value.is_finite(), "{id}: {value}");
                self.look = value;
                if self.asks.refused() {
                    self.ask();
                }
                true
            }
            fn param(&self, _id: &str) -> Option<f32> {
                Some(self.look)
            }
            fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
                if self.asks.refused() {
                    return;
                }
                for (l, c) in self.line.iter_mut().zip(io) {
                    l.extend_from_slice(&c[..frames]);
                    c[..frames].copy_from_slice(&l[..frames]);
                    l.drain(..frames);
                }
                self.ask();
            }
            fn latency(&self) -> usize {
                self.line[0].len()
            }
            fn save_state(&mut self) -> Option<Vec<u8>> {
                Some(if self.calls { patch_that_calls(self.look) } else { patch(self.look) })
            }
            fn load_state(&mut self, data: &[u8]) -> bool {
                let Some((b, rest)) = data.split_first_chunk() else { return false };
                (self.look, self.calls) = (f32::from_le_bytes(*b), !rest.is_empty());
                self.ask();
                true
            }
        }

        fn info() -> &'static PluginInfo {
            static PARAMS: [ParamInfo; 1] = [ParamInfo { id: "look", name: "Look", unit: Unit::None, min: 0.0, max: 4_800.0, default: 0.0, taper: Taper::Linear, choices: &[] }];
            static INFO: std::sync::OnceLock<&'static PluginInfo> = std::sync::OnceLock::new();
            INFO.get_or_init(|| Box::leak(Box::new(PluginInfo { id: ID, params: &PARAMS, ..crate::fx::info("stereo_utility").expect("Utility").clone() })))
        }

        fn make() -> Made {
            let asks = Arc::new(Flag::default());
            (Box::new(Ahead { look: 0.0, line: vec![vec![]; 2], asks: asks.clone(), calls: false }), Some(asks))
        }

        /// Makes it known; idempotent.
        pub fn register() {
            super::known(info(), make);
        }
    }
}

/// Why a hosted plug-in in the Set isn't playing here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Missing {
    /// Not in this computer's plug-in list: not installed (or not found by the last scan).
    NotInstalled,
    /// In the list, but it didn't load.
    WontLoad,
    /// Plug-in hosting is switched off for this run.
    HostingOff,
}

/// Why plug-in `id`, already known not to load, is missing: from the plug-in list alone.
pub fn missing_without_loading(id: &str) -> Missing {
    let off = hosting_disabled();
    #[cfg(test)]
    let off = off && LIST_HERE.with(|l| l.borrow().is_none());
    if off {
        Missing::HostingOff
    } else if listed(id) {
        Missing::WontLoad
    } else {
        Missing::NotInstalled
    }
}

/// The same plug-in installed here under another id - its other format (VST3 for CLAP, or
/// the other way), or another build - found by its saved name (and maker, when both say).
pub fn same_elsewhere(id: &str, name: &str, vendor: &str) -> Option<PluginEntry> {
    same_in(&list(), id, name, vendor)
}

pub(crate) fn same_in(list: &[PluginEntry], id: &str, name: &str, vendor: &str) -> Option<PluginEntry> {
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    let vendor = vendor.trim().to_lowercase();
    list.iter()
        .filter(|e| !same_plugin(id, &e.id) && e.name.trim().to_lowercase() == name)
        .find(|e| vendor.is_empty() || e.vendor.is_empty() || e.vendor.trim().to_lowercase() == vendor)
        .cloned()
}


/// What a running hosted plug-in asks of AbleCraft, read on the interface's thread while the
/// instance plays on the audio thread; stays valid after the instance is gone (#1736).
pub trait Asks: Send + Sync {
    /// Gives the plug-in the call on the interface's thread it asked for.
    fn service(&self) {}
    /// `service` on this thread, whichever it is: for an instance nothing else uses, as in an offline
    /// render on a worker thread (#1893).
    fn service_here(&self) {}
    /// It wants to be stopped and started again (`Plugin::prepare`): its latency or its ports
    /// changed, and count only from then.
    fn restart_wanted(&self) -> bool;
    /// It refused to start the last time: it is off until a start it takes, tried with the next change
    /// of its controls or its patch (#1900).
    fn refused(&self) -> bool {
        false
    }
    /// Whether it refused since this was last asked, having run before.
    fn take_refusal(&self) -> bool {
        false
    }
}

impl Asks for soundcraft_clap_host::HostRequests {
    fn service(&self) {
        self.service();
    }
    fn service_here(&self) {
        self.service_here();
    }
    fn restart_wanted(&self) -> bool {
        self.restart_wanted()
    }
    fn refused(&self) -> bool {
        self.refused()
    }
    fn take_refusal(&self) -> bool {
        self.take_refusal()
    }
}

impl Asks for soundcraft_vst3_host::HostRequests {
    fn restart_wanted(&self) -> bool {
        self.restart_wanted()
    }
    fn refused(&self) -> bool {
        self.refused()
    }
    fn take_refusal(&self) -> bool {
        self.take_refusal()
    }
}

/// A plug-in's running instance, and for a hosted one what it asks for.
pub type Made = (Box<dyn Plugin>, Option<std::sync::Arc<dyn Asks>>);

/// Create a hosted plug-in instance by id. Errors are returned, never panics.
pub fn create(id: &str) -> Result<Made, String> {
    if !is_hosted(id) {
        return Err(format!("not a hosted plug-in: {id}"));
    }
    #[cfg(test)]
    if let Some(make) = STAND_IN_MAKE.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|(i, _)| *i == id).map(|(_, m)| *m) {
        return Ok(make());
    }
    // (not while the first scan runs: the hosts hold their registry locked for the whole scan,
    // and the window waited on it - for good if a plug-in hung while loading. The plug-in is made
    // when the Set is handed over again after the scan - #708)
    if first_scan_running() {
        return Err(WAITING_FOR_SCAN.into());
    }
    allow_hosting()?;
    load(id, reach_here(id)?)
}

/// Plug-in `id` made by its host.
fn load(id: &str, _: Reached) -> Result<Made, String> {
    if id.starts_with(soundcraft_clap_host::ID_PREFIX) {
        let p = soundcraft_clap_host::instantiate_plugin(id).map_err(|e| e.to_string())?;
        let asks = p.requests();
        Ok((Box::new(p), Some(std::sync::Arc::new(asks))))
    } else {
        let p = soundcraft_vst3_host::instantiate_plugin(id).map_err(|e| e.to_string())?;
        let asks = p.requests();
        Ok((Box::new(p), Some(std::sync::Arc::new(asks))))
    }
}

/// Orderly shutdown on the main thread, after every plug-in instance has been dropped (each
/// instance's Drop already terminates its component/controller): release the VST3 factories and
/// run each module's exit (`ExitDll`) while the process is still fully alive. Plug-in libraries
/// are never unloaded (never FreeLibrary).
pub fn shutdown_hosting() {
    if hosted_loaded() {
        soundcraft_vst3_host::shutdown();
    }
}

/// The way out of every mode (the window, the command-line modes): release the hosts, and when
/// a plug-in binary was loaded end the process at once with `code` (see below); else return.
pub fn finish(code: i32) {
    finish_at(&crate::prefs::app_dir(), code);
}

/// `finish`, with AbleCraft's folder `dir` (where a scan keeps its notes).
fn finish_at(dir: &std::path::Path, code: i32) {
    // (a scan cut short by this quit didn't hang: its bundle isn't left out next time - #739)
    scan_guard::quitting(dir);
    shutdown_hosting();
    if hosted_loaded() {
        finish_without_teardown(code);
    }
}

/// After `shutdown_hosting`, when plug-in binaries were loaded: end the process at once, so the
/// system does not run the plug-ins' DLL detach code or C++ static destructors on the way out
/// (some deadlock there). Every file save is atomic and synced, so nothing is pending; the log
/// and the printed output are flushed first.
pub fn finish_without_teardown(code: i32) -> ! {
    use std::io::Write;
    log::logger().flush();
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut core::ffi::c_void;
            fn TerminateProcess(process: *mut core::ffi::c_void, exit_code: u32) -> i32;
        }
        // SAFETY: Win32 calls on this process's own pseudo-handle; does not return on success.
        unsafe {
            TerminateProcess(GetCurrentProcess(), code as u32);
        }
    }
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn _exit(code: i32) -> !;
        }
        // SAFETY: `_exit` ends this process immediately without running exit handlers.
        unsafe { _exit(code) }
    }
    #[allow(unreachable_code)]
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plug-in list is kept in memory after its first read: the browser and Settings ask
    /// for it every frame, and it isn't read from disk again (#198, #289).
    #[test]
    fn the_plugin_list_is_kept_in_memory() {
        let _ = list();
        let stand_in = PluginEntry { id: "clap:test.kept".into(), name: "Kept".into(), vendor: String::new(), format: "CLAP", category: "Instrument", path: String::new(), version: String::new() };
        let before = LIST.list.lock().unwrap().replace(vec![stand_in.clone()]);
        let got = list();
        *LIST.list.lock().unwrap() = before;
        assert_eq!(got, vec![stand_in], "served from memory, not read again");
    }

    /// A process id no copy runs as in these tests: a copy that ended.
    const GONE: u32 = 4_000_001;

    /// A plug-in a scan never came back from (it hung, or crashed AbleCraft, while loading) is
    /// left out of the next run's scans, so they end and save the list; the others still load
    /// (#652).
    #[test]
    fn a_plug_in_that_hung_a_scan_is_left_out_next_time() {
        let td = crate::test_dir::TestDir::new("scan-guard");
        let home = td.path().join("home");
        let plugs = td.path().join("plugs");
        // two bundles (empty: they fail to load at once - nothing is run)
        let (a, b) = (plugs.join("A.vst3"), plugs.join("B.vst3"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        assert!(scan_guard::take_hung(&home).is_empty(), "nothing left out at first");
        // a run whose scan loaded A, then never came back from B: its note stays, and its lock
        // went with it (another copy, by its process id)
        std::fs::create_dir_all(&home).unwrap();
        let (m, _) = scan_guard::names(&home, "vst3", GONE);
        std::fs::write(&m, b.to_string_lossy().as_bytes()).unwrap();
        // the next run: B is left out, for good (saved), and the note is gone
        assert_eq!(scan_guard::take_hung(&home), vec![b.clone()], "the bundle the scan hung on");
        assert_eq!(scan_guard::take_hung(&home), vec![b.clone()], "still left out on the run after");
        // the host's own scan leaves it out, and tells the watch each bundle it does load
        static SEEN: std::sync::Mutex<Vec<Option<PathBuf>>> = std::sync::Mutex::new(Vec::new());
        fn watch(p: Option<&std::path::Path>) {
            if p.is_none_or(|p| p.to_string_lossy().contains("scan-guard")) {
                SEEN.lock().unwrap().push(p.map(|p| p.to_path_buf()));
            }
        }
        soundcraft_vst3_host::set_skipped(vec![b.clone()]);
        soundcraft_vst3_host::set_load_watch(Some(watch));
        let _ = soundcraft_vst3_host::scan_paths(std::slice::from_ref(&plugs));
        soundcraft_vst3_host::set_load_watch(None);
        soundcraft_vst3_host::set_skipped(vec![]);
        let seen = SEEN.lock().unwrap().clone();
        assert!(seen.contains(&Some(a.clone())), "A still loads: {seen:?}");
        assert!(!seen.contains(&Some(b.clone())), "B is left out: {seen:?}");
        assert_eq!(seen.last(), Some(&None), "the scan says it is through");
        // the CLAP host the same
        let (ca, cb) = (plugs.join("A.clap"), plugs.join("B.clap"));
        std::fs::create_dir_all(&ca).unwrap();
        std::fs::create_dir_all(&cb).unwrap();
        SEEN.lock().unwrap().clear();
        soundcraft_clap_host::set_skipped(vec![cb.clone()]);
        soundcraft_clap_host::set_load_watch(Some(watch));
        let _ = soundcraft_clap_host::scan_paths(std::slice::from_ref(&plugs));
        soundcraft_clap_host::set_load_watch(None);
        soundcraft_clap_host::set_skipped(vec![]);
        let seen = SEEN.lock().unwrap().clone();
        assert!(seen.contains(&Some(ca.clone())), "the CLAP A still loads: {seen:?}");
        assert!(!seen.contains(&Some(cb.clone())), "the CLAP B is left out: {seen:?}");
        // Rescan tries it again
        scan_guard::forget(&home);
        assert!(scan_guard::take_hung(&home).is_empty(), "Rescan: nothing left out");
    }

    /// A copy that quits takes its lock file with it, and those of copies that have gone (one crashed, an
    /// older AbleCraft) go at the next start; one just made, and a running copy's, stay (#1685).
    #[test]
    fn no_lock_file_stays_behind() {
        let td = crate::test_dir::TestDir::new("scan-locks");
        let home = td.path().to_path_buf();
        let locks = || {
            let mut v: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".lock")).collect();
            v.sort();
            v
        };
        let (_, old) = scan_guard::names(&home, "vst3", GONE);
        let (_, new) = scan_guard::names(&home, "vst3", GONE + 1);
        for (p, age) in [(&old, scan_guard::LOCK_SETTLED * 2), (&new, std::time::Duration::ZERO)] {
            let f = std::fs::File::create(p).unwrap();
            f.set_modified(std::time::SystemTime::now() - age).unwrap();
        }
        // this copy's scan: its lock is there while it runs, also past another's start
        let (_, mine) = scan_guard::names(&home, "vst3", std::process::id());
        scan_guard::note(&home, "vst3", Some(&home.join("A.vst3")));
        scan_guard::note(&home, "vst3", None);
        std::fs::File::options().write(true).open(&mine).unwrap().set_modified(std::time::SystemTime::now() - scan_guard::LOCK_SETTLED * 2).unwrap();
        assert!(scan_guard::take_hung(&home).is_empty());
        let name = |p: &std::path::Path| p.file_name().unwrap().to_string_lossy().into_owned();
        let mut left = vec![name(&new), name(&mine)];
        left.sort();
        assert_eq!(locks(), left, "the one left behind is gone, no other");
        finish_at(&home, 0);
        assert_eq!(locks(), [name(&new)], "a quit takes its own");
    }

    /// The first plug-in used loads its own bundle, where the list says it is, and no folder is scanned
    /// for it; one that isn't there is looked for on another thread, once, and waited for. Without a
    /// window the host may scan where it is (#1587).
    #[test]
    fn a_plug_in_is_found_without_a_scan() {
        use std::sync::atomic::AtomicBool;
        static ST: PluginList = PluginList::new();
        static SCANNED: AtomicBool = AtomicBool::new(false);
        static GO: AtomicBool = AtomicBool::new(false);
        thread_local!(static ASKED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) });
        let entry = |path: &str| Some(PluginEntry { id: "clap:a".into(), name: "A".into(), vendor: String::new(), format: "CLAP", category: "Special", path: path.into(), version: String::new() });
        let host = Host {
            scanned: || SCANNED.load(Ordering::Acquire),
            know: |id, p| {
                ASKED.with(|a| a.borrow_mut().push(format!("{id} at {}", p.display())));
                p == std::path::Path::new("here.clap")
            },
        };
        let scan: fn() -> Vec<PluginEntry> = || {
            assert_eq!(std::thread::current().name(), Some("plug-in scan"), "never on the window's thread");
            while !GO.load(Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            SCANNED.store(true, Ordering::Release);
            vec![]
        };
        let ask = |e: Option<PluginEntry>, window: bool| reach("clap:a", host, window, &ST, e, scan);
        assert_eq!(ask(entry("here.clap"), true), Ok(Reached(())));
        assert_eq!(ASKED.with(|a| a.borrow().clone()), ["clap:a at here.clap"]);
        for e in [entry("moved.clap"), entry(""), None] {
            assert_eq!(ask(e, false), Ok(Reached(())), "no window: the host looks itself");
        }
        assert!(!ST.scanning.load(Ordering::Acquire), "nothing scanned so far");
        // moved: a scan of its own, and the plug-in waits for it
        assert_eq!(ask(entry("moved.clap"), true), Err(WAITING_FOR_SCAN.into()));
        assert!(ST.scanning.load(Ordering::Acquire));
        GO.store(true, Ordering::Release);
        assert!(ended_in(&ST, std::time::Duration::from_secs(600)));
        assert_eq!(ask(None, true), Ok(Reached(())), "the host has its folders now");
        // (a scan that came to nothing isn't begun again and again)
        SCANNED.store(false, Ordering::Release);
        assert!(ask(None, true).is_err_and(|e| e.contains("Rescan Plug-Ins")) && !ST.scanning.load(Ordering::Acquire));
        // the hosts themselves: a bundle that isn't there, or isn't one, is none, and nothing is scanned
        let dir = crate::test_dir::TestDir::new("know-1587");
        for (host, id, ext) in [(host_of("clap:x"), "clap:x", "clap"), (host_of("vst3:x"), "vst3:x", "vst3")] {
            let p = dir.join(format!("x.{ext}"));
            let before = (host.scanned)();
            assert!(!(host.know)(id, &p), "no file");
            std::fs::write(&p, b"no plug-in").unwrap();
            assert!(!(host.know)(id, &p), "no plug-in");
            assert!(before || !(host.scanned)(), "{ext}: no scan");
        }
        // what asks the hosts for a plug-in wants the word of `reach` for it (#1745): they are named in
        // those functions alone
        let text = crate::test_dir::repo_text("src/plugins.rs").expect("this file");
        for (ask, by) in [(concat!("_host::instantiate_", "plugin("), "load(id: &str, _: Reached)"), (concat!("_host::plugin_", "info("), "read_table(id: &str, _: Reached)")] {
            let places: Vec<&str> = text.split("\nfn ").filter(|f| f.split("\n}\n").next().is_some_and(|f| f.contains(ask))).collect();
            assert!(places.len() == 1 && places[0].starts_with(by), "{ask}: {}", places.len());
            assert_eq!(text.matches(ask).count(), 2, "{ask}: both hosts, there alone");
        }
    }

    /// Rescan runs on a thread of its own, under the scanning flag: the window isn't held up
    /// by a scan that hangs, plug-ins wait while it runs, and a second Rescan doesn't start
    /// beside it; when it ends the list is its own and its count is there to say (#737).
    #[test]
    fn a_rescan_never_holds_up_the_window() {
        use std::sync::atomic::AtomicBool;
        use std::time::{Duration, Instant};
        static ST: PluginList = PluginList::new();
        static GO: AtomicBool = AtomicBool::new(false);
        fn hanging_scan() -> Vec<PluginEntry> {
            // (stuck until let go - or 3 s, so the test ends even when the scan holds it up)
            let t = Instant::now();
            while !GO.load(Ordering::SeqCst) && t.elapsed() < Duration::from_secs(3) {
                std::thread::sleep(Duration::from_millis(5));
            }
            vec![PluginEntry { id: "clap:test.rescan".into(), name: "Rescanned".into(), vendor: String::new(), format: "CLAP", category: "Special", path: String::new(), version: String::new() }]
        }
        let t0 = Instant::now();
        assert!(rescan_in(&ST, hanging_scan), "the rescan starts");
        assert!(t0.elapsed() < Duration::from_secs(1), "the window isn't held up: {:?}", t0.elapsed());
        assert!(ST.scanning.load(Ordering::Acquire), "plug-ins wait while it runs");
        assert!(!rescan_in(&ST, hanging_scan), "a second one doesn't start beside it");
        GO.store(true, Ordering::SeqCst);
        let t = Instant::now();
        while ST.scanning.load(Ordering::Acquire) && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(ST.list.lock().unwrap().as_ref().map(|v| v.len()), Some(1), "its list");
        assert_eq!((ST.take_found(), ST.take_found()), (Some(1), None), "its count to say, once");
    }

    /// A plug-in whose table was read before answers while a scan runs (a Rescan): its info is
    /// there and its controls turn; one never read waits for the scan (#912: every loaded
    /// plug-in read as missing during a Rescan).
    #[test]
    fn a_read_plug_in_answers_during_a_scan() {
        let base = crate::fx::info("gain").unwrap();
        let id: &'static str = "clap:test.read-before-the-rescan";
        let info: &'static PluginInfo = Box::leak(Box::new(PluginInfo { id, ..base.clone() }));
        remember_info(info.id, info);
        SCAN_RUNNING_HERE.with(|r| r.set(true));
        let got = super::info(id).map(|i| i.id);
        let other = super::info("clap:test.never-read").map(|i| i.id);
        let mut d = crate::model::Device::new(1, "gain").unwrap();
        d.kind = id.into();
        let pid = base.params[0].id;
        d.set(pid, base.params[0].max);
        let now = d.get(pid);
        SCAN_RUNNING_HERE.with(|r| r.set(false));
        assert_eq!(got, Some(id), "its table answers during the scan");
        assert_eq!(other, None, "one never read waits for the scan");
        assert_eq!(now, Some(base.params[0].max), "its control turns");
    }

    /// An orderly quit during a scan: the bundle being loaded moments ago isn't left out of the
    /// next start's scans; one loading for longer than a minute (it hung) still is (#739).
    #[test]
    fn quitting_during_a_scan_leaves_out_only_a_hung_bundle() {
        let td = crate::test_dir::TestDir::new("scan-quit");
        let dir = td.join("home");
        std::fs::create_dir_all(&dir).unwrap();
        // a CLAP load begun just now, a VST3 load begun ten minutes ago
        scan_guard::note(&dir, "clap", Some(std::path::Path::new("C:/Plugins/Fresh.clap")));
        scan_guard::note(&dir, "vst3", Some(std::path::Path::new("C:/Plugins/Hung.vst3")));
        let (mine, _) = scan_guard::names(&dir, "vst3", std::process::id());
        let old = std::fs::File::options().write(true).open(&mine).unwrap();
        old.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(600)).unwrap();
        drop(old);
        finish_at(&dir, 0);
        // (the next start is another copy: what this one left is a copy's that ended)
        for host in ["clap", "vst3"] {
            let (m, _) = scan_guard::names(&dir, host, std::process::id());
            if m.exists() {
                std::fs::rename(&m, scan_guard::names(&dir, host, GONE).0).unwrap();
            }
        }
        let skip = scan_guard::take_hung(&dir);
        assert!(!skip.contains(&std::path::PathBuf::from("C:/Plugins/Fresh.clap")), "the load the quit cut short isn't left out: {skip:?}");
        assert!(skip.contains(&std::path::PathBuf::from("C:/Plugins/Hung.vst3")), "the one that hung still is: {skip:?}");
    }

    /// A bundle whose load the scan thread starts after the quit began (between `quitting` and
    /// the forced exit) isn't noted, so the next start doesn't leave it out for good (#1037).
    #[test]
    fn a_load_begun_after_quitting_isnt_noted() {
        let td = crate::test_dir::TestDir::new("scan-late");
        let dir = td.join("home");
        std::fs::create_dir_all(&dir).unwrap();
        scan_guard::quitting(&dir);
        scan_guard::note(&dir, "vst3", Some(std::path::Path::new("C:/Plugins/Late.vst3")));
        // (the next start is another copy: what this one left is a copy's that ended)
        for host in ["clap", "vst3"] {
            let (m, _) = scan_guard::names(&dir, host, std::process::id());
            if m.exists() {
                std::fs::rename(&m, scan_guard::names(&dir, host, GONE).0).unwrap();
            }
        }
        let skip = scan_guard::take_hung(&dir);
        assert!(!skip.contains(&std::path::PathBuf::from("C:/Plugins/Late.vst3")), "a load begun after quitting isn't left out: {skip:?}");
    }

    /// Two copies running: a start doesn't count the other copy's live scan as hung, nor take
    /// away its note on quitting; a copy that ended (its lock let go, or never there) is counted
    /// (#825: one shared note had no owner, so a second copy marked the first's plug-in hung).
    #[test]
    fn another_copys_live_scan_is_left_alone() {
        let td = crate::test_dir::TestDir::new("scan-two-copies");
        let dir = td.join("home");
        std::fs::create_dir_all(&dir).unwrap();
        // this copy is loading A: a second start (in the same folder) leaves it out of nothing
        scan_guard::note(&dir, "clap", Some(std::path::Path::new("C:/Plugins/A.clap")));
        assert!(scan_guard::take_hung(&dir).is_empty(), "a live copy's scan isn't hung");
        assert!(scan_guard::names(&dir, "clap", std::process::id()).0.exists(), "and its note stays");
        scan_guard::note(&dir, "clap", None);
        // another copy, alive (its lock held), loading B: left alone, by a start and by a quit
        const ALIVE: u32 = 4_000_002;
        let (m, lock) = scan_guard::names(&dir, "vst3", ALIVE);
        std::fs::write(&m, "C:/Plugins/B.vst3").unwrap();
        let held = std::fs::File::create(&lock).unwrap();
        held.try_lock().unwrap();
        assert!(scan_guard::take_hung(&dir).is_empty(), "a live copy's note isn't counted");
        scan_guard::quitting(&dir);
        assert!(m.exists(), "nor taken away by this copy's quit");
        // that copy gone (its lock let go): its note is counted, and tidied away
        drop(held);
        // (let go a moment later when another test starts a program just then: on Linux and macOS the
        // new process has the file open too until it runs its own)
        let mut hung = vec![];
        for _ in 0..1_000 {
            hung = scan_guard::take_hung(&dir);
            if !hung.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(hung, vec![std::path::PathBuf::from("C:/Plugins/B.vst3")]);
        assert!(!m.exists() && !lock.exists(), "its note and lock file tidied away");
    }

    /// With no saved list, the first scan runs on a thread of its own: a scan that hangs (a
    /// plug-in stuck while it loads) leaves the window going, with an empty list until the scan
    /// ends, and is started once however often the list is asked for (#652).
    #[test]
    fn the_first_scan_never_holds_up_the_window() {
        use std::sync::atomic::{AtomicBool, AtomicUsize};
        use std::time::{Duration, Instant};
        static ST: PluginList = PluginList::new();
        static GO: AtomicBool = AtomicBool::new(false);
        static SCANS: AtomicUsize = AtomicUsize::new(0);
        fn hanging_scan() -> Vec<PluginEntry> {
            SCANS.fetch_add(1, Ordering::SeqCst);
            // (stuck until let go - or 4 s, so the test ends even when the scan holds it up)
            let t = Instant::now();
            while !GO.load(Ordering::Acquire) && t.elapsed() < Duration::from_secs(4) {
                std::thread::sleep(Duration::from_millis(5));
            }
            vec![PluginEntry { id: "clap:test.scanned".into(), name: "Scanned".into(), vendor: String::new(), format: "CLAP", category: "Special", path: String::new(), version: String::new() }]
        }
        let t = Instant::now();
        for _ in 0..5 {
            assert!(list_in(&ST, || None, hanging_scan).is_empty(), "empty while the scan runs");
        }
        assert!(t.elapsed() < Duration::from_secs(2), "the caller goes on at once: {:?}", t.elapsed());
        assert!(ST.scanning.load(Ordering::Acquire), "the scan runs");
        GO.store(true, Ordering::Release);
        let t = Instant::now();
        while ST.scanning.load(Ordering::Acquire) && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let got = list_in(&ST, || None, hanging_scan);
        assert_eq!(got.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["clap:test.scanned"], "the scan's list once it ends");
        assert_eq!(SCANS.load(Ordering::SeqCst), 1, "one scan");
    }

    /// The first scan can be waited for, so an export made where no scan was saved yet finds the
    /// plug-ins that are here (#1565); one that never ends isn't waited for for good.
    #[test]
    fn the_first_scan_can_be_waited_for() {
        use std::time::{Duration, Instant};
        static ST: PluginList = PluginList::new();
        fn slow_scan() -> Vec<PluginEntry> {
            std::thread::sleep(Duration::from_millis(400));
            vec![PluginEntry { id: "clap:test.slow".into(), name: "Slow".into(), vendor: String::new(), format: "CLAP", category: "Special", path: String::new(), version: String::new() }]
        }
        assert!(list_in(&ST, || None, slow_scan).is_empty(), "the scan begins");
        assert!(!ended_in(&ST, Duration::from_millis(30)), "not ended yet");
        let t = Instant::now();
        assert!(ended_in(&ST, Duration::from_secs(20)) && t.elapsed() > Duration::from_millis(100));
        assert_eq!(list_in(&ST, || None, slow_scan).len(), 1, "its list is there at once");
    }

    #[test]
    fn hosted_ids_are_recognised() {
        assert!(is_hosted("clap:com.vendor.thing"));
        assert!(is_hosted("vst3:com.vendor.thing"));
        assert!(!is_hosted("auto_filter"));
        assert!(!is_hosted("eq_7band"));
    }

    #[test]
    fn tests_have_hosting_off_and_no_plugins() {
        assert!(hosting_disabled(), "tests must never scan the machine's real plug-ins");
        assert_eq!(search_override(), Some(Vec::new()), "tests scan no folder at all");
        assert!(list().is_empty());
        assert!(scan_hosted(false).is_empty());
        assert!(info("clap:com.vendor.thing").is_none());
        assert!(crate::fx::create("clap:com.vendor.thing").is_none());
    }

    /// #183 (the plug-in side): the quick exit after a plug-in was loaded keeps the code it is
    /// given and flushes printed output first. Runs itself as a child process, which prints a
    /// line without a newline (left in stdout's buffer) and ends through
    /// `finish_without_teardown(1)`.
    #[test]
    fn the_quick_exit_keeps_its_code_and_flushes_output() {
        const CHILD: &str = "ABLECRAFT_TEST_QUICK_EXIT_CHILD";
        if std::env::var_os(CHILD).is_some() {
            print!("window error noted");
            finish_without_teardown(1);
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "plugins::tests::the_quick_exit_keeps_its_code_and_flushes_output", "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(1), "the exit code given (stdout: {stdout})");
        assert!(stdout.contains("window error noted"), "the unfinished line was flushed: {stdout}");
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;

    fn e(id: &str, name: &str, format: &'static str, path: &str) -> PluginEntry {
        PluginEntry { id: id.into(), name: name.into(), vendor: "Maker".into(), format, category: "Reverb", path: path.into(), version: "1.2".into() }
    }

    #[test]
    fn same_named_plug_ins_can_be_told_apart() {
        // (two of one version in folders of one name: by their ids, in full where those begin alike; and
        // one plug-in there twice by where it is - #1767)
        let (a, b) = ("C:/Common/VST3/Comp.vst3", "C:/Users/me/VST3/Comp.vst3");
        for (x, y) in [("vst3:AAAAAAAA11", "vst3:BBBBBBBB11"), ("vst3:AAAAAAAA11", "vst3:AAAAAAAA22"), ("vst3:A", "vst3:A")] {
            let labels = plugin_labels(&[e(x, "Comp", "VST3", a), e(y, "Comp", "VST3", b), e("vst3:C", "Comp", "VST3", "D:/Mine/Comp.vst3")]);
            assert!(labels[0] != labels[1] && labels[2] == "Comp (VST3, Mine)", "{labels:?}");
            assert!(x != y || labels[0].contains(a), "{labels:?}");
        }
        let mut newer = e("vst3:B", "Comp", "VST3", b);
        newer.version = "2.0".into();
        assert_eq!(plugin_labels(&[e("vst3:A", "Comp", "VST3", a), newer]), ["Comp (VST3, v1.2)", "Comp (VST3, v2.0)"]);
        let list = vec![
            e("vst3:A", "Doom Comp", "VST3", "C:/Common/VST3/Doom Comp.vst3"),
            e("clap:a", "Doom Comp", "CLAP", "C:/Common/CLAP/Doom Comp.clap"),
            e("vst3:B", "Other", "VST3", "C:/x/Other.vst3"),
        ];
        assert_eq!(plugin_labels(&list), vec!["Doom Comp (VST3)", "Doom Comp (CLAP)", "Other"]);
        // two VST3 copies in different folders: the folder tells them apart
        let list = vec![e("vst3:A", "Doom Comp", "VST3", "C:/Common/VST3/Doom Comp.vst3"), e("vst3:B", "Doom Comp", "VST3", "D:/MyPlugins/Doom Comp.vst3")];
        assert_eq!(plugin_labels(&list), vec!["Doom Comp (VST3, VST3)", "Doom Comp (VST3, MyPlugins)"]);
        assert!(plugin_origin(&list[1]).contains("D:/MyPlugins/Doom Comp.vst3"));
    }
}

/// The plug-in folders are set up once without waiting on themselves: the first plug-in scan or
/// plug-in added froze AbleCraft for good (a OnceLock set from inside its own initialisation).
#[cfg(test)]
mod configure_tests {
    use super::*;

    #[test]
    fn setting_up_the_folders_never_waits_on_itself() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let done: &'static OnceLock<()> = Box::leak(Box::new(OnceLock::new()));
            // (the saved settings' path, as a real start takes - the folders of an empty test dir)
            let dir = crate::test_dir::TestDir::new("cfg");
            configure_in(done, None, || (false, vec![dir.to_string_lossy().to_string()]));
            let first = done.get().is_some();
            configure_in(done, None, || panic!("set up twice"));
            // (put the hosts back on the tests' own empty folder)
            let none = search_override().unwrap_or_default();
            soundcraft_clap_host::set_search_paths(Some(none.clone()));
            soundcraft_vst3_host::set_search_paths(Some(none));
            let _ = tx.send(first);
        });
        let r = rx.recv_timeout(std::time::Duration::from_secs(10));
        assert_eq!(r, Ok(true), "set up once, without hanging");
    }

    /// The folder tests set the hosts' folders, which every test shares: one at a time.
    static FOLDERS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// The scan loads bundles one by one only from the folders set: with the standard ones
    /// turned off, none of those (#602).
    #[test]
    fn the_scan_reads_only_the_folders_set() {
        let _one = FOLDERS.lock().unwrap_or_else(|p| p.into_inner());
        let done: &'static OnceLock<()> = Box::leak(Box::new(OnceLock::new()));
        let dir = crate::test_dir::TestDir::new("cfg-only");
        set_folders_in(done, None, false, &[dir.to_string_lossy().to_string()]);
        let got = vst3_scan_dirs();
        set_folders_in(Box::leak(Box::new(OnceLock::new())), None, true, &[]);
        let back = vst3_scan_dirs();
        let none = search_override().unwrap_or_default();
        soundcraft_clap_host::set_search_paths(Some(none.clone()));
        keep_vst3_dirs(Some(none.clone()));
        soundcraft_vst3_host::set_search_paths(Some(none));
        assert_eq!(got, vec![dir.to_path_buf()], "only the person's folder");
        assert_eq!(back, soundcraft_vst3_host::scan::default_search_paths(), "the standard ones when they are on");
    }

    /// The first folder change of a session (Settings > Plug-Ins) counts as set up: a later
    /// `configure` doesn't put the saved, old folders back over it before it is saved (#363).
    #[test]
    fn a_folder_change_is_not_undone_by_the_saved_folders() {
        let _one = FOLDERS.lock().unwrap_or_else(|p| p.into_inner());
        let done: &'static OnceLock<()> = Box::leak(Box::new(OnceLock::new()));
        let dir = crate::test_dir::TestDir::new("cfg-new");
        set_folders_in(done, None, false, &[dir.to_string_lossy().to_string()]);
        let r = std::panic::catch_unwind(|| configure_in(done, None, || panic!("the saved folders were put back")));
        let none = search_override().unwrap_or_default();
        soundcraft_clap_host::set_search_paths(Some(none.clone()));
        soundcraft_vst3_host::set_search_paths(Some(none));
        assert!(r.is_ok(), "the change stays");
    }
}

/// Loads each installed plug-in bundle on its own, with a time limit, and says which hang.
/// Run by hand: `cargo test plugin_bundle_probe -- --ignored --nocapture`.
#[cfg(test)]
mod bundle_probe {
    #[test]
    #[ignore]
    fn plugin_bundle_probe() {
        let mut paths: Vec<(bool, std::path::PathBuf)> = vec![];
        for d in soundcraft_vst3_host::scan::default_search_paths() {
            for b in soundcraft_vst3_host::scan::find_bundles(&[d]) {
                paths.push((true, b));
            }
        }
        for d in ["C:/Program Files/Common Files/CLAP"] {
            for e in walk(std::path::Path::new(d)) {
                paths.push((false, e));
            }
        }
        for (vst, p) in paths {
            let (tx, rx) = std::sync::mpsc::channel();
            let q = p.clone();
            let t0 = std::time::Instant::now();
            std::thread::spawn(move || {
                let r = if vst {
                    soundcraft_vst3_host::load_bundle(&q).map(|v| v.iter().map(|d| d.name.clone()).collect::<Vec<_>>()).map_err(|e| e.to_string())
                } else {
                    soundcraft_clap_host::load_bundle(&q).map(|v| v.iter().map(|d| d.name.clone()).collect::<Vec<_>>()).map_err(|e| e.to_string())
                };
                let _ = tx.send(r);
            });
            match rx.recv_timeout(std::time::Duration::from_secs(25)) {
                Ok(r) => println!("{:.1}s {} -> {:?}", t0.elapsed().as_secs_f64(), p.display(), r),
                Err(_) => println!("HANG (25 s) {}", p.display()),
            }
        }
    }

    fn walk(d: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut out = vec![];
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "clap") {
                out.push(p);
            } else if p.is_dir() {
                out.extend(walk(&p));
            }
        }
        out
    }
}

/// A VST3 plug-in's id from a Set saved on Windows names the same plug-in on Linux and macOS,
/// where the class id is written in the other byte order (Surge XT's, as each system lists it).
#[cfg(test)]
mod vst3_id_tests {
    use super::*;

    #[test]
    fn a_windows_vst3_id_names_the_same_plugin_elsewhere() {
        let windows = "vst3:01EFCDAB8291EBFA566D624153675854";
        let linux = "vst3:ABCDEF019182FAEB566D624153675854";
        assert_eq!(soundcraft_vst3_host::other_byte_order(windows).as_deref(), Some(linux));
        assert_eq!(soundcraft_vst3_host::other_byte_order(linux).as_deref(), Some(windows), "and back");
        assert!(same_plugin(windows, linux) && same_plugin(linux, windows));
        assert!(!same_plugin(windows, "vst3:01EFCDAB8291EBFA566D624153465854"), "another plug-in (Surge XT Effects) is not it");
        assert!(!same_plugin("clap:org.surge-synth-team.surge-xt", "clap:org.surge-synth-team.surge-xt-fx"));
    }
}
