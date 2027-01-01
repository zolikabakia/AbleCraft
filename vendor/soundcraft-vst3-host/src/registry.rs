//! The process-wide VST3 registry: scan cache, leaked `PluginInfo`s, instantiation.

use crate::ffi::{Bundle, Instance, PARAM_BYPASS, PARAM_HIDDEN, PARAM_READ_ONLY, RawParam};
use crate::plugin::Vst3Plugin;
use crate::scan as paths;
use crate::{AUDIO_MODULE_CLASS, Vst3Descriptor, Vst3Error, parse_id};
use soundcraft_dsp::{ParamInfo, Plugin, PluginInfo, Taper, Unit};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Most labels read for a stepped parameter (more steps are shown as a plain range).
const MAX_CHOICES: i32 = 128;

#[derive(Default)]
struct Registry {
    /// Replaces the standard search folders when set (tests, `AUDIOCRAFT_PLUGIN_PATH`).
    search_override: Option<Vec<PathBuf>>,
    scanned: Option<Vec<Vst3Descriptor>>,
    /// Plug-ins loaded from where a saved list says they are, with no folder scanned (see `know`).
    known: Vec<Vst3Descriptor>,
    /// User-added folders, scanned in addition to the standard (or overridden) ones.
    user_dirs: Vec<PathBuf>,
    /// One leaked `PluginInfo` per plugin type that was actually instantiated (bounded by the
    /// number of distinct installed plugins).
    infos: HashMap<String, &'static PluginInfo>,
    /// Ids that failed to instantiate (not retried every UI frame).
    failed: HashSet<String>,
}

fn registry() -> &'static Mutex<Registry> {
    static R: OnceLock<Mutex<Registry>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Registry::default()))
}

/// Descriptors of every audio module class in one `.vst3`.
pub fn load_bundle(path: &Path) -> Result<Vec<Vst3Descriptor>, Vst3Error> {
    let b = Bundle::load(path)?;
    Ok(b.classes()
        .into_iter()
        .filter(|c| c.category == AUDIO_MODULE_CLASS)
        .map(|c| {
            let subs = paths::split_sub_categories(&c.sub_categories);
            let class_id = crate::ffi::hex(&c.cid);
            Vst3Descriptor {
                id: format!("{}{class_id}", crate::ID_PREFIX),
                category: paths::category_from_sub_categories(&subs),
                is_instrument: paths::is_instrument(&subs),
                class_id,
                name: if c.name.is_empty() { "VST3 plugin".to_string() } else { c.name },
                vendor: c.vendor,
                version: c.version,
                sdk_version: c.sdk_version,
                sub_categories: subs,
                path: path.to_path_buf(),
            }
        })
        .collect())
}

/// Bundles every scan leaves out. Added by AbleCraft: one that hung or crashed a scan before is
/// skipped, so it can't stop the next scan from ending (AbleCraft #652).
static SKIPPED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Told each bundle a scan is about to load (`Some`), and `None` once the scan is through.
/// Added by AbleCraft, which notes the bundle on disk first, so one that never comes back is
/// known at the next start (AbleCraft #652).
static LOAD_WATCH: Mutex<Option<fn(Option<&Path>)>> = Mutex::new(None);

/// The bundles scans leave out (see `SKIPPED`).
pub fn set_skipped(paths: Vec<PathBuf>) {
    *SKIPPED.lock().unwrap_or_else(PoisonError::into_inner) = paths;
}

/// The function told each bundle before it loads (see `LOAD_WATCH`).
pub fn set_load_watch(watch: Option<fn(Option<&Path>)>) {
    *LOAD_WATCH.lock().unwrap_or_else(PoisonError::into_inner) = watch;
}

/// Scans `dirs` (uncached). Unloadable files are logged and skipped; the first plugin with a
/// given id wins.
pub fn scan_paths(dirs: &[PathBuf]) -> Vec<Vst3Descriptor> {
    let mut out: Vec<Vst3Descriptor> = Vec::new();
    let skipped = SKIPPED.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let watch = *LOAD_WATCH.lock().unwrap_or_else(PoisonError::into_inner);
    for path in paths::find_bundles(dirs) {
        if skipped.contains(&path) {
            log::warn!("{} left out: it hung or crashed an earlier scan", path.display());
            continue;
        }
        if let Some(w) = watch {
            w(Some(&path));
        }
        match load_bundle(&path) {
            Ok(ds) => {
                for d in ds {
                    if !out.iter().any(|o| o.id == d.id) {
                        out.push(d);
                    }
                }
            }
            Err(e) => log::warn!("{e}"),
        }
    }
    if let Some(w) = watch {
        w(None);
    }
    out.sort_by_key(|d| d.name.to_lowercase());
    out
}

