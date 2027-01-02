//! AbleCraft's sound library: an original "Core Library" of drum hits, 808s and loops that
//! AbleCraft synthesises itself on first start (no third-party audio), its drum kits in the open
//! `.ackit` kit file format, an index of everything in it for the browser, and the list of known
//! free libraries people can download and add as folders.

use crate::model::{AudioRef, Device, PadMix, Song, load_audio};
use base64::Engine;
use base64::prelude::BASE64_STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Bump when the generated sounds change, so old copies are rebuilt.
const LIBRARY_VERSION: u32 = 3;
const SR: u32 = 48_000;

pub fn library_dir() -> PathBuf {
    crate::prefs::chosen_dir(0).unwrap_or_else(|| crate::prefs::app_dir().join("Core Library"))
}

/// The person's own library: the same folder layout the original uses for its user library.
pub fn user_library_dir() -> PathBuf {
    crate::prefs::chosen_dir(1).unwrap_or_else(|| crate::prefs::app_dir().join("User Library"))
}

pub const USER_FOLDERS: [&str; 8] = ["Clips", "Defaults", "Grooves", "MIDI Tools", "Presets", "Samples", "Templates", "Tunings"];

/// The grooves in the User Library's Grooves folder, read once (the Groove chooser asks every
/// frame it is open) until `forget_user_grooves` - a section opened in the browser, a groove saved.
pub fn user_grooves() -> Vec<GrooveFile> {
    let mut g = USER_GROOVES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    g.get_or_insert_with(|| scan_dir(&user_library_dir().join("Grooves")).into_iter().filter(|it| it.category == "Groove").filter_map(|it| load_groove(&it.path).ok()).collect()).clone()
}

pub fn forget_user_grooves() {
    *USER_GROOVES.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

static USER_GROOVES: std::sync::Mutex<Option<Vec<GrooveFile>>> = std::sync::Mutex::new(None);

/// Makes the User Library folders when they are missing.
pub fn ensure_user_library() {
    for f in USER_FOLDERS {
        let _ = std::fs::create_dir_all(user_library_dir().join(f));
    }
}

// ------------------------------------------------------------------ kit files

/// One pad of a kit file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KitPad {
    /// MIDI note (36 = pad 1).
    pub note: u8,
    /// Sample file, relative to the kit file's folder when it lives beside it.
    pub path: String,
}

/// A kit read from its file: its name, the sample on each pad, the samples that couldn't be opened,
/// and what else is on its pads.
pub struct Kit {
    pub name: String,
    pub pads: Vec<Option<AudioRef>>,
    pub missing: Vec<String>,
    /// A Drum Kit with the pads' own mixing and effects, but without their samples.
    rest: Option<Device>,
}

impl Kit {
    /// Puts the kit in the Drum Kit `d`, in place of everything on its pads; its effects get ids of
    /// their own in `song`.
    pub fn put_in(self, song: &mut Song, d: &mut Device) {
        (d.preset, d.pads) = (self.name, self.pads);
        (d.pad_mix, d.chains, d.kit_returns) = (vec![], vec![], vec![]);
        (d.sel_chain, d.sel_in_chain) = (0, 0);
        // (its macros too: those of the kit before went on moving the new pads - #1776)
        d.macro_maps.clear();
        if let Some(mut rest) = self.rest {
            song.renew_device_ids(std::slice::from_mut(&mut rest));
            // (one of its modulators on the kit's own controls moves those of `d`)
            let as_read = rest.uid;
            crate::model::retarget_mods(std::slice::from_mut(&mut rest), &[(as_read, d.uid)]);
            if !rest.macro_maps.is_empty() {
                for id in rest.info().into_iter().flat_map(|i| i.params.iter()).map(|p| p.id).filter(|id| id.starts_with("macro")) {
                    d.set(id, rest.get(id).unwrap_or(0.0));
                }
            }
            (d.pad_mix, d.chains, d.kit_returns, d.macro_maps) = (rest.pad_mix, rest.chains, rest.kit_returns, rest.macro_maps);
        }
    }
}

/// An AbleCraft drum kit file (`.ackit`): plain JSON, so other tools can read and write it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KitFile {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub pads: Vec<KitPad>,
    /// What else is on the pads - level, pan, mute, solo, tuning, choke group, effects - as a Drum Kit
    /// without samples, when anything is (it was lost without a word - #1592; older kits have none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device: Option<Device>,
    /// The patches of the plug-ins in `device`, as a preset keeps them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    states: Vec<(u64, String)>,
}

pub const KIT_EXT: &str = "ackit";
/// The category of a sampled instrument (.sfz) in a folder.
pub const SFZ_CAT: &str = "Sampled Instrument";

/// Whether a file is a sampled instrument (.sfz, or a SoundFont .sf2).
pub fn is_sfz(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sfz") || e.eq_ignore_ascii_case("sf2"))
}

/// What to say after a kit was put in with some samples not there: which, and how to get them
/// back; None when every one was.
pub fn kit_missing_text(name: &str, missing: &[String]) -> Option<String> {
    let first = missing.first()?;
    Some(format!("{name}: {} of its samples couldn't be opened ({first}{}): their pads keep the place, and Locate Missing Samples can find them", missing.len(), if missing.len() > 1 { "..." } else { "" }))
}

/// Reads a kit file and loads its samples into its pads; `missing` names the samples that couldn't be
/// opened. Such a pad keeps its sample's path, without sound, as a Set does (#1091:
/// it came out empty and nothing was said, and saving lost the path for good).
pub fn load_kit(path: &Path) -> Result<Kit, String> {
    if is_sfz(path) {
        return Err(format!("{}: a sampled instrument - drop it on a MIDI track", path.display()));
    }
    // a rack or instrument preset saved by another program
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("adg") || e.eq_ignore_ascii_case("adv")) {
        let (name, pads, missing) = load_rack_preset(path)?;
        if pads.iter().all(Option::is_none) {
            return Err(if missing.is_empty() {
                format!("{}: no samples found in it (it may hold synths or effects only)", path.display())
            } else {
                format!("{}: none of its {} samples were found ({}...). Put them beside the file or in a Places folder.", path.display(), missing.len(), missing[0])
            });
        }
        return Ok(Kit { name, pads, missing, rest: None });
    }
    let text = crate::files::read_text_limited(path, PRESET_LIMIT)?;
    let mut kit: KitFile = serde_json::from_str(&text).map_err(|e| format!("{}: not a kit file ({e})", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut pads: Vec<Option<AudioRef>> = vec![None; crate::fx::KIT_PADS];
    let mut missing = vec![];
    for p in &kit.pads {
        let Some(i) = p.note.checked_sub(crate::fx::KIT_BASE_NOTE).map(|i| i as usize).filter(|i| *i < crate::fx::KIT_PADS) else { continue };
        let file = if Path::new(&p.path).is_absolute() { PathBuf::from(&p.path) } else { dir.join(&p.path) };
        let fs = file.to_string_lossy().to_string();
        // (a network path outside the kit's folder is never touched)
        let data = if may_open(&file, &[dir]) { load_audio(&fs).ok() } else { None };
        if data.is_none() {
            missing.push(file.file_name().map_or_else(|| fs.clone(), |n| n.to_string_lossy().to_string()));
        }
        pads[i] = Some(AudioRef { path: fs, data });
    }
    let mut rest = None;
    if let Some(mut d) = kit.device.take().filter(|d| d.kind == "drum_kit") {
        give_states(&mut d, kit.states, path)?;
        d.leave_set();
        d.pads.clear();
        if let Some((d, more)) = checked(d, dir) {
            missing.extend(more);
            rest = Some(d);
        }
    }
    Ok(Kit { name: kit.name, pads, missing, rest })
}

/// A rack preset read for its samples: its name, the pads, and the samples not found.
pub type RackPreset = (String, Vec<Option<AudioRef>>, Vec<String>);

/// Reads a rack or instrument preset saved by another program (.adg / .adv: XML, usually
/// gzip-compressed) for the samples it plays: a drum rack's pads by the note each listens to
/// (the files' own note numbering is counted down from 128), else its samples in order. A
/// sample is looked for where the file says, then beside the preset, then by name in the
/// preset's folder and the browser's Places. Returns the name, the 16 pads, and the names of
/// samples that couldn't be found.
pub fn load_rack_preset(path: &Path) -> Result<RackPreset, String> {
    look_again();
    let text = read_maybe_gz(path)?;
    let doc = roxmltree::Document::parse(&text).map_err(|e| format!("{}: not a preset file ({e})", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let (pads, missing) = rack_pads(doc.root(), dir, &crate::prefs::saved_places());
    Ok((name, pads, missing))
}

/// The largest kit, preset, groove or tuning file read (they are a few KB to a few MB).
const PRESET_LIMIT: u64 = 64 << 20;

/// A file of the original's (Set, rack or device preset): XML, usually gzip-compressed - read
/// up to 512 MB either way (a plain file past it is refused before it is read).
pub(crate) fn read_maybe_gz(path: &Path) -> Result<String, String> {
    if std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) > 512 << 20 {
        return Err(format!("{}: too big to open (more than 512 MB)", path.display()));
    }
    let raw = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if raw.starts_with(&[0x1f, 0x8b]) {
        // (unpacked up to 512 MB: a small file built to unpack to tens of GB would use up the
        // memory)
        match gunzip_limited(&raw, 512 << 20) {
            Ok(Some(text)) => Ok(text),
            Ok(None) => Err(format!("{}: too big to open (it unpacks to more than 512 MB)", path.display())),
            Err(e) => Err(format!("{}: can't unpack it ({e})", path.display())),
        }
    } else {
        Ok(String::from_utf8_lossy(&raw).into_owned())
    }
}

/// Gzip data unpacked as text, reading at most `limit` bytes: None when it unpacks to more.
fn gunzip_limited(raw: &[u8], limit: u64) -> std::io::Result<Option<String>> {
    use std::io::Read;
    // (bytes first, the size checked, then the text: a cut at the limit can fall inside a
    // character, which would read as bad text instead of "too big")
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(raw).take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Ok(None);
    }
    String::from_utf8(bytes).map(Some).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// The Groove chooser's library grooves are read once, not every frame it is open, and read
/// again after `forget_user_grooves` (opening a browser section, saving a groove) (#77).
#[cfg(test)]
mod groove_cache_tests {
    use super::*;

    #[test]
    fn library_grooves_are_read_once() {
        let _ = user_grooves();
        let stand_in = GrooveFile { format: "ablecraft-groove".into(), version: 1, name: "Kept".into(), grid: 0.25, length: 4.0, timing: vec![], velocity: vec![] };
        let before = USER_GROOVES.lock().unwrap().replace(vec![stand_in.clone()]);
        let kept = user_grooves();
        forget_user_grooves();
        let again = user_grooves();
        *USER_GROOVES.lock().unwrap() = before;
        assert_eq!(kept, vec![stand_in.clone()], "served from memory, not read again");
        assert!(!again.contains(&stand_in), "read afresh once forgotten");
    }
}

#[cfg(test)]
mod locate_tests {
    use super::*;

    /// Missing samples are looked for by name in a folder walked once for the whole load, the
    /// first found of a name as before (#39).
    #[test]
    fn missing_samples_are_found_from_one_walk() {
        let root = crate::test_dir::TestDir::new("locate");
        let deep = root.join("a").join("b");
        let _ = std::fs::create_dir_all(&deep);
        std::fs::write(deep.join("Kick.wav"), b"RIFF").unwrap();
        let gone = Some("Z:/old/Kick.wav".to_string());
        // (again when another test began a load meanwhile, for which the folders are read anew)
        let looks = || LOOKS.load(std::sync::atomic::Ordering::SeqCst);
        for k in 0..100 {
            let before = looks();
            let found = locate_sample(&gone, &None, &root, &[]);
            assert_eq!(found.as_deref(), Some(deep.join("Kick.wav").as_path()));
            // (the index is kept: a file added now isn't seen until it is walked again)
            std::fs::write(deep.join(format!("Snare{k}.wav")), b"RIFF").unwrap();
            let ix = name_index(&root);
            if looks() == before {
                assert!(ix.contains_key("kick.wav") && !ix.contains_key(&format!("snare{k}.wav")), "one walk for the load");
                return;
            }
        }
        panic!("another load each time");
    }
}

#[cfg(test)]
mod gz_limit_tests {
    /// Gzip text past the limit says "too big", even when the cut falls inside a character (#230).
    #[test]
    fn a_cut_inside_a_character_is_still_too_big() {
        use std::io::Write;
        let text = "\u{e9}".repeat(600);
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(text.as_bytes()).unwrap();
        let raw = enc.finish().unwrap();
        // 1,200 bytes of two-byte characters, cut at 1,001: inside one
        assert!(matches!(super::gunzip_limited(&raw, 1_000), Ok(None)));
        assert_eq!(super::gunzip_limited(&raw, 2_000).unwrap().unwrap(), text);
    }
}

/// The sample file a part of a preset or Set refers to: (absolute path, path relative to the
/// file), either of which may be missing.
pub(crate) fn sample_paths(n: roxmltree::Node) -> Option<(Option<String>, Option<String>)> {
    let fr = n.descendants().find(|d| d.has_tag_name("FileRef"))?;
    let abs = fr.children().find(|d| d.has_tag_name("Path")).and_then(|d| d.attribute("Value")).filter(|v| !v.is_empty()).map(str::to_string);
    let rel = fr.children().find(|d| d.has_tag_name("RelativePath")).and_then(|d| d.attribute("Value")).filter(|v| !v.is_empty()).map(str::to_string);
    // older files: the name and the folders as separate elements
    let rel = rel.or_else(|| {
        let fname = fr.children().find(|d| d.has_tag_name("Name")).and_then(|d| d.attribute("Value"))?;
        let dirs: Vec<&str> = fr.descendants().filter(|d| d.has_tag_name("RelativePathElement")).filter_map(|d| d.attribute("Dir")).collect();
        Some(dirs.iter().chain(std::iter::once(&fname)).copied().collect::<Vec<_>>().join("/"))
    });
    (abs.is_some() || rel.is_some()).then_some((abs, rel))
}

/// Whether `p` is a network or device path (Windows: `\\server\share\...`, `\\?\...`,
/// `\\.\...`, the NT form `\??\...`, or the same with forward slashes; anything else Windows
/// reads as a prefix but a plain drive letter). Touching one makes Windows connect to that
/// computer and hand it the person's sign-in (NTLM), and can stall until the network times out.
pub fn is_network_path(p: &Path) -> bool {
    if !cfg!(windows) {
        return false;
    }
    let s = p.to_string_lossy();
    let b = s.as_bytes();
    let slash = |c: u8| c == b'\\' || c == b'/';
    if (b.len() >= 2 && slash(b[0]) && slash(b[1])) || (b.len() >= 4 && slash(b[0]) && b[1] == b'?' && b[2] == b'?' && slash(b[3])) {
        return true;
    }
    matches!(p.components().next(), Some(std::path::Component::Prefix(x)) if !matches!(x.kind(), std::path::Prefix::Disk(_)))
}

/// The computer a network path names (`\\server\share\...` -> "server", lower case).
fn server_of(p: &Path) -> Option<String> {
    let s = p.to_string_lossy();
    let rest = s.trim_start_matches(['\\', '/']);
    let rest = rest.strip_prefix(r"?\UNC\").or_else(|| rest.strip_prefix("?/UNC/")).unwrap_or(rest);
    rest.split(['\\', '/']).next().filter(|x| !x.is_empty() && !matches!(*x, "?" | "." | "??")).map(|x| x.to_lowercase())
}

/// Network paths a Set or file named that weren't opened (`may_open` said no), for the
/// interface to tell the person after opening.
pub static REFUSED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Whether a file a Set, preset, kit or SFZ names may be opened: any local path, and a network
/// path only inside one of `roots` - folders the person chose (the file's own folder, Places) -
/// or on the same computer as one (a Set on `\\nas\projects`, its samples on `\\nas\samples`).
pub fn may_open(p: &Path, roots: &[&Path]) -> bool {
    let ok = !is_network_path(p) || roots.iter().any(|r| is_network_path(r) && (p.starts_with(r) || (server_of(r).is_some() && server_of(r) == server_of(p))));
    if !ok {
        // (each path once: a sample used by many clips is one sample)
        if let Ok(mut g) = REFUSED.lock() {
            let s = p.to_string_lossy().to_string();
            if g.len() < 64 && !g.contains(&s) {
                g.push(s);
            }
        }
    }
    ok
}

type Names = std::collections::HashMap<PathBuf, (std::time::Instant, std::sync::Arc<std::collections::HashMap<String, PathBuf>>)>;
/// The folders' files by name, as `name_index` read them last.
static KEPT: std::sync::LazyLock<std::sync::Mutex<Names>> = std::sync::LazyLock::new(Default::default);

/// How often `look_again` was called: a test running beside another that loads something can tell.
#[cfg(test)]
static LOOKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Another load or search begins: the folders are read anew for it. A sample copied there since the last
/// one was still missing for half a minute (#1777).
pub fn look_again() {
    if let Ok(mut m) = KEPT.lock() {
        #[cfg(test)]
        LOOKS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        m.clear();
    }
}

/// The files under `root` (four folders deep, the first 50,000), by lower-case name - the first
/// found of a name, as a walk would find it. Kept for half a minute: one load asks for many.
fn name_index(root: &Path) -> std::sync::Arc<std::collections::HashMap<String, PathBuf>> {
    if let Some((at, ix)) = KEPT.lock().ok().and_then(|m| m.get(root).cloned())
        && at.elapsed() < std::time::Duration::from_secs(30) {
            return ix;
        }
    let mut ix = std::collections::HashMap::new();
    let mut seen = 0usize;
    let mut stack = vec![(root.to_path_buf(), 0)];
    'walk: while let Some((d, depth)) = stack.pop() {
        // (folders read through craft-browse: src/places.rs)
        for e in crate::places::entries(&d) {
            seen += 1;
            if seen > 50_000 {
                break 'walk;
            }
            if e.folder {
                if depth < 4 {
                    stack.push((e.path, depth + 1));
                }
            } else {
                ix.entry(e.name.to_lowercase()).or_insert(e.path);
            }
        }
    }
    let ix = std::sync::Arc::new(ix);
    if let Ok(mut m) = KEPT.lock() {
        m.retain(|_, (at, _)| at.elapsed() < std::time::Duration::from_secs(30));
        m.insert(root.to_path_buf(), (std::time::Instant::now(), ix.clone()));
    }
    ix
}

/// Finds a sample a file refers to: where it says, then beside the file (or one folder up),
/// then by its name in the file's folder and the browser's Places (four folders deep).
pub(crate) fn locate_sample(abs: &Option<String>, rel: &Option<String>, dir: &Path, places: &[PathBuf]) -> Option<PathBuf> {
    let mut tries: Vec<PathBuf> = vec![];
    if let Some(a) = abs {
        tries.push(PathBuf::from(a));
    }
    if let Some(r) = rel {
        tries.push(dir.join(r));
        tries.push(dir.join("..").join(r));
        // a library folder added under Places holds the file at the same relative path
        for p in places {
            tries.push(p.join(r));
        }
    }
    // a library that moved (or lives on another drive): the end of the file's own path under
    // each Places folder - ".../Samples/Loops/Vocal/take.wav" is looked for as
    // "<place>/Samples/Loops/Vocal/take.wav", then "<place>/Loops/Vocal/take.wav" and so on
    if let Some(a) = abs {
        let parts: Vec<&str> = a.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
        for p in places {
            // (every ending of it, the longest first: of a deep path only the six longest were
            // tried, and then any file of that name was taken - #1435. The last 64 folders of one
            // deeper still)
            for k in parts.len().saturating_sub(64).max(1)..parts.len() {
                tries.push(parts[k..].iter().fold(p.clone(), |acc, s| acc.join(s)));
            }
        }
    }
    // (a network path the file names is never touched - unless it is in the file's own folder
    // or a Places folder: see `may_open`)
    let roots: Vec<&Path> = std::iter::once(dir).chain(places.iter().map(|p| p.as_path())).collect();
    if let Some(t) = tries.iter().find(|t| may_open(t, &roots) && t.is_file()) {
        return Some(t.clone());
    }
    let fname = abs.as_deref().or(rel.as_deref()).and_then(|p| p.rsplit(['/', '\\']).next())?.to_lowercase();
    // (each folder walked once for a whole load - its files by name - not once per missing
    // sample: 5,000 missing samples in a 100,000-file library were 500 million entries)
    for root in std::iter::once(dir.to_path_buf()).chain(places.iter().cloned()) {
        if let Some(p) = name_index(&root).get(&fname) {
            return Some(p.clone());
        }
    }
    None
}

/// A drum rack's 16 pads (by the note each pad listens to), or any other rack's samples in
/// order, read from the part of an XML document under `root`; with the names of the samples
/// that couldn't be found.
pub(crate) fn rack_pads(root: roxmltree::Node, dir: &Path, places: &[PathBuf]) -> (Vec<Option<AudioRef>>, Vec<String>) {
    let sample_of = sample_paths;
    let find = |abs: &Option<String>, rel: &Option<String>| locate_sample(abs, rel, dir, places);
    let mut pads: Vec<Option<AudioRef>> = vec![None; crate::fx::KIT_PADS];
    let mut later: Vec<AudioRef> = vec![];
    let mut missing: Vec<String> = vec![];
    // a sample that isn't found, or doesn't read, keeps its path on its pad with no sound - as
    // a clip's or a Sampler's does - and is named as missing: Locate Missing Samples finds it
    // later, and saving keeps it (it was dropped, the pad saved empty for good - #654)
    let mut load = |abs: &Option<String>, rel: &Option<String>| -> Option<AudioRef> {
        let name = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or("?").to_string();
        match find(abs, rel) {
            Some(f) => {
                let fs = f.to_string_lossy().to_string();
                match load_audio(&fs) {
                    Ok(data) => Some(AudioRef { path: fs, data: Some(data) }),
                    Err(_) => {
                        missing.push(name(&fs));
                        Some(AudioRef { path: fs, data: None })
                    }
                }
            }
            None => {
                let p = abs.clone().or_else(|| rel.clone())?;
                missing.push(name(&p));
                Some(AudioRef { path: p, data: None })
            }
        }
    };
    // a drum rack: each pad's branch has the note it listens to and the sample it plays (its own
    // pads only: a drum rack inside a pad layers its own sounds there - #716)
    let branches: Vec<roxmltree::Node> = own_drum_branches(root).into_iter().filter(|b| own_in_branch(*b, "ReceivingNote").is_some()).collect();
    if !branches.is_empty() {
        for b in branches {
            // (its sample, not the first file named in it: the preset a device came from is one too,
            // and a pad with only a synth has none - #1346)
            let Some((abs, rel)) = branch_sample(b) else { continue };
            let pad = branch_note(b).and_then(|n| n.checked_sub(crate::fx::KIT_BASE_NOTE as i32)).filter(|i| (0..crate::fx::KIT_PADS as i32).contains(i));
            // (a second layer on a pad stays out, and the import says so: it went to the first empty
            // pad, and that note played a sound it never had - #1436)
            if pad.is_some_and(|i| pads[i as usize].is_some()) {
                continue;
            }
            let Some(a) = load(&abs, &rel) else { continue };
            match pad {
                Some(i) => pads[i as usize] = Some(a),
                None => later.push(a),
            }
        }
    } else {
        // any other preset: its samples, in order, on the first pads
        let mut seen = std::collections::HashSet::new();
        for n in root.descendants().filter(|n| n.has_tag_name("SampleRef")) {
            if let Some((abs, rel)) = sample_of(n)
                && seen.insert((abs.clone(), rel.clone()))
                    && let Some(a) = load(&abs, &rel) {
                        later.push(a);
                    }
        }
    }
    // samples without a pad of their own fill the empty ones from the first pad shown (C1, as
    // a keyboard reaches) upward, then any left below it
    let first = crate::fx::KIT_FIRST_SHOWN as usize;
    for a in later {
        let free = (first..pads.len()).chain(0..first.min(pads.len())).find(|&i| pads[i].is_none());
        if let Some(i) = free {
            pads[i] = Some(a);
        }
    }
    (pads, missing)
}

/// The chains a preset is believed to keep beside its rack `rack`, not in it: the `BranchPresets` of
/// the preset whose `Device` the rack is (#1345).
pub(crate) fn branches_beside<'a, 'i>(rack: roxmltree::Node<'a, 'i>) -> Option<roxmltree::Node<'a, 'i>> {
    rack.ancestors().skip(1).take(2).find_map(|a| a.children().find(|c| c.has_tag_name("BranchPresets")))
}

/// Whether `n` is one of a drum rack's pad branches.
fn is_drum_branch(n: &roxmltree::Node) -> bool {
    n.is_element() && n.tag_name().name().contains("DrumBranch")
}

/// The pad branches of the drum rack at `root` (inside it, or beside it in a preset): its own, not
/// those of a drum rack inside one of its pads, whose notes claimed other pads (#716).
pub(crate) fn own_drum_branches<'a, 'i>(root: roxmltree::Node<'a, 'i>) -> Vec<roxmltree::Node<'a, 'i>> {
    let own = |of: roxmltree::Node<'a, 'i>| -> Vec<_> { of.descendants().filter(|n| is_drum_branch(n) && !n.ancestors().skip(1).take_while(|a| *a != of).any(|a| is_drum_branch(&a))).collect() };
    let inside = own(root);
    if inside.is_empty() { branches_beside(root).map(own).unwrap_or_default() } else { inside }
}

/// The note pad branch `b` listens to (the file counts the notes down from 128).
pub(crate) fn branch_note(b: roxmltree::Node) -> Option<i32> {
    own_in_branch(b, "ReceivingNote")?.attribute("Value")?.parse::<i32>().ok().map(|v| if v > 0 { 128 - v } else { v })
}

/// Where the sample pad branch `b` plays is.
pub(crate) fn branch_sample(b: roxmltree::Node) -> Option<(Option<String>, Option<String>)> {
    b.descendants().find(|d| d.has_tag_name("SampleRef")).and_then(sample_paths)
}

/// Pad branch `b`'s own `tag` element (its ReceivingNote): not one of a drum rack inside its pad.
pub(crate) fn own_in_branch<'a, 'i>(b: roxmltree::Node<'a, 'i>, tag: &str) -> Option<roxmltree::Node<'a, 'i>> {
    b.descendants().find(|d| d.has_tag_name(tag) && d.ancestors().find(is_drum_branch) == Some(b))
}

/// Writes the Drum Kit `d` (its plug-ins' patches taken by the caller) as a kit file; sample paths
/// inside the kit's folder are stored relative to it.
pub fn save_kit(path: &Path, name: &str, mut d: Device) -> Result<(), String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut out = vec![];
    for (i, p) in std::mem::take(&mut d.pads).iter().enumerate() {
        if let Some(a) = p {
            let ap = Path::new(&a.path);
            let rel = ap.strip_prefix(dir).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| a.path.clone());
            out.push(KitPad { note: crate::fx::KIT_BASE_NOTE + i as u8, path: rel });
        }
    }
    d.leave_set();
    let states = take_states(&mut d);
    let more = d.pad_mix.iter().any(|m| *m != PadMix::default()) || d.chains.iter().chain(&d.kit_returns).any(|c| !c.devices.is_empty()) || !d.macro_maps.is_empty();
    let kit = KitFile { format: "ablecraft-kit".into(), version: 1, name: name.into(), pads: out, device: more.then_some(d), states };
    crate::files::write_atomic(path, fitting(serde_json::to_string_pretty(&kit).map_err(|e| e.to_string())?, "This kit", "a kit file")?)
}

