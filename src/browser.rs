//! The browser (left panel): back/forward and search on top, a sidebar with Collections,
//! Library and Places, a tag filter column, and the item list with folders.

use crate::app::{App, BrowserItem, DropTarget};
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, FontId, Id, Rect, Sense, Shape, Stroke, pos2, vec2};
use soundcraft_dsp::Category;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const LIBRARY: [&str; 14] = [
    "All", "Sounds", "Drums", "Instruments", "Audio Effects", "MIDI Effects", "Modulators", "Script Devices", "Plug-Ins", "Clips", "Samples", "Grooves", "Tunings", "Templates",
];
pub const PLACES: [&str; 6] = ["Packs", "Sample Store", "Cloud", "Controller", "User Library", "Current Project"];

/// Every filter group, in the order they show above the list.
pub const TAG_GROUPS: [&str; 14] = ["Content", "Type", "Sounds", "Drums", "Clips", "Genres", "Key", "Grooves", "Character", "Devices", "Function", "Format", "Creator", "My Tags"];

/// List row height (24 px in the live picture of the original at this scale).
const ROW_H: f32 = 23.8;
const SIDE_ROW: f32 = 23.8;
/// The browser's selection: in light themes a solid accent with white (button-like) text, as
/// the person asked; in dark themes the usual selection tone.
#[allow(non_snake_case)]
fn SEL_FILL() -> Color32 {
    if crate::theme::is_dark() { SEL_BG() } else { ACCENT() }
}

#[allow(non_snake_case)]
fn SEL_BG() -> Color32 {
    crate::theme::sel_row_or(Color32::from_rgb(99, 126, 134))
}
#[allow(non_snake_case)]
fn HEAD_TXT() -> Color32 {
    crate::theme::g(120)
}
#[allow(non_snake_case)]
fn ITEM_TXT() -> Color32 {
    crate::theme::g(208)
}
#[allow(non_snake_case)]
fn CHIP() -> Color32 {
    crate::theme::g(36)
}
#[allow(non_snake_case)]
fn DIVIDER() -> Color32 {
    crate::theme::g(36)
}

fn cat_name(c: Category) -> &'static str {
    match c {
        Category::Eq => "EQ & Filters",
        Category::Dynamics => "Dynamics",
        Category::PitchShift => "Pitch",
        Category::Reverb => "Reverb",
        Category::Delay => "Delay",
        Category::Modulation => "Modulation",
        Category::Harmonic => "Distortion",
        Category::Dither => "Utilities",
        Category::Instrument => "Instruments",
        Category::Other => "Utilities",
    }
}

/// A one-word sound character for an instrument preset (the Character filter in Instruments).
fn preset_character(name: &str) -> &'static str {
    match name {
        "Round Bass" | "Sub Bass" | "Soft Pad" | "Warm Strings" | "Organ Bars" => "Warm",
        "Bright Lead" | "Saw Lead" | "Glass Pluck" | "Toy Piano" => "Bright",
        "Dark Pad" | "Deep Kit" => "Dark",
        "Acid Bass" | "Wobble Bass" | "Square Lead" | "Electro Kit" => "Synthetic",
        "Brass Stab" | "Chord Stab" | "Tight Kit" => "Punchy",
        "Noise Riser" => "Evolving",
        _ => "Soft",
    }
}

/// The little picture in front of a list row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowIcon {
    Instrument,
    AudioEffect,
    MidiEffect,
    Preset,
    Clip,
    Sample,
    Groove,
    Set,
    Kit,
    /// A hosted third-party plug-in (CLAP or VST3).
    Plugin,
    Tuning,
}

/// Each template's tracks: (name, its devices joined by ", ", or "No devices"), worked out
/// once (the list is rebuilt every frame).
pub fn template_tracks() -> &'static Vec<Vec<(String, String)>> {
    static T: std::sync::OnceLock<Vec<Vec<(String, String)>>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        (0..TEMPLATES.len())
            .map(|i| {
                crate::model::template_song(i)
                    .tracks
                    .iter()
                    .map(|t| {
                        let devs: Vec<String> = t.devices.iter().map(|d| d.display_name()).collect();
                        (t.name.clone(), if devs.is_empty() { "No devices".to_string() } else { devs.join(", ") })
                    })
                    .collect()
            })
            .collect()
    })
}

/// Genres and Key tags guessed from a sample's name, when it tells.
fn add_genre_key(r: &mut Row, name: &str) {
    if let Some(g) = crate::library::guess_genre(&name.to_lowercase()) {
        r.tags.push(("Genres", g.to_string()));
    }
    if let Some(k) = crate::library::guess_key(name) {
        r.tags.push(("Key", k));
    }
}

/// A library clip's Genres (AbleCraft's own clips come from its electronic demo song) and its
/// Key, worked out from its notes.
fn clip_tags(r: &mut Row, c: &crate::model::Clip) {
    r.tags.push(("Genres", "Electronic".to_string()));
    if let Some(k) = crate::library::key_of_notes(&c.notes) {
        r.tags.push(("Key", k));
    }
}

/// One line in the item list.
#[derive(Clone)]
struct Row {
    /// A folder the row sits in (Clips, Grooves); devices and presets have none.
    group: Option<String>,
    /// The device this preset belongs to: shown inside it when that device is in the list.
    parent: Option<String>,
    name: String,
    item: Option<BrowserItem>,
    /// (section, tag), e.g. ("Content", "Device"), ("Devices", "Delay"), ("Sounds", "Bass").
    tags: Vec<(&'static str, String)>,
    icon: RowIcon,
    size: Option<String>,
    /// More about the item for its hover text (a plug-in: its format, version and file), and a
    /// file the right-click menu can show in its folder.
    about: Option<String>,
    file: Option<String>,
}

/// A row's identity in the list, for the selection: its folder, its device and its item (#789).
fn row_key(r: &Row) -> String {
    format!("{}\u{1}{}\u{1}{}", r.group.as_deref().unwrap_or(""), r.parent.as_deref().unwrap_or(""), fav_key(r))
}

/// Something worked out from `K`, kept until that is another (the browser is drawn every frame, and its
/// lists can have ten thousand rows - #1851), and how often it was worked out.
struct Kept<K, V> {
    now: Option<(K, Arc<V>)>,
    made: u64,
}

impl<K, V> Default for Kept<K, V> {
    fn default() -> Self {
        Kept { now: None, made: 0 }
    }
}

impl<K: PartialEq, V> Kept<K, V> {
    fn get(&mut self, of: K, make: impl FnOnce(&K) -> V) -> Arc<V> {
        match &self.now {
            Some((k, v)) if *k == of => v.clone(),
            _ => {
                let v = Arc::new(make(&of));
                self.made += 1;
                self.now = Some((of, v.clone()));
                v
            }
        }
    }
}

/// All that a section's rows come from (`App::rows_for`): while it is the same, so are they.
#[derive(PartialEq)]
struct ListOf<'a> {
    section: Cow<'a, str>,
    /// Show Similar Files' answer, listed in place of the section.
    similar: Option<Cow<'a, [PathBuf]>>,
    /// How often the folders read were forgotten (`refresh_folders`).
    scans: u64,
    places: Cow<'a, [String]>,
    samples: Cow<'a, [PathBuf]>,
    sample_dir: Option<Cow<'a, Path>>,
    set: Option<Cow<'a, Path>>,
    favorites: Cow<'a, [String]>,
    /// Favorites: which of them are files that are there (`KeptLists::there`).
    there: Cow<'a, [bool]>,
    user_tags: Cow<'a, BTreeMap<String, Vec<String>>>,
    show_ext: bool,
    clips: usize,
    plugins: Vec<crate::plugins::PluginEntry>,
    scanning: bool,
    tuning: (Cow<'a, str>, Cow<'a, [f32]>),
}

impl ListOf<'_> {
    fn kept(self) -> ListOf<'static> {
        fn own<T: ToOwned + ?Sized + 'static>(c: Cow<T>) -> Cow<'static, T> {
            Cow::Owned(c.into_owned())
        }
        ListOf {
            section: own(self.section),
            similar: self.similar.map(own),
            scans: self.scans,
            places: own(self.places),
            samples: own(self.samples),
            sample_dir: self.sample_dir.map(own),
            set: self.set.map(own),
            favorites: own(self.favorites),
            there: own(self.there),
            user_tags: own(self.user_tags),
            show_ext: self.show_ext,
            clips: self.clips,
            plugins: self.plugins,
            scanning: self.scanning,
            tuning: (own(self.tuning.0), own(self.tuning.1)),
        }
    }
}

/// A section's rows, what is said under them, and its filter groups with their tags, in the order the
/// rows first have them.
struct Listed {
    rows: Arc<Vec<Row>>,
    note: Option<&'static str>,
    groups: Vec<(&'static str, Vec<String>)>,
}

/// The rows the picked tags leave, and whether any has a size and any is in a folder or a device.
struct Tagged {
    rows: Arc<Vec<Row>>,
    sized: bool,
    folders: bool,
}

/// The rows the search leaves, in the order they are shown, with their ranks for the Rank column.
struct Shown {
    rows: Arc<Vec<Row>>,
    order: Vec<(usize, bool, bool)>,
    ranks: HashMap<String, usize>,
}

/// What the tags picked are judged by: the list (`Kept::made`), the groups shown and the picks.
type Picks = (u64, Vec<&'static str>, Option<HashSet<String>>);

/// The browser's lists as they were last worked out (#1851).
#[derive(Default)]
pub struct KeptLists {
    listed: Kept<ListOf<'static>, Listed>,
    live: Kept<Picks, HashMap<&'static str, HashSet<String>>>,
    tagged: Kept<Picks, Tagged>,
    /// (from: the tagged rows, the search, Z to A, with ranks)
    shown: Kept<(u64, String, bool, bool), Shown>,
    /// Rows drawn in the last frame.
    drawn: usize,
    /// Which of the favorites are files that are there, and when that is looked at next.
    there: Vec<bool>,
    look_at: f64,
}

/// The rows a search for `filter` leaves (a matching preset shows on its own when its device doesn't
/// match); "#word" searches the tags instead of the names.
fn found(rows: &Arc<Vec<Row>>, filter: &str) -> Arc<Vec<Row>> {
    let filter = filter.to_lowercase();
    let keep = |pass: &dyn Fn(&Row) -> bool| Arc::new(rows.iter().filter(|r| pass(r)).cloned().collect::<Vec<_>>());
    if let Some(tag) = filter.strip_prefix('#') {
        let tag = tag.trim();
        if tag.is_empty() { rows.clone() } else { keep(&|r| r.tags.iter().any(|(_, t)| t.to_lowercase().contains(tag))) }
    } else if filter.is_empty() {
        rows.clone()
    } else {
        keep(&|r| r.name.to_lowercase().contains(&filter) || r.group.as_ref().is_some_and(|g| g.to_lowercase().contains(&filter)))
    }
}

impl App {
    /// While Favorites is open, looks every few seconds whether its files are still there: one deleted
    /// stayed in the list until a section was opened again (#1905). Less often where looking is slow (a
    /// drive over the network).
    fn look_at_favorites(&mut self, ctx: &egui::Context) {
        let (kept, now) = (&mut self.browser_kept, ctx.input(|i| i.time));
        if self.browser_cat != "Favorites" {
            kept.look_at = 0.0;
            return;
        }
        if now >= kept.look_at {
            let t0 = std::time::Instant::now();
            kept.there = self.prefs.favorites.iter().map(|k| k.strip_prefix("file:").is_some_and(|p| Path::new(p).is_file())).collect();
            kept.look_at = now + (t0.elapsed().as_secs_f64() * 100.0).max(2.0);
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((kept.look_at - now).max(0.1)));
    }

    /// The open section's rows - or what Show Similar Files found - worked out again only when what they
    /// come from is another (#1851).
    fn listed_now(&mut self) -> Arc<Listed> {
        let mut kept = std::mem::take(&mut self.browser_kept.listed);
        let section = self.browser_cat.as_str();
        let of = ListOf {
            section: section.into(),
            similar: self.browser_similar.is_some().then(|| self.browser_similar_found.as_slice().into()),
            scans: SCANS.with(|s| s.get()),
            places: self.prefs.places.as_slice().into(),
            samples: self.sample_files.as_slice().into(),
            sample_dir: self.sample_dir.as_deref().map(Cow::from),
            set: self.path.as_deref().map(Cow::from),
            favorites: self.prefs.favorites.as_slice().into(),
            there: self.browser_kept.there.as_slice().into(),
            user_tags: Cow::Borrowed(&self.prefs.user_tags),
            show_ext: self.prefs.show_ext,
            clips: self.lib_clips.len(),
            plugins: if matches!(section, "Plug-Ins" | "Favorites") { crate::plugins::list() } else { vec![] },
            scanning: crate::plugins::first_scan_running(),
            tuning: (self.song.tuning.as_str().into(), self.song.tuning_cents.as_slice().into()),
        };
        // (nothing copied while it is the same: thousands of paths)
        let listed = match &kept.now {
            Some((k, v)) if *k == of => v.clone(),
            _ => kept.get(of.kept(), |of| {
                let (rows, note) = match &of.similar {
                    Some(files) => (files.iter().map(|p| row(None, p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), BrowserItem::Sample(p.clone()), &[])).collect(), None),
                    None => self.rows_for(&of.section),
                };
                let mut groups: Vec<(&'static str, Vec<String>)> = vec![];
                for (s, _) in rows.iter().flat_map(|r| &r.tags) {
                    if !groups.iter().any(|g| g.0 == *s) {
                        groups.push((s, group_tags(&rows, s)));
                    }
                }
                Listed { rows: Arc::new(rows), note, groups }
            }),
        };
        self.browser_kept.listed = kept;
        listed
    }

    /// Whether row `r` is the selected one: by name, and by its identity when that is known.
    fn is_browser_sel(&self, r: &Row) -> bool {
        self.browser_sel.as_deref() == Some(r.name.as_str()) && self.browser_sel_key.as_ref().is_none_or(|k| *k == row_key(r))
    }

    /// Selects row `r` in the browser list.
    fn select_browser_row(&mut self, r: &Row) {
        self.browser_sel = Some(r.name.clone());
        self.browser_sel_key = Some(row_key(r));
    }
}

/// A favorite's identity: a file by its path, a plug-in by its id, a built-in device by its kind
/// or its preset's name, anything else by its type and name. (Favorites were kept by name: every
/// row of that name was marked, and only rows also in 'All' were listed - #683.)
fn fav_key(r: &Row) -> String {
    // (every kind of item by what it is, no catch-all: a template track and a library clip of
    // the same name shared a key, and tunings and template tracks were never listed - #861)
    let Some(item) = &r.item else { return legacy_key(r) };
    match item {
        BrowserItem::Plugin { id, .. } => format!("plugin:{id}"),
        BrowserItem::Instrument(i) => format!("instrument:{}", INSTRUMENT_PRESETS.get(*i).map_or("", |p| p.0)),
        BrowserItem::Drum(i) => format!("drum:{}", DRUM_PRESETS.get(*i).map_or("", |p| p.0)),
        BrowserItem::Effect(k) => format!("effect:{k}"),
        BrowserItem::EffectPreset(i) => EFFECT_PRESETS.get(*i).map_or_else(|| legacy_key(r), |p| format!("effect_preset:{}/{}", p.1, p.0)),
        BrowserItem::Clip(_) => format!("clip:{}", r.name),
        BrowserItem::Groove(i) => GROOVES.get(*i).map_or_else(|| legacy_key(r), |g| format!("groove:{}", g.0)),
        BrowserItem::Template(i) => format!("template:{}", TEMPLATES.get(*i).copied().unwrap_or(r.name.as_str())),
        BrowserItem::TemplateTrack(t, _) => format!("template_track:{}/{}", TEMPLATES.get(*t).copied().unwrap_or(""), r.name),
        BrowserItem::Tuning(i) => TUNINGS.get(*i).map_or_else(|| legacy_key(r), |t| format!("tuning:{}", t.0)),
        BrowserItem::Sample(_) | BrowserItem::UserGroove(_) | BrowserItem::TuningFile(_) | BrowserItem::Kit(_) | BrowserItem::SetFile(_) | BrowserItem::DevicePreset(_) => {
            item_file(item).map_or_else(|| legacy_key(r), |f| format!("file:{}", f.display()))
        }
    }
}

/// The key a favorite had before every kind of item had its own (its kind of icon and its name):
/// still the key of a row with no item.
fn legacy_key(r: &Row) -> String {
    format!("{}:{}", icon_kind(r.icon), r.name)
}

/// The starts of the keys `fav_key` gives (a favorite kept otherwise is an older one, to be
/// brought up to date once: `App::migrate_favorites`).
const FAV_KEYS: [&str; 11] = ["plugin:", "instrument:", "drum:", "effect:", "effect_preset:", "clip:", "groove:", "template:", "template_track:", "tuning:", "file:"];

/// The lists Favorites gathers from, the ones that name an item best first ('All' shows a drum
/// kit by its device): then every list of the library but Samples - a sample file is found by
/// its path, and listing every sample (each file's size read) every frame would cost.
fn fav_sources() -> impl Iterator<Item = &'static str> {
    ["Drums", "Sounds", "Instruments", "Plug-Ins"].into_iter().chain(LIBRARY.into_iter().filter(|l| *l != "Samples"))
}

/// Each main tag's finer tags ("Bass › Synth Bass" under "Bass"), in the order given: grouped
/// once. A search of every finer tag for each main tag built a string per pair, every frame the
/// tag panel showed (#696).
fn kids_by_main(tags: &[String], subs: &[String], sep: &str) -> Vec<Vec<String>> {
    let mut by: std::collections::HashMap<&str, Vec<String>> = std::collections::HashMap::new();
    for s in subs {
        if let Some((main, _)) = s.split_once(sep) {
            by.entry(main).or_default().push(s.clone());
        }
    }
    tags.iter().map(|t| by.get(t.as_str()).cloned().unwrap_or_default()).collect()
}

/// The keys row `r`'s own tags can be kept under: what it is (`fav_key`), which Add... uses, then
/// the names older ones are kept under - the name shown and, for a sample, its file's name, each
/// with the extension and without it (#625, #686). By name a tag was lost, or showed on another
/// file, once two samples had the same one (#1296).
fn tag_keys(r: &Row) -> Vec<String> {
    let mut keys = vec![fav_key(r), r.name.clone()];
    if let Some(BrowserItem::Sample(p)) = &r.item {
        let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let file = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        for name in [r.name.clone(), file] {
            let stem = name.strip_suffix(&ext).unwrap_or(&name).to_string();
            keys.extend([format!("{stem}{ext}"), stem]);
        }
    }
    let mut seen = HashSet::new();
    keys.retain(|k| seen.insert(k.clone()));
    keys
}

/// A row for a favorite file (a sample, a kit, a Set, a preset, a groove or a tuning, wherever it
/// lies), by its extension; None for a file AbleCraft doesn't list.
fn file_row(p: &std::path::Path) -> Option<Row> {
    let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut r = row(None, name, file_item(p)?, &[]);
    if matches!(r.item, Some(BrowserItem::Sample(_))) {
        r.size = Some(file_size(p));
    }
    r.file = Some(p.to_string_lossy().to_string());
    Some(r)
}

/// What a file is in the browser, by its extension: the one place that says so, for Favorites,
/// the User Library and the folders the person added (a preset, a groove, a tuning or a Set there
/// was taken for a sample - #1178). `None` for a file the browser doesn't know.
fn file_item(p: &std::path::Path) -> Option<BrowserItem> {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let pb = p.to_path_buf();
    Some(match ext.as_str() {
        "ackit" | "adg" | "adv" | "sfz" | "sf2" => BrowserItem::Kit(pb),
        "ablecraft" | "als" => BrowserItem::SetFile(pb),
        e if e == crate::library::PRESET_EXT => BrowserItem::DevicePreset(pb),
        e if e == crate::library::GROOVE_EXT => BrowserItem::UserGroove(pb),
        e if e == crate::library::SCALA_EXT => BrowserItem::TuningFile(pb),
        e if crate::model::is_audio_ext(e) => BrowserItem::Sample(pb),
        _ => return None,
    })
}

/// The rows of the files in `dir` that the browser knows (`folder_items`), each under its
/// sub-folder's path within `root` (`top` for the files right in it).
fn folder_rows(dir: &std::path::Path, root: &std::path::Path, top: Option<&str>) -> Vec<Row> {
    let mut rows = vec![];
    for it in folder_items(dir) {
        let Some(item) = file_item(&it.path) else { continue };
        let sub = it.path.parent().and_then(|p| p.strip_prefix(root).ok()).map(|p| p.to_string_lossy().replace('\\', "/")).filter(|g| !g.is_empty());
        let sized = matches!(item, BrowserItem::Sample(_) | BrowserItem::DevicePreset(_) | BrowserItem::TuningFile(_));
        let mut r = row(sub.as_deref().or(top), it.name.clone(), item, &[]);
        if sized {
            r.size = Some(file_size(&it.path));
        }
        rows.push(r);
    }
    rows
}

fn row(group: Option<&str>, name: impl Into<String>, item: BrowserItem, tags: &[(&'static str, &str)]) -> Row {
    let icon = match &item {
        BrowserItem::Instrument(_) | BrowserItem::Drum(_) | BrowserItem::EffectPreset(_) | BrowserItem::DevicePreset(_) => RowIcon::Preset,
        BrowserItem::Effect(k) if crate::fx::is_midi_fx(k) => RowIcon::MidiEffect,
        BrowserItem::Effect(_) => RowIcon::AudioEffect,
        BrowserItem::Sample(_) => RowIcon::Sample,
        BrowserItem::Clip(_) => RowIcon::Clip,
        BrowserItem::Groove(_) | BrowserItem::UserGroove(_) => RowIcon::Groove,
        BrowserItem::Template(_) | BrowserItem::SetFile(_) => RowIcon::Set,
        BrowserItem::TemplateTrack(..) => RowIcon::Clip,
        BrowserItem::Tuning(_) | BrowserItem::TuningFile(_) => RowIcon::Tuning,
        BrowserItem::Kit(p) if crate::library::is_sfz(p) => RowIcon::Preset,
        BrowserItem::Kit(_) => RowIcon::Kit,
        BrowserItem::Plugin { .. } => RowIcon::Plugin,
    };
    Row {
        group: group.map(|g| g.to_string()),
        parent: None,
        name: name.into(),
        item: Some(item),
        tags: tags.iter().map(|(s, t)| (*s, t.to_string())).collect(),
        icon,
        size: None,
        about: None,
        file: None,
    }
}

/// The list order: (row index, shown inside its device, has presets inside). Devices and other
/// top rows sort A to Z (Z to A when `desc`) by folder then name; a device's presets follow it.
/// A preset whose device is not in the list (filtered out) is shown on its own.
fn display_order(rows: &[Row], desc: bool) -> Vec<(usize, bool, bool)> {
    let top_names: std::collections::HashSet<&str> = rows.iter().filter(|r| r.parent.is_none()).map(|r| r.name.as_str()).collect();
    let nested = |r: &Row| r.parent.as_deref().is_some_and(|p| top_names.contains(p));
    let mut tops: Vec<usize> = (0..rows.len()).filter(|&i| !nested(&rows[i])).collect();
    // (the sort keys made once a row, and each parent's children found in one pass: the list
    // is ordered every frame, and a folder of 20,000 files was a scan of every row per row)
    let mut keys: Vec<Option<(Option<String>, String)>> = vec![None; rows.len()];
    for &i in &tops {
        keys[i] = Some((rows[i].group.clone(), rows[i].name.to_lowercase()));
    }
    tops.sort_by(|a, b| {
        let o = keys[*a].cmp(&keys[*b]);
        if desc { o.reverse() } else { o }
    });
    let mut children: std::collections::HashMap<&str, Vec<usize>> = std::collections::HashMap::new();
    for (j, r) in rows.iter().enumerate() {
        if nested(r)
            && let Some(p) = r.parent.as_deref() {
                children.entry(p).or_default().push(j);
            }
    }
    let mut out = vec![];
    for t in tops {
        let mut kids: Vec<usize> = if rows[t].parent.is_none() { children.remove(rows[t].name.as_str()).unwrap_or_default() } else { vec![] };
        kids.sort_by_cached_key(|&j| rows[j].name.to_lowercase());
        out.push((t, false, !kids.is_empty()));
        out.extend(kids.into_iter().map(|j| (j, true, false)));
    }
    out
}

/// The Type column's word for a row.
fn icon_kind(i: RowIcon) -> &'static str {
    match i {
        RowIcon::Instrument | RowIcon::AudioEffect | RowIcon::MidiEffect | RowIcon::Plugin => "Device",
        RowIcon::Preset => "Preset",
        RowIcon::Clip => "Clip",
        RowIcon::Sample => "Sample",
        RowIcon::Groove => "Groove",
        RowIcon::Set => "Set",
        RowIcon::Kit => "Kit",
        RowIcon::Tuning => "Tuning",
    }
}

/// An open/close arrow in the list at `c`, lit with a round backing while the pointer is on it
/// (the person's ask: the arrows had no hover look of their own, only the row did).
fn disclosure_hover(ui: &egui::Ui, p: &egui::Painter, c: egui::Pos2, open: bool, col: Color32) {
    let spot = Rect::from_center_size(c, vec2(16.0, 16.0));
    let hot = ui.input(|i| i.pointer.hover_pos()).is_some_and(|pp| spot.contains(pp));
    if hot {
        p.circle_filled(c, 7.5, crate::theme::g(86));
    }
    disclosure(p, c, open, if hot { crate::theme::g(240) } else { col });
}

/// The empty search field's text, with its keys: "Search (Ctrl + F)", on a Mac "Search (⌘F)" (#1904).
fn search_text() -> String {
    format!("Search ({})", crate::commands::keys("view.search_browser").replace('+', " + "))
}

/// The open/closed triangle in front of a folder or device, in `col` (grey; on a selected row
/// the same colour as its text, so it reads on the highlight).
fn disclosure(p: &egui::Painter, c: egui::Pos2, open: bool, col: Color32) {
    let tri = if open {
        vec![pos2(c.x - 4.0, c.y - 2.5), pos2(c.x + 4.0, c.y - 2.5), pos2(c.x, c.y + 3.0)]
    } else {
        vec![pos2(c.x - 2.5, c.y - 4.0), pos2(c.x + 3.0, c.y), pos2(c.x - 2.5, c.y + 4.0)]
    };
    p.add(Shape::convex_polygon(tri, col, Stroke::NONE));
}

// a folder's samples, kits and presets, scanned once per folder (several lists are made from it),
// and sample files' sizes; both forgotten when a section is opened from the sidebar
thread_local! {
    static FOLDER_CACHE: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, (Vec<crate::library::LibItem>, bool)>> = Default::default();
    static SIZES: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, u64>> = Default::default();
    static DATES: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, Option<std::time::SystemTime>>> = Default::default();
    /// How often they were forgotten: the lists made from them go with them.
    static SCANS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static WAVS: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, Vec<std::path::PathBuf>>> = Default::default();
}

/// The WAV files in a folder (three levels down, at most `limit`), listed once (the list is
/// built every frame; forgotten when a section is opened).
fn wav_files_cached(dir: &std::path::Path, limit: usize) -> Vec<std::path::PathBuf> {
    WAVS.with(|m| m.borrow_mut().entry(dir.to_path_buf()).or_insert_with(|| wav_files_in(dir, limit)).clone())
}

/// A file's last change, asked of the disk once (the list is drawn every frame; forgotten with
/// the sizes when a section is opened).
fn file_date(p: &std::path::Path) -> Option<std::time::SystemTime> {
    DATES.with(|m| *m.borrow_mut().entry(p.to_path_buf()).or_insert_with(|| std::fs::metadata(p).and_then(|m| m.modified()).ok()))
}

fn folder_items(dir: &std::path::Path) -> Vec<crate::library::LibItem> {
    FOLDER_CACHE.with(|c| c.borrow_mut().entry(dir.to_path_buf()).or_insert_with(|| crate::library::scan_up_to(dir, crate::library::SCAN_MOST)).0.clone())
}

/// What the browser says under a list with more files than it shows (#1778).
pub(crate) const LISTED_IN_PART: &str = "This folder is too big to list whole: only its first 4,000 files are shown. Add the folders inside it with File > Add Folder to Browser to see the others.";

// How often `told_apart` looked for a row's folder on this thread.
#[cfg(test)]
thread_local!(static PLACED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

/// A sample's name as it reads without Show File Extensions.
fn without_ext(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

/// The place of file `p` among files that differ only in their extension: its folder, and its name
/// without that.
fn kin(p: &std::path::Path) -> (Option<&std::path::Path>, String) {
    (p.parent(), p.file_name().map(|n| without_ext(&n.to_string_lossy()).to_lowercase()).unwrap_or_default())
}

/// How many of `files` have each `kin`.
fn kin_of<'a>(files: impl Iterator<Item = &'a std::path::Path>) -> HashMap<(Option<&'a std::path::Path>, String), usize> {
    let mut n = HashMap::new();
    files.for_each(|f| *n.entry(kin(f)).or_default() += 1);
    n
}

/// Whether `folder_items` left files of `dir` out.
fn listed_in_part(dir: &std::path::Path) -> bool {
    folder_items(dir);
    FOLDER_CACHE.with(|c| c.borrow().get(dir).is_some_and(|f| f.1))
}

/// The open-folder keys for a list row's folder path in section `cat`: one for every level
/// ("Core Library", "Core Library/Drums"...), since a folder shows only below open ones.
fn folder_levels(cat: &str, group: &str) -> Vec<String> {
    let parts: Vec<&str> = group.split('/').collect();
    (0..parts.len()).map(|d| format!("{cat}/{}", parts[..=d].join("/"))).collect()
}

/// Show Similar Files compares the chosen sample with at most this many others.
const SIMILAR_MAX: usize = 5_000;

/// Forgets the scanned folders and file sizes, so a file just saved (a preset, a kit) or
/// copied in from outside shows up.
pub fn refresh_folders() {
    FOLDER_CACHE.with(|c| c.borrow_mut().clear());
    SIZES.with(|c| c.borrow_mut().clear());
    DATES.with(|c| c.borrow_mut().clear());
    WAVS.with(|c| c.borrow_mut().clear());
    SCANS.with(|s| s.set(s.get() + 1));
    crate::library::forget_user_grooves();
}

/// Sizes of sample files, read once (the list is rebuilt every frame).
fn file_size(p: &std::path::Path) -> String {
    let n = SIZES.with(|m| *m.borrow_mut().entry(p.to_path_buf()).or_insert_with(|| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)));
    if n >= 1 << 20 { format!("{:.1} MB", n as f64 / (1u64 << 20) as f64) } else { format!("{} KB", n.div_ceil(1024)) }
}

/// Draws a list-row icon in the Craft apps' line style.
fn row_icon(p: &egui::Painter, icon: RowIcon, r: Rect, col: Color32) {
    let d = match icon {
        RowIcon::Instrument => &crate::icons::PIANO,
        RowIcon::AudioEffect => &crate::icons::BARS,
        RowIcon::MidiEffect => &crate::icons::SLIDERS,
        RowIcon::Plugin => &crate::icons::PLUG,
        RowIcon::Preset => &crate::icons::PRESET,
        RowIcon::Clip => &crate::icons::CLIP,
        RowIcon::Sample => &crate::icons::SAMPLE,
        RowIcon::Groove => &crate::icons::GROOVE,
        RowIcon::Set => &crate::icons::SET,
        RowIcon::Kit => &crate::icons::KIT,
        RowIcon::Tuning => &crate::icons::TUNING,
    };
    crate::icons::draw(p, Rect::from_center_size(r.center(), egui::Vec2::splat(r.height().min(r.width()))), d, col);
}

/// A sidebar entry's line icon (sections, places and folders).
fn side_icon(p: &egui::Painter, name: &str, r: Rect, col: Color32) {
    crate::icons::draw(p, Rect::from_center_size(r.center(), egui::Vec2::splat(r.height().max(14.0))), crate::icons::for_place(name), col);
}

fn wav_files_in(dir: &std::path::Path, limit: usize) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    // (folders read through craft-browse: src/places.rs)
    fn walk(d: &std::path::Path, depth: u32, out: &mut Vec<std::path::PathBuf>, limit: usize) {
        for e in crate::places::entries(d) {
            if out.len() >= limit {
                return;
            }
            if e.folder {
                if depth < 2 {
                    walk(&e.path, depth + 1, out, limit);
                }
            } else if e.path.extension().map(|x| crate::model::is_audio_ext(x.to_string_lossy().to_lowercase().as_str())).unwrap_or(false) {
                out.push(e.path);
            }
        }
    }
    walk(dir, 0, &mut out, limit);
    out
}

impl App {
    /// Takes `folder` off the browser's Places. Its files don't stay listed: another section opens when
    /// it was the open one (#1845).
    pub(crate) fn remove_place(&mut self, folder: &str) {
        self.prefs.places.retain(|x| x != folder);
        self.prefs.save();
        let loc = format!("folder:{folder}");
        // (Back and Forward don't lead there either, and a section that now follows itself is there once:
        // a press of Back did nothing - #1891)
        let (was, at) = (std::mem::take(&mut self.browser_hist), self.browser_hist_i);
        self.browser_hist_i = 0;
        for (k, l) in was.into_iter().enumerate() {
            if l != loc && self.browser_hist.last() != Some(&l) {
                self.browser_hist.push(l);
            }
            if k <= at {
                self.browser_hist_i = self.browser_hist.len().saturating_sub(1);
            }
        }
        if self.browser_cat == loc {
            self.browser_go("Samples");
        }
    }