/// Makes plug-in `id` known from its bundle `path` alone, where a list saved by an earlier scan says it
/// is, so that using it scans no folder. False when it isn't there (moved, or left out for hanging a
/// scan). Added by AbleCraft: the first plug-in used loaded every installed one (AbleCraft #1587).
pub fn know(id: &str, path: &Path) -> bool {
    let is = |d: &Vst3Descriptor| d.id == id || crate::same_class(id, &d.id);
    {
        let r = registry().lock().unwrap_or_else(PoisonError::into_inner);
        if r.scanned.iter().flatten().chain(&r.known).any(is) {
            return true;
        }
    }
    if !path.exists() || SKIPPED.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|p| p == path) {
        return false;
    }
    let watch = *LOAD_WATCH.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(w) = watch {
        w(Some(path));
    }
    let found = load_bundle(path);
    if let Some(w) = watch {
        w(None);
    }
    let found = found.unwrap_or_else(|e| {
        log::warn!("{e}");
        Vec::new()
    });
    let there = found.iter().any(is);
    registry().lock().unwrap_or_else(PoisonError::into_inner).known.extend(found);
    there
}

fn ensure_scanned(r: &mut Registry) -> &Vec<Vst3Descriptor> {
    if r.scanned.is_none() {
        let mut dirs = r.search_override.clone().unwrap_or_else(paths::default_search_paths);
        for d in &r.user_dirs {
            if !dirs.iter().any(|x| x == d) {
                dirs.push(d.clone());
            }
        }
        r.scanned = Some(scan_paths(&dirs));
    }
    r.scanned.get_or_insert_with(Vec::new)
}

pub fn scan() -> Vec<Vst3Descriptor> {
    let mut r = registry().lock().unwrap_or_else(PoisonError::into_inner);
    ensure_scanned(&mut r).clone()
}

/// Replace the standard search folders (`None` restores them) and forget the cached scan.
/// Added by AudioCraft so tests never scan or load the system's real plug-ins.
pub fn set_search_paths(dirs: Option<Vec<PathBuf>>) {
    let mut r = registry().lock().unwrap_or_else(PoisonError::into_inner);
    r.search_override = dirs;
    r.scanned = None;
    r.known.clear();
    r.failed.clear();
}

/// Replace the user-added scan folders (the standard folders still apply unless
/// `set_search_paths` overrode them). The cached scan is dropped.
pub fn set_user_dirs(dirs: Vec<PathBuf>) {
    let mut r = registry().lock().unwrap_or_else(PoisonError::into_inner);
    if r.user_dirs == dirs {
        return;
    }
    r.user_dirs = dirs;
    r.scanned = None;
    r.known.clear();
    r.failed.clear();
}

/// The user-added scan folders.
pub fn user_dirs() -> Vec<PathBuf> {
    registry().lock().unwrap_or_else(PoisonError::into_inner).user_dirs.clone()
}

pub fn cached() -> Option<Vec<Vst3Descriptor>> {
    registry().lock().unwrap_or_else(PoisonError::into_inner).scanned.clone()
}

pub fn rescan() -> Vec<Vst3Descriptor> {
    let mut r = registry().lock().unwrap_or_else(PoisonError::into_inner);
    r.scanned = None;
    r.known.clear();
    r.failed.clear();
    ensure_scanned(&mut r).clone()
}

pub fn add_search_dir(dir: &Path) -> usize {
    let mut r = registry().lock().unwrap_or_else(PoisonError::into_inner);
    if !r.user_dirs.iter().any(|d| d == dir) {
        r.user_dirs.push(dir.to_path_buf());
    }
    let found = scan_paths(&[dir.to_path_buf()]);
    let n = found.len();
    let list = r.scanned.get_or_insert_with(Vec::new);
    for d in found {
        if !list.iter().any(|o| o.id == d.id) {
            list.push(d);
        }
    }
    n
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Maps a VST3 unit label to a SoundCraft display unit.
pub(crate) fn unit_from_label(units: &str) -> Unit {
    match units.trim().to_ascii_lowercase().as_str() {
        "db" => Unit::Db,
        "hz" => Unit::Hz,
        "ms" => Unit::Ms,
        "%" => Unit::Percent,
        "s" | "sec" | "secs" | "seconds" => Unit::Seconds,
        "st" | "semi" | "semitones" => Unit::Semitones,
        "ct" | "cent" | "cents" => Unit::Cents,
        _ => Unit::None,
    }
}

fn param_info(inst: &Instance, p: &RawParam) -> ParamInfo {
    let name = if p.title.is_empty() { format!("Param {}", p.id) } else { p.title.clone() };
    let base = ParamInfo {
        id: leak(p.id.to_string()),
        name: leak(name),
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: Unit::None,
        taper: Taper::Linear,
        choices: &[],
    };
    if p.step_count == 1 {
        return ParamInfo { unit: Unit::Toggle, default: p.default_normalized.round() as f32, ..base };
    }
    if (2..=MAX_CHOICES).contains(&p.step_count) {
        let steps = f64::from(p.step_count);
        let labels: Vec<&'static str> =
            (0..=p.step_count).map(|i| leak(inst.value_text(p.id, f64::from(i) / steps).unwrap_or_else(|| i.to_string()))).collect();
        return ParamInfo {
            max: p.step_count as f32,
            default: (p.default_normalized * steps).round() as f32,
            unit: Unit::Choice,
            choices: Box::leak(labels.into_boxed_slice()),
            ..base
        };
    }
    // Continuous (or too many steps for a menu): plain range from the controller.
    let unit = unit_from_label(&p.units);
    match (inst.to_plain(p.id, 0.0), inst.to_plain(p.id, 1.0)) {
        (Some(lo), Some(hi)) if hi > lo && (lo as f32).is_finite() && (hi as f32).is_finite() && (hi as f32) > (lo as f32) => {
            let default = inst.to_plain(p.id, p.default_normalized).map_or(lo, |d| d.clamp(lo, hi));
            // A logarithmic plugin mapping (frequency knobs) shows its geometric mean at mid travel.
            let taper = match inst.to_plain(p.id, 0.5) {
                Some(mid)
                    if lo > 0.0
                        && ((mid - (lo * hi).sqrt()).abs() <= 0.01 * (lo * hi).sqrt())
                        && (mid - (lo + hi) / 2.0).abs() > 0.01 * (hi - lo) =>
                {
                    Taper::Log
                }
                _ => Taper::Linear,
            };
            ParamInfo { min: lo as f32, max: hi as f32, default: default as f32, unit, taper, ..base }
        }
        _ => ParamInfo { default: p.default_normalized as f32, unit, ..base },
    }
}

/// Builds and leaks the `PluginInfo` for one plugin type. Called at most once per id (cached).
fn build_info(d: &Vst3Descriptor, inst: &Instance) -> &'static PluginInfo {
    let params: Vec<ParamInfo> =
        inst.params().iter().filter(|p| p.flags & (PARAM_HIDDEN | PARAM_READ_ONLY | PARAM_BYPASS) == 0).map(|p| param_info(inst, p)).collect();
    let short: String = d.name.chars().take(8).collect();
    Box::leak(Box::new(PluginInfo {
        id: leak(d.id.clone()),
        name: leak(d.name.clone()),
        short_name: leak(short),
        category: d.category,
        params: Box::leak(params.into_boxed_slice()),
        is_instrument: d.is_instrument,
        audiosuite: false,
    }))
}