// ------------------------------------------------------------------ device presets

/// An AbleCraft device preset (`.acpreset`): which device, its name and its settings by
/// control id, as plain JSON. Saved from a device's title bar into the User Library.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PresetFile {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub kind: String,
    pub params: Vec<(String, f32)>,
    #[serde(default)]
    pub sample: Option<String>,
    /// The whole device - zones, pads, chains, macro mappings, a plug-in's patch - as a Set holds
    /// it (since version 2: before, only its controls and one sample were kept - #1090).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<crate::model::Device>,
    /// The patches of the plug-ins in `device`, by device id, in base64: as the numbers a Set
    /// holds they took ten times their size, and a big one's file couldn't be read again (#1090).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    states: Vec<(u64, String)>,
}

pub const PRESET_EXT: &str = "acpreset";

/// The User Library folder a device's presets go in, like the original's layout.
pub fn preset_folder(kind: &str) -> PathBuf {
    let sub = if crate::fx::is_midi_fx(kind) {
        "MIDI Effects"
    } else if crate::fx::info(kind).is_some_and(|i| i.is_instrument) || matches!(kind, "subtractive_synth" | "drum_synth" | "sampler" | "drum_kit") {
        "Instruments"
    } else {
        "Audio Effects"
    };
    user_library_dir().join("Presets").join(sub)
}

/// A file in `dir` (made if missing) for `name` with extension `ext`: the name without the
/// characters a file name can't hold (`fallback` when nothing is left), with a number added when
/// it is taken ("Bass", "Bass 2", ...). Returns the path and the name it got.
fn free_path(dir: &Path, name: &str, fallback: &str, ext: &str) -> Result<(PathBuf, String), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let base: String = name.chars().filter(|c| !"\\/:*?\"<>|".contains(*c) && !c.is_control()).collect();
    // (no longer than a file name may be: a clip's 256 characters made no groove - #1600)
    let base = crate::files::cut_name(base.trim()).trim_end();
    let base = if base.is_empty() { fallback.to_string() } else { base.to_string() };
    // (nor one Windows keeps for a device)
    let base = if crate::files::is_device_name(&base) { format!("_{base}") } else { base };
    let mut path = dir.join(format!("{base}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base} {n}.{ext}"));
        n += 1;
    }
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(base);
    Ok((path, name))
}

/// Saves a device's settings as a preset; a name already taken gets a number added
/// ("Bass", "Bass 2", ...). Returns the file written.
pub fn save_device_preset(d: &crate::model::Device) -> Result<PathBuf, String> {
    save_device_preset_in(&preset_folder(&d.kind), d)
}

fn save_device_preset_in(dir: &Path, d: &crate::model::Device) -> Result<PathBuf, String> {
    let (path, name) = free_path(dir, &d.display_name(), "Preset", PRESET_EXT)?;
    crate::files::write_atomic(&path, whole_preset(d, name)?)?;
    Ok(path)
}

/// The settings of `d`'s controls, by control id.
fn settings_by_id(d: &crate::model::Device) -> Result<Vec<(String, f32)>, String> {
    let info = d.info().ok_or("This device has no settings to save.")?;
    Ok(info.params.iter().zip(&d.params).map(|(p, v)| (p.id.to_string(), *v)).collect())
}

/// The text of a preset called `name` with the whole of `d` in it.
fn whole_preset(d: &crate::model::Device, name: String) -> Result<String, String> {
    let params = settings_by_id(d)?;
    let mut whole = d.clone();
    whole.leave_set();
    let states = take_states(&mut whole);
    let file = PresetFile { format: "ablecraft-preset".into(), version: 2, name, kind: d.kind.clone(), params, sample: d.sample.as_ref().map(|s| s.path.clone()), device: Some(whole), states };
    fitting(serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?, "This device", "a preset")
}

/// `text`, when a file of it can be read again.
fn fitting(text: String, what: &str, kind: &str) -> Result<String, String> {
    if text.len() as u64 > PRESET_LIMIT {
        return Err(format!("{what} is too big for {kind} ({} MB, at most {})", text.len() >> 20, PRESET_LIMIT >> 20));
    }
    Ok(text)
}

/// The patches of the plug-ins in `d`, taken out of it: by device id, in base64.
fn take_states(d: &mut Device) -> Vec<(u64, String)> {
    let mut states = vec![];
    d.each_deep(&mut |d| states.extend(d.state.take().map(|s| (d.uid, BASE64.encode(s)))));
    states
}

/// The patches `states`, as `take_states` gave them, back into the plug-ins of `d` (read from `path`).
fn give_states(d: &mut Device, states: Vec<(u64, String)>, path: &Path) -> Result<(), String> {
    let states: Vec<(u64, Vec<u8>)> = states.into_iter().map(|(uid, s)| BASE64.decode(s).map(|s| (uid, s))).collect::<Result<_, _>>().map_err(|e| format!("{}: a plug-in's patch in it is damaged ({e})", path.display()))?;
    d.each_deep(&mut |d| {
        if let Some((_, s)) = states.iter().find(|(uid, _)| *uid == d.uid) {
            d.state = Some(s.clone());
        }
    });
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// For tests: the folder this thread's default presets are kept in, never the person's own.
    pub(crate) static TEST_DEFAULTS: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn defaults_dir() -> PathBuf {
    #[cfg(test)]
    if let Some(d) = TEST_DEFAULTS.with(|d| d.borrow().clone()) {
        return d;
    }
    user_library_dir().join("Defaults")
}

/// Where the default preset for `kind` is kept. A plug-in's kind (`vst3:...`, `clap:...`) holds
/// what a file name can't, a colon on Windows: anything but letters, digits, `-`, `_` and `.` is
/// written as `%` and its number (#1353).
fn default_preset_path(kind: &str) -> PathBuf {
    let name: String = kind.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    defaults_dir().join(format!("{name}.{PRESET_EXT}"))
}

/// "Save as Default Preset": the device's current settings become what a fresh copy of this
/// device starts with.
pub fn save_default_preset(d: &crate::model::Device) -> Result<(), String> {
    let path = default_preset_path(&d.kind);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    // (a plug-in's settings are its patch, more than the controls it shows)
    if crate::plugins::is_hosted(&d.kind) {
        return crate::files::write_atomic(&path, whole_preset(d, String::new())?);
    }
    let file = PresetFile { format: "ablecraft-preset".into(), version: 1, name: String::new(), kind: d.kind.clone(), params: settings_by_id(d)?, sample: None, device: None, states: vec![] };
    let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    crate::files::write_atomic(&path, text)
}

/// What "Reset to Defaults" did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reset {
    /// The controls (and a plug-in's whole patch, when its saved default holds one) went back;
    /// `saved`: to the settings saved with "Save as Default Preset".
    Done { saved: bool },
    /// They were there already: nothing changed.
    Already,
    /// The device has no controls to reset (a plug-in that isn't installed, say).
    Nothing,
}

