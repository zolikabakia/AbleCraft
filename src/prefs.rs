//! Preferences kept between runs, and where AbleCraft keeps its own files (autosave, settings).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Settings > Display & Input > Graphics: how the window is drawn on the graphics card -
    /// 0 OpenGL, 1 DirectX / Vulkan / Metal (wgpu). Takes effect at the next start.
    pub graphics: u8,
    /// Settings > Audio > Performance: threads that process tracks (0 = automatic), silent
    /// effects resting, and tiny numbers treated as zero.
    pub threads: u8,
    pub rest_effects: bool,
    /// Log files on disk (the Console, View > Console, shows the latest lines either way).
    pub keep_log_files: bool,
    /// View > Console is shown, and in a window of its own (popped out) rather than docked.
    pub show_console: bool,
    pub console_popped: bool,
    /// View > Script is shown, and in a window of its own (popped out) rather than docked at the
    /// right (src/scriptview.rs).
    pub show_script: bool,
    pub script_popped: bool,
    pub flush_denormals: bool,
    /// MIDI input ports switched off in Settings > Link, Tempo & MIDI (by name).
    pub midi_off: Vec<String>,
    /// MPE input (Settings > Link, Tempo & MIDI): 0 Auto (on for a port whose controller sent its
    /// MPE Configuration Message), 1 On, 2 Off.
    pub mpe_input: u8,
    /// The MIDI input ports (by name) whose controller announced MPE: Auto stays on for them
    /// after a rescan or restart (controllers announce once, at power-up), until one withdraws it.
    pub mpe_ports: Vec<String>,
    /// MIDI output ports that send MIDI clock (Sync), by name.
    pub clock_out: Vec<String>,
    /// MIDI input ports whose clock AbleCraft follows (Sync), by name.
    pub sync_in: Vec<String>,
    /// MIDI input ports that are a Mackie Control surface (faders, knobs, buttons, transport),
    /// by name; the output port of the same name gets its lights and fader positions.
    pub surface_in: Vec<String>,
    /// MIDI input ports that are a pad grid launching the Session View's clips (by name).
    pub grid_in: Vec<String>,
    /// Settings > Link, Tempo & MIDI > Network Sync: share tempo and beats with other copies of
    /// AbleCraft on the network, and start and stop together with them
    pub net_sync: bool,
    pub net_start_stop: bool,
    /// Driver Error Compensation (ms): moves recorded audio earlier (or later, below zero)
    /// on top of the latency AbleCraft measures.
    pub driver_comp_ms: f32,
    pub recent: Vec<String>,
    pub autosave: bool,
    pub autosave_secs: u32,
    pub sample_dir: Option<String>,
    pub browser_w: f32,
    pub detail_h: f32,
    pub piano_row_h: f32,
    pub mixer_h: f32,
    pub ui_scale: f32,
    pub output_device: Option<String>,
    /// The sound card input audio tracks record from (None = the system default).
    pub input_device: Option<String>,
    pub count_in_bars: u32,
    pub follow: bool,
    /// Launching a session clip also selects it (and shows it in the Clip View).
    pub select_on_launch: bool,
    /// The theme's full name ("AbleCraft", "PhotoCraft Pro (Dark)", ...).
    pub theme: String,
    /// Track header menu > Save as Default MIDI / Audio Track: the track (as JSON) new tracks of
    /// that kind start from.
    #[serde(default)]
    pub default_midi_track: Option<String>,
    #[serde(default)]
    pub default_audio_track: Option<String>,
    /// Appearance trims over every theme: brightness (-1 darker .. +1 lighter) and colour
    /// saturation (0 grey .. 1.5 richer), like AudioCraft's.
    pub brightness: f32,
    pub saturation: f32,
    pub show_info: bool,
    /// The History panel (every step of the Set's undo history), docked beside the Info View.
    #[serde(default)]
    pub show_history: bool,
    pub computer_keyboard: bool,
    pub keyboard_octave: i32,
    pub keyboard_velocity: u8,
    pub key_play: String,
    pub key_record: String,
    pub key_metronome: String,
    pub key_draw: String,
    pub export_sr: u32,
    pub export_bits: u16,
    /// Export as MP3, and its bit rate
    pub export_mp3: bool,
    pub export_kbps: u32,
    pub export_normalize: bool,
    /// The last export's format (FLAC when true, WAV otherwise); kept for older settings files,
    /// `export_format` takes over when it is set.
    #[serde(default)]
    pub export_flac: bool,
    /// The last export's format: wav, aiff, flac, alac, aac, ogg or mp3 (empty: from the two
    /// older fields above).
    #[serde(default)]
    pub export_format: String,
    /// The colour scheme (0..12) the last new Set got, so the next one is different.
    #[serde(default)]
    pub last_color_scheme: Option<u64>,
    pub ask_save_on_close: bool,
    pub default_clip_bars: f64,
    /// Metronome volume multiplier (1.0 = default click level).
    #[serde(default = "def_click_vol")]
    pub click_vol: f32,
    /// Quantization applied to recorded note starts, in beats (0 = none).
    #[serde(default)]
    pub record_quant: f64,
    /// Browser items marked as favourites (by name).
    #[serde(default)]
    pub favorites: Vec<String>,
    /// Folders added to the browser's Places.
    #[serde(default)]
    pub places: Vec<String>,
    /// Tapping a full bar on Tap while stopped starts playback at the tapped tempo.
    #[serde(default)]
    pub tap_starts: bool,
    /// Browser filter groups the person hid (by group name, e.g. "Creator").
    #[serde(default)]
    pub hidden_tag_groups: Vec<String>,
    /// Browser list extra columns and file-extension display.
    #[serde(default = "crate::model::yes")]
    pub col_size: bool,
    #[serde(default)]
    pub col_type: bool,
    /// More extra columns (the person's picture of the original's menu): Date Modified, Rank
    /// (how well an item matches the search) and Place (which library or folder it is in).
    #[serde(default)]
    pub col_date: bool,
    #[serde(default)]
    pub col_rank: bool,
    #[serde(default)]
    pub col_place: bool,
    #[serde(default = "crate::model::yes")]
    pub show_ext: bool,
    /// Tags the person added to browser items (item name -> tags).
    #[serde(default)]
    pub user_tags: std::collections::BTreeMap<String, Vec<String>>,
    /// Metronome sound (0 Classic, 1 Click, 2 Wood) and interval in beats (0 = Auto: every beat,
    /// -1 = every bar of the signature in force).
    #[serde(default)]
    pub click_sound: u8,
    #[serde(default)]
    pub click_div: f64,
    /// Control-bar CPU meter options.
    #[serde(default = "crate::model::yes")]
    pub cpu_meter: bool,
    #[serde(default)]
    pub cpu_current: bool,
    #[serde(default = "crate::model::yes")]
    pub cpu_warn: bool,
    /// Browser reaches all the way down beside the Clip/Device View.
    #[serde(default)]
    pub full_height_browser: bool,
    /// View > Track Headers on the Left: the Arrangement's track headers and their mixer
    /// controls on the left of the timeline instead of the right.
    pub arr_headers_left: bool,
    /// Width of the browser's sidebar (Collections / Library / Places).
    #[serde(default = "def_side_w")]
    pub browser_side_w: f32,
    /// Height of the mixer section under the arrangement.
    #[serde(default = "def_arr_mixer_h")]
    pub arr_mixer_h: f32,
    /// Where AbleCraft keeps things (None = its own folder): the Core Library, the User
    /// Library and the autosaves (Settings > File & Folder).
    #[serde(default)]
    pub core_library_dir: Option<String>,
    #[serde(default)]
    pub user_library_dir: Option<String>,
    #[serde(default)]
    pub autosave_dir: Option<String>,
    /// How many steps Undo keeps.
    #[serde(default = "def_undo")]
    pub undo_limit: u32,
    /// Extra folders scanned for CLAP / VST3 plug-ins, and whether the standard ones are too.
    #[serde(default)]
    pub plugin_dirs: Vec<String>,
    #[serde(default = "crate::model::yes")]
    pub plugin_std_dirs: bool,
    /// The clip panel's width (dragged by its right edge; it snaps to whole columns).
    #[serde(default = "def_clip_panel_w")]
    pub clip_panel_w: f32,
    /// Settings > MCP (AI assistants): whether assistants may connect, the port on this computer
    /// (127.0.0.1 only), the secret access token, the permission level (0 read only, 1 play &
    /// navigate, 2 edit, 3 full), whether each change waits for the person's Allow, and the most
    /// requests a minute.
    pub mcp_enabled: bool,
    pub mcp_port: u16,
    pub mcp_token: String,
    pub mcp_level: u8,
    pub mcp_confirm: bool,
    pub mcp_rate_per_min: u32,
}