/// Finds the descriptor, loads its binary and creates an instance plus its (cached) info.
fn instantiate_raw(id: &str) -> Result<(Instance, &'static PluginInfo), Vst3Error> {
    parse_id(id).ok_or_else(|| Vst3Error::NotFound(id.to_string()))?;
    let desc = {
        let mut r = registry().lock().unwrap_or_else(PoisonError::into_inner);
        if r.failed.contains(id) {
            return Err(Vst3Error::Instantiate(id.to_string(), "failed before".into()));
        }
        // (an id saved on another system may name the class in the other byte order: the
        // plugin found here under its own id - see `other_byte_order`)
        let find = |found: &[Vst3Descriptor]| found.iter().find(|d| d.id == id).or_else(|| found.iter().find(|d| crate::same_class(id, &d.id))).cloned();
        let known = if r.scanned.is_none() { find(&r.known) } else { None };
        known.or_else(|| find(ensure_scanned(&mut r))).ok_or_else(|| Vst3Error::NotFound(id.to_string()))?
    };
    let cid = parse_id(&desc.id).ok_or_else(|| Vst3Error::NotFound(id.to_string()))?;
    let made = Bundle::load(&desc.path).and_then(|b| b.instantiate(&cid));
    let mut r = registry().lock().unwrap_or_else(PoisonError::into_inner);
    match made {
        Ok(inst) => {
            let info = match r.infos.get(id) {
                Some(i) => *i,
                None => {
                    let i = build_info(&desc, &inst);
                    r.infos.insert(id.to_string(), i);
                    i
                }
            };
            Ok((inst, info))
        }
        Err(e) => {
            r.failed.insert(id.to_string());
            Err(e)
        }
    }
}

pub fn instantiate(id: &str) -> Result<Box<dyn Plugin>, Vst3Error> {
    Ok(Box::new(instantiate_plugin(id)?))
}

pub fn instantiate_plugin(id: &str) -> Result<Vst3Plugin, Vst3Error> {
    let (inst, info) = instantiate_raw(id)?;
    let mut p = Vst3Plugin::new(inst, info);
    p.prepare(48_000.0, 1024, 2);
    Ok(p)
}

pub fn plugin_info(id: &str) -> Option<&'static PluginInfo> {
    parse_id(id)?;
    {
        let r = registry().lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(i) = r.infos.get(id) {
            return Some(*i);
        }
        if r.failed.contains(id) {
            return None;
        }
    }
    // Instantiate once to learn the parameters (VST3 exposes them only on a live controller).
    instantiate_raw(id).ok().map(|(_, info)| info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_labels_map() {
        assert_eq!(unit_from_label("dB"), Unit::Db);
        assert_eq!(unit_from_label(" Hz "), Unit::Hz);
        assert_eq!(unit_from_label("%"), Unit::Percent);
        assert_eq!(unit_from_label("ms"), Unit::Ms);
        assert_eq!(unit_from_label("sec"), Unit::Seconds);
        assert_eq!(unit_from_label("cents"), Unit::Cents);
        assert_eq!(unit_from_label("st"), Unit::Semitones);
        assert_eq!(unit_from_label("furlongs"), Unit::None);
    }
}