/// Whether `d` has controls Reset to Defaults can put back.
pub fn can_reset(d: &crate::model::Device) -> bool {
    d.info().is_some_and(|i| !i.params.is_empty())
}

/// "Reset to Defaults": every control of `d` back to where a fresh copy of the device starts -
/// the settings saved with "Save as Default Preset" when there are some, otherwise the device's
/// own defaults. Its sample, pads, zones, chains and mappings stay. Changes nothing (and so
/// adds no undo step) when the controls are there already or there are none. A plug-in's saved
/// default is its whole patch, more than the controls it shows: that goes back too, compared with
/// `d.state` - its patch as it is now, taken by the caller (#1419).
pub fn reset_device(d: &mut crate::model::Device) -> Reset {
    let Some(info) = d.info().filter(|i| !i.params.is_empty()) else { return Reset::Nothing };
    let mut fresh = d.clone();
    fresh.params = info.params.iter().map(|p| p.default).collect();
    // (says "your saved default" only when one was read: a damaged file is skipped and the
    // device's own defaults used)
    let saved = apply_default_preset(&mut fresh);
    let patch = fresh.state != d.state;
    let same = fresh.params.len() == d.params.len() && fresh.params.iter().zip(&d.params).all(|(a, b)| (a - b).abs() < 1e-6);
    if same && !patch {
        return Reset::Already;
    }
    d.params = fresh.params;
    if patch {
        d.state = fresh.state;
        d.patch_no += 1;
    }
    Reset::Done { saved }
}

/// Gives a fresh device the settings saved with "Save as Default Preset", if any. True when a
/// saved default was read (false when there is none, or the file is damaged and was skipped).
pub fn apply_default_preset(d: &mut crate::model::Device) -> bool {
    // (one saved under the plain kind, before its name was written so a file can have it)
    let plain = defaults_dir().join(format!("{}.{PRESET_EXT}", d.kind));
    match load_device_preset(&default_preset_path(&d.kind)).or_else(|_| load_device_preset(&plain)) {
        Ok(f) if f.kind.is_empty() || f.kind == d.kind => {
            // (only the controls the device still has count: a preset none of whose controls
            // exist any more set nothing, and is not "a saved default")
            let ids: Vec<&str> = d.info().map(|i| i.params.iter().map(|p| p.id).collect()).unwrap_or_default();
            let mut any = false;
            for (id, v) in &f.params {
                if ids.contains(&id.as_str()) {
                    d.set(id, *v);
                    any = true;
                }
            }
            if let Some(patch) = f.device.and_then(|p| p.state).filter(|_| crate::plugins::is_hosted(&d.kind)) {
                d.state = Some(patch);
                any = true;
            }
            any
        }
        _ => false,
    }
}

pub fn load_device_preset(path: &Path) -> Result<PresetFile, String> {
    let text = crate::files::read_text_limited(path, PRESET_LIMIT)?;
    let mut f: PresetFile = serde_json::from_str(&text).map_err(|e| format!("{}: not a preset file ({e})", path.display()))?;
    let states = std::mem::take(&mut f.states);
    if let Some(d) = &mut f.device {
        give_states(d, states, path)?;
        // (on loading too: a preset saved before saving left them out still names tracks and
        // devices of its old Set - #1210)
        d.leave_set();
    }
    Ok(f)
}

/// Device `d` of a file in `dir`, checked and its samples read as a Set's are, in a Set of its own: every
/// device in it, at any depth. With the names of the samples that couldn't be opened.
fn checked(d: Device, dir: &Path) -> Option<(Device, Vec<String>)> {
    let mut s = Song::empty();
    let t = s.add_track(crate::model::TrackKind::Midi, 0);
    s.tracks[t].devices.push(d);
    s.reload_audio(&[dir]);
    s.fix();
    s.sanitize();
    let gone = s.audio_refs().into_iter().filter(|(_, a)| a.data.is_none() && !a.path.is_empty());
    let mut missing: Vec<String> = gone.map(|(_, a)| a.path.rsplit(['/', '\\']).next().unwrap_or(&a.path).to_string()).collect();
    missing.dedup();
    Some((s.tracks.get_mut(t)?.devices.pop()?, missing))
}

/// The preset `f` (read from `path`) as a device for `song`, and the names of its samples that
/// couldn't be opened. None for a kind of device AbleCraft doesn't have.
pub fn device_of_preset(song: &mut crate::model::Song, f: PresetFile, path: &Path) -> Option<(crate::model::Device, Vec<String>)> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut missing = vec![];
    let mut d = match f.device {
        Some(d) if d.kind == f.kind => {
            let (mut d, gone) = checked(d, dir)?;
            missing = gone;
            song.renew_device_ids(std::slice::from_mut(&mut d));
            d
        }
        // (an older preset: its controls, and one sample)
        _ => {
            let mut d = song.device(&f.kind)?;
            for (id, v) in &f.params {
                d.set(id, *v);
            }
            if let Some(s) = &f.sample {
                // (a network path outside the preset's own folder is never touched, only kept - #1354)
                match may_open(Path::new(s), &[dir]).then(|| load_audio(s)) {
                    Some(Ok(data)) => d.sample = Some(AudioRef { path: s.clone(), data: Some(data) }),
                    // (its path is kept, as everywhere: Locate Missing Samples finds it - #1238)
                    _ => {
                        d.sample = Some(AudioRef { path: s.clone(), data: None });
                        missing.push(s.clone());
                    }
                }
            }
            d
        }
    };
    d.preset = f.name;
    Some((d, missing))
}

// ------------------------------------------------------------------ grooves

/// An AbleCraft groove file (`.acgroove`), as plain JSON: a step grid (in beats), the groove's
/// length, and for every step how early or late it is played (beats) and how loud (0..1, or
/// below 0 for a step with nothing on it). Made by Extract Groove(s).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GrooveFile {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub grid: f64,
    pub length: f64,
    pub timing: Vec<f64>,
    pub velocity: Vec<f32>,
}

pub const GROOVE_EXT: &str = "acgroove";

/// Reads where a MIDI clip's notes fall around a 1/16 grid: per step, the average shift of
/// the notes nearest it and their average loudness.
pub fn groove_from_notes(name: &str, notes: &[crate::model::Note], length: f64) -> GrooveFile {
    let grid = 0.25;
    let steps = ((length / grid).round() as usize).clamp(1, 256);
    let mut sum = vec![0.0f64; steps];
    let mut vel = vec![0.0f32; steps];
    let mut count = vec![0usize; steps];
    for n in notes {
        let k = (n.start / grid).round() as i64;
        let k = k.rem_euclid(steps as i64) as usize;
        sum[k] += n.start - (n.start / grid).round() * grid;
        vel[k] += n.vel as f32 / 127.0;
        count[k] += 1;
    }
    let timing = (0..steps).map(|k| if count[k] > 0 { sum[k] / count[k] as f64 } else { 0.0 }).collect();
    let velocity = (0..steps).map(|k| if count[k] > 0 { vel[k] / count[k] as f32 } else { -1.0 }).collect();
    GrooveFile { format: "ablecraft-groove".into(), version: 1, name: name.into(), grid, length: steps as f64 * grid, timing, velocity }
}

/// Reads the hits (sudden rises in loudness) in the part of an audio clip that plays, `from` to
/// `to` (beats into the clip), and turns them into notes from there, so a drum loop's feel can be
/// taken as a groove. Each stands where the clip plays it: through its warping, or at `tempo`
/// (#1099: seconds into the file counted at the Set's tempo were another loop's feel).
pub fn notes_from_audio(c: &crate::model::Clip, tempo: f64, from: f64, to: f64) -> Vec<crate::model::Note> {
    let Some(data) = c.audio.as_ref().and_then(|a| a.data.as_ref()) else { return vec![] };
    let step_s = crate::model::PEAK_STEP as f64 / data.sr as f64;
    let at = |beat: f64| ((crate::model::audio_secs(c, beat, tempo) / step_s).max(0.0) as usize).min(data.peaks.len());
    let (first, last) = (at(from), at(to));
    let env: Vec<f32> = data.peaks[first.min(last)..last].iter().map(|(lo, hi)| hi.abs().max(lo.abs())).collect();
    let loudest = env.iter().cloned().fold(0.0f32, f32::max).max(1e-6);
    let mut out = vec![];
    let mut last_hit = -1.0f64;
    for i in 0..env.len() {
        // (nothing plays before the clip starts: a hit right there rises from silence. From the
        // second peak on, step 0 of the groove got neither timing nor loudness - #1208)
        let before = |k: usize| i.checked_sub(k).map_or(0.0, |j| env[j]);
        let rise = env[i] - before(1).max(before(2));
        // a hit: a clear jump to a fair share of the loudest point, not right after another
        if rise <= 0.18 * loudest || env[i] <= 0.25 * loudest {
            continue;
        }
        let beat = (crate::editops::beat_of_secs(c, (first + i) as f64 * step_s, tempo) - from).max(0.0);
        if beat - last_hit > 0.1 {
            let vel = ((env[i] / loudest) * 127.0).round().clamp(1.0, 127.0) as u8;
            out.push(crate::model::Note { pitch: 60, start: beat, len: 0.25, vel, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            last_hit = beat;
        }
    }
    out
}

/// Plays `notes` with a groove's feel: each note moves toward its step's timing by `amount`
/// (0..1.3: past 1 it goes further, as the Global Amount asks and warped audio does - #1100) and
/// its loudness toward the step's by `vel_amount`.
pub fn apply_groove(g: &GrooveFile, notes: &mut [crate::model::Note], amount: f64, vel_amount: f32) {
    if g.timing.is_empty() || g.grid <= 0.0 {
        return;
    }
    let steps = g.timing.len() as i64;
    for n in notes.iter_mut() {
        let k = (n.start / g.grid).round() as i64;
        let i = k.rem_euclid(steps) as usize;
        let target = k as f64 * g.grid + g.timing[i];
        n.start = (n.start + (target - n.start) * amount.clamp(0.0, 1.3)).max(0.0);
        if let Some(&v) = g.velocity.get(i)
            && v >= 0.0 {
                let gv = v * 127.0;
                n.vel = (n.vel as f32 + (gv - n.vel as f32) * vel_amount.clamp(0.0, 1.0)).round().clamp(1.0, 127.0) as u8;
            }
    }
}

/// Saves a groove in User Library > Grooves (a name already taken gets a number added).
pub fn save_groove(g: &GrooveFile) -> Result<PathBuf, String> {
    let (path, name) = free_path(&user_library_dir().join("Grooves"), &g.name, "Groove", GROOVE_EXT)?;
    let mut g = g.clone();
    g.name = name;
    let text = serde_json::to_string_pretty(&g).map_err(|e| e.to_string())?;
    crate::files::write_atomic(&path, text)?;
    Ok(path)
}

pub fn load_groove(path: &Path) -> Result<GrooveFile, String> {
    let text = crate::files::read_text_limited(path, PRESET_LIMIT)?;
    let g: GrooveFile = serde_json::from_str(&text).map_err(|e| format!("{}: not a groove file ({e})", path.display()))?;
    // (values a groove can have: a grid from 1/64 to 4 beats, each step at most a grid early or
    // late, velocities -1..1 - a file from anywhere could move notes to beat 0 or far past the
    // end)
    let ok = g.grid.is_finite()
        && (1.0 / 64.0..=4.0).contains(&g.grid)
        && g.length.is_finite()
        && g.length > 0.0
        && g.length <= 1024.0
        && g.timing.len() <= 4096
        && g.velocity.len() <= 4096
        && g.timing.iter().all(|t| t.is_finite() && t.abs() <= g.grid)
        && g.velocity.iter().all(|v| v.is_finite() && (-1.0..=1.0).contains(v));
    if !ok {
        return Err(format!("{}: not a groove AbleCraft can use (its grid, timing or velocities are out of range)", path.display()));
    }
    Ok(g)
}

#[cfg(test)]
mod rack_pad_tests {
    use super::*;

    /// A rack preset's samples without a drum branch of their own go on the pads from C1 (the
    /// first shown, where a keyboard reaches), not on notes 0, 1, 2 (#371).
    #[test]
    fn loose_samples_land_from_the_first_shown_pad() {
        let dir = crate::test_dir::TestDir::new("rackpads");
        let mut xml = String::from("<Preset>");
        for k in 0..3 {
            let p = dir.join(format!("s{k}.wav"));
            crate::engine::write_render(&[0.0f32; 64], &p.to_string_lossy(), 48_000).unwrap();
            xml.push_str(&format!("<SampleRef><FileRef><Path Value=\"{}\"/></FileRef></SampleRef>", p.to_string_lossy().replace('\\', "/")));
        }
        xml.push_str("</Preset>");
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let (pads, missing) = rack_pads(doc.root(), &dir, &[]);
        assert!(missing.is_empty(), "{missing:?}");
        let first = crate::fx::KIT_FIRST_SHOWN as usize;
        assert!(pads[..first].iter().all(|p| p.is_none()), "nothing below the first pad shown");
        assert!(pads[first..first + 3].iter().all(|p| p.is_some()));
    }

    /// A drum rack with a drum rack inside a pad: the inner rack's notes claim no pads of the
    /// outer one, and the pad holding it listens on its own note, playing the inner rack's first
    /// sample (#716).
    #[test]
    fn a_drum_rack_inside_a_pad_stays_on_its_pad() {
        let td = crate::test_dir::TestDir::new("rackpads-nested");
        let dir = td.path().to_path_buf();
        let first = crate::fx::KIT_FIRST_SHOWN as usize;
        // (the file counts the notes down from 128)
        let v = |pad: usize| 128 - (crate::fx::KIT_BASE_NOTE as usize + first + pad);
        let sample = |name: &str| format!("<SampleRef><FileRef><Path Value=\"{}\"/></FileRef></SampleRef>", dir.join(name).to_string_lossy().replace('\\', "/"));
        let branch = |inner: String, note: usize| format!("<DrumBranch><DeviceChain><Devices>{inner}</Devices></DeviceChain><BranchInfo><ReceivingNote Value=\"{note}\"/></BranchInfo></DrumBranch>");
        // pad 0 holds a drum rack layering two kicks on its own notes (pads 0 and 1); pad 2 a snare
        let nested = format!("<DrumGroupDevice><Branches>{}{}</Branches></DrumGroupDevice>", branch(sample("kick_a.wav"), v(0)), branch(sample("kick_b.wav"), v(1)));
        let xml = format!("<DrumGroupDevice><Branches>{}{}</Branches></DrumGroupDevice>", branch(nested, v(0)), branch(sample("snare.wav"), v(2)));
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let rack = doc.root().first_element_child().unwrap();
        let (pads, _) = rack_pads(rack, &dir, &[]);
        let name = |k: usize| pads[first + k].as_ref().map(|a| a.path.rsplit(['/', '\\']).next().unwrap_or("").to_string());
        assert_eq!(name(0).as_deref(), Some("kick_a.wav"), "the pad holding the inner rack");
        assert_eq!(name(1), None, "the inner rack's second note claims no pad");
        assert_eq!(name(2).as_deref(), Some("snare.wav"));
        assert_eq!(pads.iter().filter(|p| p.is_some()).count(), 2, "two pads: {pads:?}");
    }

    /// A drum rack whose samples are on a drive that isn't there, or don't read: each pad keeps
    /// its sample's path (with no sound) and the sample is named as missing, so Locate Missing
    /// Samples and saving keep it - it came in empty and was lost (#654).
    #[test]
    fn missing_pad_samples_keep_their_paths() {
        let dir = crate::test_dir::TestDir::new("rackpads-missing");
        let good = dir.join("kick654.wav");
        crate::engine::write_render(&[0.0f32; 64], &good.to_string_lossy(), 48_000).unwrap();
        let bad = dir.join("broken654.wav");
        std::fs::write(&bad, b"not a sound").unwrap();
        let gone = dir.join("unplugged").join("snare654.wav");
        let first = crate::fx::KIT_FIRST_SHOWN as usize;
        let mut xml = String::from("<DrumGroupDevice>");
        for (k, p) in [&good, &gone, &bad].into_iter().enumerate() {
            // (the file counts the notes down from 128)
            let v = 128 - (crate::fx::KIT_BASE_NOTE as usize + first + k);
            xml.push_str(&format!(
                "<DrumBranch><ZoneSettings><ReceivingNote Value=\"{v}\"/></ZoneSettings><SampleRef><FileRef><Path Value=\"{}\"/></FileRef></SampleRef></DrumBranch>",
                p.to_string_lossy().replace('\\', "/")
            ));
        }
        xml.push_str("</DrumGroupDevice>");
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let (pads, missing) = rack_pads(doc.root(), &dir, &[]);
        let pad = |k: usize| pads[first + k].as_ref().unwrap_or_else(|| panic!("pad {k} came in empty"));
        assert!(pad(0).data.is_some(), "the sample that is there plays");
        assert!(pad(1).path.ends_with("snare654.wav") && pad(1).data.is_none(), "the unplugged one keeps its path: {}", pad(1).path);
        assert!(pad(2).path.ends_with("broken654.wav") && pad(2).data.is_none(), "the one that doesn't read keeps its path: {}", pad(2).path);
        assert_eq!(missing, ["snare654.wav", "broken654.wav"], "both are named as missing");
    }
}

#[cfg(test)]
mod network_path_tests {
    use super::*;

    /// A Set, kit, preset or SFZ naming a network or device path never makes AbleCraft touch it
    /// (Windows would connect and hand over the sign-in) - unless it is in a folder the person
    /// chose; local paths are always fine (#36).
    #[test]
    fn network_paths_from_files_are_refused() {
        assert!(may_open(Path::new("C:/Samples/kick.wav"), &[]));
        if cfg!(windows) {
            // (and the NT form, with either slash - #219)
            for p in [r"\\attacker.example\s\kick.wav", "//attacker.example/s/kick.wav", r"\\?\UNC\x\y.wav", r"\\.\pipe\x", r"\??\UNC\attacker.example\s\kick.wav", "/??/UNC/x/y.wav"] {
                assert!(is_network_path(Path::new(p)), "{p}");
                assert!(!may_open(Path::new(p), &[Path::new("C:/Sets")]), "{p}");
            }
            // inside a network folder the person opened the Set from: allowed
            assert!(may_open(Path::new(r"\\nas\music\set\kick.wav"), &[Path::new(r"\\nas\music\set")]));
            // another share on the same computer as the Set: allowed; another computer: not (#226)
            assert!(may_open(Path::new(r"\\NAS\samples\kick.wav"), &[Path::new(r"\\nas\projects")]));
            assert!(!may_open(Path::new(r"\\attacker\samples\kick.wav"), &[Path::new(r"\\nas\projects")]));
            assert!(!is_network_path(Path::new(r"C:\Samples\kick.wav")) && !is_network_path(Path::new("Samples/kick.wav")));
            // a sample lookup never tries it
            let found = locate_sample(&Some(r"\\attacker.example\s\kick.wav".into()), &None, Path::new("C:/nowhere"), &[]);
            assert!(found.is_none());
        }
    }
}

#[cfg(test)]
mod groove_tests {
    use super::*;
    use crate::model::Note;

    fn n(start: f64, vel: u8) -> Note {
        Note { pitch: 36, start, len: 0.2, vel, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }
    }

    #[test]
    fn a_swung_clip_gives_its_swing_back() {
        // every second 1/16 played 0.05 beats late and softer
        let mut notes = vec![];
        for k in 0..16 {
            let late = if k % 2 == 1 { 0.05 } else { 0.0 };
            notes.push(n(k as f64 * 0.25 + late, if k % 2 == 1 { 64 } else { 127 }));
        }
        let g = groove_from_notes("Swing", &notes, 4.0);
        assert_eq!(g.timing.len(), 16);
        assert!((g.timing[1] - 0.05).abs() < 1e-9 && g.timing[0].abs() < 1e-9);
        assert!((g.velocity[0] - 1.0).abs() < 1e-6 && g.velocity[1] < 0.6);
        // a straight clip takes the feel on at full amount
        let mut straight: Vec<Note> = (0..16).map(|k| n(k as f64 * 0.25, 100)).collect();
        apply_groove(&g, &mut straight, 1.0, 1.0);
        assert!((straight[3].start - (0.75 + 0.05)).abs() < 1e-9);
        assert_eq!(straight[0].vel, 127);
        // past full amount it swings further, as warped audio does (#1100)
        let mut more: Vec<Note> = (0..16).map(|k| n(k as f64 * 0.25, 100)).collect();
        apply_groove(&g, &mut more, 1.3, 1.0);
        assert!((more[3].start - (0.75 + 0.065)).abs() < 1e-9, "{}", more[3].start);
        // at no amount nothing moves
        let mut same: Vec<Note> = (0..16).map(|k| n(k as f64 * 0.25, 100)).collect();
        apply_groove(&g, &mut same, 0.0, 0.0);
        assert!(same.iter().enumerate().all(|(k, x)| (x.start - k as f64 * 0.25).abs() < 1e-12 && x.vel == 100));
    }

    /// A warped loop's hits are taken where the clip plays them, from its start marker on: a
    /// 96 BPM loop in a 120 BPM Set gives its hits on its own beats (#1099).
    #[test]
    fn a_warped_loops_hits_are_taken_where_they_play() {
        use crate::model::{AudioData, AudioRef, Clip};
        let sr = 48_000.0f32;
        let mut x = vec![0.0f32; (sr * 5.0) as usize];
        for beat in 0..8 {
            // (on the file's beats, which last 0.625 s)
            let at = ((beat as f32 * 0.625 + 0.01) * sr) as usize;
            for (i, v) in x[at..].iter_mut().take(2_000).enumerate() {
                *v = (1.0 - i as f32 / 2_000.0) * if i % 2 == 0 { 0.8 } else { -0.8 };
            }
        }
        let mut c = Clip::midi("Loop", [0, 0, 0], 8.0);
        c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(sr, vec![x]))) });
        (c.warp, c.warp_bpm) = (true, 96.0);
        let hits: Vec<f64> = notes_from_audio(&c, 120.0, 2.0, 6.0).iter().map(|n| n.start).collect();
        assert_eq!(hits.len(), 4, "{hits:?}");
        assert!(hits.iter().enumerate().all(|(k, b)| (b - k as f64).abs() < 0.05), "{hits:?}");
    }

    /// A hit exactly where the clip starts counts: step 0 had neither timing nor loudness
    /// (#1208). A quiet start is no hit.
    #[test]
    fn a_hit_at_the_clips_start_counts() {
        use crate::model::{AudioData, AudioRef, Clip};
        let sr = 48_000.0f32;
        let hits = |first: usize, floor: f32| {
            let mut x = vec![floor; (sr * 2.0) as usize];
            for beat in first..4 {
                let at = (beat as f32 * 0.5 * sr) as usize;
                for (i, v) in x[at..].iter_mut().take(2_000).enumerate() {
                    *v = (1.0 - i as f32 / 2_000.0) * if i % 2 == 0 { 0.8 } else { -0.8 };
                }
            }
            let mut c = Clip::midi("Loop", [0, 0, 0], 4.0);
            c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(sr, vec![x]))) });
            (c.warp, c.warp_bpm) = (true, 120.0);
            c
        };
        let c = hits(0, 0.0);
        for from in [0.0, 1.0] {
            let at: Vec<f64> = notes_from_audio(&c, 120.0, from, 4.0).iter().map(|n| n.start).collect();
            let want: Vec<f64> = (0..4 - from as usize).map(|k| k as f64).collect();
            assert!(at.len() == want.len() && at.iter().zip(&want).all(|(a, b)| (a - b).abs() < 0.03), "from {from}: {at:?}");
        }
        assert!(groove_from_notes("g", &notes_from_audio(&c, 120.0, 0.0, 4.0), 4.0).velocity[0] > 0.9, "step 0 has its loudness");
        let quiet: Vec<f64> = notes_from_audio(&hits(1, 0.05), 120.0, 0.0, 4.0).iter().map(|n| n.start).collect();
        assert_eq!(quiet.len(), 3, "{quiet:?}");
    }

    #[test]
    fn empty_steps_keep_their_loudness() {
        let g = groove_from_notes("Sparse", &[n(0.0, 90)], 1.0);
        assert!(g.velocity[1] < 0.0);
        let mut v = vec![n(0.25, 50)];
        apply_groove(&g, &mut v, 1.0, 1.0);
        assert_eq!(v[0].vel, 50);
    }
}