fn def_clip_panel_w() -> f32 {
    214.0
}

fn def_undo() -> u32 {
    200
}

/// The folders chosen in Settings, for the functions that find AbleCraft's places (they have
/// no settings at hand). Set when the settings load or change.
static LOCATIONS: std::sync::RwLock<(Option<String>, Option<String>, Option<String>)> = std::sync::RwLock::new((None, None, None));

/// Takes the chosen Core Library, User Library and autosave folders from `p`.
pub fn set_locations(p: &Prefs) {
    if let Ok(mut l) = LOCATIONS.write() {
        *l = (p.core_library_dir.clone(), p.user_library_dir.clone(), p.autosave_dir.clone());
    }
}

/// A chosen folder (0 Core Library, 1 User Library, 2 autosaves), if one is set.
pub fn chosen_dir(which: usize) -> Option<PathBuf> {
    let l = LOCATIONS.read().ok()?;
    let v = match which {
        0 => l.0.clone(),
        1 => l.1.clone(),
        _ => l.2.clone(),
    }?;
    (!v.trim().is_empty()).then(|| PathBuf::from(v))
}

fn def_arr_mixer_h() -> f32 {
    320.0
}

fn def_side_w() -> f32 {
    126.0
}

fn def_click_vol() -> f32 {
    1.0
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            graphics: 0,
            threads: 0,
            rest_effects: true,
            keep_log_files: true,
            show_console: false,
            console_popped: false,
            show_script: false,
            script_popped: false,
            flush_denormals: true,
            core_library_dir: None,
            user_library_dir: None,
            autosave_dir: None,
            undo_limit: 200,
            plugin_dirs: vec![],
            plugin_std_dirs: true,
            clip_panel_w: 214.0,
            mcp_enabled: false,
            mcp_port: 17_346,
            mcp_token: String::new(),
            mcp_level: 1,
            mcp_confirm: true,
            mcp_rate_per_min: 60,
            midi_off: vec![],
            mpe_input: 0,
            mpe_ports: vec![],
            clock_out: vec![],
            sync_in: vec![],
            surface_in: vec![],
            grid_in: vec![],
            net_sync: false,
            net_start_stop: false,
            driver_comp_ms: 0.0,
            input_device: None,
            recent: vec![],
            autosave: true,
            autosave_secs: 60,
            sample_dir: None,
            browser_w: 380.0,
            detail_h: 238.0,
            piano_row_h: 9.0,
            mixer_h: 232.0,
            ui_scale: 1.0,
            output_device: None,
            count_in_bars: 0,
            follow: true,
            select_on_launch: true,
            theme: "AbleCraft".into(),
            default_midi_track: None,
            default_audio_track: None,
            brightness: 0.0,
            saturation: 1.0,
            show_info: false,
            show_history: false,
            computer_keyboard: true,
            keyboard_octave: 3,
            keyboard_velocity: 100,
            key_play: "Space".into(),
            key_record: "F9".into(),
            key_metronome: "F7".into(),
            key_draw: "F8".into(),
            export_sr: 44_100,
            export_bits: 16,
            export_mp3: false,
            export_kbps: 320,
            export_normalize: false,
            export_flac: false,
            export_format: String::new(),
            last_color_scheme: None,
            ask_save_on_close: true,
            default_clip_bars: 1.0,
            click_vol: 1.0,
            record_quant: 0.0,
            favorites: vec![],
            places: vec![],
            tap_starts: false,
            hidden_tag_groups: vec![],
            col_size: true,
            col_type: false,
            col_date: false,
            col_rank: false,
            col_place: false,
            show_ext: true,
            user_tags: Default::default(),
            click_sound: 0,
            click_div: 0.0,
            cpu_meter: true,
            cpu_current: false,
            cpu_warn: true,
            full_height_browser: false,
            arr_headers_left: false,
            browser_side_w: 126.0,
            arr_mixer_h: 320.0,
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many times `apply_performance` ran on this thread (tests count it).
    pub(crate) static PERF_APPLIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// AbleCraft's own folder: settings, autosaves, and what an unsaved Set records or renders.
///
/// Tests get one of their own under the temp folder: what they record or autosave would
/// otherwise land among the person's.
pub fn app_dir() -> PathBuf {
    if cfg!(test) && env_dir(std::env::var_os("ABLECRAFT_HOME")).is_none() {
        return std::env::temp_dir().join("ablecraft-tests-home");
    }
    app_dir_by(|k| std::env::var_os(k))
}

/// The folder an environment variable names; one set to nothing counts as not set (as the XDG
/// standard says): taken as a path it was the folder AbleCraft was started from (#1243).
pub fn env_dir(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// `app_dir`, with the environment's variables read by `var`.
fn app_dir_by(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    let dir = |k: &str| env_dir(var(k));
    // a separate home (for test runs), so they never touch the real settings or autosaves
    if let Some(home) = dir("ABLECRAFT_HOME") {
        return home;
    }
    // (an XDG folder has to be a whole path; one that isn't is passed over, as the standard says)
    let base = dir("APPDATA").or_else(|| dir("XDG_CONFIG_HOME").filter(|d| d.is_absolute())).or_else(|| dir("HOME").map(|h| h.join(".config"))).unwrap_or_else(std::env::temp_dir);
    base.join("AbleCraft")
}

pub fn autosave_dir() -> PathBuf {
    chosen_dir(2).unwrap_or_else(|| app_dir().join("Autosave"))
}

/// The autosave folder as craft-libs' recovery store (`craft_platform::autosave::RecoveryStore`):
/// each run writes its own copy with a note beside it and holds a file lock while it runs, so
/// the copies of runs that ended badly are told from a running copy's the same way on Windows,
/// Linux and macOS (before: a file held open on Windows, `/proc` on Linux, nothing on macOS).
/// Copies older AbleCraft versions left (`Autosave-<number>.ablecraft`, `Autosave.ablecraft`)
/// have no note, and are offered like the others once no other AbleCraft is running.
///
/// A chosen folder that can't be opened (a drive not plugged in) gives way to AbleCraft's own for
/// this run; the second value says so, for a notice (#1349: autosave was off, and nothing said it).
pub fn open_recovery() -> (Option<Recovery>, Option<String>) {
    open_recovery_in(chosen_dir(2), app_dir().join("Autosave"))
}

type Recovery = std::sync::Arc<craft_platform::autosave::RecoveryStore>;

pub(crate) fn open_recovery_in(chosen: Option<PathBuf>, own: PathBuf) -> (Option<Recovery>, Option<String>) {
    let open = |dir: &PathBuf| {
        craft_platform::autosave::RecoveryStore::open(dir.clone()).map(std::sync::Arc::new).map_err(|e| {
            log::warn!("no autosave folder ({}): {e}", dir.display());
            format!("{}: {e}", dir.display())
        })
    };
    let lost = match chosen.as_ref().map(open) {
        Some(Ok(store)) => return (Some(store), None),
        Some(Err(e)) => Some(e),
        None => None,
    };
    match (open(&own), lost) {
        (Ok(store), None) => (Some(store), None),
        (Ok(store), Some(e)) => (Some(store), Some(format!("The chosen autosave folder couldn't be opened ({e}). Until AbleCraft is started with it there again, autosaves go to {}.", own.display()))),
        (Err(e), _) => (None, Some(format!("Autosave is off: its folder couldn't be opened ({e}). Save often, or choose another in Settings > File & Folder and start AbleCraft again."))),
    }
}

// ---- where the settings are kept: craft-libs' `craft-settings`
//
// `config.toml` in AbleCraft's own folder (the same folder as before), written safely with a
// `config.toml.bak` beside it; a damaged file is moved aside (never lost) and the backup's
// values are used, the defaults only when that can't be read either;
// a newer AbleCraft's file is shown but not overwritten. On the first start after the move,
// the old `Preferences.json` is imported once and left where it is (so an older AbleCraft still
// finds it).

impl craft_settings::Settings for Prefs {
    const APP_ID: &'static str = "ablecraft";
    const FOLDER_NAME: &'static str = "AbleCraft";
    const SCHEMA_VERSION: u32 = 1;
}

/// The settings file AbleCraft wrote before craft-settings, read once. craft-settings hands one
/// slot per path in `LegacyFile::paths` (here only Preferences.json): its bytes, missing, or the
/// error reading it.
fn legacy_json(slots: &[Result<Option<&[u8]>, &std::io::Error>]) -> Result<(Prefs, Vec<craft_settings::SectionError>), String> {
    match slots.first() {
        Some(Ok(Some(bytes))) => serde_json::from_slice::<Prefs>(bytes).map(|p| (p, vec![])).map_err(|e| e.to_string()),
        Some(Err(e)) => Err(e.to_string()),
        Some(Ok(None)) | None => Err("no Preferences.json".into()),
    }
}

/// Opens the settings kept in `dir` (importing an old Preferences.json there on first use).
fn open_store(dir: PathBuf) -> craft_settings::SettingsStore<Prefs> {
    use craft_settings::{LegacyFile, Location, OpenOptions, SettingsStore};
    let legacy = vec![LegacyFile { paths: vec![dir.join("Preferences.json")], parse: legacy_json }];
    let (store, report) = SettingsStore::open_with(OpenOptions::new(Location::Dir(dir)).legacy(legacy));
    if report.has_problems() {
        log::warn!("settings: {report:?}");
    }
    store
}

/// The one settings store of this run (tests keep theirs in memory and never touch the real one).
fn with_store<R>(f: impl FnOnce(&mut craft_settings::SettingsStore<Prefs>) -> R) -> R {
    static STORE: std::sync::Mutex<Option<craft_settings::SettingsStore<Prefs>>> = std::sync::Mutex::new(None);
    let mut guard = STORE.lock().unwrap_or_else(|p| p.into_inner());
    let store = guard.get_or_insert_with(|| {
        if cfg!(test) {
            craft_settings::SettingsStore::open(craft_settings::Location::Memory).0
        } else {
            open_store(app_dir())
        }
    });
    f(store)
}

/// The metronome's Rhythm choices, in beats (0 Auto, -1 one bar).
pub const CLICK_RHYTHMS: [f64; 10] = [0.0, -1.0, 2.0, 4.0 / 3.0, 1.0, 2.0 / 3.0, 0.5, 1.0 / 3.0, 0.25, 1.0 / 6.0];

/// A saved Rhythm as one of the choices: an older '1 Bar' was kept as that bar's length in beats
/// (4 in 4/4, 3 in 3/4...), which is none of the others, so it becomes -1 (one bar) again.
pub fn click_rhythm(v: f64) -> f64 {
    if !v.is_finite() {
        0.0
    } else if CLICK_RHYTHMS.iter().any(|c| (c - v).abs() < 1e-6) {
        v
    } else if v > 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// The settings as saved on disk now, read afresh (the MCP bridge, a separate process, picks up
/// what the running AbleCraft saved since it started).
pub fn read_saved() -> Prefs {
    open_store(app_dir()).get().clone()
}

/// The browser's Places folders as saved, read with nothing else happening: no folders set, no
/// settings handed to the engine (`Prefs::load` does both - loading a kit, rack or Live Set read
/// the places through it and put stored Performance settings and folders back in force - #973).
pub fn saved_places() -> Vec<std::path::PathBuf> {
    with_store(|s| s.get().places.iter().map(std::path::PathBuf::from).collect())
}

impl Prefs {
    pub fn load() -> Self {
        let p = with_store(|s| s.get().clone()).opened();
        set_locations(&p);
        p.apply_performance();
        p
    }

    /// Settings as saved, brought up to date: the metronome's Rhythm as one of its choices, and the
    /// MIDI ports kept by name as they are named now (`midi_in::port_name`).
    fn opened(mut self) -> Self {
        self.click_div = click_rhythm(self.click_div);
        for list in [&mut self.midi_off, &mut self.mpe_ports, &mut self.clock_out, &mut self.sync_in, &mut self.surface_in, &mut self.grid_in] {
            for n in list {
                *n = crate::midi_in::port_name(n).to_string();
            }
        }
        self
    }


    /// Hands the Performance settings to the audio engine.
    pub fn apply_performance(&self) {
        #[cfg(test)]
        PERF_APPLIED.with(|n| n.set(n.get() + 1));
        use std::sync::atomic::Ordering::Relaxed;
        crate::engine::perf::THREADS.store(self.threads as usize, Relaxed);
        crate::engine::perf::REST.store(self.rest_effects, Relaxed);
        crate::engine::perf::FLUSH_DENORMALS.store(self.flush_denormals, Relaxed);
    }

    /// Keeps these settings: written at once (settings change seldom, and a crash right after a
    /// change should not lose it).
    pub fn save(&self) {
        with_store(|s| {
            s.set(self.clone());
            if let Err(e) = s.flush() {
                log::warn!("settings: could not save: {e}");
            }
        });
    }

    pub fn add_recent(&mut self, p: &std::path::Path) {
        let s = p.to_string_lossy().to_string();
        self.recent.retain(|r| *r != s);
        self.recent.insert(0, s);
        self.recent.truncate(10);
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The MIDI ports a Linux copy kept with their system numbers - in the settings, and as a track's
    /// MIDI To in a Set - are found again under the names they have without them (#1522).
    #[test]
    fn midi_ports_kept_with_their_numbers_are_found_again() {
        let kept = |n: &str| vec![format!("{n}:{n} MIDI 1 28:0"), "Fader Box".to_string()];
        let p = Prefs { midi_off: kept("a"), mpe_ports: kept("b"), clock_out: kept("c"), sync_in: kept("d"), surface_in: kept("e"), grid_in: kept("f"), ..Prefs::default() }.opened();
        for (list, n) in [(&p.midi_off, "a"), (&p.mpe_ports, "b"), (&p.clock_out, "c"), (&p.sync_in, "d"), (&p.surface_in, "e"), (&p.grid_in, "f")] {
            assert_eq!(*list, [format!("{n}:{n} MIDI 1"), "Fader Box".to_string()]);
        }
        let mut s = crate::model::Song::empty();
        let (m, a) = (s.add_track(crate::model::TrackKind::Midi, 0), s.add_track(crate::model::TrackKind::Audio, 1));
        s.tracks[m].output = "Synth:Synth MIDI 1 24:0".into();
        s.tracks[a].output = "Group 1:2".into();
        // (a frozen track's kept original too - #1576)
        s.tracks[m].frozen = Some(Box::new(s.tracks[m].clone()));
        let dir = crate::test_dir::TestDir::new("ports-1522");
        let f = dir.join("s.ablecraft");
        std::fs::write(&f, serde_json::to_string(&s).unwrap()).unwrap();
        let s = crate::app::load_set(&f).unwrap();
        assert_eq!((s.tracks[m].output.as_str(), s.tracks[a].output.as_str()), ("Synth:Synth MIDI 1", "Group 1:2"));
        assert_eq!(s.tracks[m].frozen.as_ref().unwrap().output, "Synth:Synth MIDI 1", "as it was before Freeze");
    }

    /// A '1 Bar' metronome saved before (as that bar's beats) comes back as one bar of the
    /// signature in force; the other choices stay.
    #[test]
    fn an_older_one_bar_click_is_read_as_one_bar() {
        assert_eq!(click_rhythm(4.0), -1.0);
        assert_eq!(click_rhythm(3.0), -1.0);
        assert_eq!(click_rhythm(3.5), -1.0);
        assert_eq!(click_rhythm(-1.0), -1.0);
        assert_eq!(click_rhythm(0.5), 0.5);
        assert_eq!(click_rhythm(0.0), 0.0);
        assert_eq!(click_rhythm(f64::NAN), 0.0);
    }

    /// A variable set to nothing counts as not set: AbleCraft keeps its folder where it always is,
    /// not in the one it was started from (#1243).
    #[test]
    fn an_empty_variable_names_no_folder() {
        let root = std::env::temp_dir();
        let at = |vars: &[(&str, &Path)]| {
            let vars: Vec<(String, std::ffi::OsString)> = vars.iter().map(|(k, v)| (k.to_string(), v.as_os_str().to_owned())).collect();
            app_dir_by(move |k| vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()))
        };
        let (none, home) = (Path::new(""), root.join("me"));
        let usual = home.join(".config").join("AbleCraft");
        assert_eq!(at(&[("HOME", &home)]), usual);
        assert!(super::app_dir().starts_with(std::env::temp_dir()) || std::env::var_os("ABLECRAFT_HOME").is_some(), "tests keep out of the person's folder");
        for empty in ["XDG_CONFIG_HOME", "ABLECRAFT_HOME", "APPDATA"] {
            assert_eq!(at(&[(empty, none), ("HOME", &home)]), usual, "{empty} empty");
        }
        assert_eq!(at(&[("XDG_CONFIG_HOME", Path::new("config")), ("HOME", &home)]), usual, "not a whole path");
        assert!(at(&[("XDG_CONFIG_HOME", none), ("HOME", none)]).is_absolute());
        // and the ones that name a folder are used
        assert_eq!(at(&[("XDG_CONFIG_HOME", &root), ("HOME", &home)]), root.join("AbleCraft"));
        assert_eq!(at(&[("ABLECRAFT_HOME", &root), ("HOME", &home)]), root);
    }

    fn temp_dir(name: &str) -> crate::test_dir::TestDir {
        crate::test_dir::TestDir::new(&format!("prefs-{name}"))
    }

    /// The first start after the move to craft-settings: the old Preferences.json's values come
    /// over, it is left in place, and what is saved then opens again from config.toml.
    #[test]
    fn old_preferences_are_imported_and_kept() {
        let d = temp_dir("import");
        let mut old = Prefs { theme: "PhotoCraft Pro (Dark)".into(), ui_scale: 1.25, places: vec!["D:/Samples".into()], ..Default::default() };
        old.user_tags.insert("Kick One".into(), vec!["Punchy".into()]);
        std::fs::write(d.join("Preferences.json"), serde_json::to_string(&old).unwrap()).unwrap();
        let mut s = open_store(d.to_path_buf());
        assert_eq!(s.get().theme, old.theme);
        assert_eq!(s.get().places, old.places);
        assert_eq!(s.get().user_tags, old.user_tags);
        let mut changed = s.get().clone();
        changed.export_bits = 24;
        changed.recent = vec!["C:/Songs/Song.ablecraft".into()];
        s.set(changed.clone());
        s.flush().unwrap();
        assert!(d.join("config.toml").is_file());
        assert!(d.join("Preferences.json").is_file(), "the old file is left for an older AbleCraft");
        drop(s);
        let again = open_store(d.to_path_buf());
        assert_eq!(again.get(), &changed, "everything comes back from config.toml");
    }

    /// A damaged config.toml gives the defaults; the damaged file is moved aside, not deleted.
    #[test]
    fn a_damaged_file_is_set_aside() {
        let d = temp_dir("damaged");
        std::fs::write(d.join("config.toml"), "schema_version = 1\ntheme = \"unterminated").unwrap();
        let s = open_store(d.to_path_buf());
        assert_eq!(s.get(), &Prefs::default());
        let aside = std::fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("config.broken-"));
        assert!(aside, "the damaged file is kept beside");
    }

    /// Crash recovery on craft-libs' store: a running copy's autosave is not offered to another
    /// start; once that run is gone it is, with its note; a copy an older AbleCraft left (no
    /// note) is offered too; adopting a copy keeps it until this run's own autosave replaces it.
    #[test]
    fn unsaved_work_is_offered_only_when_its_run_is_gone() {
        use craft_platform::autosave::{RecoveryMeta, RecoveryStore};
        let dir = crate::test_dir::TestDir::new("recovery");
        let meta = RecoveryMeta { name: "Song".into(), original: None, extension: "ablecraft".into(), revision: 1, protected: false };
        let first = RecoveryStore::open(dir.path()).unwrap();
        first.write(1, &meta, b"{}").unwrap();
        let second = RecoveryStore::open(dir.path()).unwrap();
        assert!(second.leftovers().is_empty(), "a running copy's autosave is not a crash");
        drop(first); // that run ends without closing normally (its copy stays)
        let left = second.leftovers();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].meta.name, "Song");
        // Recover: this run takes the copy over; it stays until replaced
        second.adopt(1, &left[0]);
        second.write(1, &RecoveryMeta { revision: 2, ..meta }, b"{\"x\":1}").unwrap();
        assert_eq!(std::fs::read(&left[0].path).unwrap(), b"{\"x\":1}", "the adopted copy is replaced, not doubled");
        // a normal close removes it
        second.discard(1).unwrap();
        assert!(!left[0].path.exists());
        // an older AbleCraft's autosave (no note) is offered once no other run is alive
        std::fs::write(dir.join("Autosave-4242.ablecraft"), b"{}").unwrap();
        drop(second);
        let third = RecoveryStore::open(dir.path()).unwrap();
        let old = third.leftovers();
        assert!(old.iter().any(|e| e.path.ends_with("Autosave-4242.ablecraft") && e.meta.extension == "ablecraft"), "{old:?}");
        // Discard deletes it
        for e in &old {
            third.remove(e).unwrap();
        }
        assert!(third.leftovers().is_empty());
        drop(third);
    }
}