    /// Opens a browser section and records it in the back/forward history.
    pub fn browser_go(&mut self, loc: &str) {
        self.browser_similar = None;
        self.browser_similar_job = None;
        // (opening a section - or clicking the open one again - reads its folders afresh, so
        // files copied in from outside show up)
        refresh_folders();
        if self.browser_cat == loc {
            return;
        }
        self.browser_hist.truncate(self.browser_hist_i + 1);
        if self.browser_hist.last().is_none_or(|l| l != loc) {
            self.browser_hist.push(loc.to_string());
        }
        self.browser_hist_i = self.browser_hist.len() - 1;
        self.browser_cat = loc.to_string();
        self.browser_tags.clear();
    }

    pub fn browser_back(&mut self, dir: i32) {
        let ni = self.browser_hist_i as i32 + dir;
        if ni >= 0 && (ni as usize) < self.browser_hist.len() {
            self.browser_hist_i = ni as usize;
            self.browser_cat = self.browser_hist[self.browser_hist_i].clone();
            self.browser_tags.clear();
            // (as browser_go does: no Show Similar Files left over the section, its folders read afresh - #534)
            self.browser_similar = None;
            self.browser_similar_job = None;
            refresh_folders();
        }
    }

    /// Plays a browser item in the preview (samples as they are; presets and kits through their
    /// own instrument) and keeps its audio for the waveform in the preview strip.
    pub fn preview_item(&mut self, name: &str, item: &BrowserItem) {
        let data = match item {
            BrowserItem::Sample(p) => match load_audio(&p.to_string_lossy()) {
                Ok(d) => Some(d),
                Err(e) => {
                    self.status = e;
                    None
                }
            },
            BrowserItem::Instrument(_) | BrowserItem::Drum(_) | BrowserItem::Kit(_) => self.render_preview(item),
            _ => None,
        };
        if let Some(d) = data {
            self.engine.lock().preview = Some((d.clone(), 0.0));
            self.browser_wave = Some((name.to_string(), d));
        }
    }