// ------------------------------------------------------------------ tuning files

pub const SCALA_EXT: &str = "scl";

/// Reads a Scala tuning (`.scl`, the open plain-text tuning format) of any size: lines starting
/// with `!` are comments, then a description, the number of notes, and each note's pitch (cents
/// when it has a decimal point, otherwise a ratio like `3/2` or a whole number). Returns
/// (description, each note's pitch in cents above the first, the last being the repeat
/// interval - usually the octave, 1200).
pub fn parse_scala_scale(text: &str) -> Result<(String, Vec<f32>), String> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.starts_with('!'));
    let desc = lines.next().unwrap_or("").to_string();
    let count: usize = lines.next().and_then(|l| l.split_whitespace().next()).and_then(|n| n.parse().ok()).ok_or("not a Scala tuning (no note count)")?;
    let mut cents = vec![];
    for l in lines.filter(|l| !l.is_empty()).take(count) {
        let tok = l.split_whitespace().next().unwrap_or("");
        let c = if tok.contains('.') {
            tok.parse::<f64>().map_err(|_| format!("can't read the pitch \"{tok}\""))?
        } else {
            let (a, b) = tok.split_once('/').unwrap_or((tok, "1"));
            let (a, b): (f64, f64) = (a.parse().map_err(|_| format!("can't read the pitch \"{tok}\""))?, b.parse().map_err(|_| format!("can't read the pitch \"{tok}\""))?);
            if a <= 0.0 || b <= 0.0 {
                return Err(format!("can't read the pitch \"{tok}\""));
            }
            1200.0 * (a / b).log2()
        };
        // (only a finite pitch within ten octaves either way: "nan/1" or "1e999" would give a
        // note no frequency)
        if !c.is_finite() || c.abs() > 12_000.0 {
            return Err(format!("can't read the pitch \"{tok}\""));
        }
        cents.push(c);
    }
    if cents.len() != count {
        return Err("the tuning file ends early".into());
    }
    if count == 0 || count > 128 {
        return Err(format!("a tuning needs 1 to 128 notes; this one has {count}"));
    }
    if cents.last().is_none_or(|p| *p <= 0.0) {
        return Err("the tuning's repeat interval must be above its first note".into());
    }
    Ok((desc, cents.iter().map(|c| *c as f32).collect()))
}

/// A Scala file of any size (most of the thousands about are older than UTF-8, an accent in their
/// description - #1352).
pub fn load_scala_scale(path: &Path) -> Result<(String, Vec<f32>), String> {
    parse_scala_scale(&crate::files::read_old_text_limited(path, PRESET_LIMIT, "too big to be a tuning")?)
}

#[cfg(test)]
mod scala_tests {
    use super::*;

    #[test]
    fn a_scala_file_reads_as_its_notes_in_cents() {
        let just = "! just.scl\n!\n5-limit just intonation\n 12\n!\n 16/15\n 9/8\n 6/5\n 5/4\n 4/3\n 45/32\n 3/2\n 8/5\n 5/3\n 9/5\n 15/8\n 2/1\n";
        let (name, cents) = parse_scala_scale(just).unwrap();
        assert_eq!(name, "5-limit just intonation");
        // (ratios: each note's distance from equal temperament, as the built-in table has it)
        let table = crate::model::tuning_table("Just Intonation");
        for k in 1..12 {
            let dev = cents[k - 1] - 100.0 * k as f32;
            assert!((dev - table[k]).abs() < 0.02, "note {k}: {dev} vs {}", table[k]);
        }
        // cents lines and an equal temperament
        let et: String = std::iter::once("12-tet\n12\n".to_string()).chain((1..=12).map(|k| format!("{}.0\n", k * 100))).collect();
        assert_eq!(parse_scala_scale(&et).unwrap().1, (1..=12).map(|k| k as f32 * 100.0).collect::<Vec<_>>());
        // a scale of another size; broken: refused
        let (_, five) = parse_scala_scale("pentatonic\n5\n200.0\n400.0\n700.0\n900.0\n2/1\n").unwrap();
        assert_eq!(five.len(), 5);
        assert!((five[4] - 1200.0).abs() < 0.01);
        assert!(parse_scala_scale("broken\n12\n100.0\n").is_err());
    }
}

// ------------------------------------------------------------------ the index

/// One file the browser can show.
#[derive(Clone, Debug)]
pub struct LibItem {
    pub path: PathBuf,
    pub name: String,
    /// "Kick", "Snare", "808", "Loop", "Kit", ...
    pub category: String,
    pub is_kit: bool,
    pub is_loop: bool,
}

/// Everything in the Core Library, scanned once after it is made.
pub fn core_index() -> &'static [LibItem] {
    static INDEX: OnceLock<Vec<LibItem>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let _ = ensure_core_library();
        ensure_user_library();
        scan_dir(&library_dir())
    })
}

/// The most files `scan_dir` lists.
pub const SCAN_MOST: usize = 4_000;

/// Scans a folder (two levels deep) for WAV samples and kit files.
pub fn scan_dir(dir: &Path) -> Vec<LibItem> {
    scan_up_to(dir, SCAN_MOST).0
}

/// `scan_dir`, of the first `most` files, and whether there were more: they were left out without a word
/// (#1778).
pub fn scan_up_to(dir: &Path, most: usize) -> (Vec<LibItem>, bool) {
    let mut out = vec![];
    let mut cut = false;
    // (folders read through craft-browse: src/places.rs - hidden files left out, natural order)
    fn walk(d: &Path, depth: u32, cat: Option<&str>, out: &mut Vec<LibItem>, (most, cut): (usize, &mut bool)) {
        let (entries, more) = crate::places::entries_up_to(d, crate::places::MAX_ENTRIES);
        *cut |= more;
        for e in entries {
            if out.len() >= most {
                *cut = true;
                return;
            }
            let p = e.path;
            if e.folder {
                if depth < 3 {
                    // a file's category falls back to the folder it sits in
                    walk(&p, depth + 1, Some(&e.name), out, (most, cut));
                }
                continue;
            }
            let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if ext == KIT_EXT || ext == "adg" || ext == "adv" {
                out.push(LibItem { name: stem, path: p, category: "Kit".into(), is_kit: true, is_loop: false });
            } else if ext == "sfz" || ext == "sf2" {
                // a sampled instrument (it loads like a kit does, as one device)
                out.push(LibItem { name: stem, path: p, category: SFZ_CAT.into(), is_kit: true, is_loop: false });
            } else if ext == SCALA_EXT {
                out.push(LibItem { name: stem, path: p, category: "Tuning".into(), is_kit: false, is_loop: false });
            } else if ext == GROOVE_EXT {
                out.push(LibItem { name: stem, path: p, category: "Groove".into(), is_kit: false, is_loop: false });
            } else if ext == PRESET_EXT {
                out.push(LibItem { name: stem, path: p, category: "Preset".into(), is_kit: false, is_loop: false });
            } else if ext == "ablecraft" || ext == "als" {
                // (Live Sets from the original are listed too, and open the same way)
                out.push(LibItem { name: format!("{stem}.{ext}"), path: p, category: "Set".into(), is_kit: false, is_loop: false });
            } else if crate::model::is_audio_ext(ext.as_str()) {
                let lower = stem.to_lowercase();
                let is_loop = lower.contains("loop") || lower.contains("bpm");
                let category = guess_category(&lower).map(str::to_string).or_else(|| cat.map(str::to_string)).unwrap_or_else(|| "Other".into());
                out.push(LibItem { name: format!("{stem}.{ext}"), path: p, category, is_kit: false, is_loop });
            }
        }
    }
    walk(dir, 0, None, &mut out, (most, &mut cut));
    (out, cut)
}

/// A genre guessed from a file or clip name (lower case), for the browser's Genres filter.
pub fn guess_genre(lower: &str) -> Option<&'static str> {
    let has = |w: &str| lower.contains(w);
    Some(if has("house") || has("four floor") || has("4 on the floor") || has("deep") {
        "House"
    } else if has("techno") || has("industrial") {
        "Techno"
    } else if has("trap") || has("hip hop") || has("hiphop") || has("boom bap") || has("rap") {
        "Hip Hop"
    } else if has("dnb") || has("drum and bass") || has("drum n bass") || has("jungle") {
        "Drum & Bass"
    } else if has("broken") || has("breakbeat") || has("break") {
        "Breakbeat"
    } else if has("dubstep") || has("wobble") {
        "Dubstep"
    } else if has("lofi") || has("lo-fi") || has("chill") {
        "Lo-Fi"
    } else if has("ambient") || has("drone") || has("pad") {
        "Ambient"
    } else if has("jazz") || has("swing") {
        "Jazz"
    } else if has("funk") || has("disco") {
        "Funk & Disco"
    } else if has("rock") || has("metal") || has("punk") {
        "Rock"
    } else if has("latin") || has("reggaeton") || has("afro") || has("shaker") || has("conga") {
        "World"
    } else if has("pop") {
        "Pop"
    } else {
        return None;
    })
}

const KEY_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// A key written in a file name ("Am", "F#m", "Ebmaj", "C major", "D_min"); only keys written
/// with a mode or an accidental count, so a lone letter ("A Loop") is not taken for a key.
pub fn guess_key(name: &str) -> Option<String> {
    let toks: Vec<&str> = name.split(|c: char| !(c.is_ascii_alphanumeric() || c == '#')).filter(|t| !t.is_empty()).collect();
    for (i, t) in toks.iter().enumerate() {
        let mut ch = t.chars();
        let Some(letter) = ch.next().filter(|c| ('A'..='G').contains(c)) else { continue };
        let rest: String = ch.collect();
        let (acc, mode_part) = if let Some(r) = rest.strip_prefix('#') {
            (1, r.to_string())
        } else if let Some(r) = rest.strip_prefix('b') {
            (-1, r.to_string())
        } else {
            (0, rest.clone())
        };
        // a mode right after it, or as the next word ("C major")
        let next = toks.get(i + 1).map(|s| s.to_lowercase()).unwrap_or_default();
        let m = mode_part.to_lowercase();
        // (a capital M is major - "CM" - read before the case is dropped, which would make it
        // the minor "m")
        let big_m = mode_part == "M";
        let minor = !big_m && (matches!(m.as_str(), "m" | "min" | "minor") || (m.is_empty() && matches!(next.as_str(), "minor" | "min")));
        let major = big_m || matches!(m.as_str(), "maj" | "major") || (m.is_empty() && matches!(next.as_str(), "major" | "maj"));
        if !minor && !major && !(acc != 0 && m.is_empty()) {
            continue;
        }
        if !m.is_empty() && !minor && !major {
            continue;
        }
        let base = match letter {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            _ => 11,
        };
        let pc = (base + acc + 12) % 12;
        return Some(format!("{} {}", KEY_NAMES[pc as usize], if minor { "Minor" } else { "Major" }));
    }
    None
}

/// The key that best fits a clip's notes: the major or minor scale holding the most note
/// time, its root weighed in (ties go to the major key). None for drum-like clips (a few
/// repeated pitches) and empty ones. Notes switched off aren't heard, and don't count (#1244).
pub fn key_of_notes(notes: &[crate::model::Note]) -> Option<String> {
    let mut w = [0.0f64; 12];
    for n in notes.iter().filter(|n| !n.off) {
        w[(n.pitch % 12) as usize] += n.len.max(0.05);
    }
    let distinct = w.iter().filter(|v| **v > 0.0).count();
    if distinct < 3 {
        return None;
    }
    const MAJ: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
    const MIN: [usize; 7] = [0, 2, 3, 5, 7, 8, 10];
    let mut best: Option<(f64, usize, bool)> = None;
    for root in 0..12 {
        for (minor, sc) in [(false, &MAJ), (true, &MIN)] {
            let fit: f64 = sc.iter().map(|d| w[(root + d) % 12]).sum::<f64>() + w[root] * 0.5 + w[(root + 7) % 12] * 0.25;
            if best.is_none_or(|b| fit > b.0 + 1e-9) {
                best = Some((fit, root, minor));
            }
        }
    }
    best.map(|(_, r, m)| format!("{} {}", KEY_NAMES[r], if m { "Minor" } else { "Major" }))
}

#[cfg(test)]
mod tag_guess_tests {
    use super::*;
    use crate::model::Note;

    #[test]
    fn keys_and_genres_from_names() {
        assert_eq!(guess_key("Bass Am 120bpm").as_deref(), Some("A Minor"));
        assert_eq!(guess_key("pad_F#m_long").as_deref(), Some("F# Minor"));
        assert_eq!(guess_key("Lead Eb major").as_deref(), Some("D# Major"));
        assert_eq!(guess_key("Cmaj7 stab").as_deref(), None, "a chord name is not a key");
        // a capital M is major, a small one minor (#241)
        assert_eq!(guess_key("Pad CM 90bpm").as_deref(), Some("C Major"));
        assert_eq!(guess_key("Pad Cm 90bpm").as_deref(), Some("C Minor"));
        assert_eq!(guess_key("A Loop Four Floor"), None, "a lone letter is not a key");
        assert_eq!(guess_genre("loop four floor 124 bpm"), Some("House"));
        assert_eq!(guess_genre("loop trap 140 bpm"), Some("Hip Hop"));
        assert_eq!(guess_genre("kick 01"), None);
    }

    #[test]
    fn a_clip_in_a_minor_reads_as_a_minor() {
        let n = |pitch: u8, len: f64| Note { pitch, start: 0.0, len, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        let am = [n(57, 2.0), n(60, 1.0), n(64, 1.0), n(62, 0.5), n(65, 0.5), n(67, 0.5), n(69, 1.5)];
        assert_eq!(key_of_notes(&am).as_deref(), Some("A Minor"));
        let c = [n(60, 2.0), n(64, 1.0), n(67, 1.0), n(65, 0.5), n(62, 0.5), n(71, 0.5)];
        assert_eq!(key_of_notes(&c).as_deref(), Some("C Major"));
        assert_eq!(key_of_notes(&[n(36, 1.0), n(38, 1.0)]), None);
        // (long notes switched off, in another key, don't count - #1244)
        let mut off = c.to_vec();
        off.extend([1u8, 3, 6, 8, 10].map(|p| crate::model::Note { off: true, ..n(60 + p, 50.0) }));
        assert_eq!(key_of_notes(&off).as_deref(), Some("C Major"));
    }
}

/// A drum category from a file name ("kick", "snare", "808", ...).
pub fn guess_category(lower: &str) -> Option<&'static str> {
    let has = |w: &str| lower.contains(w);
    Some(if has("808") {
        "808"
    } else if has("kick") || has("bd") {
        "Kick"
    } else if has("snare") || has("sd") {
        "Snare"
    } else if has("clap") {
        "Clap"
    } else if has("hat") || has("hh") {
        "Hihat"
    } else if has("crash") || has("ride") || has("cymbal") {
        "Cymbal"
    } else if has("tom") {
        "Tom"
    } else if has("rim") || has("cowbell") || has("shaker") || has("clave") || has("conga") || has("perc") {
        "Percussion"
    } else if has("loop") {
        "Loop"
    } else {
        return None;
    })
}

// ------------------------------------------------------------------ free libraries

/// How freely a library's sounds may be used (shown beside it, so the person can tell at a
/// glance which ones are safe for anything).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Licence {
    /// Public domain (CC0) or "use for anything": no credit, no limits.
    Anything,
    /// Free and royalty-free in your own music, but the sounds themselves can't be resold.
    RoyaltyFree,
    /// Each sound or pack has its own licence (pick the CC0 or royalty-free ones).
    PerSound,
    /// Free for personal, school and research use only - not in music you release or sell.
    NonCommercial,
}

impl Licence {
    pub fn label(self) -> &'static str {
        match self {
            Licence::Anything => "Use in anything",
            Licence::RoyaltyFree => "Royalty-free",
            Licence::PerSound => "Check each sound",
            Licence::NonCommercial => "Not for releases",
        }
    }
}

/// Free sound libraries people can download and add as a folder: well-known, long-running
/// sources with plain downloads (no installers), each with how freely it may be used. Every
/// address was checked to answer before it was listed.
pub const FREE_LIBRARIES: &[(&str, &str, Licence, &str)] = &[
    ("VCSL (Versilian Community Sample Library)", "Pianos, organs, percussion, strings, winds and odd instruments as plain WAVs", Licence::Anything, "https://github.com/sgossner/VCSL"),
    ("VSCO 2 Community Edition", "An orchestra: strings, brass, woodwinds, percussion, keys", Licence::Anything, "https://github.com/sgossner/VSCO-2-CE"),
    ("University of Iowa instrument samples", "Single notes of orchestral instruments and piano, recorded in an anechoic room", Licence::Anything, "https://theremin.music.uiowa.edu/MIS.html"),
    ("Kenney audio packs", "Game sound packs: clicks, impacts, footsteps, sci-fi and music loops", Licence::Anything, "https://kenney.nl/assets/category:Audio"),
    ("PDSounds", "Public domain everyday recordings and effects", Licence::Anything, "https://pdsounds.tuxfamily.org"),
    ("Freesound", "Hundreds of thousands of community sounds; filter by the CC0 licence for no-strings use", Licence::PerSound, "https://freesound.org"),
    ("SFZ Instruments", "Free multi-sampled instruments (pianos, drums, guitars); each lists its licence", Licence::PerSound, "https://sfzinstruments.github.io"),
    ("FreePats", "Free instrument sample sets under free licences (CC0, GPL, CC BY)", Licence::PerSound, "https://freepats.zenvoid.org"),
    ("Hydrogen drum kits", "Many free drum kits; licences vary (GPL, CC)", Licence::PerSound, "http://hydrogen-music.org"),
    ("OpenGameArt sounds", "Effects, loops and hits; filter by CC0", Licence::PerSound, "https://opengameart.org"),
    ("Musical Artifacts", "Free soundfonts, SFZ and sample packs, sorted by licence", Licence::PerSound, "https://musical-artifacts.com"),
    ("Karoryfer Samples", "Free sampled instruments (drums, guitars, brass, oddities) as SFZ with WAVs", Licence::PerSound, "https://www.karoryfer.com/karoryfer-samples"),
    ("Virtual Playing Orchestra", "A free SFZ orchestra built from several free libraries", Licence::PerSound, "https://virtualplaying.com"),
    ("DrumGizmo drum kits", "Multi-microphone acoustic drum kits as WAVs (mostly CC BY)", Licence::PerSound, "https://drumgizmo.org/wiki/doku.php?id=kits"),
    ("Polyphone soundfont library", "Hundreds of free soundfonts, each with its licence", Licence::PerSound, "https://www.polyphone.io/en/soundfonts"),
    ("Wikimedia Commons audio", "Recordings of instruments, voices and places; each file lists its licence", Licence::PerSound, "https://commons.wikimedia.org/wiki/Category:Audio_files"),
    ("Internet Archive audio", "A vast archive of recordings and sample collections; check each item", Licence::PerSound, "https://archive.org/details/audio"),
    ("SoundBible", "Short effects, some public domain, some needing credit", Licence::PerSound, "https://soundbible.com"),
    ("NASA audio", "Space sounds and mission recordings, mostly free of copyright", Licence::PerSound, "https://www.nasa.gov/audio-and-ringtones/"),
    ("Bedroom Producers Blog free samples", "A long-running list of free sample packs, each with its terms", Licence::PerSound, "https://bedroomproducersblog.com/free-samples/"),
    ("Voxengo impulse responses", "Free reverb impulse responses of rooms and spaces (credit needed)", Licence::PerSound, "https://www.voxengo.com/impulses/"),
    ("EchoThief impulse responses", "Impulse responses of real places: caves, tunnels, halls", Licence::PerSound, "http://www.echothief.com"),
    ("Sonniss Game Audio bundles", "Gigabytes of pro sound effects given away each year", Licence::RoyaltyFree, "https://sonniss.com/gameaudiogdc"),
    ("Pixabay sound effects", "Effects and short loops, free without credit", Licence::RoyaltyFree, "https://pixabay.com/sound-effects/"),
    ("Philharmonia sound samples", "Orchestral notes from a professional orchestra", Licence::RoyaltyFree, "https://www.philharmonia.co.uk/resources/sound-samples"),
    ("99Sounds", "Free royalty-free packs, mostly effects and textures", Licence::RoyaltyFree, "https://99sounds.org"),
    ("SampleSwap", "Community loops and hits, royalty-free", Licence::RoyaltyFree, "https://sampleswap.org"),
    ("MusicRadar SampleRadar", "Large royalty-free sample packs (loops, hits, multis)", Licence::RoyaltyFree, "https://www.musicradar.com/news/tech/free-music-samples-royalty-free-loops-hits-and-multis-to-download-sampleradar"),
    ("Looperman", "Community loops in every style, free to use in your music", Licence::RoyaltyFree, "https://www.looperman.com/loops"),
    ("Sample Focus", "Community one-shots and loops, royalty-free (free account)", Licence::RoyaltyFree, "https://samplefocus.com"),
    ("Mixkit sound effects", "Effects and short music clips, free without credit", Licence::RoyaltyFree, "https://mixkit.co/free-sound-effects/"),
    ("Zapsplat", "A large effects library, free with credit", Licence::RoyaltyFree, "https://www.zapsplat.com"),
    ("Free Wave Samples", "Single hits and notes of synths, drums and instruments", Licence::RoyaltyFree, "https://freewavesamples.com"),
    ("Goldbaby free packs", "Sampled vintage drum machines and tape-processed drums", Licence::RoyaltyFree, "https://www.goldbaby.co.nz/freestuff.html"),
    ("GeneralUser GS", "A complete General MIDI soundfont, free in your music", Licence::RoyaltyFree, "https://schristiancollins.com/generaluser.php"),
    ("BBC Sound Effects", "A huge archive of effects and field recordings", Licence::NonCommercial, "https://sound-effects.bbcrewind.co.uk"),
];

#[cfg(test)]
mod free_library_tests {
    use super::*;

    #[test]
    fn free_libraries_are_listed_safely() {
        // web addresses only (nothing that runs), no doubles, and the no-limits ones first
        let mut names = std::collections::HashSet::new();
        let mut last = 0;
        for (name, what, lic, url) in FREE_LIBRARIES {
            assert!(url.starts_with("https://") || url.starts_with("http://"), "{url}");
            assert!(!url.ends_with(".exe") && !url.ends_with(".msi"), "{url}");
            assert!(names.insert(*name), "{name} twice");
            assert!(!what.is_empty() && !lic.label().is_empty());
            let rank = match lic {
                Licence::Anything => 0,
                Licence::PerSound | Licence::RoyaltyFree => 1,
                Licence::NonCommercial => 2,
            };
            assert!(rank >= last, "{name} out of order");
            last = rank;
        }
        assert!(FREE_LIBRARIES.len() >= 12);
    }
}

/// Opens a web page in the person's browser (craft-libs' `open_external`: no shell sees the
/// link, so an `&` in it can't run anything, which `cmd /C start` before allowed on Windows).
pub fn open_url(url: &str) {
    if let Err(e) = craft_platform::open::open_external(url) {
        log::warn!("couldn't open {url}: {e}");
    }
}

// ------------------------------------------------------------------ the Core Library

/// Makes the Core Library (WAV files and kits) when it is missing or out of date.
pub fn ensure_core_library() -> Result<(), String> {
    ensure_core_library_in(&library_dir())
}

/// `ensure_core_library` in `dir`.
fn ensure_core_library_in(dir: &Path) -> Result<(), String> {
    let marker = dir.join("library.json");
    if std::fs::read_to_string(&marker).ok().and_then(|s| s.trim().parse::<u32>().ok()) == Some(LIBRARY_VERSION) {
        return Ok(());
    }
    let hits = core_hits();
    for (folder, name, data) in &hits {
        let d = dir.join("Drums").join(folder);
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        write_wav(&d.join(format!("{name}.wav")), data)?;
    }
    // loops, sequenced from the hits
    let find = |n: &str| hits.iter().find(|h| h.1 == n).map(|h| h.2.clone()).unwrap_or_default();
    let loops = dir.join("Loops");
    std::fs::create_dir_all(&loops).map_err(|e| e.to_string())?;
    for (name, bpm, pat) in LOOPS {
        let data = render_pattern(*bpm, pat, &find);
        write_wav(&loops.join(format!("{name}.wav")), &data)?;
    }
    // tones for the sampled sounds that aren't drums (the grain instruments' Sounds)
    let tones = dir.join("Tones");
    std::fs::create_dir_all(&tones).map_err(|e| e.to_string())?;
    for (name, data) in core_tones() {
        write_wav(&tones.join(format!("{name}.wav")), &data)?;
    }
    // kits
    let kits = dir.join("Kits");
    std::fs::create_dir_all(&kits).map_err(|e| e.to_string())?;
    for (kit, pads) in KITS {
        let mut list = vec![];
        for (note, folder, name) in *pads {
            list.push(KitPad { note: *note, path: format!("../Drums/{folder}/{name}.wav") });
        }
        let k = KitFile { format: "ablecraft-kit".into(), version: 1, name: (*kit).into(), pads: list, device: None, states: vec![] };
        crate::files::write_atomic(kits.join(format!("{kit}.{KIT_EXT}")), serde_json::to_string_pretty(&k).unwrap_or_default())?;
    }
    crate::files::write_atomic(marker, LIBRARY_VERSION.to_string())
}