    /// Renders a short preview of an instrument preset or a kit, offline: one plain note/hit when
    /// Raw is on, otherwise a one-bar phrase at the Set's tempo.
    fn render_preview(&mut self, item: &BrowserItem) -> Option<std::sync::Arc<AudioData>> {
        let sr = self.engine.lock().sr.max(8000.0);
        type Preview<'a> = (&'a str, &'a [(&'a str, f32)], Vec<Option<AudioRef>>);
        let (kind, params, pads): Preview = match item {
            BrowserItem::Instrument(i) => (INSTRUMENT_PRESETS.get(*i)?.1, INSTRUMENT_PRESETS.get(*i)?.2, vec![]),
            BrowserItem::Drum(i) => (DRUM_PRESETS.get(*i)?.1, DRUM_PRESETS.get(*i)?.2, vec![]),
            // (a sampled instrument has no quick preview)
            BrowserItem::Kit(p) if crate::library::is_sfz(p) => return None,
            BrowserItem::Kit(p) => match crate::library::load_kit(p) {
                Ok(kit) => ("drum_kit", &[], kit.pads),
                Err(e) => {
                    self.status = e;
                    return None;
                }
            },
            _ => return None,
        };
        if kind == "sampler" {
            return None;
        }
        let mut plug = crate::fx::create(kind)?;
        plug.prepare(sr, 512, 2);
        for (id, v) in params {
            plug.set_param(id, *v);
        }
        for (i, p) in pads.iter().enumerate() {
            let src = p.as_ref().and_then(|a| a.data.clone()).map(|a| a.sample.clone() as std::sync::Arc<dyn soundcraft_dsp::SampleSource>);
            plug.set_param("target_pad", i as f32);
            plug.set_sample(src);
        }
        let drums = kind == "drum_kit" || kind == "drum_synth";
        let beat = 60.0 / self.song.tempo.max(20.0);
        // (time in beats, note, length in beats)
        let notes: Vec<(f64, u8, f64)> = if self.browser_raw {
            vec![(0.0, if drums { 36 } else { 60 }, 1.5)]
        } else if drums {
            let mut v = vec![];
            for k in 0..8 {
                let t = k as f64 * 0.5;
                v.push((t, 42, 0.25));
                if k % 4 == 0 {
                    v.push((t, 36, 0.25));
                }
                if k % 4 == 2 {
                    v.push((t, 38, 0.25));
                }
            }
            v.push((3.5, 46, 0.5));
            v
        } else {
            vec![(0.0, 48, 0.9), (1.0, 55, 0.9), (2.0, 60, 0.9), (3.0, 64, 0.9), (0.0, 36, 3.8)]
        };
        let len_beats = if self.browser_raw { 2.0 } else { 4.0 } + 1.0;
        let total = (len_beats * beat * sr as f64) as usize;
        let mut l = Vec::with_capacity(total);
        let mut r = Vec::with_capacity(total);
        let mut io = vec![vec![0.0f32; 512]; 2];
        let mut at = 0usize;
        while at < total {
            let n = 512.min(total - at);
            let (t0, t1) = (at as f64 / sr as f64 / beat, (at + n) as f64 / sr as f64 / beat);
            for (t, note, len) in &notes {
                for (when, on) in [(*t, true), (*t + *len, false)] {
                    if when >= t0 && when < t1 {
                        let off = (((when - t0) * beat * sr as f64) as usize).min(n - 1);
                        if on {
                            plug.note_on(off, *note, 110);
                        } else {
                            plug.note_off(off, *note);
                        }
                    }
                }
            }
            for c in io.iter_mut() {
                c[..n].fill(0.0);
            }
            plug.process(&mut io, n);
            l.extend_from_slice(&io[0][..n]);
            r.extend_from_slice(&io[1][..n]);
            at += n;
        }
        Some(std::sync::Arc::new(AudioData::new(sr, vec![l, r])))
    }

    /// The Core Library plus every folder the person added to Places.
    /// (Each file once: one in two of the folders, or in one inside another, came twice, and the
    /// arrow keys stuck on it - #1835.)
    fn all_lib_items(&self) -> Vec<crate::library::LibItem> {
        let mut v: Vec<crate::library::LibItem> = crate::library::core_index().to_vec();
        for f in &self.prefs.places {
            v.extend(folder_items(std::path::Path::new(f)));
        }
        let mut seen: HashSet<std::path::PathBuf> = HashSet::new();
        v.retain(|it| seen.insert(it.path.clone()));
        v
    }

    /// For tests: how many rows `loc` lists, and what is said under them.
    #[cfg(test)]
    pub(crate) fn listed(&self, loc: &str) -> (usize, Option<&'static str>) {
        let (rows, note) = self.rows_for(loc);
        (rows.len(), note)
    }

    /// Whether one of the folders the person added is too big to be listed whole.
    fn places_listed_in_part(&self) -> bool {
        self.prefs.places.iter().any(|f| listed_in_part(std::path::Path::new(f)))
    }

    /// What to call each of `items` in a list of them all: its name, or, where another has the same one,
    /// its path in the added folder it is in (with that folder's name) - two rows named Kick said nothing
    /// of which is which (#1839). Where that is another's too, with the folders above it, as many as it
    /// takes. `beside`: the other rows of the list, as they are shown.
    fn told_apart(&self, items: &[&crate::library::LibItem], beside: &[String]) -> Vec<String> {
        // (as they read in the list: without Show File Extensions Snare.wav and Snare.aif are both Snare - #1892)
        let reads = |name: &str| if self.prefs.show_ext { name } else { without_ext(name) }.to_lowercase();
        let mut named: HashMap<String, usize> = HashMap::new();
        let others = beside.iter().filter_map(|n| std::path::Path::new(n).file_name()).map(|n| reads(&n.to_string_lossy()));
        for n in items.iter().map(|it| reads(&it.name)).chain(others) {
            *named.entry(n).or_default() += 1;
        }
        // (the outermost of the folders each is in, and how many folders of its path are shown: none of
        // them, that one, or more above it - past the last, the whole path)
        let mut places: Vec<(&std::path::Path, usize)> = self.prefs.places.iter().map(|p| (std::path::Path::new(p), std::path::Path::new(p).ancestors().count())).collect();
        places.sort_by_key(|p| p.1);
        let mut names: Vec<String> = items.iter().map(|it| it.name.clone()).collect();
        let mut up = vec![0; items.len()];
        // (two kinds of one name in one folder keep their extensions - `name_rows` - and need no folder for
        // each other: none tells them apart, and each was given its whole path, alike still - #1892)
        let more = |it: &crate::library::LibItem| !self.prefs.show_ext && named[&reads(&it.name)] > 1;
        let kins = kin_of(items.iter().filter(|it| more(it)).map(|it| it.path.as_path()));
        let kin_n: Vec<usize> = items.iter().map(|it| if more(it) { kins[&kin(&it.path)] } else { 1 }).collect();
        let shows = |k: usize, name: &str| if kin_n[k] > 1 { name.to_lowercase() } else { reads(name) };
        let mut uses: HashMap<String, usize> = HashMap::new();
        for n in names.iter().enumerate().map(|(k, n)| shows(k, n)).chain(beside.iter().map(|n| reads(n))) {
            *uses.entry(n).or_default() += 1;
        }
        // (the rows that need more, each with its folder found once; only their names are worked out again:
        // all of them for every folder added took six times as long - #1890)
        let place = |it: &crate::library::LibItem| {
            #[cfg(test)]
            PLACED.with(|n| n.set(n.get() + 1));
            places.iter().copied().find(|p| it.path.starts_with(p.0))
        };
        let mut todo: Vec<(usize, &std::path::Path, usize)> = items.iter().enumerate().filter(|(k, it)| named[&reads(&it.name)] > kin_n[*k]).filter_map(|(k, it)| place(it).map(|(p, deep)| (k, p, deep))).collect();
        while !todo.is_empty() {
            for &(k, p, _) in &todo {
                up[k] += 1;
                let it = items[k];
                let at = p.ancestors().nth(up[k]).filter(|a| !a.as_os_str().is_empty()).and_then(|a| it.path.strip_prefix(a).ok()).unwrap_or(&it.path);
                let name = at.with_file_name(&it.name).to_string_lossy().into_owned();
                let old = std::mem::replace(&mut names[k], name);
                *uses.entry(shows(k, &old)).or_default() -= 1;
                *uses.entry(shows(k, &names[k])).or_default() += 1;
            }
            todo.retain(|&(k, _, deep)| up[k] < deep && uses[&shows(k, &names[k])] > 1);
        }
        names
    }

    /// Instrument devices, each with its presets inside (shown when the device is opened).
    fn instrument_rows(&self, tags: bool) -> Vec<Row> {
        // the original's Instruments filters are only Sounds, Character and Devices; the
        // Devices tags are kinds of device (Drums, Sampling, Synthesizer › FM...)
        let sep = " \u{203A} ";
        let dev_tags = |group: &str| -> Vec<String> {
            let main = group.split(sep).next().unwrap_or(group).to_string();
            if main == group { vec![main] } else { vec![main, group.to_string()] }
        };
        let mut rows = vec![];
        let dev = |rows: &mut Vec<Row>, name: String, item: BrowserItem, group: &str| {
            let g = dev_tags(group);
            let t: Vec<(&'static str, &str)> = if tags { g.iter().map(|s| ("Devices", s.as_str())).collect() } else { vec![("Content", "Device")] };
            let mut r = row(None, name, item, &t);
            r.icon = RowIcon::Instrument;
            rows.push(r);
        };
        let child = |rows: &mut Vec<Row>, parent: &str, name: &str, item: BrowserItem, group: &str| {
            let sound = if group == "Drums" { "Drums" } else { sound_category(name) };
            // a finer tag (Bass › Synth Bass) feeds the second row of chips
            let sub = crate::model::sound_subcategory(name).map(|s| format!("{sound}{sep}{s}"));
            let g = dev_tags(group);
            let t: Vec<(&'static str, &str)> = if tags {
                let mut t = vec![("Sounds", sound), ("Character", preset_character(name))];
                t.extend(g.iter().map(|s| ("Devices", s.as_str())));
                if let Some(s) = sub.as_deref() {
                    t.push(("Sounds", s));
                }
                t
            } else {
                vec![("Content", "Preset")]
            };
            let mut r = row(None, name, item, &t);
            r.parent = Some(parent.to_string());
            rows.push(r);
        };
        let subtractive = format!("Synthesizer{sep}Subtractive");
        let synth = device_title("subtractive_synth");
        dev(&mut rows, synth.clone(), BrowserItem::Instrument(0), &subtractive);
        for (i, p) in INSTRUMENT_PRESETS.iter().enumerate().skip(1) {
            if p.1 == "subtractive_synth" {
                child(&mut rows, &synth, p.0, BrowserItem::Instrument(i), &subtractive);
            }
        }
        let kit = device_title("drum_synth");
        dev(&mut rows, kit.clone(), BrowserItem::Drum(0), "Drums");
        for (i, p) in DRUM_PRESETS.iter().enumerate() {
            child(&mut rows, &kit, p.0, BrowserItem::Drum(i), "Drums");
        }
        if let Some(i) = INSTRUMENT_PRESETS.iter().position(|p| p.1 == "sampler") {
            dev(&mut rows, "Sampler".into(), BrowserItem::Instrument(i), "Sampling");
            // sampled instruments (.sfz) from the Places folders, inside the Multi Sampler (they
            // load into one)
            let sep = " \u{203A} ";
            for it in self.all_lib_items().into_iter().filter(|i| i.category == crate::library::SFZ_CAT) {
                child(&mut rows, &device_title("multi_sampler"), &it.name, BrowserItem::Kit(it.path.clone()), &format!("Sampling{sep}Multisample"));
            }
        }
        // AbleCraft's own instruments: the device, then its presets inside it
        for &kind in crate::model::OWN_INSTRUMENT_KINDS {
            let group = match kind {
                "fm_synth" => format!("Synthesizer{sep}FM"),
                "wavetable_synth" => format!("Synthesizer{sep}Wavetable"),
                "epiano" | "mallet_synth" | "string_synth" => format!("Synthesizer{sep}Physical Model"),
                "grain_player" | "grain_cloud" | "grain_stream" | "grain_studio" => format!("Sampling{sep}Granular"),
                "drum_sampler" => format!("Drums{sep}Sampling"),
                "duo_synth" => format!("Synthesizer{sep}Hybrid"),
                "multi_sampler" => format!("Sampling{sep}Multisample"),
                "cycle_blend" => format!("Sampling{sep}Blend"),
                "ext_inst" => "External".to_string(),
                _ => "Drums".to_string(),
            };
            let title = device_title(kind);
            let mut ps = INSTRUMENT_PRESETS.iter().enumerate().filter(|(_, p)| p.1 == kind);
            let Some((init, _)) = ps.next() else { continue };
            dev(&mut rows, title.clone(), BrowserItem::Instrument(init), &group);
            for (i, p) in ps {
                child(&mut rows, &title, p.0, BrowserItem::Instrument(i), &group);
            }
        }
        // devices in name order, each followed by its presets
        rows.sort_by(|a, b| {
            let ka = a.parent.as_ref().unwrap_or(&a.name).to_lowercase();
            let kb = b.parent.as_ref().unwrap_or(&b.name).to_lowercase();
            ka.cmp(&kb).then(a.parent.is_some().cmp(&b.parent.is_some()))
        });
        rows
    }

    /// Audio and MIDI effect devices; audio effects carry their presets inside.
    fn effect_rows(&self, midi: bool, tags: bool) -> Vec<Row> {
        let own = ("Creator", "AbleCraft");
        let built = ("Format", "Built-in");
        let mut rows = vec![];
        if midi {
            for info in crate::fx::midi_effects() {
                // like the original, the MIDI effects filter by one Devices group of kinds
                let kind = match info.id {
                    "midi_arp" => "Sequencer",
                    "midi_echo" => "Delay",
                    "midi_chord" | "midi_random" => "Generative",
                    "midi_velocity" | "midi_strum" | "midi_humanize" => "Expression",
                    "midi_repeat" => "Sequencer",
                    "midi_chance" | "midi_bounce" => "Generative",
                    _ => "Utility",
                };
                let t: Vec<(&'static str, &str)> = if tags { vec![("Devices", kind)] } else { vec![("Content", "Device")] };
                rows.push(row(None, info.name, BrowserItem::Effect(info.id), &t));
            }
            return rows;
        }
        for info in crate::fx::effects() {
            let c = cat_name(info.category);
            let title = device_title(info.id);
            let t: Vec<(&'static str, &str)> = if tags { vec![("Devices", c), ("Function", "Audio Effect"), built, own] } else { vec![("Content", "Device")] };
            rows.push(row(None, title.clone(), BrowserItem::Effect(info.id), &t));
            for (i, p) in EFFECT_PRESETS.iter().enumerate() {
                if p.1 == info.id {
                    let t: Vec<(&'static str, &str)> = if tags { vec![("Devices", c), ("Function", "Audio Effect"), built, own] } else { vec![("Content", "Preset")] };
                    let mut r = row(None, p.0, BrowserItem::EffectPreset(i), &t);
                    r.parent = Some(title.clone());
                    rows.push(r);
                }
            }
        }
        rows
    }

    /// Whether row `r` is a favorite: by its identity (`fav_key`).
    fn is_fav(&self, r: &Row) -> bool {
        self.prefs.favorites.contains(&fav_key(r))
    }

    /// Favorites kept the older ways - by name, or by kind and name - each become the key of the
    /// first row they named, in the order Favorites gathers from (once, when AbleCraft starts:
    /// only when there are any). One that names no row stays as it is (#861).
    pub(crate) fn migrate_favorites(&mut self) {
        let old = |k: &String| !FAV_KEYS.iter().any(|p| k.starts_with(p));
        if !self.prefs.favorites.iter().chain(self.prefs.user_tags.keys()).any(old) {
            return;
        }
        let rows: Vec<Row> = fav_sources().chain(["Samples"]).flat_map(|loc| self.rows_for(loc).0).collect();
        // the person's tags, kept by name before: on every row that showed them. One of a file not
        // listed now stays, and is found by its name when it is
        for name in self.prefs.user_tags.keys().filter(|k| old(k)).cloned().collect::<Vec<_>>() {
            let on: BTreeSet<String> = rows.iter().filter(|r| r.item.is_some() && tag_keys(r)[1..].contains(&name)).map(fav_key).collect();
            if on.is_empty() {
                continue;
            }
            let tags = self.prefs.user_tags.remove(&name).unwrap_or_default();
            for key in on {
                let mine = self.prefs.user_tags.entry(key).or_default();
                mine.extend(tags.iter().filter(|t| !mine.contains(t)).cloned().collect::<Vec<_>>());
            }
        }
        let mut favs = std::mem::take(&mut self.prefs.favorites);
        for k in favs.iter_mut().filter(|k| old(k)) {
            if let Some(r) = rows.iter().find(|r| r.name == *k || legacy_key(r) == *k) {
                *k = fav_key(r);
            }
        }
        let mut seen = HashSet::new();
        favs.retain(|k| seen.insert(k.clone()));
        self.prefs.favorites = favs;
    }

    fn rows_for(&self, loc: &str) -> (Vec<Row>, Option<&'static str>) {
        let own = ("Creator", "AbleCraft");
        let mut rows = vec![];
        let mut note = None;
        match loc {
            "Sounds" => {
                // every named sound of every instrument (guitars, keys, mallets, basses, pads,
                // leads...); the plain devices and the drum devices are left to their sections
                for (i, p) in INSTRUMENT_PRESETS.iter().enumerate() {
                    let drum_device = p.1 == "drum_kit" || p.1 == "drum_synth" || ["kick", "snare", "hat", "clap", "tom", "cymbal"].iter().any(|k| p.1.starts_with(k));
                    if i == 0 || drum_device || p.0 == device_title(p.1) {
                        continue;
                    }
                    rows.push(row(None, p.0, BrowserItem::Instrument(i), &[("Sounds", sound_category(p.0)), ("Character", preset_character(p.0))]));
                }
            }
            "Drums" => {
                // the drum devices first (an empty sample kit and the drum synths), then sample
                // kits (.ackit), the synth kits, then single hits and loops by drum type. Kits
                // carry a finer "Drum Kit ›" tag for the second row of chips, like the original.
                let sep = " \u{203A} ";
                for (i, p) in INSTRUMENT_PRESETS.iter().enumerate() {
                    let device = p.1 == "drum_kit" || (p.1.ends_with("_synth") && ["kick", "snare", "hat", "clap", "tom", "cymbal"].iter().any(|k| p.1.starts_with(k)));
                    if device && p.0 == device_title(p.1) {
                        let mut r = row(None, p.0, BrowserItem::Instrument(i), &[own]);
                        r.icon = RowIcon::Instrument;
                        rows.push(r);
                    }
                }
                for it in self.all_lib_items().into_iter().filter(|i| i.is_kit && i.category != crate::library::SFZ_CAT) {
                    let lower = it.name.to_lowercase();
                    let sub = if lower.contains("808") || lower.contains("electro") || lower.contains("machine") { "Drum Machine Kit" } else { "Hybrid Kit" };
                    let fine = format!("Drum Kit{sep}{sub}");
                    rows.push(row(None, it.name.clone(), BrowserItem::Kit(it.path.clone()), &[("Drums", "Drum Kit"), ("Drums", &fine)]));
                }
                let synth_fine = format!("Drum Kit{sep}Synth Kit");
                for (i, p) in DRUM_PRESETS.iter().enumerate() {
                    rows.push(row(None, p.0, BrowserItem::Drum(i), &[("Drums", "Drum Kit"), ("Drums", &synth_fine), own]));
                }
                let all = self.all_lib_items();
                let hits: Vec<_> = all.iter().filter(|i| !i.is_kit && (crate::library::guess_category(&i.name.to_lowercase()).is_some() || i.is_loop)).collect();
                for (it, name) in hits.iter().zip(self.told_apart(&hits, &[])) {
                    let (ty, cat) = if it.is_loop { ("Loop", "Drum Loop".to_string()) } else { ("One Shot", it.category.clone()) };
                    let mut r = row(None, name, BrowserItem::Sample(it.path.clone()), &[("Type", ty), ("Drums", &cat)]);
                    r.size = Some(file_size(&it.path));
                    rows.push(r);
                }
                for (i, c) in self.lib_clips.iter().enumerate() {
                    if c.0.contains("Drum") {
                        rows.push(row(None, c.1.clone(), BrowserItem::Clip(i), &[("Clips", "Drum Clip"), ("Drums", "Drum Loop"), own]));
                    }
                }
                if self.places_listed_in_part() {
                    note = Some(LISTED_IN_PART);
                }
            }
            "Instruments" => {
                rows = self.instrument_rows(true);
                if self.places_listed_in_part() {
                    note = Some(LISTED_IN_PART);
                }
            }
            // (the modulators - LFO, Envelope Follower... - are listed with the effects too, under
            // Modulators, where people look for them; they have their own section as well)
            "Audio Effects" => {
                rows = self.effect_rows(false, true);
                rows.extend(modulator_rows());
            }
            "MIDI Effects" => {
                rows = self.effect_rows(true, true);
                rows.extend(modulator_rows());
            }
            "Modulators" => rows = modulator_rows(),
            "Script Devices" => note = Some("No script devices are installed."),
            "Plug-Ins" => {
                let list = crate::plugins::list();
                if list.is_empty() {
                    note = Some(if crate::plugins::hosting_disabled() {
                        "Plug-in hosting is switched off (ABLECRAFT_NO_PLUGIN_SCAN)."
                    } else if crate::plugins::first_scan_running() {
                        "Looking for CLAP and VST3 plug-ins... (the first time takes a while)"
                    } else {
                        "No CLAP or VST3 plug-ins were found. Options > Rescan Plug-Ins searches again."
                    });
                }
                // like the original (the person's picture): each plug-in sits in a folder named
                // after its maker
                // (two plug-ins with one name - a VST3 and a CLAP copy, or copies in two folders -
                // show what tells them apart, and the hover text says where each comes from)
                let labels = crate::plugins::plugin_labels(&list);
                for (p, label) in list.iter().zip(labels) {
                    let vendor = if p.vendor.is_empty() { "Unknown".to_string() } else { p.vendor.clone() };
                    let folder = vendor.replace('/', "-");
                    let mut r = row(Some(&folder), label, BrowserItem::Plugin { id: p.id.clone(), name: p.name.clone() }, &[("Content", "Device"), ("Format", p.format), ("Creator", vendor.as_str())]);
                    r.about = Some(crate::plugins::plugin_origin(p));
                    r.file = (!p.path.is_empty()).then(|| p.path.clone());
                    rows.push(r);
                }
            }
            "Clips" => {
                // one flat list, sorted by the Clips tags (drum or music clip) like the original
                for (i, c) in self.lib_clips.iter().enumerate() {
                    let kind = if c.0.contains("Drum") { "Drum Clip" } else { "Music Clip" };
                    let mut r = row(None, c.1.clone(), BrowserItem::Clip(i), &[("Content", "MIDI Clip"), ("Clips", kind)]);
                    clip_tags(&mut r, &c.2);
                    rows.push(r);
                }
            }
            "place:User Library" => {
                // the same folder layout as the original's user library; empty folders still show
                let root = crate::library::user_library_dir();
                // (its folders made once a run, not every frame)
                static MADE: std::sync::Once = std::sync::Once::new();
                MADE.call_once(crate::library::ensure_user_library);
                for folder in crate::library::USER_FOLDERS {
                    // (files in subfolders sit in nested groups: "Presets/Instruments")
                    let files = folder_rows(&root.join(folder), &root, Some(folder));
                    let any = !files.is_empty();
                    rows.extend(files);
                    if !any {
                        // Presets holds one folder per kind of device, like the original's
                        let subs: Vec<String> = if folder == "Presets" {
                            ["Audio Effects", "Instruments", "MIDI Effects"].iter().map(|s| format!("Presets/{s}")).collect()
                        } else {
                            vec![folder.to_string()]
                        };
                        for g in subs {
                            rows.push(Row { group: Some(g), parent: None, name: String::new(), item: None, tags: vec![], icon: RowIcon::Set, size: None, about: None, file: None });
                        }
                    }
                }
            }
            "Samples" => {
                let base = self.sample_dir.clone();
                for f in &self.sample_files {
                    let name = base.as_ref().and_then(|b| f.strip_prefix(b).ok()).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| f.to_string_lossy().to_string());
                    let lower = name.to_lowercase();
                    let ty = if lower.contains("loop") || lower.contains("bpm") { "Loop" } else { "One Shot" };
                    let cat = crate::library::guess_category(&lower).unwrap_or("Other");
                    let mut r = row(None, name.clone(), BrowserItem::Sample(f.clone()), &[("Type", ty), ("Drums", cat), ("Creator", "You")]);
                    add_genre_key(&mut r, &name);
                    r.size = Some(file_size(f));
                    rows.push(r);
                }
                // the Core Library's own samples are part of Samples too, and those in the folders
                // the person added, as the Sound Libraries window says (#1624)
                let core = crate::library::core_index().len();
                let listed: HashSet<&std::path::PathBuf> = self.sample_files.iter().collect();
                let all = self.all_lib_items();
                let more: Vec<_> = all.iter().enumerate().filter(|(_, it)| !it.is_kit && !listed.contains(&it.path) && matches!(file_item(&it.path), Some(BrowserItem::Sample(_)))).collect();
                let names = self.told_apart(&more.iter().map(|m| m.1).collect::<Vec<_>>(), &rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>());
                for ((k, it), name) in more.into_iter().zip(names) {
                    let ty = if it.is_loop { "Loop" } else { "One Shot" };
                    let by = if k < core { "AbleCraft" } else { "You" };
                    let mut r = row(None, name, BrowserItem::Sample(it.path.clone()), &[("Type", ty), ("Drums", &it.category), ("Creator", by)]);
                    add_genre_key(&mut r, &it.name);
                    r.size = Some(file_size(&it.path));
                    rows.push(r);
                }
                if rows.is_empty() {
                    note = Some("No audio files found. Choose a folder with File > Add Folder to Browser, or drag audio files onto the window.");
                } else if self.places_listed_in_part() {
                    note = Some(LISTED_IN_PART);
                }
            }
            "Grooves" => {
                for (i, g) in GROOVES.iter().enumerate() {
                    let grp = if g.1 < 0.4 { "16ths Swing" } else { "8ths Swing" };
                    rows.push(row(None, g.0, BrowserItem::Groove(i), &[("Grooves", grp)]));
                }
                // grooves taken from clips with Extract Groove(s)
                for it in folder_items(&crate::library::user_library_dir().join("Grooves")) {
                    if it.category == "Groove" {
                        rows.push(row(None, it.name.clone(), BrowserItem::UserGroove(it.path.clone()), &[("Grooves", "Extracted")]));
                    }
                }
            }
            "Tunings" => {
                // double-click one to play the Set in it (from the Set's key); the one in use
                // is marked
                for (i, t) in TUNINGS.iter().enumerate() {
                    let on = self.song.tuning_cents.is_empty() && if i == 0 { self.song.tuning.is_empty() } else { self.song.tuning == t.0 };
                    let mut r = row(None, t.0, BrowserItem::Tuning(i), &[]);
                    if on {
                        r.size = Some("In use".into());
                    }
                    rows.push(r);
                }
                // Scala tuning files (.scl) put in User Library > Tunings
                for it in folder_items(&crate::library::user_library_dir().join("Tunings")) {
                    if it.category == "Tuning" {
                        let mut r = row(Some("User Library"), it.name.clone(), BrowserItem::TuningFile(it.path.clone()), &[]);
                        if !self.song.tuning_cents.is_empty() && self.song.tuning == it.name {
                            r.size = Some("In use".into());
                        }
                        rows.push(r);
                    }
                }
                note = Some("Put Scala tuning files (.scl) in User Library > Tunings to add your own.");
            }
            "Templates" => {
                // no filter groups here, straight to the list (like the original); each template
                // opens into its tracks, each showing its devices (double-click or drag a track
                // to add it to the Set)
                for (i, t) in TEMPLATES.iter().enumerate() {
                    rows.push(row(None, *t, BrowserItem::Template(i), &[]));
                    for (k, (tname, devs)) in template_tracks().get(i).into_iter().flatten().enumerate() {
                        let mut r = row(None, tname.clone(), BrowserItem::TemplateTrack(i, k), &[]);
                        r.parent = Some((*t).to_string());
                        r.size = Some(devs.clone());
                        rows.push(r);
                    }
                }
            }
            "All" => {
                // one A-Z list like the original: every device (presets inside), then the
                // grooves, clips, sets and samples, filtered by the Content tags
                rows.extend(self.instrument_rows(false));
                rows.extend(self.effect_rows(false, false));
                rows.extend(self.effect_rows(true, false));
                // the modulators (LFO...) too: devices like the others
                rows.extend(modulator_rows().into_iter().map(|mut r| {
                    r.tags = vec![("Content", "Device".into())];
                    r
                }));
                for (i, g) in GROOVES.iter().enumerate() {
                    rows.push(row(None, g.0, BrowserItem::Groove(i), &[("Content", "Groove")]));
                }
                for (i, c) in self.lib_clips.iter().enumerate() {
                    rows.push(row(None, c.1.clone(), BrowserItem::Clip(i), &[("Content", "MIDI Clip")]));
                }
                for (i, t) in TEMPLATES.iter().enumerate() {
                    rows.push(row(None, *t, BrowserItem::Template(i), &[("Content", "Set")]));
                }
                // (samples that share a file name - 808/Kick.wav and 909/Kick.wav - by their path
                // in the sample folder, as in Samples, so they can be told apart - #1179)
                let mut named: HashMap<&std::ffi::OsStr, usize> = HashMap::new();
                for n in self.sample_files.iter().filter_map(|f| f.file_name()) {
                    *named.entry(n).or_default() += 1;
                }
                for f in &self.sample_files {
                    let file = f.file_name().unwrap_or_default();
                    let alone = named.get(file).is_none_or(|n| *n < 2);
                    let shown = if alone { std::path::Path::new(file) } else { self.sample_dir.as_ref().and_then(|b| f.strip_prefix(b).ok()).unwrap_or(f) };
                    let mut r = row(None, shown.to_string_lossy(), BrowserItem::Sample(f.clone()), &[("Content", "Sample")]);
                    r.size = Some(file_size(f));
                    rows.push(r);
                }
                // each item once, by what it is: by its name, every later file of a name was left
                // out (#1179)
                let mut seen = std::collections::HashSet::new();
                rows.retain(|r| seen.insert((r.parent.clone(), fav_key(r))));
                // (the sampled instruments in the added folders are in it - #1778)
                if self.places_listed_in_part() {
                    note = Some(LISTED_IN_PART);
                }
            }
            "Favorites" => {
                // (by identity, from every list: the built-in ones from the lists that hold them,
                // the files - samples, kits, Sets and presets in any folder - from their paths;
                // only rows also in 'All' were listed - #683)
                let mut seen = std::collections::HashSet::new();
                // (the lists that name an item best first, then every list of the library: a
                // tuning or a template's track is in no other - #861)
                for loc in fav_sources() {
                    for r in self.rows_for(loc).0 {
                        // (a folder's list is kept: the file may be gone since - #1905)
                        if self.is_fav(&r) && r.item.as_ref().and_then(item_file).is_none_or(Path::exists) && seen.insert(fav_key(&r)) {
                            rows.push(Row { group: None, ..r });
                        }
                    }
                }
                let mut files = vec![];
                for k in &self.prefs.favorites {
                    if let Some(p) = k.strip_prefix("file:").map(std::path::Path::new)
                        && !seen.contains(k)
                        && p.is_file()
                        && let Some(r) = file_row(p) {
                            seen.insert(k.clone());
                            files.push(r);
                        }
                }
                self.name_rows(&mut files);
                rows.append(&mut files);
                if rows.is_empty() {
                    note = Some("Right-click anything in the browser and choose Add to Favorites.");
                }
            }
            "place:Packs" => {
                // AbleCraft's own Core Library as one pack, laid out like the original's packs:
                // Devices (audio effects, instruments, MIDI effects, presets inside each
                // device), Grooves, MIDI Clips, Samples, Templates and Tunings, folders nesting
                let empty = |g: &str| Row { group: Some(g.to_string()), parent: None, name: String::new(), item: None, tags: vec![], icon: RowIcon::Set, size: None, about: None, file: None };
                let into = |rows: &mut Vec<Row>, mut more: Vec<Row>, g: &str| {
                    for r in more.iter_mut() {
                        r.group = Some(g.to_string());
                    }
                    rows.extend(more);
                };
                // the devices with their full tags (Sounds, Character, Devices, Function, Format,
                // Creator) plus Content, so the pack filters like the original's
                let with_content = |mut v: Vec<Row>| -> Vec<Row> {
                    for r in v.iter_mut() {
                        let c = if r.parent.is_some() || r.icon == RowIcon::Preset { "Preset" } else { "Device" };
                        r.tags.push(("Content", c.to_string()));
                    }
                    v
                };
                into(&mut rows, with_content(self.effect_rows(false, true)), "Core Library/Devices/Audio Effects");
                into(&mut rows, with_content(self.instrument_rows(true)), "Core Library/Devices/Instruments");
                into(&mut rows, with_content(self.effect_rows(true, true)), "Core Library/Devices/MIDI Effects");
                into(&mut rows, with_content(modulator_rows()), "Core Library/Devices/Modulators");
                for (i, g) in GROOVES.iter().enumerate() {
                    rows.push(row(Some("Core Library/Grooves"), g.0, BrowserItem::Groove(i), &[("Content", "Groove")]));
                }
                for (i, c) in self.lib_clips.iter().enumerate() {
                    let mut r = row(Some("Core Library/MIDI Clips"), c.1.clone(), BrowserItem::Clip(i), &[("Content", "MIDI Clip")]);
                    clip_tags(&mut r, &c.2);
                    rows.push(r);
                }
                for (i, t) in TEMPLATES.iter().enumerate() {
                    rows.push(row(Some("Core Library/Templates"), *t, BrowserItem::Template(i), &[("Content", "Set")]));
                }
                rows.push(empty("Core Library/Tunings"));
                for it in crate::library::core_index() {
                    let folder = if it.is_kit {
                        "Core Library/Samples/Kits".to_string()
                    } else if it.is_loop {
                        "Core Library/Samples/Loops".to_string()
                    } else {
                        format!("Core Library/Samples/Drums/{}", it.category)
                    };
                    let item = if it.is_kit { BrowserItem::Kit(it.path.clone()) } else { BrowserItem::Sample(it.path.clone()) };
                    let mut r = if it.is_kit {
                        row(Some(&folder), it.name.clone(), item, &[("Content", "Kit")])
                    } else {
                        let ty = if it.is_loop { "Loop" } else { "One Shot" };
                        row(Some(&folder), it.name.clone(), item, &[("Content", "Sample"), ("Type", ty), ("Drums", &it.category)])
                    };
                    if !it.is_kit {
                        add_genre_key(&mut r, &it.name);
                        r.size = Some(file_size(&it.path));
                    }
                    rows.push(r);
                }
                note = Some("More free libraries: File > Sound Libraries...");
            }
            "place:Sample Store" => note = Some("Not connected. Downloaded samples would appear here."),
            "place:Cloud" => note = Some("Not available offline."),
            "place:Controller" => note = Some("No hardware controller connected."),
            "place:Current Project" => {
                match self.path.as_ref().and_then(|p| p.parent()) {
                    Some(dir) => {
                        for f in wav_files_cached(dir, 400) {
                            let name = f.strip_prefix(dir).map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                            // (its own format: every file was called a WAV - #1642)
                            let format = f.extension().map(|x| x.to_string_lossy().to_uppercase()).unwrap_or_default();
                            rows.push(row(None, name, BrowserItem::Sample(f), &[("Function", "Sample"), ("Format", &format), ("Creator", "You")]));
                        }
                        if rows.is_empty() {
                            note = Some("The Set's folder has no audio files yet.");
                        }
                    }
                    None => note = Some("Save the Set to see its project folder here."),
                }
            }
            l if l.starts_with("folder:") => {
                // a folder the person added: every file in it the browser knows, by sub-folder
                let dir = std::path::PathBuf::from(&l[7..]);
                rows.extend(folder_rows(&dir, &dir, None));
                if rows.is_empty() {
                    note = Some("No audio files or kit files in this folder.");
                } else if listed_in_part(&dir) {
                    note = Some(LISTED_IN_PART);
                }
            }
            _ => {}
        }
        // (Favorites' rows from the other lists have been through this already: a second pass cut
        // a name with a dot in it again - 'Snare 1.5' became 'Snare 1' - #684)
        if loc != "Favorites" {
            self.name_rows(&mut rows);
        }
        (rows, note)
    }

    /// `own_tags_and_name` for each of a list's rows. Samples in one folder that differ only in their
    /// extension keep it: nothing else tells them apart (#1892).
    fn name_rows(&self, rows: &mut [Row]) {
        fn file(r: &Row) -> Option<&std::path::Path> {
            match &r.item {
                Some(BrowserItem::Sample(p)) => Some(p),
                _ => None,
            }
        }
        let twins: Vec<bool> = if self.prefs.show_ext {
            vec![false; rows.len()]
        } else {
            let kins = kin_of(rows.iter().filter_map(file));
            rows.iter().map(|r| file(r).is_some_and(|f| kins[&kin(f)] > 1)).collect()
        };
        for (r, twin) in rows.iter_mut().zip(twins) {
            self.own_tags_and_name(r, twin);
        }
    }

    /// A row's own tags (the person's, as their own filter group) and the name it shows (without
    /// the extension when Show File Extensions is off, but for one that `keeps` it). Once per row.
    fn own_tags_and_name(&self, r: &mut Row, keeps: bool) {
        let stem = (matches!(r.item, Some(BrowserItem::Sample(_))) && !keeps).then(|| without_ext(&r.name).to_string());
        // (no keys made for every row while there are no tags)
        let keys = if self.prefs.user_tags.is_empty() { vec![] } else { tag_keys(r) };
        for key in &keys {
            if let Some(ts) = self.prefs.user_tags.get(key) {
                for t in ts {
                    if !r.tags.iter().any(|(g, x)| *g == "My Tags" && x == t) {
                        r.tags.push(("My Tags", t.clone()));
                    }
                }
            }
        }
        // Content Options > Show File Extensions
        if !self.prefs.show_ext
            && let Some(stem) = stem {
                r.name = stem;
            }
    }

    pub fn browser(&mut self, ui: &mut egui::Ui) {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, crate::theme::rr(4.0), WIN());

        // ---- top row: back, forward, search, filter toggle
        let top = Rect::from_min_size(full.min, vec2(full.width(), 26.0));
        p.rect_filled(top, 0.0, PANEL());
        let nav = |app: &mut App, ui: &mut egui::Ui, r: Rect, dir: i32| {
            let resp = crate::craftpress::press(ui, Id::new(("bnav", dir)), r, if dir < 0 { "Back" } else { "Forward" }, crate::craftpress::Kind::Button, None, false);
            let can = if dir < 0 { app.browser_hist_i > 0 } else { app.browser_hist_i + 1 < app.browser_hist.len() };
            ui.painter().rect_filled(r, crate::theme::rr(2.0), if resp.hovered() && can { PANEL3() } else { WIN() });
            let c = r.center();
            let col = if can { ICON() } else { crate::theme::g(90) };
            let d = -(dir as f32);
            ui.painter().add(Shape::line(vec![pos2(c.x + 2.0 * d, c.y - 4.0), pos2(c.x - 2.0 * d, c.y), pos2(c.x + 2.0 * d, c.y + 4.0)], Stroke::new(1.3, col)));
            if resp.clicked() && can {
                app.browser_back(dir);
            }
            app.hint(&resp, if dir < 0 { "Back" } else { "Forward" }, "Goes back or forward through the browser sections you opened.");
        };
        nav(self, ui, Rect::from_min_size(pos2(full.left() + 4.0, top.top() + 3.0), vec2(20.0, 20.0)), -1);
        nav(self, ui, Rect::from_min_size(pos2(full.left() + 26.0, top.top() + 3.0), vec2(20.0, 20.0)), 1);
        let sr = Rect::from_min_max(pos2(full.left() + 50.0, top.top() + 3.0), pos2(full.right() - 48.0, top.top() + 23.0));
        // CraftLibs' search field (craft-ui `TextField::search`: a search glyph, a clear button
        // while there is text, Escape clears it), in AbleCraft's colours through the craft theme
        let tr = {
            use craft_ui::contract::{Bind, Props as _, Show as _, Sizing};
            let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(sr).id_salt("browser_search"));
            // (across the whole slot, up to the filter button, as the box before it: sized to its
            // content it stopped half way)
            craft_ui::text::TextField::search("Search", Bind::bound(&mut self.browser_filter)).placeholder(search_text()).sizing(Sizing::FillWidth).show(&mut sui).response
        };
        // (Ctrl+F: through CraftLibs' focus, which owns its field's keys - egui's own request
        // reached the field's frame, not its text)
        if ui.ctx().data_mut(|d| d.remove_temp::<bool>(Id::new("focus_search")).unwrap_or(false)) {
            craft_ui_contract::runtime::focus::request(ui.ctx(), craft_ui_contract::runtime::focus::FocusTarget::Id(tr.id));
        }
        self.hint(&tr, "Search", "Type to search the open section. Ctrl+F jumps here.");
        let fr = Rect::from_min_size(pos2(full.right() - 44.0, top.top() + 3.0), vec2(20.0, 20.0));
        let fresp = crate::craftpress::press(ui, Id::new("btags"), fr, "Filter View", crate::craftpress::Kind::Button, Some(self.browser_tags_on), false);
        p.rect_filled(fr, crate::theme::rr(2.0), if self.browser_tags_on { MAIN_ORANGE() } else if fresp.hovered() { PANEL3() } else { WIN() });
        let fc = if self.browser_tags_on { crate::theme::btn_text(MAIN_ORANGE()) } else { ICON() };
        for (k, w) in [10.0, 7.0, 4.0].iter().enumerate() {
            let y = fr.top() + 6.0 + k as f32 * 4.0;
            p.line_segment([pos2(fr.center().x - w * 0.5, y), pos2(fr.center().x + w * 0.5, y)], Stroke::new(1.4, fc));
        }
        if fresp.clicked() {
            self.browser_tags_on = !self.browser_tags_on;
        }
        self.hint(&fresp, "Filter View", "Shows or hides the tag filters (Devices, Function, Format, Creator) above the list.");
        let mr = Rect::from_min_size(pos2(full.right() - 21.0, top.top() + 3.0), vec2(16.0, 20.0));
        let mresp = crate::craftpress::press(ui, Id::new("bmenu"), mr, "Browser Options", crate::craftpress::Kind::Button, None, false);
        p.add(Shape::convex_polygon(vec![pos2(mr.center().x - 4.0, mr.center().y - 2.0), pos2(mr.center().x + 4.0, mr.center().y - 2.0), pos2(mr.center().x, mr.center().y + 3.0)], ICON(), Stroke::NONE));
        egui::Popup::menu(&mresp).style(crate::menus::themed_popup).show(|ui| {
            if ui.button("Clear Search").clicked() {
                self.browser_filter.clear();
                ui.close();
            }
            if ui.button("Clear Filters").clicked() {
                self.browser_tags.clear();
                ui.close();
            }
            if ui.checkbox(&mut self.browser_preview, "Preview Samples on Click").clicked() {
                ui.close();
            }
            ui.separator();
            // which filter groups show above the list
            if ui.button("Show All Filter Groups").clicked() {
                self.prefs.hidden_tag_groups.clear();
                self.prefs.save();
                ui.close();
            }
            if ui.button("Hide All Filter Groups").clicked() {
                self.prefs.hidden_tag_groups = TAG_GROUPS.iter().map(|s| s.to_string()).collect();
                self.drop_hidden_tags();
                self.prefs.save();
                ui.close();
            }
            let reset = !self.prefs.hidden_tag_groups.is_empty();
            if ui.add_enabled(reset, egui::Button::new("Reset Filter Groups to Default")).clicked() {
                self.prefs.hidden_tag_groups.clear();
                self.prefs.save();
                ui.close();
            }
            ui.separator();
            for g in TAG_GROUPS {
                let mut shown = !self.prefs.hidden_tag_groups.iter().any(|h| h == g);
                if ui.checkbox(&mut shown, g).changed() {
                    self.prefs.hidden_tag_groups.retain(|h| h != g);
                    if !shown {
                        self.prefs.hidden_tag_groups.push(g.to_string());
                    }
                    self.drop_hidden_tags();
                    self.prefs.save();
                }
            }
        });

        // ---- bottom: preview strip, and the Info View above it when shown
        // the sidebar / content split is draggable, like the original's
        let side_w = self.prefs.browser_side_w.clamp(100.0, (full.width() - 150.0).max(110.0));
        let prev = Rect::from_min_max(pos2(full.left() + side_w + 2.0, full.bottom() - 26.0), full.max);
        let body = Rect::from_min_max(pos2(full.left(), top.bottom()), full.max);

        // ---- sidebar
        let side = Rect::from_min_max(body.min, pos2(body.left() + side_w, body.bottom()));
        // the line between the sidebar and the list (it belongs to the browser, like the
        // original's; only the lines in the gaps between panels are gone)
        p.line_segment([pos2(side.right() + 1.0, side.top()), pos2(side.right() + 1.0, side.bottom())], Stroke::new(2.0, DIVIDER()));
        let mut go: Option<String> = None;
        let mut add_folder = false;
        // (scrolled when the window is too low for it: the last places couldn't be reached - #1623)
        let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(side));
        egui::ScrollArea::vertical().id_salt("bside_scroll").auto_shrink([false, false]).show(&mut sui, |ui| {
            let sp = ui.painter().with_clip_rect(side);
            let first = ui.cursor().top();
            let mut y = first + 6.0;
            let mut entry = |app: &mut App, ui: &mut egui::Ui, y: &mut f32, key: String, label: &str, icon: &str, dim: bool| {
                let r = Rect::from_min_size(pos2(side.left() + 1.0, *y), vec2(side_w - 2.0, SIDE_ROW - 1.0));
                let resp = crate::craftpress::press(ui, Id::new(("bside", &key)), r.intersect(side), label, crate::craftpress::Kind::ListItem, Some(app.browser_cat == key), false);
                let sel = app.browser_cat == key;
                let under = if sel { SEL_FILL() } else if resp.hovered() { crate::theme::g(64) } else { crate::theme::g(42) };
                if sel || resp.hovered() {
                    sp.rect_filled(r, 0.0, under);
                }
                // every label reads on what it sits on (greyed places at 3:1)
                let col = if sel {
                    crate::theme::btn_text(under)
                } else if dim {
                    crate::theme::ink_dim(crate::theme::ink_dim(crate::theme::g(110), under), crate::theme::g(54))
                } else {
                    crate::theme::ink(crate::theme::ink(ITEM_TXT(), under), crate::theme::g(54))
                };
                if icon == "fav" {
                    sp.rect_filled(Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), vec2(7.0, 7.0)), 0.0, Color32::from_rgb(255, 5, 5));
                } else {
                    side_icon(&sp, icon, Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(16.0, 13.0)), col);
                }
                sp.text(pos2(r.left() + 31.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.0), col);
                if resp.gained_focus() {
                    ui.scroll_to_rect(r, None);
                }
                if resp.clicked() {
                    go = Some(key);
                }
                *y += SIDE_ROW;
                resp
            };
            let header = |y: &mut f32, t: &str| {
                let hc = crate::theme::ink_dim(crate::theme::ink_dim(HEAD_TXT(), crate::theme::g(42)), crate::theme::g(54));
                sp.text(pos2(side.left() + 7.0, *y + 9.0), Align2::LEFT_CENTER, t, FontId::proportional(11.5), hc);
                *y += 22.0;
            };
            header(&mut y, "Collections");
            let r = entry(self, ui, &mut y, "Favorites".into(), "Favorites", "fav", false);
            self.hint(&r, "Favorites", "Items you marked with Add to Favorites (right-click any item).");
            y += 22.0;
            header(&mut y, "Library");
            for name in LIBRARY {
                let r = entry(self, ui, &mut y, name.into(), name, name, false);
                self.hint(&r, name, "A Library section. Drag items onto tracks, or double-click to load onto the selected track.");
            }
            y += 22.0;
            header(&mut y, "Places");
            for name in PLACES {
                let dim = matches!(name, "Cloud" | "Controller");
                let label = if name == "Current Project" { "Current Proje" } else { name };
                entry(self, ui, &mut y, format!("place:{name}"), label, name, dim);
            }
            for f in self.prefs.places.clone() {
                let label = std::path::Path::new(&f).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(f.clone());
                let r = entry(self, ui, &mut y, format!("folder:{f}"), &label, "folder", false);
                egui::Popup::context_menu(&r).style(crate::menus::dark_menu).show(|ui| {
                    if ui.button("Remove from Places").clicked() {
                        self.remove_place(&f);
                        ui.close();
                    }
                });
            }
            let r = Rect::from_min_size(pos2(side.left() + 1.0, y), vec2(side_w - 2.0, SIDE_ROW - 1.0));
            let resp = crate::craftpress::press(ui, Id::new("baddfolder"), r.intersect(side), "Add Folder", crate::craftpress::Kind::Button, None, false);
            if resp.hovered() {
                sp.rect_filled(r, 0.0, crate::theme::g(64));
            }
            side_icon(&sp, "Add Folder...", Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(16.0, 13.0)), ITEM_TXT());
            sp.text(pos2(r.left() + 31.0, r.center().y), Align2::LEFT_CENTER, "Add Folder...", FontId::proportional(12.0), ITEM_TXT());
            if resp.clicked() {
                add_folder = true;
            }
            self.hint(&resp, "Add Folder", "Adds a folder of your own samples to Places.");
            ui.allocate_space(vec2(1.0, y + SIDE_ROW - first));
        });
        if let Some(k) = go {
            self.browser_go(&k);
        }
        if add_folder {
            self.add_browser_folder();
        }
        // drag the line between the sidebar and the content pane
        let sh = Rect::from_center_size(pos2(side.right() + 1.0, side.center().y), vec2(6.0, side.height()));
        let d = self.splitter(ui, "browser_side", sh, true);
        if d != 0.0 {
            self.prefs.browser_side_w = (self.prefs.browser_side_w + d).clamp(100.0, (full.width() - 150.0).max(110.0));
        }

        // ---- content: tag filters, Name header, list
        // (the first plug-in scan runs on a thread of its own: its list shows once it ends)
        if crate::plugins::first_scan_running() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        // Show Similar Files: the library's and the Places' samples most like the chosen one
        // (worked out on a thread of its own: the window goes on while it compares)
        let mut looking = None;
        if let Some(job) = &self.browser_similar_job {
            match job.rx.try_recv() {
                Ok(found) => {
                    self.browser_similar_found = found;
                    self.browser_similar_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    looking = Some("Looking for similar samples...");
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.browser_similar_job = None,
            }
        }
        self.look_at_favorites(ui.ctx());
        let listed = self.listed_now();
        let rows = &listed.rows;
        let note = looking.or(listed.note);
        // the selected item's tags show in a "Tags:" row above the preview strip (like the original)
        let sel_row = rows.iter().find(|r| self.is_browser_sel(r)).or_else(|| self.browser_sel.as_ref().and_then(|s| rows.iter().find(|r| &r.name == s)));
        // (the names its own tags can be kept under: the one shown and the other form - #686)
        let sel_keys: Vec<String> = sel_row.map(tag_keys).unwrap_or_default();
        let sel_tags: Option<Vec<String>> = sel_row.map(|r| {
            let mut v: Vec<String> = vec![];
            for (sec, t) in &r.tags {
                if !matches!(*sec, "Format" | "Creator" | "Function" | "Content") && !v.contains(t) {
                    v.push(t.clone());
                }
            }
            v
        });
        let tags_h = if sel_tags.is_some() { 26.0 } else { 0.0 };
        let content = Rect::from_min_max(pos2(side.right() + 2.0, body.top()), pos2(body.right(), body.bottom() - 26.0 - tags_h));
        if let (Some(tags), Some(sel_key)) = (&sel_tags, sel_keys.first().cloned()) {
            let tr = Rect::from_min_max(pos2(content.left(), content.bottom()), pos2(content.right(), content.bottom() + tags_h));
            let tp = p.with_clip_rect(tr);
            tp.line_segment([tr.left_top(), tr.right_top()], Stroke::new(1.0, DIVIDER()));
            tp.text(pos2(tr.left() + 7.0, tr.center().y), Align2::LEFT_CENTER, "Tags:", FontId::proportional(12.0), ITEM_TXT());
            // (yours under either name: one added with extensions shown is still yours, and can
            // still be removed, with them hidden - #686)
            let mine: Vec<String> = sel_keys.iter().filter_map(|k| self.prefs.user_tags.get(k)).flatten().cloned().collect();
            let mut x = tr.left() + 46.0;
            for t in tags {
                let w = ui.painter().layout_no_wrap(t.clone(), FontId::proportional(12.0), TEXT()).size().x + 8.0;
                let cr = Rect::from_min_size(pos2(x, tr.center().y - 9.0), vec2(w, 18.0));
                let own_tag = mine.contains(t);
                tp.rect_filled(cr, crate::theme::rr(1.0), if own_tag { crate::theme::sel_row_or(Color32::from_rgb(52, 62, 70)) } else { CHIP() });
                tp.text(pos2(x + 4.0, tr.center().y), Align2::LEFT_CENTER, t, FontId::proportional(12.0), ITEM_TXT());
                if own_tag {
                    // tags you added can be taken off again
                    let resp = crate::craftpress::press(ui, Id::new(("busertag", t)), cr.intersect(tr), t, crate::craftpress::Kind::Button, None, false);
                    self.hint(&resp, "Your Tag", "A tag you added. Right-click to remove it from this item.");
                    egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
                        if ui.button("Remove Tag").clicked() {
                            for k in &sel_keys {
                                if let Some(v) = self.prefs.user_tags.get_mut(k) {
                                    v.retain(|x| x != t);
                                }
                            }
                            self.prefs.user_tags.retain(|_, v| !v.is_empty());
                            self.prefs.save();
                            ui.close();
                        }
                    });
                }
                x += w + 4.0;
            }
            // "Add...": type a new tag for the selected item, Enter to keep it
            let add_id = Id::new("badd_tag");
            let ar = Rect::from_min_max(pos2(x + 2.0, tr.center().y - 9.0), pos2((x + 120.0).min(tr.right() - 4.0), tr.center().y + 9.0));
            let mut typing: Option<String> = ui.ctx().data(|d| d.get_temp(add_id));
            if let Some(buf) = typing.as_mut() {
                let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(ar));
                let resp = cui.add(egui::TextEdit::singleline(buf).font(FontId::proportional(12.0)).desired_width(ar.width()).hint_text("new tag").event_filter(egui::EventFilter { tab: true, ..egui::EventFilter::default() }));
                if !resp.has_focus() && !resp.lost_focus() {
                    resp.request_focus();
                }
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter || resp.lost_focus() || crate::craftui::escape_pressed(ui.ctx()) {
                    let tag = buf.trim().to_string();
                    if enter && !tag.is_empty() {
                        let v = self.prefs.user_tags.entry(sel_key).or_default();
                        if !v.contains(&tag) {
                            v.push(tag);
                        }
                        self.prefs.save();
                    }
                    typing = None;
                }
            } else {
                let resp = crate::craftpress::press(ui, add_id.with("btn"), ar.intersect(tr), "Add Tag", crate::craftpress::Kind::Button, None, false);
                tp.text(pos2(ar.left() + 2.0, tr.center().y), Align2::LEFT_CENTER, "Add...", FontId::proportional(12.0), if resp.hovered() { ITEM_TXT() } else { crate::theme::g(100) });
                self.hint(&resp, "Add Tag", "Click and type a tag for the selected item, then Enter. Your tags appear under My Tags in the filters, so you can find the item again.");
                if resp.clicked() {
                    typing = Some(String::new());
                }
            }
            ui.ctx().data_mut(|d| match typing {
                Some(s) => {
                    d.insert_temp(add_id, s);
                }
                None => {
                    d.remove::<String>(add_id);
                }
            });
        }
        let cp = p.with_clip_rect(content);
        let mut cy = content.top() + 1.0;
        // tag sections: Content, Sounds, Drums, Character, Devices, Function, Format, Creator
        // (groups the person hid from the filter menu are left out, and so are their tags)
        let mut sections: Vec<&'static str> = listed.groups.iter().map(|g| g.0).filter(|s| !self.prefs.hidden_tag_groups.iter().any(|h| h == s)).collect();
        sections.sort_by_key(|s| TAG_GROUPS.iter().position(|o| o == s).unwrap_or(TAG_GROUPS.len()));
        // a place (folder) section with nothing to filter says so, like the original
        let is_place = self.browser_cat.starts_with("place:") || self.browser_cat.starts_with("folder:");
        if self.browser_tags_on && sections.is_empty() && is_place && !rows.is_empty() {
            cp.text(pos2(content.center().x, cy + 14.0), Align2::CENTER_CENTER, "No Filters", FontId::proportional(12.0), ITEM_TXT());
            cy += 30.0;
        }
        if self.browser_tags_on && !rows.is_empty() {
            // a chip that would leave the list empty (given the tags picked in the other groups)
            // is dimmed, like the original's
            // (worked out once for the frame: each group's tags that some row passing the other
            // groups' picks has - a chip looks itself up, instead of scanning every row and
            // building strings for each chip, which froze the window on a big folder - #168)
            // (and kept until the list or the picks change - #1851)
            let live = self.browser_kept.live.get((self.browser_kept.listed.made, sections.clone(), Some(self.browser_tags.clone())), |(_, sections, picked)| {
                let picked = picked.as_ref().map(picked_by_group).unwrap_or_default();
                let live = live_tags(rows, sections, &picked);
                sections.iter().map(|s| (*s, live[s].iter().map(|t| t.to_string()).collect())).collect()
            });
            let would_show = |sec: &str, tag: &str| live.get(sec).is_some_and(|t| t.contains(tag));
            for &sec in &sections {
                let tags = listed.groups.iter().find(|g| g.0 == sec).map(|g| g.1.clone()).unwrap_or_default();
                if tags.is_empty() {
                    continue;
                }
                // each section folds open/closed by its title; in Instruments, Character and
                // Devices start folded like the original
                let fold_id = Id::new(("btagfold", self.browser_cat.as_str(), sec));
                // in Drums only the Drums group starts open (Type, Clips and the rest are folded)
                let default_closed = sec == "Character" || (sec == "Devices" && self.browser_cat == "Instruments") || (self.browser_cat == "Drums" && sec != "Drums");
                let closed: bool = ui.ctx().data(|d| d.get_temp(fold_id)).unwrap_or(default_closed);
                let hr = Rect::from_min_size(pos2(content.left(), cy), vec2(content.width(), 21.0));
                // (the group's title, the chips and their finer tags are CraftLibs press targets:
                // named in the accessibility tree, a chip as a button picked or not)
                let hresp = crate::craftpress::press(ui, Id::new(("btaghead", sec)), hr.intersect(content), sec, crate::craftpress::Kind::TreeItem, None, false);
                let arrow = if closed { "\u{25B8}" } else { "\u{25BE}" };
                cp.text(pos2(content.left() + 5.0, cy + 10.0), Align2::LEFT_CENTER, format!("{sec} {arrow}"), FontId::proportional(12.0), if hresp.hovered() { crate::theme::g(255) } else { ITEM_TXT() });
                if hresp.clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(fold_id, !closed));
                }
                self.hint(&hresp, sec, "A group of filter tags. Click a tag to show only matching items, Ctrl+click to pick several in one group. Click this title to fold the group; right-click it to hide the group (bring it back from the menu next to the filter button).");
                egui::Popup::context_menu(&hresp).style(crate::menus::dark_menu).show(|ui| {
                    if ui.button(format!("Hide \"{sec}\" Group")).clicked() {
                        self.prefs.hidden_tag_groups.push(sec.to_string());
                        self.drop_hidden_tags();
                        self.prefs.save();
                        ui.close();
                    }
                });
                if closed {
                    cy += 25.0;
                    cp.line_segment([pos2(content.left(), cy - 3.0), pos2(content.right(), cy - 3.0)], Stroke::new(1.0, DIVIDER()));
                    continue;
                }
                cy += 21.0;
                // finer tags ("Bass › Synth Bass") are not chips of their own: they open in a
                // second row under their main chip once it (or one of them) is picked
                let sub_sep = " \u{203A} ";
                let (subs, tags): (Vec<String>, Vec<String>) = tags.into_iter().partition(|t| t.contains(sub_sep));
                let mut open_rows: Vec<(String, Vec<String>)> = vec![];
                let mut x = content.left() + 5.0;
                let all_kids = kids_by_main(&tags, &subs, sub_sep);
                for (t, kids) in tags.into_iter().zip(all_kids) {
                    let key = format!("{sec}:{t}");
                    let open = !kids.is_empty() && (self.browser_tags.contains(&key) || kids.iter().any(|k| self.browser_tags.contains(&format!("{sec}:{k}"))));
                    let label = if kids.is_empty() { t.clone() } else if open { format!("{t} \u{2304}") } else { format!("{t} \u{203A}") };
                    let w = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.0), TEXT()).size().x + 8.0;
                    if x + w > content.right() - 4.0 && x > content.left() + 5.0 {
                        x = content.left() + 5.0;
                        cy += 21.0;
                    }
                    let cr = Rect::from_min_size(pos2(x, cy), vec2(w, 18.0));
                    let on = self.browser_tags.contains(&key);
                    let resp = crate::craftpress::press(ui, Id::new(("btag", &key)), cr.intersect(content), &t, crate::craftpress::Kind::Button, Some(on), false);
                    let gold = crate::theme::gold();
                    let dead = !on && !open && !would_show(sec, &t);
                    let bg = if open { gold } else if on { SEL_FILL() } else if resp.hovered() && !dead { crate::theme::g(60) } else { CHIP() };
                    cp.rect_filled(cr, crate::theme::rr(1.0), bg);
                    let fg = if open { crate::theme::on_fill(gold) } else if on { crate::theme::btn_text(bg) } else if dead { crate::theme::ink_dim(crate::theme::g(100), bg) } else { crate::theme::ink(ITEM_TXT(), bg) };
                    cp.text(pos2(cr.left() + 4.0, cr.center().y), Align2::LEFT_CENTER, &label, FontId::proportional(12.0), fg);
                    if resp.clicked() {
                        let multi = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
                        let others = self.browser_tags.iter().any(|k| k.starts_with(&format!("{sec}:")) && *k != key);
                        if multi {
                            if on {
                                self.browser_tags.remove(&key);
                            } else {
                                self.browser_tags.insert(key.clone());
                            }
                        } else if (on || open) && !(others && !open) {
                            // a second click on an open chip closes it and its finer tags
                            self.browser_tags.retain(|k| !(k == &key || k.starts_with(&format!("{key}{sub_sep}"))));
                        } else {
                            self.browser_tags.retain(|k| !k.starts_with(&format!("{sec}:")));
                            self.browser_tags.insert(key.clone());
                        }
                    }
                    if open {
                        open_rows.push((t.clone(), kids));
                    }
                    x += w + 3.0;
                }
                // the finer tags of each open chip, behind a yellow bar
                for (parent, kids) in open_rows {
                    cy += 25.0;
                    let top = cy;
                    let mut x = content.left() + 10.0;
                    for k in kids {
                        let short = k.split(sub_sep).nth(1).unwrap_or(&k).to_string();
                        let w = ui.painter().layout_no_wrap(short.clone(), FontId::proportional(12.0), TEXT()).size().x + 8.0;
                        if x + w > content.right() - 4.0 && x > content.left() + 10.0 {
                            x = content.left() + 10.0;
                            cy += 21.0;
                        }
                        let cr = Rect::from_min_size(pos2(x, cy), vec2(w, 18.0));
                        let key = format!("{sec}:{k}");
                        let on = self.browser_tags.contains(&key);
                        let resp = crate::craftpress::press(ui, Id::new(("btagsub", &key)), cr.intersect(content), &short, crate::craftpress::Kind::Button, Some(on), false);
                        let dead = !on && !would_show(sec, &k);
                        let cfill = if on { SEL_FILL() } else if resp.hovered() && !dead { crate::theme::g(60) } else { CHIP() };
                        cp.rect_filled(cr, crate::theme::rr(1.0), cfill);
                        cp.text(pos2(cr.left() + 4.0, cr.center().y), Align2::LEFT_CENTER, &short, FontId::proportional(12.0), if on { crate::theme::btn_text(cfill) } else if dead { crate::theme::ink_dim(crate::theme::g(100), cfill) } else { crate::theme::ink(ITEM_TXT(), cfill) });
                        if resp.clicked() {
                            let multi = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
                            if multi {
                                if on {
                                    self.browser_tags.remove(&key);
                                } else {
                                    self.browser_tags.insert(key.clone());
                                }
                            } else if on {
                                // back to the whole main tag
                                self.browser_tags.remove(&key);
                                self.browser_tags.insert(format!("{sec}:{parent}"));
                            } else {
                                self.browser_tags.retain(|kk| !kk.starts_with(&format!("{sec}:")));
                                self.browser_tags.insert(key.clone());
                            }
                        }
                        x += w + 3.0;
                    }
                    cp.rect_filled(Rect::from_min_max(pos2(content.left() + 4.0, top - 1.0), pos2(content.left() + 6.0, cy + 19.0)), 0.0, crate::theme::gold());
                }
                cy += 25.0;
                cp.line_segment([pos2(content.left(), cy - 3.0), pos2(content.right(), cy - 3.0)], Stroke::new(1.0, DIVIDER()));
            }
        }
        // keep rows that match a selected tag in every section that has one
        // (a preset stays inside its device when the device passes)
        let picks = (self.browser_tags_on && !self.browser_tags.is_empty()).then(|| self.browser_tags.clone());
        let tagged = self.browser_kept.tagged.get((self.browser_kept.listed.made, sections, picks), |(_, sections, picks)| {
            let mut left = rows.clone();
            if let Some(picks) = picks {
                keep_tagged(Arc::make_mut(&mut left), sections, &picked_by_group(picks));
            }
            Tagged { sized: left.iter().any(|r| r.size.is_some()), folders: left.iter().any(|r| r.group.is_some() || r.parent.is_some()), rows: left }
        });
        let rows = &tagged.rows;
        // while searching, a yellow "Results" bar with a Clear button sits above the list
        // (picked filter tags bring it too, with how many are picked)
        let n_tags = if self.browser_tags_on { self.browser_tags.len() } else { 0 };
        if !self.browser_filter.is_empty() || n_tags > 0 {
            let rb = Rect::from_min_size(pos2(content.left(), cy), vec2(content.width(), 22.0));
            cp.rect_filled(rb, 0.0, crate::theme::gold());
            cp.text(pos2(rb.left() + 6.0, rb.center().y), Align2::LEFT_CENTER, "Results", FontId::proportional(12.5), crate::theme::on_fill(crate::theme::gold()));
            if n_tags > 0 {
                let label = if n_tags == 1 { "1 Filter".to_string() } else { format!("{n_tags} Filters") };
                let pw = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.0), TEXT()).size().x + 14.0;
                let pr = Rect::from_min_size(pos2(rb.left() + 60.0, rb.top() + 3.0), vec2(pw, 16.0));
                let pill = crate::theme::lerp(crate::theme::gold(), Color32::BLACK, 0.1);
                cp.rect_filled(pr, crate::theme::rr(3.0), pill);
                cp.text(pr.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.0), crate::theme::on_fill(pill));
            }
            let cb = Rect::from_min_size(pos2(rb.right() - 58.0, rb.top() + 3.0), vec2(52.0, 16.0));
            let cresp = crate::craftpress::press(ui, Id::new("bclear_results"), cb, "Clear", crate::craftpress::Kind::Button, None, false);
            cp.rect_filled(cb, crate::theme::rr(8.0), if cresp.hovered() { crate::theme::g(20) } else { crate::theme::g(42) });
            cp.text(cb.center(), Align2::CENTER_CENTER, "Clear", FontId::proportional(12.0), crate::theme::g(230));
            if cresp.clicked() {
                self.browser_filter.clear();
                self.browser_tags.clear();
            }
            self.hint(&cresp, "Clear", "Empties the search field, drops the picked filter tags and shows the whole section again.");
            cy += 24.0;
        }
        // Name | Size header
        let hr = Rect::from_min_size(pos2(content.left(), cy), vec2(content.width(), 20.0));
        cp.rect_filled(hr, 0.0, crate::theme::g(70));
        // extra columns (Content Options menu): Size where the section has files, and Type
        let file_section = matches!(self.browser_cat.as_str(), "All" | "Favorites" | "Samples") || is_place || tagged.sized;
        let show_size = self.prefs.col_size && file_section;
        let show_type = self.prefs.col_type;
        let col_w = 74.0;
        let mut colx = hr.right() - 22.0;
        // right to left: Place, Rank, Type, Size, Date Modified (so the menu's order reads
        // left to right after the name)
        let place_x = if self.prefs.col_place { colx -= col_w + 16.0; Some(colx) } else { None };
        let rank_x = if self.prefs.col_rank { colx -= 44.0; Some(colx) } else { None };
        let type_x = if show_type { colx -= col_w; Some(colx) } else { None };
        let size_col = if show_size { colx -= col_w; Some(colx) } else { None };
        let date_x = if self.prefs.col_date { colx -= col_w + 30.0; Some(colx) } else { None };
        let size_x = colx;
        let places_list: Vec<String> = self.prefs.places.clone();
        cp.text(pos2(hr.left() + 5.0, hr.center().y), Align2::LEFT_CENTER, "Name", FontId::proportional(12.0), ITEM_TXT());
        for (cx, label) in [(date_x, "Date Modified"), (size_col, "Size"), (type_x, "Type"), (rank_x, "Rank"), (place_x, "Place")] {
            if let Some(cx) = cx {
                cp.line_segment([pos2(cx, hr.top() + 3.0), pos2(cx, hr.bottom() - 3.0)], Stroke::new(1.0, crate::theme::g(110)));
                cp.text(pos2(cx + 5.0, hr.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.0), ITEM_TXT());
            }
        }
        let desc: bool = ui.ctx().data(|d| d.get_temp(Id::new("bsort")).unwrap_or(false));
        let sresp = crate::craftpress::press(ui, Id::new("bsorthdr"), Rect::from_min_max(hr.min, pos2(size_x, hr.bottom())), "Name", crate::craftpress::Kind::Button, None, false);
        let ax = size_x - 9.0;
        let tri = if desc {
            vec![pos2(ax - 4.0, hr.center().y - 2.0), pos2(ax + 4.0, hr.center().y - 2.0), pos2(ax, hr.center().y + 3.0)]
        } else {
            vec![pos2(ax - 4.0, hr.center().y + 3.0), pos2(ax + 4.0, hr.center().y + 3.0), pos2(ax, hr.center().y - 2.0)]
        };
        cp.add(Shape::convex_polygon(tri, crate::theme::g(140), Stroke::NONE));
        if sresp.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(Id::new("bsort"), !desc));
        }
        self.hint(&sresp, "Name", "Click to sort the list A to Z or Z to A.");
        let dots = Rect::from_center_size(pos2(hr.right() - 11.0, hr.center().y), vec2(13.0, 13.0));
        cp.circle_filled(dots.center(), 6.5, crate::theme::g(200));
        for k in -1..=1 {
            cp.circle_filled(dots.center() + vec2(k as f32 * 3.0, 0.0), 1.0, crate::theme::g(40));
        }
        let dresp = crate::craftpress::press(ui, Id::new("bdots"), dots, "Columns", crate::craftpress::Kind::Button, None, false);
        self.hint(&dresp, "Content Options", "Choose which extra columns the list shows, and whether file names keep their extension.");
        let has_folders = tagged.folders;
        egui::Popup::menu(&dresp).style(crate::menus::themed_popup).show(|ui| {
            // laid out like the original's (the person's picture): the extra columns with a
            // tick in the left margin when shown, Hide All Extra Columns, then Show File
            // Extensions
            let mut ch = false;
            ch |= check_item(ui, &mut self.prefs.col_date, "Date Modified");
            ch |= check_item(ui, &mut self.prefs.col_size, "Size");
            ch |= check_item(ui, &mut self.prefs.col_type, "Type");
            ch |= check_item(ui, &mut self.prefs.col_rank, "Rank");
            ch |= check_item(ui, &mut self.prefs.col_place, "Place");
            ui.separator();
            let any = self.prefs.col_date || self.prefs.col_size || self.prefs.col_type || self.prefs.col_rank || self.prefs.col_place;
            if ui.add_enabled(any, egui::Button::new(format!("{CHECK_PAD}Hide All Extra Columns")).frame(false)).clicked() {
                self.prefs.col_date = false;
                self.prefs.col_size = false;
                self.prefs.col_type = false;
                self.prefs.col_rank = false;
                self.prefs.col_place = false;
                ch = true;
                ui.close();
            }
            ui.separator();
            ch |= check_item(ui, &mut self.prefs.show_ext, "Show File Extensions");
            if ch {
                self.prefs.save();
            }
            if !has_folders {
                return;
            }
            ui.separator();
            if ui.button("Collapse All Folders").clicked() {
                self.browser_open.clear();
                ui.close();
            }
            if ui.button("Expand All Folders").clicked() {
                for r in rows.iter() {
                    // (every level of the folder path: a folder shows only when each one above
                    // it is open too)
                    if let Some(g) = &r.group {
                        self.browser_open.extend(folder_levels(&self.browser_cat, g));
                    }
                    if let Some(p) = &r.parent {
                        self.browser_open.insert(format!("{}/dev/{p}", self.browser_cat));
                    }
                }
                ui.close();
            }
        });
        cy = hr.bottom() + 2.0;

        // filter by search text, and put in order
        let shown = self.browser_kept.shown.get((self.browser_kept.tagged.made, self.browser_filter.clone(), desc, self.prefs.col_rank), |(_, filter, desc, rank)| {
            let ranks = if *rank { search_ranks(&rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>(), filter) } else { Default::default() };
            let rows = found(rows, filter);
            Shown { order: display_order(&rows, *desc), rows, ranks }
        });
        let (rows, ranks) = (&shown.rows, &shown.ranks);
        self.browser_keys(ui, full, rows, &shown.order);

        let list = Rect::from_min_max(pos2(content.left(), cy), content.max);
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(list));
        lui.set_clip_rect(list);
        if rows.is_empty() {
            // an empty section says "No Content" in the middle, like the original, with our hint below
            lui.painter().text(pos2(list.center().x, list.top() + 14.0), Align2::CENTER_CENTER, "No Content", FontId::proportional(12.0), ITEM_TXT());
            if let Some(n) = note {
                let g = lui.painter().layout(n.to_string(), FontId::proportional(11.5), DIM(), list.width() - 16.0);
                lui.painter().galley(list.left_top() + vec2(8.0, 34.0), g, DIM());
            }
        }
        let searching = !self.browser_filter.is_empty();
        let cat = self.browser_cat.clone();
        self.browser_kept.drawn = 0;
        egui::ScrollArea::vertical().id_salt(("blist", &cat)).auto_shrink([false, false]).show(&mut lui, |ui| {
            // a middle-button drag slides the list up and down
            if let Some(d) = crate::widgets::middle_drag(ui, ui.clip_rect()) {
                ui.scroll_with_delta(vec2(0.0, d.y));
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = list.width();
            // the folder the last row was in, whether each folder above it is open, and how deep it is
            let mut last_group: Option<&str> = None;
            let (mut group_open, mut depth) = (true, 0.0);
            let mut open_dev: Option<&str> = None;
            // (every row has its place, only those in view are drawn: thousands of them took a quarter
            // of a second a frame - #1851)
            let first = ui.cursor().min;
            let mut next = first.y;
            let mut place = || {
                let r = Rect::from_min_size(pos2(first.x, next), vec2(w, ROW_H));
                next += ROW_H;
                r
            };
            let view = ui.clip_rect().expand(ROW_H);
            let follow = ui.ctx().data_mut(|m| m.remove_temp::<bool>(Id::new("browser_follow"))).is_some();
            // (a screen reader has the rows in view alone: it is told which of how many each is - #1906)
            let (mut count, mut told) = (0, vec![]);
            for &(ri, nested, has_kids) in &shown.order {
                let r = &rows[ri];
                let mut indent = 0.0;
                if let Some(g) = &r.group {
                    // folders nest ("Core Library/Devices/Audio Effects"): each level has its own
                    // header row with an arrow, indented under the one above, and its contents
                    // show only while every folder above is open (like the original's tree)
                    if last_group != Some(g.as_str()) {
                        let parts: Vec<&str> = g.split('/').collect();
                        let prev: Vec<&str> = last_group.map(|s| s.split('/').collect()).unwrap_or_default();
                        group_open = true;
                        for d in 0..parts.len() {
                            let path = parts[..=d].join("/");
                            let key = format!("{cat}/{path}");
                            let open = searching || self.browser_open.contains(&key);
                            let same = prev.len() > d && prev[..=d] == parts[..=d];
                            if !same && group_open {
                                let gi = d as f32 * 14.0;
                                let gr = place();
                                if gr.intersects(view) {
                                    let gresp = ui.interact(gr, ui.id().with(("folder", &path, ri)), Sense::CLICK);
                                    if gresp.hovered() {
                                        ui.painter().rect_filled(gr, 0.0, crate::theme::g(64));
                                    }
                                    disclosure_hover(ui, ui.painter(), pos2(gr.left() + gi + 12.0, gr.center().y), open, crate::theme::g(130));
                                    row_icon(ui.painter(), RowIcon::Set, Rect::from_min_size(pos2(gr.left() + gi + 22.0, gr.center().y - 7.0), vec2(18.0, 14.0)), crate::theme::g(170));
                                    ui.painter().text(pos2(gr.left() + gi + 46.0, gr.center().y), Align2::LEFT_CENTER, parts[d], FontId::proportional(12.0), ITEM_TXT());
                                    if gresp.clicked() && !searching {
                                        if open {
                                            self.browser_open.remove(&key);
                                        } else {
                                            self.browser_open.insert(key.clone());
                                        }
                                    }
                                }
                            }
                            group_open = group_open && open;
                        }
                        last_group = Some(g);
                        depth = parts.len() as f32;
                    }
                    indent = 14.0 * depth;
                    if !group_open {
                        continue;
                    }
                }
                if nested {
                    // presets show only while their device is open
                    if open_dev != r.parent.as_deref() {
                        continue;
                    }
                    indent += 16.0;
                }
                let Some(item) = &r.item else { continue };
                let rr = place();
                count += 1;
                // (a device with presets inside opens and closes)
                let dev_key = if has_kids { format!("{cat}/dev/{}", r.name) } else { String::new() };
                let dev_open = has_kids && self.browser_open.contains(&dev_key);
                if !nested {
                    open_dev = dev_open.then_some(r.name.as_str());
                }
                let sel = self.is_browser_sel(r);
                if sel && follow {
                    ui.scroll_to_rect(rr, None);
                }
                if !rr.intersects(view) {
                    continue;
                }
                self.browser_kept.drawn += 1;
                // (the row is a CraftLibs press target - a list item named after its entry, picked
                // when selected)
                let resp = crate::craftpress::press(ui, ui.id().with(("row", ri)), rr, &r.name, crate::craftpress::Kind::ListItem, Some(sel), true);
                told.push((resp.id, count - 1));
                if sel {
                    ui.painter().rect_filled(rr, 0.0, SEL_FILL());
                } else if resp.hovered() {
                    ui.painter().rect_filled(rr, 0.0, crate::theme::g(64));
                }
                let rp = ui.painter().with_clip_rect(rr);
                // disclosure arrow for a device with presets inside
                let arrow = Rect::from_center_size(pos2(rr.left() + indent + 12.0, rr.center().y), vec2(16.0, ROW_H));
                if has_kids {
                    let acol = if sel { crate::theme::btn_text(SEL_FILL()) } else { crate::theme::g(130) };
                    disclosure_hover(ui, &rp, arrow.center(), dev_open, acol);
                }
                let fg = if sel { crate::theme::btn_text(SEL_FILL()) } else { ITEM_TXT() };
                let icol = if sel { crate::theme::btn_text(SEL_FILL()) } else { crate::theme::ink_dim(crate::theme::g(170), crate::theme::g(54)) };
                row_icon(&rp, r.icon, Rect::from_min_size(pos2(rr.left() + indent + 22.0, rr.center().y - 7.0), vec2(18.0, 14.0)), icol);
                let fav = self.is_fav(r);
                let fkey = fav_key(r);
                if fav {
                    rp.rect_filled(Rect::from_center_size(pos2(rr.left() + indent + 3.0, rr.center().y), vec2(5.0, 5.0)), 0.0, Color32::from_rgb(255, 5, 5));
                }
                let name_clip = Rect::from_min_max(rr.min, pos2(size_x - 4.0, rr.bottom()));
                ui.painter().with_clip_rect(name_clip.intersect(list)).text(pos2(rr.left() + indent + 46.0, rr.center().y), Align2::LEFT_CENTER, &r.name, FontId::proportional(12.5), fg);
                if let (Some(sz), Some(cx)) = (r.size.as_ref(), size_col) {
                    rp.text(pos2(cx + 5.0, rr.center().y), Align2::LEFT_CENTER, sz, FontId::proportional(12.0), if sel { crate::theme::btn_text(SEL_FILL()) } else { DIM() });
                }
                if let Some(cx) = type_x {
                    rp.text(pos2(cx + 5.0, rr.center().y), Align2::LEFT_CENTER, icon_kind(r.icon), FontId::proportional(12.0), if sel { crate::theme::btn_text(SEL_FILL()) } else { DIM() });
                }
                let cell_col = if sel { crate::theme::btn_text(SEL_FILL()) } else { DIM() };
                if let Some(cx) = date_x
                    && let Some(d) = item_file(item).and_then(file_date) {
                        rp.text(pos2(cx + 5.0, rr.center().y), Align2::LEFT_CENTER, date_text(d), FontId::proportional(12.0), cell_col);
                    }
                if let (Some(cx), Some(rk)) = (rank_x, ranks.get(&r.name)) {
                    rp.text(pos2(cx + 5.0, rr.center().y), Align2::LEFT_CENTER, rk.to_string(), FontId::proportional(12.0), cell_col);
                }
                if let Some(cx) = place_x {
                    let pl = item_place(item, &places_list);
                    rp.with_clip_rect(Rect::from_min_max(pos2(cx, rr.top()), rr.max)).text(pos2(cx + 5.0, rr.center().y), Align2::LEFT_CENTER, pl, FontId::proportional(12.0), cell_col);
                }
                let on_arrow = has_kids && resp.interact_pointer_pos().is_some_and(|p| arrow.contains(p));
                if resp.clicked() {
                    if on_arrow {
                        if dev_open {
                            self.browser_open.remove(&dev_key);
                        } else {
                            self.browser_open.insert(dev_key.clone());
                        }
                    } else {
                        self.select_browser_row(r);
                        // with Preview on, a click plays the item: samples as they are, presets and kits
                        // through their own instrument
                        if self.browser_preview && matches!(item, BrowserItem::Sample(_) | BrowserItem::Instrument(_) | BrowserItem::Drum(_) | BrowserItem::Kit(_)) {
                            self.preview_item(&r.name, item);
                        }
                    }
                }
                if resp.double_clicked() && !on_arrow {
                    self.add_item(item, DropTarget::Chain);
                }
                if resp.drag_started() {
                    egui::DragAndDrop::set_payload(ui.ctx(), item.clone());
                }
                // a device (or one of its presets) says what it does (src/device_about.rs)
                let does = item_device(item).and_then(crate::device_about::about);
                if has_kids {
                    let how = "Click the arrow to see its presets. Double-click or drag it onto a track to load it.";
                    match does {
                        Some(d) => self.hint(&resp, &r.name, &format!("{d} {how}")),
                        None => self.hint(&resp, &r.name, &format!("A device. {how}")),
                    }
                } else if let (Some(d), None) = (does, &r.about) {
                    self.hint(&resp, &r.name, d);
                } else if let Some(about) = &r.about {
                    self.hint(&resp, &r.name, about);
                    resp.clone().on_hover_text(about.clone());
                }
                let name = r.name.clone();
                let file = r.file.clone();
                egui::Popup::context_menu(&resp).style(crate::menus::dark_menu).show(|ui| {
                    if ui.button("Load on Selected Track").clicked() {
                        self.add_item(item, DropTarget::Chain);
                        ui.close();
                    }
                    if let Some(f) = &file
                        && ui.button("Show in Folder").clicked() {
                            crate::plugins::show_in_folder(f);
                            ui.close();
                        }
                    if let BrowserItem::Sample(path) = item {
                        // the samples that sound most like this one, closest first
                        if ui.button("Show Similar Files").clicked() {
                            if !self.start_similar(path.clone()) {
                                self.notify("Couldn't start looking for similar samples.");
                                ui.close();
                                return;
                            }
                            self.notify(&format!("Samples like {} (closest first). Pick another section to leave.", name));
                            ui.close();
                        }
                    }
                    if has_kids {
                        let label = if dev_open { "Hide Presets" } else { "Show Presets" };
                        if ui.button(label).clicked() {
                            if dev_open {
                                self.browser_open.remove(&dev_key);
                            } else {
                                self.browser_open.insert(dev_key.clone());
                            }
                            ui.close();
                        }
                    }
                    if fav {
                        if ui.button("Remove from Favorites").clicked() {
                            // (by its identity, and an older entry by its name)
                            self.prefs.favorites.retain(|f| *f != fkey && *f != name);
                            self.prefs.save();
                            ui.close();
                        }
                    } else if ui.button("Add to Favorites").clicked() {
                        self.prefs.favorites.push(fkey.clone());
                        self.prefs.save();
                        ui.close();
                    }
                });
            }
            for (id, at) in told {
                ui.ctx().accesskit_node_builder(id, |n| {
                    n.set_position_in_set(at);
                    n.set_size_of_set(count);
                });
            }
            ui.allocate_space(vec2(w, next - first.y));
            // (under the last row: said only of an empty list, nobody saw it - #1778)
            if let Some(n) = note.filter(|n| *n == LISTED_IN_PART && !rows.is_empty()) {
                let size = vec2(w - 16.0, ui.painter().layout(n.to_string(), FontId::proportional(11.5), DIM(), w - 16.0).size().y + 12.0);
                let at = Rect::from_min_size(ui.cursor().min + vec2(8.0, 0.0), size);
                ui.put(at, egui::Label::new(egui::RichText::new(n).size(11.5).color(DIM())).wrap().selectable(false));
            }
        });

        // preview strip
        p.line_segment([pos2(prev.left(), prev.top()), pos2(prev.right(), prev.top())], Stroke::new(1.0, DIVIDER()));
        let hc = pos2(prev.left() + 14.0, prev.center().y);
        let hresp = crate::widgets::preview_toggle(ui, Id::new("bpreview"), Rect::from_center_size(hc, vec2(22.0, 18.0)), self.browser_preview);
        if hresp.clicked() {
            self.browser_preview = !self.browser_preview;
        }
        self.hint(&hresp, "Preview", "When on (lit), clicking a sample, preset or kit in the list plays it, and its waveform shows here with a playhead running through it.");
        // Raw: a plain single hit or note instead of a short phrase at the Set's tempo
        let rr = Rect::from_min_size(pos2(prev.right() - 40.0, prev.center().y - 9.0), vec2(36.0, 18.0));
        let rresp = crate::craftpress::press(ui, Id::new("bpreview_raw"), rr, "Raw", crate::craftpress::Kind::Button, None, false);
        // on: lit in the accent; off: a dark outlined tile, so the two read apart at a glance
        if self.browser_raw {
            p.rect_filled(rr, crate::theme::rr(3.0), ACCENT());
        } else {
            p.rect_filled(rr, crate::theme::rr(3.0), crate::theme::g(if rresp.hovered() { 44 } else { 28 }));
            p.rect_stroke(rr, crate::theme::rr(3.0), Stroke::new(1.0, crate::theme::g(if rresp.hovered() { 140 } else { 96 })), egui::StrokeKind::Inside);
        }
        p.text(rr.center(), Align2::CENTER_CENTER, "Raw", FontId::proportional(12.0), if self.browser_raw { crate::theme::btn_text(ACCENT()) } else { crate::theme::g(170) });
        if rresp.clicked() {
            self.browser_raw = !self.browser_raw;
        }
        self.hint(&rresp, "Raw Preview", "On: presets and kits preview with one plain note or hit. Off: they play a short phrase at the Set's tempo.");
        // the waveform of the last previewed item, with a playhead while it plays
        let wr = Rect::from_min_max(pos2(hc.x + 14.0, prev.top() + 4.0), pos2(rr.left() - 6.0, prev.bottom() - 4.0));
        let wave = self.browser_wave.clone().filter(|(n, _)| self.browser_sel.as_deref() == Some(n.as_str()));
        if let Some((_, data)) = wave {
            let wp = p.with_clip_rect(wr);
            wp.rect_filled(wr, crate::theme::rr(2.0), crate::theme::g(40));
            let n = data.peaks.len().max(1);
            let mid = wr.center().y;
            let h = wr.height() * 0.5;
            let w = wr.width().max(1.0) as usize;
            for x in 0..w {
                // (audio with no frames has no peaks: drawn flat, not a crash - #529)
                let (lo, hi) = data.peaks.get((x * n / w).min(n - 1)).copied().unwrap_or((0.0, 0.0));
                let xx = wr.left() + x as f32 + 0.5;
                wp.line_segment([pos2(xx, mid - hi.min(1.0) * h), pos2(xx, mid - lo.max(-1.0) * h + 0.5)], Stroke::new(1.0, crate::theme::g(150)));
            }
            // (from the read-only view: no lock on the engine every frame the waveform shows)
            let playing = (self.rv.preview.0 == std::sync::Arc::as_ptr(&data) as usize).then_some(self.rv.preview.1);
            if let Some(pos) = playing {
                let frac = (pos / data.frames().max(1) as f64).clamp(0.0, 1.0) as f32;
                let px = wr.left() + frac * wr.width();
                wp.line_segment([pos2(px, wr.top()), pos2(px, wr.bottom())], Stroke::new(1.5, Color32::WHITE));
                ui.ctx().request_repaint();
            }
            let wresp = crate::craftpress::press(ui, Id::new("bpreview_wave"), wr, "Preview Waveform", crate::craftpress::Kind::Button, None, false);
            if wresp.clicked() {
                // click the waveform to hear it again from where you clicked
                let at = wresp.interact_pointer_pos().map(|q| ((q.x - wr.left()) / wr.width()).clamp(0.0, 1.0)).unwrap_or(0.0);
                self.engine.lock().preview = Some((data.clone(), at as f64 * data.frames() as f64));
            }
            self.hint(&wresp, "Preview Waveform", "The sound of the selected item. Click anywhere on it to play from there.");
        } else if self.browser_sel.is_some() {
            // like the original: a count in the middle of the strip, not the name
            p.with_clip_rect(prev).text(prev.center(), Align2::CENTER_CENTER, "1 item selected", FontId::proportional(12.0), ITEM_TXT());
        }
    }

    /// The Sound Libraries window: the built-in Core Library, known free libraries to download,
    /// and the folders AbleCraft reads sounds and kits from.
    pub fn libraries_window(&mut self, ctx: &egui::Context) {
        if !self.show_libraries {
            return;
        }
        let mut open = true;
        let mut add = false;
        let mut remove: Option<String> = None;
        crate::craftdlg::tool_window(ctx, "libraries", "Sound Libraries", &mut open, [820.0, 640.0], crate::craftdlg::Place::Middle, |ui| {
            egui::ScrollArea::vertical().id_salt("libraries_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.label(egui::RichText::new("Built in").strong());
            let n = crate::library::core_index().len();
            ui.label(format!("AbleCraft Core Library: {n} sounds and kits made by AbleCraft itself (drum hits, 808s, loops, kits). Free to use in anything."));
            if ui.button("Show in Browser (Places > Packs)").clicked() {
                self.browser_go("place:Packs");
                self.show_browser = true;
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Free libraries to download").strong());
            ui.label(egui::RichText::new("Download a pack, unzip it, then add its folder below. \"Use in anything\" packs are public domain; \"Royalty-free\" ones are free in your music but can't be resold; \"Check each sound\" sites mix licences (pick CC0); \"Not for releases\" is for practice only. Download only from these sites' own pages, never through installers or other mirrors.").color(DIM()));
            egui::Grid::new("freelibs").num_columns(4).spacing(vec2(12.0, 6.0)).show(ui, |ui| {
                for (name, what, lic, url) in crate::library::FREE_LIBRARIES {
                    ui.label(*name);
                    ui.label(egui::RichText::new(*what).color(DIM()));
                    // how freely it may be used: green for anything, amber to check, red-ish
                    // for not in released music
                    let lc = match lic {
                        crate::library::Licence::Anything => Color32::from_rgb(120, 200, 120),
                        crate::library::Licence::RoyaltyFree => Color32::from_rgb(150, 190, 220),
                        crate::library::Licence::PerSound => Color32::from_rgb(230, 190, 100),
                        crate::library::Licence::NonCommercial => Color32::from_rgb(230, 130, 110),
                    };
                    ui.label(egui::RichText::new(lic.label()).color(lc));
                    if ui.button("Open Website").clicked() {
                        crate::library::open_url(url);
                    }
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Your folders").strong());
            ui.label(egui::RichText::new("Audio files and .ackit drum kits in these folders show up under Places, Drums and Samples.").color(DIM()));
            for f in &self.prefs.places {
                ui.horizontal(|ui| {
                    ui.label(f);
                    if ui.small_button("Remove").clicked() {
                        remove = Some(f.clone());
                    }
                });
            }
            if ui.button("Add Folder...").clicked() {
                add = true;
            }
            });
        });
        if let Some(f) = remove {
            self.remove_place(&f);
        }
        if add {
            self.add_browser_folder();
        }
        if !open {
            self.show_libraries = false;
        }
    }

    /// The Info View: a box in the bottom-left corner (next to the Clip/Device View) with a title
    /// strip naming the control under the pointer and a few lines on what it does.
    pub fn info_view(&self, ui: &egui::Ui, r: Rect) {
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, crate::theme::rr(2.0), crate::theme::g(54));
        let strip = Rect::from_min_size(r.min, vec2(r.width(), 20.0));
        p.rect_filled(strip, egui::CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, crate::theme::g(70));
        let (title, text) = self.info_last.clone().unwrap_or_else(|| {
            ("Info View".into(), "Point at any control and this box tells you its name and what it does. Click the i at the bottom left to hide it.".into())
        });
        // semi-bold title: the regular face drawn twice, half a pixel apart
        for dx in [0.0, 0.5] {
            p.text(pos2(strip.left() + 7.0 + dx, strip.center().y), Align2::LEFT_CENTER, &title, FontId::proportional(12.5), crate::theme::g(222));
        }
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = r.width() - 14.0;
        job.append(&text, 0.0, egui::TextFormat { font_id: FontId::proportional(12.5), color: crate::theme::g(222), line_height: Some(19.0), ..Default::default() });
        let galley = ui.painter().layout_job(job);
        p.galley(pos2(r.left() + 7.0, strip.bottom() + 4.0), galley, crate::theme::g(222));
    }

    /// Arrow keys while the pointer is over the browser: Up/Down move the selection through the
    /// visible list, Right opens a device's presets (or plays a sample), Left closes them again.
    fn browser_keys(&mut self, ui: &egui::Ui, full: Rect, rows: &[Row], display: &[(usize, bool, bool)]) {
        let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| full.contains(p));
        self.browser_hover = over && self.show_browser;
        if !over || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (up, down, left, right) = ui.input(|i| {
            (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight))
        });
        if !(up || down || left || right) {
            return;
        }
        let cat = self.browser_cat.clone();
        let searching = !self.browser_filter.is_empty();
        // the rows a person can see right now (closed folders and closed devices hide theirs)
        let mut visible: Vec<(usize, bool, bool)> = vec![];
        let mut open_dev: Option<&str> = None;
        for &(ri, nested, kids) in display {
            let r = &rows[ri];
            if let Some(g) = &r.group {
                // every folder on the way down must be open
                let parts: Vec<&str> = g.split('/').collect();
                if !searching && !(0..parts.len()).all(|d| self.browser_open.contains(&format!("{cat}/{}", parts[..=d].join("/")))) {
                    continue;
                }
            }
            if nested {
                if open_dev != r.parent.as_deref() {
                    continue;
                }
            } else {
                open_dev = (kids && self.browser_open.contains(&format!("{cat}/dev/{}", r.name))).then_some(r.name.as_str());
            }
            // (not an empty folder's placeholder: nothing to pick there, and Up/Down got stuck
            // on them - #627)
            if r.item.is_none() && r.name.is_empty() {
                continue;
            }
            visible.push((ri, nested, kids));
        }
        if visible.is_empty() {
            return;
        }
        // (the selected row itself; else the first of its name)
        let cur = visible.iter().position(|(ri, _, _)| self.is_browser_sel(&rows[*ri])).or_else(|| self.browser_sel.as_ref().and_then(|s| visible.iter().position(|(ri, _, _)| &rows[*ri].name == s)));
        if up || down {
            let n = visible.len() as i64;
            let next = match cur {
                Some(i) => (i as i64 + if down { 1 } else { -1 }).clamp(0, n - 1) as usize,
                None => 0,
            };
            self.select_browser_row(&rows[visible[next].0]);
            // (the list scrolls to it as it is drawn: past the last row in view, the selection went
            // on unseen - #1481)
            ui.ctx().data_mut(|m| m.insert_temp(Id::new("browser_follow"), true));
            return;
        }
        let Some(i) = cur else { return };
        let (ri, nested, kids) = visible[i];
        let r = &rows[ri];
        let key = format!("{cat}/dev/{}", r.name);
        if right {
            if kids {
                self.browser_open.insert(key);
            } else if let Some(item) = r.item.clone() {
                let name = r.name.clone();
                self.preview_item(&name, &item);
            }
        } else if left {
            if kids {
                self.browser_open.remove(&key);
            } else if nested
                && let Some(parent) = r.parent.clone() {
                    self.browser_open.remove(&format!("{cat}/dev/{parent}"));
                    match rows.iter().find(|x| x.name == parent && x.parent.is_none()) {
                        Some(pr) => self.select_browser_row(pr),
                        None => {
                            self.browser_sel = Some(parent);
                            self.browser_sel_key = None;
                        }
                    }
                }
        }
    }

    /// The picked tags of filter groups that are hidden go with them: kept, the Results bar counted a
    /// filter that wasn't there, and showing the group again brought it back (#1629).
    fn drop_hidden_tags(&mut self) {
        let hidden = &self.prefs.hidden_tag_groups;
        self.browser_tags.retain(|k| !hidden.iter().any(|g| k.starts_with(&format!("{g}:"))));
    }

    /// File > Locate Missing Samples: the person picks the folder their samples are in (for a
    /// Set made with the original, its sound library on their own computer); it is added to
    /// Places and every sample the Set is missing is looked for there and loaded. Nothing is
    /// copied: AbleCraft plays the files where they are.
    pub fn locate_missing_samples(&mut self) {
        let dialog = craft_dialogs::FileDialog::folder().title("Folder with the missing samples");
        self.ask_file(dialog, |app, _, d| app.relink_from(d));
    }

    /// Adds `d` to the browser's Places and looks for the Set's missing samples in every Place.
    pub(crate) fn relink_from(&mut self, d: std::path::PathBuf) {
        crate::library::look_again();
        let s = d.to_string_lossy().to_string();
        if !self.prefs.places.contains(&s) {
            self.prefs.places.push(s);
            self.prefs.save();
        }
        let folders: Vec<std::path::PathBuf> = self.prefs.places.iter().map(std::path::PathBuf::from).collect();
        let (found, missing) = self.song.relink_missing(&folders);
        // (an edit like any other: an undo step - so an Undo later doesn't bring back the old
        // paths without their sound - and the "Save changes?" prompt)
        if found > 0 {
            self.changed();
        }
        self.notify(&if found + missing == 0 {
            "No samples are missing in this Set.".into()
        } else if missing == 0 {
            format!("Found all {found} missing samples.")
        } else {
            format!("Found {found} samples; {missing} still missing (pick the folder that holds them, or a folder above it).")
        });
    }

    pub fn add_browser_folder(&mut self) {
        self.ask_file_any_set(craft_dialogs::FileDialog::folder(), |app, _, d| {
            let s = d.to_string_lossy().to_string();
            if !app.prefs.places.contains(&s) {
                app.prefs.places.push(s.clone());
                app.prefs.save();
            }
            app.browser_go(&format!("folder:{s}"));
        });
    }
}