/// The Core Library sample a named Sound of a sample-playing instrument starts with (its path
/// inside the library): without one those Sounds were silent until a sample was dropped in.
/// The plain devices (Sampler, Grain Player...) still start empty.
pub fn preset_sample(name: &str) -> Option<&'static str> {
    Some(match name {
        "Sampled Drop" => "Drums/808/808 Long.wav",
        "Ring Hit" => "Drums/Snare/Snare Snappy.wav",
        "Crunch Hit" => "Drums/Kick/Kick Punch.wav",
        "FM Smear" => "Drums/Tom/Tom Low.wav",
        "Frozen Moment" | "Slow Smear" => "Tones/Pad C3.wav",
        "Shimmer Cloud" => "Tones/Bell C4.wav",
        "Stutter Grains" => "Loops/Loop Broken 96 bpm.wav",
        _ => return None,
    })
}

/// The library's tones (all original: detuned saws, and a two-operator bell).
fn core_tones() -> Vec<(&'static str, Vec<f32>)> {
    let two_pi = std::f32::consts::TAU;
    // a soft pad: five detuned saws on C3, a gentle low-pass, slow in and out
    let n = secs(4.0);
    let f0 = 130.81f32;
    let mut pad = vec![0.0f32; n];
    let mut lp = 0.0f32;
    for (i, x) in pad.iter_mut().enumerate() {
        let t = i as f32 / SR as f32;
        let mut s = 0.0;
        for d in [-0.012f32, -0.006, 0.0, 0.006, 0.012] {
            let ph = (t * f0 * (1.0 + d)).fract();
            s += 2.0 * ph - 1.0;
        }
        lp += (s / 5.0 - lp) * 0.08;
        let env = (t / 0.6).min(1.0) * ((4.0 - t) / 1.0).clamp(0.0, 1.0);
        *x = lp * env;
    }
    // a bell: a sine on C4 bent by another at 3.5 times its pitch, the brightness dying first
    let n = secs(3.0);
    let f1 = 261.63f32;
    let bell: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SR as f32;
            let idx = 3.0 * (-t * 2.5).exp();
            (two_pi * f1 * t + idx * (two_pi * f1 * 3.5 * t).sin()).sin() * (-t * 1.4).exp() * (t / 0.002).min(1.0)
        })
        .collect();
    let norm = |v: Vec<f32>| {
        let peak = v.iter().fold(0f32, |m, x| m.max(x.abs())).max(1e-6);
        v.iter().map(|x| x / peak * 0.8).collect::<Vec<f32>>()
    };
    vec![("Pad C3", norm(pad)), ("Bell C4", norm(bell))]
}

/// A built-in kit: its name and pads (note, folder, sample name).
type KitDef = (&'static str, &'static [(u8, &'static str, &'static str)]);

/// Kit name and pads: (note, folder, sample name).
const KITS: &[KitDef] = &[
    // (round 88: more drum sets built from the same hits)
    (
        "Core Trap Kit",
        &[
            (36, "808", "808 Long"),
            (37, "Percussion", "Rim Click"),
            (38, "Snare", "Snare Crisp"),
            (39, "Clap", "Clap Tight"),
            (40, "Snare", "Snare Snappy"),
            (42, "Hihat", "Hat Closed Tick"),
            (44, "Hihat", "Hat Closed Bright"),
            (46, "Hihat", "Hat Open"),
            (47, "808", "808 Distorted"),
            (48, "808", "808 Short"),
            (49, "Cymbal", "Crash Wash"),
            (50, "Percussion", "Shaker"),
        ],
    ),
    (
        "Core House Kit",
        &[
            (36, "Kick", "Kick Punch"),
            (37, "Percussion", "Rim Click"),
            (38, "Clap", "Clap Wide"),
            (39, "Clap", "Clap Tight"),
            (40, "Snare", "Snare Snappy"),
            (42, "Hihat", "Hat Closed Bright"),
            (44, "Hihat", "Hat Pedal"),
            (46, "Hihat", "Hat Open"),
            (47, "Percussion", "Shaker"),
            (48, "Percussion", "Conga High"),
            (49, "Cymbal", "Crash Wash"),
            (51, "Cymbal", "Ride Ping"),
        ],
    ),
    (
        "Core Boom Bap Kit",
        &[
            (36, "Kick", "Kick Deep"),
            (37, "Percussion", "Rim Click"),
            (38, "Snare", "Snare Fat"),
            (39, "Clap", "Clap Wide"),
            (41, "Tom", "Tom Low"),
            (42, "Hihat", "Hat Closed Tick"),
            (43, "Tom", "Tom Mid"),
            (44, "Hihat", "Hat Pedal"),
            (46, "Hihat", "Hat Open"),
            (49, "Cymbal", "Crash Wash"),
            (51, "Cymbal", "Ride Ping"),
        ],
    ),
    (
        "Core Lo-Fi Kit",
        &[
            (36, "Kick", "Kick Tight"),
            (37, "Percussion", "Clave"),
            (38, "Snare", "Snare Crisp"),
            (39, "Clap", "Clap Tight"),
            (42, "Hihat", "Hat Closed Tick"),
            (44, "Hihat", "Hat Pedal"),
            (46, "Hihat", "Hat Open"),
            (47, "Percussion", "Shaker"),
            (48, "Percussion", "Cowbell"),
            (51, "Cymbal", "Ride Ping"),
        ],
    ),
    (
        "Core Percussion Kit",
        &[
            (36, "Percussion", "Conga High"),
            (37, "Percussion", "Rim Click"),
            (38, "Percussion", "Clave"),
            (39, "Percussion", "Cowbell"),
            (40, "Percussion", "Shaker"),
            (41, "Tom", "Tom Low"),
            (43, "Tom", "Tom Mid"),
            (45, "Tom", "Tom High"),
            (49, "Cymbal", "Crash Wash"),
            (51, "Cymbal", "Ride Ping"),
        ],
    ),
    (
        "Core 808 Kit",
        &[
            (36, "808", "808 Long"),
            (37, "Percussion", "Rim Click"),
            (38, "Snare", "Snare Snappy"),
            (39, "Clap", "Clap Wide"),
            (41, "Tom", "Tom Low"),
            (42, "Hihat", "Hat Closed Tick"),
            (43, "Tom", "Tom Mid"),
            (44, "Hihat", "Hat Pedal"),
            (45, "Tom", "Tom High"),
            (46, "Hihat", "Hat Open"),
            (47, "Percussion", "Cowbell"),
            (48, "808", "808 Short"),
            (49, "Cymbal", "Crash Wash"),
            (50, "Percussion", "Clave"),
            (51, "Cymbal", "Ride Ping"),
        ],
    ),
    (
        "Core Punch Kit",
        &[
            (36, "Kick", "Kick Punch"),
            (37, "Percussion", "Rim Click"),
            (38, "Snare", "Snare Fat"),
            (39, "Clap", "Clap Tight"),
            (40, "Snare", "Snare Crisp"),
            (41, "Tom", "Tom Low"),
            (42, "Hihat", "Hat Closed Bright"),
            (43, "Tom", "Tom Mid"),
            (44, "Hihat", "Hat Pedal"),
            (45, "Tom", "Tom High"),
            (46, "Hihat", "Hat Open"),
            (47, "Percussion", "Shaker"),
            (49, "Cymbal", "Crash Wash"),
            (51, "Cymbal", "Ride Ping"),
        ],
    ),
    (
        "Core Deep Kit",
        &[
            (36, "Kick", "Kick Deep"),
            (37, "Kick", "Kick Tight"),
            (38, "Snare", "Snare Crisp"),
            (39, "Clap", "Clap Wide"),
            (42, "Hihat", "Hat Closed Tick"),
            (44, "Hihat", "Hat Pedal"),
            (46, "Hihat", "Hat Open"),
            (47, "Percussion", "Conga High"),
            (48, "808", "808 Distorted"),
            (49, "Cymbal", "Crash Wash"),
        ],
    ),
];

/// A built-in loop: name, tempo, and a grid per sound.
type LoopDef = (&'static str, f64, &'static [(&'static str, &'static str)]);

/// Loops: name, tempo, and a 2-bar 16th grid per sound ('x' = hit, 'o' = soft hit).
const LOOPS: &[LoopDef] = &[
    (
        "Loop Four Floor 124 bpm",
        124.0,
        &[("Kick Punch", "x...x...x...x...x...x...x...x..."), ("Clap Tight", "....x.......x.......x.......x..."), ("Hat Closed Tick", "..x...x...x...x...x...x...x...x."), ("Hat Open", "..............x...............x.")],
    ),
    (
        "Loop Broken 96 bpm",
        96.0,
        &[("Kick Deep", "x.....x...x.....x.....x..x......"), ("Snare Fat", "....x.......x.......x.......x..o"), ("Hat Closed Bright", "x.x.x.x.x.x.x.xox.x.x.x.x.x.x.xo")],
    ),
    (
        "Loop Trap 140 bpm",
        140.0,
        &[("808 Long", "x.........x.....x.........x....."), ("Snare Snappy", "........x...............x......."), ("Hat Closed Tick", "x.x.x.x.xxx.x.x.x.x.x.x.x.xxxxx.")],
    ),
    (
        "Loop Shaker 110 bpm",
        110.0,
        &[("Shaker", "oxoxoxoxoxoxoxoxoxoxoxoxoxoxoxox"), ("Conga High", "...x..x.......x....x..x.......x.")],
    ),
];

fn render_pattern(bpm: f64, pat: &[(&str, &str)], find: &dyn Fn(&str) -> Vec<f32>) -> Vec<f32> {
    let step = SR as f64 * 60.0 / bpm / 4.0;
    let len = (step * 32.0) as usize;
    let mut out = vec![0.0f32; len];
    for (name, grid) in pat {
        let hit = find(name);
        for (i, c) in grid.chars().enumerate() {
            let g = match c {
                'x' => 0.8,
                'o' => 0.4,
                _ => continue,
            };
            let at = (i as f64 * step) as usize;
            for (k, v) in hit.iter().enumerate() {
                if at + k < len {
                    out[at + k] += v * g;
                }
            }
        }
    }
    let peak = out.iter().fold(0f32, |m, v| m.max(v.abs())).max(1e-6);
    out.iter().map(|v| v / peak * 0.9).collect()
}

/// A 16-bit mono WAV of the library's own sounds (craft-audio's WAV writer).
fn write_wav(path: &Path, data: &[f32]) -> Result<(), String> {
    let buf = craft_audio::AudioBuffer { sample_rate: SR, channels: vec![data.to_vec()] };
    let opts = craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Wav).with_bit_depth(craft_audio::BitDepth::Int16);
    let bytes = craft_audio::encode(&buf, &opts).map_err(|e| format!("{}: {e}", path.display()))?;
    crate::files::write_atomic(path, bytes)
}

// ---- synthesis (all original: simple oscillators, noise and envelopes)

// (the noise is -1..1: `Rng::bi`, the same numbers as this file's own copy gave)
use crate::dsp_common::Rng;

fn secs(s: f32) -> usize {
    (s * SR as f32) as usize
}

/// A pitch-dropping sine with a click: kicks, 808s and toms.
#[allow(clippy::too_many_arguments)]
fn drum_tone(len: f32, f_start: f32, f_end: f32, pitch_decay: f32, amp_decay: f32, click: f32, drive: f32, seed: u32) -> Vec<f32> {
    let mut rng = Rng(seed);
    let n = secs(len);
    let mut phase = 0.0f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let f = f_end + (f_start - f_end) * (-t / pitch_decay).exp();
        phase += std::f32::consts::TAU * f / SR as f32;
        let mut s = phase.sin() * (-t / amp_decay).exp();
        if t < 0.004 {
            s += rng.bi() * click * (1.0 - t / 0.004);
        }
        let attack = (t / 0.0015).min(1.0);
        out.push((s * drive).tanh() / drive.tanh() * attack);
    }
    out
}

/// Filtered noise with an envelope: snares, claps, shakers and cymbal wash.
fn noise_burst(len: f32, decay: f32, hp: f32, lp: f32, seed: u32) -> Vec<f32> {
    let mut rng = Rng(seed);
    let n = secs(len);
    let (mut lo, mut hi_prev, mut hi_out) = (0.0f32, 0.0f32, 0.0f32);
    let a_lp = 1.0 - (-std::f32::consts::TAU * lp / SR as f32).exp();
    let a_hp = (-std::f32::consts::TAU * hp / SR as f32).exp();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let x = rng.bi();
        lo += a_lp * (x - lo);
        hi_out = a_hp * (hi_out + lo - hi_prev);
        hi_prev = lo;
        out.push(hi_out * (-t / decay).exp());
    }
    out
}

/// Metallic square-wave cluster: hats, cymbals and cowbells.
fn metal(len: f32, decay: f32, freqs: &[f32], noise: f32, seed: u32) -> Vec<f32> {
    let mut rng = Rng(seed);
    let n = secs(len);
    let mut out = Vec::with_capacity(n);
    let mut prev = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR as f32;
        let mut s = 0.0;
        for f in freqs {
            s += if (t * f).fract() < 0.5 { 1.0 } else { -1.0 };
        }
        s = s / freqs.len() as f32 + rng.bi() * noise;
        // a simple high-pass (difference) keeps it bright
        let y = s - prev;
        prev = s;
        out.push(y * (-t / decay).exp() * 0.6);
    }
    out
}

fn mix(a: &[f32], ga: f32, b: &[f32], gb: f32) -> Vec<f32> {
    (0..a.len().max(b.len())).map(|i| a.get(i).copied().unwrap_or(0.0) * ga + b.get(i).copied().unwrap_or(0.0) * gb).collect()
}

fn normalize(v: Vec<f32>, peak: f32) -> Vec<f32> {
    let m = v.iter().fold(0f32, |m, x| m.max(x.abs())).max(1e-6);
    v.into_iter().map(|x| x / m * peak).collect()
}

/// Every Core Library hit: (folder, name, mono 48 kHz audio).
fn core_hits() -> Vec<(&'static str, &'static str, Vec<f32>)> {
    const HAT: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
    let clap = |tight: bool, seed: u32| {
        let mut v = vec![0.0f32; secs(if tight { 0.25 } else { 0.45 })];
        for (k, at) in [0.0, 0.011, 0.023].iter().enumerate() {
            let b = noise_burst(0.02, 0.006, 900.0, 5000.0, seed + k as u32);
            let o = secs(*at);
            for (i, x) in b.iter().enumerate() {
                if o + i < v.len() {
                    v[o + i] += x;
                }
            }
        }
        let tail = noise_burst(if tight { 0.22 } else { 0.42 }, if tight { 0.06 } else { 0.14 }, 1000.0, 4500.0, seed + 9);
        let o = secs(0.03);
        for (i, x) in tail.iter().enumerate() {
            if o + i < v.len() {
                v[o + i] += x * 0.8;
            }
        }
        normalize(v, 0.85)
    };
    vec![
        ("Kick", "Kick Punch", normalize(drum_tone(0.45, 160.0, 52.0, 0.035, 0.16, 0.5, 2.2, 11), 0.95)),
        ("Kick", "Kick Deep", normalize(drum_tone(0.8, 120.0, 44.0, 0.05, 0.32, 0.25, 1.6, 12), 0.95)),
        ("Kick", "Kick Tight", normalize(drum_tone(0.25, 210.0, 60.0, 0.02, 0.07, 0.7, 3.0, 13), 0.95)),
        ("808", "808 Long", normalize(drum_tone(1.8, 110.0, 49.0, 0.06, 0.8, 0.2, 1.4, 21), 0.95)),
        ("808", "808 Short", normalize(drum_tone(0.6, 120.0, 52.0, 0.05, 0.22, 0.3, 1.8, 22), 0.95)),
        ("808", "808 Distorted", normalize(drum_tone(1.4, 130.0, 46.0, 0.06, 0.6, 0.3, 5.0, 23), 0.9)),
        ("Snare", "Snare Snappy", normalize(mix(&drum_tone(0.3, 260.0, 185.0, 0.02, 0.07, 0.0, 1.2, 31), 0.6, &noise_burst(0.3, 0.09, 1200.0, 9000.0, 32), 0.9), 0.9)),
        ("Snare", "Snare Fat", normalize(mix(&drum_tone(0.4, 220.0, 160.0, 0.03, 0.11, 0.0, 1.5, 33), 0.9, &noise_burst(0.4, 0.14, 600.0, 6000.0, 34), 0.7), 0.9)),
        ("Snare", "Snare Crisp", normalize(mix(&drum_tone(0.22, 330.0, 240.0, 0.01, 0.04, 0.0, 1.0, 35), 0.4, &noise_burst(0.22, 0.06, 2500.0, 12000.0, 36), 1.0), 0.9)),
        ("Clap", "Clap Tight", clap(true, 41)),
        ("Clap", "Clap Wide", clap(false, 45)),
        ("Hihat", "Hat Closed Tick", normalize(metal(0.12, 0.025, &HAT, 0.3, 51), 0.7)),
        ("Hihat", "Hat Closed Bright", normalize(metal(0.15, 0.04, &HAT, 0.5, 52), 0.7)),
        ("Hihat", "Hat Pedal", normalize(metal(0.12, 0.03, &HAT, 0.1, 53), 0.55)),
        ("Hihat", "Hat Open", normalize(metal(0.7, 0.22, &HAT, 0.4, 54), 0.65)),
        ("Cymbal", "Crash Wash", normalize(mix(&metal(2.2, 0.8, &[287.0, 431.0, 511.0, 647.0, 853.0, 1097.0], 0.6, 61), 0.7, &noise_burst(2.2, 0.7, 3000.0, 14000.0, 62), 0.5), 0.6)),
        ("Cymbal", "Ride Ping", normalize(mix(&metal(1.6, 0.6, &[440.0, 587.0, 761.0, 1203.0], 0.15, 63), 1.0, &drum_tone(1.6, 2900.0, 2800.0, 1.0, 0.3, 0.0, 1.0, 64), 0.2), 0.55)),
        ("Tom", "Tom Low", normalize(drum_tone(0.6, 150.0, 92.0, 0.08, 0.22, 0.2, 1.3, 71), 0.85)),
        ("Tom", "Tom Mid", normalize(drum_tone(0.5, 200.0, 128.0, 0.07, 0.18, 0.2, 1.3, 72), 0.85)),
        ("Tom", "Tom High", normalize(drum_tone(0.45, 260.0, 170.0, 0.06, 0.15, 0.2, 1.3, 73), 0.85)),
        ("Percussion", "Rim Click", normalize(mix(&drum_tone(0.08, 1800.0, 1600.0, 0.01, 0.012, 0.0, 1.0, 81), 1.0, &noise_burst(0.08, 0.008, 2000.0, 9000.0, 82), 0.6), 0.75)),
        ("Percussion", "Cowbell", normalize(metal(0.4, 0.12, &[540.0, 800.0], 0.0, 83), 0.6)),
        ("Percussion", "Clave", normalize(drum_tone(0.12, 2500.0, 2450.0, 0.01, 0.03, 0.0, 1.0, 84), 0.7)),
        ("Percussion", "Shaker", normalize(noise_burst(0.12, 0.035, 4500.0, 14000.0, 85), 0.5)),
        ("Percussion", "Conga High", normalize(drum_tone(0.35, 420.0, 330.0, 0.02, 0.1, 0.15, 1.2, 86), 0.8)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device preset holds the whole device: a rack's chains, macros and samples come back, with
    /// ids of their own; an older preset still opens (#1090).
    #[test]
    fn a_preset_holds_the_whole_device() {
        use crate::model::{Chain, Song, Zone};
        let dir = crate::test_dir::TestDir::new("preset-1090");
        let wav = dir.join("a.wav").to_string_lossy().to_string();
        crate::engine::write_render(&vec![0.2f32; 2_000], &wav, 48_000).unwrap();
        let mut s = Song::empty();
        let mut ms = s.device("multi_sampler").unwrap();
        ms.zones = vec![Zone::whole(AudioRef { path: wav.clone(), data: None }, 60), Zone::whole(AudioRef { path: "Z:/gone/b.wav".into(), data: None }, 62)];
        let mut rack = s.device("rack").unwrap();
        rack.set("macro1", 64.0);
        rack.chains = vec![Chain { name: "Keys".into(), devices: vec![ms], vol_db: -3.0, ..Default::default() }];
        rack.sidechain = Some(77);
        let p = save_device_preset_in(&dir, &rack).unwrap();
        let f = load_device_preset(&p).unwrap();
        let (d, missing) = device_of_preset(&mut s, f, &p).unwrap();
        assert_eq!((d.chains.len(), d.chains[0].name.as_str(), d.chains[0].vol_db, d.sidechain), (1, "Keys", -3.0, None));
        let z = &d.chains[0].devices[0].zones;
        assert!(z.len() == 2 && z[0].sample.data.is_some() && z[1].sample.data.is_none());
        assert_eq!(missing, ["b.wav"]);
        assert!(d.uid != rack.uid && d.chains[0].devices[0].uid != rack.chains[0].devices[0].uid, "ids of its own");
        assert_eq!(d.get("macro1"), Some(64.0));
        // one saved before
        let old = dir.join("old.acpreset");
        std::fs::write(&old, r#"{"format":"ablecraft-preset","version":1,"name":"Wide","kind":"stereo_utility","params":[["width",200.0]]}"#).unwrap();
        let (d, missing) = device_of_preset(&mut s, load_device_preset(&old).unwrap(), &old).unwrap();
        assert!(d.preset == "Wide" && missing.is_empty() && d.params.contains(&200.0));
    }

    /// A preset saved while a rack's chains still kept what tied them to their Set loads without
    /// it: no sidechain, no control of another device moved (#1210).
    #[test]
    fn an_older_preset_leaves_its_old_set_behind() {
        use crate::model::{Chain, Song};
        let dir = crate::test_dir::TestDir::new("preset-1210");
        let mut s = Song::empty();
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(7000);
        let mut lfo = s.device("mod_lfo").unwrap();
        lfo.mod_target = Some((8000, 1));
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { devices: vec![comp, lfo], ..Default::default() }];
        // (written as that build did: `leave_set` not asked)
        let file = PresetFile { format: "ablecraft-preset".into(), version: 2, name: "Duck".into(), kind: "rack".into(), params: vec![], sample: None, device: Some(rack), states: vec![] };
        let p = dir.join("Duck.acpreset");
        std::fs::write(&p, serde_json::to_string(&file).unwrap()).unwrap();
        // into a Set with tracks and devices of those very ids
        let mut app = crate::app::App::for_tests();
        app.song = Song::empty();
        let t = app.song.add_track(crate::model::TrackKind::Audio, 0);
        app.song.tracks[t].uid = 7000;
        app.sel.set_track(crate::model::TrackRef::Track(t));
        app.add_item(&crate::app::BrowserItem::DevicePreset(p), crate::app::DropTarget::Chain);
        let d = app.song.tracks[t].devices.last().unwrap_or_else(|| panic!("loaded: {}", app.status));
        let c = &d.chains[0].devices;
        assert_eq!((c[0].sidechain, c[1].mod_target), (None, None));
    }

    /// An older preset (version 1) whose sample can't be opened keeps the sample's path, so
    /// Locate Missing Samples finds it (#1238).
    #[test]
    fn an_older_presets_missing_sample_can_be_found_again() {
        let dir = crate::test_dir::TestDir::new("preset-1238");
        let p = dir.join("Old.acpreset");
        let gone = dir.join("away").join("Pluck.wav");
        std::fs::write(&p, format!(r#"{{"format":"ablecraft-preset","version":1,"name":"Pluck","kind":"sampler","params":[],"sample":{}}}"#, serde_json::to_string(&gone).unwrap())).unwrap();
        let mut app = crate::app::App::for_tests();
        app.song = crate::model::Song::empty();
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        app.sel.set_track(crate::model::TrackRef::Track(t));
        app.add_item(&crate::app::BrowserItem::DevicePreset(p), crate::app::DropTarget::Chain);
        let now = |app: &crate::app::App| app.song.tracks[t].devices.last().and_then(|d| d.sample.clone()).expect("its sample is kept");
        assert!(now(&app).data.is_none() && now(&app).path.ends_with("Pluck.wav"));
        // the drive is back, under another folder
        let back = dir.join("back");
        std::fs::create_dir_all(&back).unwrap();
        crate::engine::write_render(&vec![0.2f32; 2_000], &back.join("Pluck.wav").to_string_lossy(), 48_000).unwrap();
        app.relink_from(back);
        assert!(now(&app).data.is_some(), "found: {}", app.status);
    }

    /// A device saved out of a rack's chain or a kit's return leaves its Set behind at every
    /// depth: no sidechain, and no control of another device moved by its id there; a modulator
    /// goes on moving a device saved with it (#1090).
    #[test]
    fn a_preset_names_nothing_of_its_set() {
        use crate::model::{Chain, Song};
        let dir = crate::test_dir::TestDir::new("preset-1090");
        let mut s = Song::empty();
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(7_000);
        let gain = s.device("stereo_utility").unwrap();
        let mut lfo = s.device("mod_lfo").unwrap();
        lfo.mod_target = Some((7_000, 0));
        lfo.mod_more = vec![(gain.uid, 1), (8_000, 0)];
        let mut kit = s.device("drum_kit").unwrap();
        kit.kit_returns = vec![Chain { devices: vec![comp.clone()], ..Default::default() }];
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { devices: vec![comp, lfo, gain], ..Default::default() }, Chain { devices: vec![kit], ..Default::default() }];
        let p = save_device_preset_in(&dir, &rack).unwrap();
        let (mut d, _) = device_of_preset(&mut s, load_device_preset(&p).unwrap(), &p).unwrap();
        let moved = d.chains[0].devices[2].uid;
        assert_eq!((d.chains[0].devices[1].mod_target, d.chains[0].devices[1].mod_more.len()), (Some((moved, 1)), 0));
        let mut seen = 0;
        d.each_deep(&mut |d| {
            seen += 1;
            assert_eq!(d.sidechain, None, "{}", d.kind);
        });
        assert_eq!(seen, 6);
    }

    /// A plug-in's big patch, in a rack too, comes back from its preset, in a file not much bigger
    /// than the patch; one no preset can hold is refused as it is saved, not as it is loaded; and
    /// a preset with its patch as numbers still loads (#1090).
    #[test]
    fn a_preset_holds_a_plug_ins_big_patch() {
        use crate::model::{Chain, Song};
        let dir = crate::test_dir::TestDir::new("preset-1090");
        let mut s = Song::empty();
        let mut plug = s.device("stereo_utility").unwrap();
        plug.kind = "clap:test.no-such-plug-in-1090".into();
        let patch: Vec<u8> = (0..8u32 << 20).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
        plug.state = Some(patch.clone());
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { devices: vec![plug], ..Default::default() }];
        let back = |s: &mut Song, p: &Path| device_of_preset(s, load_device_preset(p).unwrap(), p).unwrap().0.chains[0].devices[0].state.clone();
        let p = save_device_preset_in(&dir, &rack).unwrap();
        let size = std::fs::metadata(&p).unwrap().len();
        assert!(size < 12 << 20, "{size} bytes");
        assert!(back(&mut s, &p) == Some(patch), "the patch, byte for byte");
        // as the numbers it was first written as
        rack.chains[0].devices[0].state = Some(vec![1, 2, 255]);
        let old = dir.join("numbers.acpreset");
        std::fs::write(&old, serde_json::json!({"format": "ablecraft-preset", "version": 2, "name": "Old", "kind": "rack", "params": [], "device": rack}).to_string()).unwrap();
        assert_eq!(back(&mut s, &old), Some(vec![1, 2, 255]));
        // more than a preset can hold
        rack.chains[0].devices[0].state = Some(vec![7; 50 << 20]);
        let files = std::fs::read_dir(&dir).unwrap().count();
        let e = save_device_preset_in(&dir, &rack).unwrap_err();
        assert!(e.contains("too big"), "{e}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), files, "no file left");
    }

    /// A preset or a groove of a name longer than a file name may be, or of one Windows keeps for a
    /// device, is saved all the same (#1600).
    #[test]
    fn a_long_or_kept_name_is_saved() {
        let dir = crate::test_dir::TestDir::new("names-1600");
        let long = ["n".repeat(256), "\u{97f3}".repeat(90)];
        for (k, name) in long.iter().map(String::as_str).chain(["CON", "aux", "com1.old", "Bass / 2"]).enumerate() {
            let mut d = Device::new(1, "saturator").unwrap();
            d.preset = name.into();
            let p = save_device_preset_in(&dir, &d).unwrap_or_else(|e| panic!("{name}: {e}"));
            let stem = p.file_stem().unwrap().to_string_lossy().into_owned();
            assert!(p.is_file() && stem.len() <= 121 && !crate::files::is_device_name(&stem), "{stem}");
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), k + 1, "a file of its own");
            // (a second one of the name)
            let (again, _) = free_path(&dir, name, "Preset", PRESET_EXT).unwrap();
            assert!(!again.exists() && again != p);
        }
        for free in ["CONGA", "COM", "COM10", "Auxiliary", "LPT0"] {
            assert!(!crate::files::is_device_name(free), "{free}");
        }
    }

    /// A kit whose sample isn't there keeps the pad with its path, and says which (#1091).
    #[test]
    fn a_kits_missing_sample_keeps_its_pad() {
        let dir = crate::test_dir::TestDir::new("kit-1091");
        let kit = dir.join("k.ackit");
        std::fs::write(&kit, r#"{"format":"ablecraft-kit","version":1,"name":"K","pads":[{"note":36,"path":"E:/Samples/snare.wav"}]}"#).unwrap();
        let Kit { name, pads, missing, .. } = load_kit(&kit).unwrap();
        let pad = pads.iter().flatten().next().expect("the pad is kept");
        assert!(pad.path.ends_with("snare.wav") && pad.data.is_none());
        assert_eq!(missing, ["snare.wav"]);
        assert!(kit_missing_text(&name, &missing).unwrap().contains("snare.wav"));
        assert_eq!(kit_missing_text(&name, &[]), None);
        // saved again, the path is still in it
        let again = dir.join("again.ackit");
        save_kit(&again, &name, Device { pads, ..Device::new(1, "drum_kit").unwrap() }).unwrap();
        assert!(std::fs::read_to_string(&again).unwrap().contains("snare.wav"));
    }

    /// Every Core Library kit, made as a first start makes it and loaded as the browser loads
    /// it, plays a sound on each pad it fills: a kit put in must never be silent (#717).
    #[test]
    fn every_core_library_kit_sounds() {
        let lib = crate::test_dir::TestDir::new("core-kits");
        ensure_core_library_in(&lib).expect("the Core Library");
        let kits: Vec<PathBuf> = std::fs::read_dir(lib.join("Kits")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == KIT_EXT)).collect();
        assert!(!kits.is_empty(), "the library has kits");
        for kit in kits {
            let Kit { name, pads, .. } = load_kit(&kit).expect("the kit loads");
            let filled: Vec<usize> = (0..pads.len()).filter(|&i| pads[i].is_some()).collect();
            assert!(!filled.is_empty(), "{name}: no pad filled");
            for &i in &filled {
                assert!(pads[i].as_ref().is_some_and(|a| a.data.is_some()), "{name}: pad {i} has no sound");
            }
            let mut s = crate::model::Song::empty();
            let t = s.add_track(crate::model::TrackKind::Midi, 0);
            let mut d = s.device("drum_kit").expect("a kit device");
            d.pads = pads;
            d.pads_by_note = true;
            s.tracks[t].devices.push(d);
            s.tracks[t].monitor = 0;
            // (and as a saved Set opens it again: kits put in earlier came back silent - #717)
            let set = lib.join("Kit Set.ablecraft");
            std::fs::write(&set, serde_json::to_string(&s).unwrap()).unwrap();
            let s = crate::app::load_set(&set).expect("the Set opens");
            let uid = s.tracks[t].uid;
            // (put into an engine already running - the kit reaches it by a sync - as well as
            // in a new one)
            let mut empty = s.clone();
            empty.tracks[t].devices.clear();
            for (k, &i) in filled.iter().enumerate() {
                // (at the output rates sound cards run at, and after the output came back at
                // another one - the engine built again)
                for (sr, rebuilt) in [(48_000.0, None), (44_100.0, None), (96_000.0, None), (48_000.0, Some(44_100.0))] {
                    // (handed over as the window hands a Set over: its new devices made ready first)
                    let engine = std::sync::Mutex::new(crate::engine::Rt::new(if k % 2 == 0 { &s } else { &empty }, sr));
                    crate::engine::sync_song(&engine, &s);
                    let mut rt = engine.into_inner().unwrap();
                    if let Some(to) = rebuilt {
                        rt.rebuild_at(to);
                    }
                    rt.live.push(crate::engine::LiveEv { track: uid, on: true, pitch: i as u8, vel: 110, id: 1 });
                    rt.render(4_800);
                    let peak = rt.tracks[&uid].peak[0].max(rt.tracks[&uid].peak[1]);
                    assert!(peak > 0.01, "{name}: pad {i} is silent at {sr} Hz, rebuilt at {rebuilt:?} ({peak})");
                }
            }
        }
    }

    /// Every drum kit in the browser's Drums (the synthesized kits), put in as the browser puts
    /// it in, plays its kick, snare and hats (#717).
    #[test]
    fn every_browser_drum_kit_sounds() {
        for (i, p) in crate::model::DRUM_PRESETS.iter().enumerate() {
            let mut app = crate::app::App::for_tests();
            let d = app.device_from_item(&crate::app::BrowserItem::Drum(i)).expect("the kit");
            let mut s = crate::model::Song::empty();
            let t = s.add_track(crate::model::TrackKind::Midi, 0);
            s.tracks[t].devices.push(d);
            s.tracks[t].monitor = 0;
            let uid = s.tracks[t].uid;
            for pitch in [36u8, 38, 42] {
                let mut rt = crate::engine::Rt::new(&s, 48_000.0);
                rt.live.push(crate::engine::LiveEv { track: uid, on: true, pitch, vel: 110, id: 1 });
                rt.render(4_800);
                let peak = rt.tracks[&uid].peak[0].max(rt.tracks[&uid].peak[1]);
                assert!(peak > 0.01, "{}: note {pitch} is silent ({peak})", p.0);
            }
        }
    }

    #[test]
    fn kit_file_round_trip_keeps_pads_and_relative_paths() {
        let dir = crate::test_dir::TestDir::new("kit-test");
        std::fs::create_dir_all(dir.join("s")).unwrap();
        let wav = dir.join("s").join("kick.wav");
        write_wav(&wav, &drum_tone(0.1, 150.0, 50.0, 0.02, 0.05, 0.3, 1.5, 1)).unwrap();
        let mut pads: Vec<Option<AudioRef>> = vec![None; crate::fx::KIT_PADS];
        pads[0] = Some(AudioRef { path: wav.to_string_lossy().into(), data: None });
        let kit = dir.join("test.ackit");
        save_kit(&kit, "Test", Device { pads, ..Device::new(1, "drum_kit").unwrap() }).unwrap();
        let text = std::fs::read_to_string(&kit).unwrap();
        assert!(text.contains("\"s/kick.wav\""), "stored relative: {text}");
        let Kit { name, pads: loaded, .. } = load_kit(&kit).unwrap();
        assert_eq!(name, "Test");
        assert!(loaded[0].as_ref().and_then(|a| a.data.as_ref()).is_some());
        assert!(loaded[1].is_none());
    }

    #[test]
    fn categories_come_from_file_names() {
        assert_eq!(guess_category("808 long"), Some("808"));
        assert_eq!(guess_category("my kick 02"), Some("Kick"));
        assert_eq!(guess_category("hat open"), Some("Hihat"));
        assert_eq!(guess_category("pad warm"), None);
    }

    #[test]
    fn a_rack_preset_from_another_program_loads_as_a_kit() {
        use std::io::Write;
        let dir = crate::test_dir::TestDir::new("adg-test");
        let _ = std::fs::create_dir_all(dir.join("Samples"));
        let tone: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        super::write_wav(&dir.join("Samples").join("Kick One.wav"), &tone).unwrap();
        super::write_wav(&dir.join("Samples").join("Snare Two.wav"), &tone).unwrap();
        // two pads: the first at note 36 (92 in the file's count from 128), the second at
        // 38 with only a relative path; a third refers to a sample that isn't there
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<Ableton><GroupDevicePreset><Device><DrumGroupDevice><Branches>
<DrumBranchPreset><DevicePresets><SampleRef><FileRef><Path Value="C:/nowhere/Kick One.wav"/></FileRef></SampleRef></DevicePresets><ZoneSettings><ReceivingNote Value="92"/></ZoneSettings></DrumBranchPreset>
<DrumBranchPreset><DevicePresets><SampleRef><FileRef><RelativePath Value="Samples/Snare Two.wav"/></FileRef></SampleRef></DevicePresets><ZoneSettings><ReceivingNote Value="90"/></ZoneSettings></DrumBranchPreset>
<DrumBranchPreset><DevicePresets><SampleRef><FileRef><Path Value="C:/gone/Clap Missing.wav"/></FileRef></SampleRef></DevicePresets><ZoneSettings><ReceivingNote Value="89"/></ZoneSettings></DrumBranchPreset>
</Branches></DrumGroupDevice></Device></GroupDevicePreset></Ableton>"#;
        let path = dir.join("Test Kit.adg");
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(xml.as_bytes()).unwrap();
        std::fs::write(&path, gz.finish().unwrap()).unwrap();
        // offered as a kit, and loads: kick on pad 1 (found by name beside it), snare on pad 3
        assert!(scan_dir(&dir).iter().any(|i| i.is_kit && i.name == "Test Kit"));
        let (name, pads, missing) = load_rack_preset(&path).unwrap();
        assert_eq!(name, "Test Kit");
        // (a pad for every note: ReceivingNote 92 is note 36, C1)
        assert!(pads[36].as_ref().is_some_and(|a| a.path.ends_with("Kick One.wav")));
        assert!(pads[38].as_ref().is_some_and(|a| a.path.ends_with("Snare Two.wav")));
        assert_eq!(missing, vec!["Clap Missing.wav".to_string()]);
        assert!(load_kit(&path).is_ok());
    }

    #[test]
    fn every_kit_pad_names_a_generated_hit() {
        let hits = core_hits();
        for (_, pads) in KITS {
            for (_, folder, name) in *pads {
                assert!(hits.iter().any(|h| h.0 == *folder && h.1 == *name), "{folder}/{name}");
            }
        }
        for (_, _, pat) in LOOPS {
            for (name, grid) in *pat {
                assert!(hits.iter().any(|h| h.1 == *name), "{name}");
                assert_eq!(grid.len(), 32);
            }
        }
    }
}

// ------------------------------------------------------------------ similar sounds

/// What a sound is like, for "Show Similar Files": its length (log seconds), loudness (dB),
/// brightness (how much of it is high: the share of energy in its sample-to-sample change),
/// attack (log seconds to its peak) and how quickly it fades (share of its energy in the
/// first tenth). AbleCraft's own measure.
pub type SoundFeatures = [f32; 5];

/// Measures a sound (mono, its first 4 seconds are enough).
pub fn features_of(sr: f32, mono: &[f32]) -> SoundFeatures {
    let n = mono.len().max(1);
    let len_s = n as f32 / sr.max(1.0);
    let take = &mono[..mono.len().min((sr * 4.0) as usize)];
    let energy: f32 = take.iter().map(|v| v * v).sum::<f32>().max(1e-12);
    let rms_db = 10.0 * (energy / take.len().max(1) as f32).max(1e-12).log10();
    let diff: f32 = take.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
    let bright = (diff / energy).clamp(0.0, 4.0);
    let (pk_i, _) = take.iter().enumerate().fold((0usize, 0f32), |(bi, bv), (i, v)| if v.abs() > bv { (i, v.abs()) } else { (bi, bv) });
    let attack = (pk_i as f32 / sr.max(1.0)).max(0.0005);
    let tenth = (take.len() / 10).max(1);
    let early: f32 = take[..tenth].iter().map(|v| v * v).sum::<f32>();
    [len_s.max(0.01).ln(), rms_db / 10.0, bright * 2.0, attack.ln() / 2.0, early / energy * 4.0]
}

/// How far apart two sounds are (0 = alike).
pub fn feature_distance(a: &SoundFeatures, b: &SoundFeatures) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt()
}