/// The picked filter tags by group ("Group:tag" split once), for `row_passes`.
fn picked_by_group(picked: &HashSet<String>) -> HashMap<String, HashSet<String>> {
    let mut m: HashMap<String, HashSet<String>> = HashMap::new();
    for k in picked {
        if let Some((g, t)) = k.split_once(':') {
            m.entry(g.to_string()).or_default().insert(t.to_string());
        }
    }
    m
}

/// A Show Similar Files search running on its thread: its answer comes on `rx`. Let go (another
/// search started, the section left), it tells its thread to stop, so searches nobody waits for
/// don't go on reading thousands of samples (#640).
pub struct SimilarJob {
    pub rx: std::sync::mpsc::Receiver<Vec<std::path::PathBuf>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for SimilarJob {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The samples Show Similar Files compares, in the order they are kept up to `max`, each once:
/// the chosen sample's own folder first, then the Places and the core library in turn - one
/// sample from each, round and round - so each gets its share. (An alphabetical cut dropped every
/// path that sorted late - #639; one Place after another, the first filled what the own folder
/// left and the others were never compared - #695.)
fn similar_candidates(own: Vec<std::path::PathBuf>, places: Vec<Vec<std::path::PathBuf>>, core: Vec<std::path::PathBuf>, max: usize) -> Vec<std::path::PathBuf> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for p in own {
        if out.len() >= max {
            return out;
        }
        if seen.insert(p.clone()) {
            out.push(p);
        }
    }
    let mut lists: Vec<std::vec::IntoIter<std::path::PathBuf>> = places.into_iter().chain(std::iter::once(core)).map(Vec::into_iter).collect();
    loop {
        let mut any = false;
        for list in lists.iter_mut() {
            if out.len() >= max {
                return out;
            }
            if let Some(p) = list.next() {
                any = true;
                if seen.insert(p.clone()) {
                    out.push(p);
                }
            }
        }
        if !any {
            return out;
        }
    }
}

impl App {
    /// Show Similar Files for `target`: the samples are gathered and compared on a thread of
    /// their own - reading and comparing thousands of samples stopped the window (#76) - at most
    /// `SIMILAR_MAX` of them (`similar_candidates`); the browser shows "Looking for similar
    /// samples..." until the answer comes. Starting another, or leaving, stops this one
    /// (`SimilarJob`). False when the thread couldn't start.
    pub(crate) fn start_similar(&mut self, target: std::path::PathBuf) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        let places = self.prefs.places.clone();
        let target_job = target.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_job = stop.clone();
        let started = std::thread::Builder::new().name("similar-samples".into()).spawn(move || {
            let samples = |dir: &std::path::Path| crate::library::scan_dir(dir).into_iter().filter(|i| !i.is_kit).map(|i| i.path).collect::<Vec<_>>();
            let own = target_job.parent().map(samples).unwrap_or_default();
            let mut in_places = vec![];
            for pl in places {
                if stop_job.load(Relaxed) {
                    return;
                }
                in_places.push(samples(std::path::Path::new(&pl)));
            }
            let core = crate::library::core_index().iter().filter(|i| !i.is_kit).map(|i| i.path.clone()).collect();
            let cands = similar_candidates(own, in_places, core, SIMILAR_MAX);
            if stop_job.load(Relaxed) {
                return;
            }
            let _ = tx.send(crate::library::similar_samples(&target_job, &cands, 40, &stop_job));
        });
        if started.is_err() {
            return false;
        }
        self.browser_similar_found.clear();
        // (the search it replaces, if any, is told to stop as it is let go)
        self.browser_similar_job = Some(SimilarJob { rx, stop });
        self.browser_similar = Some(target);
        true
    }
}

/// Each group's tags that some row passing the other groups' picks has: worked out once a frame,
/// so a filter chip looks itself up instead of scanning every row (#168).
fn live_tags<'a>(rows: &'a [Row], sections: &[&'a str], picked: &HashMap<String, HashSet<String>>) -> HashMap<&'a str, HashSet<&'a str>> {
    sections
        .iter()
        .map(|&sec| {
            let tags = rows.iter().filter(|r| row_passes(r, sections, picked, Some(sec))).flat_map(|r| r.tags.iter().filter(|(s, _)| *s == sec).map(|(_, t)| t.as_str())).collect();
            (sec, tags)
        })
        .collect()
}

/// Group `sec`'s tags, each once, in the order the rows first have them (a set of those seen:
/// a search of the list for every row grew with rows times tags - #168).
fn group_tags(rows: &[Row], sec: &str) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut tags = vec![];
    for r in rows {
        for (s, t) in &r.tags {
            if *s == sec && seen.insert(t.as_str()) {
                tags.push(t.clone());
            }
        }
    }
    tags
}

/// The rows left by the picked tags: those that match in every section that has a pick, a
/// device whose preset matches (picking Bass keeps every instrument with a bass sound, just those
/// sounds inside it), and a preset whose device matches. Each row is judged as itself, by its
/// identity (`row_key`): by name, a row stayed when another of that name matched - two
/// 'Kick 01.wav' in different folders with different tags (#864). (A preset knows its device by
/// name only, as the list shows it.)
fn keep_tagged(rows: &mut Vec<Row>, sections: &[&str], picked: &HashMap<String, HashSet<String>>) {
    let pass = |r: &Row| row_passes(r, sections, picked, None);
    let passed: HashSet<String> = rows.iter().filter(|r| r.parent.is_none() && pass(r)).map(row_key).collect();
    let passed_devices: HashSet<String> = rows.iter().filter(|r| r.parent.is_none() && pass(r)).map(|r| r.name.clone()).collect();
    let via_child: HashSet<String> = rows.iter().filter(|r| pass(r)).filter_map(|r| r.parent.clone()).collect();
    rows.retain(|r| match &r.parent {
        None => passed.contains(&row_key(r)) || via_child.contains(&r.name),
        Some(p) => pass(r) || passed_devices.contains(p),
    });
}