/// A file's features, measured once and kept.
pub fn file_features(path: &Path) -> Option<SoundFeatures> {
    use std::sync::Mutex;
    static CACHE: OnceLock<Mutex<std::collections::HashMap<PathBuf, Option<SoundFeatures>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Some(f) = cache.lock().ok()?.get(path) {
        return *f;
    }
    let f = load_audio(&path.to_string_lossy()).ok().map(|a| {
        let frames = a.frames();
        let mono: Vec<f32> = (0..frames).map(|i| a.ch().iter().map(|c| c[i]).sum::<f32>() / a.ch().len().max(1) as f32).collect();
        features_of(a.sr, &mono)
    });
    cache.lock().ok()?.insert(path.to_path_buf(), f);
    f
}

/// The samples most like `target` among `candidates`, closest first (at most `max`; the target
/// itself left out).
/// Once `stop` is set, no more files are read: what is left is skipped (a search nobody waits
/// for any more ends early - #640).
pub fn similar_samples(target: &Path, candidates: &[PathBuf], max: usize, stop: &std::sync::atomic::AtomicBool) -> Vec<PathBuf> {
    use std::sync::atomic::Ordering::Relaxed;
    let Some(tf) = file_features(target) else { return vec![] };
    let others: Vec<&PathBuf> = candidates.iter().filter(|p| p.as_path() != target).collect();
    let feats = crate::par::map(&others, |p| if stop.load(Relaxed) { None } else { file_features(p) });
    let mut scored: Vec<(f32, &PathBuf)> = others.iter().zip(feats).filter_map(|(p, f)| f.map(|f| (feature_distance(&tf, &f), *p))).collect();
    scored.sort_by(|a, b| a.0.total_cmp(&b.0));
    scored.into_iter().take(max).map(|(_, p)| p.clone()).collect()
}

#[cfg(test)]
mod similar_tests {
    use super::*;

    fn tone(sr: f32, secs: f32, freq: f32, decay: f32) -> Vec<f32> {
        (0..(sr * secs) as usize).map(|i| {
            let t = i as f32 / sr;
            (t * freq * std::f32::consts::TAU).sin() * (-t * decay).exp() * 0.8
        }).collect()
    }

    #[test]
    fn a_short_low_thump_is_nearer_another_thump_than_a_long_bright_pad() {
        let sr = 48_000.0;
        let kick_a = features_of(sr, &tone(sr, 0.4, 55.0, 12.0));
        let kick_b = features_of(sr, &tone(sr, 0.5, 60.0, 10.0));
        let pad = features_of(sr, &tone(sr, 3.0, 2400.0, 0.1));
        assert!(feature_distance(&kick_a, &kick_b) < feature_distance(&kick_a, &pad));
        assert!(feature_distance(&kick_a, &kick_a) < 1e-6);
    }
}

#[cfg(test)]
mod reset_tests {
    /// Reset to Defaults puts every control back and keeps the device's own things (its
    /// mapping, here a modulator's target).
    #[test]
    fn reset_puts_the_controls_back_and_keeps_the_rest() {
        let mut s = crate::model::Song::empty();
        let mut d = s.device("mod_lfo").unwrap();
        let fresh = d.params.clone();
        d.set("depth", 90.0);
        d.set("width", 20.0);
        d.mod_target = Some((42, 3));
        let done = super::reset_device(&mut d);
        assert!(matches!(done, super::Reset::Done { .. }));
        if done == (super::Reset::Done { saved: false }) {
            assert_eq!(d.params, fresh);
        }
        assert_eq!(d.mod_target, Some((42, 3)));
        // again: nothing left to change
        assert_eq!(super::reset_device(&mut d), super::Reset::Already);
        // a device with no controls (a plug-in that isn't installed) has nothing to reset
        let mut gone = d.clone();
        gone.kind = "vst3:missing-plugin".into();
        gone.params.clear();
        assert_eq!(super::reset_device(&mut gone), super::Reset::Nothing);
    }
}

#[cfg(test)]
mod limit_tests {
    use super::*;

    /// A compressed file is unpacked only up to the limit, not to whatever size it claims (#3).
    #[test]
    fn a_compressed_file_is_unpacked_only_up_to_the_limit() {
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&vec![b'a'; 1 << 20]).unwrap();
        let raw = gz.finish().unwrap();
        assert!(gunzip_limited(&raw, 1 << 16).unwrap().is_none(), "past the limit: refused");
        assert_eq!(gunzip_limited(&raw, 1 << 20).unwrap().map(|t| t.len()), Some(1 << 20));
    }

    /// A Scala pitch that is not a finite number within ten octaves is refused (#117).
    #[test]
    fn a_tuning_with_pitches_out_of_range_is_refused() {
        let scl = |p: &str| format!("! x.scl\nTest\n2\n{p}\n2/1\n");
        assert!(parse_scala_scale(&scl("150.0")).is_ok());
        for bad in ["nan/1", "1e999", "99999.0", "inf/1"] {
            assert!(parse_scala_scale(&scl(bad)).is_err(), "{bad}");
        }
    }

    /// A groove file's grid, timing, velocities, length and step count are checked (#122).
    #[test]
    fn a_groove_file_out_of_range_is_refused() {
        let dir = crate::test_dir::TestDir::new("groove-test");
        let good = GrooveFile { name: "g".into(), grid: 0.25, length: 4.0, timing: vec![0.0, 0.05], velocity: vec![0.0, -0.5], ..groove_from_notes("g", &[], 4.0) };
        let try_one = |g: &GrooveFile| {
            let p = dir.join("g.agr.json");
            std::fs::write(&p, serde_json::to_string(g).unwrap()).unwrap();
            load_groove(&p)
        };
        assert!(try_one(&good).is_ok());
        let bad: [fn(&mut GrooveFile); 5] = [
            |g| g.grid = 100.0,
            |g| g.timing[1] = 3.0,
            |g| g.velocity[1] = 7.0,
            |g| g.length = 1e9,
            |g| g.timing = vec![0.0; 5_000],
        ];
        for (k, f) in bad.iter().enumerate() {
            let mut g = good.clone();
            f(&mut g);
            assert!(try_one(&g).is_err(), "bad groove {k} was taken");
        }
    }
}

/// Every named Sound of a sample-playing instrument comes with a Core Library sample the
/// library really writes, and makes sound with it (they were silent until a sample was dropped).
#[cfg(test)]
mod preset_sample_tests {
    use super::*;

    #[test]
    fn named_sample_sounds_have_a_sample_and_sound() {
        // (what ensure_core_library writes, by path inside the library)
        let mut made: Vec<(String, Vec<f32>)> = core_hits().into_iter().map(|(f, n, d)| (format!("Drums/{f}/{n}.wav"), d)).collect();
        let hits = core_hits();
        let find = |n: &str| hits.iter().find(|h| h.1 == n).map(|h| h.2.clone()).unwrap_or_default();
        made.extend(LOOPS.iter().map(|(n, bpm, pat)| (format!("Loops/{n}.wav"), render_pattern(*bpm, pat, &find))));
        made.extend(core_tones().into_iter().map(|(n, d)| (format!("Tones/{n}.wav"), d)));
        let sampled = ["sampler", "drum_sampler", "grain_player", "grain_cloud", "grain_stream", "grain_studio"];
        let mut checked = 0;
        for p in crate::model::INSTRUMENT_PRESETS {
            if !sampled.contains(&p.1) || p.0 == crate::model::device_title(p.1) {
                continue;
            }
            let rel = preset_sample(p.0).unwrap_or_else(|| panic!("{} has no sample", p.0));
            let data = made.iter().find(|(r, _)| r == rel).map(|(_, d)| d.clone()).unwrap_or_else(|| panic!("{}: {rel} isn't made", p.0));
            // (played through the engine with that sample)
            let mut s = crate::model::Song::empty();
            let t = s.add_track(crate::model::TrackKind::Midi, 0);
            let mut d = s.device(p.1).unwrap();
            crate::model::apply_preset(&mut d, p);
            d.sample = Some(crate::model::AudioRef { path: rel.into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(SR as f32, vec![data]))) });
            s.tracks[t].devices.push(d);
            let u = s.tracks[t].uid;
            let mut rt = crate::engine::Rt::new(&s, 48_000.0);
            rt.live.push(crate::engine::LiveEv { track: u, on: true, pitch: 60, vel: 100, id: 1 });
            let mut peak = 0.0f32;
            for _ in 0..100 {
                rt.render(480);
                peak = peak.max(rt.tracks[&u].peak[0]);
            }
            assert!(peak > 1e-3, "{} is silent with {rel}", p.0);
            checked += 1;
        }
        assert!(checked >= 8, "{checked}");
    }
}

/// A name taken in the folder gets a number ("Bass", "Bass 2"), characters a file name can't
/// hold are left out, and a name with nothing left takes the fallback word.
#[cfg(test)]
mod free_path_tests {
    #[test]
    fn a_taken_name_gets_a_number() {
        let td = crate::test_dir::TestDir::new("free-path");
        let dir = td.join("Presets");
        let (a, na) = super::free_path(&dir, "Ba/ss", "Preset", "adv").unwrap();
        assert_eq!(na, "Bass");
        std::fs::write(&a, "x").unwrap();
        let (_, nb) = super::free_path(&dir, "Bass", "Preset", "adv").unwrap();
        assert_eq!(nb, "Bass 2");
        let (_, nc) = super::free_path(&dir, " ?* ", "Preset", "adv").unwrap();
        assert_eq!(nc, "Preset");
    }
}

/// Loading a drum rack preset reads the Places folders without putting the stored settings back
/// in force: it ran the whole settings load, which handed the stored Performance settings (threads,
/// silent effects rest, tiny numbers) to the engine and set the folders again (#973).
#[cfg(test)]
mod places_tests {
    #[test]
    fn loading_a_rack_preset_leaves_the_settings_alone() {
        let td = crate::test_dir::TestDir::new("rack-places");
        let path = td.join("Kit.adg");
        std::fs::write(&path, "<Ableton><DrumGroupDevice><Branches></Branches></DrumGroupDevice></Ableton>").unwrap();
        let before = crate::prefs::PERF_APPLIED.with(|n| n.get());
        let _ = super::load_rack_preset(&path);
        let _ = crate::als::load_preset_device(&path, &mut crate::model::Song::empty());
        assert_eq!(crate::prefs::PERF_APPLIED.with(|n| n.get()), before, "no settings handed to the engine");
    }
}