/// Whether a row has a picked tag in every group with picks (but `except`), building no strings.
fn row_passes(r: &Row, sections: &[&str], picked: &HashMap<String, HashSet<String>>, except: Option<&str>) -> bool {
    sections.iter().filter(|s| Some(**s) != except).all(|sec| match picked.get(*sec) {
        None => true,
        Some(want) => want.is_empty() || r.tags.iter().any(|(s, t)| s == sec && want.contains(t)),
    })
}

#[cfg(test)]
mod list_tests {
    use super::*;

    /// Folders that all hold the same names: each row's folder is looked for once and only the names that
    /// still read alike are worked out again (#1890).
    #[test]
    fn many_folders_of_the_same_names_are_told_apart() {
        let dir = crate::test_dir::TestDir::new("samples-1890");
        let mut app = App::for_tests();
        for a in ["A", "B", "C"] {
            let place = dir.join(a).join("Drums");
            std::fs::create_dir_all(&place).unwrap();
            for k in 0..40 {
                std::fs::write(place.join(format!("zz Kick {k}.wav")), b"x").unwrap();
            }
            app.prefs.places.push(place.to_string_lossy().into_owned());
        }
        app.browser_go("Samples");
        let before = PLACED.get();
        let (rows, _) = app.rows_for("Samples");
        assert_eq!(PLACED.get() - before, 120, "each row's folder once, and none for a name that is there once");
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).filter(|n| n.contains("zz Kick")).collect();
        assert_eq!(names.len(), 120);
        let sep = std::path::MAIN_SEPARATOR;
        for a in ["A", "B", "C"] {
            assert_eq!(names.iter().filter(|n| n.starts_with(&format!("{a}{sep}Drums{sep}zz Kick "))).count(), 40, "{names:?}");
        }
    }

    fn r(name: &str, parent: Option<&str>) -> Row {
        let mut x = row(None, name, BrowserItem::Effect("room_reverb"), &[]);
        x.parent = parent.map(str::to_string);
        x
    }

    #[test]
    fn presets_follow_their_device_and_orphans_stand_alone() {
        let rows = vec![r("Reverb", None), r("Large Hall", Some("Reverb")), r("Amp", None), r("Small Room", Some("Reverb")), r("Slapback", Some("Delay"))];
        let order: Vec<(&str, bool, bool)> = display_order(&rows, false).into_iter().map(|(i, n, k)| (rows[i].name.as_str(), n, k)).collect();
        assert_eq!(order, vec![("Amp", false, false), ("Reverb", false, true), ("Large Hall", true, false), ("Small Room", true, false), ("Slapback", false, false)]);
    }

    /// A list of 20,000 rows is ordered in one pass per row, not a scan of every row per row
    /// (it is ordered every frame, #168).
    #[test]
    fn a_long_list_is_ordered_quickly() {
        let mut rows = vec![];
        for k in 0..10_000 {
            rows.push(r(&format!("Device {k}"), None));
            rows.push(r(&format!("Preset {k}"), Some(&format!("Device {k}"))));
        }
        let t0 = std::time::Instant::now();
        let order = display_order(&rows, false);
        assert_eq!(order.len(), 20_000);
        assert!(t0.elapsed().as_secs_f64() < 0.2, "{:?}", t0.elapsed());
    }
}

/// The space a menu line keeps on its left for a tick, so ticked and plain lines line up.
const CHECK_PAD: &str = "      ";

/// A menu line that turns `on` on or off, with a tick in the left margin when on (like the
/// original's menus). True when it changed.
fn check_item(ui: &mut egui::Ui, on: &mut bool, label: &str) -> bool {
    let text = if *on { format!("\u{2713}   {label}") } else { format!("{CHECK_PAD}{label}") };
    if ui.add(egui::Button::new(text).frame(false)).clicked() {
        *on = !*on;
        ui.close();
        return true;
    }
    false
}

/// The file a browser item stands for, if it is one.
fn item_file(item: &BrowserItem) -> Option<&std::path::Path> {
    match item {
        BrowserItem::Sample(p) | BrowserItem::UserGroove(p) | BrowserItem::TuningFile(p) | BrowserItem::Kit(p) | BrowserItem::SetFile(p) | BrowserItem::DevicePreset(p) => Some(p.as_path()),
        _ => None,
    }
}

/// A file time as the list shows it: "2026-11-27 14:05" (local time is not known without a
/// time-zone table, so it is UTC, which keeps the order right).
pub(crate) fn date_text(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // days since 1970-01-01 to a calendar date (Howard Hinnant's civil-from-days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rem / 3600, rem % 3600 / 60)
}

/// Where an item lives, for the Place column: built into AbleCraft, the Core Library, the
/// User Library, or one of the person's own folders (by its name).
pub(crate) fn item_place(item: &BrowserItem, places: &[String]) -> String {
    let Some(p) = item_file(item) else { return "Built-in".to_string() };
    let core = crate::library::library_dir();
    if p.starts_with(&core) {
        return "Core Library".to_string();
    }
    if p.starts_with(crate::library::user_library_dir()) {
        return "User Library".to_string();
    }
    for f in places {
        if p.starts_with(f) {
            return std::path::Path::new(f).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| f.clone());
        }
    }
    p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// How well each name matches a search, as a rank (1 = best): a whole-name match, then names
/// that start with the words, then names holding them; equal matches keep the list's order.
/// Empty with no search (nothing to rank by).
pub(crate) fn search_ranks(names: &[String], query: &str) -> std::collections::HashMap<String, usize> {
    let q = query.trim().to_lowercase();
    let mut out = std::collections::HashMap::new();
    if q.is_empty() {
        return out;
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let score = |n: &str| -> Option<u32> {
        let l = n.to_lowercase();
        if !words.iter().all(|w| l.contains(w)) {
            return None;
        }
        let stem = l.rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or(l.clone());
        Some(if stem == q {
            0
        } else if l.starts_with(&q) {
            1
        } else if words.iter().all(|w| l.split(|c: char| !c.is_alphanumeric()).any(|t| t.starts_with(w))) {
            2
        } else {
            3
        })
    };
    let mut scored: Vec<(u32, usize, &String)> = names.iter().enumerate().filter_map(|(i, n)| score(n).map(|s| (s, i, n))).collect();
    scored.sort();
    for (k, (_, _, n)) in scored.into_iter().enumerate() {
        out.entry(n.clone()).or_insert(k + 1);
    }
    out
}

#[cfg(test)]
mod column_tests {
    use super::*;

    #[test]
    fn dates_read_as_calendar_days() {
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(0);
        assert_eq!(date_text(t), "1970-01-01 00:00");
        // 2024-02-29 12:34 UTC (a leap day)
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_709_210_040);
        assert_eq!(date_text(t), "2024-02-29 12:34");
    }

    #[test]
    fn ranks_put_the_best_match_first() {
        let names: Vec<String> = ["Snare Tight.wav", "Kick Deep.wav", "Kick.wav", "Big Kick.wav", "Hat.wav"].iter().map(|s| s.to_string()).collect();
        let r = search_ranks(&names, "kick");
        assert_eq!(r.get("Kick.wav"), Some(&1));
        assert_eq!(r.get("Kick Deep.wav"), Some(&2));
        assert_eq!(r.get("Big Kick.wav"), Some(&3));
        assert!(!r.contains_key("Hat.wav"));
        assert!(search_ranks(&names, "  ").is_empty());
    }

    #[test]
    fn places_name_where_a_file_lives() {
        assert_eq!(item_place(&BrowserItem::Groove(0), &[]), "Built-in");
        let core = crate::library::library_dir().join("Drums").join("k.wav");
        assert_eq!(item_place(&BrowserItem::Sample(core), &[]), "Core Library");
        let mine = std::path::PathBuf::from("D:/Sounds/My Kits/k.wav");
        assert_eq!(item_place(&BrowserItem::Sample(mine), &["D:/Sounds/My Kits".to_string()]), "My Kits");
    }
}

/// The device kind a browser item loads (a device itself, or a preset of one).
fn item_device(item: &BrowserItem) -> Option<&'static str> {
    match item {
        BrowserItem::Effect(id) => Some(id),
        BrowserItem::EffectPreset(i) => EFFECT_PRESETS.get(*i).map(|p| p.1),
        BrowserItem::Instrument(i) => INSTRUMENT_PRESETS.get(*i).map(|p| p.1),
        BrowserItem::Drum(i) => DRUM_PRESETS.get(*i).map(|p| p.1),
        _ => None,
    }
}

/// The modulators (devices that move another device's control: drop one on a track, then Map
/// it), each with its presets inside it.
fn modulator_rows() -> Vec<Row> {
    let mut rows = vec![];
    for info in crate::fx::modulators() {
        rows.push(row(None, info.name, BrowserItem::Effect(info.id), &[("Devices", "Modulators"), ("Creator", "AbleCraft")]));
        for (i, p) in EFFECT_PRESETS.iter().enumerate() {
            if p.1 == info.id {
                let mut r = row(None, p.0, BrowserItem::EffectPreset(i), &[("Devices", "Modulators"), ("Creator", "AbleCraft")]);
                r.parent = Some(info.name.to_string());
                rows.push(r);
            }
        }
    }
    rows
}

#[cfg(test)]
mod folder_tests {
    use super::*;

    /// The project folder's WAVs and the files' dates are read from disk once, not every frame,
    /// and read again when a section is opened (#75, #78).
    #[test]
    fn folder_lists_and_dates_are_read_once() {
        let dir = crate::test_dir::TestDir::new("wavcache");
        let a = dir.join("a.wav");
        std::fs::write(&a, b"RIFF").unwrap();
        refresh_folders();
        assert_eq!(wav_files_cached(&dir, 400).len(), 1);
        let d0 = file_date(&a);
        std::fs::write(dir.join("b.wav"), b"RIFF").unwrap();
        let _ = std::fs::remove_file(&a);
        assert!(wav_files_cached(&dir, 400)[0].ends_with("a.wav"), "the list read before, not the disk again");
        assert_eq!(file_date(&a), d0, "the date asked once");
        refresh_folders();
        let now = wav_files_cached(&dir, 400);
        assert_eq!(now.len(), 1);
        assert!(now[0].ends_with("b.wav"), "opened again: read afresh");
        assert_eq!(file_date(&a), None);
    }

    /// Expand All opens every level of a nested folder, so the deepest one shows.
    #[test]
    fn expand_all_opens_every_level() {
        assert_eq!(
            folder_levels("place:Packs", "Core Library/Drums/Kits"),
            vec!["place:Packs/Core Library", "place:Packs/Core Library/Drums", "place:Packs/Core Library/Drums/Kits"]
        );
        assert_eq!(folder_levels("x", "One"), vec!["x/One"]);
    }

    /// Every kind of file in a folder the person added, and a tuning in the User Library, is
    /// listed as what it is, so a double-click loads it (#1178).
    #[test]
    fn files_in_folders_are_listed_as_what_they_are() {
        use crate::library::{GROOVE_EXT, KIT_EXT, PRESET_EXT, SCALA_EXT};
        let dir = crate::test_dir::TestDir::new("folder-kinds");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for (name, ext) in [("a", "wav"), ("b", PRESET_EXT), ("c", GROOVE_EXT), ("d", SCALA_EXT), ("e", "ablecraft"), ("f", KIT_EXT), ("sub/g", PRESET_EXT)] {
            std::fs::write(dir.join(format!("{name}.{ext}")), b"x").unwrap();
        }
        refresh_folders();
        let kind = |i: &Option<BrowserItem>| match i {
            Some(BrowserItem::Sample(_)) => "sample",
            Some(BrowserItem::DevicePreset(_)) => "preset",
            Some(BrowserItem::UserGroove(_)) => "groove",
            Some(BrowserItem::TuningFile(_)) => "tuning",
            Some(BrowserItem::SetFile(_)) => "set",
            Some(BrowserItem::Kit(_)) => "kit",
            _ => "other",
        };
        let app = App::for_tests();
        let list = |rows: &[Row]| {
            let mut v: Vec<(char, &str, Option<String>)> = rows.iter().map(|r| (r.name.chars().next().unwrap(), kind(&r.item), r.group.clone())).collect();
            v.sort();
            v
        };
        let added = app.rows_for(&format!("folder:{}", dir.display())).0;
        let want = [('a', "sample"), ('b', "preset"), ('c', "groove"), ('d', "tuning"), ('e', "set"), ('f', "kit")].map(|(n, k)| (n, k, None));
        assert_eq!(list(&added), [&want[..], &[('g', "preset", Some("sub".to_string()))]].concat());
        // (the User Library's list is made of the same rows, under its folder's name)
        let lib = folder_rows(&dir, &dir, Some("Tunings"));
        assert!(lib.iter().any(|r| kind(&r.item) == "tuning" && r.group.as_deref() == Some("Tunings")));
    }

    /// Samples of one file name in two folders are both in All, each by its folder (#1179).
    #[test]
    fn all_lists_every_sample_of_a_name() {
        let mut app = App::for_tests();
        let dir = std::path::PathBuf::from("samples");
        let files = ["808/Kick.wav", "909/Kick.wav", "909/Snare.wav"].map(|f| dir.join(f));
        app.sample_dir = Some(dir);
        app.sample_files = files.to_vec();
        app.prefs.show_ext = true;
        let rows = app.rows_for("All").0;
        let shown = |f: &std::path::PathBuf| rows.iter().filter(|r| matches!(&r.item, Some(BrowserItem::Sample(p)) if p == f)).map(|r| r.name.replace('\\', "/")).collect::<Vec<_>>();
        assert_eq!(files.each_ref().map(shown), [vec!["808/Kick.wav"], vec!["909/Kick.wav"], vec!["Snare.wav"]]);
        // and nothing twice
        let mut seen = std::collections::HashSet::new();
        for r in &rows {
            assert!(seen.insert((r.parent.clone(), r.name.clone(), r.icon as u8)), "{} is listed twice", r.name);
        }
    }
}

#[cfg(test)]
mod tests {
    /// A file copied into a folder from outside shows up once its section is opened again from
    /// the sidebar: the folder's scan isn't kept for the whole session (#419).
    #[test]
    fn opening_a_section_again_reads_its_folders_afresh() {
        // (a folder of its own: places.rs's test used the same name, and the two ran side by side)
        let dir = crate::test_dir::TestDir::new("browser-places");
        let wav = |name: &str| {
            let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
            let mut w = hound::WavWriter::create(dir.join(name), spec).unwrap();
            for _ in 0..480 {
                w.write_sample(0i16).unwrap();
            }
            w.finalize().unwrap();
        };
        wav("one.wav");
        let mut app = crate::app::App::for_tests();
        app.browser_go("Places");
        let before = super::folder_items(&dir).len();
        wav("two.wav");
        assert_eq!(super::folder_items(&dir).len(), before, "kept while the section stays open");
        app.browser_go("Places");
        let after = super::folder_items(&dir).len();
        assert_eq!(after, before + 1, "the new file shows up");
    }
}

/// The filter chips' checks are worked out from the picks split once, with no strings built per
/// row and chip; on 20,000 rows a whole frame's worth stays quick (#168).
#[cfg(test)]
mod tag_filter_tests {
    use super::*;

    #[test]
    fn filter_checks_pick_the_right_rows_quickly() {
        let rows: Vec<Row> = (0..20_000).map(|k| {
            let ty = ["Bass", "Pad", "Lead"][k % 3];
            let ch = ["Warm", "Bright"][k % 2];
            row(None, format!("Item {k}"), BrowserItem::Sample(format!("{k}.wav").into()), &[("Sounds", ty), ("Character", ch)])
        }).collect();
        let sections = ["Sounds", "Character"];
        let picked = picked_by_group(&["Sounds:Bass".to_string()].into_iter().collect());
        let t0 = std::time::Instant::now();
        let mut live: Vec<usize> = vec![];
        for _ in 0..10 {
            live = sections.iter().map(|&sec| rows.iter().filter(|r| row_passes(r, &sections, &picked, Some(sec))).count()).collect();
        }
        let took = t0.elapsed();
        // Sounds' chips see every row (its own pick set aside); Character's see the basses only
        assert_eq!(live, vec![20_000, 6_667]);
        assert_eq!(rows.iter().filter(|r| row_passes(r, &sections, &picked, None)).count(), 6_667);
        assert!(took < std::time::Duration::from_millis(500), "ten frames' checks took {took:?}");
    }

    /// Two samples named 'Kick 01.wav' in different folders, only one tagged Bass: picking Bass
    /// lists that one only - by name, the other stayed too (#864).
    #[test]
    fn the_tag_filter_judges_each_row_as_itself() {
        let mut rows = vec![
            row(Some("Drums A"), "Kick 01.wav", BrowserItem::Sample("a/Kick 01.wav".into()), &[("Sounds", "Bass")]),
            row(Some("Drums B"), "Kick 01.wav", BrowserItem::Sample("b/Kick 01.wav".into()), &[("Sounds", "Pad")]),
        ];
        keep_tagged(&mut rows, &["Sounds"], &picked_by_group(&["Sounds:Bass".to_string()].into_iter().collect()));
        let groups: Vec<&str> = rows.iter().map(|r| r.group.as_deref().unwrap_or("")).collect();
        assert_eq!(groups, vec!["Drums A"]);
    }

    /// Show Similar Files gathers and compares the samples on a thread of its own: the call
    /// returns at once with the work under way (the window keeps drawing; it compared every
    /// sample before returning - #76), and the answer that comes back lists the folder's other
    /// samples.
    #[test]
    fn show_similar_files_looks_on_a_thread_of_its_own() {
        let dir = crate::test_dir::TestDir::new("similar");
        let spec = hound::WavSpec { channels: 1, sample_rate: 22_050, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        for (name, hz) in [("a.wav", 220.0f32), ("b.wav", 230.0), ("c.wav", 880.0)] {
            let mut w = hound::WavWriter::create(dir.join(name), spec).unwrap();
            for k in 0..11_025 {
                w.write_sample(((k as f32 * hz * std::f32::consts::TAU / 22_050.0).sin() * 12_000.0) as i16).unwrap();
            }
            w.finalize().unwrap();
        }
        let mut app = App::for_tests();
        app.prefs.places = vec![dir.path().to_string_lossy().into_owned()];
        let t0 = std::time::Instant::now();
        assert!(app.start_similar(dir.join("a.wav")), "the search started");
        let took = t0.elapsed();
        assert!(app.browser_similar_job.is_some() && app.browser_similar_found.is_empty(), "the answer comes later, from the job");
        assert!(took < std::time::Duration::from_millis(500), "the call returned at once: {took:?}");
        let found = app.browser_similar_job.take().unwrap().rx.recv_timeout(std::time::Duration::from_secs(120)).expect("the answer");
        assert!(found.contains(&dir.join("b.wav")) && found.contains(&dir.join("c.wav")), "the folder's other samples: {found:?}");
        // a search let go is told to stop, and a stopped search reads no more files (#640)
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (_tx, rx) = std::sync::mpsc::channel();
        drop(SimilarJob { rx, stop: stop.clone() });
        assert!(stop.load(std::sync::atomic::Ordering::Relaxed), "letting the job go stops its search");
        let cands = vec![dir.join("b.wav"), dir.join("c.wav")];
        assert!(crate::library::similar_samples(&dir.join("a.wav"), &cands, 40, &stop).is_empty(), "a stopped search compares nothing");
        assert_eq!(crate::library::similar_samples(&dir.join("a.wav"), &cands, 40, &std::sync::atomic::AtomicBool::new(false)).len(), 2);
    }

    /// The samples kept for Show Similar Files, past the cap: the chosen sample's own folder
    /// first, then the Places and the core library in turn - not the first ones alphabetically,
    /// which dropped a whole Place, the sample's own folder too (#639).
    #[test]
    fn similar_files_keep_the_samples_own_folder_and_places() {
        let p = |s: &str| std::path::PathBuf::from(s);
        let core: Vec<_> = (0..4).map(|k| p(&format!("C:/core/{k}.wav"))).collect();
        let d: Vec<_> = (0..4).map(|k| p(&format!("D:/samples/{k}.wav"))).collect();
        let e: Vec<_> = (0..4).map(|k| p(&format!("E:/loops/{k}.wav"))).collect();
        let own = e.clone();
        let kept = similar_candidates(own, vec![d.clone(), e.clone()], core.clone(), 6);
        assert_eq!(kept.len(), 6);
        assert!(e.iter().all(|x| kept.contains(x)), "the sample's own folder is kept: {kept:?}");
        assert!(kept[4..].iter().any(|x| d.contains(x)) && kept[4..].iter().any(|x| core.contains(x)), "then the other Place and the core library in turn: {kept:?}");
        let unique: HashSet<_> = kept.iter().collect();
        assert_eq!(unique.len(), kept.len(), "each once");
    }

    /// Two Places of thousands of samples each, past the cap with the own folder: both are
    /// compared, each about half of what is left - the first filled it and the second was never
    /// compared (#695).
    #[test]
    fn similar_files_share_the_cap_among_the_places() {
        let p = |s: String| std::path::PathBuf::from(s);
        let own: Vec<_> = (0..100).map(|k| p(format!("D:/drums/own{k}.wav"))).collect();
        let d: Vec<_> = (0..5_000).map(|k| p(format!("D:/drums/{k}.wav"))).collect();
        let e: Vec<_> = (0..5_000).map(|k| p(format!("E:/loops/{k}.wav"))).collect();
        let core: Vec<_> = (0..500).map(|k| p(format!("C:/core/{k}.wav"))).collect();
        let kept = similar_candidates(own, vec![d.clone(), e.clone()], core.clone(), SIMILAR_MAX);
        let count = |from: &[std::path::PathBuf]| kept.iter().filter(|x| from.contains(x)).count();
        assert_eq!(kept.len(), SIMILAR_MAX);
        assert!(count(&e) > 1_500, "the second Place has its share: {}", count(&e));
        assert!(count(&d) > 1_500 && count(&core) == 500, "the first Place {} and the core library {}", count(&d), count(&core));
    }

    /// A folder of 30,000 samples, each with a tag of its own (30,000 chips): a frame's filter
    /// work - the groups' tag lists and which chips would leave rows - stays in step with the
    /// rows, not rows times chips (#168: it froze the window).
    #[test]
    fn many_tags_on_many_rows_stay_quick() {
        let sections = ["Sounds", "Character"];
        let picked = picked_by_group(&["Character:Warm".to_string()].into_iter().collect());
        // a frame's filter work for `n` rows, the best of five runs, what it found, and the best
        // time of one plain pass over the rows' tags (copying each, as the list does)
        let work = |n: usize| -> (std::time::Duration, usize, Vec<String>, usize, std::time::Duration) {
            let rows: Vec<Row> = (0..n).map(|k| {
                let own = format!("Tag {k}");
                row(None, format!("Item {k}"), BrowserItem::Sample(format!("{k}.wav").into()), &[("Sounds", own.as_str()), ("Character", ["Warm", "Bright"][k % 2])])
            }).collect();
            let (mut best, mut pass) = (std::time::Duration::MAX, std::time::Duration::MAX);
            let mut found = (0, vec![], 0);
            for _ in 0..5 {
                let live = live_tags(&rows, &sections, &picked);
                let t0 = std::time::Instant::now();
                let copied: Vec<String> = rows.iter().flat_map(|r| r.tags.iter().filter(|(s, _)| *s == "Sounds").map(|(_, t)| t.clone())).collect();
                pass = pass.min(t0.elapsed());
                std::hint::black_box(copied);
                // (timed: the groups' tag lists, which searched the list for every row - #168)
                let t0 = std::time::Instant::now();
                let sounds = group_tags(&rows, "Sounds");
                best = best.min(t0.elapsed());
                let character = group_tags(&rows, "Character");
                let lit = sounds.iter().filter(|t| live["Sounds"].contains(t.as_str())).count();
                found = (sounds.len(), character, lit);
            }
            (best, found.0, found.1, found.2, pass)
        };
        let (took, n_sounds, character, lit, pass) = work(30_000);
        assert_eq!((n_sounds, character), (30_000, vec!["Warm".to_string(), "Bright".to_string()]), "each tag once, in the rows' order");
        assert_eq!(lit, 15_000, "only the warm items' own tags would leave rows");
        // (against one plain pass over the same rows' tags, timed beside it: work that grows with
        // the rows takes a few passes, a search of the list for every row hundreds - an absolute
        // limit let the slow search pass on a fast machine, and two sizes timed against each
        // other were too close under load - #697)
        let ratio = took.as_secs_f64() / pass.as_secs_f64().max(1e-7);
        // (measured: about 3 with the set of tags seen, 270 to 420 with the old search)
        assert!(ratio < 100.0, "the tag lists took {ratio:.0} plain passes ({took:?}, a pass {pass:?})");
    }
}

/// Tags a person added show with Show File Extensions off as well as on (#625), and the arrow
/// keys pass over empty-folder placeholders (#627).
#[cfg(test)]
mod tag_and_key_tests {
    use super::*;

    /// A favorited tuning and a favorited template track are listed under Favorites, each by a
    /// key of its own; a library clip of the template track's name isn't marked; and a tuning
    /// kept the old way (kind and name) is brought up to date (#861).
    #[test]
    fn favorites_list_tunings_and_template_tracks_by_their_own_key() {
        let mut app = App::for_tests();
        app.prefs.favorites.clear();
        let tuning = app.rows_for("Tunings").0.into_iter().find(|r| matches!(r.item, Some(BrowserItem::Tuning(_)))).expect("a tuning");
        let track = app.rows_for("Templates").0.into_iter().find(|r| matches!(r.item, Some(BrowserItem::TemplateTrack(..)))).expect("a template's track");
        let (tk, kk) = (fav_key(&tuning), fav_key(&track));
        assert!(tk.starts_with("tuning:") && kk.starts_with("template_track:"), "{tk} {kk}");
        app.prefs.favorites = vec![tk.clone(), kk];
        let favs: Vec<String> = app.rows_for("Favorites").0.iter().map(|r| r.name.clone()).collect();
        assert!(favs.contains(&tuning.name) && favs.contains(&track.name), "both listed: {favs:?}");
        let clip = row(None, track.name.clone(), BrowserItem::Clip(0), &[]);
        assert!(!app.is_fav(&clip), "a clip of the same name isn't marked");
        // the old way: kind and name
        app.prefs.favorites = vec![legacy_key(&tuning)];
        app.migrate_favorites();
        assert_eq!(app.prefs.favorites, vec![tk]);
    }

    /// Favorites are kept by what they are and listed from every list: a drum kit from Drums and
    /// a sample in a folder of one's own show under Favorites, and another row of the same name
    /// isn't marked. Kept by name, only rows also in 'All' showed, and every row of the name was
    /// marked (#683).
    #[test]
    fn favorites_are_kept_by_identity_from_every_list() {
        let dir = crate::test_dir::TestDir::new("fav-683");
        let wav = dir.join("Snare Fat.wav");
        crate::engine::write_render(&vec![0.1f32; 4_800], &wav.to_string_lossy(), 48_000).unwrap();
        let mut app = App::for_tests();
        app.prefs.favorites.clear();
        let drums = app.rows_for("Drums").0;
        let kit = drums.iter().find(|r| matches!(r.item, Some(BrowserItem::Drum(_)))).expect("a drum kit in Drums").clone();
        app.prefs.favorites.push(fav_key(&kit));
        let sample = file_row(&wav).expect("a row for the sample");
        app.prefs.favorites.push(fav_key(&sample));
        let favs: Vec<String> = app.rows_for("Favorites").0.iter().map(|r| r.name.clone()).collect();
        assert!(favs.contains(&kit.name), "the kit from Drums is listed: {favs:?}");
        assert!(favs.contains(&"Snare Fat.wav".to_string()), "the sample from a folder of one's own is listed: {favs:?}");
        // another row of the same name - a sample elsewhere - isn't a favorite
        let other = file_row(&dir.join("elsewhere").join("Snare Fat.wav")).expect("a row");
        assert!(!app.is_fav(&other), "the same name elsewhere isn't marked");
    }

    #[test]
    fn my_tags_show_with_extensions_hidden_or_shown() {
        let mut app = App::for_tests();
        let dir = crate::test_dir::TestDir::new("tags");
        let wav = dir.join("kick.wav");
        std::fs::write(&wav, b"RIFF").unwrap();
        let loc = format!("folder:{}", dir.display());
        let mine = |app: &App, shown: &str| -> Vec<String> {
            let (rows, _) = app.rows_for(&loc);
            let r = rows.iter().find(|r| r.name == shown).unwrap_or_else(|| panic!("a row {shown}: {:?}", rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>()));
            r.tags.iter().filter(|(g, _)| *g == "My Tags").map(|(_, t)| t.clone()).collect()
        };
        // added while extensions were hidden (kept under "kick"), and while shown ("kick.wav")
        app.prefs.user_tags.insert("kick".into(), vec!["Punchy".into()]);
        app.prefs.user_tags.insert("kick.wav".into(), vec!["Dry".into()]);
        app.prefs.show_ext = false;
        assert_eq!(mine(&app, "kick"), vec!["Dry", "Punchy"], "extensions hidden");
        app.prefs.show_ext = true;
        assert_eq!(mine(&app, "kick.wav"), vec!["Dry", "Punchy"], "extensions shown");
    }

    /// The finer tags are grouped under their main tags once: the same chips as a search per
    /// main tag gave, without a string built for every pair (#696).
    #[test]
    fn finer_tags_are_grouped_once() {
        let sep = " \u{203A} ";
        let tags: Vec<String> = (0..300).map(|k| format!("Main {k}")).collect();
        let subs: Vec<String> = (0..1_000).map(|k| format!("Main {}{sep}Fine {k}", k % 300)).collect();
        let (allocs, _, kids) = crate::alloc_count::count(|| kids_by_main(&tags, &subs, sep));
        for (t, ks) in tags.iter().zip(&kids) {
            let want: Vec<String> = subs.iter().filter(|s| s.starts_with(&format!("{t}{sep}"))).cloned().collect();
            assert_eq!(ks, &want, "{t}'s finer tags");
        }
        assert!(allocs < 20_000, "{allocs} pieces of memory for 300 tags and 1,000 finer tags");
    }

    /// With extensions hidden, a favorite sample whose name has a dot in it keeps its whole name
    /// in Favorites (it was cut a second time - #684).
    #[test]
    fn favorites_keep_names_with_dots() {
        let mut app = App::for_tests();
        let td = crate::test_dir::TestDir::new("fav-dots");
        let wav = td.path().join("Snare 1.5.wav");
        std::fs::write(&wav, b"RIFF").unwrap();
        app.sample_files = vec![wav.clone()];
        app.prefs.show_ext = false;
        app.prefs.favorites = vec![format!("file:{}", wav.display())];
        let (rows, _) = app.rows_for("Favorites");
        let names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
        assert!(names.contains(&"Snare 1.5".to_string()), "the whole name: {names:?}");
        assert!(!names.contains(&"Snare 1".to_string()), "not cut twice: {names:?}");
    }

    /// A tag is the item's own: added in All, it stays with its file when a second one of the same
    /// name comes, and never shows on the other (#1296). Tags kept by name before come over.
    #[test]
    fn a_tag_stays_with_its_file() {
        let td = crate::test_dir::TestDir::new("tags-1296");
        let file = |sub: &str| {
            let p = td.path().join(sub).join("Kick.wav");
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"RIFF").unwrap();
            p
        };
        let (a, b) = (file("808"), file("909"));
        let mut app = App::for_tests();
        app.prefs.user_tags.clear();
        app.sample_dir = Some(td.path().to_path_buf());
        app.sample_files = vec![a.clone()];
        app.browser_cat = "All".into();
        app.browser_sel = Some("Kick.wav".into());
        // Add..., the tag typed, Enter
        let mut h = crate::testui::Harness::new(900.0, 700.0);
        {
            let mut view = |ui: &mut egui::Ui| app.browser(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            assert!(h.click_label("Add Tag", &mut view), "{:?}", h.labels());
            h.frame(vec![], &mut view);
            h.frame(vec![egui::Event::Text("Punchy".into())], &mut view);
            let enter = |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
            h.frame(vec![enter(true)], &mut view);
            h.frame(vec![enter(false)], &mut view);
        }
        let tagged = |app: &App, loc: &str| -> Vec<std::path::PathBuf> {
            app.rows_for(loc).0.iter().filter(|r| r.tags.iter().any(|t| t.0 == "My Tags" && t.1 == "Punchy")).filter_map(|r| r.item.as_ref().and_then(item_file)).map(|p| p.to_path_buf()).collect()
        };
        assert_eq!(tagged(&app, "All"), std::slice::from_ref(&a), "{:?}", app.prefs.user_tags);
        app.sample_files.push(b.clone());
        for ext in [true, false] {
            app.prefs.show_ext = ext;
            for loc in ["All", "Samples"] {
                assert_eq!(tagged(&app, loc), std::slice::from_ref(&a), "{loc}, extensions shown: {ext}");
            }
        }
        // kept by name before: on each file it showed on, from the next start on by what it is
        app.prefs.user_tags = [("Kick".to_string(), vec!["Punchy".to_string()]), ("No Such Thing".to_string(), vec!["Kept".to_string()])].into();
        app.migrate_favorites();
        assert_eq!(tagged(&app, "All").len(), 2);
        let keys: Vec<&String> = app.prefs.user_tags.keys().collect();
        assert!(keys.len() == 3 && keys.iter().filter(|k| k.starts_with("file:")).count() == 2 && keys.contains(&&"No Such Thing".to_string()), "{keys:?}");
    }

    /// A tag added with extensions shown stays yours with them hidden: its chip has the Remove
    /// Tag menu, and Remove Tag takes it off (#686).
    #[test]
    fn a_tag_added_either_way_can_be_removed() {
        let mut app = App::for_tests();
        let td = crate::test_dir::TestDir::new("tags-remove");
        std::fs::write(td.path().join("kick.wav"), b"RIFF").unwrap();
        // added while extensions were shown (kept under "kick.wav"); now they're hidden
        app.prefs.user_tags.insert("kick.wav".into(), vec!["Punchy".into()]);
        app.prefs.show_ext = false;
        app.browser_cat = format!("folder:{}", td.path().display());
        app.browser_sel = Some("kick".into());
        let mut h = crate::testui::Harness::new(900.0, 700.0);
        let mut view = |ui: &mut egui::Ui| app.browser(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let chip = h.rect_of(Id::new(("busertag", "Punchy"))).expect("the tag's chip is yours, with its menu");
        h.click(chip.center(), true, &mut view);
        assert!(h.click_label("Remove Tag", &mut view), "the menu offers Remove Tag");
        drop(view);
        assert!(app.prefs.user_tags.values().all(|v| !v.contains(&"Punchy".to_string())), "the tag is gone: {:?}", app.prefs.user_tags);
    }

    /// The browser's tag chips and list rows are CraftLibs press targets: a screen reader finds
    /// them by name, a click on a chip picks its filter, and a click on a row selects it.
    #[test]
    fn the_browsers_chips_and_rows_are_named_and_answer_clicks() {
        let mut app = App::for_tests();
        app.browser_cat = "Audio Effects".into();
        app.browser_tags_on = true;
        app.browser_tags.clear();
        let mut h = crate::testui::Harness::new(900.0, 900.0);
        let mut view = |ui: &mut egui::Ui| app.browser(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.find("Chorus").is_some(), "the rows are named: {:?}", h.labels());
        let row = h.find("Chorus").unwrap();
        h.click(row.center(), false, &mut view);
        // (the chip, above the list: the Reverb device's own row has the same name)
        let chip = *h.find_all("Reverb").first().expect("the Devices chips are named");
        h.click(chip.center(), false, &mut view);
        drop(view);
        assert_eq!(app.browser_sel.as_deref(), Some("Chorus"), "the row was selected");
        assert!(app.browser_tags.contains("Devices:Reverb"), "the chip picked its filter: {:?}", app.browser_tags);
    }

    #[test]
    fn arrow_keys_pass_over_empty_folder_placeholders() {
        let mut app = App::for_tests();
        let row = |group: Option<&str>, name: &str, item: Option<BrowserItem>| Row { group: group.map(str::to_string), parent: None, name: name.into(), item, tags: vec![], icon: RowIcon::Set, size: None, about: None, file: None };
        let rows = vec![
            row(None, "a.wav", Some(BrowserItem::Sample("a.wav".into()))),
            row(Some("Empty 1"), "", None),
            row(Some("Empty 2"), "", None),
            row(None, "b.wav", Some(BrowserItem::Sample("b.wav".into()))),
        ];
        let display: Vec<(usize, bool, bool)> = (0..rows.len()).map(|i| (i, false, false)).collect();
        let cat = app.browser_cat.clone();
        app.browser_open.insert(format!("{cat}/Empty 1"));
        app.browser_open.insert(format!("{cat}/Empty 2"));
        app.browser_sel = Some("a.wav".into());
        let mut h = crate::testui::Harness::new(400.0, 400.0);
        let full = h.area;
        let down = || egui::Event::Key { key: egui::Key::ArrowDown, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        let mut view = |ui: &mut egui::Ui| app.browser_keys(ui, full, &rows, &display);
        h.frame(vec![egui::Event::PointerMoved(full.center())], &mut view);
        h.frame(vec![down()], &mut view);
        drop(view);
        assert_eq!(app.browser_sel.as_deref(), Some("b.wav"), "Down goes past the placeholders");
    }

    /// Two visible rows of one name (one file name in two folders): Down steps past both, and
    /// only the one selected shows as selected (#789).
    #[test]
    fn arrow_keys_step_past_two_rows_of_one_name() {
        let mut app = App::for_tests();
        let row = |group: Option<&str>, name: &str, file: &str| Row { group: group.map(str::to_string), parent: None, name: name.into(), item: Some(BrowserItem::Sample(file.into())), tags: vec![], icon: RowIcon::Set, size: None, about: None, file: None };
        let rows = vec![row(Some("Kicks"), "Kick 01.wav", "Kicks/Kick 01.wav"), row(Some("Kicks2"), "Kick 01.wav", "Kicks2/Kick 01.wav"), row(None, "Snare.wav", "Snare.wav")];
        let display: Vec<(usize, bool, bool)> = (0..rows.len()).map(|i| (i, false, false)).collect();
        let cat = app.browser_cat.clone();
        app.browser_open.insert(format!("{cat}/Kicks"));
        app.browser_open.insert(format!("{cat}/Kicks2"));
        let mut h = crate::testui::Harness::new(400.0, 400.0);
        let full = h.area;
        let down = || egui::Event::Key { key: egui::Key::ArrowDown, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        let mut view = |ui: &mut egui::Ui| app.browser_keys(ui, full, &rows, &display);
        h.frame(vec![egui::Event::PointerMoved(full.center())], &mut view);
        for _ in 0..3 {
            h.frame(vec![down()], &mut view);
            h.frame(vec![], &mut view);
        }
        drop(view);
        assert_eq!(app.browser_sel.as_deref(), Some("Snare.wav"), "three Downs reach the third row");
        let picked: Vec<bool> = rows.iter().map(|r| app.is_browser_sel(r)).collect();
        assert_eq!(picked, vec![false, false, true]);
        app.select_browser_row(&rows[1]);
        let picked: Vec<bool> = rows.iter().map(|r| app.is_browser_sel(r)).collect();
        assert_eq!(picked, vec![false, true, false], "only the second Kick 01.wav is selected");
    }
}

/// The browser's lists are made once and kept while nothing they come from changes, and only the rows in
/// view are drawn: with 12,000 samples in the added folders each frame took a quarter of a second (#1851).
#[cfg(test)]
mod kept_list_tests {
    use super::*;

    struct Browser {
        app: App,
        h: crate::testui::Harness,
    }

    impl Browser {
        /// A frame of the browser: how often its rows, and then its tagged and its shown ones, have been made.
        fn frame(&mut self) -> [u64; 3] {
            let app = &mut self.app;
            self.h.frame(vec![], &mut |ui: &mut egui::Ui| app.browser(ui));
            let k = &app.browser_kept;
            [k.listed.made, k.tagged.made, k.shown.made]
        }
        fn rows(&self) -> Arc<Vec<Row>> {
            self.app.browser_kept.shown.now.as_ref().expect("a list").1.rows.clone()
        }
        fn has(&self, name: &str) -> bool {
            self.rows().iter().any(|r| r.name.starts_with(name))
        }
    }

    fn samples(dir: &Path, n: usize) -> Browser {
        for k in 0..n {
            std::fs::write(dir.join(format!("Kick {k:03}.wav")), b"x").unwrap();
        }
        let mut app = App::for_tests();
        app.prefs.places = vec![dir.to_string_lossy().into_owned()];
        app.browser_go("Samples");
        Browser { app, h: crate::testui::Harness::new(900.0, 700.0) }
    }

    #[test]
    fn rows_are_made_once_and_only_those_in_view_drawn() {
        let dir = crate::test_dir::TestDir::new("kept-1851");
        let mut b = samples(dir.path(), 300);
        b.frame();
        let first = b.frame();
        assert!(b.rows().len() >= 300, "{} rows", b.rows().len());
        for _ in 0..5 {
            assert_eq!(b.frame(), first, "nothing changed, nothing made again");
        }
        assert!((5..60).contains(&b.app.browser_kept.drawn), "{} rows drawn in a list 700 points high", b.app.browser_kept.drawn);
        // the last row still has its place: the list follows the selection to it
        b.app.browser_filter = "kick".into();
        b.frame();
        let last = b.rows().iter().map(|r| r.name.clone()).max().unwrap();
        assert!(b.h.find_all(&last).is_empty(), "{last} is far below");
        b.app.browser_sel = Some(last.clone());
        b.h.ctx.data_mut(|m| m.insert_temp(Id::new("browser_follow"), true));
        for _ in 0..40 {
            b.frame();
        }
        assert_eq!(b.h.find_all(&last).len(), 1, "{last} is drawn once the list is there");
    }

    /// Each row in view says to a screen reader which of how many it is, scrolled or not, and with a
    /// folder's rows hidden (#1906).
    #[test]
    fn a_row_says_which_of_how_many_it_is() {
        let dir = crate::test_dir::TestDir::new("kept-1906");
        let mut b = samples(dir.path(), 300);
        b.app.browser_filter = "kick".into();
        for _ in 0..2 {
            b.frame();
        }
        let n = b.rows().len();
        let all: Vec<String> = b.app.browser_kept.shown.now.as_ref().unwrap().1.order.iter().map(|o| b.rows()[o.0].name.clone()).collect();
        let check = |b: &Browser, what: &str| {
            assert!(b.h.in_sets.len() > 5, "{what}: {:?}", b.h.in_sets);
            for (name, at, of) in &b.h.in_sets {
                assert_eq!((&all[*at], *of), (name, n), "{what}");
            }
        };
        check(&b, "at the top");
        b.app.browser_sel = all.last().cloned();
        b.h.ctx.data_mut(|m| m.insert_temp(Id::new("browser_follow"), true));
        for _ in 0..40 {
            b.frame();
        }
        check(&b, "at the end");
        assert!(b.h.in_sets.iter().any(|(_, at, of)| at + 1 == *of), "the last is in view");
    }

    /// A favorite whose file is deleted leaves the open list by itself within a few seconds, and one that
    /// is back comes back (#1905).
    #[test]
    fn a_deleted_favorite_goes_by_itself() {
        let dir = crate::test_dir::TestDir::new("kept-1905");
        let mut b = samples(dir.path(), 2);
        let file = dir.join("Kick 001.wav");
        b.app.prefs.favorites = vec![format!("file:{}", file.display()), format!("file:{}", dir.join("Kick 000.wav").display())];
        b.app.browser_go("Favorites");
        b.frame();
        let made = b.frame()[0];
        assert!(b.has("Kick 001") && b.has("Kick 000"));
        // (a frame is a twentieth of a second; a slow disk puts the next look off)
        let goes = |b: &mut Browser, there: bool| {
            let n = (1..20_000).find(|_| {
                b.frame();
                b.has("Kick 001") == there
            });
            assert!(n.is_some_and(|n| n > 5), "not looked at in every frame: {n:?}");
        };
        std::fs::remove_file(&file).unwrap();
        goes(&mut b, false);
        assert!(b.has("Kick 000"));
        std::fs::write(&file, b"x").unwrap();
        goes(&mut b, true);
        assert_eq!(b.frame()[0], made + 2, "made again for each, and no more");
    }

    /// Each thing a list is made from, changed, shows in the next frame.
    #[test]
    fn a_change_shows_at_once() {
        let dir = crate::test_dir::TestDir::new("kept-1851b");
        let more = crate::test_dir::TestDir::new("kept-1851c");
        std::fs::write(more.join("Zither One.wav"), b"x").unwrap();
        let mut b = samples(dir.path(), 3);
        b.frame();
        assert!(b.has("Kick 001") && !b.has("Zither"));
        // an added folder, a file saved into it, the search, a tag of one's own
        b.app.prefs.places.push(more.path().to_string_lossy().into_owned());
        b.frame();
        assert!(b.has("Zither One"), "the added folder's sample");
        std::fs::write(more.join("Zither Two.wav"), b"x").unwrap();
        refresh_folders();
        b.frame();
        assert!(b.has("Zither Two"), "the file just saved");
        b.app.browser_filter = "zither".into();
        b.frame();
        assert_eq!(b.rows().len(), 2, "the search");
        b.app.browser_filter.clear();
        b.app.browser_tags_on = true;
        let one = b.app.rows_for("Samples").0.into_iter().find(|r| r.name.starts_with("Zither One")).unwrap();
        b.app.prefs.user_tags.insert(fav_key(&one), vec!["Mine".into()]);
        b.app.browser_tags.insert("My Tags:Mine".into());
        b.frame();
        assert_eq!(b.rows().len(), 1, "only the tagged one");
        // the tuning in use is marked, and the mark goes with the tuning
        b.app.browser_tags.clear();
        b.app.browser_go("Tunings");
        b.frame();
        let used = |b: &Browser| b.rows().iter().filter(|r| r.size.is_some()).map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!(used(&b), vec![TUNINGS[0].0.to_string()]);
        b.app.song.tuning = TUNINGS[2].0.into();
        b.frame();
        assert_eq!(used(&b), vec![TUNINGS[2].0.to_string()]);
    }
}
