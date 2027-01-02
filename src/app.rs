//! The AbleCraft window: menus, control bar, panels, keyboard, undo, files.

use crate::engine::{Engine, Glance, LiveEv, Pending, PlayState};
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, Key, Margin, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Width of the Info View box in the bottom-left corner (measured on the reference pictures).
pub const INFO_W: f32 = 288.0;
/// The History panel's width (beside the Info View in the bottom area).
pub const HISTORY_W: f32 = 230.0;
/// The Device View's fixed height (measured on the original: about 240 px).
pub const DEVICE_H: f32 = 240.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Session,
    Arrange,
}

/// The port number the computer keyboard's notes use in a live note's key (no MIDI port has it).
pub const KEYS_PORT: usize = usize::MAX;

/// A live note down now (`App::live_key`): its key (MIDI port, channel, pitch), its id and the
/// tracks its note-on went to.
pub struct LiveNote {
    key: (usize, u8, u8),
    id: u32,
    routes: Vec<u64>,
}
/// A key played, for Capture MIDI: where the song was then (None while stopped), the pitch, on or
/// off, the velocity, the steady clock in seconds (`App::idle_secs`), and the live note's own id (0
/// when it has none).
pub type Played = (Option<f64>, u8, bool, u8, f64, u32);

/// A note this pass recorded into a session clip: the track and slot, the note as it was written,
/// and from when to when (engine clock) it was played.
struct RecNote {
    at: (u64, usize),
    note: (u8, u64, u64),
    played: (f64, f64),
}

impl RecNote {
    fn key(n: &Note) -> (u8, u64, u64) {
        (n.pitch, n.start.to_bits(), n.len.to_bits())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipSel {
    Slot(usize, usize),
    Arr(usize, usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DetailMode {
    Devices,
    Clip,
}

/// Something dragged out of the browser.
#[derive(Clone, Debug)]
pub enum BrowserItem {
    Instrument(usize),
    Drum(usize),
    Effect(&'static str),
    /// An audio effect with one of [`EFFECT_PRESETS`] applied.
    EffectPreset(usize),
    Sample(PathBuf),
    /// A ready-made MIDI clip from the Clips library (index into `App::lib_clips`).
    Clip(usize),
    /// A swing groove from [`GROOVES`].
    Groove(usize),
    /// A groove saved by Extract Groove(s) (.acgroove in the User Library).
    UserGroove(PathBuf),
    /// A starting Set from the Templates library.
    Template(usize),
    /// One track of a template (template, track): adds that track to the Set.
    TemplateTrack(usize, usize),
    /// A tuning from `TUNINGS`: becomes the Set's tuning.
    Tuning(usize),
    /// A Scala tuning file (.scl) in the User Library: becomes the Set's tuning.
    TuningFile(PathBuf),
    /// A drum kit file (.ackit): loads a Drum Sampler Kit with its pads filled.
    Kit(PathBuf),
    /// A saved Set file (.ablecraft) in the User Library: opens it.
    SetFile(PathBuf),
    /// A device preset saved from a device's title bar (.acpreset in the User Library).
    DevicePreset(PathBuf),
    /// A hosted third-party plug-in (CLAP or VST3): its id (`clap:...`/`vst3:...`) and name.
    Plugin { id: String, name: String },
}

impl BrowserItem {
    pub fn label(&self, app: &App) -> String {
        match self {
            BrowserItem::Instrument(i) => INSTRUMENT_PRESETS[*i].0.to_string(),
            BrowserItem::Drum(i) => DRUM_PRESETS[*i].0.to_string(),
            BrowserItem::Effect(k) => device_title(k),
            BrowserItem::EffectPreset(i) => EFFECT_PRESETS.get(*i).map(|p| p.0.to_string()).unwrap_or_default(),
            BrowserItem::Sample(p) => p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            BrowserItem::Clip(i) => app.lib_clips.get(*i).map(|c| c.1.clone()).unwrap_or_default(),
            BrowserItem::Groove(i) => GROOVES.get(*i).map(|g| g.0.to_string()).unwrap_or_default(),
            BrowserItem::Template(i) => TEMPLATES.get(*i).copied().unwrap_or_default().to_string(),
            BrowserItem::Tuning(i) => TUNINGS.get(*i).map(|t| t.0.to_string()).unwrap_or_default(),
            BrowserItem::TuningFile(p) => p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            BrowserItem::TemplateTrack(i, k) => crate::browser::template_tracks().get(*i).and_then(|v| v.get(*k)).map(|t| t.0.clone()).unwrap_or_default(),
            BrowserItem::Kit(p) | BrowserItem::SetFile(p) | BrowserItem::DevicePreset(p) | BrowserItem::UserGroove(p) => p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            BrowserItem::Plugin { name, .. } => name.clone(),
        }
    }
}

/// The computer MIDI keyboard's note keys (by where they sit) and their steps above the octave's C.
pub(crate) const NOTE_KEYS: [(Key, u8); 18] = [
    (Key::A, 0), (Key::W, 1), (Key::S, 2), (Key::E, 3), (Key::D, 4), (Key::F, 5), (Key::T, 6), (Key::G, 7), (Key::Y, 8),
    (Key::H, 9), (Key::U, 10), (Key::J, 11), (Key::K, 12), (Key::O, 13), (Key::L, 14), (Key::P, 15), (Key::Semicolon, 16), (Key::Quote, 17),
];

/// Where a browser item was dropped.
#[derive(Clone, Copy, Debug)]
pub enum DropTarget {
    Track(TrackRef),
    Slot(usize, usize),
    ArrLane(usize, f64),
    NewTrack,
    /// The empty space right of the tracks, at this scene row (a dropped sample's clip lands there).
    NewTrackRow(usize),
    /// The empty space under the Arrangement's tracks, at this beat (a dropped sample's clip
    /// lands there in the Arrangement).
    NewTrackAt(f64),
    Chain,
}

/// A session clip being dragged to another slot (Ctrl/Alt held = copy instead of move).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipDrag {
    pub ti: usize,
    pub s: usize,
}

/// The Set's id in the recovery store (one document per run).
const AUTOSAVE_DOC: u64 = 1;

/// Something the user asked for that waits on "Save changes?".
#[derive(Clone, Debug)]
pub enum Pending2 {
    New,
    Open,
    OpenPath(PathBuf),
    Quit,
    Template(usize),
    /// Help > Open Feature Showcase
    Showcase,
    /// Help > Load 3-Minute Demo Song
    Demo3,
}

/// What was in the Set when something was copied: what the clipboard names by number or by tag - a
/// return, a scene's row, a track - is found by these wherever it is when it is pasted.
#[derive(Clone, Debug, Default)]
pub(crate) struct CopiedFrom {
    tags: Vec<(u64, String)>,
    returns: Vec<u64>,
    scenes: Vec<u64>,
}

/// A copied track's input (or, false, output) that names a track copied and cut with it: its place in
/// the block, and that one's.
type CutRoute = (usize, bool, usize);

impl CopiedFrom {
    fn of(song: &Song) -> Self {
        Self { tags: crate::model::route_tags(song), returns: song.returns.iter().map(|r| r.uid).collect(), scenes: song.scenes.iter().map(|s| s.id).collect() }
    }

    /// Brings `cb` up to the Set as it is now: Send envelopes and sends follow their returns (#1804), the
    /// copied tracks' inputs and outputs the tracks they named (#1805), a clip's Jump its row (#1806).
    /// What named something gone goes, as in the Set itself.
    fn follow(&self, cb: &mut Clipboard, song: &Song) -> Vec<CutRoute> {
        let now = Self::of(song);
        let row = |k: usize| now.scenes.iter().position(|s| Some(s) == self.scenes.get(k));
        let clip = |c: &mut Clip| {
            c.follow_row(&row);
            c.follow_returns(&self.returns, &now.returns);
        };
        let mut cut = vec![];
        match cb {
            Clipboard::Clip(c) | Clipboard::Arr(ArrClip { clip: c, .. }) => clip(c),
            // (its Send lanes: `Song::paste_time`)
            Clipboard::Time(t) => t.clips_mut().for_each(|a| a.clip.follow_row(&row)),
            Clipboard::Track(t) => self.follow_tracks(std::slice::from_mut(t), &now, &mut cut),
            Clipboard::Tracks(ts) => self.follow_tracks(ts, &now, &mut cut),
            Clipboard::Notes(_) | Clipboard::Device(_) => {}
        }
        cut
    }

    /// (A track's clips keep their rows when it is pasted, so their Jumps do too.)
    fn follow_tracks(&self, block: &mut [Track], now: &Self, cut: &mut Vec<CutRoute>) {
        let uids: Vec<u64> = block.iter().map(|t| t.uid).collect();
        for (k, t) in block.iter_mut().enumerate() {
            if self.returns != now.returns {
                t.follow_returns(&self.returns, &now.returns);
            }
            for (input, tag) in [(true, &mut t.input), (false, &mut t.output)] {
                let Some((uid, _)) = self.tags.iter().find(|(_, s)| s == tag) else { continue };
                match now.tags.iter().find(|(u, _)| u == uid) {
                    Some((_, s)) => *tag = s.clone(),
                    None => {
                        cut.extend(uids.iter().position(|u| u == uid).map(|to| (k, input, to)));
                        tag.clear();
                    }
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum Clipboard {
    Clip(Clip),
    Notes(Vec<Note>),
    Arr(ArrClip),
    /// A range of the timeline on every track (Cut/Copy Time).
    Time(TimeChunk),
    /// A device copied from its title bar menu.
    Device(Device),
    /// A whole track (track header menu: Cut / Copy), pasted after the selected track.
    Track(Track),
    /// A group track with every track inside it, pasted together after the selected track.
    Tracks(Vec<Track>),
}

impl Clipboard {
    /// Every sample what was copied refers to, as `Song::audio_refs_mut` for a Set.
    pub(crate) fn audio_refs_mut(&mut self, f: &mut dyn FnMut(&mut AudioRef)) {
        match self {
            Clipboard::Clip(c) | Clipboard::Arr(ArrClip { clip: c, .. }) => c.audio.iter_mut().for_each(f),
            Clipboard::Notes(_) => {}
            Clipboard::Time(t) => t.clips_mut().filter_map(|a| a.clip.audio.as_mut()).for_each(f),
            Clipboard::Device(d) => crate::model::device_audio_refs(std::slice::from_mut(d), f),
            Clipboard::Track(t) => t.audio_refs_mut(f),
            Clipboard::Tracks(ts) => ts.iter_mut().for_each(|t| t.audio_refs_mut(f)),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Rename {
    Track(TrackRef),
    Scene(usize),
    Locator(usize),
    Clip(ClipSel),
    /// A device on a track, by its uid.
    Device(TrackRef, u64),
    /// Edit Info Text of a track, a clip or a device.
    TrackInfo(TrackRef),
    ClipInfo(ClipSel),
    DeviceInfo(TrackRef, u64),
}

#[derive(Default, Clone)]
pub struct TrackView {
    pub playing: Option<PlayState>,
    pub queued: Option<(Pending, f64)>,
    pub arr_off: bool,
    /// The session clip kept ready while the transport is stopped.
    pub resume: Option<usize>,
}

/// AbleCraft's version as shown (About, --version): `crate::VERSION` (rising with every
/// commit), marked as a pre-release while it is below 1.0.
pub fn version_text() -> String {
    let v = crate::VERSION;
    if v.starts_with("0.") { format!("{v} (alpha)") } else { v.to_string() }
}

/// Writes a recorded note at `beat0` into `clips` (a lane of the arrangement): into the clip
/// already there, or a new four-bar "Recording" clip from the bar it starts in (`bars`: the
/// Set's bar lines).
#[allow(clippy::too_many_arguments)]
fn record_into(clips: &mut Vec<ArrClip>, color: [u8; 3], bars: &crate::model::GridLines, beat0: f64, pitch: u8, len: f64, vel: u8) {
    let idx = match clips.iter().position(|a| beat0 >= a.start && beat0 < a.start + a.len) {
        Some(i) => i,
        None => {
            // (between the clips already on the lane: from the bar the note is in, or the end
            // of a clip still playing there, to four bars on or the next clip - never over
            // one, #538)
            let prev_end = clips.iter().filter(|a| a.start <= beat0).map(|a| a.start + a.len).fold(f64::MIN, f64::max);
            let bar = bars.at(beat0);
            let start = bar.max(prev_end).min(beat0);
            let next = clips.iter().filter(|a| a.start > beat0).map(|a| a.start).fold(f64::MAX, f64::min);
            let four = (0..4).fold(bar, |b, _| bars.step(b, true)) - bar;
            let len = four.min(next - start).max(1.0 / 64.0);
            let mut c = Clip::midi("Recording", color, len);
            c.looping = false;
            clips.push(ArrClip::new(start, len, c));
            clips.len() - 1
        }
    };
    let next = clips.iter().filter(|o| o.start > clips[idx].start + 1e-9).map(|o| o.start).fold(f64::MAX, f64::min);
    let a = &mut clips[idx];
    // (where in the clip the arrangement is there: past a split's offset and the start marker,
    // round the loop for a looping clip - as playback reads it)
    let el = beat0 - a.start + a.offset;
    let l = a.clip.length.max(0.25);
    let st = crate::model::clip_start(&a.clip);
    let ls = a.clip.loop_start.clamp(0.0, l - 0.0625);
    let start = if a.clip.looping && el >= l - st {
        ls + (el - (l - st)).rem_euclid((l - ls).max(0.0625))
    } else {
        st + el
    };
    if !a.clip.looping && start + len > crate::model::clip_end(&a.clip) {
        // (to the bar line after the note; its End marker with it, or the note is never heard -
        // #1466 - and never shorter than it was)
        let end = st + a.offset + bars.ceil(beat0 + len) - a.start;
        a.clip.length = a.clip.length.max(end);
        if a.clip.end_marker > 0.0 {
            a.clip.end_marker = end;
        }
        // (grown no further than the next clip on the lane - #538)
        a.len = a.len.max(end - st - a.offset).min((next - a.start).max(a.len));
    }
    a.clip.notes.push(Note { pitch, start, len, vel, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
}

/// A copying note drag let go where it began: its `copies` (the last notes added) go again.
pub(crate) fn undo_note_copies(clip: &mut Clip, copies: usize) {
    let keep = clip.notes.len().saturating_sub(copies);
    clip.notes.truncate(keep);
}

/// What the UI read from the engine this frame.
#[derive(Default, Clone)]
pub struct RtView {
    pub playing: bool,
    pub beat: f64,
    pub clock: f64,
    /// the beat and the session clock of what is heard, when Delay Compensation makes it wait
    /// (`RtView::heard`)
    pub heard_at: (f64, f64),
    pub tracks: HashMap<u64, TrackView>,
    pub load: f32,
    /// Delay Compensation's whole wait (samples) and the engine's sample rate
    pub pdc_total: usize,
    pub sr: f32,
    /// the measured recording latency (samples), and the browser preview playing (see `Glance`)
    pub rec_latency: f32,
    pub preview: (usize, f64),
    pub any_override: bool,
    /// The tempo playing now (it moves with the song's tempo lane).
    pub tempo: f64,
}

impl RtView {
    /// The beat and the session clock of what is heard now: what is played or moved to it belongs
    /// there, not at the transport's own place (`engine::Rt::heard`).
    pub fn heard(&self) -> (f64, f64) {
        if self.pdc_total == 0 { (self.beat, self.clock) } else { self.heard_at }
    }
}

/// A request made during an edit drag, handled whole once the mouse is released, one per
/// frame: a save with the action that waited on it ("Save changes?": quit, a new Set, another
/// Set) - run as it would have run then - or an action alone (its save was for a Set since
/// replaced), which follows the usual rule for the Set open then.
pub enum Deferred {
    Save(Option<PathBuf>, Option<Pending2>),
    Act(Pending2),
}

/// What a save did: saved now, waiting for a drag to end (it saves on the release, then runs
/// the actions waiting on it), or not saved (failed, or a name is being asked for).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SaveOutcome {
    Saved,
    Waiting,
    NotSaved,
}

/// What an edit command can change (`App::act_mark`): compared before and after it ran.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ActMark {
    counts: (u64, u64, usize, usize),
    sel: (TrackRef, Option<ClipSel>, usize, usize),
    slot_anchor: Option<(usize, usize)>,
    arr_sel: Option<(f64, f64, usize, usize)>,
    loop_brace: (f64, f64, bool),
    asks: (bool, bool),
}

/// What a move through the undo history did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryMove {
    /// It moved this many steps.
    Moved(usize),
    /// There was nothing to move to.
    Nothing,
    /// A change is still being made (a drag): nothing moved.
    Busy,
}

/// A change to the Set's structure waiting for the frame to be drawn (`App::after_frame`).
pub(crate) type Later = Box<dyn FnOnce(&mut App)>;

/// How long a MIDI-mapped control or control surface is still before its run of changes is
/// kept as one undo step (seconds).
const CONTROLLER_IDLE: f64 = 0.6;

pub struct App {
    pub song: Song,
    pub(crate) committed: Song,
    /// When a MIDI-mapped control or a control surface last changed the Set (`ui_now`): its
    /// changes are kept as one undo step once it has been still for `CONTROLLER_IDLE`
    controller_edit_at: f64,
    /// The In/Out tags as they were when the last edit was handed on (see `retag_routes`):
    /// None after a Set came in or an undo, until the next frame looks again.
    pub(crate) route_snapshot: Option<Vec<(u64, String)>>,
    /// The picked locator as (beat, name), and the index it was seen at, to find it again
    /// when locators are added or removed (see `keep_locator_pick`).
    sel_locator_key: Option<(f64, String)>,
    sel_locator_seen: Option<usize>,
    /// The selection's pick count when the locator was picked (`Selection::picks`).
    sel_locator_picks: u64,
    /// The Groove Pool the clipboard's clips name their grooves in (`set_clipboard`).
    pub(crate) clip_pool: Vec<crate::model::PoolGroove>,
    /// What the clipboard names was this in the Set it was copied in; None once another Set is open.
    pub(crate) copied_from: Option<CopiedFrom>,
    /// The edit count when the Rename dialog opened: an edit or undo from elsewhere meanwhile
    /// closes it, so OK never names what has moved into its target's place.
    pub(crate) renaming_gen: Option<u64>,
    /// The step waiting to be kept is a controller's (a mapped knob, a control surface): a
    /// different edit - a click, a key - keeps it first, so the two don't share one undo step.
    controller_pending: bool,
    undo: Vec<Song>,
    redo: Vec<Song>,
    /// The Freeze and Bounce renders written this run: those nothing uses any more are deleted
    /// at exit (#475).
    renders_made: Vec<String>,
    /// Every Set file written this run (saves and copies): a render one of them names is kept.
    sets_written: std::cell::RefCell<Vec<PathBuf>>,
    /// What each undo / redo step did, for the Undo History window.
    undo_names: Vec<String>,
    redo_names: Vec<String>,
    pub dirty: bool,
    pending_commit: bool,
    /// Changes to the Set's structure asked for from a menu while the views draw (delete,
    /// duplicate or group a track, insert or delete a scene): made once the frame is drawn - made
    /// at once, the loops drawing the rest of the tracks or scenes would read past the end
    later: Vec<Later>,
    /// How many device failures (panics while sound played) have been told about
    panics_told: usize,
    /// The next edit may bring in values from outside - an assistant's call, an import, a paste,
    /// a dropped file: it gets the full check (`Song::sanitize`) before the engine has it
    pub(crate) outside_edit: bool,
    /// Edits made during a drag got only the quick repairs: the full check runs once the drag is
    /// committed
    unchecked_drag: bool,
    pub modified: bool,
    /// `modified` as it was before the edit going on now (`commit_now` puts it back when that
    /// edit changed nothing).
    was_modified: bool,
    pub engine: Engine,
    pub rv: RtView,
    pub view: View,
    /// The selected track, device, clip, note editor's clip, picked clips and picked notes:
    /// read through its getters, changed only through its setters (src/selkeep.rs).
    pub sel: crate::selkeep::Selection,
    pub detail: DetailMode,
    pub show_browser: bool,
    pub show_detail: bool,
    /// Both bottom views at once: the Clip View on top of the Device View.
    pub show_second: bool,
    /// Follow actions enabled for the whole Set (the ▶⋮ button on the Main track).
    pub follow_actions_on: bool,
    pub show_mixer: bool,
    /// Which browser section is open ("Audio Effects", "place:Packs", "folder:<path>"...).
    pub browser_cat: String,
    /// Back/forward history of browser sections, and where we are in it.
    pub browser_hist: Vec<String>,
    pub browser_hist_i: usize,
    /// The tag filter column (the orange toggle beside the search field).
    pub browser_tags_on: bool,
    pub browser_tags: HashSet<String>,
    pub browser_open: HashSet<String>,
    pub lib_clips: Vec<(String, String, Clip)>,
    /// Options menu state.
    pub draw_mode: bool,
    pub click_only_rec: bool,
    pub audio_on: bool,
    pub chase_notes: bool,
    /// Options > Lock Envelopes (and the lock button over the track headers): when off, moving
    /// an arrangement clip takes the automation under it along; when on, automation stays put.
    pub lock_envelopes: bool,
    /// The automation points under the dragged clips when the drag began: (track, lane, beat now,
    /// value, beat then) - every picked clip's track, not only the grabbed one's (#723).
    pub(crate) arr_move_auto: Vec<(usize, usize, f64, f32, f64)>,
    /// Where the clip dragged was when they were noted: its track and its start.
    pub(crate) arr_move_from: (usize, f64),
    /// The locator clicked last (its triangle lights up; Delete and Ctrl+R work on it).
    pub sel_locator: Option<usize>,
    pub saved_quant: f64,
    pub show_overview: bool,
    pub show_io: bool,
    pub show_sends: bool,
    /// View > Mixer Controls > Track Delay: a delay field under each mixer strip.
    pub show_delay: bool,
    pub show_returns: bool,
    pub highlight_scale: bool,
    pub browser_preview: bool,
    /// The last previewed browser item (its name) and its audio, drawn in the preview strip.
    pub browser_wave: Option<(String, Arc<AudioData>)>,
    /// The test tone's audio, kept here while the engine plays it, so it is let go on this
    /// thread, not freed in the audio callback (#294).
    pub test_tone_keep: Option<Arc<AudioData>>,
    /// Raw preview: a single plain hit/note instead of a short phrase at the Set's tempo.
    pub browser_raw: bool,
    /// The Sound Libraries window.
    pub show_libraries: bool,
    pub show_undo_history: bool,
    pub punch_in: bool,
    pub punch_out: bool,
    pub overdub: bool,
    pub auto_arm: bool,
    /// The volumes and pans Automation Arm is writing now (src/ride.rs).
    pub(crate) rides: Vec<crate::ride::Ride>,
    pub show_xfader: bool,
    pub key_map_mode: bool,
    /// Key Map mode: the mappable controls drawn this frame, and the one picked for a key.
    pub map_spots: Vec<(Rect, MapTarget)>,
    pub map_sel: Option<MapTarget>,
    /// Where the Key Mappings window sat last frame (the overlay leaves it clear).
    pub km_win_rect: Option<Rect>,
    /// MIDI keyboards and controllers (every input port, opened at start), and the last value
    /// each controller knob sent (a button mapping fires as it passes the middle).
    pub midi_in: Option<crate::midi_in::MidiIn>,
    /// The external MIDI output ports (a MIDI track's MIDI To can name one).
    pub midi_out_ports: Vec<String>,
    /// The output ports' names, when they were still opening at start (see `MidiOut::later`).
    pub midi_out_later: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    /// Following an input's MIDI clock (Sync in Settings).
    pub clock_follow: crate::midi_in::ClockFollow,
    /// The control bar's EXT switch: follow the Sync inputs' clock.
    pub ext_sync: bool,
    /// Tempo Follower (Tap's right-click menu): the tempo follows the beat on the audio input
    pub follow_tempo: bool,
    pub midi_last: HashMap<(u8, u8), u8>,
    /// When MIDI last came in (any input, the computer keyboard too) and when the tracks last
    /// sent notes (the engine's count changed), for the control bar's two lights; `ui_now` is
    /// this frame's time.
    pub midi_in_at: f64,
    /// A live MPE controller: the note sounding on each of its member channels (1-15)
    /// The live notes down now, oldest first: each one's key (port, channel, pitch), id and the
    /// tracks it went to (its note-off and expression go there too, wherever live input points
    /// by then).
    live_notes: Vec<LiveNote>,
    next_note_id: u32,
    /// Each MIDI input port's MPE state, by the port's name (src/midi_in.rs `MpeIn`).
    pub mpe_ports: HashMap<String, crate::midi_in::MpeIn>,
    pub midi_out_at: f64,
    /// When a mapped key or MIDI control last moved a control, and when feedback last went
    /// out to a control surface: the control bar's two remote lights, between Key and MIDI.
    pub remote_in_at: f64,
    pub remote_out_at: f64,
    pub midi_out_seen: u64,
    /// The engine's readout as last seen written (count, when): when it stops moving (no sound
    /// card asking) the screen writes it itself
    engine_renders: (u64, f64),
    /// The settings last handed to the engine, and when (they go again when they change, and
    /// every half second in case the engine was made anew)
    sent_settings: [f64; 7],
    settings_at: f64,
    /// Network Sync while it is on, and what it last agreed with here: the tempo, the
    /// transport, and the starts / stops from other copies acted on
    pub netsync: Option<crate::netsync::NetSync>,
    net_tempo_seen: f64,
    net_playing_seen: bool,
    net_run_events: u64,
    /// Whether the first plug-in scan ran last frame (see `plugin_scan_frame`)
    plugin_scan_seen: bool,
    pub ui_now: f64,
    /// The sound card input could not be opened (not retried every frame), and whether armed
    /// audio tracks were recording last frame.
    pub input_failed: bool,
    /// When the input was last tried (`ui_now`).
    input_retry_at: f64,
    /// No audio output since the last notice (said once), and when it was last tried.
    audio_lost: bool,
    audio_retry_at: f64,
    pub was_rec: bool,
    pub midi_map_mode: bool,
    /// Recently played keyboard notes for Capture MIDI. Lengths and gaps are measured on the
    /// steady clock; the engine's beat only places the phrase in its bar.
    pub capture_buf: Vec<Played>,
    clip_hold: Option<u64>,
    pub nudging: bool,
    pub show_files: bool,
    /// Clip View tab: 0 = notes, 1 = envelopes, 2 = expression.
    pub clip_tab: u8,
    /// The control the clip view's Envelopes tab shows.
    pub clip_env_target: AutoTarget,
    pub browser_sel: Option<String>,
    /// Which row of that name is selected (its folder, device and file or item): rows of one
    /// name in different folders were all selected, and the arrow keys got stuck on them (#789).
    /// None: the first row of the name.
    pub browser_sel_key: Option<String>,
    pub browser_filter: String,
    /// Show Similar Files: the list shows the samples most like this one (cleared by moving
    /// to another section).
    pub browser_similar: Option<PathBuf>,
    /// A rack's Macro Map mode: the rack (by id) and the macro picked to map (0..7), if any.
    pub macro_map: Option<(u64, Option<u8>)>,
    /// A drum pad's effect open for editing: (kit, the effect's id).
    pub kit_fx_edit: Option<(u64, u64)>,
    /// The samples found for it (worked out once, when asked).
    pub browser_similar_found: Vec<PathBuf>,
    /// The browser's lists, kept from frame to frame.
    pub browser_kept: crate::browser::KeptLists,
    /// Show Similar Files still comparing: its answer comes here.
    pub browser_similar_job: Option<crate::browser::SimilarJob>,
    pub sample_dir: Option<PathBuf>,
    pub sample_files: Vec<PathBuf>,
    pub keys_on: bool,
    pub octave: i32,
    pub velocity: u8,
    held_keys: HashMap<Key, u8>,
    /// The note keys down as part of a shortcut in a plug-in's window: no notes until let go.
    plug_shortcut_keys: Vec<Key>,
    /// Notes held down on MIDI keyboards now (channel, note): lit on the piano roll's keys, and
    /// the MIDI In light stays on while any is held.
    pub midi_held: std::collections::BTreeSet<(u8, u8)>,
    /// Notes being recorded, by their live note's id: (engine clock and beat at the note-on,
    /// velocity, pitch)
    rec_notes: HashMap<u32, (f64, f64, u8, u8)>,
    /// Take lanes: the lane each track records this pass into (a new one per pass; Stop ends it)
    take_pass: HashMap<u64, usize>,
    /// The notes this pass recorded into session clips: without Overdub a new note replaces what
    /// it plays over, but not the rest of its own chord or phrase (#1262).
    rec_pass: Vec<RecNote>,
    pub record: bool,
    pub metronome: bool,
    pub start_marker: f64,
    pub arr_zoom: f32,
    /// Arrangement time selection made by dragging across lanes: (start, end) in beats and the
    /// first and last track it covers.
    pub arr_sel: Option<(f64, f64, usize, usize)>,
    /// Arrangement grid: snap on/off, adaptive width (0 widest .. 4 narrowest) or a fixed size in
    /// beats, and triplets.
    pub arr_snap: bool,
    pub arr_adapt: u8,
    pub arr_fixed: Option<f64>,
    /// The fixed grid was picked as a note value (1/2, 1/4...), not as bars: in a Set that begins in
    /// 2/4 they can be equally long.
    pub arr_fixed_note: bool,
    pub arr_triplet: bool,
    /// The zoom and scroll before "zoom to time selection", for zooming back.
    pub arr_zoom_back: Option<(f32, f32)>,
    /// The time ruler's format: 0 = minutes:seconds, 1..=5 = frames at 24, 25, 30, 29.97 drop
    /// frame, 29.97 non-drop.
    pub time_fmt: u8,
    /// Where playback last stopped, for Continue Playback, and where the insert marker was then:
    /// moved since, playback carries on from the marker.
    pub stopped_at: Option<(f64, f64)>,
    pub arr_scroll: f32,
    pub arr_scroll_y: f32,
    pub session_scroll_x: f32,
    pub session_scroll_y: f32,
    /// How far the mixer under the Arrangement and in the Second Window is scrolled sideways.
    pub mixer_scroll_x: f32,
    pub pr_zoom: f32,
    pub pr_row_h: f32,
    /// With Fold on: the row height zoomed to (None = the rows stretched to fill the editor,
    /// until the person zooms), and the row height and fold state drawn last frame (for zoom).
    pub pr_fold_h: Option<f32>,
    pub pr_eff_h: f32,
    pub pr_eff_folded: bool,
    /// The note editor's grid rectangle and (clip length, top pitch limit), stored
    /// every frame it is drawn so keyboard zoom can anchor like the wheel does.
    pub pr_view: Option<(egui::Rect, f64, f32)>,
    pub pr_scroll: f32,
    pub pr_top: f32,
    pub pr_grid: f64,
    /// Snap note drawing and drags to the song's scale.
    pub pr_scale: bool,
    /// Piano-roll folding: 0 = off, 1 = fold to the clip's pitches, 2 = fold to the scale.
    pub pr_fold: u8,
    /// The piano-roll key held down now: the track it plays on and its pitch (so its note-off
    /// goes to that track whatever is selected by the time it is let go).
    pub pr_key: Option<(u64, u8)>,
    /// The press on the piano-roll keys that is down now (or just came up) already sounded
    /// while held: its click doesn't play it again. (`pr_key` can't tell: it is let go before
    /// the piano roll sees the button come up.)
    pub pr_key_heard: bool,
    pub pr_audition: Option<(u64, u8, f64)>,
    /// The previewed note sounds while the mouse stays down on the note it was pressed on (a
    /// press plays it, letting go ends it - not a second time on the release).
    pub pr_audition_held: bool,
    /// the piano roll's listen toggle: notes and keys you touch are heard
    pub pr_preview: bool,
    /// the note editor's insert mark (a beat), set by clicking empty grid
    /// (with the clip it was set in, by its id: `insert_mark`)
    pub pr_insert: Option<(u64, f64)>,
    /// the lane under the notes shows (and edits) each note's chance instead of its velocity
    pub pr_lane_chance: bool,
    /// the note editor was the last place clicked, so the arrow keys move its notes
    pub pr_focus: bool,
    /// Where the menu bar is (a click there, or in an open menu, leaves the note editor's
    /// focus as it was: Edit > Delete deletes the notes when the editor had it)
    pub menu_bar_rect: egui::Rect,
    /// The last place clicked was the Session / Arrangement view (main_focus) or the device
    /// chain (dev_focus): the arrow keys then work there.
    pub main_focus: bool,
    pub dev_focus: bool,
    /// The pointer is over the browser (its arrow keys win).
    pub browser_hover: bool,
    /// the track whose header was clicked, and the clip selection at that moment: the
    /// header shows as selected (light blue) until a clip or slot is picked instead
    pub head_sel_at: Option<(TrackRef, Option<ClipSel>)>,
    /// Session View: a block of clip slots picked with Shift (arrow keys or click) - its other
    /// corner (track, scene) and the slot it was drawn to; it holds while that slot stays the
    /// selected one
    /// Session View: the slot (track, scene) a box drag over empty space began on, while the
    /// button is held: the slots from it to the one under the pointer are picked (#793)
    pub slot_box: Option<(usize, usize)>,
    /// Session View: the clip being dragged is one of a picked block, which moves with it (#794)
    pub block_drag: bool,
    /// Session View: a scene picked by clicking it (light blue in the Main column) and the
    /// selected track at that moment; picking anything else lets go of it
    pub sel_scene: Option<(usize, TrackRef)>,
    /// More tracks picked with the selected one (Ctrl/Shift on the name plates), by id.
    pub sel_more: Vec<u64>,
    /// Control surfaces (Mackie Control): the first track on the surface's eight strips, what
    /// was last sent to it, and the ports it was sent for (a change sends everything again)
    pub surface_bank: usize,
    surface_fb: crate::surface::Feedback,
    surface_ports: Vec<String>,
    /// The output ports the surfaces' and the grids' feedback last went to (by name): when they
    /// change - an output opened late, a rescan, one coming back - everything is sent again
    /// (#827)
    surface_outs: Vec<String>,
    grid_outs: Vec<String>,
    /// Pad grids: the grid's first track and scene, what was last sent, and its ports
    pub grid_track: usize,
    pub grid_scene: usize,
    grid_fb: crate::surface::grid::Feedback,
    /// Light messages (pad grids, control surfaces) not yet sent: they go out first on later
    /// frames, within the lights' share of the MIDI-out queue - a newer state of a light takes
    /// an older one's place (#720)
    light_backlog: Vec<(String, [u8; 3])>,
    /// The lights' own queue to the MIDI-out thread (`midi_out::MidiOut::lights_tx`)
    pub(crate) lights_tx: Option<std::sync::mpsc::SyncSender<crate::midi_out::OutMsg>>,
    grid_ports: Vec<String>,
    /// a selection rectangle being dragged in the note editor: where it started
    /// (beat, row) and the selection it adds to
    pub pr_marquee: Option<(f64, f32, Vec<usize>)>,
    /// The autosave folder as craft-libs' recovery store (`craft_platform::autosave`): this run's
    /// copy of the Set, and the copies runs that ended badly left (none when taking pictures).
    /// Held open while this copy runs, so other copies know its autosave is not a crash.
    pub recovery: Option<std::sync::Arc<craft_platform::autosave::RecoveryStore>>,
    /// AI assistants connected over MCP (Settings > MCP; src/mcp_live.rs).
    pub mcp: crate::mcp_live::McpState,
    /// Counts the Set's changes (each settled edit, undo or redo), so an assistant waiting for
    /// the person's next change sees one.
    pub edit_gen: u64,
    /// How many of those were tempos from outside (`tempo_outside_history`, `own_edits`).
    outside_tempos: u64,
    /// Counts each change made to the Set (`changed`) and each copy to the clipboard (`copy`),
    /// at once: whether a command acted is read from them (#741)
    pub changes: u64,
    pub copies: u64,
    /// Counts the Sets put in place (each `replace_song`): a Set still loading when another
    /// came is dropped (#799).
    pub set_gen: u64,
    /// A Set another launch handed over, and what to say once it is open of those named with it
    left_out: Option<(PathBuf, String)>,
    /// A Set being read and its samples decoded on a worker, the window drawing meanwhile; put
    /// in place when it arrives (#799).
    pub opening: Option<OpeningSet>,
    /// A clip being separated into stems on a worker (src/stemrun.rs - #1443).
    pub(crate) stem_run: Option<crate::stemrun::StemRun>,
    pub path: Option<PathBuf>,
    pub status: String,
    tap_times: Vec<f64>,
    pub renaming: Option<(Rename, String)>,
    pub meters: HashMap<u64, [f32; 2]>,
    /// Each track's RMS level (left, right), falling back as `meters` does: the solid part of its
    /// meter, under the peak.
    pub meters_rms: HashMap<u64, [f32; 2]>,
    pub master_meter: [f32; 2],
    pub drop_zones: Vec<(Rect, DropTarget)>,
    /// The sample being dragged from the browser and its length in seconds (read once a drag).
    pub drag_len_cache: Option<(std::path::PathBuf, f64)>,
    pub drag: Option<crate::arrange::Drag>,
    pub show_about: bool,
    /// Help > Built-In Lessons (which lesson and page) and Help > Read the AbleCraft Manual
    /// (which section).
    pub show_lessons: bool,
    pub lesson_at: (usize, usize),
    pub show_manual: bool,
    pub manual_at: usize,
    pub show_export: bool,
    pub prefs: crate::prefs::Prefs,
    pub show_prefs: bool,
    pub prefs_tab: usize,
    pub show_shortcuts: bool,
    /// The system menu bar on macOS (craft-menu, src/menubar.rs); None elsewhere
    pub native_menu: Option<crate::menubar::SystemMenu>,
    /// File dialogs waiting to show or answer (craft-dialogs, src/filedlg.rs)
    pub dialogs: craft_dialogs::Dialogs<crate::filedlg::Then>,
    /// The control channel, when started with --control (craft-automation, src/control.rs)
    pub control: Option<crate::control::Control>,
    /// The Groove Pool window.
    pub show_groove_pool: bool,
    pub export_opts: crate::engine::ExportOpts,
    /// An action waiting on "Save changes?".
    pub pending: Option<Pending2>,
    /// The edit settled next is a whole-Set time edit (Insert Silence, Cut / Duplicate / Delete /
    /// Paste Time): it may move a frozen track's render as it moves every other track, even where
    /// the kept original has nothing to move - its render tail (#1003).
    pub(crate) time_edit_settle: bool,
    /// The song is a script's working copy for now (src/scriptview.rs `with_script_ctx`): the
    /// engine stays with the person's Set.
    pub(crate) on_script_copy: bool,
    /// Export Portable Set waiting on the person: the plug-ins it would leave live, named in its
    /// question (`missing::plugins_left_live`, #713).
    pub portable_ask: Option<Vec<String>>,
    pub recover: Option<craft_platform::autosave::RecoveryEntry>,
    allow_close: bool,
    last_autosave: f64,
    /// Recordings no folder would take yet, by the file each clip names: kept until they are
    /// written (`write_unsaved_takes`), tried again from `next_take_try` on.
    pub(crate) unsaved_takes: Vec<(PathBuf, Arc<crate::model::AudioData>)>,
    /// Where Next / Previous Locator last sent the playing song, and the session clock then.
    jumped: Option<(f64, f64)>,
    next_take_try: f64,
    /// What to say with "Recorded ..." of a take whose file isn't where it belongs.
    take_note: Option<String>,
    /// The Autosaves folder chosen, where it couldn't be opened as AbleCraft started.
    pub autosaves_lost: Option<PathBuf>,
    /// How many recovery copies this run has written (the revision in their note).
    autosave_rev: u64,
    pub clipboard: Option<Clipboard>,
    /// The track a copied clip came from (for Paste Bounced Audio), by id.
    pub clip_src: Option<u64>,
    pub lane_h: HashMap<u64, f32>,
    /// Which tracks show their automation lane in the arrangement.
    pub auto_show: HashSet<u64>,
    /// Which control each track's automation lane draws on.
    pub auto_sel: HashMap<u64, AutoTarget>,
    /// Help text for whatever is under the pointer (Info View).
    pub info: Option<(String, String)>,
    pub info_last: Option<(String, String)>,
    pub outputs: Vec<String>,
    /// The system's audio inputs, listed when Settings > Audio first shows them (and again with
    /// its rescan button): listing them makes an audio host, too slow for every frame.
    pub inputs: Option<Vec<String>>,
    pub toast: Option<(String, f64)>,
    pub probes: HashMap<u64, crate::engine::Probe>,
    /// Each device meter's falling levels, held peaks and clip lights (src/detail.rs).
    pub dev_meters: HashMap<u64, crate::detail::MeterState>,
    /// Where each device panel of the chain shown sits this frame (for dragging devices).
    pub dev_rects: Vec<(usize, egui::Rect)>,
    /// A device being dragged along the chain by its title: its track and place.
    pub dev_drag: Option<(TrackRef, usize)>,
    pub peak_hold: HashMap<u64, (f32, f64)>,
    pub mixer_split_y: Option<f32>,
    /// Top edge of the arrangement's mixer section this frame (for its divider).
    pub arr_mixer_split_y: Option<f32>,
    /// What the bottom panel showed when it was shut: (Info View, the views, which view, both
    /// views, History panel).
    pub bottom_hidden_info: Option<(bool, bool, DetailMode, bool, bool)>,
    /// How many of the oldest undo steps were let go (Settings > File & Folder > Undo steps):
    /// the earliest step kept is then not the Set as it was opened.
    pub undo_dropped: usize,
    /// What the bottom area really shows this frame (a narrow window can leave no room for the
    /// Info View or the History panel even with their switches on): hover help goes to the
    /// status line when the Info View isn't on screen, and the buttons light for what shows.
    pub info_shown: bool,
    pub history_shown: bool,
    /// The bottom area's width and the room its views need, last frame (to tell whether a side
    /// panel fits on its own).
    pub side_room: (f32, f32),
    /// The History panel is hidden with the bottom panel (its switch stays on, so it is back
    /// with the bottom panel, and after a restart).
    pub history_hidden: bool,
    /// The same for the Info View: hidden with the bottom panel, its switch left on.
    pub info_hidden: bool,
    /// A mouse button is down this frame (read once per frame: whether a drag is going on).
    pub pointer_down: bool,
    /// A side panel was just switched on: the bottom area says so if it can't show it, with
    /// the room it measures when it draws (0 Info View, 1 History panel).
    pub panel_request: Option<u8>,
    /// A Set was opened while a mouse button was down: whatever that press still changes
    /// belongs to opening it, not to an undo step of its own; and egui's drag is stopped.
    pub fresh_set_hold: bool,
    pub stop_drag: bool,
    /// A session clip is being dragged (egui's drag payload), seen once per frame.
    pub clip_drag_active: bool,
    /// Where in the history the Set was last saved (steps let go + steps kept), so undoing back
    /// to it clears the modified mark; `None` when that state can't be reached any more.
    pub saved_pos: Option<usize>,
    /// The History panel goes first in the bottom area (it was asked for where both don't fit;
    /// the Info View's switch stays on and it is back when there is room).
    pub history_first: bool,
    /// The frame the engine last got the Set: a newly added plug-in's window opens on a later
    /// frame, once the engine has made the plug-in.
    pub engine_synced_frame: u64,
    /// Requests made during an edit drag (`Deferred`), in order: each is handled whole once the
    /// mouse is released, one per frame, never under a question or a file picker
    /// (`queue_blocked`). A save's file `None` is the Set's file when it runs (Ctrl+S after a
    /// Save As saves the new file).
    pub save_waiting: std::collections::VecDeque<Deferred>,
    /// A change only the view needs (a track column's width being dragged): kept as an edit -
    /// so Undo and Save wait for it - but handed to the engine once, on the release.
    pub layout_dirty: bool,
    /// Frames in a row with no mouse button down (the app's own drag is let go after the
    /// release frame, even when the view that started it doesn't draw again).
    pub pointer_up_frames: u32,
    /// Hot-swap on: the device (track, device uid) that the next device loaded from the
    /// browser replaces.
    pub hot_swap: Option<u64>,
    pub prefs_dirty: bool,
    /// View > Console's own state (filter, search, its copy of the lines).
    pub console: crate::console::ConsoleState,
    /// The Script window (src/scriptview.rs): its text, output and the run going on.
    pub script: crate::scriptview::ScriptState,
    pub zoom_to_song: bool,
    screenshot: Option<PathBuf>,
    pub(crate) frame_count: u64,
    shot_requested: bool,
    shot_done: Arc<AtomicBool>,
    /// Whether `--screenshot`'s picture was written (`main` ends with 1 when it wasn't - #1654).
    pub shot_saved: Arc<AtomicBool>,
    /// Open hosted plug-in editor windows (device uid, handle): polled every frame while open,
    /// dropped when the plug-in's own window closes or its device is deleted.
    pub(crate) plug_editors: Vec<(u64, Box<dyn soundcraft_dsp::PluginEditor>)>,
    /// The engine's rebuild count (`Rt::rebuilds`) the open plug-in windows belong to.
    pub(crate) editors_rebuild: u64,
    /// View > Second Window: the mixer in a window of its own (for a second screen).
    pub second_window: bool,
    /// Plug-ins just added whose windows open once the engine has made them.
    pub plugin_open_queue: Vec<(u64, String)>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, screenshot: Option<PathBuf>, open: Option<PathBuf>, arrange: bool) -> Self {
        if screenshot.is_none() {
            crate::plugins::in_window();
        }
        // like the original, a new document starts empty; the demo song is under Help > Load Demo Set
        let mut prefs = if screenshot.is_some() { crate::prefs::Prefs::default() } else { crate::prefs::Prefs::load() };
        // a new Set's colours: a scheme at random, never the one the last launch had
        crate::model::note_scheme(prefs.last_color_scheme);
        // ABLECRAFT_DEMO=1 starts with the demo Set, ABLECRAFT_DEMO=3 with the 3-minute demo song (pictures)
        let mut song = match std::env::var("ABLECRAFT_DEMO").ok().as_deref().map(str::trim) {
            Some("3") => crate::demo_song3::song(),
            Some(_) => demo_song(),
            None => Song::default_set(),
        };
        if screenshot.is_none() && prefs.last_color_scheme != crate::model::last_scheme() {
            prefs.last_color_scheme = crate::model::last_scheme();
            prefs.save();
        }
        let mut status = String::new();
        let mut path = None;
        let live = open.clone().filter(|p| is_live_set(p));
        if let Some(p) = open.as_ref().filter(|_| live.is_none()) {
            match load_set(p) {
                Ok(s) => {
                    song = s;
                    path = Some(p.clone());
                    status = format!("Opened {}{}", p.display(), crate::missing::opening_note(&song));
                }
                Err(e) => status = e,
            }
        }
        // ABLECRAFT_ZOOM=2 starts at that interface zoom (for pictures of large scaling)
        if let Some(z) = std::env::var("ABLECRAFT_ZOOM").ok().and_then(|v| v.trim().parse::<f32>().ok()) {
            prefs.ui_scale = z.clamp(0.6, 2.0);
        }
        // the theme from the preferences (ABLECRAFT_THEME="PhotoCraft Pro (Dark)" picks one for
        // pictures), with its brightness / saturation trim and its interface font
        let theme_name = std::env::var("ABLECRAFT_THEME").unwrap_or_else(|_| prefs.theme.clone());
        crate::theme::set(crate::theme::index_of(&theme_name));
        crate::theme::set_adjust(prefs.brightness, prefs.saturation);
        install_theme_font(&cc.egui_ctx);
        crate::theme::apply(&cc.egui_ctx);
        // a double-click may take as long as the system allows (Windows: half a second by
        // default); egui's own 0.3 s turned an ordinary double-click on a clip into two clicks
        cc.egui_ctx.options_mut(|o| o.input_options.max_double_click_delay = 0.5);
        App::apply_zoom(&cc.egui_ctx, prefs.ui_scale);
        // craft-libs' interface runtime on this window (src/craftui.rs): AbleCraft's look stays its own
        crate::craftui::install(&cc.egui_ctx);
        // MIDI coming in wakes the window at once (src/midi_in.rs)
        crate::midi_in::set_waker(&cc.egui_ctx);
        // the middle button only pans views (src/widgets.rs): taken out of the input after the
        // runtime's own hook, so neither real nor injected middle presses reach the widgets
        cc.egui_ctx.add_plugin(crate::widgets::MiddlePan);
        // macOS: the menus as the system menu bar (craft-menu); nothing elsewhere
        let native_menu = crate::menubar::install(&cc.egui_ctx);
        let mut engine = Engine::new(&song);
        engine.choice = prefs.output_device.clone();
        engine.input_choice = prefs.input_device.clone();
        // unsaved work from a run that didn't close normally
        // (only autosaves whose copy is no longer running: another open AbleCraft's own
        // autosave is not a crash)
        // (craft-libs' recovery store: each run holds a file lock in the autosave folder, so a
        // copy whose run is gone is told from a running copy's on every system)
        let (recovery, no_folder) = if screenshot.is_none() { crate::prefs::open_recovery() } else { (None, None) };
        let recover = match (&recovery, open.is_none()) {
            (Some(store), true) => store.leftovers().into_iter().find(|e| e.meta.extension.eq_ignore_ascii_case("ablecraft")),
            _ => None,
        };
        let sample_dir = prefs
            .sample_dir
            .clone()
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| PathBuf::from(h).join("Music")));
        let mut app = Self {
            committed: song.clone(),
            controller_edit_at: f64::NEG_INFINITY,
            route_snapshot: None,
            sel_locator_key: None,
            sel_locator_seen: None,
            sel_locator_picks: 0,
            clip_pool: Vec::new(),
            copied_from: None,
            renaming_gen: None,
            controller_pending: false,
            song,
            undo: vec![],
            redo: vec![],
            renders_made: vec![],
            sets_written: Default::default(),
            undo_names: vec![],
            redo_names: vec![],
            dirty: false,
            pending_commit: false,
            later: Vec::new(),
            panics_told: 0,
            outside_edit: false,
            unchecked_drag: false,
            modified: false,
            was_modified: false,
            engine,
            rv: RtView::default(),
            view: if arrange { View::Arrange } else { View::Session },
            sel: Default::default(),
            detail: DetailMode::Devices,
            show_browser: true,
            show_detail: true,
            show_second: false,
            follow_actions_on: true,
            show_mixer: true,
            browser_cat: "Audio Effects".into(),
            browser_hist: vec!["Audio Effects".into()],
            browser_hist_i: 0,
            browser_tags_on: true,
            browser_tags: HashSet::new(),
            browser_open: HashSet::new(),
            lib_clips: library_clips(),
            draw_mode: false,
            click_only_rec: false,
            audio_on: true,
            chase_notes: true,
            lock_envelopes: false,
            arr_move_auto: vec![],
            arr_move_from: (0, 0.0),
            sel_locator: None,
            saved_quant: 4.0,
            show_overview: false,
            show_io: true,
            show_sends: true,
            show_delay: false,
            show_returns: true,
            highlight_scale: true,
            browser_preview: true,
            browser_wave: None,
            test_tone_keep: None,
            browser_raw: false,
            show_libraries: false,
            show_undo_history: false,
            punch_in: false,
            punch_out: false,
            // (Automation Arm off: on, every level set while listening is written into the song -
            // the original, on from the start, writes only while it records)
            overdub: false,
            auto_arm: false,
            rides: Vec::new(),
            show_xfader: false,
            key_map_mode: false,
            map_spots: Vec::new(),
            map_sel: None,
            km_win_rect: None,
            // (tests never open the machine's MIDI ports)
            midi_in: if std::env::var("ABLECRAFT_NO_MIDI").is_ok() || cfg!(test) { None } else { Some(crate::midi_in::MidiIn::open()) },
            midi_out_ports: vec![],
            midi_out_later: None,
            clock_follow: Default::default(),
            ext_sync: true,
            follow_tempo: false,
            midi_last: HashMap::new(),
            midi_in_at: f64::NEG_INFINITY,
            live_notes: Vec::new(),
            next_note_id: 0,
            mpe_ports: HashMap::new(),
            midi_out_at: f64::NEG_INFINITY,
            remote_in_at: f64::NEG_INFINITY,
            remote_out_at: f64::NEG_INFINITY,
            midi_out_seen: 0,
            engine_renders: (0, 0.0),
            sent_settings: [f64::NAN; 7],
            settings_at: 0.0,
            netsync: None,
            net_tempo_seen: f64::NAN,
            net_playing_seen: false,
            net_run_events: 0,
            plugin_scan_seen: false,
            ui_now: 0.0,
            input_failed: false,
            input_retry_at: 0.0,
            audio_lost: false,
            audio_retry_at: 0.0,
            was_rec: false,
            midi_map_mode: false,
            capture_buf: vec![],
            clip_hold: None,
            nudging: false,
            show_files: false,
            clip_tab: 0,
            clip_env_target: AutoTarget::Volume,
            browser_sel: None,
            browser_sel_key: None,
            browser_filter: String::new(),
            browser_similar: None,
            macro_map: None,
            kit_fx_edit: None,
            browser_similar_found: vec![],
            browser_kept: Default::default(),
            browser_similar_job: None,
            sample_dir: None,
            sample_files: vec![],
            keys_on: prefs.computer_keyboard,
            octave: prefs.keyboard_octave,
            velocity: prefs.keyboard_velocity,
            held_keys: HashMap::new(),
            plug_shortcut_keys: vec![],
            midi_held: Default::default(),
            rec_notes: HashMap::new(),
            take_pass: HashMap::new(),
            rec_pass: vec![],
            record: false,
            metronome: false,
            start_marker: 0.0,
            arr_zoom: 18.0,
            arr_sel: None,
            arr_snap: true,
            arr_adapt: 3,
            arr_fixed: None,
            arr_fixed_note: false,
            arr_triplet: false,
            arr_zoom_back: None,
            time_fmt: 0,
            arr_scroll: 0.0,
            arr_scroll_y: 0.0,
            stopped_at: None,
            session_scroll_x: 0.0,
            mixer_scroll_x: 0.0,
            session_scroll_y: 0.0,
            pr_zoom: 1.0,
            pr_row_h: prefs.piano_row_h,
            pr_fold_h: None,
            pr_eff_h: 9.0,
            pr_eff_folded: false,
            pr_view: None,
            pr_scroll: 0.0,
            pr_top: 84.0,
            pr_grid: 0.25,
            pr_scale: true,
            pr_fold: 0,
            pr_key: None,
            pr_key_heard: false,
            pr_audition: None,
            pr_audition_held: false,
            pr_preview: true,
            pr_insert: None,
            pr_lane_chance: false,
            pr_focus: false,
            menu_bar_rect: egui::Rect::NOTHING,
            main_focus: false,
            dev_focus: false,
            browser_hover: false,
            head_sel_at: None,
            slot_box: None,
            block_drag: false,
            sel_scene: None,
            sel_more: Vec::new(),
            surface_bank: 0,
            surface_fb: Default::default(),
            surface_ports: vec![],
            surface_outs: vec![],
            grid_outs: vec![],
            grid_track: 0,
            grid_scene: 0,
            grid_fb: Default::default(),
            light_backlog: Vec::new(),
            lights_tx: None,
            grid_ports: vec![],
            pr_marquee: None,
            recovery,
            autosaves_lost: no_folder.is_some().then(crate::prefs::autosave_dir),
            mcp: Default::default(),
            edit_gen: 0,
            outside_tempos: 0,
            set_gen: 0,
            left_out: None,
            changes: 0,
            copies: 0,
            opening: None,
            stem_run: None,
            path,
            status,
            tap_times: vec![],
            renaming: None,
            meters: HashMap::new(),
            meters_rms: HashMap::new(),
            master_meter: [0.0; 2],
            drop_zones: vec![],
            drag_len_cache: None,
            drag: None,
            show_about: false,
            show_lessons: false,
            lesson_at: (0, 0),
            show_manual: false,
            manual_at: 0,
            show_export: false,
            prefs: prefs.clone(),
            show_prefs: false,
            prefs_tab: 0,
            show_shortcuts: false,
            native_menu,
            dialogs: crate::filedlg::queue(&cc.egui_ctx),
            control: crate::control::start(&cc.egui_ctx, crate::control::PORT_FLAG.get().copied()),
            show_groove_pool: false,
            export_opts: crate::engine::ExportOpts { sr: prefs.export_sr, bits: prefs.export_bits, normalize: prefs.export_normalize, format: crate::engine::ExportFormat::from_key(&prefs.export_format).unwrap_or(if prefs.export_mp3 { crate::engine::ExportFormat::Mp3 } else if prefs.export_flac { crate::engine::ExportFormat::Flac } else { crate::engine::ExportFormat::Wav }), kbps: if [128, 192, 224, 256, 320].contains(&prefs.export_kbps) { prefs.export_kbps } else { 320 }, ..Default::default() },
            pending: None,
            time_edit_settle: false,
            on_script_copy: false,
            portable_ask: None,
            recover,
            allow_close: false,
            last_autosave: 0.0,
            unsaved_takes: vec![],
            jumped: None,
            next_take_try: 0.0,
            take_note: None,
            autosave_rev: 0,
            clipboard: None,
            clip_src: None,
            lane_h: HashMap::new(),
            auto_show: HashSet::new(),
            auto_sel: HashMap::new(),
            info: None,
            info_last: None,
            outputs: vec![],
            inputs: None,
            toast: None,
            probes: HashMap::new(),
            dev_meters: HashMap::new(),
            dev_rects: vec![],
            dev_drag: None,
            peak_hold: HashMap::new(),
            mixer_split_y: None,
            arr_mixer_split_y: None,
            bottom_hidden_info: None,
            undo_dropped: 0,
            info_shown: false,
            history_shown: false,
            side_room: (0.0, 0.0),
            history_hidden: false,
            info_hidden: false,
            pointer_down: false,
            panel_request: None,
            fresh_set_hold: false,
            stop_drag: false,
            clip_drag_active: false,
            saved_pos: Some(0),
            history_first: false,
            engine_synced_frame: 0,
            save_waiting: Default::default(),
            layout_dirty: false,
            pointer_up_frames: 0,
            hot_swap: None,
            prefs_dirty: false,
            console: crate::console::ConsoleState { follow: true, ..Default::default() },
            script: Default::default(),
            zoom_to_song: false,
            screenshot,
            frame_count: 0,
            shot_requested: false,
            shot_done: Arc::new(AtomicBool::new(false)),
            shot_saved: Arc::new(AtomicBool::new(false)),
            plug_editors: vec![],
            editors_rebuild: 0,
            second_window: false,
            plugin_open_queue: vec![],
        };
        // diagnostics for pictures: ABLECRAFT_DEMO opens the demo song with a clip selected,
        // ABLECRAFT_CLIP=1 also opens a tall Clip View on it
        if std::env::var("ABLECRAFT_DEMO").is_ok() {
            app.sel.set_clip(Some(ClipSel::Slot(1, 1)));
            app.sel.set_track(TrackRef::Track(1));
        }
        // ABLECRAFT_OPEN=<file> opens a Set at start, for pictures (with ABLECRAFT_NO_SAMPLES a
        // Live Set is read without loading any of its samples)
        if let Ok(f) = std::env::var("ABLECRAFT_OPEN") {
            let p = std::path::PathBuf::from(&f);
            if std::env::var("ABLECRAFT_NO_SAMPLES").is_ok() {
                let text = if f.ends_with(".xml") { std::fs::read_to_string(&p).unwrap_or_default() } else { String::new() };
                if let Ok((s, notes)) = crate::als::parse_als_with(&text, p.parent().unwrap_or(std::path::Path::new(".")), &[], false) {
                    for uid in &notes.folded {
                        app.lane_h.insert(*uid, crate::als::FOLDED_LANE_H);
                    }
                    app.song = s;
                    app.committed = app.song.clone();
                    app.sel.set_clip(None);
                    app.sel.set_track(TrackRef::Track(0));
                }
            } else {
                // (here and now: the picture is taken of the Set opened)
                app.open_path_now(&p);
            }
        }
        // ABLECRAFT_SHOT_DIALOG=rename opens the Rename dialog on the first track, =save the Save
        // changes? question, =about the About
        // dialog (pictures of the
        // craft dialogs, src/craftdlg.rs)
        if std::env::var("ABLECRAFT_SHOT_DIALOG").is_ok_and(|v| v == "save") {
            app.pending = Some(Pending2::Quit);
        }
        if let Some(tab) = std::env::var("ABLECRAFT_SHOT_DIALOG").ok().and_then(|v| match v.as_str() {
            "settings" => Some(0),
            "settings-audio" => Some(1),
            "settings-file" => Some(2),
            "settings-record" => Some(3),
            "settings-theme" => Some(4),
            "settings-plugins" => Some(5),
            "settings-midi" => Some(6),
            _ => None,
        }) {
            app.show_prefs = true;
            app.prefs_tab = tab;
        }
        if std::env::var("ABLECRAFT_SHOT_DIALOG").is_ok_and(|v| v == "export") {
            app.show_export = true;
        }
        if std::env::var("ABLECRAFT_SHOT_DIALOG").is_ok_and(|v| v == "about") {
            app.show_about = true;
        }
        // ABLECRAFT_SHOT_DIALOG=script shows the Script window docked, with the example the
        // manual names in it and a line of its own marked as the assistant's (pictures)
        if std::env::var("ABLECRAFT_SHOT_DIALOG").is_ok_and(|v| v == "script") {
            app.prefs.show_script = true;
            app.prefs.script_popped = false;
            app.script.name = crate::scriptview::EXAMPLES[0].0.to_string();
            app.script.doc.person_edit(crate::scriptview::FADE_AND_SPREAD.to_string());
            let v = app.script.doc.version;
            let _ = app.script.doc.assistant_write(&crate::scriptview::FADE_AND_SPREAD.replace("math.min(0.25, c.beats / 4)", "math.min(0.5, c.beats / 4)"), Some(v), false);
        }
        if std::env::var("ABLECRAFT_SHOT_DIALOG").is_ok_and(|v| v == "rename")
            && let Some(t) = app.song.tracks.first() {
                app.renaming = Some((Rename::Track(TrackRef::Track(0)), t.name.clone()));
            }
        // ABLECRAFT_DELAY=1 shows the Track Delay row with the first track 12.5 ms late
        if std::env::var("ABLECRAFT_DELAY").is_ok() {
            app.show_delay = true;
            if let Some(t) = app.song.tracks.first_mut() {
                t.delay_ms = 12.5;
            }
        }
        // ABLECRAFT_SPLITPAN=1 puts the second track in Split Stereo Pan Mode, for pictures
        if std::env::var("ABLECRAFT_SPLITPAN").is_ok()
            && let Some(t) = app.song.tracks.get_mut(1) {
                t.split_pan = true;
                t.pan_l = -0.5;
                t.pan_r = 0.8;
            }
        // ABLECRAFT_KITVIEW=1 (with the demo) loads the first Core Library kit on the selected
        // track and opens its device view, for pictures (=high also scrolls the pads up a bank)
        if std::env::var("ABLECRAFT_KITVIEW").is_ok()
            && let (TrackRef::Track(ti), Some(item)) = (app.sel.track(), crate::library::core_index().iter().find(|i| i.is_kit))
                && let (Ok(kit), Some(mut d)) = (crate::library::load_kit(&item.path), app.song.device("drum_kit")) {
                    kit.put_in(&mut app.song, &mut d);
                    d.show_chains = true;
                    if std::env::var("ABLECRAFT_KITVIEW").is_ok_and(|v| v == "high") {
                        d.pad_view = 52;
                    }
                    // (=fx: the C1 pad gets a Saturator of its own, its editor open)
                    if std::env::var("ABLECRAFT_KITVIEW").is_ok_and(|v| v == "fx")
                        && let Some(sat) = app.song.device("saturator") {
                            app.kit_fx_edit = Some((d.uid, sat.uid));
                            d.chains = vec![crate::model::Chain { name: "808 Long".into(), devices: vec![sat], key_lo: 36, key_hi: 36, ..Default::default() }];
                        }
                    app.song.tracks[ti].devices.retain(|x| !x.is_instrument());
                    app.song.tracks[ti].devices.insert(0, d);
                    app.show_detail = true;
                    app.detail = DetailMode::Devices;
                }
        // ABLECRAFT_SOLO=1 solos the first track, for pictures of the Solo colour
        if std::env::var("ABLECRAFT_SOLO").is_ok()
            && let Some(t) = app.song.tracks.first_mut() {
                t.solo = true;
            }
        // ABLECRAFT_LIBS=1 opens the Sound Libraries window (the free libraries list), for pictures
        if std::env::var("ABLECRAFT_LIBS").is_ok() {
            app.show_libraries = true;
        }
        if std::env::var("ABLECRAFT_CLIP").is_ok() {
            app.detail = DetailMode::Clip;
            app.prefs.detail_h = 700.0;
        }
        // ABLECRAFT_DRUMCLIP=1 (with the demo) opens the drum track's first clip folded to its
        // pads, for pictures
        if std::env::var("ABLECRAFT_DRUMCLIP").is_ok()
            && let Some(ti) = (0..app.song.tracks.len()).find(|&i| !app.drum_names(i).is_empty())
                && let Some(s) = app.song.tracks[ti].slots.iter().position(Option::is_some) {
                    app.sel.set_track(TrackRef::Track(ti));
                    app.sel.set_clip(Some(ClipSel::Slot(ti, s)));
                    app.show_detail = true;
                    app.detail = DetailMode::Clip;
                    app.prefs.detail_h = 700.0;
                    app.pr_fold = 1;
                    // (ABLECRAFT_DRUMCLIP=wide: the clip panel two columns wide)
                    if std::env::var("ABLECRAFT_DRUMCLIP").is_ok_and(|v| v == "wide") {
                        app.prefs.clip_panel_w = 2.0 * crate::clippanel::CLIP_COL_W;
                    }
                    // (ABLECRAFT_DRUMCLIP=zoom: the pad rows zoomed in, 40 px each, scrolled)
                    if std::env::var("ABLECRAFT_DRUMCLIP").is_ok_and(|v| v == "zoom") {
                        app.pr_fold_h = Some(40.0);
                        app.sel.set_editor(app.sel.clip());
                        app.pr_top = 8.0;
                    }
                }
        // ABLECRAFT_RACK=1 (with the demo) groups the selected track's instrument into a rack
        // with a second chain (a synth with a chorus), a macro mapped, for pictures
        if std::env::var("ABLECRAFT_RACK").is_ok()
            && let TrackRef::Track(ti) = app.sel.track()
                && let (Some(k), Some(mut rack)) = (app.song.tracks[ti].devices.iter().position(|d| d.is_instrument()), app.song.device("rack")) {
                    let inst = app.song.tracks[ti].devices.remove(k);
                    let mut second = vec![];
                    for kind in ["fm_synth", "chorus"] {
                        let uid = app.song.uid();
                        if let Some(d) = Device::new(uid, kind) {
                            second.push(d);
                        }
                    }
                    rack.chains = vec![
                        crate::model::Chain { name: inst.display_name(), devices: vec![inst], ..Default::default() },
                        crate::model::Chain { name: "FM Layer".into(), devices: second, vol_db: -6.0, ..Default::default() },
                    ];
                    rack.macro_maps = vec![crate::model::MacroMap { mac: 0, chain: 0, dev: 0, param: 5, lo: 0.0, hi: 1.0 }];
                    rack.set("macro1", 64.0);
                    rack.macro_vars = vec![("Bright".into(), [100.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]), ("Dark".into(), [20.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])];
                    // (ABLECRAFT_RACK=map: Macro Map mode on, macro 2 picked)
                    if std::env::var("ABLECRAFT_RACK").is_ok_and(|v| v == "map") {
                        app.macro_map = Some((rack.uid, Some(1)));
                    }
                    app.song.tracks[ti].devices.insert(k, rack);
                    app.song.fix();
                    app.show_detail = true;
                    app.detail = DetailMode::Devices;
                }
        // ABLECRAFT_SAMPLER=1 (with the demo) puts a Sampler holding a made-up sample, with a
        // part picked and a loop, first on the selected track, for pictures
        if std::env::var("ABLECRAFT_SAMPLER").is_ok()
            && let TrackRef::Track(ti) = app.sel.track() {
                // (ABLECRAFT_SAMPLER=grain: a Grain Cloud with the same made-up sample)
                let grain = std::env::var("ABLECRAFT_SAMPLER").is_ok_and(|v| v == "grain");
                if let Some(mut d) = app.song.device(if grain { "grain_cloud" } else { "sampler" }) {
                    let ch: Vec<f32> = (0..96_000).map(|i| ((i as f32 * 0.031).sin() * 0.6 + (i as f32 * 0.0071).sin() * 0.3) * (1.0 - i as f32 / 96_000.0)).collect();
                    d.sample = Some(AudioRef { path: "Pad Swell.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(48_000.0, vec![ch.clone(), ch]))) });
                    d.set("start", 12.0);
                    d.set("end", 78.0);
                    d.set("loop_mode", 1.0);
                    d.set("loop_start", 35.0);
                    d.set("loop_end", 60.0);
                    app.song.tracks[ti].devices.insert(0, d);
                    app.song.fix();
                    app.show_detail = true;
                    app.detail = DetailMode::Devices;
                }
            }
        // ABLECRAFT_GROUP=1 puts the second track into a group, for pictures
        // (ABLECRAFT_GROUP=2 groups tracks 2-4 and then puts track 4 in a group inside that one)
        if let Ok(v) = std::env::var("ABLECRAFT_GROUP") {
            if v.trim() == "2" && app.song.tracks.len() > 3 {
                if let Some(g) = app.song.group_tracks(&[1, 2, 3]) {
                    app.song.group_tracks(&[g + 3]);
                }
                app.sel.set_track(TrackRef::Track(1));
            } else if app.song.tracks.len() > 1 {
                app.sel.set_track(TrackRef::Track(1));
                app.group_selected_track();
            }
        }
        // ABLECRAFT_MODLFO=1 puts an LFO, mapped to the next device's first control, at the
        // start of the selected track's chain, for pictures
        // (a list of modulator kinds instead of 1 puts those, e.g. mod_shaper,mod_envmidi)
        if let Ok(v) = std::env::var("ABLECRAFT_MODLFO") {
            let kinds: Vec<String> = if v.trim() == "1" { vec!["mod_lfo".into()] } else { v.split(',').map(|k| k.trim().to_string()).collect() };
            if let TrackRef::Track(ti) = app.sel.track() {
                for kind in kinds.iter().rev() {
                    let uid = app.song.uid();
                    if let Some(mut lfo) = Device::new(uid, kind) {
                        let after = app.song.tracks[ti].devices.iter().find(|d| !d.is_instrument() && !crate::fx::is_modulator(&d.kind)).map(|d| d.uid);
                        lfo.mod_target = after.map(|u| (u, 0));
                        let at = app.song.tracks[ti].devices.iter().position(|d| d.is_instrument()).map(|k| k + 1).unwrap_or(0);
                        app.song.tracks[ti].devices.insert(at, lfo);
                        app.song.fix();
                    }
                }
            }
            app.show_detail = true;
            app.detail = DetailMode::Devices;
        }
        // ABLECRAFT_KEYMAP=1 turns Key Map mode on with a few keys mapped, for pictures
        if std::env::var("ABLECRAFT_KEYMAP").is_ok() && !app.song.tracks.is_empty() {
            app.key_map_mode = true;
            let u = app.song.tracks[0].uid;
            app.song.key_maps.push(KeyMapping::new("Q", MapTarget::Slot(u, 0)));
            app.song.key_maps.push(KeyMapping::new("1", MapTarget::Scene(0)));
            app.song.key_maps.push(KeyMapping::new("M", MapTarget::Activator(u)));
            app.song.key_maps.push(KeyMapping::new("V", MapTarget::Volume(u)));
            app.map_sel = Some(MapTarget::Slot(u, 1));
        }
        // ABLECRAFT_MIDIMAP=1 turns MIDI Map mode on with two controller mappings, for pictures
        if std::env::var("ABLECRAFT_MIDIMAP").is_ok() && !app.song.tracks.is_empty() {
            app.midi_map_mode = true;
            let u = app.song.tracks[0].uid;
            app.song.midi_maps.push(MidiMapping { src: MidiSource::Cc { ch: 0, num: 7 }, target: MapTarget::Volume(u), lo: None, hi: None });
            app.song.midi_maps.push(MidiMapping { src: MidiSource::Note { ch: 9, note: 36 }, target: MapTarget::Slot(u, 0), lo: None, hi: None });
        }
        // external MIDI outputs: the engine sends a track's notes to the port its MIDI To names
        if std::env::var("ABLECRAFT_NO_MIDI").is_err() && !cfg!(test) {
            let mo = crate::midi_out::MidiOut::open();
            app.midi_out_ports = mo.ports.clone();
            app.midi_out_later = mo.later;
            app.lights_tx = Some(mo.lights_tx.clone());
            let mut rt = app.engine.lock();
            rt.midi_out = Some(mo.tx);
            rt.out_ports = mo.ports;
            drop(rt);
            app.apply_clock_ports();
        }
        // ABLECRAFT_MANUAL=N opens the manual at chapter N (for pictures)
        if let Ok(v) = std::env::var("ABLECRAFT_MANUAL") {
            app.show_manual = true;
            app.manual_at = v.parse().unwrap_or(0);
        }
        // ABLECRAFT_LESSONS=1 opens Built-In Lessons and the Undo History after two changes,
        // for pictures
        if std::env::var("ABLECRAFT_LESSONS").is_ok() {
            app.show_lessons = true;
            app.lesson_at = (1, 1);
            app.song.tempo += 4.0;
            app.pending_commit = true;
            app.commit_now();
            if let Some(t) = app.song.tracks.get_mut(1) {
                t.volume_db -= 6.0;
            }
            app.pending_commit = true;
            app.commit_now();
            app.show_undo_history = true;
        }
        // ABLECRAFT_MIDIMON=1 puts a MIDI Monitor first in the selected track's chain and plays
        // the demo, for pictures
        if std::env::var("ABLECRAFT_MIDIMON").is_ok() {
            if let TrackRef::Track(ti) = app.sel.track() {
                let uid = app.song.uid();
                if let Some(m) = Device::new(uid, "midi_monitor") {
                    app.song.tracks[ti].devices.insert(0, m);
                    app.song.fix();
                }
            }
            app.show_detail = true;
            app.detail = DetailMode::Devices;
            app.engine.sync_song(&app.song);
            app.play();
        }
        // ABLECRAFT_ENVELOPE=1 (with the demo and the Clip View) shows the Envelopes tab with a
        // drawn clip volume envelope, for pictures
        if std::env::var("ABLECRAFT_ENVELOPE").is_ok() {
            app.clip_tab = 1;
            if let Some(sel) = app.sel.clip()
                && let Some(c) = app.clip_mut(sel) {
                    let l = c.length;
                    c.envelopes = vec![AutoLane {
                        target: AutoTarget::Volume,
                        points: vec![AutoPoint { beat: 0.0, value: 1.0, curve: 0.0 }, AutoPoint { beat: l * 0.5, value: 0.35, curve: 0.0 }, AutoPoint { beat: l * 0.75, value: 0.8, curve: 0.0 }, AutoPoint { beat: l, value: 1.0, curve: 0.0 }], unlinked: 0.0
                    }];
                    // (ABLECRAFT_ENVELOPE=unlinked: the envelope loops over three beats of its own)
                    if std::env::var("ABLECRAFT_ENVELOPE").is_ok_and(|v| v == "unlinked") {
                        c.envelopes[0].unlinked = 3.0;
                        c.envelopes[0].points = vec![AutoPoint { beat: 0.0, value: 1.0, curve: 0.0 }, AutoPoint { beat: 1.5, value: 0.3, curve: 0.0 }, AutoPoint { beat: 3.0, value: 1.0, curve: 0.0 }];
                    }
                }
        }
        // ABLECRAFT_MPE=1 (with the demo and the Clip View) shows the MPE tab with the first
        // note picked and a pitch, slide and pressure curve drawn on it, for pictures
        if std::env::var("ABLECRAFT_MPE").is_ok() {
            app.clip_tab = 2;
            if let Some(sel) = app.sel.clip()
                && let Some(c) = app.clip_mut(sel)
                    && let Some(n) = c.notes.first_mut() {
                        n.expr.add(0, 0.0, 0.0);
                        n.expr.add(0, 0.4, 2.0);
                        n.expr.add(0, 1.0, -1.0);
                        n.expr.add(1, 0.0, 0.3);
                        n.expr.add(1, 1.0, 0.9);
                        n.expr.add(2, 0.2, 0.8);
                        n.expr.add(2, 0.8, 0.2);
                    }
            app.sel.set_editor(app.sel.clip());
            app.sel.set_notes(vec![0]);
        }
        // ABLECRAFT_AUDIOCLIP=1 (with the demo) puts a made-up two-second audio loop, warped
        // at 100 BPM, in the first audio track's first slot and shows it, for pictures
        if std::env::var("ABLECRAFT_AUDIOCLIP").is_ok()
            && let Some(ti) = app.song.tracks.iter().position(|t| t.kind == TrackKind::Audio) {
                let sr = 44_100.0f32;
                let ch: Vec<f32> = (0..88_200)
                    .map(|i| {
                        let t = (i % 11_025) as f32 / sr;
                        let n = ((i as u32).wrapping_mul(2_654_435_761) >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
                        (n * 0.6 + (t * 90.0 * std::f32::consts::TAU).sin()) * (-t * 18.0).exp() * 0.7
                    })
                    .collect();
                let mut c = Clip::midi("Break 100 BPM", app.song.tracks[ti].color, 100.0 * 2.0 / 60.0);
                c.notes.clear();
                c.audio = Some(AudioRef { path: "Break 100 BPM.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(sr, vec![ch.clone(), ch]))) });
                c.warp = true;
                c.warp_bpm = 100.0;
                // two warp markers, the first pulled a little earlier
                let t = app.song.tempo;
                let k = crate::model::add_warp_marker(&mut c, 1.0, t);
                crate::model::add_warp_marker(&mut c, 2.5, t);
                crate::model::move_warp_marker(&mut c, k, 0.75);
                if let Some(sl) = app.song.tracks[ti].slots.get_mut(0) {
                    *sl = Some(c);
                }
                app.sel.set_track(TrackRef::Track(ti));
                app.sel.set_clip(Some(ClipSel::Slot(ti, 0)));
                app.show_detail = true;
                app.detail = DetailMode::Clip;
            }
        // ABLECRAFT_GROOVEPOOL=1 (with the demo) puts a swing groove on the selected clip and
        // opens the Groove Pool, for pictures
        if std::env::var("ABLECRAFT_GROOVEPOOL").is_ok() {
            let gi = app.add_to_groove_pool(crate::model::swing_groove("Swing 16ths 62", 0.25, 62.0));
            if let Some(sel) = app.sel.clip() {
                app.assign_groove(sel, Some(gi));
            }
            app.show_groove_pool = true;
        }
        // ABLECRAFT_EXPORT=mp3 (or aac, ogg, alac, aiff, flac, wav) opens Export Audio in that
        // format for pictures
        if let Ok(v) = std::env::var("ABLECRAFT_EXPORT") {
            app.show_export = true;
            if let Some(f) = crate::engine::ExportFormat::from_key(v.trim()) {
                app.export_opts.format = f;
            }
        }
        // ABLECRAFT_SETTINGS=4 opens Settings on that tab for pictures (4 = Theme & Colors)
        if let Some(t) = std::env::var("ABLECRAFT_SETTINGS").ok().and_then(|v| v.trim().parse::<usize>().ok()) {
            app.show_prefs = true;
            app.prefs_tab = t.min(7);
        }
        // ABLECRAFT_HELD=60,64,67 shows those notes as held on a MIDI keyboard (the piano
        // roll's lit keys and the MIDI In light), for pictures
        if let Ok(v) = std::env::var("ABLECRAFT_HELD") {
            app.midi_held = v.split(',').filter_map(|n| n.trim().parse::<u8>().ok()).filter(|n| *n < 128).map(|n| (0u8, n)).collect();
        }
        // ABLECRAFT_ADDDEV=duo_synth puts that device on the first track (selected) for pictures
        // (a path to an .sfz file: that sampled instrument, as a Multi Sampler)
        if let Ok(kind) = std::env::var("ABLECRAFT_ADDDEV") {
            let dev = if kind.ends_with(".sfz") || kind.ends_with(".sf2") { crate::sfz::load(&mut app.song, std::path::Path::new(kind.trim())).ok().map(|(d, _)| d) } else { app.song.device(kind.trim()) };
            if let Some(mut d) = dev {
                // ABLECRAFT_DEVSAMPLE=a.wav gives it that sample (granular, sampler, IR...)
                if let Ok(f) = std::env::var("ABLECRAFT_DEVSAMPLE")
                    && let Ok(data) = crate::model::load_audio(f.trim()) {
                        d.sample = Some(AudioRef { path: f.trim().into(), data: Some(data) });
                    }
                if let Some(t) = app.song.tracks.first_mut() {
                    t.devices.push(d);
                }
                app.sel.set_track(crate::model::TrackRef::Track(0));
                app.changed();
            }
        }
        // ABLECRAFT_TAKES=1 gives the second track two take lanes (copies of its clips, part of
        // the second comped in) for pictures
        if std::env::var("ABLECRAFT_TAKES").is_ok()
            && let Some(t) = app.song.tracks.get_mut(1) {
                let clips = t.arrangement.clone();
                for _ in 0..2 {
                    let k = t.new_take_lane();
                    t.takes[k].clips = clips.clone();
                }
                let bar = 4.0;
                t.comp_take(0, 0.0, 128.0 * bar);
                t.comp_take(1, 36.0, 52.0);
                app.sel.set_track(crate::model::TrackRef::Track(1));
            }
        // ABLECRAFT_MULTI=1 picks the first two tracks' first arrangement clips together (the
        // second in focus) and opens the note editor, for pictures of multi-clip editing
        if std::env::var("ABLECRAFT_MULTI").is_ok() && app.song.tracks.len() >= 2 && !app.song.tracks[0].arrangement.is_empty() && !app.song.tracks[1].arrangement.is_empty() {
            app.sel.set_multi(vec![(0, 0), (1, 0)]);
            app.sel.set_clip(Some(ClipSel::Arr(1, 0)));
            app.sel.set_track(crate::model::TrackRef::Track(1));
            app.show_detail = true;
            app.detail = DetailMode::Clip;
        }
        // ABLECRAFT_BLEND=a.wav;b.wav gives the first track's Cycle Blend those two sources, for
        // pictures (with ABLECRAFT_ADDDEV=cycle_blend)
        if let Ok(v) = std::env::var("ABLECRAFT_BLEND") {
            let zones: Vec<crate::model::Zone> = v.split(';').filter_map(|f| crate::model::load_audio(f.trim()).ok().map(|d| crate::model::Zone::whole(AudioRef { path: f.trim().into(), data: Some(d) }, 60))).collect();
            if let Some(d) = app.song.tracks.first_mut().and_then(|t| t.devices.iter_mut().find(|d| d.kind == "cycle_blend")) {
                d.zones = zones;
                app.changed();
            }
        }
        // ABLECRAFT_GRID=1 shows a pad grid's frame (as if one were set up; not saved), for
        // pictures
        if std::env::var("ABLECRAFT_GRID").is_ok() && app.prefs.grid_in.is_empty() {
            app.prefs.grid_in.push("(picture)".into());
            app.grid_track = 1;
        }
        // ABLECRAFT_INFO=1 opens the Info View for pictures
        if std::env::var("ABLECRAFT_INFO").is_ok() {
            app.prefs.show_info = true;
        }
        // ABLECRAFT_SELSLOT=t,s selects that session slot for pictures
        if let Ok(v) = std::env::var("ABLECRAFT_SELSLOT") {
            let mut it = v.split(',').filter_map(|x| x.trim().parse::<usize>().ok());
            if let (Some(t), Some(s)) = (it.next(), it.next()) {
                app.sel.set_clip(Some(ClipSel::Slot(t, s)));
                app.sel.set_track(TrackRef::Track(t));
            }
        }
        // ABLECRAFT_BOTH=1 shows the Clip View stacked above the Device View for pictures
        if std::env::var("ABLECRAFT_BOTH").is_ok() {
            app.show_detail = true;
            app.show_second = true;
            app.detail = DetailMode::Clip;
        }
        // ABLECRAFT_VIEW=arrange opens the Arrangement View for pictures
        if std::env::var("ABLECRAFT_VIEW").is_ok_and(|v| v.starts_with("arr")) {
            app.view = View::Arrange;
        }
        // ABLECRAFT_BROWSER=All opens that browser section; ABLECRAFT_OPENDEV=Room Reverb opens a device's presets
        if let Ok(v) = std::env::var("ABLECRAFT_BROWSER") {
            app.browser_cat = v.clone();
            if let Ok(d) = std::env::var("ABLECRAFT_OPENDEV") {
                app.browser_open.insert(format!("{v}/dev/{d}"));
            }
            if let Ok(s) = std::env::var("ABLECRAFT_SEL") {
                // ABLECRAFT_PREVIEW=1 also previews it (a kit or sample of the Core Library)
                if std::env::var("ABLECRAFT_PREVIEW").is_ok()
                    && let Some(it) = crate::library::core_index().iter().find(|i| i.name == s) {
                        let item = if it.is_kit { BrowserItem::Kit(it.path.clone()) } else { BrowserItem::Sample(it.path.clone()) };
                        app.preview_item(&s, &item);
                    }
                app.browser_sel = Some(s);
            }
        }
        // ABLECRAFT_LAUNCH=1 (with the demo) plays one clip and queues a second one for the next bar
        if std::env::var("ABLECRAFT_DEMO").is_ok() && std::env::var("ABLECRAFT_LAUNCH").is_ok() {
            app.engine.sync_song(&app.song);
            app.launch_clip(0, 0);
            app.engine.lock().clock = 1.0;
            app.launch_clip(1, 2);
        }
        // diagnostics for pictures: ABLECRAFT_TRACK=main selects the main track
        if let Ok(v) = std::env::var("ABLECRAFT_TRACK") {
            app.sel.set_track(if v == "main" { TrackRef::Master } else { TrackRef::Track(v.parse().unwrap_or(0)) });
            app.sel.set_clip(None);
        }
        // ABLECRAFT_ADDFX=filter_delay,bus_comp puts those effects on the selected track (for pictures)
        if let Ok(v) = std::env::var("ABLECRAFT_ADDFX")
            && let TrackRef::Track(ti) = app.sel.track() {
                // (each may carry settings: auto_filter:type=9:morph=30)
                for item in v.split(',').map(str::trim).filter(|k| !k.is_empty()) {
                    let mut parts = item.split(':');
                    let kind = parts.next().unwrap_or_default();
                    if let Some(mut d) = app.song.device(kind) {
                        for kv in parts {
                            if let Some((k, x)) = kv.split_once('=').and_then(|(k, x)| x.parse::<f32>().ok().map(|x| (k, x))) {
                                d.set(k, x);
                            }
                        }
                        if let Some(t) = app.song.tracks.get_mut(ti) {
                            t.devices.push(d);
                        }
                    }
                }
                app.engine.sync_song(&app.song);
            }
        // ABLECRAFT_SECOND=1 opens View > Second Window (the mixer in a window of its own)
        if std::env::var("ABLECRAFT_SECOND").is_ok() {
            app.second_window = true;
        }
        // ABLECRAFT_CHAINS=1 gives the first track an instrument rack of three chains with its
        // Chain Mixer open, and makes the second track's column wider (for pictures)
        if std::env::var("ABLECRAFT_CHAINS").is_ok() && app.song.tracks.len() > 1 {
            let mut rack = app.song.device("rack");
            if let Some(r) = rack.as_mut() {
                for (name, kind) in [("Keys", "epiano"), ("Pad", "subtractive_synth"), ("Bells", "fm_synth")] {
                    if let Some(d) = app.song.device(kind) {
                        r.chains.push(crate::model::Chain { name: name.into(), devices: vec![d], ..Default::default() });
                    }
                }
                r.preset = "Layers".into();
            }
            if let Some(r) = rack {
                app.song.tracks[0].devices.insert(0, r);
                app.song.tracks[0].chains_open = true;
            }
            app.song.tracks[1].col_w = 190.0;
            app.engine.sync_song(&app.song);
        }
        // ABLECRAFT_FOLD=1/2 opens the note editor folded (1 = clip pitches, 2 = scale)
        if let Ok(v) = std::env::var("ABLECRAFT_FOLD") {
            app.pr_fold = v.parse().unwrap_or(1);
            app.detail = DetailMode::Clip;
            if let Some(c) = app.sel.clip()
                && let Some(clip) = app.clip_ref(c) {
                    let mut ps: Vec<u8> = clip.notes.iter().map(|n| n.pitch).collect();
                    ps.sort_unstable();
                    ps.dedup();
                    app.pr_top = if ps.is_empty() { 78.0 } else { (ps.len() - 1) as f32 };
                }
        }
        // ABLECRAFT_PRZOOM=<factor> starts the note editor with its rows at a
        // given height (pictures: matches the reference shots of the piano roll
        // at minimum and maximum zoom, which zoom the rows only - the time
        // axis stays put, like the original's two separate zooms)
        if let Ok(v) = std::env::var("ABLECRAFT_PRZOOM") {
            let f: f32 = v.parse().unwrap_or(1.0);
            app.pr_row_h = (9.0 * f).clamp(5.0, 240.0);
            app.prefs.piano_row_h = app.pr_row_h;
            app.detail = DetailMode::Clip;
        }
        // ABLECRAFT_AUTO=<track number|main> opens that track's automation lane for pictures
        if let Ok(v) = std::env::var("ABLECRAFT_AUTO") {
            let tr = if v == "main" { TrackRef::Master } else { TrackRef::Track(v.parse().unwrap_or(0)) };
            if let Some(t) = app.song.track(tr) {
                let uid = t.uid;
                let target = t.auto.first().map(|l| l.target).unwrap_or(AutoTarget::Volume);
                app.auto_show.insert(uid);
                app.auto_sel.insert(uid, target);
            }
            app.view = View::Arrange;
        }
        // make (first start) and index the Core Library in the background
        std::thread::spawn(|| {
            crate::library::core_index();
        });
        if let Some(d) = sample_dir
            && screenshot_free(&app) {
                app.set_sample_dir(d);
            }
        if let Some(why) = no_folder {
            app.notify(&why);
        }
        // (favorites kept the older ways get their keys - #861)
        app.migrate_favorites();
        // (a Live Set named at the start opens as File > Open opens it)
        if let Some(p) = &live {
            app.open_path_now(p);
        }
        // (the script that was in the Script window, not saved, when AbleCraft closed)
        if app.screenshot.is_none() {
            app.script_load_draft(&crate::scripteditor::draft_path());
        }
        app
    }

    // -------------------------------------------------------------- edits

    pub fn changed(&mut self) {
        self.dirty = true;
        self.changes += 1;
    }

    /// What an edit command can change, to tell afterwards whether it acted (#741): the Set
    /// (each change counted), the clipboard (each copy), the history, the selection, the loop,
    /// a Rename or a question opened.
    pub(crate) fn act_mark(&self) -> ActMark {
        ActMark {
            counts: (self.changes, self.copies, self.undo.len(), self.redo.len()),
            sel: (self.sel.track(), self.sel.clip(), self.sel.multi().len(), self.sel.notes().len()),
            slot_anchor: self.sel.slot_anchor(),
            arr_sel: self.arr_sel,
            loop_brace: (self.song.loop_start, self.song.loop_len, self.song.loop_on),
            asks: (self.renaming.is_some(), self.pending.is_some()),
        }
    }

    /// After a Set was opened mid-press: what that press still changes becomes part of the
    /// opened Set (no undo step it never had), until the button comes up.
    fn hold_fresh_set(&mut self) {
        if !self.fresh_set_hold {
            return;
        }
        if self.pointer_down {
            if self.dirty {
                self.settle_edits();
                self.changed_outside_history();
            }
            self.pending_commit = false;
            self.committed = self.song.clone();
        } else {
            self.fresh_set_hold = false;
        }
    }

    /// Hands a changed Set to the engine and marks it for the next undo step.
    pub(crate) fn settle_edits(&mut self) {
        if self.layout_dirty {
            self.layout_dirty = false;
            self.dirty = true;
        }
        if !self.dirty {
            return;
        }
        self.repair_edit();
        self.keep_leaving_patches(None);
        self.engine.sync_song(&self.song);
        self.engine_synced_frame = self.frame_count;
        self.dirty = false;
        if !self.pending_commit {
            self.was_modified = self.modified;
        }
        self.pending_commit = true;
        self.modified = true;
        self.edit_gen += 1;
    }

    /// The repairs every edit gets before the engine has it (`settle_edits`), on their own: a
    /// script's commands run on its working copy of the Set get them too, with no engine and no
    /// history (src/scriptview.rs).
    pub(crate) fn repair_edit(&mut self) {
        self.keep_frozen_clips();
        self.keep_lanes_in_order();
        // (the full check of every note and point - a walk over the whole Set - before the engine
        // gets an edit that may bring values from outside: an assistant's call, an import, a
        // paste, a dropped file. The Set's own controls - knobs, keys, typed fields, which hold
        // their values to their ranges - get the quick repairs on every frame, so turning a knob
        // stays smooth in a big Set; a drag gets the full check once, when it is committed)
        // (routing named by track tags follows the tracks it named)
        if let Some(before) = self.route_snapshot.take() {
            crate::model::retag_routes(&mut self.song, &before);
        }
        self.route_snapshot = Some(crate::model::route_tags(&self.song));
        if std::mem::take(&mut self.outside_edit) {
            self.song.sanitize();
        } else {
            // (the quick repairs now; the full check once the edit is finished - a drag, a menu
            // command, a typed value, a run of mapped-control moves - at `commit_now`)
            self.song.fix();
            self.unchecked_drag = true;
        }
    }

    /// A frozen track's clips change only together with its kept original - the edits that move
    /// both in step: time and scene edits, a groove taken out of the pool. Any other change to
    /// them, by whatever command, the Clip View, a key or a menu, is put back here, once for every
    /// edit and before the engine gets the Set, with the reason said: Unfreeze restores the kept
    /// original, so the change was lost. Each command had to remember a check of its own, and many
    /// didn't (#815, #937).
    fn keep_frozen_clips(&mut self) {
        // (a whole-Set time edit moves a frozen track's render with the rest: let through, not put
        // back with a false notice - #1003)
        if std::mem::take(&mut self.time_edit_settle) || !self.song.tracks.iter().any(|t| t.frozen.is_some()) {
            return;
        }
        let key = |t: &crate::model::Track| serde_json::to_string(&(&t.slots, &t.arrangement, &t.takes)).unwrap_or_default();
        let mut said = None;
        for ti in 0..self.song.tracks.len() {
            let t = &self.song.tracks[ti];
            let Some(orig) = t.frozen.as_deref() else { continue };
            let Some(was) = self.committed.tracks.iter().find(|c| c.uid == t.uid) else { continue };
            let Some(was_orig) = was.frozen.as_deref() else { continue };
            if key(t) == key(was) || key(orig) != key(was_orig) {
                continue;
            }
            let (slots, arrangement, takes) = (was.slots.clone(), was.arrangement.clone(), was.takes.clone());
            let t = &mut self.song.tracks[ti];
            (t.slots, t.arrangement, t.takes) = (slots, arrangement, takes);
            said = self.clips_locked(ti);
        }
        if let Some(why) = said {
            self.notify(&why);
        }
    }

    /// Every Arrangement lane in start order after an edit (drawing, picking by number, next and
    /// previous clip and the engine's walk count on it): a lane an edit left out of order is sorted
    /// here, once for every edit, and the clips picked on it stay picked by their ids. Each edit
    /// sorted its own lane, and those that put a clip on the end (a split, a drop, a recording, a
    /// clip let go where nothing lay) left it out of order (#855, #934).
    pub(crate) fn keep_lanes_in_order(&mut self) {
        for t in 0..self.song.tracks.len() {
            if self.song.tracks[t].arrangement.is_sorted_by(|a, b| a.start <= b.start) {
                continue;
            }
            let lane = &self.song.tracks[t].arrangement;
            let id_of = |c: Option<ClipSel>| match c {
                Some(ClipSel::Arr(ct, k)) if ct == t => lane.get(k).map(|a| a.clip.id),
                _ => None,
            };
            let (clip, editor) = (id_of(self.sel.clip()), id_of(self.sel.editor()));
            let multi: Vec<(usize, usize, Option<u64>)> = self.sel.multi().iter().map(|&(mt, k)| (mt, k, if mt == t { lane.get(k).map(|a| a.clip.id) } else { None })).collect();
            self.song.tracks[t].sort_lane();
            let lane = &self.song.tracks[t].arrangement;
            let at = |id: u64| lane.iter().position(|a| a.clip.id == id).map(|k| ClipSel::Arr(t, k));
            if let Some(id) = clip {
                self.sel.set_clip(at(id));
            }
            if let Some(id) = editor {
                self.sel.set_editor(at(id));
            }
            if multi.iter().any(|m| m.0 == t) {
                let m = multi.into_iter().filter_map(|(mt, k, id)| match id {
                    Some(id) => lane.iter().position(|a| a.clip.id == id).map(|nk| (mt, nk)),
                    None => (mt != t).then_some((mt, k)),
                }).collect();
                self.sel.set_multi(m);
            }
        }
    }

    /// What the last kept change was ("Add Track", "Change Notes"...), for assistants.
    pub fn last_change(&self) -> Option<&str> {
        self.undo_names.last().map(String::as_str)
    }

    /// Names the step just kept (a script's whole run: "Script: ...").
    pub(crate) fn name_last_step(&mut self, name: String) {
        if let Some(n) = self.undo_names.last_mut() {
            *n = name;
        }
    }

    pub(crate) fn commit_now(&mut self) {
        // (moves Automation Arm is writing are over: their lanes go on as they were)
        if self.end_rides() {
            self.engine.sync_song(&self.song);
            self.pending_commit = true;
        }
        if self.pending_commit {
            // (the full check of every note and point, once per finished edit - a drag, a run of
            // knob turns - before it becomes an undo step; the engine gets the Set again only
            // when it repaired something)
            if std::mem::take(&mut self.unchecked_drag) && self.song.sanitize() {
                self.engine.sync_song(&self.song);
            }
            // (an edit that left the Set as it was is none, whatever made it: a control set to what
            // it already was, the lit choice clicked again. Each had to look for itself, and new
            // ones didn't: Redo went, and the next Undo did nothing - #1166, #1382, #1392)
            if self.song == self.committed {
                self.pending_commit = false;
                self.controller_pending = false;
                self.modified = self.was_modified;
                return;
            }
            // (the saved state was among the steps that could be redone: this new step lets go
            // of them, so it can't be reached again)
            if self.saved_pos.is_some_and(|p| p > self.history_pos()) {
                self.saved_pos = None;
            }
            // (every edit leaves each lane in start order: `keep_lanes_in_order` - #934; and no two
            // clips on a lane over each other: `Track::put_clip` - #935)
            #[cfg(test)]
            for t in &self.song.tracks {
                assert!(t.arrangement.is_sorted_by(|a, b| a.start <= b.start), "{}'s lane is out of start order", t.name);
                if self.drag.is_none() {
                    assert!(t.arrangement.windows(2).all(|w| w[0].start + w[0].len <= w[1].start + 1e-6), "{}'s lane has clips over each other", t.name);
                }
            }
            let prev = std::mem::replace(&mut self.committed, self.song.clone());
            self.undo_names.push(crate::model::describe_change(&prev, &self.song));
            self.undo.push(prev);
            // (Settings > File & Folder > Undo steps)
            while self.undo.len() > self.prefs.undo_limit.clamp(10, 2000) as usize {
                self.undo.remove(0);
                self.undo_names.remove(0);
                self.undo_dropped += 1;
            }
            self.redo.clear();
            self.redo_names.clear();
            self.pending_commit = false;
            self.controller_pending = false;
        }
    }

    pub fn undo(&mut self) {
        self.history_go(true, 1);
    }

    /// An edit drag going on now: a button held while a change waits to be kept (any drag that
    /// edits - a knob, a fader, an envelope point, a warp marker, a sample bracket, notes, a
    /// clip), or the app's own clip drag, or a session clip being carried. One broad rule rather
    /// than a list of kinds, so a new kind of drag can't slip through. (A button held on a
    /// scrollbar with nothing changed is no edit drag.)
    pub fn edit_drag_active(&self) -> bool {
        // (only while a button is down, so nothing stays blocked after a release the view that
        // started the drag never saw - outside the window, the view closed mid-drag)
        self.pointer_down && (self.clip_drag_active || self.change_pending())
    }

    /// The app's own drag held without a change yet (a locator, a time selection, a clip
    /// pressed but not moved): it holds places in the Set.
    pub fn idle_drag_held(&self) -> bool {
        self.pointer_down && self.drag.is_some()
    }

    /// Stops egui's drags and a carried clip now (asked when a Set is opened mid-press), so
    /// nothing drawn later this frame drops a clip by numbers from the Set before.
    pub fn apply_stop_drag(&mut self, ctx: &egui::Context) {
        if self.stop_drag {
            self.stop_drag = false;
            ctx.stop_dragging();
            egui::DragAndDrop::clear_payload(ctx);
            self.clip_drag_active = false;
        }
    }

    /// The Set changed without an undo step (recovered work, the Tempo Follower, a tempo from
    /// the network, a press still going on as a Set opened): it differs from its file, and no
    /// place in the history is the state saved any more.
    pub fn changed_outside_history(&mut self) {
        self.modified = true;
        self.was_modified = true;
        self.saved_pos = None;
    }

    /// Hands the Set to the engine now: an edit being made is settled (fixed up) first; a column
    /// width being dragged is view-only and stays as it is.
    pub fn sync_engine_now(&mut self) {
        if self.dirty {
            self.settle_edits();
        } else {
            self.engine.sync_song(&self.song);
            self.engine_synced_frame = self.frame_count;
        }
    }

    /// A tempo set from outside (the network session, the Tempo Follower): it goes into the
    /// steps of the history that had the tempo it replaces, so no undo or redo brings an older
    /// tempo back (and sends it to the whole network session).
    /// True when it changed the tempo.
    pub fn tempo_outside_history(&mut self, t: f64) -> bool {
        // (the tempo it already has - a repeat, or one clamped to the same value: nothing
        // changed, no unsaved mark, no assistant woken)
        if (t - self.song.tempo).abs() < 1e-9 {
            return false;
        }
        // (only the steps with the tempo it replaces: a step of the person's own that changed
        // the tempo - 120 to 140 - still undoes to 120)
        let old = self.song.tempo;
        let same = |x: f64| (x - old).abs() < 1e-9;
        for s in self.undo.iter_mut().chain(self.redo.iter_mut()).chain(std::iter::once(&mut self.committed)) {
            if same(s.tempo) {
                s.tempo = t;
            }
        }
        self.song.tempo = t;
        self.changed_outside_history();
        // (assistants waiting for changes hear of it)
        self.edit_gen += 1;
        self.outside_tempos += 1;
        true
    }

    /// The edits made here so far (`edit_gen` without the tempos that came from outside): what
    /// something that waits - a Set being opened, the Rename dialog, a running script - compares
    /// to see whether the Set was edited meanwhile. (A followed tempo that moved by a tenth of a
    /// BPM refused the Set being opened - #1277.)
    pub fn own_edits(&self) -> u64 {
        self.edit_gen.wrapping_sub(self.outside_tempos)
    }

    /// Keeping the change in progress would let go of the earliest step kept (the undo limit
    /// is reached): that row can't be gone back to.
    pub fn pending_lets_go_earliest(&self) -> bool {
        self.change_pending() && self.undo.len() >= self.prefs.undo_limit.clamp(10, 2000) as usize
    }

    /// The history's door, for the person or an assistant: during an edit drag nothing moves
    /// (false) - Undo, Redo and Save wait until the mouse is released, so no drag is cut, split
    /// or saved half-way. Otherwise a change not yet kept becomes its step first. Every path
    /// through the history (Undo, Redo, the History panel, the Undo History window, assistants)
    /// comes here first, so each sees the same steps and none throws a change away.
    fn settle_pending_as(&mut self, person: bool) -> bool {
        if self.edit_drag_active() {
            return false;
        }
        // a drag that has changed nothing yet: the person's own undo lets it go (it would point
        // into the Set before); an assistant waits for the person
        if self.drag.is_some() {
            if !person && self.idle_drag_held() {
                return false;
            }
            self.drag = None;
            self.stop_drag = true;
        }
        self.settle_edits();
        self.commit_now();
        true
    }

    /// Where in the history the Set is: steps let go plus steps kept.
    pub(crate) fn history_pos(&self) -> usize {
        self.undo_dropped + self.undo.len()
    }

    /// A change not yet kept as a step (it will be, before any move through the history).
    pub fn change_pending(&self) -> bool {
        self.dirty || self.pending_commit || self.layout_dirty
    }

    /// The person holds a drag (one that has changed something, or the app's own drag that
    /// hasn't yet): assistants' edits, undos and saves wait (Busy) - one gate for all of them.
    pub fn person_busy(&self) -> bool {
        self.idle_drag_held() || self.edit_drag_active()
    }

    /// Goes `k` steps back (or forward, `back` false) and says what happened. The Sets are
    /// moved between the two lists and only the one arrived at is copied and handed to the
    /// engine (stepping one at a time copied the whole Set every step). An edit not yet kept
    /// is kept first (going forward that clears what could be redone, as any new edit does);
    /// while a drag is still going nothing moves.
    pub fn history_go(&mut self, back: bool, k: usize) -> HistoryMove {
        self.history_go_as(back, k, true)
    }

    /// As `history_go`, for an assistant: it waits (Busy) while the person drags an edit.
    pub fn history_go_assistant(&mut self, back: bool, k: usize) -> HistoryMove {
        self.history_go_as(back, k, false)
    }

    fn history_go_as(&mut self, back: bool, k: usize, person: bool) -> HistoryMove {
        let word = if back { "Undo" } else { "Redo" };
        let could_redo = !self.redo.is_empty();
        if !self.settle_pending_as(person) {
            self.status = format!("{word} waits until you release the mouse (a change is in progress)");
            return HistoryMove::Busy;
        }
        if !back && could_redo && self.redo.is_empty() {
            // (the change just kept started a new branch: the steps that could be redone went)
            self.status = "Nothing to redo: the change just made let go of the steps that could be redone".into();
            return HistoryMove::Nothing;
        }
        let there = if back { self.undo.len() } else { self.redo.len() }.saturating_sub(k);
        self.keep_leaving_patches(Some((back, there)));
        let mut moved = 0;
        for _ in 0..k {
            let (from, to, names_from, names_to) = if back { (&mut self.undo, &mut self.redo, &mut self.undo_names, &mut self.redo_names) } else { (&mut self.redo, &mut self.undo, &mut self.redo_names, &mut self.undo_names) };
            let Some(s) = from.pop() else { break };
            let cur = std::mem::replace(&mut self.song, s);
            self.route_snapshot = None;
            to.push(cur);
            let name = names_from.pop().unwrap_or_else(|| "Change".into());
            names_to.push(name);
            moved += 1;
        }
        if moved == 0 {
            self.status = format!("Nothing to {}", word.to_lowercase());
            return HistoryMove::Nothing;
        }
        self.committed = self.song.clone();
        self.after_history();
        self.status = if moved == 1 { word.to_string() } else { format!("{word} {moved} steps") };
        HistoryMove::Moved(moved)
    }

    /// Whether the History panel is on (its switch on, and not hidden with the bottom panel).
    pub fn history_on(&self) -> bool {
        self.prefs.show_history && !self.history_hidden
    }

    /// Whether the Info View is on (its switch on, and not hidden with the bottom panel).
    pub fn info_on(&self) -> bool {
        self.prefs.show_info && !self.info_hidden
    }

    /// What the bottom area shows of the side panels, `area_w` wide with `views_min` kept for
    /// the Clip and Device views: the Info View first, the History panel beside it if there is
    /// room left. The one place this is decided - drawing and the buttons both ask it.
    pub fn side_layout(area_w: f32, views_min: f32, info: bool, history: bool) -> (bool, bool) {
        Self::side_layout_ordered(area_w, views_min, info, history, false)
    }

    /// As `side_layout`, with History first when `history_first` (it was asked for where both
    /// don't fit; the Info View then takes what room is left).
    pub fn side_layout_ordered(area_w: f32, views_min: f32, info: bool, history: bool, history_first: bool) -> (bool, bool) {
        let (iw, hw) = (INFO_W + 12.0, HISTORY_W + 12.0);
        if history_first {
            let show_hist = history && area_w - hw >= views_min;
            let show_info = info && area_w - iw - if show_hist { hw } else { 0.0 } >= views_min;
            (show_info, show_hist)
        } else {
            let show_info = info && area_w - iw >= views_min;
            let show_hist = history && area_w - hw - if show_info { iw } else { 0.0 } >= views_min;
            (show_info, show_hist)
        }
    }

    /// Switches the Info View or the History panel on or off (the switch saved at once; on, the
    /// bottom area says if it has no room for it, measured when it draws).
    pub fn set_info_view(&mut self, on: bool) {
        self.prefs.show_info = on;
        if on {
            // (asked for now - Settings, its key, the button: it comes first again)
            self.history_first = false;
            self.info_hidden = false;
            self.panel_request = Some(0);
        }
        self.prefs_dirty = true;
    }
    pub fn set_history_panel(&mut self, on: bool) {
        self.prefs.show_history = on;
        if !on {
            self.history_first = false;
        }
        if on {
            self.history_hidden = false;
            self.panel_request = Some(1);
        }
        self.prefs_dirty = true;
    }

    /// Shows or hides the History panel (the button, View > History Panel, its keys). Switched
    /// on but without room: if it fits where the Info View is, the Info View steps aside for it;
    /// if it doesn't fit even alone, it switches off - each with a message that says so.
    pub fn toggle_history_panel(&mut self) {
        // (on but not showing: the bottom area is open and measured this frame, so its room is
        // current - with the Info View gone, would History fit?)
        if self.history_on() && !self.history_shown {
            let (_, alone) = Self::side_layout(self.side_room.0, self.side_room.1, false, true);
            if self.info_shown && alone {
                // (the Info View's switch stays on: it is back when the window is wide enough)
                self.history_first = true;
                self.status = "History panel shown in the Info View's place (the window is too narrow for both; the Info View is back when there is room)".into();
            } else {
                self.set_history_panel(false);
                self.status = "History panel off: the window is too narrow for it beside the Clip and Device views".into();
            }
        } else {
            let on = !self.history_on();
            self.set_history_panel(on);
            if !on {
                self.history_first = false;
            }
        }
    }

    /// Shows or hides the Info View. It comes first in the bottom area, so switched on but not
    /// showing means it doesn't fit even alone: then it switches off, saying so.
    pub fn toggle_info_view(&mut self) {
        // (History took its place: it fits alone - it comes first again, History after it)
        let (alone, _) = Self::side_layout(self.side_room.0, self.side_room.1, true, false);
        if self.info_on() && !self.info_shown && self.history_first && alone {
            self.history_first = false;
            self.status = "Info View shown in the History panel's place (the window is too narrow for both)".into();
        } else if self.info_on() && !self.info_shown {
            self.set_info_view(false);
            self.status = "Info View off: the window is too narrow for it beside the Clip and Device views".into();
        } else {
            let on = !self.info_on();
            self.set_info_view(on);
            // (asked for now: it comes first again)
            if on {
                self.history_first = false;
            }
        }
    }

    pub fn redo(&mut self) {
        self.history_go(false, 1);
    }

    fn after_history(&mut self) {
        self.edit_gen += 1;
        self.song.fix();
        self.end_device_modes();
        // (another version of the Set: the selection follows its clips and tracks by their ids,
        // which the undo steps keep - the clip, not the number it had; src/selkeep.rs)
        self.keep_selection();
        self.validate_selection();
        self.engine.sync_song(&self.song);
        self.engine_synced_frame = self.frame_count;
        // (back at the state last saved: not modified)
        self.modified = self.saved_pos != Some(self.history_pos());
    }

    pub fn validate_selection(&mut self) {
        let n = self.song.tracks.len();
        match self.sel.track() {
            TrackRef::Track(i) if i >= n => self.sel.set_track(if n > 0 { TrackRef::Track(n - 1) } else { TrackRef::Master }),
            TrackRef::Return(i) if i >= self.song.returns.len() => self.sel.set_track(TrackRef::Master),
            _ => {}
        }
        // (a slot that is still there stays selected though empty - a cut clip's place to paste
        // back into; an Arrangement clip that is gone doesn't)
        if let Some(c) = self.sel.clip() {
            let there = match c {
                ClipSel::Slot(t, s) => self.song.tracks.get(t).is_some_and(|tr| s < tr.slots.len()),
                ClipSel::Arr(..) => self.clip_ref(c).is_some(),
            };
            if !there {
                self.sel.set_clip(None);
            }
        }
        // picked notes past the end of the selected clip's notes go (the setters only when
        // something changes: a setter means "chosen")
        let n = self.sel.clip().and_then(|c| self.clip_ref(c)).map_or(0, |c| c.notes.len());
        if self.sel.notes().iter().any(|&i| i >= n) {
            self.sel.notes_mut().retain(|&i| i < n);
        }
    }

    pub fn clip_ref(&self, c: ClipSel) -> Option<&Clip> {
        match c {
            ClipSel::Slot(t, s) => self.song.tracks.get(t)?.slots.get(s)?.as_ref(),
            ClipSel::Arr(t, i) => self.song.tracks.get(t)?.arrangement.get(i).map(|a| &a.clip),
        }
    }

    pub fn clip_mut(&mut self, c: ClipSel) -> Option<&mut Clip> {
        match c {
            ClipSel::Slot(t, s) => self.song.tracks.get_mut(t)?.slots.get_mut(s)?.as_mut(),
            ClipSel::Arr(t, i) => self.song.tracks.get_mut(t)?.arrangement.get_mut(i).map(|a| &mut a.clip),
        }
    }

    // -------------------------------------------------------------- transport

    pub fn toggle_play(&mut self) {
        // (the engine's own state, not the screen's copy a frame old - #856)
        let playing = self.engine.lock().playing;
        if playing {
            self.stop();
        } else {
            self.play();
        }
    }

    pub fn play(&mut self) {
        let mut rt = self.engine.lock();
        rt.beat = self.start_marker;
        rt.metronome = self.metronome;
        rt.play();
    }

    /// Makes sure the transport is stopped: a running one stops, back at the insert marker; a
    /// stopped one stays where it is. Decided on the engine's own state, under its lock - the
    /// screen's copy (`rv.playing`) is a frame old, and a stop decided on it sent a stopped
    /// playhead home (#804, #805, #856).
    pub fn stop(&mut self) {
        // (looked at in a line of its own: the engine is let go before it is stopped)
        let playing = self.engine.lock().playing;
        if playing {
            self.end_playing();
        }
    }

    /// The transport stopped, back at the insert marker, and the recording pass with it: the
    /// notes of keys still down are recorded up to here (#1263).
    fn end_playing(&mut self) {
        self.record_held_notes();
        self.end_rec_pass();
        let mut rt = self.engine.lock();
        // (kept for Continue Playback; a Stop while stopped goes home, and forgets it)
        self.stopped_at = rt.playing.then_some((rt.beat.max(0.0), self.start_marker));
        rt.stop();
        rt.beat = self.start_marker;
    }

    /// Nothing of a recording pass is left: the next one on a track with take lanes starts a
    /// new take.
    fn end_rec_pass(&mut self) {
        self.rec_notes.clear();
        self.take_pass.clear();
        self.rec_pass.clear();
    }

    /// Whether something is being recorded that isn't in the Set yet: an audio take, a slot's
    /// take, notes of keys still down.
    pub(crate) fn recording_now(&self) -> bool {
        let rt = self.engine.lock();
        !rt.slot_rec.is_empty() || !rt.takes.is_empty() || !rt.old_rate_takes.is_empty() || (self.record && rt.playing && !self.rec_notes.is_empty())
    }

    /// Whatever is being recorded ends here and goes into the Set: before the Set is replaced,
    /// AbleCraft closes or the audio engine goes off - the take was lost, or landed in the next
    /// Set, and nothing asked to save it (#1261, #1264, #1265). Nothing happens while nothing is
    /// recorded.
    pub(crate) fn finish_recording(&mut self) {
        if !self.recording_now() {
            return;
        }
        self.stop();
        self.place_waiting_takes();
        let slots: Vec<u64> = self.engine.lock().slot_rec.keys().copied().collect();
        for uid in slots {
            self.finish_slot_take(uid);
        }
        self.engine.lock().rec_on = false;
        self.was_rec = false;
        self.place_running_takes();
        // (a step of its own at once: the Set counts as unsaved from here, not a frame later)
        if self.change_pending() {
            self.settle_edits();
            self.commit_now();
        }
    }

    /// The Stop button (and a control mapped or a surface's key for it): stops, and pressed
    /// again with the transport stopped sends the playhead home - the one place that does.
    pub fn stop_pressed(&mut self) {
        let playing = self.engine.lock().playing;
        if !playing {
            self.start_marker = 0.0;
        }
        self.end_playing();
    }

    /// Plays from the insert marker, stopping first if it runs (Play clicked or mapped, Play
    /// From Insert Marker): never a stop of a stopped transport, which went home (#856).
    pub fn play_from_marker(&mut self) {
        self.stop();
        self.play();
    }

    pub fn set_position(&mut self, beat: f64) {
        let b = beat.max(0.0);
        self.start_marker = b;
        self.stopped_at = None;
        if !self.on_script_copy {
            self.engine.lock().locate(b);
        }
    }

    /// The insert marker moved on by an edit or a selection, not by the person going there: the song,
    /// playing somewhere else, plays on - it jumped to the marker (#1557).
    pub fn move_insert_marker(&mut self, beat: f64) {
        if self.engine.lock().playing {
            self.start_marker = beat.max(0.0);
        } else {
            self.set_position(beat);
        }
    }

    /// Which bottom views show: (Clip View, Device View). With `show_second` both do, the Clip
    /// View on top.
    pub fn bottom_views(&self) -> (bool, bool) {
        if !self.show_detail {
            return (false, false);
        }
        if self.show_second {
            return (true, true);
        }
        (self.detail == DetailMode::Clip, self.detail == DetailMode::Devices)
    }

    /// Makes sure a bottom view is showing (keeping the other one if it was up too).
    pub fn show_bottom(&mut self, mode: DetailMode) {
        let (clip, devs) = self.bottom_views();
        let shown = if mode == DetailMode::Clip { clip } else { devs };
        if !shown {
            self.toggle_bottom_view(mode);
        }
    }

    /// The bottom-right arrow for one view: shows it, or hides it when it is already up
    /// (the other view stays if it was shown too).
    pub fn toggle_bottom_view(&mut self, mode: DetailMode) {
        let (clip, devs) = self.bottom_views();
        let (shown, other) = if mode == DetailMode::Clip { (clip, devs) } else { (devs, clip) };
        if shown {
            if other {
                // keep only the other one
                self.show_second = false;
                self.detail = if mode == DetailMode::Clip { DetailMode::Devices } else { DetailMode::Clip };
            } else {
                self.show_detail = false;
            }
        } else if other {
            // both, stacked (the Clip View always on top)
            self.show_second = true;
            self.detail = DetailMode::Clip;
            self.show_detail = true;
        } else {
            self.show_detail = true;
            self.show_second = false;
            self.detail = mode;
        }
    }

    /// The browser on the left, when shown. Returns its rectangle for the divider.
    fn browser_panel(&mut self, ui: &mut egui::Ui) -> Option<Rect> {
        if !self.show_browser {
            return None;
        }
        // (no separator line drawn in the gap between panels - the person's note, round 107: the
        // padding is the edge)
        let r = egui::Panel::left("browser")
            .show_separator_line(false)
            .exact_size(self.prefs.browser_w)
            .frame(egui::Frame::new().fill(PANEL()).inner_margin(Margin { left: 10, right: 4, top: 8, bottom: 4 }))
            .show(ui, |ui| self.browser(ui));
        Some(r.response.rect)
    }

    pub fn screenshot_mode(&self) -> bool {
        self.screenshot.is_some()
    }

    /// True while any modal or floating dialog window is open.
    pub fn any_dialog_open(&self) -> bool {
        self.show_about || self.show_prefs || self.show_export || self.show_shortcuts
            || self.show_files || self.show_undo_history || self.show_lessons || self.show_manual
            || self.pending.is_some() || self.recover.is_some() || self.renaming.is_some()
    }

    /// What Undo would do now: a step kept, or a change not yet kept (it is kept, then undone).
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.change_pending()
    }

    /// What Redo would do now (a change not yet kept lets go of the steps that could be redone).
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty() && !self.change_pending()
    }

    pub fn undo_steps(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// The names of the steps that can be undone (oldest first) and redone (next first).
    pub fn undo_history(&self) -> (Vec<String>, Vec<String>) {
        (self.undo_names.clone(), self.redo_names.iter().rev().cloned().collect())
    }

    /// Lets go of notes whose key-up can no longer arrive: the computer keyboard's notes when
    /// the window loses focus (the key-up goes to the other window), and a piano-roll key that
    /// was pressed when its editor went away (switching views mid-press) or the mouse button
    /// came up outside the window. Each sounded on before.
    pub(crate) fn release_stuck_notes(&mut self, ctx: &egui::Context) {
        let (focused, down) = ctx.input(|i| (i.focused, i.pointer.primary_down()));
        // (not while a plug-in's window is in front: its keys are read from the system then)
        if !focused && !self.held_keys.is_empty() && !self.plugin_keys_on(ctx) {
            for (_, p) in std::mem::take(&mut self.held_keys) {
                self.live_note(p, false, 0);
            }
        }
        if (!down || !focused)
            && let Some((uid, p)) = self.pr_key.take() {
                self.engine.lock().live.push(crate::engine::LiveEv { track: uid, on: false, pitch: p, vel: 0, id: 0 });
            }
        // (a note heard from the note editor: one pressed until the mouse is let go, others for a
        // quarter second. It was ended only while a note editor was drawn - #1150)
        let now = ctx.input(|i| i.time);
        let let_go = self.pr_audition_held && !(down && focused);
        if let Some((uid, p, t0)) = self.pr_audition
            && (let_go || (!self.pr_audition_held && now - t0 > 0.25)) {
                self.pr_audition = None;
                self.engine.lock().live.push(crate::engine::LiveEv { track: uid, on: false, pitch: p, vel: 0, id: 0 });
            }
        self.pr_audition_held &= !let_go;
    }

    /// Whether the computer MIDI keyboard is read from the system: a plug-in's window of
    /// AbleCraft's is in front (its window takes the keys), with the computer keyboard on and no
    /// file dialog open.
    fn plugin_keys_on(&self, ctx: &egui::Context) -> bool {
        self.keys_on && !self.plug_editors.is_empty() && !ctx.input(|i| i.focused) && !self.dialogs.is_open() && crate::plugkeys::own_other_window_in_front()
    }

    /// The computer MIDI keyboard while a plug-in's own window is in front (editing its sound):
    /// the note keys are read from the system each frame and played on the selected track, as
    /// when AbleCraft's window has the keys; let go when AbleCraft can no longer tell.
    pub(crate) fn plugin_window_keys(&mut self, ctx: &egui::Context) {
        if !self.plugin_keys_on(ctx) {
            return;
        }
        let shortcut = crate::plugkeys::shortcut_held();
        for (key, off) in NOTE_KEYS {
            let down = crate::plugkeys::key_down(key);
            let held = self.held_keys.contains_key(&key);
            match crate::plugkeys::note_key(&mut self.plug_shortcut_keys, key, down, held, shortcut) {
                Some(true) => {
                    let p = ((self.octave + 2) * 12 + off as i32).clamp(0, 127) as u8;
                    self.held_keys.insert(key, p);
                    self.live_note(p, true, self.velocity);
                }
                Some(false) => {
                    if let Some(p) = self.held_keys.remove(&key) {
                        self.live_note(p, false, 0);
                    }
                }
                None => {}
            }
        }
        // (no key events reach AbleCraft meanwhile: it looks again shortly)
        ctx.request_repaint_after(std::time::Duration::from_millis(10));
    }

    /// The pitches being played live right now (MIDI keyboards and the computer keyboard).
    pub fn played_pitches(&self) -> std::collections::BTreeSet<u8> {
        self.midi_held.iter().map(|&(_, n)| n).chain(self.held_keys.values().copied()).collect()
    }

    /// True for a moment after a tap on Tap Tempo, so the button flashes.
    pub fn tap_flash(&self, now: f64) -> bool {
        self.tap_times.last().map(|t| now - t < 0.12).unwrap_or(false)
    }

    /// A clock in seconds that runs while the transport is stopped (for Capture MIDI timing: in
    /// beats, a tempo change moved every stamp made after it - #1272).
    pub fn idle_secs(&self) -> f64 {
        #[cfg(test)]
        if let Some(t) = TEST_IDLE_SECS.with(|t| t.get()) {
            return t;
        }
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
    }

    /// Moments of playing (the song's beat then, None while stopped; the steady clock in seconds) in
    /// beats, each measured from the one before: along with the song by the beats it went on - at
    /// whatever tempo it played; by the Set's own, notes played with a tempo lane came out at
    /// another spacing (#1470) - round its loop too. Where the song jumped or stopped between them,
    /// by the clock, at the tempo it had there.
    fn capture_beats(&self, moments: impl Iterator<Item = (Option<f64>, f64)>) -> Vec<f64> {
        let song = &self.song;
        let mut out: Vec<f64> = vec![];
        let mut last: Option<(Option<f64>, f64)> = None;
        for (beat, secs) in moments {
            let at = match (last, out.last()) {
                (Some((was, then)), Some(at)) => {
                    let secs = (secs - then).max(0.0);
                    at + match was {
                        None => secs * song.tempo / 60.0,
                        Some(from) => {
                            let by_clock = crate::model::beat_after(song, from, secs) - from;
                            let mut on = beat.map_or(f64::NAN, |b| b - from);
                            if song.loop_on && song.loop_len > 0.0 {
                                on += ((by_clock - on) / song.loop_len).round().max(0.0) * song.loop_len;
                            }
                            let could = |bpm: f64| secs * bpm / 60.0;
                            if on >= could(*crate::model::TEMPO.start()) - 0.05 && on <= could(*crate::model::TEMPO.end()) + 0.05 { on.max(0.0) } else { by_clock }
                        }
                    }
                }
                _ => secs * song.tempo / 60.0,
            };
            out.push(at);
            last = Some((beat, secs));
        }
        out
    }

    /// Capture MIDI: turns what was just played on the keyboard into a clip, even though
    /// recording was off. The last phrase (notes after the last gap of 2+ bars) is kept.
    pub fn capture_midi(&mut self) {
        let bar = self.song.bar_len();
        let buf = std::mem::take(&mut self.capture_buf);
        // (times on the steady clock, made beats here; each note's place in the song kept beside
        // it)
        let playing_at = {
            let rt = self.engine.lock();
            rt.playing.then_some(rt.heard().beat)
        };
        let mut beats = self.capture_beats(buf.iter().map(|e| (e.0, e.4)).chain([(playing_at, self.idle_secs())]));
        let now = beats.pop().unwrap_or(0.0);
        let mut notes: Vec<(Note, Option<f64>)> = vec![];
        // (the notes down, by their own ids: by pitch, one pitch held on two channels or keyboards was
        // one note, its first lost and its second's length wrong - #1713, as #676 in recording)
        type Down = (f64, Option<f64>, u8);
        let mut open: Vec<(u32, u8, Down)> = vec![];
        for ((t, p, on, v, _, id), s) in buf.iter().zip(beats) {
            let held = open.iter().position(|o| if *id != 0 { o.0 == *id } else { o.1 == *p });
            if *on {
                if let Some(k) = held {
                    open.remove(k);
                }
                open.push((*id, *p, (s, *t, *v)));
            } else if let Some(k) = held {
                let (_, _, (s0, t0, v0)) = open.remove(k);
                notes.push((Note { pitch: *p, start: s0, len: (s - s0).max(0.05), vel: v0, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }, t0));
            }
        }
        // (keys still held end here: a phrase ending on a held chord lost it - #1151)
        for (_, p, (s0, t0, v0)) in open {
            notes.push((Note { pitch: p, start: s0, len: (now - s0).max(0.05), vel: v0, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }, t0));
        }
        notes.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
        // keep the last phrase
        let mut cut = 0;
        // (the pause is from where the last of the notes before ends: from the end of the one begun
        // just before, a short note over a held one cut the held one off - #1556)
        let mut over = f64::NEG_INFINITY;
        for (i, (n, _)) in notes.iter().enumerate() {
            if i > 0 && n.start - over > bar * 2.0 {
                cut = i;
            }
            over = over.max(n.start + n.len);
        }
        let phrase = notes.split_off(cut);
        let Some(&(ref first, place)) = phrase.first() else {
            self.status = "Capture MIDI: play something on the computer keyboard first.".into();
            self.capture_buf = buf;
            return;
        };
        // the phrase where its first note was in its bar (on the song's bars when played along),
        // every note after it by the steady clock
        // (played along, on the bar of the song it began in, as long as bars are there - #1377)
        let place = place.unwrap_or(first.start);
        let (t0, bar) = if phrase[0].1.is_some() { let (_, start, len) = self.song.bar_info(place); (start, len) } else { ((place / bar).floor() * bar, bar) };
        let shift = place - first.start;
        let notes: Vec<Note> = phrase.into_iter().map(|(n, _)| Note { start: n.start + shift, ..n }).collect();
        let end = notes.iter().map(|n| n.start + n.len).fold(0.0, f64::max);
        let len = (((end - t0) / bar).ceil().max(1.0)) * bar;
        let ti = match self.sel.track() {
            TrackRef::Track(i) if self.song.tracks[i].kind == TrackKind::Midi => i,
            _ => match (0..self.song.tracks.len()).find(|&i| self.song.tracks[i].kind == TrackKind::Midi && self.no_clips_here(i).is_none()) {
                Some(i) => i,
                None => self.insert_track(TrackKind::Midi),
            },
        };
        if self.refuse_new_clip(ti) {
            // (the notes stay, to be captured again after Unfreeze)
            self.capture_buf = buf;
            return;
        }
        let color = self.song.tracks[ti].color;
        let mut clip = Clip::midi("Captured", color, len);
        clip.notes = notes.into_iter().map(|n| Note { start: n.start - t0, ..n }).collect();
        let slot = match self.song.tracks[ti].slots.iter().position(|s| s.is_none()) {
            Some(s) => s,
            None => self.append_scene(),
        };
        let n = clip.notes.len();
        self.song.tracks[ti].slots[slot] = Some(clip);
        self.sel.set_clip(Some(ClipSel::Slot(ti, slot)));
        self.sel.set_track(TrackRef::Track(ti));
        self.status = format!("Captured {n} notes into a new clip on {}", self.song.tracks[ti].name);
        self.changed();
    }

    /// Session Record: records a new clip into the selected MIDI track's first empty slot.
    pub fn session_record(&mut self) {
        let ti = match self.sel.track() {
            TrackRef::Track(i) if self.song.tracks[i].kind == TrackKind::Midi => i,
            _ => {
                self.status = "Select a MIDI track to record a session clip.".into();
                return;
            }
        };
        if self.refuse_new_clip(ti) {
            return;
        }
        let slot = match self.sel.clip() {
            Some(ClipSel::Slot(t, s)) if t == ti && self.song.tracks[ti].slots[s].is_none() => s,
            _ => match self.song.tracks[ti].slots.iter().position(|s| s.is_none()) {
                Some(s) => s,
                None => self.append_scene(),
            },
        };
        let bar = self.song.bar_len();
        let color = self.song.tracks[ti].color;
        let len = bar * self.prefs.default_clip_bars.max(0.0625);
        self.song.tracks[ti].arm = true;
        self.song.tracks[ti].slots[slot] = Some(Clip::midi("Recording", color, len));
        self.changed();
        self.engine.sync_song(&self.song);
        // (the launch starts a stopped transport, in step with the other copies under Network Sync; started
        // once more from what the screen showed, the song was put back to the marker without them - #1820)
        {
            let uid = self.song.tracks[ti].uid;
            let mut rt = self.engine.lock();
            if !rt.playing {
                (rt.beat, rt.metronome) = (self.start_marker, self.metronome);
            }
            rt.launch(uid, slot);
            rt.play();
        }
        self.record = true;
        self.sel.set_clip(Some(ClipSel::Slot(ti, slot)));
    }

    pub fn launch_clip(&mut self, t: usize, s: usize) {
        if let Some(uid) = self.song.tracks.get(t).map(|t| t.uid) {
            self.engine.lock().launch(uid, s);
        }
    }

    pub fn launch_clip_held(&mut self, t: usize, s: usize) {
        if let Some(uid) = self.song.tracks.get(t).map(|t| t.uid) {
            // (nothing launched - a deactivated clip - is nothing to let go of: that stopped the
            // clip playing there - #1585)
            if self.engine.lock().launch_held(uid, s) {
                self.clip_hold = Some(uid);
            }
        }
    }

    fn finish_clip_hold(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.pointer.primary_down())
            && let Some(uid) = self.clip_hold.take() {
                self.engine.lock().stop_held(uid);
            }
    }

    /// Starts playback a few bars early with the click on (count-in), recording from the marker.
    pub fn play_with_count_in(&mut self) {
        let start = self.start_marker;
        // (whole bars of the song before the marker, each as long as it is there, so the click's
        // first beats fall on them - #1376)
        let (bar, bar_start, _) = self.song.bar_info(start);
        let from = self.song.bar_beat((bar - self.prefs.count_in_bars as i64) as f64) + (start - bar_start);
        let mut rt = self.engine.lock();
        rt.beat = from;
        rt.count_in_end = Some(start);
        rt.metronome = self.metronome;
        rt.play();
    }

    /// Label on the key & scale chip.
    pub fn song_key_label(&self) -> String {
        NOTE_NAMES[(self.song.key % 12) as usize].to_string()
    }

    /// Moves selected (or all) notes of the selected MIDI clip onto the song's scale.
    pub fn snap_notes_to_scale(&mut self) {
        if self.clip_out_of_sight() {
            return;
        }
        let sel = self.sel.notes().clone();
        let Some(c) = self.sel.clip() else { return };
        // (the key and scale only: not a copy of the whole Set - #66)
        let ks = self.song.key_scale();
        let Some(clip) = self.clip_mut(c) else { return };
        if clip.is_audio() {
            self.notify("That is an audio clip");
            return;
        }
        let to: Vec<usize> = if sel.is_empty() { (0..clip.notes.len()).collect() } else { sel.clone() };
        let (n, gone) = crate::clippanel::fit_to_scale(&mut clip.notes, &to, &ks);
        self.sel.notes_mut().retain(|i| !gone.contains(i));
        self.sel.notes_mut().iter_mut().for_each(|i| *i -= gone.iter().filter(|g| **g < *i).count());
        // (an undo step and the unsaved mark only when a note moved)
        if n > 0 {
            self.changed();
        }
        let went = crate::clippanel::gone_text(gone.len()).map_or_else(String::new, |t| format!("; {t}"));
        self.notify(&format!("Moved {n} notes onto {} (scale: {}){went}", self.song_key_label(), self.song.scale_name()));
    }

    /// A new scene holding the clips that are playing now.
    pub fn capture_scene(&mut self) {
        // (each playing clip, and the row it plays in)
        let playing: Vec<Option<(usize, Clip)>> = self
            .song
            .tracks
            .iter()
            .map(|t| {
                let ps = self.rv.tracks.get(&t.uid).and_then(|v| v.playing)?;
                t.slots.get(ps.slot).cloned().flatten().map(|c| (ps.slot, c))
            })
            .collect();
        if playing.iter().all(|c| c.is_none()) {
            self.notify("No clips are playing to capture");
            return;
        }
        let at = self.song.scenes.len();
        self.song.scenes.push(Scene { tempo: Some(self.song.tempo), ..Scene::new(format!("Captured {}", at + 1)) });
        self.song.fix();
        // (each copy a clip of its own: sharing the original's id, edits would follow it)
        let fresh = |mut c: Clip| {
            c.id = crate::model::new_clip_id();
            c
        };
        for (t, c) in playing.into_iter().enumerate() {
            let Some((row, c)) = c else { continue };
            let tr = &mut self.song.tracks[t];
            // a frozen track: its kept original gets its own clip of that row in the new row too -
            // Unfreeze puts the original's rows back, and the captured clip was lost (#724)
            if let Some(fz) = tr.frozen.as_deref_mut() {
                let orig = fz.slots.get(row).cloned().flatten();
                if fz.slots.len() <= at {
                    fz.slots.resize(at + 1, None);
                }
                fz.slots[at] = orig.map(fresh);
            }
            tr.slots[at] = Some(fresh(c));
        }
        self.notify("Captured the playing clips as a new scene");
        self.changed();
    }

    pub fn launch_scene(&mut self, s: usize) {
        if let Some(tempo) = self.song.scenes.get(s).and_then(|sc| sc.tempo) {
            // (one the Set has already is no edit: it cleared Redo - #1273)
            if crate::model::moved(&mut self.song.tempo, tempo) {
                self.changed();
            }
        }
        if let Some((n, d)) = self.song.scenes.get(s).and_then(|sc| sc.sig) {
            let sig = (n.max(1), d.max(1));
            if sig != (self.song.sig_num, self.song.sig_den) {
                (self.song.sig_num, self.song.sig_den) = sig;
                self.changed();
            }
        }
        // (the new tempo handed over now, its copy of the Set made outside the lock, so the
        // engine doesn't copy the whole Set under it - #23)
        self.settle_edits();
        self.engine.lock().launch_scene(s);
    }

    pub fn tap_tempo(&mut self, now: f64) {
        self.tap_times.retain(|t| now - t < 2.5);
        self.tap_times.push(now);
        if self.tap_times.len() >= 2 {
            let n = self.tap_times.len();
            let avg = (self.tap_times[n - 1] - self.tap_times[0]) / (n - 1) as f64;
            if avg > 0.2 && crate::model::moved(&mut self.song.tempo, clamp_tempo(60.0 / avg).round()) {
                self.changed();
            }
        }
        // optional: a full bar of taps while stopped starts playback at the tapped tempo
        // (two taps at least: a tempo needs one gap - in 1/4 the first tap started at the old tempo)
        if self.prefs.tap_starts && !self.rv.playing && self.tap_times.len() >= (self.song.sig_num as usize).max(2) {
            self.tap_times.clear();
            self.play();
        }
    }

    // -------------------------------------------------------------- creation

    /// A new track of `kind` at the end of the Set, outside every group: for a drop into the
    /// empty space right of or below the tracks. (The last track was picked and the new one went
    /// in beside it - into its group, routed there and hidden when it folded - #673.)
    pub fn insert_track_at_end(&mut self, kind: TrackKind) -> usize {
        self.sel.set_track(TrackRef::Master);
        self.insert_track(kind)
    }

    /// Where a track put in after track `i` goes, and the group it belongs to: after a group's
    /// last track, beside it; after a track, in its group - never between a group's header and
    /// its members (#545, and for pasted and template tracks #674). With no track, at the end
    /// outside every group.
    pub fn place_after(&self, i: Option<usize>) -> (usize, Option<u64>) {
        match i {
            Some(i) if i < self.song.tracks.len() => {
                let t = &self.song.tracks[i];
                let end = if t.is_group { i + 1 + self.song.descendants(t.uid).len() } else { i + 1 };
                (end.min(self.song.tracks.len()), t.group)
            }
            _ => (self.song.tracks.len(), None),
        }
    }

    pub fn insert_track(&mut self, kind: TrackKind) -> usize {
        self.insert_track_as(kind, true)
    }

    /// A new plain track of `kind` where `insert_track` puts one, without the saved default
    /// track's devices, mixer and routing: for tracks that stand in for sound already made
    /// (stems, slices), which must add up to what they replace (#779).
    pub fn insert_plain_track(&mut self, kind: TrackKind) -> usize {
        self.insert_track_as(kind, false)
    }

    fn insert_track_as(&mut self, kind: TrackKind, defaults: bool) -> usize {
        let (at, parent) = self.place_after(match self.sel.track() {
            TrackRef::Track(i) => Some(i),
            _ => None,
        });
        let i = self.song.add_track(kind, at);
        self.sel.track_inserted(i);
        if let Some(t) = self.song.tracks.get_mut(i) {
            t.group = parent;
        }
        // a track saved as the default for its kind (track menu) sets the devices, colour and
        // mixer of the new one; it keeps its own id, name and empty slots
        let saved = match kind {
            _ if !defaults => None,
            TrackKind::Midi => self.prefs.default_midi_track.clone(),
            TrackKind::Audio => self.prefs.default_audio_track.clone(),
            _ => None,
        };
        if let Some(d) = saved.and_then(|js| serde_json::from_str::<Track>(&js).ok()).filter(|d| d.kind == kind) {
            // (fresh ids for every device, inside racks too, modulators following)
            let mut devices = d.devices;
            self.song.renew_device_ids(&mut devices);
            if let Some(t) = self.song.tracks.get_mut(i) {
                t.devices = devices;
                t.color = d.color;
                t.volume_db = d.volume_db;
                t.pan = d.pan;
                t.input = d.input;
                t.in_ch = d.in_ch;
                t.output = d.output;
                // (saved with the numbers Linux gave its port, as in an older Set - #1598)
                crate::model::plain_port(t);
            }
        }
        self.sel.set_track(TrackRef::Track(i));
        self.changed();
        i
    }

    pub fn delete_track(&mut self, r: TrackRef) {
        match r {
            TrackRef::Track(i) if i < self.song.tracks.len() && self.song.tracks[i].is_group => {
                // a group goes with everything inside it, as in the original
                let mut gone = self.song.descendants(self.song.tracks[i].uid);
                gone.push(i);
                gone.sort_unstable();
                self.song.moving_tracks(|s| {
                    for k in gone.into_iter().rev() {
                        s.tracks.remove(k);
                    }
                });
            }
            TrackRef::Track(i) if i < self.song.tracks.len() => {
                self.song.moving_tracks(|s| s.tracks.remove(i));
            }
            TrackRef::Return(i) if i < self.song.returns.len() => {
                self.song.remove_return(i);
            }
            _ => return,
        }
        self.song.fix();
        // (a mode whose device went with the track ends: a later device may get its id. One on
        // another track goes on there - #1717)
        let gone = |uid: u64| self.song.find_device(uid).is_none();
        if [self.hot_swap, self.macro_map.map(|m| m.0), self.kit_fx_edit.map(|k| k.0), self.kit_fx_edit.map(|k| k.1)].into_iter().flatten().any(gone) {
            self.end_device_modes();
        }
        self.sel.set_clip(None);
        self.validate_selection();
        // (the person's own Delete Track selects the track that moved into its place, as
        // before: set on purpose, so not followed - see src/selkeep.rs)
        let t = self.sel.track();
        self.sel.set_track(t);
        // (a device number belonged to the deleted track's chain)
        self.sel.set_device(None);
        self.changed();
    }

    pub fn duplicate_track(&mut self, i: usize) {
        // (a group with everything inside it, after its last track, the copies in the copied
        // group)
        if self.song.tracks.get(i).is_some_and(|t| t.is_group) {
            let mut block = self.song.track_block(i);
            self.take_patches(block.iter_mut().flat_map(|t| t.devices.iter_mut()));
            block[0].name = format!("{} Copy", block[0].name);
            let at = i + block.len();
            let root = self.song.tracks[i].group;
            self.song.insert_track_block(at, block, root);
            self.sel.set_track(TrackRef::Track(at));
            self.changed();
            return;
        }
        if let Some(mut t) = self.song.tracks.get(i).cloned() {
            self.own_track(&mut t);
            t.name = format!("{} Copy", t.name);
            t.fresh_clip_ids();
            self.song.moving_tracks(|s| s.tracks.insert(i + 1, t));
            self.sel.set_track(TrackRef::Track(i + 1));
            self.changed();
        }
    }

    pub fn insert_scene(&mut self) {
        let at = match self.sel.clip() {
            Some(ClipSel::Slot(_, s)) => s + 1,
            // (after the picked scene, as its own menu puts one - #1720)
            _ => self.picked_scene().map_or(self.song.scenes.len(), |s| s + 1),
        };
        self.insert_scene_at(at);
        self.changed();
    }

    /// An empty scene put in as row `at`; keys, controllers and playing clips stay with their rows.
    fn insert_scene_at(&mut self, at: usize) {
        self.song.scenes.insert(at, Scene::new(format!("{}", at + 1)));
        self.song.renumber_scenes(at + 1, 1);
        for t in &mut self.song.tracks {
            t.slots.insert(at.min(t.slots.len()), None);
            // (a frozen track's kept original too: Unfreeze puts its clips back in their rows)
            if let Some(fz) = t.frozen.as_deref_mut() {
                fz.slots.insert(at.min(fz.slots.len()), None);
            }
            t.no_stop.insert(at.min(t.no_stop.len()), false);
        }
        // (the engine follows playing clips to their rows by id when it gets the new Set; keys
        // and controllers mapped to a row move with it)
        self.song.remap_scene_rows(|s| Some(if s >= at { s + 1 } else { s }));
        self.song.fix();
    }

    /// Duplicate on a picked scene: a copy of it below, with its clips, tempo and signature
    /// (not those of frozen tracks, which Unfreeze would drop), picked in its place.
    pub fn duplicate_scene(&mut self, s: usize) {
        let Some(from) = self.song.scenes.get(s).cloned() else { return };
        self.insert_scene_at(s + 1);
        let to = &mut self.song.scenes[s + 1];
        (to.tempo, to.sig) = (from.tempo, from.sig);
        if from.name != (s + 1).to_string() {
            to.name = from.name;
        }
        let mut left = false;
        for t in &mut self.song.tracks {
            // (the stop buttons taken out are the scene's too: with new ones, the copy stopped what
            // the scene leaves playing - #1555)
            if s + 1 < t.no_stop.len() {
                t.no_stop[s + 1] = t.no_stop[s];
            }
            let Some(mut c) = t.slots.get(s).cloned().flatten() else { continue };
            if t.frozen.is_some() {
                left = true;
                continue;
            }
            // (a copy is a clip of its own)
            c.id = crate::model::new_clip_id();
            t.slots[s + 1] = Some(c);
        }
        if left {
            self.notify("Frozen clips weren't duplicated: unfreeze their track first");
        }
        self.pick_scene(s + 1);
        self.changed();
    }

    /// Remove Stop Button / Add Stop Button on slot `s` of track `ti`.
    pub fn toggle_stop_button(&mut self, ti: usize, s: usize) {
        if let Some(t) = self.song.tracks.get_mut(ti) {
            if t.no_stop.len() < t.slots.len() {
                t.no_stop.resize(t.slots.len(), false);
            }
            if let Some(v) = t.no_stop.get_mut(s) {
                *v = !*v;
                self.changed();
            }
        }
    }

    /// For tests that draw one view: runs what it left for after the frame.
    #[cfg(test)]
    pub(crate) fn run_later(&mut self) {
        for f in std::mem::take(&mut self.later) {
            f(self);
        }
    }

    /// Runs `f` once this frame's views are drawn (see `App::later`).
    pub(crate) fn after_frame(&mut self, f: impl FnOnce(&mut App) + 'static) {
        self.later.push(Box::new(f));
    }

    pub fn delete_scene(&mut self, s: usize) {
        // (the Set's own routine, which the edit fuzz runs too - #629)
        if !self.song.delete_scene(s) {
            return;
        }
        self.sel.set_clip(None);
        self.changed();
    }

    /// Moves a track to another place in the list (dragging its header): a track dragged onto
    /// track `onto` (`Song::move_track_block`: a group with its tracks, joining the group it
    /// lands in). Tracks still named by their number ("3 Audio") take their new number, as in
    /// the original, and whatever was selected stays selected on the same track.
    pub fn move_track(&mut self, from: usize, onto: usize) {
        let n = self.song.tracks.len();
        let uids: Vec<u64> = self.song.tracks.iter().map(|t| t.uid).collect();
        if !self.song.move_track_block(from, onto) {
            return;
        }
        // where each old index went
        let table: Vec<usize> = (0..n).map(|old| self.song.tracks.iter().position(|t| t.uid == uids[old]).unwrap_or(old)).collect();
        let new_of = |old: usize| -> usize { table.get(old).copied().unwrap_or(old) };
        if let TrackRef::Track(i) = self.sel.track() {
            self.sel.set_track(TrackRef::Track(new_of(i)));
        }
        let old_clip = self.sel.clip();
        self.sel.set_clip(match self.sel.clip() {
            Some(ClipSel::Slot(i, s)) => Some(ClipSel::Slot(new_of(i), s)),
            Some(ClipSel::Arr(i, c)) => Some(ClipSel::Arr(new_of(i), c)),
            other => other,
        });
        // (the Ctrl+click picks too: they named clips on the tracks now at their old places - #786)
        if !self.sel.multi().is_empty() {
            let moved: Vec<(usize, usize)> = self.sel.multi().iter().map(|&(t, k)| (new_of(t), k)).collect();
            self.sel.set_multi(moved);
        }
        self.head_sel_at = match self.head_sel_at {
            Some((TrackRef::Track(i), c)) if c == old_clip => Some((TrackRef::Track(new_of(i)), self.sel.clip())),
            Some((TrackRef::Track(_), _)) => None,
            other => other,
        };
        self.changed();
    }

    /// Renames track `ti` after its first clip or instrument when it still has a default name
    /// ("3 Audio", "2 MIDI"), the way the original names a track after what lands on it.
    pub fn name_track_after(&mut self, ti: usize, what: &str) {
        if let Some(t) = self.song.tracks.get_mut(ti)
            && crate::model::is_default_name(&t.name) {
                t.name = format!("{} {what}", ti + 1);
            }
    }

    /// Why track `ti`'s clips can't be removed, moved away or edited: a frozen track plays its
    /// render, made from them, and Unfreeze puts its slots and arrangement back as they were.
    /// Every primitive that takes, changes or adds a clip asks here (or `no_clips_here`) first -
    /// one rule, not a check in each caller that was reported (#815/#838).
    pub fn clips_locked(&self, ti: usize) -> Option<String> {
        let t = self.song.tracks.get(ti)?;
        t.frozen.is_some().then(|| format!("{} is frozen: unfreeze it first to change its clips", t.name))
    }

    /// `clips_locked` for a primitive: says why and gives true when track `ti`'s clips are locked.
    pub(crate) fn refuse_locked(&mut self, ti: usize) -> bool {
        match self.clips_locked(ti) {
            Some(why) => {
                self.notify(&why);
                true
            }
            None => false,
        }
    }

    /// `no_clips_here` for a primitive: says why and gives true when track `ti` can't take a new clip.
    pub(crate) fn refuse_new_clip(&mut self, ti: usize) -> bool {
        match self.no_clips_here(ti) {
            Some(why) => {
                self.notify(&why);
                true
            }
            None => false,
        }
    }

    /// Says why track `ti` wasn't armed (`Track::can_arm`).
    pub(crate) fn cant_arm(&mut self, ti: usize) {
        let Some(t) = self.song.tracks.get(ti) else { return };
        let msg = format!("{} can't be armed: it is {}", t.name, if t.frozen.is_some() { "frozen" } else { "a group" });
        self.notify(&msg);
    }

    /// Why track `ti` can't take a new clip: its clips are locked (`clips_locked`: frozen, and
    /// Unfreeze puts its clips back as they were), or it is a group (it holds none). None when
    /// it takes one.
    pub fn no_clips_here(&self, ti: usize) -> Option<String> {
        let t = self.song.tracks.get(ti)?;
        if self.clips_locked(ti).is_some() {
            Some(format!("{} is frozen: unfreeze it first, or its new clip would be lost", t.name))
        } else if t.is_group {
            Some(format!("{} is a group track: it holds no clips", t.name))
        } else {
            None
        }
    }

    /// Can `item` be dropped on track `ti`? (The column lights up while a valid drag hovers it.)
    pub fn drop_ok(&self, item: &BrowserItem, ti: usize) -> bool {
        let Some(t) = self.song.tracks.get(ti) else { return false };
        // a frozen track can't be changed until it is unfrozen
        if t.frozen.is_some() {
            return false;
        }
        // a group takes audio effects only
        if t.is_group {
            return match item {
                BrowserItem::Effect(k) => !crate::fx::is_midi_fx(k),
                BrowserItem::Kit(p) => crate::als::preset_is_audio_effect(p),
                _ => false,
            };
        }
        let empty_midi = t.is_empty_midi();
        match item {
            // (an audio effect rack preset goes anywhere)
            BrowserItem::Kit(p) => t.kind == TrackKind::Midi || crate::als::preset_is_audio_effect(p),
            BrowserItem::Instrument(_) | BrowserItem::Drum(_) | BrowserItem::Clip(_) => t.kind == TrackKind::Midi,
            BrowserItem::Sample(_) => t.kind == TrackKind::Audio || empty_midi,
            BrowserItem::Effect(k) => !crate::fx::is_midi_fx(k) || t.kind == TrackKind::Midi,
            BrowserItem::Plugin { id, .. } => {
                match crate::plugins::info(id).map(|i| i.is_instrument) {
                    Some(true) => t.kind == TrackKind::Midi,
                    Some(false) => true,
                    // unknown plug-in: anywhere, the engine reports why it stays silent
                    None => true,
                }
            }
            BrowserItem::EffectPreset(_) | BrowserItem::DevicePreset(_) => true,
            BrowserItem::Groove(_) | BrowserItem::UserGroove(_) | BrowserItem::Template(_) | BrowserItem::SetFile(_) => false,
            // a template's track goes in after whichever track it is dropped on
            BrowserItem::TemplateTrack(..) => true,
            BrowserItem::Tuning(_) | BrowserItem::TuningFile(_) => false,
        }
    }

    /// Moves (or, with `copy`, duplicates) a session clip into another slot. A drop in the empty
    /// space makes a new track of the clip's kind. The target track takes the clip's name when it
    /// still has its default name.
    pub fn move_session_clip(&mut self, from: ClipDrag, target: DropTarget, copy: bool) {
        let Some(clip) = self.song.tracks.get(from.ti).and_then(|t| t.slots.get(from.s)).cloned().flatten() else { return };
        if !copy && self.refuse_locked(from.ti) {
            return;
        }
        let kind = if clip.is_audio() { TrackKind::Audio } else { TrackKind::Midi };
        let (tj, sj) = match target {
            DropTarget::Slot(tj, sj) => {
                if (tj, sj) == (from.ti, from.s) {
                    return;
                }
                if self.song.tracks.get(tj).map(|t| t.kind) != Some(kind) {
                    self.status = format!("{} can only go on a {} track.", clip.name, if kind == TrackKind::Audio { "audio" } else { "MIDI" });
                    return;
                }
                // (a group track shows only its members' clips, and a frozen one's clips are
                // replaced at Unfreeze: a clip put there would be lost from sight or for good)
                if let Some(t) = self.song.tracks.get(tj).filter(|t| t.is_group || t.frozen.is_some()) {
                    self.status = format!("{} can't take clips while it is {}.", t.name, if t.is_group { "a group" } else { "frozen" });
                    return;
                }
                (tj, sj)
            }
            DropTarget::NewTrack | DropTarget::NewTrackRow(_) | DropTarget::NewTrackAt(_) => {
                let tj = self.insert_track_at_end(kind);
                let sj = match target {
                    DropTarget::NewTrackRow(s) => s.min(self.song.scenes.len().saturating_sub(1)),
                    _ => from.s,
                };
                (tj, sj)
            }
            _ => return,
        };
        if !copy {
            self.carry_play_states(&[(from.ti, from.s, tj, sj)]);
            if let Some(slot) = self.song.tracks.get_mut(from.ti).and_then(|t| t.slots.get_mut(from.s)) {
                *slot = None;
            }
        }
        let name = clip.name.clone();
        // (a copy is a clip of its own; a moved clip stays the same clip)
        let mut clip = clip;
        if copy {
            clip.id = crate::model::new_clip_id();
        }
        if let Some(slot) = self.song.tracks.get_mut(tj).and_then(|t| t.slots.get_mut(sj)) {
            *slot = Some(clip);
        }
        self.name_track_after(tj, &name);
        self.sel.set_clip(Some(ClipSel::Slot(tj, sj)));
        self.sel.set_track(TrackRef::Track(tj));
        self.changed();
    }

    /// Clips moved from slot (track, scene) to slot, each `(from track, from scene, to track, to
    /// scene)`, keep playing where they land, from the same place (as in the original): every
    /// source's play state is read first, then every source let go, then every destination set -
    /// one move never reads what another wrote (#813: one move at a time, a clip carried onto a
    /// slot a later move read from was carried again, and a sideways move overwrote another
    /// track's state). Called before any slot is written; a new track gets its place in the engine
    /// first, or there would be none to move to.
    fn carry_play_states(&mut self, moves: &[(usize, usize, usize, usize)]) {
        let uid = |t: usize| self.song.tracks.get(t).map(|t| t.uid);
        let ids: Vec<(u64, u64, usize, usize)> = moves.iter().filter_map(|&(ft, fs, tt, ts)| Some((uid(ft)?, uid(tt)?, fs, ts))).collect();
        let read = |rt: &crate::engine::Rt| -> Vec<Option<crate::engine::PlayState>> {
            ids.iter().map(|&(su, _, fs, _)| rt.tracks.get(&su).and_then(|t| t.playing).filter(|ps| ps.slot == fs)).collect()
        };
        let mut states = read(&self.engine.lock());
        if states.iter().any(Option::is_some) && ids.iter().any(|&(_, du, _, _)| !self.engine.lock().tracks.contains_key(&du)) {
            self.sync_engine_now();
            states = read(&self.engine.lock());
        }
        let mut rt = self.engine.lock();
        for (&(su, _, _, _), st) in ids.iter().zip(&states) {
            if st.is_some()
                && let Some(t) = rt.tracks.get_mut(&su) {
                    t.playing = None;
                }
        }
        for (&(_, du, _, ts), st) in ids.iter().zip(&states) {
            if let Some(ps) = st
                && let Some(t) = rt.tracks.get_mut(&du) {
                    t.playing = Some(crate::engine::PlayState { slot: ts, ..*ps });
                    t.arr_off = true;
                }
        }
    }

    /// A box drag over the Session View's slots (begun on an empty slot, `slot_box`): the
    /// slots from where it began to the one under the pointer are picked, as a Shift block,
    /// until the button comes up (#793).
    fn slot_box_frame(&mut self, ctx: &egui::Context) {
        let Some(anchor) = self.slot_box else { return };
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.slot_box = None;
            return;
        }
        let Some(p) = ctx.pointer_interact_pos() else { return };
        let over = self.drop_zones.iter().rev().find_map(|(r, t)| match t {
            DropTarget::Slot(ti, s) if r.contains(p) => Some((*ti, *s)),
            _ => None,
        });
        if let Some(at) = over
            && self.sel.clip() != Some(ClipSel::Slot(at.0, at.1)) {
                self.sel.set_slot_block(anchor, at);
                self.sel.set_track(TrackRef::Track(at.0));
            }
    }

    /// A picked block of Session View slots dragged by one of its clips (`from`) onto slot
    /// `target`: every clip in it moves (with `copy`, is copied) by the same tracks and scenes,
    /// as one step, and the block where they landed is picked. When any of them can't land
    /// (past the grid's edge, a track of the other kind, a group or a frozen track) nothing
    /// moves and the status says why (#794).
    pub fn move_slot_block(&mut self, from: ClipDrag, target: DropTarget, copy: bool) {
        let Some((ts, a, b)) = self.slot_block() else { return };
        let DropTarget::Slot(tj, sj) = target else {
            self.status = "A block of clips moves onto other slots: let go of it over a slot.".into();
            return;
        };
        let vis = self.visible_tracks();
        let (Some(fi), Some(ji)) = (vis.iter().position(|&v| v == from.ti), vis.iter().position(|&v| v == tj)) else { return };
        let (dt, ds) = (ji as i64 - fi as i64, sj as i64 - from.s as i64);
        if dt == 0 && ds == 0 {
            return;
        }
        // where each clip goes: (from track, from scene, to track, to scene)
        let mut moves: Vec<(usize, usize, usize, usize)> = vec![];
        for &t in &ts {
            let Some(vi) = vis.iter().position(|&v| v == t) else { continue };
            for s in a..=b {
                let Some(c) = self.song.tracks[t].slots.get(s).and_then(|c| c.as_ref()) else { continue };
                let kind = if c.is_audio() { TrackKind::Audio } else { TrackKind::Midi };
                let (nv, ns) = (vi as i64 + dt, s as i64 + ds);
                let dest = (nv >= 0 && ns >= 0).then(|| vis.get(nv as usize).copied()).flatten();
                let locked = if copy { None } else { self.clips_locked(t) };
                let why = match dest.and_then(|d| self.song.tracks.get(d)) {
                    _ if locked.is_some() => locked,
                    None => Some("past the edge of the grid".to_string()),
                    Some(d) if ns as usize >= d.slots.len() => Some("past the last scene".to_string()),
                    Some(d) if d.is_group || d.frozen.is_some() => Some(format!("{} can't take clips while it is {}", d.name, if d.is_group { "a group" } else { "frozen" })),
                    Some(d) if d.kind != kind => Some(format!("{} can only go on a {} track", c.name, if kind == TrackKind::Audio { "audio" } else { "MIDI" })),
                    Some(_) => None,
                };
                if let Some(why) = why {
                    self.status = format!("The clips weren't moved: {why}.");
                    return;
                }
                moves.push((t, s, dest.unwrap_or(t), ns as usize));
            }
        }
        if moves.is_empty() {
            return;
        }
        let clips: Vec<Clip> = moves.iter().filter_map(|&(t, s, _, _)| self.song.tracks[t].slots[s].clone()).collect();
        if !copy {
            self.carry_play_states(&moves);
            for &(t, s, _, _) in &moves {
                self.song.tracks[t].slots[s] = None;
            }
        }
        for (&(_, _, nt, ns), mut c) in moves.iter().zip(clips) {
            // (a copy is a clip of its own; a moved clip stays the same clip)
            if copy {
                c.id = crate::model::new_clip_id();
            }
            self.song.tracks[nt].slots[ns] = Some(c);
        }
        // the clips where they landed are the picked block
        let pos = |t: usize| vis.iter().position(|&v| v == t).unwrap_or(0);
        let (v0, v1) = moves.iter().fold((usize::MAX, 0), |(lo, hi), m| (lo.min(pos(m.2)), hi.max(pos(m.2))));
        let (s0, s1) = moves.iter().fold((usize::MAX, 0), |(lo, hi), m| (lo.min(m.3), hi.max(m.3)));
        let (anchor, focus) = ((vis[v0], s0), (vis[v1], s1));
        self.sel.set_slot_block(anchor, focus);
        self.sel.set_track(TrackRef::Track(focus.0));
        self.changed();
    }

    /// A dropped clip put on track `ti`: in the Arrangement at beat `at` (from 0), else in the
    /// slot the drop `target` gives (`slot_for_drop`), and picked there. Every browser clip and
    /// sample ends here, so this is where a track that can't take one (frozen, a group) refuses
    /// it, with the reason said: false then, and nothing changed. A clip sent to the device chain
    /// reached a frozen or group track past the check at the top of `add_item` (#936).
    fn place_dropped_clip(&mut self, ti: usize, clip: Clip, at: Option<f64>, target: DropTarget) -> bool {
        if self.refuse_new_clip(ti) {
            return false;
        }
        match at {
            Some(beat) => {
                let len = crate::model::once_len(&clip);
                // (in place of what lies there, as a paste: not on top of it - #935)
                let ni = self.song.tracks[ti].put_clip(ArrClip::new(beat.max(0.0), len, clip));
                self.sel.set_clip(Some(ClipSel::Arr(ti, ni)));
            }
            None => {
                let slot = self.slot_for_drop(ti, target);
                self.song.tracks[ti].slots[slot] = Some(clip);
                self.sel.set_clip(Some(ClipSel::Slot(ti, slot)));
            }
        }
        true
    }

    /// Whether track `i` is where a clip of `kind` sent to the device chain goes: the selected
    /// track when it is of that kind and can take a clip (not frozen, not a group); else the clip
    /// gets a new track (#936).
    fn clip_home(&self, i: usize, kind: TrackKind) -> bool {
        self.song.tracks.get(i).is_some_and(|t| t.kind == kind) && self.no_clips_here(i).is_none()
    }

    /// A scene added at the end (named by its number), for a clip that finds no empty slot on
    /// its track; its row.
    fn append_scene(&mut self) -> usize {
        self.song.scenes.push(Scene::new(format!("{}", self.song.scenes.len() + 1)));
        self.song.fix();
        self.song.scenes.len() - 1
    }

    pub fn new_midi_clip(&mut self, t: usize, s: usize) {
        if self.refuse_new_clip(t) {
            return;
        }
        let color = match self.song.tracks.get(t) {
            Some(tr) if tr.kind == TrackKind::Midi && tr.slots.get(s).map(|x| x.is_none()).unwrap_or(false) => tr.color,
            _ => return,
        };
        let len = self.song.bar_len() * self.prefs.default_clip_bars.max(0.0625);
        self.song.tracks[t].slots[s] = Some(Clip::midi("MIDI Clip", color, len));
        self.sel.set_clip(Some(ClipSel::Slot(t, s)));
        self.sel.set_track(TrackRef::Track(t));
        self.detail = DetailMode::Clip;
        self.show_detail = true;
        self.changed();
    }

    /// Deactivate / Activate Note(s) (the 0 key, the notes' right-click menu): the selected
    /// notes are switched off - kept, drawn grey, not played - or, when all of them already are,
    /// back on. False when no note is selected.
    pub(crate) fn toggle_notes_active(&mut self) -> bool {
        let sel = self.sel.notes().clone();
        let Some(c) = self.sel.clip() else { return false };
        if sel.is_empty() {
            return false;
        }
        let Some(clip) = self.clip_mut(c) else { return false };
        let picked: Vec<usize> = sel.into_iter().filter(|&i| i < clip.notes.len()).collect();
        if picked.is_empty() {
            return false;
        }
        let all_off = picked.iter().all(|&i| clip.notes[i].off);
        for i in picked {
            clip.notes[i].off = !all_off;
        }
        self.changed();
        true
    }

    /// Deletes the selected notes from their clip (false: no notes or no clip selected).
    pub(crate) fn delete_selected_notes(&mut self) -> bool {
        let Some(c) = self.sel.clip() else { return false };
        if self.sel.notes().is_empty() {
            return false;
        }
        let mut sel = std::mem::take(self.sel.notes_mut());
        sel.sort_unstable();
        sel.dedup();
        if let Some(clip) = self.clip_mut(c) {
            for i in sel.into_iter().rev() {
                if i < clip.notes.len() {
                    clip.notes.remove(i);
                }
            }
        }
        self.changed();
        true
    }

    /// Whether the note editor is what is being worked in - shown, and the last place clicked - with
    /// notes picked: Delete, Cut, Copy, Duplicate and 0 then mean those notes, not the clip. (Cut
    /// and Copy asked less than Delete did, and took the notes of an editor that was closed -
    /// #1371.)
    pub(crate) fn notes_in_hand(&self) -> bool {
        self.detail == DetailMode::Clip && self.show_detail && self.pr_focus && !self.sel.notes().is_empty()
    }

    /// Puts `notes` into the clip `sel`, `at` beats later, and picks them.
    fn put_notes(&mut self, sel: ClipSel, notes: &[Note], at: f64) {
        if let Some(c) = self.clip_mut(sel) {
            let base = c.notes.len();
            c.notes.extend(notes.iter().map(|n| Note { start: n.start + at, ..*n }));
            self.sel.set_notes((base..base + notes.len()).collect());
        }
        self.changed();
    }

    /// Duplicate in the note editor: the picked notes again, right after themselves.
    fn duplicate_notes(&mut self) {
        let Some(sel) = self.sel.clip() else { return };
        let Some(c) = self.clip_ref(sel) else { return };
        let notes: Vec<Note> = self.sel.notes().iter().filter_map(|&i| c.notes.get(i).copied()).collect();
        let from = notes.iter().map(|n| n.start).fold(f64::MAX, f64::min);
        let to = notes.iter().map(|n| n.start + n.len).fold(f64::MIN, f64::max);
        if !notes.is_empty() {
            self.put_notes(sel, &notes, to - from);
        }
    }

    /// The picked clip while the view that shows it is up. A pick outlives a switch between the
    /// Session View and the Arrangement, and Delete, Cut, Copy, Duplicate and Import Audio took a
    /// clip that wasn't on screen (#1270; #816 had this for Delete and Cut in the Arrangement
    /// only; #1383: Split, Bounce, Loop, Consolidate, Create Fade, Crop, Rename and 0).
    pub fn shown_clip(&self) -> Option<ClipSel> {
        self.sel.clip().filter(|c| matches!(c, ClipSel::Slot(..)) == (self.view == View::Session))
    }

    /// Whether the picked clip is in the other view, saying so when it is.
    pub(crate) fn clip_is_elsewhere(&mut self) -> bool {
        let there = self.sel.clip().is_some() && self.shown_clip().is_none();
        if there {
            self.notify(&format!("The picked clip is in the {}: press Tab to go there, or pick something here.", if self.view == View::Session { "Arrangement" } else { "Session View" }));
        }
        there
    }

    /// `clip_is_elsewhere` for the commands on what a clip plays (quantize, slice, convert...),
    /// which the Clip View shows whichever view is up: only a clip not open there is out of sight.
    pub(crate) fn clip_out_of_sight(&mut self) -> bool {
        !(self.detail == DetailMode::Clip && self.show_detail) && self.clip_is_elsewhere()
    }

    pub fn delete_selected(&mut self) {
        // (a locator only when no clip is selected: picking a clip afterwards must win - Del
        // deleted the old locator instead of the clip before)
        self.keep_locator_pick();
        if self.view == View::Arrange && self.sel.clip().is_none()
            && let Some(i) = self.sel_locator.take()
                && i < self.song.locators.len() {
                    self.song.locators.remove(i);
                    self.changed();
                    return;
                }
        // notes only while working in the note editor (left-over selected notes made Del delete
        // notes instead of the clip just picked in the grid)
        if self.notes_in_hand() && self.delete_selected_notes() {
            return;
        }
        let session = self.view == View::Session;
        // a Shift block of slots: every clip in it, none on a frozen track (as in the Arrangement)
        if session && let Some((ts, a, b)) = self.slot_block() {
            let (ts, frozen): (Vec<usize>, Vec<usize>) = ts.into_iter().partition(|&t| self.clips_locked(t).is_none());
            if frozen.iter().any(|&t| self.song.tracks[t].slots.get(a..=b).is_some_and(|r| r.iter().any(Option::is_some))) {
                self.notify("Frozen clips can't be deleted: unfreeze the track first");
            }
            // (a change - an undo step, the Set modified - only when a clip went: a block of empty
            // slots, or one only on frozen tracks, made an empty step - #978)
            let mut gone = false;
            for t in ts {
                for s in a..=b {
                    if let Some(slot) = self.song.tracks.get_mut(t).and_then(|tr| tr.slots.get_mut(s)) {
                        gone |= slot.take().is_some();
                    }
                }
            }
            if gone {
                self.changed();
            }
            return;
        }
        // a picked scene (Main column)
        if let Some(s) = self.scene_in_hand() {
                if self.song.scenes.len() > 1 {
                    self.delete_scene(s);
                    self.sel_scene = None;
                }
                return;
            }
        if self.clip_is_elsewhere() {
            return;
        }
        match self.sel.clip() {
            Some(ClipSel::Slot(t, s)) => {
                self.delete_slot_clip(t, s);
            }
            Some(ClipSel::Arr(t, i)) => {
                // every Ctrl+clicked clip with the focused one (#622), highest first on each
                // track so the numbers still to go stay right; none on a frozen track (#620)
                let mut picked: Vec<(usize, usize)> = self.sel.multi().clone();
                picked.push((t, i));
                self.delete_arr_clips(picked);
            }
            None => {
                if self.sel.device().is_some() {
                    self.delete_picked_device();
                } else if self.tracks_picked() {
                    // a picked track (its title clicked last): Del deletes it, or every picked
                    // track; a return track too. Main stays.
                    match self.sel.track() {
                        TrackRef::Track(_) => {
                            let picks = self.selected_tracks();
                            self.delete_tracks(&picks);
                        }
                        TrackRef::Return(i) => {
                            self.delete_track(TrackRef::Return(i));
                            self.head_sel_at = None;
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Deletes the clip in slot `s` of track `t` (not on a frozen track); true when one went.
    pub(crate) fn delete_slot_clip(&mut self, t: usize, s: usize) -> bool {
        if self.song.tracks.get(t).and_then(|tr| tr.slots.get(s)).is_none_or(Option::is_none) || self.refuse_locked(t) {
            return false;
        }
        self.song.tracks[t].slots[s] = None;
        self.changed();
        true
    }

    /// Whether track titles are what is picked (one clicked last), so that Delete, Cut, Copy and
    /// Duplicate mean the tracks.
    pub fn tracks_picked(&self) -> bool {
        self.sel.clip().is_none() && self.head_sel_at == Some((self.sel.track(), None))
    }

    /// Takes the Arrangement clips `picked` (track, clip) away; none on a frozen track.
    fn delete_arr_clips(&mut self, mut picked: Vec<(usize, usize)>) {
        picked.sort_unstable_by(|a, b| b.cmp(a));
        picked.dedup();
        let mut skipped_frozen = false;
        let mut gone = false;
        for (pt, pi) in picked {
            let Some(tr) = self.song.tracks.get_mut(pt) else { continue };
            if tr.frozen.is_some() {
                skipped_frozen = true;
                continue;
            }
            if pi < tr.arrangement.len() {
                tr.arrangement.remove(pi);
                self.sel.arr_clip_removed(pt, pi);
                gone = true;
            }
        }
        if gone {
            self.sel.set_clip(None);
            self.sel.set_multi(Vec::new());
            self.changed();
        }
        if skipped_frozen {
            self.notify("Frozen clips can't be deleted: unfreeze the track first");
        }
    }

    /// Takes the picked device out of its chain.
    fn delete_picked_device(&mut self) {
        let Some(d) = self.sel.device() else { return };
        let r = self.sel.track();
        if let Some(tr) = self.song.track_mut(r)
            && d < tr.devices.len() {
                let gone = crate::model::device_uids_deep(&tr.devices.remove(d));
                crate::model::forget_devices(tr, &gone);
                self.sel.set_device(None);
                self.changed();
            }
    }

    /// Deletes the tracks `picks` (a group with everything inside it).
    pub fn delete_tracks(&mut self, picks: &[usize]) {
        let uids: Vec<u64> = picks.iter().filter_map(|&i| self.song.tracks.get(i).map(|t| t.uid)).collect();
        for u in uids {
            if let Some(i) = self.song.tracks.iter().position(|t| t.uid == u) {
                self.delete_track(TrackRef::Track(i));
            }
        }
        self.sel_more.clear();
        self.head_sel_at = None;
    }

    /// Copies the tracks `picks` to the clipboard, a group with everything inside it (Cut
    /// deletes them all, so they all come back on Paste).
    pub fn copy_tracks(&mut self, picks: &[usize], cut: bool) {
        let tops = self.song.outermost(picks);
        let mut block: Vec<Track> = tops.iter().flat_map(|&i| self.song.track_block(i)).collect();
        let Some(first) = block.first() else { return };
        let msg = if tops.len() > 1 { format!("Copied {} tracks", tops.len()) } else { format!("Copied {}", first.name) };
        let one = block.len() == 1 && !first.is_group;
        self.set_clipboard(if one { Clipboard::Track(block.remove(0)) } else { Clipboard::Tracks(block) });
        self.notify(&msg);
        if cut {
            self.delete_tracks(picks);
        }
    }

    /// Duplicates the tracks `picks`, each copy after its own track.
    pub fn duplicate_tracks(&mut self, picks: &[usize]) {
        for i in self.song.outermost(picks).into_iter().rev() {
            self.duplicate_track(i);
        }
    }

    /// Puts `cb` on the clipboard, with the Groove Pool its clips name their grooves in.
    pub fn set_clipboard(&mut self, mut cb: Clipboard) {
        // (a hosted plug-in with the patch it has now, not that of the last save - #1266)
        match &mut cb {
            Clipboard::Device(d) => self.take_patches(std::iter::once(d)),
            Clipboard::Track(t) => self.take_patches(t.devices.iter_mut()),
            Clipboard::Tracks(ts) => self.take_patches(ts.iter_mut().flat_map(|t| t.devices.iter_mut())),
            _ => {}
        }
        self.clip_pool = self.song.groove_pool.clone();
        self.copied_from = Some(CopiedFrom::of(&self.song));
        self.clipboard = Some(cb);
        self.copies += 1;
    }

    /// Has `c`, a clip from the clipboard or a template, name the groove it was made with (in the
    /// pool `from`) by its place in this Set's pool, put in there when it isn't (the number it was copied with can be another
    /// groove's in another Set, or after a groove was taken out - #1158).
    fn own_groove(&mut self, c: &mut Clip, from: &[crate::model::PoolGroove]) {
        let Some(pg) = c.groove.and_then(|g| from.get(g)).cloned() else {
            c.groove = None;
            return;
        };
        let pool = &mut self.song.groove_pool;
        // (its old place first, then anywhere: the same groove can be in the pool twice)
        let at = c.groove.filter(|&g| pool.get(g).is_some_and(|p| p.groove == pg.groove)).or_else(|| pool.iter().position(|p| p.groove == pg.groove));
        c.groove = Some(at.unwrap_or_else(|| {
            let mut pg = pg;
            // (another groove by that name stays apart from it)
            let name = pg.groove.name.clone();
            let mut n = 2;
            while pool.iter().any(|p| p.groove.name == pg.groove.name) {
                pg.groove.name = format!("{name} {n}");
                n += 1;
            }
            pool.push(pg);
            pool.len() - 1
        }));
    }

    /// Puts a copy of device `d` into the selected track's chain at `at` (the end: None) and
    /// shows the chain. Where it went, or None with the reason said when the track can't take it.
    fn put_device_copy(&mut self, mut d: Device, at: Option<usize>, done: &str) -> Option<usize> {
        self.song.renew_device_ids(std::slice::from_mut(&mut d));
        let name = d.display_name();
        // (the interface's rules: an instrument or MIDI effect only on a MIDI track, a
        // frozen track takes nothing)
        let t = self.song.track_mut(self.sel.track())?;
        let at = at.unwrap_or(t.devices.len()).min(t.devices.len());
        match t.put_device(d, Some(at), &[]) {
            Err(why) => {
                self.notify(&why);
                None
            }
            Ok(at) => {
                self.notify(&format!("{done} {name}"));
                self.detail = DetailMode::Devices;
                self.changed();
                Some(at)
            }
        }
    }

    pub fn duplicate_selected(&mut self) {
        // (the notes being edited: the whole clip was duplicated - #1372)
        if self.notes_in_hand() {
            self.duplicate_notes();
            return;
        }
        // (a picked scene, as Delete: the selected track was duplicated - #1429)
        if let Some(s) = self.scene_in_hand() {
            self.duplicate_scene(s);
            return;
        }
        if self.clip_is_elsewhere() {
            return;
        }
        match self.sel.clip() {
            Some(ClipSel::Slot(t, s)) => {
                // (not on a frozen track: Unfreeze would drop the copy - #669)
                if let Some(why) = self.no_clips_here(t) {
                    self.notify(&why);
                    return;
                }
                let Some(mut c) = self.clip_ref(ClipSel::Slot(t, s)).cloned() else { return };
                // (a copy is a clip of its own)
                c.id = crate::model::new_clip_id();
                if s + 1 >= self.song.scenes.len() || self.song.tracks[t].slots[s + 1].is_some() {
                    self.insert_scene_at(s + 1);
                }
                self.song.tracks[t].slots[s + 1] = Some(c);
                self.sel.set_clip(Some(ClipSel::Slot(t, s + 1)));
                self.changed();
            }
            Some(ClipSel::Arr(t, i)) => {
                if self.song.tracks.get(t).is_some_and(|tr| tr.frozen.is_some()) {
                    self.notify("Frozen clips can't be duplicated: unfreeze the track first");
                    return;
                }
                let Some(ac) = self.song.tracks.get(t).and_then(|tr| tr.arrangement.get(i)).cloned() else { return };
                let mut n = ac.clone();
                let id = crate::model::new_clip_id();
                n.clip.id = id;
                n.start = ac.start + ac.len;
                // (in place of what lay there, as a paste: not on top of it - #538)
                let ni = self.song.tracks[t].put_clip(n);
                self.sel.set_clip(Some(ClipSel::Arr(t, ni)));
                self.changed();
            }
            None => {
                // (the picked device, then the picked tracks, as Delete: with a device picked the
                // whole track was duplicated, and a return never - #1155)
                if let Some((di, mut d)) = self.sel.device().and_then(|i| Some((i, self.song.track(self.sel.track())?.devices.get(i)?.clone()))) {
                    self.take_patches(std::iter::once(&mut d));
                    if let Some(at) = self.put_device_copy(d, Some(di + 1), "Duplicated") {
                        self.sel.set_device(Some(at));
                    }
                    return;
                }
                match self.sel.track() {
                    TrackRef::Track(_) => {
                        let picks = self.selected_tracks();
                        self.duplicate_tracks(&picks);
                    }
                    TrackRef::Return(i) => self.duplicate_return(i),
                    TrackRef::Master => {}
                }
            }
        }
    }

    /// Copies a session clip onto the arrangement at the playhead (or start marker).
    pub fn clip_to_arrangement(&mut self, t: usize, s: usize) {
        // (not on a frozen track: Unfreeze would drop it - #669)
        if let Some(why) = self.no_clips_here(t) {
            self.notify(&why);
            return;
        }
        let Some(mut c) = self.clip_ref(ClipSel::Slot(t, s)).cloned() else { return };
        c.id = crate::model::new_clip_id();
        // (not before the song start: during a count-in the playhead is still short of it)
        let (bar, at, _) = self.song.bar_info(self.rv.beat.max(0.0));
        // (what it plays: with Loop off, to its End marker - #1157)
        let len = crate::model::once_len(&c);
        // (in place of what lay there, as a paste: not on top of it - #538)
        self.song.tracks[t].put_clip(ArrClip::new(at, len, c));
        self.status = format!("Clip placed in the arrangement at bar {}", bar + 1);
        self.changed();
    }

    // -------------------------------------------------------------- browser actions

    /// Makes the device a browser item stands for (instrument, kit, effect or saved preset),
    /// without placing it anywhere.
    pub fn device_from_item(&mut self, item: &BrowserItem) -> Option<Device> {
        match item {
            BrowserItem::Instrument(i) => {
                let p = *INSTRUMENT_PRESETS.get(*i)?;
                let mut d = self.song.device(p.1)?;
                apply_preset(&mut d, &p);
                // (a named Sound of a sample-playing instrument comes with its Core Library
                // sample: it was silent until one was dropped in)
                if d.sample.is_none()
                    && let Some(rel) = crate::library::preset_sample(p.0) {
                        let path = crate::library::library_dir().join(rel);
                        match crate::model::load_audio(&path.to_string_lossy()) {
                            Ok(data) => d.sample = Some(AudioRef { path: path.to_string_lossy().into(), data: Some(data) }),
                            Err(e) => log::warn!("{}: its sample {}: {e}", p.0, path.display()),
                        }
                    }
                Some(d)
            }
            BrowserItem::Drum(i) => {
                let p = *DRUM_PRESETS.get(*i)?;
                let mut d = self.song.device(p.1)?;
                apply_preset(&mut d, &p);
                Some(d)
            }
            BrowserItem::Kit(path) if crate::library::is_sfz(path) => {
                // a sampled instrument: one Multi Sampler, a zone per sample
                let (dev, notes) = crate::sfz::load(&mut self.song, path).map_err(|e| self.status = e).ok()?;
                if let Some(said) = notes.said(&dev.preset) {
                    self.notify(&said);
                }
                Some(dev)
            }
            BrowserItem::Kit(path) => {
                // a rack or device preset of the original's: its rack with the chains and their
                // devices, or its device - a drum rack with its pads' levels and effects (#1348), or
                // without pads as any kit, below
                let mut said = vec![];
                if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("adg") || e.eq_ignore_ascii_case("adv"))
                    && let Ok((made, notes)) = crate::als::load_preset_device(path, &mut self.song) {
                        if !notes.skipped_devices.is_empty() {
                            said.push(format!("no AbleCraft version of {}", notes.skipped_devices.join(", ")));
                        }
                        // (the samples it couldn't open too: it was silent, and nothing said why - #1242)
                        if let Some(first) = notes.missing_samples.first() {
                            said.push(format!("{} of its samples couldn't be opened ({first}{}): Locate Missing Samples can find them", notes.missing_samples.len(), if notes.missing_samples.len() > 1 { "..." } else { "" }));
                        }
                        if let Some(mut d) = made.filter(|d| d.kind != "drum_kit" || d.pads.iter().any(Option::is_some)) {
                            if d.kind == "drum_kit" && d.preset.is_empty() {
                                d.preset = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                            }
                            if !said.is_empty() {
                                self.notify(&format!("{}: {}", path.display(), said.join("; ")));
                            }
                            return Some(d);
                        }
                    }
                // (what was found in it but can't be used says more than that no sample was)
                let kit = crate::library::load_kit(path).map_err(|e| self.status = if said.is_empty() { e } else { format!("{}: {}", path.display(), said.join("; ")) }).ok()?;
                if let Some(t) = crate::library::kit_missing_text(&kit.name, &kit.missing) {
                    self.notify(&t);
                }
                let mut d = self.song.device("drum_kit")?;
                kit.put_in(&mut self.song, &mut d);
                Some(d)
            }
            BrowserItem::Effect(k) => {
                let mut d = self.song.device(k)?;
                crate::library::apply_default_preset(&mut d);
                Some(d)
            }
            BrowserItem::Plugin { id, name } => {
                // create once on the UI thread to report a broken plug-in now, not silently later
                if let Err(e) = crate::plugins::create(id) {
                    self.notify(&format!("{}: {e}", name));
                    return None;
                }
                let mut d = self.song.device(id)?;
                d.preset = String::new();
                crate::library::apply_default_preset(&mut d);
                // like the original, a plug-in shows its own window as soon as it is added
                self.plugin_open_queue.push((d.uid, name.clone()));
                Some(d)
            }
            BrowserItem::EffectPreset(i) => {
                let p = *EFFECT_PRESETS.get(*i)?;
                let mut d = self.song.device(p.1)?;
                apply_preset(&mut d, &p);
                Some(d)
            }
            BrowserItem::DevicePreset(path) => {
                let f = crate::library::load_device_preset(path).map_err(|e| self.status = e).ok()?;
                let (d, missing) = crate::library::device_of_preset(&mut self.song, f, path)?;
                if let Some(t) = crate::library::kit_missing_text(&d.preset, &missing) {
                    self.notify(&t.replace("their pads keep the place", "it keeps their places"));
                }
                Some(d)
            }
            _ => None,
        }
    }

    /// Switches the theme: every panel, menu and control takes its colours at once, and the
    /// choice is kept for next time.
    pub fn set_theme(&mut self, ctx: &egui::Context, i: usize) {
        crate::theme::set(i);
        crate::theme::apply(ctx);
        self.prefs.theme = crate::theme::full_name(i);
        self.prefs.save();
        self.notify(&format!("Theme: {}", self.prefs.theme));
        ctx.request_repaint();
    }

    /// Turns hot-swap on for a device: the browser opens on the section whose devices can take
    /// its place (title-bar button, or Q).
    pub fn start_hot_swap(&mut self, tr: TrackRef, di: usize) {
        let Some(d) = self.song.track(tr).and_then(|t| t.devices.get(di)) else { return };
        let loc = if d.is_instrument() {
            "Instruments"
        } else if d.role() == crate::model::DeviceRole::MidiEffect {
            "MIDI Effects"
        } else {
            "Audio Effects"
        };
        self.hot_swap = Some(d.uid);
        self.browser_go(loc);
        self.show_browser = true;
        self.pick_device(di);
    }

    /// Hot-swap: replaces the device being swapped with `d`, in the same place. Returns false
    /// when hot-swap is off or its device is gone.
    fn hot_swap_with(&mut self, d: Device) -> bool {
        let Some(uid) = self.hot_swap else { return false };
        // (wherever it is now: by its track's number, a track moved, added or deleted before it ended
        // Hot-Swap, and the preset went on the selected track - #1717)
        let Some((tr, i)) = self.song.chain_place(uid) else {
            self.hot_swap = None;
            // (grouped since: nothing is added - put on the track, an instrument took the place of the
            // whole rack the one being swapped is in - #1817)
            let Some(old) = self.song.find_device(uid) else { return false };
            self.status = format!("Hot-swap has ended: {} is in a rack now. Nothing was added.", old.display_name());
            return true;
        };
        let Some(t) = self.song.track_mut(tr) else { return false };
        let (old, name) = (t.devices[i].display_name(), d.display_name());
        // (one of the same kind only - an instrument for an instrument, a MIDI effect for a
        // MIDI effect, an effect for an effect - so the chain keeps the interface's rules; and
        // never on a frozen track)
        if t.frozen.is_some() || d.role() != t.devices[i].role() {
            self.status = if t.frozen.is_some() {
                format!("{} is frozen: unfreeze it to change its devices.", t.name)
            } else {
                format!("Hot-swap replaces {old} with a device of the same kind: drop {name} on the track instead.")
            };
            return true;
        }
        let new_uid = d.uid;
        // (the lanes, clip envelopes and modulators aimed at the device swapped out go with it:
        // left aimed at a device that was gone, they were kept and saved - #721)
        let gone = crate::model::device_uids_deep(&t.devices[i]);
        t.devices[i] = d;
        crate::model::forget_devices(t, &gone);
        // hot-swap stays on for the new device, so presets can be tried one after another
        self.hot_swap = Some(new_uid);
        if self.sel.track() != tr {
            self.sel.set_track(tr);
        }
        self.sel.set_device(Some(i));
        self.status = format!("Swapped {old} for {name}");
        self.changed();
        true
    }

    /// Puts a device on the track a drop (or a double-click in the browser) means. Instruments
    /// go on MIDI tracks, taking the place of the instrument there, after the MIDI effects;
    /// MIDI effects go in front of the instrument; audio effects at the end. The empty space
    /// makes a new track of the right kind. The track's arm is left alone.
    pub fn place_device(&mut self, d: Device, target: DropTarget) {
        let name = d.display_name();
        let midi_track = |s: &Song, i: usize| s.tracks.get(i).is_some_and(|t| t.kind == TrackKind::Midi);
        let midi_fx = d.role() == crate::model::DeviceRole::MidiEffect;
        let r = if d.is_instrument() {
            match target {
                DropTarget::Track(TrackRef::Track(i)) | DropTarget::Slot(i, _) | DropTarget::ArrLane(i, _) if midi_track(&self.song, i) => TrackRef::Track(i),
                // like the original: an instrument dropped on an audio track does nothing
                DropTarget::Track(_) | DropTarget::Slot(..) | DropTarget::ArrLane(..) => {
                    self.status = format!("{name} is an instrument: drop it on a MIDI track, or in the empty space for a new one.");
                    return;
                }
                DropTarget::Chain => match self.sel.track() {
                    TrackRef::Track(i) if midi_track(&self.song, i) => TrackRef::Track(i),
                    _ => TrackRef::Track(self.insert_track(TrackKind::Midi)),
                },
                DropTarget::NewTrack | DropTarget::NewTrackRow(_) | DropTarget::NewTrackAt(_) => TrackRef::Track(self.insert_track_at_end(TrackKind::Midi)),
            }
        } else {
            match target {
                DropTarget::Track(r) => r,
                DropTarget::Slot(i, _) | DropTarget::ArrLane(i, _) => TrackRef::Track(i),
                DropTarget::Chain => self.sel.track(),
                DropTarget::NewTrack | DropTarget::NewTrackRow(_) | DropTarget::NewTrackAt(_) => TrackRef::Track(self.insert_track_at_end(if midi_fx { TrackKind::Midi } else { TrackKind::Audio })),
            }
        };
        // (a frozen track's devices come back as they were at Unfreeze: one added now would be
        // lost without a word)
        if let Some(t) = self.song.track(r).filter(|t| t.frozen.is_some()) {
            self.notify(&format!("{} is frozen: unfreeze it to change its devices.", t.name));
            return;
        }
        // what the engine plays as instruments on that track: a hosted plug-in whose description
        // isn't known here (not scanned in this session, or hosting off) still counts, so the new
        // instrument replaces it instead of landing behind it unheard
        let playing_instruments = if d.is_instrument() {
            let uid = self.song.track(r).map(|t| t.uid).unwrap_or(0);
            self.engine.lock().instrument_uids(uid)
        } else {
            vec![]
        };
        let Some(tr) = self.song.track_mut(r) else { return };
        if midi_fx && tr.kind != TrackKind::Midi {
            self.status = format!("{name} is a MIDI effect: drop it on a MIDI track.");
            return;
        }
        // (where the app's one rule puts it - `Track::put_device`, which MCP and Convert use too;
        // what aimed at an instrument it replaces goes with it - #721, #938)
        let instrument = d.is_instrument();
        if let Err(why) = tr.put_device(d, None, &playing_instruments) {
            self.status = why;
            return;
        }
        if instrument {
            // a track still called "N MIDI" takes the instrument's name
            if let TrackRef::Track(ti) = r
                && tr.kind == TrackKind::Midi
                && crate::model::is_default_name(&tr.name) {
                    tr.name = format!("{} {}", ti + 1, name);
                }
            self.status = format!("Loaded {name} on {}", tr.name);
            // the track that gets a sound becomes the selected one: while selected (and no
            // other track is armed) it records from the keyboard and shows record circles in
            // its empty slots - the automatic arm - without its Arm button being switched on
            // (the person's note, round 106: dropping things used to arm the track for good)
            self.sel.set_track(r);
        } else {
            self.status = format!("Added {name} to {}", tr.name);
        }
        self.sel.set_track(r);
        self.detail = DetailMode::Devices;
        self.changed();
    }

    /// How long, in beats, the clip a dragged browser item makes would be: a library clip's
    /// length, a sample's at the tempo its name gives or the Set's (as `add_item` makes it);
    /// None for items that make no clip. A sample is read once per drag.
    pub(crate) fn drag_clip_beats(&mut self, item: &BrowserItem) -> Option<f64> {
        match item {
            BrowserItem::Clip(i) => self.lib_clips.get(*i).map(|c| c.2.length),
            BrowserItem::Sample(p) => {
                let secs = match &self.drag_len_cache {
                    Some((q, s)) if q == p => *s,
                    _ => {
                        let s = crate::model::load_audio(&p.to_string_lossy()).map(|d| d.seconds()).unwrap_or(0.0);
                        self.drag_len_cache = Some((p.clone(), s));
                        s
                    }
                };
                let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let bpm = crate::model::bpm_from_name(&name).unwrap_or(self.song.tempo);
                (secs > 0.0).then(|| (secs * bpm / 60.0).max(0.25))
            }
            _ => None,
        }
    }

    pub fn add_item(&mut self, item: &BrowserItem, target: DropTarget) {
        // a sample or a clip never goes onto a frozen track (Unfreeze put its old clips back and
        // the new one was lost) or a group track (which holds no clips, and never drew it):
        // dropped or double-clicked, as dragging a clip there is refused - #669
        if matches!(item, BrowserItem::Sample(_) | BrowserItem::Clip(_))
            && let DropTarget::Track(TrackRef::Track(ti)) | DropTarget::Slot(ti, _) | DropTarget::ArrLane(ti, _) = target
            && let Some(why) = self.no_clips_here(ti) {
                self.notify(&why);
                return;
            }
        // (samples, presets, kits and clips read from files: the full check before the engine
        // has them)
        self.outside_edit = true;
        // with hot-swap on, a device loaded from the browser (double-click or Enter) takes the
        // place of the device being swapped
        if self.hot_swap.is_some() && matches!(target, DropTarget::Chain)
            && let Some(d) = self.device_from_item(item)
                && self.hot_swap_with(d) {
                    return;
                }
        // instruments, kits, effects, hosted plug-ins and saved presets: make the device, then place it
        if matches!(item, BrowserItem::Instrument(_) | BrowserItem::Drum(_) | BrowserItem::Kit(_) | BrowserItem::Effect(_) | BrowserItem::EffectPreset(_) | BrowserItem::DevicePreset(_) | BrowserItem::Plugin { .. }) {
            if let Some(d) = self.device_from_item(item) {
                self.place_device(d, target);
            }
            return;
        }
        match item {
            BrowserItem::Plugin { .. } => {}
            // (handled above)
            BrowserItem::DevicePreset(_) => {}
            BrowserItem::Template(i) => {
                self.request(Pending2::Template(*i));
            }
            BrowserItem::Tuning(i) => {
                // the Set plays in this tuning (from its key); equal temperament clears it
                let name = TUNINGS.get(*i).map(|t| t.0).unwrap_or("");
                self.song.tuning = if *i == 0 { String::new() } else { name.to_string() };
                self.song.tuning_cents.clear();
                self.song.tuning_scale.clear();
                self.status = format!("The Set now plays in {name}, from {}", ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][(self.song.key % 12) as usize]);
                self.changed();
            }
            BrowserItem::TuningFile(p) => match crate::library::load_scala_scale(p) {
                Ok((_, scale)) => {
                    let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    self.song.tuning = name.clone();
                    // a twelve-note tuning with a 1200-cent octave stays a twelve-note tuning;
                    // any other plays as a scale of its own, one step per key from the Set's key
                    if scale.len() == 12 && (scale[11] - 1200.0).abs() <= 0.5 {
                        self.song.tuning_scale.clear();
                        self.song.tuning_cents = (0..12).map(|k| if k == 0 { 0.0 } else { scale[k - 1] - 100.0 * k as f32 }).collect();
                        self.status = format!("The Set now plays in {name}");
                    } else {
                        self.song.tuning_cents.clear();
                        self.song.tuning_scale = scale.clone();
                        self.status = format!("The Set now plays in {name}: {} notes to its {:.0}-cent repeat, one per key from the Set's key", scale.len(), scale.last().copied().unwrap_or(1200.0));
                    }
                    self.changed();
                }
                Err(e) => self.notify(&e),
            },
            BrowserItem::TemplateTrack(i, k) => {
                // one track of a template, with its devices, mixer and clips, comes into this Set
                // (after the track it was dropped on, or the selected one)
                let src = crate::model::template_song(*i);
                let Some(mut t) = src.tracks.get(*k).cloned() else { return };
                // fresh ids; modulators and automation keep pointing at the right copies
                // (inside racks too: `renew_device_ids`)
                let from = t.uid;
                t.uid = self.song.uid();
                self.song.renew_copy_ids(&mut t, from);
                t.is_group = false;
                t.frozen = None;
                t.each_clip_mut(&mut |c| self.own_groove(c, &src.groove_pool));
                // (after the track it was dropped on, placed as a new track is - #674)
                let (at, parent) = self.place_after(match target {
                    DropTarget::Track(TrackRef::Track(ti)) | DropTarget::Slot(ti, _) | DropTarget::ArrLane(ti, _) => Some(ti),
                    _ => match self.sel.track() {
                        TrackRef::Track(ti) => Some(ti),
                        _ => None,
                    },
                });
                t.group = parent;
                let name = t.name.clone();
                self.song.moving_tracks(|s| s.tracks.insert(at, t));
                self.song.fix();
                self.sel.set_track(TrackRef::Track(at));
                self.detail = DetailMode::Devices;
                self.status = format!("Added the track {name} from {}", TEMPLATES.get(*i).copied().unwrap_or("a template"));
                self.changed();
            }
            BrowserItem::SetFile(p) => {
                self.request(Pending2::OpenPath(p.clone()));
            }
            BrowserItem::Groove(_) | BrowserItem::UserGroove(_) => {
                // a groove goes into the Set's Groove Pool and the selected MIDI clip plays with
                // it (its notes stay as written; Commit in the clip panel makes it permanent)
                let g = match item {
                    BrowserItem::Groove(i) => match GROOVES.get(*i) {
                        Some(&(n, grid, pct)) => crate::model::swing_groove(n, grid, pct),
                        None => return,
                    },
                    BrowserItem::UserGroove(p) => match crate::library::load_groove(p) {
                        Ok(g) => g,
                        Err(e) => {
                            self.notify(&e);
                            return;
                        }
                    },
                    _ => return,
                };
                let name = g.name.clone();
                let gi = self.add_to_groove_pool(g);
                match self.sel.clip().filter(|s| self.clip_ref(*s).is_some_and(|c| !c.is_audio())) {
                    Some(sel) => {
                        self.assign_groove(sel, Some(gi));
                        let cname = self.clip_ref(sel).map(|c| c.name.clone()).unwrap_or_default();
                        self.status = format!("{cname} now plays with the groove {name}");
                    }
                    None => self.status = format!("Added {name} to the Groove Pool. Select a MIDI clip and pick it in the clip's Groove chooser."),
                }
            }
            BrowserItem::Clip(i) => {
                let Some((_, _, mut clip)) = self.lib_clips.get(*i).cloned() else { return };
                // (each drop a clip of its own: the same id twice would renumber one already
                // in the Set - perhaps the one playing)
                clip.id = crate::model::new_clip_id();
                let midi_track = |s: &Song, i: usize| s.tracks.get(i).map(|t| t.kind == TrackKind::Midi).unwrap_or(false);
                let ti = match target {
                    DropTarget::Slot(i, _) | DropTarget::ArrLane(i, _) | DropTarget::Track(TrackRef::Track(i)) if midi_track(&self.song, i) => i,
                    DropTarget::Chain => match self.sel.track() {
                        TrackRef::Track(i) if self.clip_home(i, TrackKind::Midi) => i,
                        _ => self.insert_track(TrackKind::Midi),
                    },
                    DropTarget::NewTrack | DropTarget::NewTrackRow(_) | DropTarget::NewTrackAt(_) => self.insert_track_at_end(TrackKind::Midi),
                    _ => self.insert_track(TrackKind::Midi),
                };
                clip.color = self.song.tracks[ti].color;
                let at = match target {
                    DropTarget::ArrLane(_, beat) | DropTarget::NewTrackAt(beat) => Some(beat),
                    _ => None,
                };
                if !self.place_dropped_clip(ti, clip, at, target) {
                    return;
                }
                self.sel.set_track(TrackRef::Track(ti));
                if self.song.tracks[ti].devices.is_empty() {
                    self.status = "Clip added. Load an instrument on this track to hear it.".into();
                }
                self.changed();
            }
            // (devices of every kind are placed above, by place_device)
            BrowserItem::Instrument(_) | BrowserItem::Drum(_) | BrowserItem::Kit(_) | BrowserItem::Effect(_) | BrowserItem::EffectPreset(_) => {}
            BrowserItem::Sample(p) => {
                let data = match load_audio(&p.to_string_lossy()) {
                    Ok(d) => d,
                    Err(e) => {
                        self.status = e;
                        return;
                    }
                };
                let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                // warped from the start, at the tempo its name gives or the Set's
                let bpm = crate::model::bpm_from_name(&name).unwrap_or(self.song.tempo);
                let beats = data.seconds() * bpm / 60.0;
                // a Sampler on the chain takes the sample
                if let DropTarget::Chain = target
                    && let Some(tr) = self.song.track_mut(self.sel.track()) {
                        // a Cycle Blend takes it as source A, then B (a third replaces B)
                        if let Some(d) = tr.devices.iter_mut().find(|d| d.kind == "cycle_blend") {
                            let z = crate::model::Zone::whole(AudioRef { path: p.to_string_lossy().into(), data: Some(data) }, 60);
                            let slot = if d.zones.len() < 2 { d.zones.push(z); d.zones.len() - 1 } else { d.zones[1] = z; 1 };
                            self.status = format!("Cycle Blend: {name} is source {}", if slot == 0 { "A" } else { "B" });
                            self.changed();
                            return;
                        }
                        // a Multi Sampler takes it as one more zone
                        if let Some(d) = tr.devices.iter_mut().find(|d| d.kind == "multi_sampler") {
                            d.zones.push(crate::zoneview::new_zone(AudioRef { path: p.to_string_lossy().into(), data: Some(data) }));
                            self.status = format!("Multi Sampler: {name} added as zone {}", d.zones.len());
                            self.changed();
                            return;
                        }
                        if let Some(d) = tr.devices.iter_mut().find(|d| d.kind == "sampler" || d.kind == "convolution" || d.kind == "drum_sampler" || crate::grain::is_grain(&d.kind)) {
                            d.sample = Some(AudioRef { path: p.to_string_lossy().into(), data: Some(data) });
                            self.status = format!("Sampler now plays {name}");
                            self.changed();
                            return;
                        }
                    }
                let audio_track = |s: &Song, i: usize| s.tracks.get(i).map(|t| t.kind == TrackKind::Audio).unwrap_or(false);
                // like the original: an empty MIDI track (no devices, no clips) turns into an audio
                // track when a sample is dropped on it; a MIDI track with content refuses the sample
                let empty_midi = |s: &Song, i: usize| s.tracks.get(i).is_some_and(Track::is_empty_midi);
                let ti = match target {
                    DropTarget::Slot(i, _) | DropTarget::ArrLane(i, _) | DropTarget::Track(TrackRef::Track(i)) if audio_track(&self.song, i) => i,
                    DropTarget::Slot(i, _) | DropTarget::ArrLane(i, _) | DropTarget::Track(TrackRef::Track(i)) if empty_midi(&self.song, i) => {
                        self.song.tracks[i].kind = TrackKind::Audio;
                        self.song.tracks[i].monitor = 1;
                        i
                    }
                    DropTarget::Track(_) | DropTarget::Slot(..) | DropTarget::ArrLane(..) => {
                        self.status = format!("{name} is a sample: drop it on an audio track (or an empty MIDI track), or in the empty space for a new one.");
                        return;
                    }
                    DropTarget::Chain => match self.sel.track() {
                        TrackRef::Track(i) if self.clip_home(i, TrackKind::Audio) => i,
                        _ => self.insert_track(TrackKind::Audio),
                    },
                    DropTarget::NewTrack | DropTarget::NewTrackRow(_) | DropTarget::NewTrackAt(_) => self.insert_track_at_end(TrackKind::Audio),
                };
                let color = self.song.tracks[ti].color;
                let clip = Clip { audio: Some(AudioRef { path: p.to_string_lossy().into(), data: Some(data) }), warp: true, warp_bpm: bpm, ..Clip::midi(&name, color, beats.max(0.25)) };
                // (in the empty band under the tracks too: the sample went into a Session slot of
                // the new track, out of sight - #1149)
                let at = match target {
                    DropTarget::ArrLane(_, beat) | DropTarget::NewTrackAt(beat) => Some(beat),
                    _ => None,
                };
                if !self.place_dropped_clip(ti, clip, at, target) {
                    return;
                }
                // a track that still has its default name takes the sample's name, like the original
                self.name_track_after(ti, &name);
                self.sel.set_track(TrackRef::Track(ti));
                self.status = format!("Added {name}");
                self.changed();
            }
        }
    }

    /// The slot of track `ti` a dropped clip or sample goes into: the row it was dropped on
    /// (a slot, or the row of the new-track space) when there is one and it is empty; else the
    /// first empty slot after it, else any empty one, else a new scene. A filled slot is never
    /// written over - a recorded clip there was lost without a word - and the drop says where
    /// it went (#722).
    fn slot_for_drop(&mut self, ti: usize, target: DropTarget) -> usize {
        let want = match target {
            DropTarget::Slot(_, s) | DropTarget::NewTrackRow(s) => Some(s).filter(|s| *s < self.song.scenes.len()),
            _ => None,
        };
        let slots = &self.song.tracks[ti].slots;
        let empty = |s: usize| slots.get(s).is_some_and(|c| c.is_none());
        let found = match want {
            Some(s) if empty(s) => Some(s),
            Some(s) => (s + 1..slots.len()).find(|&k| empty(k)).or_else(|| (0..s).find(|&k| empty(k))),
            None => (0..slots.len()).find(|&k| empty(k)),
        };
        let slot = match found {
            Some(s) => s,
            None => self.append_scene(),
        };
        if let Some(w) = want
            && w != slot {
                self.notify(&format!("Scene {}'s slot holds a clip: it went into scene {}", w + 1, slot + 1));
            }
        slot
    }

    pub fn set_sample_dir(&mut self, d: PathBuf) {
        let mut files = vec![];
        fn walk(dir: &std::path::Path, depth: u32, out: &mut Vec<PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if depth < 2 {
                        walk(&p, depth + 1, out);
                    }
                } else if p.extension().map(|x| crate::model::is_audio_ext(x.to_string_lossy().to_lowercase().as_str())).unwrap_or(false) && out.len() < 800 {
                    out.push(p);
                }
            }
        }
        walk(&d, 0, &mut files);
        files.sort();
        self.sample_files = files;
        self.sample_dir = Some(d);
    }

    /// A keyboard's other messages (pitch bend, mod wheel, sustain pedal, pressure) go to the
    /// tracks its notes would play.
    /// `mpe`: its port speaks MPE now (its member channels are per-note expression).
    pub fn live_midi(&mut self, msg: [u8; 3], mpe: bool) {
        let targets = self.live_targets();
        let mut rt = self.engine.lock();
        // (with its place among the live notes queued so far: it reaches the instruments there)
        let at = rt.live.len();
        for uid in targets {
            rt.live_midi.push((uid, msg, mpe, at));
        }
    }

    /// Port `name`'s MPE state (src/midi_in.rs `MpeIn`): made at its first message, on when the
    /// port announced MPE before (Settings remembers it by name).
    fn mpe_port(&mut self, name: &str) -> &mut crate::midi_in::MpeIn {
        let announced = self.prefs.mpe_ports.iter().any(|n| n == name);
        self.mpe_ports.entry(name.to_string()).or_insert_with(|| crate::midi_in::MpeIn::new(announced))
    }

    /// A control message from MIDI port `port` (`name`) for its MPE state: the expression it
    /// changes goes to the live notes sounding on those channels (by their ids, to the tracks
    /// they started on), and All Notes Off ends the notes it covers. An announcement (or its
    /// withdrawal) is remembered by the port's name.
    fn mpe_control(&mut self, port: usize, name: &str, raw: [u8; 3]) {
        let mode = self.prefs.mpe_input;
        let st = self.mpe_port(name);
        let before = st.announced;
        let out = st.control(raw, mode);
        let now = st.announced;
        if before != now {
            self.prefs.mpe_ports.retain(|n| n != name);
            if now {
                self.prefs.mpe_ports.push(name.to_string());
            }
            self.prefs.save();
        }
        if !out.expr.is_empty() {
            let mut rt = self.engine.lock();
            for (ch, note, lane, value) in out.expr {
                if let Some(n) = self.live_notes.iter().find(|n| n.key == (port, ch, note)) {
                    for uid in &n.routes {
                        rt.queue_note_expr((*uid, n.id, note, lane, value));
                    }
                }
            }
        }
        for (ch, note) in out.ended {
            self.live_key((port, ch, note), false, 0, &[]);
        }
    }

    /// Rescan MIDI Inputs: what is plugged in now, without a restart.
    pub fn rescan_midi(&mut self) {
        crate::midi_in::MidiIn::reopen(&mut self.midi_in);
        self.midi_rescanned();
    }

    /// MIDI inputs opened again (Rescan): port numbers may differ now, so the notes they had
    /// down are let go, and each port's MPE state starts again (on for the ports that announced
    /// MPE before).
    pub fn midi_rescanned(&mut self) {
        let keys: Vec<(usize, u8, u8)> = self.live_notes.iter().filter(|n| n.key.0 != KEYS_PORT).map(|n| n.key).collect();
        for k in keys {
            self.live_key(k, false, 0, &[]);
        }
        self.mpe_ports.clear();
        self.midi_held.clear();
        // (the port numbers can point at other devices now, and every port's stamps start again:
        // the clock is followed afresh - #999)
        self.clock_follow.reset();
    }
    /// The tracks live input plays: Monitor In, or Auto and armed; else the selected MIDI track.
    fn live_targets(&self) -> Vec<u64> {
        let mut targets: Vec<u64> = self.song.tracks.iter().filter(|t| t.kind == TrackKind::Midi && (t.monitor == 0 || (t.monitor == 1 && t.arm))).map(|t| t.uid).collect();
        if targets.is_empty()
            && let Some(t) = self.song.track(self.sel.track())
                && t.kind == TrackKind::Midi && t.monitor != 2 {
                    targets.push(t.uid);
                }
        targets
    }

    /// Every live note held now ends (its note-off sent where its note-on went), as if each key
    /// were let go: for MIDI Map mode, which then takes the keys' own note-offs (#677).
    pub(crate) fn release_live_notes(&mut self) {
        let held: Vec<(usize, u8, u8)> = self.live_notes.iter().map(|n| n.key).collect();
        for key in held {
            self.live_key(key, false, 0, &[]);
        }
        self.midi_held.clear();
    }

    /// A note from the computer keyboard (or a key let go by the stuck-note check).
    pub fn live_note(&mut self, pitch: u8, on: bool, vel: u8) {
        self.live_key((KEYS_PORT, 0, pitch), on, vel, &[]);
    }

    /// A live note by its key (MIDI port, channel, pitch): the note gets an id of its own at its
    /// note-on, which its note-off and expression carry to the instrument; the note-off goes
    /// where its note-on went (the selected track may have changed since), and a note-on and
    /// the expression it starts with (`start`: lane, value) reach the engine under one lock, so
    /// they always land in the same block.
    pub fn live_key(&mut self, key: (usize, u8, u8), on: bool, vel: u8, start: &[(usize, f32)]) {
        self.midi_in_at = self.ui_now;
        let pitch = key.2;
        // Monitor "In" always hears the keyboard, "Auto" when armed, "Off" never
        let (targets, id) = if on {
            // (the same key down again without its note-off: that note ends first)
            if self.live_notes.iter().any(|n| n.key == key) {
                self.live_key(key, false, 0, &[]);
            }
            self.next_note_id = if self.next_note_id + 1 >= 0x8000_0000 { 1 } else { self.next_note_id + 1 };
            // (a note-off lost on the way can't make this grow without end: past 256 notes down
            // the oldest is let go - sent its note-off, not just forgotten)
            if self.live_notes.len() >= 256 {
                let oldest = self.live_notes[0].key;
                self.live_key(oldest, false, 0, &[]);
            }
            let note = LiveNote { key, id: self.next_note_id, routes: self.live_targets() };
            let out = (note.routes.clone(), note.id);
            self.live_notes.push(note);
            out
        } else {
            // by its key; else (a key whose note-on came another way) the oldest of the pitch
            let k = self.live_notes.iter().position(|n| n.key == key).or_else(|| self.live_notes.iter().position(|n| n.key.2 == pitch));
            match k {
                Some(i) => {
                    let n = self.live_notes.remove(i);
                    (n.routes, n.id)
                }
                None => (self.live_targets(), 0),
            }
        };
        let mut rt = self.engine.lock();
        for uid in &targets {
            rt.live.push(LiveEv { track: *uid, on, pitch, vel, id });
            for &(lane, value) in start {
                rt.queue_note_expr((*uid, id, pitch, lane, value));
            }
        }
        // (where the song is that they hear: the engine is ahead of it by Delay Compensation's wait;
        // `wait`: what is left of a count-in, recording begins after it - #1370)
        let (crate::engine::Heard { clock, beat, wait }, playing) = (rt.heard(), rt.playing);
        drop(rt);
        // everything played is remembered for Capture MIDI, even when not recording
        // (and with a steady stamp: the two clocks mixed across a Play or Stop gave a held
        // note thousands of beats, or none - #678)
        self.capture_buf.push((playing.then_some(beat), pitch, on, vel, self.idle_secs(), id));
        if self.capture_buf.len() > 4000 {
            self.capture_buf.drain(..1000);
        }
        // (the notes being recorded are kept by the live note's own id: by pitch, two held notes
        // of one pitch on different channels or ports were one - the second's note-on took the
        // first's place - #676; a note-off whose note-on came another way finds its pitch)
        if self.record && playing {
            let rec_key = if id != 0 { Some(id) } else { self.rec_notes.iter().find(|(_, v)| v.3 == pitch).map(|(k, _)| *k) };
            if on {
                self.rec_notes.insert(id, (clock + wait, beat + wait, vel, pitch));
            } else if let Some(note) = rec_key.and_then(|k| self.rec_notes.remove(&k)) {
                self.record_played(&targets, note, clock);
            }
        }
    }

    /// The notes of keys still down, recorded up to now as if they were let go here (they sound
    /// on until they are).
    pub(crate) fn record_held_notes(&mut self) {
        let mut held: Vec<_> = std::mem::take(&mut self.rec_notes).into_iter().collect();
        let (clock, playing) = {
            let rt = self.engine.lock();
            (rt.heard().clock, rt.playing)
        };
        if !self.record || !playing {
            return;
        }
        held.sort_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)));
        for (id, note) in held {
            let routes = self.live_notes.iter().find(|n| n.id == id).map_or_else(|| self.live_targets(), |n| n.routes.clone());
            self.record_played(&routes, note, clock);
        }
    }

    /// A note played on the tracks `heard` (as `rec_notes` holds it) and let go at `clock`: into
    /// the tracks that record, unless it began outside the punch points or was let go again in the
    /// count-in.
    fn record_played(&mut self, heard: &[u64], (c0, b0, vel, pitch): (f64, f64, u8, u8), clock: f64) {
        let (ls, le) = (self.song.loop_start, self.song.loop_start + self.song.loop_len);
        if clock < c0 || (self.punch_in && b0 < ls) || (self.punch_out && b0 >= le) {
            return;
        }
        // (only armed tracks record - or, while none is, the selected one: a track that
        // only monitors the keyboard (Monitor In) hears it but keeps its clips, #782)
        let any_armed = self.song.tracks.iter().any(|t| t.arm);
        let rec: Vec<u64> = heard
            .iter()
            .copied()
            .filter(|u| self.song.tracks.iter().position(|t| t.uid == *u).is_some_and(|ti| self.song.tracks[ti].arm || (!any_armed && self.sel.track() == TrackRef::Track(ti))))
            .collect();
        self.record_note(&rec, pitch, c0, b0, (clock - c0).max(0.05), vel);
    }

    /// Insert Take Lane: an empty take lane on the selected track, the take lanes shown.
    pub fn insert_take_lane(&mut self) {
        let TrackRef::Track(ti) = self.sel.track() else {
            self.notify("Select a track for the take lane");
            return;
        };
        let Some(t) = self.song.tracks.get_mut(ti) else { return };
        if t.is_group {
            self.notify("A group track has no takes of its own");
            return;
        }
        let k = t.new_take_lane();
        let name = t.takes[k].name.clone();
        self.status = format!("{name} added under {}: record into it, or drag across a take to comp it into the track", t.name);
        self.changed();
    }

    /// Delete Take Lane: take lane `k` of track `ti` goes; a pass being recorded keeps going
    /// into its own take, now one place up when it was below the deleted one (it went into
    /// another take, or split - #785), and starts a new one when its own was deleted.
    pub(crate) fn delete_take_lane(&mut self, ti: usize, k: usize) {
        let Some(t) = self.song.tracks.get_mut(ti) else { return };
        if k >= t.takes.len() {
            return;
        }
        t.takes.remove(k);
        let uid = t.uid;
        match self.take_pass.get(&uid).copied() {
            Some(p) if p == k => {
                self.take_pass.remove(&uid);
            }
            Some(p) if p > k => {
                self.take_pass.insert(uid, p - 1);
            }
            _ => {}
        }
        self.changed();
    }

    /// Show Take Lanes on the selected track (on or off).
    pub fn toggle_take_lanes(&mut self) {
        if let TrackRef::Track(ti) = self.sel.track()
            && let Some(t) = self.song.tracks.get_mut(ti) {
                t.show_takes = !t.show_takes;
                self.changed();
            }
    }

    /// Writes a played note into the clip each armed track is playing, or into the arrangement.
    fn record_note(&mut self, targets: &[u64], pitch: u8, mut clock0: f64, mut beat0: f64, len: f64, vel: u8) {
        let bars = self.song.bar_lines();
        // record quantization: pull note starts onto the grid chosen in Preferences
        let q = self.prefs.record_quant;
        let played = (clock0, clock0 + len);
        let mut wrote = false;
        if q > 0.0 {
            clock0 = (clock0 / q).round() * q;
            // (in the Arrangement onto the lines drawn there - #1282)
            beat0 = self.song.note_lines(q).nearest(beat0);
        }
        for uid in targets {
            let Some(ti) = self.song.tracks.iter().position(|t| t.uid == *uid) else { continue };
            if self.clips_locked(ti).is_some() {
                continue;
            }
            let tv = self.rv.tracks.get(uid).cloned().unwrap_or_default();
            if let Some(ps) = tv.playing {
                if let Some(Some(clip)) = self.song.tracks[ti].slots.get_mut(ps.slot) {
                    let l = clip.length.max(0.25);
                    // (where the clip is in itself: its start marker and loop count - the
                    // elapsed time alone put notes elsewhere, or where they're never heard - #544)
                    let start = crate::model::clip_pos(clip, (clock0 - ps.origin).max(0.0)).min(crate::model::clip_end(clip) - 1.0 / 64.0).max(0.0);
                    let len = len.min(l);
                    let at = (*uid, ps.slot);
                    if !self.overdub {
                        // overdub off: the new take replaces whatever it plays over - what was
                        // there before, not the notes just played with it: a chord or a legato
                        // phrase kept only the note let go last (#1262)
                        let mine = |n: &Note| {
                            let key = RecNote::key(n);
                            self.rec_pass.iter().any(|r| r.at == at && r.note == key && ((r.played.0 < played.1 && played.0 < r.played.1) || (r.played.0 - played.0).abs() < l / 2.0))
                        };
                        clip.notes.retain(|n| n.start + n.len <= start || n.start >= start + len || mine(n));
                    }
                    let note = Note { pitch, start, len, vel, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
                    // (those of earlier rounds of the clip are never asked for again)
                    self.rec_pass.retain(|r| r.at != at || played.0 - r.played.1 < l);
                    self.rec_pass.push(RecNote { at, note: RecNote::key(&note), played });
                    clip.notes.push(note);
                    wrote = true;
                }
            } else if !tv.arr_off {
                wrote = true;
                let tr = &mut self.song.tracks[ti];
                let color = tr.color;
                record_into(&mut tr.arrangement, color, &bars, beat0, pitch, len, vel);
                // take lanes showing: this pass's notes also go into a take of their own, its
                // part of the timeline comped from it
                if tr.show_takes {
                    let lane = match self.take_pass.get(uid) {
                        Some(&k) if k < tr.takes.len() => k,
                        _ => {
                            let k = tr.new_take_lane();
                            self.take_pass.insert(*uid, k);
                            k
                        }
                    };
                    record_into(&mut tr.takes[lane].clips, color, &bars, beat0, pitch, len, vel);
                    let end = beat0 + len;
                    for (k, l) in tr.takes.iter_mut().enumerate() {
                        l.comped = crate::model::ranges_without(&l.comped, beat0, end);
                        if k == lane {
                            l.comped = crate::model::ranges_with(&l.comped, beat0, end);
                        }
                    }
                }
            }
        }
        // (no track recorded it: no edit, no undo step - #1274)
        if wrote {
            self.changed();
        }
    }

    // -------------------------------------------------------------- files

    /// What keeps a request made during a drag waiting after the release: a question or a modal
    /// step open - "Save changes?", recovery, a name being typed, Export, Settings, an
    /// assistant's Allow / Deny - or a file picker open or about to show (Open then Quit must not
    /// run under it). Tool windows (Undo History, the Manual, Lessons, Files) don't.
    pub fn queue_blocked(&self) -> bool {
        self.pending.is_some() || self.recover.is_some() || self.renaming.is_some() || self.show_export || self.show_prefs || self.file_dialog_busy() || !self.mcp.pending.is_empty()
    }

    /// New, Open and Quit go through here: with unsaved changes the "Save changes?" prompt comes first.
    pub fn request(&mut self, a: Pending2) {
        // (what is being recorded goes into the Set first, so the question counts it - #1265)
        self.finish_recording();
        self.write_unsaved_takes();
        if (self.modified && self.prefs.ask_save_on_close || self.takes_without_file() > 0) && self.screenshot.is_none() {
            self.pending = Some(a);
        } else {
            self.do_action(a);
        }
    }

    /// The window asked to close: held while the Set is unsaved, for the question.
    fn window_closing(&mut self, ctx: &egui::Context) {
        let goes = self.allow_close || self.screenshot.is_some();
        let asked = ctx.input(|i| i.viewport().close_requested()) && !goes;
        if asked {
            // (as `request` does - #1265)
            self.finish_recording();
            self.write_unsaved_takes();
        }
        let unsaved = asked && (self.modified && self.prefs.ask_save_on_close || self.takes_without_file() > 0);
        if craft_quit::intercept_close(ctx, unsaved) {
            self.pending = Some(Pending2::Quit);
        } else if asked {
            self.do_action(Pending2::Quit);
        }
    }

    pub fn do_action(&mut self, a: Pending2) {
        match a {
            Pending2::New => self.new_set(),
            Pending2::Open => self.open_dialog(),
            Pending2::OpenPath(p) => self.open_path(&p),
            Pending2::Showcase => self.load_showcase(),
            Pending2::Demo3 => {
                self.replace_song(crate::demo_song3::song(), None);
                self.notify("3-Minute Demo Song loaded: press Space to play the arrangement, or launch its eight scenes one by one.");
            }
            Pending2::Template(i) => {
                if i == 1 {
                    self.load_demo();
                } else {
                    self.replace_song(template_song(i), None);
                    self.notify(&format!("New Set from template: {}", TEMPLATES.get(i).copied().unwrap_or("Default")));
                }
            }
            Pending2::Quit => {
                // a normal close leaves no copy to recover; the store's lock goes with it
                if let Some(store) = self.recovery.take() {
                    let _ = store.discard(AUTOSAVE_DOC);
                }
                self.prefs.save();
                self.allow_close = true;
                // (a Set double-clicked from now on opens in an AbleCraft of its own - #1095)
                crate::single::closing();
            }
        }
    }

    fn replace_song(&mut self, s: Song, path: Option<PathBuf>) {
        // (a script still running works on a copy of the Set before: its result would replace
        // this one, under this one's file name - #1139)
        self.script_stop_because("Stopped: another Set was opened.");
        // (a Set still loading on a worker came too late: this one wins - #799)
        self.set_gen += 1;
        // (an open Rename dialog holds what it renames by number: it would rename something in
        // the next Set - #1176)
        self.renaming = None;
        self.renaming_gen = None;
        // (menu actions waiting for the frame's end named the old Set's tracks and scenes)
        self.later.clear();
        // (lane heights, shown automation lanes and peak holds are kept by track id, which the
        // next Set reuses: they start afresh - its own folded heights are put in below - #539)
        self.lane_h.clear();
        self.auto_show.clear();
        self.peak_hold.clear();
        self.rides.clear();
        // (takes of the Set before that couldn't be written yet: they kept this one asking to be
        // saved - #1613. Those on the clipboard can still be pasted here, and are kept - #1815)
        let mut copied = HashSet::new();
        if let (false, Some(cb)) = (self.unsaved_takes.is_empty(), &mut self.clipboard) {
            cb.audio_refs_mut(&mut |a| {
                copied.insert(PathBuf::from(&a.path));
            });
        }
        self.unsaved_takes.retain(|(p, _)| copied.contains(p));
        self.take_note = None;
        self.song = s;
        self.route_snapshot = None;
        // (what is on the clipboard goes by its numbers and tags in another Set, as it always did)
        self.copied_from = None;
        // (a Set from anywhere: unique ids, and every note and point checked once, as it comes in)
        self.song.fix();
        self.song.sanitize();
        self.committed = self.song.clone();
        self.undo.clear();
        self.redo.clear();
        self.undo_names.clear();
        self.redo_names.clear();
        self.undo_dropped = 0;
        self.saved_pos = Some(0);
        // (a save waiting for a release was for the Set before: it isn't made, so the action
        // that waited on it must ask - never runs silently on this Set)
        // (saves made during a drag and not yet run were for the Set before: they aren't made.
        // Their actions stay, each to follow the usual rule for the Set open then; a notice says
        // so only when the Set before had unsaved changes - just saved, nothing was lost)
        let mut lost = false;
        self.save_waiting = std::mem::take(&mut self.save_waiting)
            .into_iter()
            .filter_map(|d| match d {
                Deferred::Save(_, after) => {
                    lost = true;
                    after.map(Deferred::Act)
                }
                act => Some(act),
            })
            .collect();
        if lost && self.modified {
            self.notify("A save asked for during the drag wasn't made: another Set was opened first, and the earlier Set's unsaved changes are gone");
        }
        // (an edit not yet kept belonged to the Set before: it would become a step this Set
        // never had; a drag still going stops, and what the press changes until it lets go
        // counts as part of opening the Set)
        self.dirty = false;
        self.pending_commit = false;
        // (a column width being dragged belonged to the Set before too)
        self.layout_dirty = false;
        self.drag = None;
        if self.pointer_down {
            self.fresh_set_hold = true;
            self.stop_drag = true;
        }
        self.fresh_set_view();
        self.plugins_anew();
        self.engine.sync_song(&self.song);
        self.path = path;
        self.modified = false;
    }

    /// Another Set is about to be handed to the engine: the running plug-ins whose device ids it has
    /// too are let go first, with their windows, so it gets its own, with the patches it was saved
    /// with. A plug-in goes on running by its device's id, and the same file opened again (or a copy
    /// of it) has the same ids: it played on with the patch it had, and the next save put that into
    /// the file (#1898).
    fn plugins_anew(&mut self) {
        let ids = hosted_ids(&self.song);
        let runs = {
            let mut rt = self.engine.lock();
            ids.iter().any(|u| rt.runs(*u))
        };
        if !runs {
            return;
        }
        let _keep = crate::glkeep::GlKeep::new();
        for (_, mut ed) in std::mem::take(&mut self.plug_editors) {
            ed.close();
        }
        self.engine.sync_song(&Song::empty());
    }

    /// `plugins_anew` where the Set before stays a step of the history: it keeps the patches its
    /// plug-ins have now, and the new Set's count as others (`Device::patch_no`), so Undo and Redo
    /// give each its own (#1898).
    pub(crate) fn plugins_anew_kept(&mut self) {
        let ids = hosted_ids(&self.song);
        let mut used = HashSet::new();
        for s in self.undo.iter().chain(&self.redo).chain([&self.committed]) {
            each_hosted(s, &mut |d| {
                if ids.contains(&d.uid) {
                    used.insert(d.patch_no);
                }
            });
        }
        if let Some(most) = used.iter().max() {
            // (above all of them: Reset to Defaults counts up by one, and from a gap among them it came to a
            // number the person's own Set has, whose patch it then took)
            let no = most.checked_add(1).or_else(|| (0..).find(|n| !used.contains(n))).unwrap_or(0);
            for t in self.song.all_tracks_mut() {
                let (devs, kept) = (&mut t.devices, t.frozen.as_deref_mut().map(|f| &mut f.devices));
                for d in devs.iter_mut().chain(kept.into_iter().flatten()) {
                    d.each_deep(&mut |d| {
                        if crate::plugins::is_hosted(&d.kind) {
                            d.patch_no = no;
                        }
                    });
                }
            }
        }
        self.keep_leaving_patches(None);
        self.plugins_anew();
    }

    /// Hot-swap, macro mapping and a kit pad's effects being edited end (another Set, an undo
    /// step, their track deleted: the device ids they name may now be another device).
    pub(crate) fn end_device_modes(&mut self) {
        self.hot_swap = None;
        self.macro_map = None;
        self.kit_fx_edit = None;
    }

    /// What another Set starts with on screen, whoever brings it (File > New / Open, or an
    /// assistant's new_set, load_demo, open_set): playback stopped, nothing selected - no clip,
    /// no clips picked with it, no time selection, scene, locator or device - the note editor
    /// let go, and the insert marker at the start (Play would otherwise start far past the end
    /// of a shorter Set).
    pub(crate) fn fresh_set_view(&mut self) {
        self.engine.lock().stop();
        self.forget_recording();
        self.end_device_modes();
        self.drag = None;
        self.sel.set_clip(None);
        self.sel.multi_mut().clear();
        self.arr_sel = None;
        self.sel_scene = None;
        self.sel_locator = None;
        (self.stopped_at, self.jumped) = (None, None);
        self.sel.set_device(None);
        self.head_sel_at = None;
        self.sel.set_editor(None);
        self.sel.notes_mut().clear();
        self.sel.set_track(TrackRef::Track(0));
        self.start_marker = 0.0;
        // (a track id of the Set before: Paste Bounced Audio took the track that has it here - #1276)
        self.clip_src = None;
        self.validate_selection();
    }

    /// A recording still going is dropped, and what the last pass recorded forgotten: they are
    /// about the Set before, whose track ids the next one uses again (#1264, #1275).
    fn forget_recording(&mut self) {
        self.end_rec_pass();
        self.was_rec = false;
        let mut rt = self.engine.lock();
        rt.rec_on = false;
        rt.takes.clear();
        rt.slot_rec.clear();
        rt.old_rate_takes.clear();
    }

    pub fn new_set(&mut self) {
        let saved = crate::prefs::app_dir().join("Default.ablecraft");
        let s = if saved.exists() { load_set(&saved).unwrap_or_else(|_| Song::default_set()) } else { Song::default_set() };
        if crate::model::last_scheme() != self.prefs.last_color_scheme {
            self.prefs.last_color_scheme = crate::model::last_scheme();
            self.prefs.save();
        }
        self.replace_song(s, None);
        self.notify("New Set");
    }

    /// Help > Open Feature Showcase: a Set that shows most of AbleCraft (see src/demo.rs);
    /// hover a track's name for what it shows.
    pub fn load_showcase(&mut self) {
        let samples = crate::prefs::app_dir().join("Showcase").join("Samples");
        let song = crate::demo::showcase_song(&samples);
        self.replace_song(song, None);
        self.notify("Feature Showcase loaded: hover a track's name to read what it shows, press Space to play the arrangement or launch the scenes.");
    }

    /// Help > Load Demo Set: AbleCraft's own short song.
    pub fn load_demo(&mut self) {
        self.replace_song(demo_song(), None);
        self.sel.set_clip(Some(ClipSel::Slot(0, 1)));
        self.notify("Demo Set loaded. Press Space to play.");
    }

    pub fn open_dialog(&mut self) {
        // (Live Sets made by the original open too: they are read into a new AbleCraft Set)
        let dialog = craft_dialogs::FileDialog::open().filter("Sets", &["ablecraft", "als"]).filter("AbleCraft Set", &["ablecraft"]).filter("Live Set", &["als"]);
        self.ask_file_any_set(dialog, |app, _, p| app.open_path(&p));
    }

    /// Opens the Set at `p` (an AbleCraft Set or a Live Set): read and its samples decoded on a
    /// worker while the window keeps drawing, with an "Opening..." note, and put in place when
    /// it arrives (`poll_opening`). Reading a Set with many samples on the window's thread froze
    /// the window until all of it was done (#799).
    pub fn open_path(&mut self, p: &std::path::Path) {
        let (tx, rx) = std::sync::mpsc::channel();
        let path = p.to_path_buf();
        let worker = path.clone();
        let started = std::thread::Builder::new().name("ablecraft-open".into()).spawn(move || {
            #[cfg(test)]
            open_gate_wait(&worker);
            let _ = tx.send(load_opened(&worker));
        });
        if started.is_err() {
            // (no worker to be had: opened here, as before)
            self.open_path_now(p);
            return;
        }
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string());
        self.opening = Some(OpeningSet { path, rx, set_gen: self.set_gen, edits: self.own_edits() });
        self.notify(&format!("Opening {name}... (Esc stops it)"));
    }

    /// Opens the Set at `p` here and now (for pictures at start, and where no worker can be
    /// started).
    pub fn open_path_now(&mut self, p: &std::path::Path) {
        let r = load_opened(p);
        self.finish_open(p, r);
    }

    /// Each frame while a Set is being opened: puts it in place when it has arrived - unless
    /// another Set was put in place or this one was changed meanwhile (that wins: the person's
    /// edits are never thrown away unasked) - or stops it on Esc (#799).
    pub(crate) fn poll_opening(&mut self, ctx: &egui::Context) {
        let Some(o) = self.opening.as_ref() else { return };
        let name = o.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        // (egui's Escape key or the runtime's Cancel: with the focus on the canvas the runtime
        // takes the key away - #1022)
        if crate::craftui::escape_pressed(ctx) {
            self.opening = None;
            self.notify(&format!("Stopped opening {name}"));
            return;
        }
        match o.rx.try_recv() {
            Ok(r) => {
                let Some(o) = self.opening.take() else { return };
                // (a recording begun meanwhile is a change too - #1264)
                if self.set_gen != o.set_gen || self.own_edits() != o.edits || self.recording_now() {
                    self.notify(&format!("{name} wasn't opened: the Set on screen changed while it loaded. Open it again to replace it."));
                    return;
                }
                self.finish_open(&o.path, r);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(50)),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.opening = None;
                self.notify(&format!("Couldn't open {name}"));
            }
        }
    }

    /// A Set read (or not) put in place, with what opening it found to say: its samples on
    /// another computer, what this computer hasn't got, what a Live Set held that AbleCraft
    /// has no version of.
    fn finish_open(&mut self, p: &std::path::Path, r: Result<Opened, String>) {
        self.put_opened(p, r);
        // (the Sets named with this one, which don't open)
        if let Some((_, more)) = self.left_out.take_if(|(of, _)| of == p) {
            self.notify(&format!("{}. {more}", self.status));
        }
    }

    fn put_opened(&mut self, p: &std::path::Path, r: Result<Opened, String>) {
        match r {
            Ok(Opened::Live(s, notes)) => {
                {
                    // opened as a new, unsaved Set (Save asks where to keep it as an AbleCraft
                    // Set, so the original's file is never written over)
                    self.replace_song(s, None);
                    // tracks the file shows folded keep a slim arrangement row
                    for uid in &notes.folded {
                        self.lane_h.insert(*uid, crate::als::FOLDED_LANE_H);
                    }
                    self.prefs.add_recent(p);
                    self.notify(&format!("Opened {}{}", p.display(), notes.left_out()));
                }
            }
            Ok(Opened::Set(s, refused)) => {
                self.replace_song(s, Some(p.to_path_buf()));
                self.prefs.add_recent(p);
                // samples on another computer the Set named weren't opened (that would send the
                // person's sign-in there): said, with the way to allow them
                let refused = refused_by_set(refused, &self.song);
                if let Some(first) = refused.first() {
                    // (the list keeps 64: past that, said as "64 or more")
                    let count = if refused.len() >= 64 { "64 or more".to_string() } else { refused.len().to_string() };
                    self.notify(&format!("Opened {}. {count} sample(s) on another computer weren't opened (first: {first}): add their folder under Places, then use Locate Missing Samples.", p.display()));
                } else {
                    // (and what this computer hasn't got: plug-ins not installed, samples not found)
                    let missing = crate::missing::opening_note(&self.song);
                    self.notify(&format!("Opened {}{missing}", p.display()));
                }
            }
            Err(e) => self.notify(&e),
        }
    }

    pub(crate) fn write_set(&self, p: &std::path::Path) -> Result<(), String> {
        // staged beside it, flushed and swapped in (craft-atomic), so a crash never leaves half a file
        crate::files::write_atomic(p, self.set_json()?)?;
        self.sets_written.borrow_mut().push(p.to_path_buf());
        Ok(())
    }

    /// Deletes the Freeze and Bounce renders made this run that nothing uses any more: not the
    /// Set, an undo or redo step, nor a Set file written this run (#475). Only this run's own
    /// renders - another Set sharing the Samples folder may use older ones. None while one of those
    /// Set files can't be read: it may use any of them (#1554). Returns how many.
    pub(crate) fn sweep_renders(&mut self) -> usize {
        if self.renders_made.is_empty() {
            return 0;
        }
        let mut used: HashSet<String> = HashSet::new();
        for s in std::iter::once(&self.song).chain(&self.undo).chain(&self.redo) {
            used.extend(s.audio_refs().into_iter().map(|(_, a)| a.path.clone()));
        }
        // (a render's name holds the time it was made, so a Set file naming it uses it)
        let Ok(saved) = self.sets_written.borrow().iter().map(std::fs::read_to_string).collect::<Result<Vec<String>, _>>() else { return 0 };
        let mut gone = 0;
        self.renders_made.retain(|p| {
            let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let keep = used.contains(p) || name.is_empty() || saved.iter().any(|t| t.contains(&name));
            if !keep && std::fs::remove_file(p).is_ok() {
                gone += 1;
            }
            keep
        });
        gone
    }

    /// The Set as saved (an `.ablecraft` file's text).
    pub(crate) fn set_json(&self) -> Result<String, String> {
        self.set_json_of(&self.song)
    }

    /// Each hosted plug-in's patch as it is now, into the open Set (and the Set the next undo
    /// step goes back to): before a render - whose own plug-ins start from it - and before the
    /// running ones go (Freeze, whose Unfreeze brought back the patch of the last save: #1046).
    pub(crate) fn keep_hosted_states(&mut self) {
        let mut song = std::mem::replace(&mut self.song, Song::empty());
        self.take_hosted_states(&mut song);
        self.song = song;
        let mut before = std::mem::replace(&mut self.committed, Song::empty());
        self.take_hosted_states(&mut before);
        self.committed = before;
    }

    /// The patches of the hosted plug-ins that stop running with the next Set handed to the
    /// engine, into every step of the history that has them: whichever step brings one back brings
    /// it back with the sound it had (#1266). The Set they leave is the last one kept, its next
    /// the open Set; or, with `to`, the open Set and the step at that place of the undo (true) or
    /// redo list.
    fn keep_leaving_patches(&mut self, to: Option<(bool, usize)>) {
        // (each with the number of its patch: one given another by an edit leaves the old one -
        // #1419)
        fn hosted(s: &Song) -> HashSet<(u64, u32)> {
            let mut out = HashSet::new();
            for d in s.all_tracks().flat_map(|t| &t.devices) {
                d.each_inside(&mut |d| {
                    if crate::plugins::is_hosted(&d.kind) {
                        out.insert((d.uid, d.patch_no));
                    }
                });
            }
            out
        }
        let (now, next) = match to {
            None => (&self.committed, Some(&self.song)),
            Some((back, at)) => (&self.song, if back { &self.undo } else { &self.redo }.get(at)),
        };
        let mut going = hosted(now);
        if going.is_empty() {
            return;
        }
        let Some(next) = next else { return };
        let stay = hosted(next);
        going.retain(|u| !stay.contains(u));
        let patches: HashMap<(u64, u32), Vec<u8>> = going.into_iter().filter_map(|u| Some((u, self.hosted_patch(u)?))).collect();
        if patches.is_empty() {
            return;
        }
        for s in self.undo.iter_mut().chain(self.redo.iter_mut()).chain([&mut self.committed, &mut self.song]) {
            for d in s.all_tracks_mut().flat_map(|t| t.devices.iter_mut()) {
                d.each_deep(&mut |d| {
                    if let Some(p) = patches.get(&(d.uid, d.patch_no)) {
                        d.state = Some(p.clone());
                    }
                });
            }
        }
    }

    /// The patch hosted plug-in `uid` has now, from its running instance, when it runs with its
    /// patch number `no`.
    fn hosted_patch(&self, (uid, no): (u64, u32)) -> Option<Vec<u8>> {
        let state = self.engine.lock().hosted_patch(uid, no);
        #[cfg(test)]
        let state = state.or_else(|| TEST_HOSTED_STATE.with(|t| t.borrow().get(&uid).cloned()));
        state
    }

    /// Each hosted plug-in's complete state, from its running instance, into `song` (inside
    /// racks and kit returns too).
    pub(crate) fn take_hosted_states(&self, song: &mut Song) {
        self.take_patches(song.all_tracks_mut().flat_map(|t| t.devices.iter_mut()));
    }

    /// As `take_hosted_states`, for copies of the Set's devices made to go elsewhere (the
    /// clipboard, a default track). The engine's lock is taken for one plug-in at a time; without
    /// hosted plug-ins it isn't taken at all.
    pub(crate) fn take_patches<'a>(&self, devices: impl Iterator<Item = &'a mut crate::model::Device>) {
        for d in devices {
            // (a plug-in not running here - not installed on this machine, hosting off - keeps
            // the state it was saved with: else its sound would be lost on the next save)
            d.each_deep(&mut |d| {
                if !crate::plugins::is_hosted(&d.kind) {
                    return;
                }
                if let Some(s) = self.hosted_patch((d.uid, d.patch_no)) {
                    d.state = Some(s);
                }
                // (and what it is, for a computer without it: Sets saved before the name was
                // kept get it now, when this one knows the plug-in)
                if d.plugin.is_none() {
                    d.plugin = crate::model::PluginTag::of(&d.kind);
                }
            });
        }
    }

    /// Makes `devices`, just copied from the open Set to go into it, a copy of its own: with the
    /// patches its hosted plug-ins have now, and new ids. A command that copies devices within
    /// the Set does it here or with `own_track` (Duplicate Chain gave new ids alone, and an old
    /// patch - #1266). Gives the old and new ids, for the lanes that follow them.
    pub(crate) fn own_devices(&mut self, devices: &mut [Device]) -> Vec<(u64, u64)> {
        self.take_patches(devices.iter_mut());
        self.song.renew_device_ids(devices)
    }

    /// As `own_devices`, for a whole track: every device a new id - inside racks too - with the
    /// copy's lanes and modulators pointing at its own devices, not the original's.
    pub(crate) fn own_track(&mut self, t: &mut Track) {
        self.take_patches(t.devices.iter_mut());
        let from = t.uid;
        t.uid = self.song.uid();
        self.song.renew_copy_ids(t, from);
    }

    /// As `set_json`, for `song` (the open Set, or the last step kept).
    pub(crate) fn set_json_of(&self, song: &Song) -> Result<String, String> {
        // hosted plug-ins: take their complete internal state just before saving, so the Set
        // reopens with every plug-in exactly as it is now (its parameters travel in the blob)
        // (the engine's lock is taken for one plug-in at a time and let go between them, so the
        // audio isn't held up while several give large states; a Set without hosted plug-ins
        // doesn't take it at all - every autosave runs this)
        let mut song = song.clone();
        self.take_hosted_states(&mut song);
        // compact JSON: about a third the size of indented JSON and quicker to write, which
        // counts for autosaves of big Sets (`ablecraft --stress` measures both); older indented
        // Sets open the same
        serde_json::to_string(&song).map_err(|e| e.to_string())
    }

    /// Saves; true when it saved now. With no file yet (or Save As) it asks for a name and
    /// returns false: the Set is saved once the name is chosen (see `save_and`).
    pub fn save(&mut self, as_new: bool) -> bool {
        self.save_and(as_new, None)
    }

    /// As `save`; when it has to ask for a name first, `after` runs once the Set is saved (the
    /// action that waited on "Save changes?": quit, a new Set, another Set).
    pub fn save_and(&mut self, as_new: bool, after: Option<Pending2>) -> bool {
        self.save_and_outcome(as_new, after) == SaveOutcome::Saved
    }

    /// As `save_and`, saying whether it saved, waits for a drag to end (then `after` runs once
    /// saved), or didn't save (failed, or a name is being asked for: `after` runs once saved).
    pub fn save_and_outcome(&mut self, as_new: bool, after: Option<Pending2>) -> SaveOutcome {
        if as_new || self.path.is_none() {
            let name = self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled.ablecraft".into());
            let dialog = craft_dialogs::FileDialog::save().filter("AbleCraft Set", &["ablecraft"]).file_name(name);
            self.ask_file(dialog, move |app, _, p| match app.save_to_then(Some(p), after.clone()) {
                SaveOutcome::Saved => {
                    if let Some(a) = after {
                        app.do_action(a);
                    }
                }
                // (it failed: the question comes back for the action, not lost)
                SaveOutcome::NotSaved => {
                    if let Some(a) = after {
                        app.pending = Some(a);
                    }
                }
                SaveOutcome::Waiting => {}
            });
            return SaveOutcome::NotSaved;
        }
        if self.path.is_none() {
            return SaveOutcome::NotSaved;
        }
        self.save_to_then(None, after)
    }

    /// Saves to `p` (the Set's file when `None`) now - `Saved` or `NotSaved`, and the caller runs
    /// or re-asks `after` - or, during an edit drag, `Waiting`: the whole request (save, then
    /// `after` - the quit, new Set or open that waited on "Save changes?") is handled once the
    /// mouse is released, and the caller does nothing more.
    fn save_to_then(&mut self, p: Option<PathBuf>, after: Option<Pending2>) -> SaveOutcome {
        // during an edit drag nothing is saved half-way: the save waits for the release (the
        // drag kept as its step first), and then saves the whole change - each request its own
        // entry, in order, with its own file and action
        if self.edit_drag_active() {
            self.status = "Saves when you release the mouse (a change is in progress)".into();
            self.save_waiting.push_back(Deferred::Save(p, after));
            return SaveOutcome::Waiting;
        }
        match p.or_else(|| self.path.clone()) {
            Some(p) => if self.save_to(p) { SaveOutcome::Saved } else { SaveOutcome::NotSaved },
            None => SaveOutcome::NotSaved,
        }
    }

    pub(crate) fn save_to(&mut self, mut p: PathBuf) -> bool {
        if p.extension().is_none() {
            p.set_extension("ablecraft");
        }
        // a change not yet kept becomes its step first, so the saved place in the history is
        // the state written
        self.settle_edits();
        self.commit_now();
        self.write_unsaved_takes();
        match self.write_set(&p) {
            // (the Set is written, the recordings it names aren't: it still counts as unsaved, so
            // closing asks - #1553)
            Ok(()) if self.takes_without_file() > 0 => {
                self.path = Some(p);
                self.modified = true;
                self.notify(&format!("The Set is saved, but {}", self.unsaved_said()));
                false
            }
            Ok(()) => {
                self.notify(&format!("Saved {}", p.display()));
                self.prefs.add_recent(&p);
                self.path = Some(p);
                self.saved_pos = Some(self.history_pos());
                self.modified = false;
                if let Some(store) = &self.recovery {
                    let _ = store.discard(AUTOSAVE_DOC);
                }
                true
            }
            Err(e) => {
                self.notify(&format!("Could not save: {e}"));
                false
            }
        }
    }

    pub fn save_copy(&mut self) {
        let dialog = craft_dialogs::FileDialog::save().filter("AbleCraft Set", &["ablecraft"]).file_name("Copy.ablecraft");
        self.ask_file(dialog, |app, _, p| {
            // (the copy names the recordings too: one without a file is written first, or said - #1715)
            app.write_unsaved_takes();
            match app.write_set(&p) {
                Ok(()) if app.takes_without_file() > 0 => app.notify(&format!("Saved a copy as {}, but {}", p.display(), app.unsaved_said())),
                Ok(()) => app.notify(&format!("Saved a copy as {}", p.display())),
                Err(e) => app.notify(&format!("Could not save: {e}")),
            }
        });
    }

    fn autosave_tick(&mut self, now: f64) {
        // never while closing: quitting has just removed the autosave on purpose, and
        // writing it again here would bring up the recovery question on the next start
        if self.screenshot.is_some() || !self.prefs.autosave || !self.modified || self.recover.is_some() || self.allow_close || !self.rides.is_empty() {
            return;
        }
        if now - self.last_autosave >= self.prefs.autosave_secs.max(10) as f64 {
            self.last_autosave = now;
            self.write_unsaved_takes();
            match self.write_autosave() {
                Ok(()) => self.notify("Autosaved"),
                Err(e) => self.notify(&format!("Autosave failed: {e}")),
            }
        }
    }

    /// Every half minute the recordings no folder took are tried again: the disk may be back, or
    /// have room.
    fn takes_tick(&mut self, now: f64) {
        if self.unsaved_takes.is_empty() || now < self.next_take_try {
            return;
        }
        self.next_take_try = now + 30.0;
        self.write_unsaved_takes();
    }

    /// Writes the recordings no folder took so far, where they belong or in AbleCraft's own folder;
    /// those still not written stay (#1553).
    pub(crate) fn write_unsaved_takes(&mut self) {
        let had = self.unsaved_takes.len();
        for (path, audio) in std::mem::take(&mut self.unsaved_takes) {
            let ch = audio.ch();
            let data: Vec<f32> = (0..audio.frames()).flat_map(|i| [ch[0][i], ch[ch.len() - 1][i]]).collect();
            match write_take(&path, &data, audio.sr as u32) {
                Ok(at) if at == path => {}
                // (the clips that name it - in the undo steps, on the clipboard and in a running
                // script's copy of the Set too - name the file it is in now)
                Ok(at) => {
                    let (from, to) = (path.to_string_lossy(), at.to_string_lossy().to_string());
                    let mut moved = |a: &mut AudioRef| {
                        if a.path == from {
                            a.path.clone_from(&to);
                        }
                    };
                    for s in [&mut self.song, &mut self.committed].into_iter().chain(&mut self.undo).chain(&mut self.redo) {
                        s.audio_refs_mut(&mut moved);
                    }
                    if let Some(cb) = &mut self.clipboard {
                        cb.audio_refs_mut(&mut moved);
                    }
                    self.script.audio_refs_mut(&mut moved);
                }
                Err(_) => self.unsaved_takes.push((path, audio)),
            }
        }
        if self.unsaved_takes.is_empty() && had > 0 {
            self.notify(if had == 1 { "The recording is written to a file now" } else { "The recordings are written to files now" });
        }
    }

    /// How many recordings without a file this Set names, its undo steps included: with one the Set
    /// isn't all saved. (One only the clipboard still holds is of a Set opened before.)
    fn takes_without_file(&self) -> usize {
        if self.unsaved_takes.is_empty() {
            return 0;
        }
        let sets = [&self.song, &self.committed].into_iter().chain(&self.undo).chain(&self.redo);
        let named: HashSet<&str> = sets.flat_map(|s| s.audio_refs()).map(|(_, a)| a.path.as_str()).collect();
        self.unsaved_takes.iter().filter(|(p, _)| named.contains(&*p.to_string_lossy())).count()
    }

    /// What a notice says while recordings couldn't be written.
    fn unsaved_said(&self) -> String {
        // (a take just made isn't in the Set yet)
        let what = match self.takes_without_file().max(1) {
            1 => "a recording has no file yet and is".to_string(),
            n => format!("{n} recordings have no files yet and are"),
        };
        format!("{what} kept only while AbleCraft is open: free some space or put the drive back, then save the Set")
    }

    /// Writes this run's recovery copy of the Set (with its note: the Set's name and file).
    pub(crate) fn write_autosave(&mut self) -> Result<(), String> {
        let Some(store) = self.recovery.clone() else { return Err("no folder for autosaves could be opened (Settings > File & Folder)".into()) };
        self.autosave_rev += 1;
        let name = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled".into());
        let meta = craft_platform::autosave::RecoveryMeta { name, original: self.path.clone(), extension: "ablecraft".into(), revision: self.autosave_rev, protected: false };
        store.write(AUTOSAVE_DOC, &meta, self.set_json()?.as_bytes()).map_err(|e| e.to_string())
    }

    /// The path of this run's recovery copy, if it has written one.
    pub(crate) fn autosave_file(&self) -> Option<PathBuf> {
        let store = self.recovery.as_ref()?;
        Some(store.dir().join(format!("{}.ablecraft", store.key(AUTOSAVE_DOC)))).filter(|p| p.exists())
    }

    pub fn recover_now(&mut self) {
        if let Some(entry) = self.recover.take() {
            match load_set(&entry.path) {
                Ok(s) => {
                    self.replace_song(s, None);
                    // (recovered work isn't in any file: no step of it is "saved")
                    self.changed_outside_history();
                    // this run's autosaves now replace that copy; it isn't deleted, so a second
                    // crash before the next autosave loses nothing
                    if let Some(store) = &self.recovery {
                        store.adopt(AUTOSAVE_DOC, &entry);
                    }
                    let _ = self.write_autosave();
                    self.notify("Recovered your unsaved work. Save it to keep it.");
                }
                Err(e) => self.notify(&e),
            }
        }
    }

    /// Discard on the recovery question: the copy is deleted.
    pub fn discard_recovery(&mut self) {
        if let (Some(entry), Some(store)) = (self.recover.take(), &self.recovery) {
            let _ = store.remove(&entry);
        }
    }

    /// Sets a later launch handed over (src/single.rs): the first Set or Live Set opens (asking
    /// about unsaved changes, as File > Open does), and the window comes to the front.
    fn second_launches(&mut self, ctx: &egui::Context) {
        if self.frame_count == 3 {
            crate::single::set_window(ctx);
        }
        if crate::single::wants_front() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        for r in crate::single::requests() {
            let paths = match r {
                craft_platform::open::Intake::Open(p) => p,
                craft_platform::open::Intake::OpenFor { paths, .. } => paths,
                _ => continue,
            };
            self.open_handed(paths);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    /// Opens the first Set of `paths`, which another launch handed over; the others are said once it
    /// is open.
    fn open_handed(&mut self, paths: Vec<PathBuf>) {
        let sets: Vec<PathBuf> = paths.into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ablecraft")) || is_live_set(p)).collect();
        self.left_out = sets_left_out(&sets).map(|more| (sets[0].clone(), more));
        if let Some(p) = sets.into_iter().next() {
            self.request(Pending2::OpenPath(p));
        }
    }

    /// Keeps an eye on the sound card (a few times a second): its problems become notices; an
    /// output that stopped (unplugged) is opened again, on the chosen device or the default;
    /// and with no output at all AbleCraft tries again every few seconds and says when sound is
    /// back.
    fn audio_watch(&mut self, now: f64) {
        // (room for recording takes, made ahead of the audio callback every frame an armed
        // track can record - not every 15th: a slow-drawing window ran out - #18, #487)
        if self.engine.input_open() {
            let armed = self.song.tracks.iter().filter(|t| t.arm && t.kind == TrackKind::Audio).count();
            if armed > 0 {
                self.engine.keep_take_room(armed);
            }
        }
        if !self.frame_count.is_multiple_of(15) {
            return;
        }
        // (worker threads the engine asked for, started here rather than in the audio callback)
        self.engine.keep_pool();
        self.engine.keep_lag_room();
        let (problems, lost) = self.engine.take_problems();
        for p in &problems {
            self.notify(p);
        }
        // (switched off, it stays off until it is switched on: it came back by itself seconds later)
        let silent = self.audio_on && !self.engine.is_open();
        if silent && (lost || now - self.audio_retry_at >= 3.0) {
            self.audio_retry_at = now;
            let was_lost = lost || self.audio_lost;
            self.engine.start_output();
            if self.engine.is_open() {
                self.audio_lost = false;
                self.input_failed = false;
                let song = self.song.clone();
                self.engine.sync_song(&song);
                self.outputs = crate::engine::list_outputs();
                if was_lost {
                    self.notify(&format!("Sound is back: playing through {}.", self.engine.device_name));
                }
            } else if let Some(e) = self.engine.error.take() {
                // said once, until sound comes back
                if !self.audio_lost {
                    self.notify(&e);
                }
                self.audio_lost = true;
            }
        }
    }

    pub fn notify(&mut self, msg: &str) {
        self.status = msg.to_string();
        self.toast = Some((msg.to_string(), -1.0));
    }

    pub fn export(&mut self) {
        self.show_export = true;
    }

    pub fn export_now(&mut self) {
        let f = self.export_opts.format;
        let (label, ext) = (format!("{} audio", f.label()), f.ext());
        let name = format!("Export.{ext}");
        self.prefs.export_mp3 = f == crate::engine::ExportFormat::Mp3;
        self.prefs.export_format = f.key().to_string();
        self.prefs.export_kbps = self.export_opts.kbps;
        // (kept for the stems too: only the mix alone did - #1716)
        self.prefs.export_sr = self.export_opts.sr;
        self.prefs.export_bits = self.export_opts.bits;
        self.prefs.export_normalize = self.export_opts.normalize;
        self.prefs.export_flac = f == crate::engine::ExportFormat::Flac;
        self.prefs.save();
        if self.export_opts.stems {
            self.export_stems(ext);
            return;
        }
        let dialog = craft_dialogs::FileDialog::save().filter(&label, &[ext]).file_name(&name);
        self.ask_file(dialog, move |app, _, p| app.export_to(&p));
    }

    /// The whole mix into the file `p`, as the Export window's settings say.
    fn export_to(&mut self, p: &std::path::Path) {
        self.keep_hosted_states();
        let opts = crate::engine::ExportOpts { xfader: self.song.xfader, ..self.export_opts };
        match crate::engine::export_with(&self.song, &p.to_string_lossy(), &opts) {
            Ok(x) => self.notify(&x.say(&format!("Exported {:.1} s (peak {:.1} dB) to {}", x.secs, x.peak, p.display()))),
            Err(e) => self.notify(&format!("Export failed: {e}")),
        }
    }

    /// Export with "Main mix and each track": asks for the folder (see `export_stems_to`).
    fn export_stems(&mut self, ext: &str) {
        let ext = ext.to_string();
        let dialog = craft_dialogs::FileDialog::folder().title("Folder for the exported tracks");
        self.ask_file(dialog, move |app, _, dir| app.export_stems_to(dir, &ext));
    }

    /// A folder gets the Main mix and one file per track (numbered in the Set's order), all the
    /// same length so they line up when put together.
    fn export_stems_to(&mut self, dir: PathBuf, ext: &str) {
        let safe = |s: &str| -> String { crate::editops::safe_file_name(s).trim().to_string() };
        self.keep_hosted_states();
        let mut opts = self.export_opts;
        opts.xfader = self.song.xfader;
        opts.stems = false;
        // (normalizing each file on its own would change how they add up)
        opts.normalize = false;
        let mut n = 0;
        let mut fails = vec![];
        // (what isn't right in them, each once: a crashed device is in Main and in its own stem)
        let mut all = crate::engine::Exported::default();
        // Main and every track rendered side by side over the processor's cores
        let jobs: Vec<Option<usize>> = std::iter::once(None).chain((0..self.song.tracks.len()).map(Some)).collect();
        let song = &self.song;
        let started = std::time::Instant::now();
        let results = crate::par::map(&jobs, |job| match job {
            None => crate::engine::export_with(song, &dir.join(format!("Main.{ext}")).to_string_lossy(), &opts).map_err(|e| format!("Main: {e}")),
            Some(ti) => {
                let name = format!("{:02} {}.{ext}", ti + 1, safe(&song.tracks[*ti].name));
                let s = crate::engine::stem_song(song, *ti);
                crate::engine::export_with(&s, &dir.join(name).to_string_lossy(), &opts).map_err(|e| format!("{}: {e}", song.tracks[*ti].name))
            }
        });
        for r in results {
            match r {
                Ok(x) => {
                    n += 1;
                    // (and what is missing from them: only the crashed were said - #1573)
                    for (from, to) in [(x.trouble, &mut all.trouble), (x.silent, &mut all.silent)] {
                        for t in from {
                            if !to.contains(&t) {
                                to.push(t);
                            }
                        }
                    }
                }
                Err(e) => fails.push(e),
            }
        }
        let took = started.elapsed().as_secs_f64();
        if fails.is_empty() {
            self.notify(&all.say(&format!("Exported {n} files to {} in {took:.1} s", dir.display())));
        } else {
            self.notify(&all.say(&format!("Exported {n} files; {} failed ({})", fails.len(), fails[0])));
        }
    }

    pub fn export_midi_clip(&mut self) {
        // (the bars its notes lie in: its own signature, else the Set's where it is)
        let at = match self.sel.clip() {
            Some(ClipSel::Arr(t, k)) => self.song.tracks.get(t).and_then(|t| t.arrangement.get(k)).map_or(0.0, |a| a.start),
            _ => 0.0,
        };
        let Some(c) = self.sel.clip().and_then(|c| self.clip_ref(c)).cloned() else {
            self.notify("Select a MIDI clip first");
            return;
        };
        if c.is_audio() {
            self.notify("That is an audio clip");
            return;
        }
        let dialog = craft_dialogs::FileDialog::save().filter("MIDI file", &["mid"]).file_name(format!("{}.mid", c.name));
        let sig = c.sig.unwrap_or_else(|| self.song.sig_at(at));
        self.ask_file(dialog, move |app, _, p| match crate::engine::export_midi(&c, app.song.tempo, sig, &p.to_string_lossy()) {
            Ok(()) => app.notify(&format!("Exported {}", p.display())),
            Err(e) => app.notify(&format!("MIDI export failed: {e}")),
        });
    }

    /// The Console's Save...: the lines it shows, to a text file.
    pub(crate) fn save_console_text(&mut self, text: String) {
        let dialog = craft_dialogs::FileDialog::save().filter("Text file", &["txt", "log"]).file_name("AbleCraft console.txt");
        self.ask_file_any_set(dialog, move |app, _, p| match crate::files::write_atomic(&p, text) {
            Ok(()) => app.notify(&format!("Saved {}", p.display())),
            Err(e) => app.notify(&format!("Couldn't save the Console: {e}")),
        });
    }

    pub fn import_audio(&mut self) {
        let dialog = craft_dialogs::FileDialog::open_many().filter("Audio files", crate::model::AUDIO_EXTS);
        self.ask_files(dialog, |app, _, files| app.import_audio_files(files));
    }

    /// Import Audio's files, each in a place of its own: from the picked slot down through the
    /// next empty slots, or one after another on the timeline from the insert marker - not all
    /// into one place, each replacing the one before.
    pub fn import_audio_files(&mut self, files: Vec<PathBuf>) {
        let target = match (self.shown_clip(), self.sel.track()) {
            (Some(ClipSel::Slot(t, s)), _) => DropTarget::Slot(t, s),
            (_, TrackRef::Track(i)) if self.view == View::Arrange => DropTarget::ArrLane(i, self.start_marker),
            (_, r) => DropTarget::Track(r),
        };
        self.add_audio_files(files, target);
    }

    /// Several audio files put at `target`, from Import Audio or dropped from the desktop - which
    /// put them all in one place, and only the last was left (#1268).
    fn add_audio_files(&mut self, files: Vec<PathBuf>, mut target: DropTarget) {
        for (k, f) in files.into_iter().enumerate() {
            // (the first file goes where asked; the next ones into the following empty slots)
            if let DropTarget::Slot(t, s) = target
                && k > 0 {
                    let Some(s) = self.song.tracks.get(t).and_then(|tr| (s..tr.slots.len()).find(|&j| tr.slots[j].is_none())) else {
                        self.notify("No more empty slots below: the rest of the files were not imported.");
                        return;
                    };
                    target = DropTarget::Slot(t, s);
                }
            self.add_item(&BrowserItem::Sample(f), target);
            if let DropTarget::ArrLane(i, a) = target {
                // the next one starts where this one ends
                let at = self.song.tracks.get(i).map_or(a, |t| t.arrangement.iter().filter(|c| (c.start - a).abs() < 1e-9).map(|c| c.start + c.len).fold(a, f64::max));
                target = DropTarget::ArrLane(i, at);
            }
        }
    }

    /// File > Collect All and Save: every sample from outside the Set's folder is copied into its
    /// Samples/Collected folder and the Set points at the copy, then the Set is saved - so the
    /// folder holds everything it needs. Nothing is moved or deleted.
    /// What it did, for the notice it shows and Export Portable Set's (None: there was no file to
    /// save to yet).
    pub fn collect_all_and_save(&mut self) -> Option<Collected> {
        let Some(set) = self.path.clone() else {
            self.notify("Save the Set first (File > Save Set As); then Collect All and Save copies its samples into its folder.");
            self.save(true);
            return None;
        };
        let home = set.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
        let into = home.join("Samples").join("Collected");
        let mut got = collect_samples(&mut self.song, &home, &into);
        if got.copied > 0 {
            self.changed();
        }
        got.saved = self.save(false);
        if got.saved {
            self.notify(&format!("Collected {} samples into {} and saved.{}", got.copied, into.display(), got.left_out()));
        }
        Some(got)
    }

    // -------------------------------------------------------------- clipboard

    pub fn copy(&mut self, cut: bool) {
        if self.notes_in_hand()
            && let Some(c) = self.sel.clip().and_then(|c| self.clip_ref(c)) {
                let mut notes: Vec<Note> = self.sel.notes().iter().filter_map(|i| c.notes.get(*i).copied()).collect();
                let first = notes.iter().map(|n| n.start).fold(f64::MAX, f64::min);
                for n in &mut notes {
                    n.start -= first;
                }
                self.notify(&format!("Copied {} notes", notes.len()));
                self.set_clipboard(Clipboard::Notes(notes));
                if cut {
                    self.delete_selected_notes();
                }
                return;
            }
        if self.clip_is_elsewhere() {
            return;
        }
        match self.sel.clip() {
            Some(ClipSel::Slot(t, s)) => {
                if let Some(c) = self.clip_ref(ClipSel::Slot(t, s)).cloned() {
                    self.clip_src = self.song.tracks.get(t).map(|tr| tr.uid);
                    self.set_clipboard(Clipboard::Clip(c));
                    self.notify("Copied clip");
                    if cut {
                        // (with a block of slots picked, Cut takes the one clip it copied - not
                        // the whole block, which the clipboard doesn't hold)
                        if self.slot_block().is_some() {
                            self.delete_slot_clip(t, s);
                        } else {
                            self.delete_selected();
                        }
                    }
                }
            }
            Some(ClipSel::Arr(t, i)) => {
                if let Some(a) = self.song.tracks.get(t).and_then(|tr| tr.arrangement.get(i)).cloned() {
                    self.clip_src = self.song.tracks.get(t).map(|tr| tr.uid);
                    self.set_clipboard(Clipboard::Arr(a));
                    self.notify("Copied clip");
                    if cut {
                        // (the one clip it copied: the others Ctrl+clicked with it went too, and
                        // the clipboard didn't hold them - #1142)
                        self.delete_arr_clips(vec![(t, i)]);
                    }
                }
            }
            // the picked device, then the picked tracks, as Delete (#1155)
            None => {
                if let Some(d) = self.sel.device().and_then(|i| self.song.track(self.sel.track())?.devices.get(i).cloned()) {
                    let msg = format!("Copied {}", d.display_name());
                    self.set_clipboard(Clipboard::Device(d));
                    self.notify(&msg);
                    if cut {
                        self.delete_picked_device();
                    }
                } else if self.tracks_picked() && matches!(self.sel.track(), TrackRef::Track(_)) {
                    let picks = self.selected_tracks();
                    self.copy_tracks(&picks, cut);
                } else {
                    self.notify("Nothing selected to copy");
                }
            }
        }
    }

    /// The time selection the time commands work on: the loop brace (start, length).
    pub fn time_range(&self) -> (f64, f64) {
        // a time selection made in the arrangement wins; otherwise the loop brace
        if let Some((a, b, _, _)) = self.arr_sel
            && b - a > 1e-6 {
                return (a.max(0.0), (b - a).max(0.0625));
            }
        (self.song.loop_start.max(0.0), self.song.loop_len.max(0.25))
    }

    /// Cut / Copy / Duplicate / Delete Time on the loop-brace range, on every track at once.
    pub fn time_edit(&mut self, op: &str) {
        let (a, len) = self.time_range();
        match op {
            "copy" => {
                self.set_clipboard(Clipboard::Time(self.song.copy_time(a, len)));
                self.notify("Copied time");
                return;
            }
            "cut" => {
                self.set_clipboard(Clipboard::Time(self.song.copy_time(a, len)));
                self.song.delete_time(a, len);
                self.notify("Cut time");
            }
            "duplicate" => {
                self.song.duplicate_time(a, len);
                // what gave the range moves onto the copy, ready to duplicate again: the time
                // selection when it was used, else the loop brace
                match self.arr_sel {
                    Some((sa, sb, t0, t1)) if sb - sa > 1e-6 => self.arr_sel = Some((sa + len, sb + len, t0, t1)),
                    _ => self.song.loop_start = a + len,
                }
                self.notify("Duplicated time");
            }
            "delete" => {
                self.song.delete_time(a, len);
                self.notify("Deleted time");
            }
            _ => return,
        }
        self.time_edit_settle = true;
        self.sel.set_clip(None);
        self.changed();
    }

    pub fn paste(&mut self) {
        // (a clipboard can hold what came from anywhere: the full check before the engine has it)
        self.outside_edit = true;
        let Some(mut cb) = self.clipboard.clone() else {
            self.notify("The clipboard is empty");
            return;
        };
        let cut = self.copied_from.as_ref().map(|from| from.follow(&mut cb, &self.song)).unwrap_or_default();
        let pool = self.clip_pool.clone();
        match cb {
            Clipboard::Track(t) => {
                // a fresh copy of the track (new ids for it and its devices) after the selected one
                let mut t = t;
                let from = t.uid;
                t.uid = self.song.uid();
                self.song.renew_copy_ids(&mut t, from);
                t.fresh_clip_ids();
                t.each_clip_mut(&mut |c| self.own_groove(c, &pool));
                // (placed as a new track is, and in the group of where it goes - not between a
                // group's header and its members, still in its old group - #674)
                let (at, parent) = self.place_after(match self.sel.track() {
                    TrackRef::Track(i) => Some(i),
                    _ => None,
                });
                t.group = parent;
                let name = t.name.clone();
                self.song.moving_tracks(|s| s.tracks.insert(at, t));
                self.song.fix();
                self.sel.set_track(TrackRef::Track(at));
                self.notify(&format!("Pasted {name}"));
                self.changed();
            }
            Clipboard::Tracks(block) => {
                // a group and its tracks, after the selected track (in its group, or inside it
                // when it is a group)
                let (at, root) = match self.sel.track() {
                    TrackRef::Track(i) if i < self.song.tracks.len() => {
                        let t = &self.song.tracks[i];
                        (i + 1, if t.is_group { Some(t.uid) } else { t.group })
                    }
                    _ => (self.song.tracks.len(), None),
                };
                let mut block = block;
                block.iter_mut().for_each(|t| t.each_clip_mut(&mut |c| self.own_groove(c, &pool)));
                let name = block.first().map(|t| t.name.clone()).unwrap_or_default();
                let n = self.song.insert_track_block(at, block, root);
                // (one that was cut with the track it took its sound from takes it from there again)
                if !cut.is_empty() {
                    if let Some(before) = self.route_snapshot.replace(vec![]) {
                        crate::model::retag_routes(&mut self.song, &before);
                    }
                    let tags = crate::model::route_tags(&self.song);
                    for (k, input, to) in cut {
                        let t = &mut self.song.tracks[at + k];
                        *(if input { &mut t.input } else { &mut t.output }) = tags[at + to].1.clone();
                    }
                    self.route_snapshot = Some(tags);
                }
                self.sel.set_track(TrackRef::Track(at));
                self.notify(&format!("Pasted {name} ({n} tracks)"));
                self.changed();
            }
            Clipboard::Device(d) => {
                // a copied device goes into the selected track's chain, after the selected device
                let at = self.sel.device().map(|i| i + 1);
                self.put_device_copy(d, at, "Pasted");
            }
            Clipboard::Time(chunk) => {
                // Paste Time: the copied range goes in at the insert marker on every track
                let at = self.start_marker;
                let mut chunk = chunk;
                for a in chunk.clips_mut() {
                    self.own_groove(&mut a.clip, &pool);
                }
                self.song.paste_time(at, &chunk);
                self.time_edit_settle = true;
                self.notify("Pasted time");
                self.changed();
            }
            Clipboard::Notes(notes) => {
                if self.clip_out_of_sight() {
                    return;
                }
                let Some(sel) = self.sel.clip() else { return };
                // (notes go only into a MIDI clip: in an audio clip nothing would show or play
                // them, yet they would be saved)
                if self.clip_ref(sel).is_some_and(|c| c.is_audio()) {
                    self.notify("Notes go into MIDI clips: pick a MIDI clip to paste them into.");
                    return;
                }
                // after the picked notes; with none picked, at the insert mark a click on the
                // empty grid sets (it was never read: they went to the clip's start - #1152)
                let at = if self.sel.notes().is_empty() {
                    self.clip_ref(sel).and_then(|c| self.insert_mark(c.id)).unwrap_or(0.0)
                } else {
                    self.sel.notes().iter().filter_map(|i| self.clip_ref(sel).and_then(|c| c.notes.get(*i)).map(|n| n.start + n.len)).fold(0.0, f64::max)
                };
                self.put_notes(sel, &notes, at);
            }
            Clipboard::Clip(_) | Clipboard::Arr(_) => {
                // (into a slot, a piece of the Arrangement is the clip that plays that piece)
                let session = self.view == View::Session;
                let c = match cb {
                    Clipboard::Arr(a) if session => a.into_session_clip(),
                    Clipboard::Arr(a) => a.clip,
                    Clipboard::Clip(c) => c,
                    _ => return,
                };
                // (each paste is a clip of its own, not the one copied)
                let mut c = c;
                c.id = crate::model::new_clip_id();
                // (not onto a group track, which shows only its members' clips, nor a frozen one,
                // whose clips Unfreeze replaces: the clip would be lost from sight or for good)
                let target = match (self.view, self.sel.clip(), self.sel.track()) {
                    (View::Session, Some(ClipSel::Slot(t, _)), _) => Some(t),
                    (_, _, TrackRef::Track(t)) => Some(t),
                    _ => None,
                };
                if let Some(tr) = target.and_then(|t| self.song.tracks.get(t)).filter(|tr| tr.is_group || tr.frozen.is_some()) {
                    let msg = format!("{} can't take clips while it is {}.", tr.name, if tr.is_group { "a group" } else { "frozen" });
                    self.notify(&msg);
                    return;
                }
                match (self.view, self.sel.clip(), self.sel.track()) {
                    (View::Session, Some(ClipSel::Slot(t, s)), _) => {
                        let ok = self.song.tracks.get(t).map(|tr| (tr.kind == TrackKind::Audio) == c.is_audio()).unwrap_or(false);
                        if ok {
                            self.own_groove(&mut c, &pool);
                            self.song.tracks[t].slots[s] = Some(c);
                            self.changed();
                        } else {
                            self.notify("Audio clips go on audio tracks, MIDI clips on MIDI tracks");
                        }
                    }
                    (_, _, TrackRef::Track(t)) => {
                        let ok = self.song.tracks.get(t).map(|tr| (tr.kind == TrackKind::Audio) == c.is_audio()).unwrap_or(false);
                        if !ok {
                            self.notify("Audio clips go on audio tracks, MIDI clips on MIDI tracks");
                            return;
                        }
                        self.own_groove(&mut c, &pool);
                        // (in the Session View, with a track's title picked: into its first empty
                        // slot, where it shows - it went into the Arrangement, over what lay
                        // there, out of sight - #1154)
                        if self.view == View::Session {
                            let s = self.slot_for_drop(t, DropTarget::Track(TrackRef::Track(t)));
                            self.song.tracks[t].slots[s] = Some(c);
                            self.sel.set_clip(Some(ClipSel::Slot(t, s)));
                            self.changed();
                            return;
                        }
                        // (at the marker itself, which kept to the grid when it was set: rounded
                        // to quarter bars, the clip landed beside it - #1153)
                        let start = self.start_marker;
                        // a copied arrangement clip comes back whole - its offset into the clip
                        // (the right half of a split plays from where it was cut) and its fades -
                        // as a new clip; a session clip is placed from its start
                        let placed = match &self.clipboard {
                            Some(Clipboard::Arr(a)) => ArrClip { start, clip: c, ..a.clone() },
                            _ => ArrClip::new(start, crate::model::once_len(&c), c),
                        };
                        let len = placed.len;
                        // it takes its time on the lane: clips there are cut at its edges and the
                        // part under it goes (two clips never play over each other on one lane)
                        let k = self.song.tracks[t].put_clip(placed);
                        self.sel.set_clip(Some(ClipSel::Arr(t, k)));
                        self.move_insert_marker(start + len);
                        self.changed();
                    }
                    _ => self.notify("Select a track or a clip slot to paste into"),
                }
            }
        }
    }

    /// Splits the selected arrangement clip at the insert marker.
    pub fn split_at_marker(&mut self) {
        if self.clip_is_elsewhere() {
            return;
        }
        let Some(ClipSel::Arr(t, i)) = self.sel.clip() else {
            self.notify("Select a clip in the arrangement to split");
            return;
        };
        if self.song.tracks.get(t).is_some_and(|tr| tr.frozen.is_some()) {
            self.notify("Frozen clips can't be split: unfreeze the track first");
            return;
        }
        let at = self.start_marker;
        let Some(a) = self.song.tracks.get(t).and_then(|tr| tr.arrangement.get(i)).cloned() else { return };
        if at <= a.start + 1e-6 || at >= a.start + a.len - 1e-6 {
            self.notify("Put the insert marker inside the clip to split it");
            return;
        }
        // (a fade the cut runs through carries on in the other piece: no dip or jump at the cut)
        let (first, second) = a.split(at);
        self.song.tracks[t].arrangement[i] = first;
        self.song.tracks[t].arrangement.insert(i + 1, second);
        self.sel.set_clip(Some(ClipSel::Arr(t, i + 1)));
        self.notify("Split clip");
        self.changed();
    }

    /// Where a locator set now goes: at the play position, or the insert marker. A count-in before
    /// the song's start is before beat 0, where a locator can't be seen or reached: at 0 (#1473).
    fn locator_beat(&self) -> f64 {
        // (where it is heard: it is set by ear - #1578)
        if self.rv.playing { self.rv.heard().0.max(0.0) } else { self.start_marker }
    }

    pub fn add_locator(&mut self) {
        let b = self.locator_beat();
        // (to the nearest quarter of the bar it is in)
        let (_, start, bar) = self.song.bar_info(b);
        let b = start + ((b - start) / bar * 4.0).round() / 4.0 * bar;
        let n = self.song.locators.len() + 1;
        self.song.locators.push(Locator { beat: b, name: format!("Locator {n}") });
        self.song.locators.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        self.changed();
    }

    /// Previous / Next Locator: the nearest locator before or after the play position; with
    /// none there, the song start (previous) or the song end (next), as in the original.
    pub fn jump_locator(&mut self, dir: i32) {
        // (from what is heard, as they are set: with Delay Compensation's wait the one about to be heard
        // was skipped - #1822. Until a jump just made is heard, from where it went)
        let (beat, clock) = self.rv.heard();
        let cur = match self.jumped {
            _ if !self.rv.playing => self.start_marker,
            Some((to, at)) if clock < at && self.rv.clock >= at - 1e-6 => to,
            _ => beat,
        };
        let mut beats: Vec<f64> = self.song.locators.iter().map(|l| l.beat).collect();
        beats.sort_by(|a, b| a.total_cmp(b));
        let target = if dir > 0 {
            beats.iter().copied().find(|b| *b > cur + 1e-6).or_else(|| {
                let end = self.song.arrangement_end();
                (end > cur + 1e-6).then_some(end)
            })
        } else {
            beats.iter().rev().copied().find(|b| *b < cur - 1e-6).or_else(|| (cur > 1e-6).then_some(0.0))
        };
        if let Some(b) = target {
            if self.rv.playing {
                let mut rt = self.engine.lock();
                rt.locate(b);
                self.jumped = Some((b, rt.clock));
            } else {
                self.set_position(b);
            }
        }
    }

    /// Freeze Track (`keep` = true) or Bounce Track in Place (`keep` = false): the track's
    /// arrangement is rendered through its devices to a WAV file (in the Set's Samples/Frozen
    /// folder, or AbleCraft's own folder while the Set is unsaved), and the track plays that
    /// audio as one clip instead of its devices. A frozen track keeps its original, so Unfreeze
    /// brings everything back; Flatten (or Bounce in Place) makes the audio permanent.
    pub fn freeze_track(&mut self, ti: usize, keep: bool) {
        self.keep_hosted_states();
        let Some(t) = self.song.tracks.get(ti).cloned() else { return };
        if t.frozen.is_some() {
            return;
        }
        // (a take going on now would be lost with it - #1140)
        if t.arm && self.rv.playing && (self.record || self.engine.lock().slot_rec.contains_key(&t.uid)) {
            self.notify(&format!("{} is recording: stop it first, then {}", t.name, if keep { "freeze it" } else { "bounce it" }));
            return;
        }
        if !t.has_clips() {
            self.notify("The track has no clips to render");
            return;
        }
        let sr = (self.engine.lock().sr as u32).max(8000);
        let dir = self.render_dir("Frozen");
        let safe = crate::editops::safe_file_name(&t.name);
        let word = if keep { "Freeze" } else { "Bounce" };
        // (each render a file of its own: one written over would change what undo steps and
        // copies of the track - made from an earlier render - play after a reopen)
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        // (every file written, so those left unused are deleted later - #475)
        let written = std::cell::RefCell::new(Vec::new());
        // (a Surround Panner says where in the room the mixer puts the track, so it goes on doing
        // that for the rendered audio, moved by its own automation and envelopes: baked in, a
        // track behind the listener came from the front - #1337)
        let panner_ids = t.panner_ids();
        let panners: Vec<Device> = t.devices.iter().filter(|d| panner_ids.contains(&d.uid)).cloned().collect();
        let kept = |target| matches!(target, AutoTarget::Device { dev, .. } if panner_ids.contains(&dev));
        let goes_on = |target| kept(target) || matches!(target, AutoTarget::Pan | AutoTarget::Send(_));
        // writes one render and reads it back as an audio clip shaped like `like`
        let to_clip = |data: &[f32], beats: f64, file: String, like: Option<&Clip>| -> Result<Clip, String> {
            let path = dir.join(file).to_string_lossy().to_string();
            let path = crate::engine::write_new_render(data, &path, sr).map_err(|e| format!("Couldn't write the rendered audio: {e}"))?;
            written.borrow_mut().push(path.clone());
            let audio = crate::model::load_audio(&path).map_err(|e| format!("Couldn't read the rendered audio back: {e}"))?;
            let audio = AudioRef { path, data: Some(audio) };
            // (the sends and the pan its clips' envelopes moved go on moving: neither is in the
            // render - #1049, #1608)
            let sends = |over: &[ArrClip]| t.heard_envelopes(over, 0.0, beats, goes_on);
            let mut c = match like {
                // a session clip keeps its name, colour and launch settings; it plays the audio
                Some(l) => {
                    let mut c = rendered_clip(l, audio, beats, rendered_loop_start(l));
                    c.envelopes = sends(&[ArrClip::new(0.0, beats, l.clone())]);
                    c
                }
                None => {
                    let over: Vec<ArrClip> = t.arrangement.iter().filter(|a| a.clip.active).cloned().collect();
                    let mut c = rendered_clip(&Clip { looping: false, ..Clip::midi(&t.name, t.color, beats) }, audio, beats, 0.0);
                    c.envelopes = sends(&over);
                    c
                }
            };
            c.id = crate::model::new_clip_id();
            Ok(c)
        };
        // the arrangement, as one clip from the song start
        let mut arr = Vec::new();
        if !t.arrangement.is_empty() {
            let r = crate::engine::render_track(&self.song, ti, sr).and_then(|(data, beats)| to_clip(&data, beats, format!("{} {word} {} {stamp}.wav", safe.trim(), t.uid), None).map(|c| (c, beats)));
            match r {
                Ok((clip, beats)) => arr = with_envelopes_of(ArrClip::new(0.0, beats, clip), &t, goes_on),
                Err(e) => {
                    self.renders_made.extend(written.take());
                    self.notify(&e);
                    return;
                }
            }
        }
        // each session clip on its own, into the same slot
        let mut slots: Vec<Option<Clip>> = vec![None; t.slots.len()];
        // (the clips are rendered side by side over the processor's cores)
        let filled: Vec<usize> = (0..t.slots.len()).filter(|&s| t.slots[s].is_some()).collect();
        let song = &self.song;
        let renders = crate::par::map(&filled, |&s| crate::engine::render_session_clip(song, ti, s, sr));
        for (&s, rendered) in filled.iter().zip(renders) {
            let Some(c) = t.slots[s].as_ref() else { continue };
            let r = rendered.and_then(|(data, beats)| to_clip(&data, beats, format!("{} {word} {} Slot {} {stamp}.wav", safe.trim(), t.uid, s + 1), Some(c)));
            match r {
                Ok(fc) => slots[s] = Some(fc),
                Err(e) => {
                    self.renders_made.extend(written.take());
                    self.notify(&e);
                    return;
                }
            }
        }
        self.renders_made.extend(written.take());
        if let Some(tt) = self.song.tracks.get_mut(ti) {
            if keep {
                tt.frozen = Some(Box::new(t.clone()));
                tt.freeze_rules = crate::model::FREEZE_RULES;
            } else {
                tt.drop_takes();
            }
            // (a MIDI track's Monitor In is for the keyboard: on the audio track it is now, it played
            // the sound card's input - #1467, as `add_item` found; Unfreeze puts it back)
            if tt.kind != TrackKind::Audio {
                tt.monitor = 1;
            }
            tt.kind = TrackKind::Audio;
            // (no Arm button is shown on it any more to switch it off, and what it recorded was
            // lost - #1140)
            tt.arm = false;
            tt.devices = panners.clone();
            tt.arrangement = arr;
            tt.slots = slots;
            tt.auto.retain(|l| !l.target.leaves_with_freeze(&panner_ids));
        }
        self.sel.set_clip(None);
        self.notify(&format!("{} {}", if keep { "Froze" } else { "Bounced" }, t.name));
        self.changed();
    }

    /// The Set to render `clip` of track `ti` in. On a track frozen since the clip was copied, the
    /// devices it was heard through are in the kept original (its own were gone, and a MIDI clip
    /// came out silent - #1472); a clip of the freeze itself has been through them already.
    fn bounce_song(&mut self, ti: usize, clip: &Clip) -> Result<Song, String> {
        self.keep_hosted_states();
        let mut s = self.song.clone();
        let t = s.tracks.get_mut(ti).ok_or("No such track")?;
        let is_render = clip.audio.as_ref().is_some_and(|a| {
            t.arrangement.iter().map(|x| &x.clip).chain(t.slots.iter().flatten()).any(|c| c.audio.as_ref().is_some_and(|b| b.path == a.path))
        });
        if t.frozen.is_some() && !is_render {
            t.unfreeze();
        }
        if t.kind == TrackKind::Audio && !clip.is_audio() {
            return Err(format!("{} is an audio track now, with no instrument to play the copied MIDI clip", t.name));
        }
        Ok(s)
    }

    /// Renders `clip` through track `ti`'s devices (alone, full level) into a WAV in the bounce
    /// folder and returns it as an audio clip with the clip's name, colour and launch settings.
    pub fn bounce_clip(&mut self, ti: usize, clip: &Clip) -> Result<Clip, String> {
        let mut s = self.bounce_song(ti, clip)?;
        let t = &mut s.tracks[ti];
        if t.slots.is_empty() {
            t.slots.push(None);
        }
        t.slots[0] = Some(clip.clone());
        let sr = (self.engine.lock().sr as u32).max(8000);
        let (data, beats) = crate::engine::render_session_clip(&s, ti, 0, sr)?;
        let mut c = self.bounced_audio(ti, clip, &data, beats, sr)?;
        c.envelopes = Self::bounced_pan(&mut s.tracks[ti], ArrClip::new(0.0, beats, clip.clone()), beats);
        Ok(c)
    }

    /// Renders arrangement piece `a` of track `ti` as it plays there - from its offset (a split
    /// or trimmed piece), with its fades - and returns it as an audio clip (#783).
    pub fn bounce_piece(&mut self, ti: usize, a: &ArrClip) -> Result<Clip, String> {
        let mut s = self.bounce_song(ti, &a.clip)?;
        let t = &mut s.tracks[ti];
        t.arrangement = vec![ArrClip { start: 0.0, ..a.clone() }];
        // (what it plays when it is switched on, as a session clip's render - #1423)
        t.arrangement[0].clip.active = true;
        // (like a session clip's bounce: the piece alone, without the arrangement's automation)
        t.auto.clear();
        // (at the tempos it plays at where it is, not those of the song's start - #1156)
        crate::editops::tempo_from(&mut s, a.start);
        let sr = (self.engine.lock().sr as u32).max(8000);
        let (data, beats) = crate::engine::render_track(&s, ti, sr)?;
        let mut c = self.bounced_audio(ti, &a.clip, &data, beats, sr)?;
        // (the piece's loop is in the audio already, played through to its end)
        c.looping = false;
        c.envelopes = Self::bounced_pan(&mut s.tracks[ti], ArrClip { start: 0.0, ..a.clone() }, beats);
        Ok(c)
    }

    /// The Pan envelope of the bounced clip `a` as it played on track `t` (a copy of it): no render has
    /// it, as it stands in the place of the pan of the track a clip is on (#1608). Centred after the
    /// clip's end, as its ring-out is rendered; none with Split Stereo Pan, which goes its own way.
    fn bounced_pan(t: &mut Track, a: ArrClip, beats: f64) -> Vec<AutoLane> {
        if t.split_pan {
            return vec![];
        }
        t.pan = 0.0;
        t.auto.clear();
        t.heard_envelopes(&[a], 0.0, beats, |t| t == AutoTarget::Pan)
    }

    /// Writes a bounce render of `clip` on track `ti` to the bounce folder and returns it as
    /// an audio clip with the clip's name, colour and launch settings - its markers back at its
    /// start: the render already began where the clip's own Start marker was (#783).
    fn bounced_audio(&mut self, ti: usize, clip: &Clip, data: &[f32], beats: f64, sr: u32) -> Result<Clip, String> {
        let t = self.song.tracks.get(ti).ok_or("No such track")?;
        let uid = t.uid;
        let safe = crate::editops::safe_file_name(&t.name);
        let dir = self.render_dir("Bounced");
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let path = dir.join(format!("{} Bounce {uid} {stamp}.wav", safe.trim())).to_string_lossy().to_string();
        let path = crate::engine::write_new_render(data, &path, sr).map_err(|e| format!("Couldn't write the bounced audio: {e}"))?;
        self.renders_made.push(path.clone());
        let audio = crate::model::load_audio(&path).map_err(|e| format!("Couldn't read the bounced audio back: {e}"))?;
        Ok(rendered_clip(clip, AudioRef { path, data: Some(audio) }, beats, rendered_loop_start(clip)))
    }

    /// The bounce `c` of Arrangement piece `a`, placed where the piece is: as long as it, or - a
    /// clip that doesn't loop - with its ring-out.
    fn bounced_place(a: &ArrClip, c: Clip) -> ArrClip {
        ArrClip::new(a.start, if a.clip.looping { a.len } else { c.length }, c)
    }

    /// Puts a groove into the Set's Groove Pool (once: a groove already there by that name is
    /// reused) and returns its place in the pool.
    pub fn add_to_groove_pool(&mut self, g: crate::library::GrooveFile) -> usize {
        if let Some(i) = self.song.groove_pool.iter().position(|p| p.groove.name == g.name) {
            return i;
        }
        self.song.groove_pool.push(crate::model::PoolGroove::new(g));
        self.changed();
        self.song.groove_pool.len() - 1
    }

    /// Gives clip `sel` a pool groove to play with (None takes it off); its notes stay as written.
    pub fn assign_groove(&mut self, sel: ClipSel, g: Option<usize>) {
        if let Some(c) = self.clip_mut(sel)
            && !c.is_audio() {
                c.groove = g;
                self.changed();
            }
    }

    /// Takes groove `i` out of the pool; clips using it lose it, later ones move down one.
    pub fn remove_pool_groove(&mut self, i: usize) {
        if i >= self.song.groove_pool.len() {
            return;
        }
        self.song.groove_pool.remove(i);
        // (on every track and each frozen track's kept original alike, take lanes too: the
        // original's numbers stayed, and pointed at other grooves after Unfreeze - #937)
        for t in self.song.tracks.iter_mut() {
            t.each_clip_mut(&mut |c| {
                c.groove = match c.groove {
                    Some(g) if g == i => None,
                    Some(g) if g > i => Some(g - 1),
                    other => other,
                }
            });
        }
        self.changed();
    }

    /// Extract Groove(s): the selected clip's feel (how early or late each 1/16 step is played,
    /// and how loud) is saved as a groove in User Library > Grooves, ready to apply to other
    /// clips from the browser. An audio clip's hits are found from its loudness.
    pub fn extract_groove(&mut self, sel: ClipSel) {
        let Some(crate::convert::Source { clip: c, region, .. }) = self.clip_source(sel) else { return };
        let (notes, len) = match c.is_audio() {
            true => (crate::library::notes_from_audio(&c, self.song.tempo, region.from, region.to), region.to - region.from),
            // (the notes that sound: one switched off gave the groove its timing - #1244)
            false => (c.notes.iter().filter(|n| !n.off).copied().collect(), c.length),
        };
        if notes.is_empty() {
            self.notify("The clip has no notes or hits to take a groove from");
            return;
        }
        let g = crate::library::groove_from_notes(&c.name, &notes, len.max(0.25));
        match crate::library::save_groove(&g) {
            Ok(path) => {
                crate::browser::refresh_folders();
                let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                // like the original, an extracted groove lands in the Groove Pool too
                let mut g = g.clone();
                g.name = name.clone();
                self.add_to_groove_pool(g);
                self.notify(&format!("Extracted groove \"{name}\" into User Library > Grooves"));
            }
            Err(e) => self.notify(&format!("Couldn't save the groove: {e}")),
        }
    }

    /// Bounce to New Track (Ctrl+B): the selected clip, played through its track's devices,
    /// becomes audio on a new audio track right after it (same slot, or same place in the
    /// arrangement). The original clip and track stay as they are.
    pub fn bounce_to_new_track(&mut self) {
        if self.clip_is_elsewhere() {
            return;
        }
        let (ti, clip, at) = match self.sel.clip() {
            Some(ClipSel::Slot(t, s)) => match self.clip_ref(ClipSel::Slot(t, s)).cloned() {
                Some(c) => (t, c, Err(s)),
                None => return,
            },
            Some(ClipSel::Arr(t, i)) => match self.song.tracks.get(t).and_then(|tr| tr.arrangement.get(i)).cloned() {
                Some(a) => (t, a.clip.clone(), Ok(a)),
                None => return,
            },
            None => {
                self.notify("Select a clip to bounce");
                return;
            }
        };
        let made = match &at {
            Ok(a) => self.bounce_piece(ti, a),
            Err(_) => self.bounce_clip(ti, &clip),
        };
        let bounced = match made {
            Ok(c) => c,
            Err(e) => {
                self.notify(&e);
                return;
            }
        };
        let src = &self.song.tracks[ti];
        let (color, name, group) = (src.color, src.name.clone(), src.group);
        // (a Surround Panner isn't in the render: a copy of it places the bounce in the room, moved
        // as it was there - without it the clip came from the front pair - #1416)
        let mut panners: Vec<Device> = src.devices.iter().filter(|d| d.kind == "surround_panner").cloned().collect();
        let theirs = |target| matches!(target, AutoTarget::Device { dev, .. } if panners.iter().any(|d| d.uid == dev));
        let mut lanes: Vec<AutoLane> = src.auto.iter().filter(|l| theirs(l.target)).cloned().collect();
        let mut bounced = bounced;
        let over = match &at {
            Ok(a) => ArrClip { start: 0.0, ..a.clone() },
            Err(_) => ArrClip::new(0.0, bounced.length, clip.clone()),
        };
        bounced.envelopes.extend(src.heard_envelopes(&[over], 0.0, bounced.length, theirs));
        let map = self.own_devices(&mut panners);
        crate::model::remap_lanes(&mut lanes, &map);
        crate::model::remap_lanes(&mut bounced.envelopes, &map);
        let ni = self.song.add_track(TrackKind::Audio, ti + 1);
        self.sel.track_inserted(ni);
        {
            let nt = &mut self.song.tracks[ni];
            nt.color = color;
            nt.name = format!("{name} Bounce");
            nt.group = group;
            nt.devices = panners;
            nt.auto.extend(lanes);
        }
        self.song.fix();
        match at {
            Err(s) => {
                self.song.tracks[ni].slots[s] = Some(bounced);
                self.sel.set_clip(Some(ClipSel::Slot(ni, s)));
            }
            Ok(a) => {
                self.song.tracks[ni].arrangement.push(Self::bounced_place(&a, bounced));
                self.sel.set_clip(Some(ClipSel::Arr(ni, 0)));
            }
        }
        self.sel.set_track(TrackRef::Track(ni));
        self.notify(&format!("Bounced {} to a new track", clip.name));
        self.changed();
    }

    /// Paste Bounced Audio (Ctrl+Alt+V): the copied clip, played through the track it was
    /// copied from, is pasted as audio where a paste would go (an audio track's slot or the
    /// arrangement at the insert marker).
    pub fn paste_bounced_audio(&mut self) {
        let copied = match &self.clipboard {
            Some(c @ (Clipboard::Clip(_) | Clipboard::Arr(_))) => c.clone(),
            _ => {
                self.notify("Copy a clip first, then paste it as bounced audio");
                return;
            }
        };
        let Some(ti) = self.clip_src.and_then(|u| self.song.tracks.iter().position(|t| t.uid == u)) else {
            self.notify("The track the clip was copied from is gone");
            return;
        };
        // (an Arrangement clip as the piece it is there - from its offset, with its length and
        // fades - as Bounce to New Track does: the whole clip it was cut from came out - #1162)
        let made = match &copied {
            Clipboard::Arr(a) => self.bounce_piece(ti, a).map(|c| Clipboard::Arr(Self::bounced_place(a, c))),
            Clipboard::Clip(c) => self.bounce_clip(ti, c).map(Clipboard::Clip),
            _ => return,
        };
        let bounced = match made {
            Ok(c) => c,
            Err(e) => {
                self.notify(&e);
                return;
            }
        };
        let keep = self.clipboard.replace(bounced);
        self.paste();
        self.clipboard = keep;
        // (the track it lands on places it in the room, not the one it came from - #1416)
        if self.song.surround && self.song.tracks[ti].devices.iter().any(|d| d.kind == "surround_panner" && d.on) {
            self.notify(&format!("{} - without the Surround Panner of {}", self.status, self.song.tracks[ti].name));
        }
    }

    /// Group Tracks (Ctrl+G): the selected track goes into a new group track put just before it
    /// (a track already in a group moves into the new one). The group hears its members (Monitor
    /// In) and plays them through its own devices and fader.
    pub fn group_selected_track(&mut self) {
        let sel = self.selected_tracks();
        let Some(gi) = self.song.group_tracks(&sel) else { return };
        self.sel.set_track(TrackRef::Track(gi));
        self.sel_more.clear();
        self.sel.set_clip(None);
        self.head_sel_at = Some((self.sel.track(), None));
        self.changed();
    }

    /// A double-click on a track's title: the Device View with that track's devices opens, or
    /// closes when it already shows them.
    pub fn toggle_track_devices(&mut self, tr: TrackRef) {
        let showing = self.show_detail && self.detail == DetailMode::Devices && self.sel.track() == tr;
        self.sel.set_track(tr);
        if showing {
            self.show_detail = false;
        } else {
            self.show_detail = true;
            self.detail = DetailMode::Devices;
        }
    }

    /// A right-click on track `tr`'s header, before its menu opens: one of several picked tracks
    /// keeps them all picked (the menu acts on them all); another track is picked alone.
    pub(crate) fn pick_for_track_menu(&mut self, tr: TrackRef) {
        let keep = matches!(tr, TrackRef::Track(ti) if self.selected_tracks().contains(&ti));
        if !keep {
            self.sel.set_track(tr);
            self.sel_more.clear();
        }
    }

    /// A click on a track's name plate (Session or Arrangement): selects it, or with Ctrl adds
    /// or removes it, with Shift picks every shown track from the selected one to it.
    pub fn pick_track_header(&mut self, tr: TrackRef, mods: egui::Modifiers) {
        let head_active = self.head_sel_at == Some((self.sel.track(), self.sel.clip()));
        if let (true, true, TrackRef::Track(ti), TrackRef::Track(anchor)) = (mods.command || mods.shift, head_active, tr, self.sel.track()) {
            let uid = self.song.tracks[ti].uid;
            if mods.shift {
                let vis = self.visible_tracks();
                let (a, b) = (vis.iter().position(|&v| v == anchor), vis.iter().position(|&v| v == ti));
                if let (Some(a), Some(b)) = (a, b) {
                    self.sel_more = vis[a.min(b)..=a.max(b)].iter().map(|&v| self.song.tracks[v].uid).collect();
                }
            } else if ti != anchor {
                if let Some(k) = self.sel_more.iter().position(|u| *u == uid) {
                    self.sel_more.remove(k);
                } else {
                    self.sel_more.push(uid);
                }
            }
            return;
        }
        self.sel.set_track(tr);
        self.sel_locator = None;
        self.sel_more.clear();
        self.sel.set_device(None);
        self.detail = DetailMode::Devices;
        // picking a track lets go of the picked clip (like the original), so Del then works
        // on the track
        self.sel.set_clip(None);
        self.sel_scene = None;
        self.arr_sel = None;
        self.head_sel_at = Some((tr, self.sel.clip()));
    }

    /// Picks device `di` of the shown chain (a click on it, or its title dragged): the clip and
    /// the time selection are let go, so Delete takes the device (#1269).
    pub fn pick_device(&mut self, di: usize) {
        self.sel.set_device(Some(di));
        self.sel.set_clip(None);
        self.arr_sel = None;
    }

    /// The scene picked in the Main column, while nothing else has been picked since.
    pub fn picked_scene(&self) -> Option<usize> {
        match self.sel_scene {
            Some((s, tr)) if self.sel.clip().is_none() && tr == self.sel.track() && s < self.song.scenes.len() => Some(s),
            _ => None,
        }
    }

    /// The picked scene, when Delete and Duplicate mean it: the Session View is up and was
    /// clicked last (not a device).
    pub(crate) fn scene_in_hand(&self) -> Option<usize> {
        self.picked_scene().filter(|_| self.view == View::Session && self.main_focus)
    }

    /// Picks scene `s` (as a click on it does): the clip slot, the clips picked with it, the
    /// time selection, the locator and the track name plate let go.
    pub fn pick_scene(&mut self, s: usize) {
        self.sel.set_clip(None);
        if !self.sel.multi().is_empty() {
            self.sel.set_multi(vec![]);
        }
        (self.arr_sel, self.sel_locator) = (None, None);
        self.head_sel_at = None;
        self.sel_more.clear();
        self.sel_scene = Some((s, self.sel.track()));
    }

    /// The block of clip slots picked with Shift: the shown tracks it spans and its first and
    /// last scene; None when only one slot (or none) is picked.
    pub fn slot_block(&self) -> Option<(Vec<usize>, usize, usize)> {
        let (ta, sa) = self.sel.slot_anchor()?;
        let Some(ClipSel::Slot(tb, sb)) = self.sel.clip() else { return None };
        let vis = self.visible_tracks();
        let (a, b) = (vis.iter().position(|&v| v == ta)?, vis.iter().position(|&v| v == tb)?);
        Some((vis[a.min(b)..=a.max(b)].to_vec(), sa.min(sb), sa.max(sb)))
    }

    /// Whether slot (track `ti`, scene `s`) is picked: the selected one or inside a Shift block.
    pub fn slot_picked(&self, ti: usize, s: usize) -> bool {
        self.sel.clip() == Some(ClipSel::Slot(ti, s)) || self.sel.slot_anchor().is_some() && self.slot_block().is_some_and(|(ts, a, b)| ts.contains(&ti) && (a..=b).contains(&s))
    }

    /// Shift+click on a slot: a block from the selected slot to this one.
    pub fn extend_slot_block(&mut self, ti: usize, s: usize) {
        let anchor = match (self.slot_block(), self.sel.clip()) {
            (Some(_), _) => self.sel.slot_anchor(),
            (None, Some(ClipSel::Slot(t, s0))) => Some((t, s0)),
            _ => None,
        };
        self.sel.set_slot_block(anchor.unwrap_or((ti, s)), (ti, s));
        self.sel.set_track(TrackRef::Track(ti));
    }

    /// Whether track `tr`'s name plate shows as picked (light blue).
    pub fn header_picked(&self, tr: TrackRef) -> bool {
        let head_active = self.head_sel_at == Some((self.sel.track(), self.sel.clip()));
        if !head_active {
            return false;
        }
        if self.sel.track() == tr {
            return true;
        }
        match tr {
            TrackRef::Track(i) => self.song.tracks.get(i).is_some_and(|t| self.sel_more.contains(&t.uid)),
            _ => false,
        }
    }

    /// The tracks picked together: the selected track plus those Ctrl- or Shift-clicked on
    /// their name plates while the name plates are what is selected.
    pub fn selected_tracks(&self) -> Vec<usize> {
        let TrackRef::Track(ti) = self.sel.track() else { return Vec::new() };
        let mut v = vec![ti];
        if self.head_sel_at == Some((self.sel.track(), self.sel.clip())) {
            v.extend(self.sel_more.iter().filter_map(|u| self.song.tracks.iter().position(|t| t.uid == *u)));
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Ungroup: the group track goes; what was inside it moves up a level (to Main at the top).
    pub fn ungroup(&mut self, gi: usize) {
        if self.song.ungroup(gi) {
            self.sel.set_track(TrackRef::Track(gi.min(self.song.tracks.len().saturating_sub(1))));
            self.sel_more.clear();
            self.sel.set_clip(None);
            self.changed();
        }
    }

    /// Puts track `ti` into group `gid` (or takes it out with None); a group takes everything
    /// inside it along.
    pub fn set_track_group(&mut self, ti: usize, gid: Option<u64>) {
        if let Some(ni) = self.song.set_group(ti, gid) {
            self.sel.set_track(TrackRef::Track(ni));
            self.sel_more.clear();
            self.sel.set_clip(None);
            self.changed();
        }
    }

    /// The tracks shown as columns and lanes: whatever sits in a folded group (at any depth) is
    /// hidden.
    pub fn visible_tracks(&self) -> Vec<usize> {
        let folded: Vec<u64> = self.song.tracks.iter().filter(|t| t.is_group && t.group_folded).map(|t| t.uid).collect();
        (0..self.song.tracks.len()).filter(|&i| !self.song.ancestors(i).iter().any(|g| folded.contains(g))).collect()
    }

    /// The tracks an Arrangement time selection from lane `t0` to lane `t1` covers: the visible
    /// ones between them, and every track inside a folded group among those (at any depth) - its
    /// lane stands for them all, and the selection shows their clips picked. Delete, moves and
    /// the time commands all take their tracks from here (#817: they walked the visible lanes
    /// only, and left a folded group's clips).
    pub fn arr_sel_tracks(&self, t0: usize, t1: usize) -> Vec<usize> {
        let (lo, hi) = (t0.min(t1), t0.max(t1));
        let mut v = vec![];
        for t in self.visible_tracks().into_iter().filter(|&t| t >= lo && t <= hi) {
            v.push(t);
            if self.song.tracks[t].is_group && self.song.tracks[t].group_folded {
                v.extend(self.group_members(t));
            }
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The sounding tracks inside group track `gi` (at any depth).
    pub fn group_members(&self, gi: usize) -> Vec<usize> {
        let Some(uid) = self.song.tracks.get(gi).filter(|t| t.is_group).map(|t| t.uid) else { return Vec::new() };
        self.song.descendants(uid).into_iter().filter(|&i| !self.song.tracks[i].is_group).collect()
    }

    /// A group's slot launch button: plays the clips in row `s` of every track inside the group
    /// and stops the ones with nothing there, like a scene launch for just those tracks.
    pub fn launch_group_row(&mut self, gi: usize, s: usize) {
        let uids: Vec<u64> = self.group_members(gi).into_iter().map(|i| self.song.tracks[i].uid).collect();
        if !uids.is_empty() {
            self.engine.lock().launch_row(s, &uids);
        }
    }

    /// Stop All Clips (the button, a mapped control, an assistant): every slot take finishes
    /// first - its input went on recording into the slot until the transport stopped (#675) -
    /// then every clip stops.
    pub fn stop_all_clips(&mut self) {
        let recording: Vec<u64> = self.engine.lock().slot_rec.keys().copied().collect();
        for u in recording {
            self.finish_slot_take(u);
        }
        self.engine.lock().stop_all_clips();
    }

    /// A stop button: stops the track, or for a group every track inside it.
    pub fn stop_track_or_group(&mut self, uid: u64) {
        let gi = self.song.tracks.iter().position(|t| t.uid == uid && t.is_group);
        let uids: Vec<u64> = match gi {
            Some(gi) => self.group_members(gi).into_iter().map(|i| self.song.tracks[i].uid).collect(),
            None => vec![uid],
        };
        // a track recording into a slot finishes its take first
        for u in &uids {
            if self.engine.lock().slot_rec.contains_key(u) {
                self.finish_slot_take(*u);
            }
        }
        let mut e = self.engine.lock();
        for u in uids {
            e.stop_track(u);
        }
    }

    /// Unfreeze Track: the track goes back to how it was before freezing.
    pub fn unfreeze_track(&mut self, ti: usize) {
        if self.song.tracks.get_mut(ti).is_some_and(Track::unfreeze) {
            self.song.fix();
            self.changed();
        }
    }

    /// Flatten: a frozen track keeps its rendered audio for good.
    pub fn flatten_track(&mut self, ti: usize) {
        if let Some(tt) = self.song.tracks.get_mut(ti)
            && tt.frozen.take().is_some() {
                tt.freeze_rules = 0;
                tt.drop_takes();
                self.changed();
            }
    }

    /// Create Fade: short fades at both ends of the selected arrangement audio clip.
    pub fn create_fade(&mut self) {
        let Some(ClipSel::Arr(ti, ci)) = self.shown_clip() else { return };
        let short = (0.004 * self.song.tempo / 60.0).max(1.0 / 16.0);
        if let Some(a) = self.song.tracks.get_mut(ti).and_then(|t| t.arrangement.get_mut(ci))
            && a.clip.is_audio() {
                let before = (a.fade_in, a.fade_out, a.fade_in_from, a.fade_out_to);
                // only a fade shorter than the short one is lengthened to it (a longer fade the
                // person drew stays as drawn), and only into the room the other leaves - as
                // dragging a handle does - so the two never overlap and dip the middle
                let room = |other: f64, len: f64| (len - other.min(len)).max(0.0);
                if a.fade_in < short {
                    a.fade_in = a.fade_in.max(short.min(a.len * 0.5).min(room(a.fade_out, a.len)));
                }
                if a.fade_out < short {
                    a.fade_out = a.fade_out.max(short.min(a.len * 0.5).min(room(a.fade_in, a.len)));
                }
                // from and to silence, also on a piece cut out of a longer fade, which carried a
                // level (and may run past the piece's end): Create Fades is for the clicks at the
                // ends
                if a.fade_in_from > 0.0 {
                    a.fade_in_from = 0.0;
                    a.fade_in = a.fade_in.min(a.len);
                }
                if a.fade_out_to > 0.0 {
                    a.fade_out_to = 0.0;
                    a.fade_out = a.fade_out.min(a.len);
                }
                // (such a fade made to start at silence may now meet the other: both shortened
                // in proportion so they fit; fades drawn by hand never overlap, so stay)
                if a.fade_in + a.fade_out > a.len + 1e-9 {
                    let k = a.len / (a.fade_in + a.fade_out);
                    a.fade_in *= k;
                    a.fade_out *= k;
                }
                // (nothing to do: no change, no empty undo step)
                if (a.fade_in, a.fade_out, a.fade_in_from, a.fade_out_to) != before {
                    self.changed();
                }
            }
    }

    /// Whether Create Fade can work now (an arrangement audio clip is selected).
    pub fn can_create_fade(&self) -> bool {
        matches!(self.shown_clip(), Some(ClipSel::Arr(ti, ci)) if self.song.tracks.get(ti).and_then(|t| t.arrangement.get(ci)).is_some_and(|a| a.clip.is_audio()))
    }

    /// The locator at the play position, if there is one (within a hair).
    pub fn locator_here(&self) -> Option<usize> {
        let cur = if self.rv.playing { self.rv.beat } else { self.start_marker };
        self.song.locators.iter().position(|l| (l.beat - cur).abs() < 1e-6)
    }

    /// Set / Delete Locator: adds a locator at the play position, or removes the one there.
    pub fn set_or_delete_locator(&mut self) {
        if let Some(i) = self.locator_here() {
            let name = self.song.locators.remove(i).name;
            self.notify(&format!("Deleted locator {name}"));
        } else {
            let cur = self.locator_beat();
            // new locators are numbered, like the original's
            let mut n = self.song.locators.len() + 1;
            while self.song.locators.iter().any(|l| l.name == n.to_string()) {
                n += 1;
            }
            self.song.locators.push(Locator { beat: cur, name: n.to_string() });
            self.song.locators.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        }
        self.changed();
    }

    pub fn select_all(&mut self) {
        if self.detail == DetailMode::Clip
            && let Some(c) = self.sel.clip().and_then(|c| self.clip_ref(c)) {
                self.sel.set_notes((0..c.notes.len()).collect());
                // (they are what the next Delete, Cut or Copy means: it took the clip)
                self.pr_focus = true;
            }
    }

    pub fn quantize_selected(&mut self) {
        if self.clip_out_of_sight() {
            return;
        }
        let g = self.pr_grid;
        let sel = self.sel.notes().clone();
        // an audio clip: its hits moved onto the grid by warp markers
        if let Some(cs) = self.sel.clip()
            && let Some(mut q) = self.clip_source(cs).map(|s| s.clip).filter(|c| c.is_audio())
        {
            let n = crate::editops::quantize_audio(&mut q, g, 1.0, self.song.tempo);
            // (a clip quantized to nothing is left as it was)
            if n > 0
                && let Some(c) = self.clip_mut(cs)
                && (c.warp, c.warp_bpm, &c.warp_markers) != (q.warp, q.warp_bpm, &q.warp_markers)
            {
                (c.warp, c.warp_bpm, c.warp_markers) = (q.warp, q.warp_bpm, q.warp_markers);
                self.changed();
            }
            self.notify(&format!("Quantized {n} hits of the audio onto the grid"));
            return;
        }
        if let Some(c) = self.sel.clip().and_then(|c| self.clip_mut(c)) {
            let mut any = false;
            let span = crate::model::PlaySpan::of(c);
            for (i, n) in c.notes.iter_mut().enumerate() {
                if sel.is_empty() || sel.contains(&i) {
                    // (never out of what the clip plays: one played early for the next downbeat went
                    // onto the clip's end, silent - #1445)
                    let to = span.keep(n.start, (n.start / g).round() * g);
                    any |= crate::model::moved(&mut n.start, to);
                }
            }
            if any {
                self.changed();
                self.notify("Quantized");
            } else {
                self.notify("Nothing to quantize: the notes are on the grid");
            }
        }
    }
    // -------------------------------------------------------------- keyboard

    /// Opens a hosted plug-in's own editor window, or closes it when it is open.
    pub fn toggle_plugin_window(&mut self, uid: u64, name: &str) {
        if let Some(k) = self.plug_editors.iter().position(|(u, _)| *u == uid) {
            let (_, mut ed) = self.plug_editors.remove(k);
            // (the plug-in may leave its own drawing context behind: AbleCraft's comes back)
            let _keep = crate::glkeep::GlKeep::new();
            ed.close();
            drop(ed);
            return;
        }
        self.open_plugin_window(uid, name);
    }

    /// After the engine was built again for a new sample rate, the open plug-in windows are
    /// moved onto the new instances: each old window (its instance no longer played) is closed
    /// and the plug-in's window opened again on the one the engine plays - its knobs changed
    /// nothing before (#1016). One whose plug-in has no window now is closed and said.
    pub(crate) fn rebind_plugin_windows(&mut self) {
        if self.plug_editors.is_empty() {
            return;
        }
        let now = self.engine.lock().rebuilds;
        if now == self.editors_rebuild {
            return;
        }
        self.editors_rebuild = now;
        let _keep = crate::glkeep::GlKeep::new();
        for (uid, mut old) in std::mem::take(&mut self.plug_editors) {
            old.close();
            drop(old);
            let handle = self.engine.lock().editor_handle(uid);
            match handle.map(|mut h| h.open().map(|()| h)) {
                Some(Ok(h)) => self.plug_editors.push((uid, h)),
                Some(Err(e)) => self.notify(&format!("A plug-in's window couldn't open again at the new sample rate: {e}")),
                None => self.notify("A plug-in's window closed: it isn't running at the new sample rate"),
            }
        }
    }

    /// Opens (or raises) a hosted plug-in's own editor window.
    pub fn open_plugin_window(&mut self, uid: u64, name: &str) {
        let _keep = crate::glkeep::GlKeep::new();
        // (only the editor's handle is taken with the engine held; the window is made with the
        // engine let go: a plug-in that waits for its own sound while it builds its window -
        // or simply takes long - froze AbleCraft, the sound card waiting on the engine)
        if let Some(k) = self.plug_editors.iter().position(|(u, _)| *u == uid) {
            if let Err(e) = self.plug_editors[k].1.open() {
                log::warn!("{name}: its window didn't open: {e}");
                self.notify(&format!("{name}: {e}"));
            }
            return;
        }
        let (handle, rebuilds) = {
            let mut rt = self.engine.lock();
            (rt.editor_handle(uid), rt.rebuilds)
        };
        match handle {
            Some(mut h) => match h.open() {
                Ok(()) => {
                    log::info!("{name}: its window opened");
                    self.editors_rebuild = rebuilds;
                    self.plug_editors.push((uid, h));
                }
                Err(e) => {
                    log::warn!("{name}: its window didn't open: {e}");
                    self.notify(&format!("{name}: {e}"));
                }
            },
            None => {
                log::warn!("{name}: no window to open (it has no editor, or it isn't running)");
                self.notify(&format!("{name}: this plug-in has no editor, or it isn't running"));
            }
        }
    }

    /// Auto-arm, like the original: while no track is armed by hand, the selected MIDI track
    /// that has an instrument is ready to record - its empty slots show record circles and it
    /// hears the keyboard.
    pub fn auto_armed(&self, ti: usize) -> bool {
        let Some(t) = self.song.tracks.get(ti) else { return false };
        self.sel.track() == TrackRef::Track(ti)
            && t.kind == TrackKind::Midi
            && !t.is_group
            && t.frozen.is_none()
            && t.devices.iter().any(|d| d.is_instrument())
            && !self.song.tracks.iter().any(|o| o.arm)
    }

    /// Where the button was pressed this frame, if it was - not on the menu bar nor in an open menu (a
    /// popup, above the views): what was being worked on stays so, for choosing Edit > Delete there
    /// to act on it.
    pub(crate) fn pressed_in_views(&self, ui: &egui::Ui) -> Option<egui::Pos2> {
        let pp = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten())?;
        let on_menu = self.menu_bar_rect.contains(pp) || ui.ctx().layer_id_at(pp).is_some_and(|l| matches!(l.order, egui::Order::Foreground | egui::Order::Tooltip | egui::Order::Debug));
        (!on_menu).then_some(pp)
    }

    /// Remembers whether the last click landed in `area` (the Session or Arrangement view).
    pub fn note_focus(&mut self, ui: &egui::Ui, area: Rect) {
        // (Edit > Duplicate took the track, not the scene picked before the menu was opened - #1622)
        if let Some(pp) = self.pressed_in_views(ui) {
            self.main_focus = area.contains(pp);
        }
    }

    /// The arrow keys outside the note editor and the browser (which handle their own), in the
    /// panel last clicked, as the original's documentation describes them:
    /// - Session View: move the selected clip slot (Up/Down between scenes, Left/Right between
    ///   the shown tracks); Enter launches it.
    /// - Arrangement View: Left/Right move the insert marker (or the time selection) by the
    ///   grid, Shift+Left/Right extend or shorten the time selection; Up/Down select the track
    ///   above or below (the time selection follows).
    /// - Device View: Left/Right select the previous or next device in the chain.
    ///
    /// Returns whether the key was used.
    pub fn arrow_key(&mut self, key: Key, shift: bool) -> bool {
        let (dx, dy): (i64, i64) = match key {
            Key::ArrowLeft => (-1, 0),
            Key::ArrowRight => (1, 0),
            Key::ArrowUp => (0, -1),
            Key::ArrowDown => (0, 1),
            _ => return false,
        };
        if self.pr_focus && self.show_detail && self.detail == DetailMode::Clip {
            return false;
        }
        if self.dev_focus && self.show_detail && self.detail == DetailMode::Devices {
            if dx != 0 {
                let n = self.song.track(self.sel.track()).map(|t| t.devices.len()).unwrap_or(0);
                if n > 0 {
                    let cur = self.sel.device().map(|d| d as i64).unwrap_or(if dx > 0 { -1 } else { n as i64 });
                    // (as a click on it: the clip kept its pick, and Delete took that - #1619)
                    self.pick_device((cur + dx).clamp(0, n as i64 - 1) as usize);
                }
                return true;
            }
            return false;
        }
        if !self.main_focus {
            return false;
        }
        match self.view {
            View::Session => {
                let vis = self.visible_tracks();
                if vis.is_empty() {
                    return false;
                }
                let n_sc = self.song.scenes.len().max(1);
                let cur = if let Some(sc) = self.picked_scene() {
                    SessPick::Scene(sc)
                } else if let (true, TrackRef::Track(t)) = (self.sel.clip().is_none() && self.head_sel_at == Some((self.sel.track(), None)), self.sel.track()) {
                    SessPick::Head(t)
                } else {
                    match self.sel.clip() {
                        Some(ClipSel::Slot(t, s)) => SessPick::Slot(t, s),
                        // nothing picked yet: the selected track's first slot is where a step starts
                        _ => SessPick::Slot(if let TrackRef::Track(t) = self.sel.track() { t } else { vis[0] }, 0),
                    }
                };
                let fresh = !matches!(self.sel.clip(), Some(ClipSel::Slot(..))) && matches!(cur, SessPick::Slot(..));
                let anchor = self.slot_block().and(self.sel.slot_anchor());
                let (next, anchor) = session_step(if fresh { SessPick::Start(match cur { SessPick::Slot(t, _) => t, _ => vis[0] }) } else { cur }, anchor, dx, dy, shift, &vis, n_sc);
                match next {
                    SessPick::Scene(sc) => self.pick_scene(sc),
                    SessPick::Head(t) => self.pick_track_header(TrackRef::Track(t), egui::Modifiers::NONE),
                    SessPick::Slot(t, s) => {
                        self.sel.set_slot_block(anchor.unwrap_or((t, s)), (t, s));
                        self.sel.set_track(TrackRef::Track(t));
                        self.sel_scene = None;
                        self.sel_more.clear();
                    }
                    _ => {}
                }
                true
            }
            View::Arrange => {
                let g = self.arr_grid();
                if dx != 0 {
                    // (to the grid lines before or after, as they are drawn - #1282)
                    let (lines, on) = (self.arr_lines(g), dx > 0);
                    match self.arr_sel {
                        // Shift: the edge away from where it grew moves (it grows or shrinks by a
                        // grid step): its start when it grew leftwards from the insert marker -
                        // only its end moved, so a second Shift+Left did nothing (#977)
                        Some((a, b, t0, t1)) if shift => {
                            if (b - self.start_marker).abs() < 1e-9 && a < b {
                                let na = lines.step(a, on).min(lines.apart(b, false));
                                self.arr_sel = Some((na, b, t0, t1));
                            } else {
                                let nb = lines.step(b, on).max(lines.apart(a, true));
                                self.arr_sel = Some((a, nb, t0, t1));
                            }
                        }
                        // a time selection moves along
                        Some((a, b, t0, t1)) => {
                            let na = lines.step(a, on);
                            self.arr_sel = Some((na, na + (b - a), t0, t1));
                            self.move_insert_marker(na);
                        }
                        None if shift => {
                            // a selection grows from the insert marker
                            let a = self.start_marker;
                            let ti = if let TrackRef::Track(t) = self.sel.track() { t } else { 0 };
                            let to = lines.step(a, on);
                            if to != a {
                                self.arr_sel = Some((a.min(to), a.max(to), ti, ti));
                            }
                        }
                        None => {
                            self.set_position(lines.step(self.start_marker, on));
                        }
                    }
                    return true;
                }
                // Up / Down: the track above or below; a time selection moves with it
                let vis = self.visible_tracks();
                if vis.is_empty() {
                    return false;
                }
                let cur = match self.sel.track() {
                    TrackRef::Track(t) => vis.iter().position(|&v| v == t).unwrap_or(0) as i64,
                    _ => 0,
                };
                let nt = vis[(cur + dy).clamp(0, vis.len() as i64 - 1) as usize];
                self.sel.set_track(TrackRef::Track(nt));
                self.sel.set_clip(None);
                if let Some((a, b, t0, t1)) = self.arr_sel {
                    self.arr_sel = Some(if shift { (a, b, t0.min(nt), t1.max(nt)) } else { (a, b, nt, nt) });
                }
                true
            }
        }
    }

    /// A mappable control drawn this frame (only collected in Key Map mode).
    pub fn map_spot(&mut self, r: Rect, t: MapTarget) {
        if (self.key_map_mode || self.midi_map_mode) && r.width() > 1.0 && r.height() > 1.0 {
            self.map_spots.push((r, t));
        }
    }

    /// What a mapped key does: the same as clicking its control.
    pub fn run_mapping(&mut self, t: MapTarget) {
        self.run_mapping_in(t, (0.0, 1.0));
    }

    /// A mapped key with its Min..Max range (0..1 of a knob's travel).
    pub fn run_mapping_in(&mut self, t: MapTarget, (lo, hi): (f32, f32)) {
        self.remote_in_at = self.ui_now;
        let before = self.mix_now();
        let ti_of = |app: &App, u: u64| app.song.tracks.iter().position(|x| x.uid == u);
        if let MapTarget::Volume(u) | MapTarget::Pan(u) | MapTarget::Send(u, _) = t {
            // the mixer's knobs flip between the mapping's Min and Max
            let song = &mut self.song;
            let Some(tr) = song.tracks.iter_mut().chain(song.returns.iter_mut()).chain(std::iter::once(&mut song.master)).find(|x| x.uid == u) else { return };
            let target = match t {
                MapTarget::Volume(_) => AutoTarget::Volume,
                MapTarget::Pan(_) => AutoTarget::Pan,
                MapTarget::Send(_, k) => AutoTarget::Send(k as usize),
                _ => return,
            };
            let cur = target.current_norm(tr).unwrap_or(0.0);
            let next = crate::model::flip_norm(cur, lo, hi);
            match target {
                AutoTarget::Volume => tr.volume_db = target.denorm(tr, next).unwrap_or(tr.volume_db),
                AutoTarget::Pan => tr.pan = target.denorm(tr, next).unwrap_or(tr.pan),
                AutoTarget::Send(k) => {
                    if let Some(sv) = tr.sends.get_mut(k) {
                        *sv = next.clamp(0.0, 1.0);
                    }
                }
                _ => {}
            }
            self.write_rides(&before);
            self.changed();
            return;
        }
        match t {
            MapTarget::Slot(u, s) => {
                if let Some(ti) = ti_of(self, u) {
                    if self.song.tracks[ti].slots.get(s).is_some_and(|c| c.is_some()) {
                        self.launch_clip(ti, s);
                    } else {
                        self.stop_track_or_group(u);
                    }
                }
            }
            MapTarget::Scene(s) => {
                if s < self.song.scenes.len() {
                    self.launch_scene(s);
                }
            }
            MapTarget::TrackStop(u) => self.stop_track_or_group(u),
            MapTarget::StopAll => self.stop_all_clips(),
            MapTarget::Activator(u) | MapTarget::Solo(u) | MapTarget::Arm(u) => {
                let Some(ti) = ti_of(self, u) else { return };
                let tr = &mut self.song.tracks[ti];
                match t {
                    MapTarget::Activator(_) => tr.mute = !tr.mute,
                    MapTarget::Solo(_) => tr.solo = !tr.solo,
                    _ if !tr.can_arm() => return self.cant_arm(ti),
                    _ => tr.arm = !tr.arm,
                }
                self.changed();
            }
            MapTarget::Play => self.play_from_marker(),
            MapTarget::Stop => self.stop_pressed(),
            MapTarget::DeviceOn(du) | MapTarget::DeviceParam(du, _) => {
                let Some(d) = self.song.find_device_mut(du) else { return };
                match t {
                    MapTarget::DeviceOn(_) => d.on = !d.on,
                    MapTarget::DeviceParam(_, k) => {
                        let Some(pi) = d.info().and_then(|i| i.params.get(k as usize)) else { return };
                        let Some(v) = d.params.get_mut(k as usize) else { return };
                        *v = crate::model::key_press_value_in(pi, *v, lo, hi);
                    }
                    _ => {}
                }
                self.changed();
            }
            MapTarget::Volume(_) | MapTarget::Pan(_) | MapTarget::Send(..) => {}
        }
    }

    /// One clock message from an input set to Sync: ticks set the tempo, Start plays from the
    /// beginning, Continue from where it stopped or Song Position put it, Stop stops.
    pub fn follow_clock(&mut self, port: usize, m: [u8; 3], stamp: u64, at: u64) {
        if !self.ext_sync {
            return;
        }
        use craft_midi::sync::SyncMessage;
        let msg = SyncMessage::parse(&m);
        // (Start, Continue, Stop and Song Position only from the input whose clock is followed -
        // another Sync input's worked the transport, and its Start handed it the tempo - #1018)
        if !matches!(msg, Some(SyncMessage::Clock) | None) && !self.clock_follow.follows(port, at) {
            return;
        }
        match msg {
            Some(SyncMessage::Clock) => {
                if let Some(bpm) = self.clock_follow.tick(port, stamp, at) {
                    let bpm = (bpm * 100.0).round() / 100.0;
                    // (a tempo followed from outside, not an edit: no undo step every few clocks -
                    // as Network Sync and the Tempo Follower)
                    if (bpm - self.song.tempo).abs() >= 0.1 && crate::model::TEMPO.contains(&bpm) {
                        // (and to the engine at once: it played on at the old tempo until some
                        // edit handed it the Set - #1267)
                        if self.tempo_outside_history(bpm) {
                            self.sync_engine_now();
                        }
                    }
                }
            }
            Some(SyncMessage::Start) => {
                self.clock_follow.start(port, at);
                self.set_position(0.0);
                if !self.engine.lock().playing {
                    self.play();
                }
            }
            // (it went back to the insert marker, with the other gear going on where it stopped -
            // #1468)
            Some(SyncMessage::Continue) => self.continue_play(),
            Some(SyncMessage::Stop) => self.stop(),
            // song position: sixteenths from the start
            Some(SyncMessage::Position(spp)) => self.set_position(spp as f64 / 4.0),
            None => {}
        }
    }

    /// A control surface's action: its strips work the bank's eight tracks.
    pub fn surface_act(&mut self, a: crate::surface::Act) {
        use crate::surface::Act;
        self.controller_starts();
        // (only a fader or a knob is a hand on the mixer: the move Undo took back was written into
        // the lane as one - #1612)
        let before = matches!(a, Act::Volume { .. } | Act::MasterVolume(_) | Act::Pan { .. } | Act::PanCentre(_)).then(|| self.mix_now());
        self.surface_act_on(a);
        if let Some(before) = before {
            self.write_rides(&before);
        }
        self.controller_done();
    }

    /// The picked locator stays the same locator when others are added, removed or sorted: a
    /// new pick is remembered by its beat and name; the same index naming another locator now
    /// is found again by them (or the pick is dropped).
    fn keep_locator_pick(&mut self) {
        let Some(i) = self.sel_locator else {
            self.sel_locator_key = None;
            self.sel_locator_seen = None;
            return;
        };
        let is = |l: &crate::model::Locator, k: &(f64, String)| l.beat == k.0 && l.name == k.1;
        if self.sel_locator_seen != Some(i) || self.sel_locator_key.is_none() {
            self.sel_locator_key = self.song.locators.get(i).map(|l| (l.beat, l.name.clone()));
            self.sel_locator_picks = self.sel.picks();
        } else if self.sel_locator_picks != self.sel.picks() {
            // (a track, device or clip picked since: Delete is for that one - #1148)
            self.sel_locator = None;
            self.sel_locator_key = None;
        } else if let Some(k) = self.sel_locator_key.clone()
            && !self.song.locators.get(i).is_some_and(|l| is(l, &k)) {
                self.sel_locator = self.song.locators.iter().position(|l| is(l, &k));
                if self.sel_locator.is_none() {
                    self.sel_locator_key = None;
                }
            }
        self.sel_locator_seen = self.sel_locator;
    }

    /// Before a controller's edit: a change of the person's own still waiting is kept as a step
    /// of its own first.
    fn controller_starts(&mut self) {
        if !self.controller_pending && (self.dirty || self.pending_commit) {
            if self.dirty {
                self.settle_edits();
            }
            self.commit_now();
        }
    }

    /// After a controller's action: when it changed the Set, a run of them is one undo step,
    /// kept once the controller has been still a moment (bank and transport buttons change
    /// nothing, and hold nothing back).
    fn controller_done(&mut self) {
        if self.dirty {
            self.controller_edit_at = self.ui_now;
            self.controller_pending = true;
        }
    }

    /// A controller's value for one of the Set's: an edit only when it differs - Pan Centre on a
    /// centred track cleared Redo (#1273).
    fn controller_sets(&mut self, of: impl FnOnce(&mut crate::model::Song) -> &mut f32, to: f32) {
        let x = of(&mut self.song);
        if *x != to {
            *x = to;
            self.changed();
        }
    }

    fn surface_act_on(&mut self, a: crate::surface::Act) {
        use crate::surface::Act;
        let n = self.song.tracks.len();
        let track = |app: &Self, strip: usize| -> Option<usize> { (app.surface_bank + strip < n).then_some(app.surface_bank + strip) };
        match a {
            Act::Volume { strip, db } => {
                if let Some(t) = track(self, strip) {
                    self.controller_sets(|s| &mut s.tracks[t].volume_db, db);
                }
            }
            Act::MasterVolume(db) => self.controller_sets(|s| &mut s.master.volume_db, db),
            Act::Pan { strip, steps } => {
                if let Some(t) = track(self, strip) {
                    let to = (self.song.tracks[t].pan + steps as f32 * 0.02).clamp(-1.0, 1.0);
                    self.controller_sets(|s| &mut s.tracks[t].pan, to);
                }
            }
            Act::PanCentre(strip) => {
                if let Some(t) = track(self, strip) {
                    self.controller_sets(|s| &mut s.tracks[t].pan, 0.0);
                }
            }
            Act::Arm(strip) | Act::Solo(strip) | Act::Mute(strip) => {
                if let Some(t) = track(self, strip) {
                    let tr = &mut self.song.tracks[t];
                    match a {
                        Act::Arm(_) if !tr.can_arm() => return self.cant_arm(t),
                        Act::Arm(_) => tr.arm = !tr.arm,
                        Act::Solo(_) => tr.solo = !tr.solo,
                        _ => tr.mute = !tr.mute,
                    }
                    self.changed();
                }
            }
            Act::Select(strip) => {
                if let Some(t) = track(self, strip) {
                    self.sel.set_track(TrackRef::Track(t));
                }
            }
            Act::BankLeft => self.surface_bank = self.surface_bank.saturating_sub(8),
            Act::BankRight => {
                if self.surface_bank + 8 < n {
                    self.surface_bank += 8;
                }
            }
            Act::ChannelLeft => self.surface_bank = self.surface_bank.saturating_sub(1),
            Act::ChannelRight => {
                if self.surface_bank + 1 < n {
                    self.surface_bank += 1;
                }
            }
            Act::Play => self.play(),
            Act::Stop => self.stop_pressed(),
            Act::Record => self.toggle_record(),
            Act::Rewind | Act::Forward => {
                let at = if self.rv.playing { self.rv.beat } else { self.start_marker };
                self.set_position(self.song.bar_lines().step(at, a == Act::Forward));
            }
            Act::Jog(steps) => {
                // a quarter beat a step
                let at = if self.rv.playing { self.rv.beat } else { self.start_marker };
                self.set_position((at + steps as f64 * 0.25).max(0.0));
            }
            Act::Cycle => {
                self.song.loop_on = !self.song.loop_on;
                self.changed();
            }
            Act::Click => self.metronome = !self.metronome,
            Act::Undo => self.undo(),
            Act::Save => {
                self.save(false);
            }
        }
    }

    /// A pad grid's action: its pads launch the Session View's clips in the grid's window (an
    /// empty pad stops its track), the scene buttons the scenes; the arrows move the window.
    pub fn grid_act(&mut self, a: crate::surface::grid::Act) {
        use crate::surface::grid::Act;
        let (nt, ns) = (self.song.tracks.len(), self.song.scenes.len());
        match a {
            Act::Pad { col, row } => {
                let (t, s) = (self.grid_track + col, self.grid_scene + row);
                let Some(tr) = self.song.tracks.get(t) else { return };
                if tr.slots.get(s).is_some_and(|c| c.is_some()) {
                    self.launch_clip(t, s);
                } else {
                    // (as the track's stop button: a slot take there finishes first - #675)
                    let uid = tr.uid;
                    self.stop_track_or_group(uid);
                }
            }
            Act::Scene(row) => {
                if self.grid_scene + row < ns {
                    self.launch_scene(self.grid_scene + row);
                }
            }
            Act::Up => self.grid_scene = self.grid_scene.saturating_sub(1),
            Act::Down => {
                if self.grid_scene + 1 < ns {
                    self.grid_scene += 1;
                }
            }
            Act::Left => self.grid_track = self.grid_track.saturating_sub(1),
            Act::Right => {
                if self.grid_track + 1 < nt {
                    self.grid_track += 1;
                }
            }
        }
    }

    /// Brings every pad grid up to date: each pad's clip empty, there, playing, queued or
    /// recording; the scene buttons lit where a scene row has clips.
    pub fn grid_feedback(&mut self) {
        use crate::surface::grid::{Cell, View};
        if self.prefs.grid_in != self.grid_ports {
            self.grid_ports = self.prefs.grid_in.clone();
            self.grid_fb.reset();
        }
        let (outs, changed) = feedback_outs(&self.grid_ports, &self.midi_out_ports, &mut self.grid_outs);
        if changed {
            self.grid_fb.reset();
        }
        // (what an earlier frame couldn't send goes first - #720 - once the outputs are known as
        // they are now, so none goes to a port that is no longer the grid's - #857)
        self.flush_lights();
        if self.grid_ports.is_empty() || outs.is_empty() {
            return;
        }
        let rec: std::collections::HashMap<u64, usize> = self.engine.lock().slot_rec.clone();
        let mut v = View::default();
        for row in 0..8 {
            let s = self.grid_scene + row;
            for col in 0..8 {
                let Some(t) = self.song.tracks.get(self.grid_track + col) else { continue };
                let tv = self.rv.tracks.get(&t.uid).cloned().unwrap_or_default();
                let has = t.slots.get(s).is_some_and(|c| c.is_some());
                v.cells[row][col] = if rec.get(&t.uid) == Some(&s) {
                    Cell::Recording
                } else if tv.playing.is_some_and(|p| p.slot == s) {
                    Cell::Playing
                } else if matches!(tv.queued, Some((crate::engine::Pending::Launch(q), _)) if q == s) {
                    Cell::Queued
                } else if has {
                    Cell::Clip
                } else {
                    Cell::Empty
                };
                if has {
                    v.scenes[row] = true;
                }
            }
        }
        let msgs = self.grid_fb.update(&v);
        if msgs.is_empty() {
            return;
        }
        self.send_lights(&outs, &msgs);
        self.remote_out_at = self.ui_now;
    }

    /// A pad grid's or control surface's light messages out of `outs`: put on the backlog (a
    /// newer state of a light taking an older one's place) and sent from it (`flush_lights`).
    /// On a full queue #647's fix reset every light, so each frame sent them all again and a slow
    /// port's queue - which the notes, note-offs and clock share - stayed full for good (#720).
    /// A queued light names its port by name: the port list's numbers hold for one list only
    /// (#857: queued under one, a light went out on another port after the list changed).
    fn send_lights(&mut self, outs: &[usize], msgs: &[[u8; 3]]) {
        for &port in outs {
            let Some(name) = self.midi_out_ports.get(port).cloned() else { continue };
            for m in msgs {
                // (one light: its port and message, and its note or controller - a pitch bend
                // (a fader) is one per channel, its second byte being the value)
                let same = |e: &(String, [u8; 3])| e.0 == name && e.1[0] == m[0] && (m[0] & 0xF0 == 0xE0 || e.1[1] == m[1]);
                match self.light_backlog.iter_mut().find(|e| same(e)) {
                    Some(e) => e.1 = *m,
                    None => self.light_backlog.push((name.clone(), *m)),
                }
            }
        }
        self.flush_lights();
    }

    /// Sends the light backlog, oldest first, on the lights' own queue, without waiting and
    /// without the engine lock (they once waited on the notes' queue with the engine locked,
    /// and a stuck port hung the window and the sound - #647). The MIDI-out thread sends lights
    /// only after the notes waiting, so lights never crowd them out; what doesn't fit waits for
    /// a later frame (#720).
    fn flush_lights(&mut self) {
        if self.light_backlog.is_empty() {
            return;
        }
        let Some(tx) = self.lights_tx.clone() else {
            self.light_backlog.clear();
            return;
        };
        // (only to a port that is still a grid's or surface's output, and at its number now: a
        // light for any other is dropped - the reset that came with the change sends the state
        // anew - #857)
        let (grid, surf, ports) = (&self.grid_outs, &self.surface_outs, &self.midi_out_ports);
        self.light_backlog.retain(|(name, _)| (grid.contains(name) || surf.contains(name)) && ports.contains(name));
        let mut sent = 0;
        for (name, m) in &self.light_backlog {
            let Some(port) = self.midi_out_ports.iter().position(|p| p == name) else { break };
            match tx.try_send((port, *m)) {
                Ok(()) => sent += 1,
                Err(std::sync::mpsc::TrySendError::Full(_)) => break,
                Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                    sent = self.light_backlog.len();
                    break;
                }
            }
        }
        self.light_backlog.drain(..sent);
    }

    /// Brings every control surface up to date: its strips (the bank's tracks), the master
    /// fader and the transport lights, out of the output port that goes with its input.
    pub fn surface_feedback(&mut self) {
        if self.prefs.surface_in != self.surface_ports {
            self.surface_ports = self.prefs.surface_in.clone();
            self.surface_fb.reset();
        }
        let (outs, changed) = feedback_outs(&self.surface_ports, &self.midi_out_ports, &mut self.surface_outs);
        if changed {
            self.surface_fb.reset();
        }
        if self.surface_ports.is_empty() || outs.is_empty() {
            return;
        }
        let n = self.song.tracks.len();
        if self.surface_bank >= n {
            self.surface_bank = n.saturating_sub(1) / 8 * 8;
        }
        let mut v = crate::surface::View { master_db: self.song.master.volume_db, playing: self.rv.playing, recording: self.record, cycle: self.song.loop_on, click: self.metronome, ..Default::default() };
        for k in 0..8 {
            if let Some(t) = self.song.tracks.get(self.surface_bank + k) {
                v.strips[k] = Some(crate::surface::Strip { db: t.volume_db, pan: t.pan, mute: t.mute, solo: t.solo, arm: t.arm, selected: self.sel.track() == TrackRef::Track(self.surface_bank + k) });
            }
        }
        let msgs = self.surface_fb.update(&v);
        if msgs.is_empty() {
            return;
        }
        self.send_lights(&outs, &msgs);
        self.remote_out_at = self.ui_now;
    }

    /// A new list of MIDI output ports: for the app and the engine, the clock ports by name, and
    /// queued lights only for ports still there (#857).
    pub(crate) fn set_midi_out_ports(&mut self, ports: Vec<String>) {
        self.midi_out_ports = ports.clone();
        self.engine.lock().set_out_ports(ports);
        self.apply_clock_ports();
        let now = &self.midi_out_ports;
        self.light_backlog.retain(|(name, _)| now.contains(name));
    }

    /// Tells the engine which output ports send MIDI clock (the ticked Sync boxes).
    pub fn apply_clock_ports(&mut self) {
        let want: Vec<usize> = self.midi_out_ports.iter().enumerate().filter(|(_, n)| self.prefs.clock_out.contains(n)).map(|(i, _)| i).collect();
        let mut rt = self.engine.lock();
        if rt.clock_ports != want {
            rt.set_clock_ports(want);
        }
    }

    /// MIDI from keyboards and controllers, each frame: in MIDI Map mode with a control picked,
    /// the next knob or pad becomes its mapping; a mapped knob sets its control between Min and
    /// Max (a mapped pad or key works a button); other notes play the monitored tracks like the
    /// computer keyboard does.
    pub fn handle_midi(&mut self) {
        use crate::midi_in::{Msg, parse};
        // output ports that were slow to open: their names, once they come
        if let Some(rx) = &self.midi_out_later {
            match rx.try_recv() {
                Ok(ports) => {
                    self.midi_out_later = None;
                    self.set_midi_out_ports(ports);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.midi_out_later = None,
            }
        }
        let Some(mi) = self.midi_in.as_ref() else { return };
        // ports switched off in Settings > Link, Tempo & MIDI are not heard
        let off: Vec<usize> = mi.ports.iter().enumerate().filter(|(_, n)| self.prefs.midi_off.contains(n)).map(|(i, _)| i).collect();
        let sync: Vec<usize> = mi.ports.iter().enumerate().filter(|(_, n)| self.prefs.sync_in.contains(n)).map(|(i, _)| i).collect();
        let surfaces: Vec<usize> = mi.ports.iter().enumerate().filter(|(_, n)| self.prefs.surface_in.contains(n)).map(|(i, _)| i).collect();
        let grids: Vec<usize> = mi.ports.iter().enumerate().filter(|(_, n)| self.prefs.grid_in.contains(n)).map(|(i, _)| i).collect();
        let all: Vec<crate::midi_in::InMsg> = mi.poll().into_iter().filter(|(i, _, _, _)| !off.contains(i)).collect();
        // clock, start, stop and song position: followed from inputs set to Sync, otherwise
        // ignored (they do not light the MIDI In indicator)
        let mut msgs: Vec<(usize, [u8; 3])> = vec![];
        let mut surface_msgs: Vec<[u8; 3]> = vec![];
        let mut grid_msgs: Vec<[u8; 3]> = vec![];
        for (port, m, stamp, at) in all {
            if m[0] < 0xF0 && grids.contains(&port) {
                // a pad grid launches clips and scenes
                grid_msgs.push(m);
            } else if m[0] < 0xF0 && surfaces.contains(&port) {
                // a control surface works the mixer and transport, not notes or MIDI Map
                surface_msgs.push(m);
            } else if m[0] >= 0xF0 {
                if sync.contains(&port) {
                    self.follow_clock(port, m, stamp, at);
                }
            } else {
                msgs.push((port, m));
            }
        }
        if !msgs.is_empty() || !surface_msgs.is_empty() || !grid_msgs.is_empty() {
            self.midi_in_at = self.ui_now;
        }
        for m in grid_msgs {
            if let Some(a) = crate::surface::grid::decode(m) {
                self.grid_act(a);
            }
        }
        for m in surface_msgs {
            // (a fader's touch holds its motor's feedback back - #1036)
            self.surface_fb.touch(m);
            if let Some(a) = crate::surface::decode(m) {
                self.surface_act(a);
            }
        }
        let names: Vec<String> = self.midi_in.as_ref().map(|m| m.ports.clone()).unwrap_or_default();
        for (port, raw) in msgs {
            let msg = parse(raw);
            let name = names.get(port).cloned().unwrap_or_default();
            // which keys are down (for the piano roll and the MIDI In light)
            match msg {
                Msg::NoteOn { ch, note, .. } => {
                    self.midi_held.insert((ch, note));
                }
                Msg::NoteOff { ch, note } => {
                    self.midi_held.remove(&(ch, note));
                }
                // All Notes Off / All Sound Off: nothing is held any more
                Msg::Cc { ch, num: 120 | 123, .. } => self.midi_held.retain(|&(c, _)| c != ch),
                _ => {}
            }
            // (notes are taken below, by key; the rest go to the port's MPE state)
            if !matches!(msg, Msg::NoteOn { .. } | Msg::NoteOff { .. }) {
                self.mpe_control(port, &name, raw);
            }
            // (this port speaks MPE now - Settings read at each message, so a change of setting
            // counts at once: its channels 2-16's bend, slide and pressure then reach a per-note
            // instrument only per note)
            let mode = self.prefs.mpe_input;
            let mpe = self.mpe_port(&name).active(mode);
            let src = match msg {
                Msg::Cc { ch, num, .. } => Some(MidiSource::Cc { ch, num }),
                Msg::NoteOn { ch, note, .. } => Some(MidiSource::Note { ch, note }),
                _ => None,
            };
            // MIDI Map mode: the first knob, fader, pad or key moved becomes the picked
            // control's mapping
            if self.midi_map_mode {
                if let (Some(t), Some(src)) = (self.map_sel, src) {
                    self.song.midi_maps.retain(|m| m.target != t && m.src != src);
                    self.song.midi_maps.push(MidiMapping { src, target: t, lo: None, hi: None });
                    self.status = format!("{} mapped", src.label());
                    self.changed();
                }
                continue;
            }
            let lookup = |s: MidiSource| -> Vec<(MapTarget, (f32, f32))> { self.song.midi_maps.iter().filter(|m| m.src == s).map(|m| (m.target, m.range())).collect() };
            match msg {
                Msg::Cc { ch, num, val } => {
                    let maps = lookup(MidiSource::Cc { ch, num });
                    // an unmapped controller (mod wheel, sustain pedal...) plays on the instruments
                    if maps.is_empty() {
                        self.live_midi(raw, mpe);
                    }
                    let before = self.midi_last.insert((ch, num), val).unwrap_or(0);
                    for (t, (lo, hi)) in maps {
                        if target_has_range(t) || matches!(t, MapTarget::DeviceParam(..)) {
                            self.set_mapping_value(t, lo + (hi - lo) * val as f32 / 127.0);
                        } else if before < 64 && val >= 64 {
                            // a button: works as the knob passes the middle (a pad sending
                            // 127 / 0 works on each press)
                            self.run_mapping(t);
                        }
                    }
                }
                Msg::NoteOn { ch, note, vel } => {
                    let maps = lookup(MidiSource::Note { ch, note });
                    if maps.is_empty() {
                        // the note starts with what its channel sent just before it (MPE)
                        let mode = self.prefs.mpe_input;
                        let start = self.mpe_port(&name).note_on(ch, note, mode);
                        self.live_key((port, ch, note), true, vel.max(1), &start);
                    }
                    for (t, range) in maps {
                        self.run_mapping_in(t, range);
                    }
                }
                Msg::NoteOff { ch, note } => {
                    if lookup(MidiSource::Note { ch, note }).is_empty() {
                        self.mpe_port(&name).note_off(ch, note);
                        self.live_key((port, ch, note), false, 0, &[]);
                    }
                }
                // pitch bend, channel and key pressure play on the instruments
                Msg::Other => {
                    if matches!(raw[0] & 0xF0, 0xE0 | 0xD0 | 0xA0) {
                        self.live_midi(raw, mpe);
                    }
                }
            }
        }
    }

    /// The sound card input, each frame: opened once an audio track wants it (armed, or Monitor
    /// In, with In set to Ext. In); armed tracks record while Record is on and the transport
    /// runs; when recording stops their takes become audio clips in the arrangement.
    pub fn audio_input_tick(&mut self) {
        self.place_waiting_takes();
        // (the engine's own word: the screen's copy still said stopped when Play had only just
        // started it for the take, which ended there - #1618)
        let (playing, slot_recs): (bool, Vec<u64>) = {
            let rt = self.engine.lock();
            (rt.playing, rt.slot_rec.keys().copied().collect())
        };
        // session slot takes end when the transport halts (or their track is disarmed)
        for uid in &slot_recs {
            let armed = self.song.tracks.iter().any(|t| t.uid == *uid && t.arm);
            if !playing || !armed {
                self.finish_slot_take(*uid);
            }
        }
        // (an External Audio Effect needs the input too: its return comes in there)
        let wants = !slot_recs.is_empty()
            || self.song.tracks.iter().any(|t| crate::engine::ext_input(t) && (t.arm || t.monitor == 0))
            || self.song.all_tracks().any(|t| t.devices.iter().any(|d| d.on && (d.kind == "ext_fx" || d.kind == "ext_inst")))
            // (the External Instrument's synth comes back there, and the Tempo Follower listens)
            || self.follow_tempo;
        // (one that can't be opened - unplugged, say - is tried again every few seconds, and
        // said once - #1052)
        if wants && !self.engine.input_open() && (!self.input_failed || self.ui_now - self.input_retry_at >= 3.0) {
            self.input_retry_at = self.ui_now;
            match self.engine.start_input() {
                Ok(()) => {
                    self.input_failed = false;
                    self.status = format!("Listening to {}", self.engine.input_name);
                }
                Err(e) => {
                    if !std::mem::replace(&mut self.input_failed, true) {
                        self.notify(&format!("No sound card input: {e}"));
                    }
                }
            }
        }
        if !wants && self.engine.input_open() {
            self.engine.stop_input();
        }
        if !wants {
            self.input_failed = false;
        }
        let rec = self.record && playing && self.engine.input_open();
        self.engine.lock().rec_on = rec;
        if std::mem::replace(&mut self.was_rec, rec) && !rec {
            self.place_running_takes();
        }
    }

    /// Takes recorded before the output came back at another rate: saved at their own rate
    /// (#643).
    fn place_waiting_takes(&mut self) {
        let old_rate = std::mem::take(&mut self.engine.lock().old_rate_takes);
        for old in old_rate {
            self.place_old_rate_takes(old);
        }
    }

    /// The takes recorded into the arrangement so far, out of the engine and into the Set.
    fn place_running_takes(&mut self) {
        let mut rt = self.engine.lock();
        let (sr, lat) = (rt.sr, rt.rec_latency);
        // slot takes stay for their slots
        let keep: Vec<u64> = rt.slot_rec.keys().copied().collect();
        // (taken out of the map, which keeps its room for the next takes: swapped for a
        // new one, the next take's entry was made in `render` - #822)
        let all: Vec<(u64, (f64, crate::engine::Take))> = rt.takes.extract_if(|u, _| !keep.contains(u)).collect();
        drop(rt);
        if !all.is_empty() {
            // (put together here, outside the lock)
            self.place_audio_takes(all.into_iter().map(|(u, (at, tk))| (u, (at, tk.into_vec()))).collect(), sr, lat);
        }
    }

    /// Takes left by a rebuild of the engine at another output rate (#643): a session slot's
    /// take goes into its slot, the others into the arrangement where they began, each saved at
    /// the rate it was recorded at.
    fn place_old_rate_takes(&mut self, old: crate::engine::OldRateTakes) {
        let mut arr = HashMap::new();
        for (uid, (at, tk)) in old.takes {
            let data = tk.into_vec();
            match old.slots.get(&uid) {
                Some(&slot) => self.place_slot_take(uid, slot, (at, data), old.sr, old.rec_latency),
                None => {
                    arr.insert(uid, (at, data));
                }
            }
        }
        if !arr.is_empty() {
            self.place_audio_takes(arr, old.sr, old.rec_latency);
        }
    }

    /// Session record into an empty slot of an armed audio track: its input is recorded until
    /// the slot's button is clicked again, the track is stopped or the transport stops; the
    /// take then becomes a looping clip in that slot and plays on.
    pub fn audio_record_into_slot(&mut self, ti: usize, s: usize) {
        let Some(t) = self.song.tracks.get(ti) else { return };
        let uid = t.uid;
        if self.engine.lock().slot_rec.get(&uid) == Some(&s) {
            self.finish_slot_take(uid);
            return;
        }
        if !self.engine.input_open()
            && let Err(e) = self.engine.start_input() {
                self.notify(&format!("No sound card input: {e}"));
                return;
            }
        // recording starts on the next launch quantization step (at once when the transport
        // starts for it)
        let stopped = !self.engine.lock().playing;
        if stopped {
            self.play();
        }
        self.engine.lock().begin_slot_rec(uid, s, stopped);
        self.sel.set_clip(Some(ClipSel::Slot(ti, s)));
        self.sel.set_track(TrackRef::Track(ti));
        self.status = "Recording into the slot: click its button again (or stop the track) to finish.".into();
    }

    /// Ends a session slot take: the recording becomes a looping clip in its slot.
    pub fn finish_slot_take(&mut self, uid: u64) {
        let (slot, take) = {
            let mut rt = self.engine.lock();
            let Some(s) = rt.slot_rec.remove(&uid) else { return };
            (s, rt.takes.remove(&uid))
        };
        let Some(take) = take.map(|(at, tk)| (at, tk.into_vec())) else { return };
        let (sr, lat) = {
            let rt = self.engine.lock();
            (rt.sr, rt.rec_latency)
        };
        self.place_slot_take(uid, slot, take, sr, lat);
    }

    /// A finished slot take (the beat it began at, and interleaved stereo frames recorded at
    /// `sr`, arriving `rec_latency` frames late) made a looping clip in its slot, playing on if
    /// the transport runs.
    fn place_slot_take(&mut self, uid: u64, slot: usize, (at, data): (f64, Vec<f32>), sr: f32, rec_latency: f32) {
        let Some(ti) = self.song.tracks.iter().position(|t| t.uid == uid) else { return };
        if self.refuse_new_clip(ti) {
            return;
        }
        // drop the frames the input arrived late by
        let lat = (rec_latency as f64 + self.prefs.driver_comp_ms as f64 * sr as f64 / 1000.0).max(0.0) as usize;
        let (at, data) = crate::model::trim_take(&self.song, at, &data, sr as f64, lat, None, None);
        if let Some(mut clip) = self.take_to_clip(ti, at, &data, sr) {
            clip.looping = true;
            // (its scene deleted meanwhile, or another clip put in the slot: the track's next
            // free slot - a take never replaces a clip, nor gets lost - #1141)
            let slots = &self.song.tracks[ti].slots;
            let slot = if slots.get(slot).is_some_and(Option::is_none) {
                slot
            } else {
                let from = if slot < slots.len() { slot } else { 0 };
                match (from..slots.len()).chain(0..from).find(|&s| slots[s].is_none()) {
                    Some(s) => s,
                    None => self.append_scene(),
                }
            };
            self.song.tracks[ti].slots[slot] = Some(clip);
            self.changed();
            self.engine.sync_song(&self.song);
            // (the engine's own word, as for the take's end: the screen's copy still said playing
            // when Stop had just ended the take, and the launch started the song again - #1813)
            let playing = self.engine.lock().playing;
            if playing {
                self.launch_clip(ti, slot);
            }
            self.took("Recorded an audio clip");
        }
    }

    /// A recorded take (interleaved stereo frames) saved as a WAV in the Set's Samples/Recorded
    /// folder and read back as an audio clip named after the track. `at`: the beat it began at;
    /// `sr`: the rate it was recorded at.
    fn take_to_clip(&mut self, ti: usize, at: f64, data: &[f32], sr: f32) -> Option<Clip> {
        if data.len() < 2 * 256 {
            return None;
        }
        let sr = (sr as u32).max(8000);
        let dir = self.render_dir("Recorded");
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let (safe, uid) = (crate::editops::safe_file_name(&self.song.tracks[ti].name), self.song.tracks[ti].uid);
        // (the track's id too: two tracks whose names clean up alike, recorded in one
        // millisecond, wrote one file - #543)
        let wanted = dir.join(format!("{} Take {uid} {stamp}.wav", safe.trim()));
        let as_recorded = || Arc::new(crate::model::AudioData::new(sr as f32, (0..2).map(|c| data.iter().skip(c).step_by(2).copied().collect()).collect()));
        // (a take is never dropped because its file can't be written: AbleCraft's own folder gets
        // it, or the clip keeps the sound until some folder takes it - #1553)
        let (path, audio) = match write_take(&wanted, data, sr) {
            Ok(at) => {
                if at.parent() != wanted.parent() {
                    self.take_note = Some(format!("It is in {}: it couldn't be written beside the Set", at.display()));
                }
                let audio = crate::model::load_audio(&at.to_string_lossy()).unwrap_or_else(|_| as_recorded());
                (at, audio)
            }
            Err(e) => {
                let audio = as_recorded();
                self.unsaved_takes.push((wanted.clone(), audio.clone()));
                self.take_note = Some(format!("But {} ({e})", self.unsaved_said()));
                (wanted, audio)
            }
        };
        let path = path.to_string_lossy().to_string();
        let t = &self.song.tracks[ti];
        let secs = (data.len() / 2) as f64 / sr as f64;
        let beats = crate::model::beat_after(&self.song, at, secs) - at;
        let mut clip = Clip::midi(&format!("{} Take", t.name), t.color, beats);
        clip.notes.clear();
        clip.looping = false;
        clip.audio = Some(AudioRef { path, data: Some(audio) });
        // a recording is warped at the tempo it was played at, the tempo lane's too: read at the
        // Set's own, it was cut short and played back at another speed (#1134)
        crate::editops::warp_as_played(&mut clip, &self.song, at, beats, secs);
        Some(clip)
    }

    /// Recorded takes (track id -> start beat, interleaved stereo frames) written as WAV files
    /// in the Set's Samples/Recorded folder and placed as audio clips where they began. `rec_sr`
    /// is the rate they were recorded at, `rec_latency` how late (frames) the input arrived.
    pub fn place_audio_takes(&mut self, takes: HashMap<u64, (f64, Vec<f32>)>, rec_sr: f32, rec_latency: f32) {
        let mut made = 0;
        // latency (measured, plus Driver Error Compensation) and the punch-in / punch-out points
        let (sr, lat) = (rec_sr as f64, rec_latency);
        let lat = (lat as f64 + self.prefs.driver_comp_ms as f64 * sr / 1000.0).max(0.0) as usize;
        let (ls, le) = (self.song.loop_start, self.song.loop_start + self.song.loop_len);
        let pin = self.punch_in.then_some(ls);
        let pout = (self.punch_out && self.song.loop_len > 0.0).then_some(le);
        for (uid, (start, data)) in takes {
            let (start, data) = crate::model::trim_take(&self.song, start, &data, sr, lat, pin, pout);
            let Some(ti) = self.song.tracks.iter().position(|t| t.uid == uid) else { continue };
            let Some(clip) = self.take_to_clip(ti, start, &data, rec_sr) else { continue };
            let len = clip.length;
            let ac = ArrClip::new(start, len, clip);
            let tr = &mut self.song.tracks[ti];
            if tr.show_takes {
                // take lanes showing: the take gets a lane of its own and is comped in over
                // whatever was in the main lane there
                let k = tr.new_take_lane();
                tr.takes[k].clips.push(ac);
                tr.comp_take(k, start, start + len);
            } else {
                // (in place of what was there, as a paste: not playing over it - #538)
                tr.put_clip(ac);
            }
            made += 1;
        }
        if made > 0 {
            self.took(&format!("Recorded {made} audio take{}", if made == 1 { "" } else { "s" }));
            self.changed();
        }
    }

    /// Says a recording was made, and where its file is when that isn't where it belongs.
    fn took(&mut self, said: &str) {
        match self.take_note.take() {
            Some(note) => self.notify(&format!("{said}. {note}")),
            None => self.notify(said),
        }
    }

    /// A knob mapping's control set to `norm` (0..1 of its travel).
    pub fn set_mapping_value(&mut self, t: MapTarget, norm: f32) {
        // (a knob sweep from a controller is one undo step, kept once it has been still a moment)
        self.controller_starts();
        let before = self.mix_now();
        self.set_mapping_value_on(t, norm);
        self.write_rides(&before);
        self.controller_done();
    }

    fn set_mapping_value_on(&mut self, t: MapTarget, norm: f32) {
        let norm = norm.clamp(0.0, 1.0);
        let song = &mut self.song;
        match t {
            MapTarget::DeviceParam(du, k) => {
                let Some(d) = song.find_device_mut(du) else { return };
                let Some(pi) = d.info().and_then(|i| i.params.get(k as usize)) else { return };
                if let Some(v) = d.params.get_mut(k as usize) {
                    let nv = pi.from_normalized(norm);
                    *v = match pi.unit {
                        soundcraft_dsp::Unit::Choice | soundcraft_dsp::Unit::Toggle => nv.round(),
                        _ => nv,
                    };
                }
            }
            MapTarget::Volume(u) | MapTarget::Pan(u) | MapTarget::Send(u, _) => {
                let Some(tr) = song.tracks.iter_mut().chain(song.returns.iter_mut()).chain(std::iter::once(&mut song.master)).find(|x| x.uid == u) else { return };
                match t {
                    MapTarget::Volume(_) => tr.volume_db = AutoTarget::Volume.denorm(tr, norm).unwrap_or(tr.volume_db),
                    MapTarget::Pan(_) => tr.pan = AutoTarget::Pan.denorm(tr, norm).unwrap_or(tr.pan),
                    MapTarget::Send(_, k) => {
                        if let Some(sv) = tr.sends.get_mut(k as usize) {
                            *sv = norm;
                        }
                    }
                    _ => {}
                }
            }
            _ => return,
        }
        self.changed();
    }

    /// A mapping's control in words, for the Key Mappings list ("2 Bass: Solo",
    /// "Saturator: Drive", "Scene 3").
    pub fn describe_target(&self, t: MapTarget) -> String {
        let song = &self.song;
        let all = || song.tracks.iter().chain(song.returns.iter()).chain(std::iter::once(&song.master));
        let tname = |u: u64| all().find(|x| x.uid == u).map(|x| x.name.clone()).unwrap_or_else(|| "(gone)".into());
        let dev = |du: u64| song.find_device(du);
        match t {
            MapTarget::Slot(u, s) => format!("{}: Slot {}", tname(u), s + 1),
            MapTarget::Scene(s) => format!("Scene {}", s + 1),
            MapTarget::TrackStop(u) => format!("{}: Stop", tname(u)),
            MapTarget::StopAll => "Stop All Clips".into(),
            MapTarget::Activator(u) => format!("{}: Activator", tname(u)),
            MapTarget::Solo(u) => format!("{}: Solo", tname(u)),
            MapTarget::Arm(u) => format!("{}: Arm", tname(u)),
            MapTarget::Play => "Play".into(),
            MapTarget::Stop => "Stop".into(),
            MapTarget::DeviceOn(du) => dev(du).map(|d| format!("{}: On", d.display_name())).unwrap_or_else(|| "(gone)".into()),
            MapTarget::DeviceParam(du, k) => dev(du)
                .and_then(|d| d.info().and_then(|i| i.params.get(k as usize)).map(|pi| format!("{}: {}", d.display_name(), pi.name)))
                .unwrap_or_else(|| "(gone)".into()),
            MapTarget::Volume(u) => format!("{}: Volume", tname(u)),
            MapTarget::Pan(u) => format!("{}: Pan", tname(u)),
            MapTarget::Send(u, k) => format!("{}: Send {}", tname(u), crate::model::return_letter(k as usize)),
        }
    }

    /// Key Map mode's overlay: every mappable control tinted orange with its key, the picked
    /// one outlined; a click picks a control for the next key.
    pub fn key_map_overlay(&mut self, ctx: &egui::Context) {
        if !self.key_map_mode && !self.midi_map_mode {
            self.map_spots.clear();
            self.map_sel = None;
            return;
        }
        // Key Map mode is orange; MIDI Map mode blue, showing each control's MIDI source
        let midi = self.midi_map_mode;
        let (base, edge) = if midi { ((70u8, 130u8, 255u8), Color32::from_rgb(110, 160, 255)) } else { ((255, 150, 40), Color32::from_rgb(255, 170, 70)) };
        let spots = std::mem::take(&mut self.map_spots);
        egui::Area::new(egui::Id::new("keymap_overlay")).order(egui::Order::Foreground).fixed_pos(pos2(0.0, 0.0)).interactable(true).show(ctx, |ui| {
            let p = ui.painter().clone();
            for (k, (r, t)) in spots.iter().enumerate() {
                if self.km_win_rect.is_some_and(|w| w.intersects(*r)) {
                    continue;
                }
                let picked = self.map_sel == Some(*t);
                let key = if midi { self.song.midi_maps.iter().find(|m| m.target == *t).map(|m| m.src.label()) } else { self.song.key_maps.iter().find(|m| m.target == *t).map(|m| m.key.clone()) };
                p.rect_filled(*r, 2.0, Color32::from_rgba_unmultiplied(base.0, base.1, base.2, if key.is_some() { 120 } else { 70 }));
                p.rect_stroke(*r, 2.0, Stroke::new(if picked { 2.0 } else { 1.0 }, if picked { Color32::WHITE } else { edge }), egui::StrokeKind::Inside);
                if let Some(kn) = key {
                    let g = p.layout_no_wrap(kn, egui::FontId::proportional(11.0), Color32::WHITE);
                    let br = Rect::from_center_size(r.center(), g.size() + egui::vec2(6.0, 2.0));
                    p.rect_filled(br, 2.0, Color32::from_rgb(40, 30, 20));
                    p.galley(br.min + egui::vec2(3.0, 1.0), g, Color32::WHITE);
                }
                let resp = ui.interact(*r, egui::Id::new(("kmspot", k)), Sense::CLICK);
                if resp.clicked() {
                    self.map_sel = Some(*t);
                    self.status = if midi { "Move a knob or fader, or hit a pad or key, on your MIDI controller for this control.".into() } else { "Press a key for this control (Backspace clears it, Esc lets go).".into() };
                }
            }
        });
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        // Only a focused text field may swallow shortcuts. The invisible focus
        // sink holds focus the rest of the time, and Tab only switches views.
        let typing = ctx.text_edit_focused() || self.renaming.is_some();
        let events = ctx.input(|i| i.events.clone());
        // (an Esc the runtime turned into a Cancel never reaches the key loop below, which reads
        // egui's key for Key Map and Hot-Swap: it lets go of the picked control first, else leaves
        // Hot-Swap, as the loop's own Escape does - #1022)
        if !typing && crate::craftui::escape(ctx) {
            if self.key_map_mode && self.map_sel.is_some() {
                self.map_sel = None;
            } else if self.hot_swap.is_some() {
                self.hot_swap = None;
            }
        }
        // Ctrl+C, Ctrl+X and Ctrl+V from a real keyboard arrive as the window's clipboard events,
        // not as keys (a text field takes them as such): outside text fields they are AbleCraft's
        // Copy, Cut and Paste. A Paste event comes only while the system clipboard holds text, so
        // a copy here leaves a line of text there too - else Ctrl+V did nothing after Ctrl+C.
        // (the window passes Ctrl+C, Ctrl+X and Ctrl+V on as keys - see main.rs): in a text field
        // they are the field's own copy, cut and paste, handed to it as clipboard events
        if typing {
            clipboard_keys(ctx, clipboard_text);
        }
        if !typing {
            for e in &events {
                let (id, copies) = match e {
                    egui::Event::Copy => ("edit.copy", true),
                    egui::Event::Cut => ("edit.cut", true),
                    egui::Event::Paste(_) => ("edit.paste", false),
                    _ => continue,
                };
                if self.run_command(ctx, id) && copies {
                    ctx.copy_text(format!("AbleCraft: {}", self.status));
                }
            }
        }
        if !typing && !ctx.any_popup_open() {
            for e in &events {
                let egui::Event::Key { key: Key::Tab, pressed: true, repeat: false, modifiers, .. } = e else { continue };
                ctx.input_mut(|i| { i.consume_key(*modifiers, Key::Tab); });
                if modifiers.shift {
                    self.toggle_detail_mode();
                } else {
                    self.toggle_view();
                }
                ctx.request_repaint();
                return;
            }
        }
        for e in events {
            let egui::Event::Key { key, physical_key, pressed, repeat, modifiers, .. } = e else { continue };
            // (a note key let go ends its note whatever else goes on by then - typing, Ctrl or Alt
            // held, the computer keyboard switched off - or the note sounds on - #1271)
            if !pressed && let Some(p) = self.held_keys.remove(&physical_key.unwrap_or(key)) {
                self.live_note(p, false, 0);
                continue;
            }
            if typing {
                continue;
            }
            // the computer MIDI keyboard goes by where a key sits, not the letter printed on
            // it (like the original): on a QWERTZ keyboard the key left of X is still octave
            // down and the one between T and U still plays G#
            let pkey = physical_key.unwrap_or(key);
            let cmd = modifiers.command;
            // Key Map mode with a control picked: the next key becomes its key (Backspace or
            // Del clears it, Esc lets go of the control)
            if self.key_map_mode && pressed && !repeat && !cmd && !modifiers.alt
                && let Some(t) = self.map_sel {
                    match key {
                        Key::Escape => self.map_sel = None,
                        Key::Delete | Key::Backspace => {
                            self.song.key_maps.retain(|m| m.target != t);
                            self.changed();
                        }
                        _ => {
                            self.song.key_maps.retain(|m| m.target != t);
                            self.song.key_maps.push(KeyMapping::new(key.name(), t));
                            self.status = format!("Key {} mapped", key.name());
                            self.changed();
                        }
                    }
                    continue;
                }
            // a mapped key works its control (keys the computer MIDI keyboard plays stay notes)
            if !self.key_map_mode && pressed && !repeat && !cmd && !modifiers.alt && !modifiers.shift {
                let name = key.name();
                // (a note key by where it sits, as the notes are played - #548)
                let plays_notes = self.keys_on && computer_keyboard_key(&format!("{pkey:?}"));
                let targets: Vec<(MapTarget, (f32, f32))> = self.song.key_maps.iter().filter(|m| m.key == name).map(|m| (m.target, m.range())).collect();
                if !targets.is_empty() && !plays_notes {
                    for (t, range) in targets {
                        self.run_mapping_in(t, range);
                    }
                    continue;
                }
            }
            if pressed && !repeat && !cmd && !modifiers.alt && !modifiers.shift {
                let key_name = format!("{key:?}");
                if key_name == self.prefs.key_play {
                    self.toggle_play();
                    continue;
                }
                if key_name == self.prefs.key_record {
                    self.toggle_record();
                    continue;
                }
                // with the computer MIDI keyboard on, only its own keys are taken; other
                // letters (B for Draw Mode, say) keep working
                let free_key = !self.keys_on || !computer_keyboard_key(&format!("{pkey:?}"));
                if free_key && key_name == self.prefs.key_metronome {
                    self.metronome = !self.metronome;
                    continue;
                }
                if free_key && key_name == self.prefs.key_draw {
                    self.draw_mode = !self.draw_mode;
                    continue;
                }
            }
            // every key that names a catalogued command goes through craft-libs' keymap
            // (src/commands.rs, src/command_run.rs): Ctrl and Alt keys, and the plain keys no
            // note playing uses (Space, Enter, Home, Delete, F9-F11)
            if pressed && !repeat && self.key_command(ctx, key, &modifiers) {
                continue;
            }
            if cmd || modifiers.alt {
                continue;
            }
            if pressed && !repeat {
                match key {
                    // + / - zoom the open editor, one axis at a time: plain
                    // changes the row height, Shift changes the time zoom.
                    Key::Plus | Key::Equals if modifiers.shift => {
                        self.zoom_editor(1.25, true);
                        continue;
                    }
                    Key::Minus if modifiers.shift => {
                        self.zoom_editor(1.0 / 1.25, true);
                        continue;
                    }
                    Key::Plus | Key::Equals => {
                        self.zoom_editor(1.25, false);
                        continue;
                    }
                    Key::Minus => {
                        self.zoom_editor(1.0 / 1.25, false);
                        continue;
                    }
                    // the arrow keys in the panel last clicked (the browser and the note editor
                    // handle their own)
                    Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown if !modifiers.command && !modifiers.alt && !self.browser_hover => {
                        if self.arrow_key(key, modifiers.shift) {
                            continue;
                        }
                    }

                    Key::Delete | Key::Backspace => {
                        self.delete_selection();
                        continue;
                    }
                    // ? (the original's shortcut) and I (the person's) show or hide the Info View
                    // in every view
                    Key::Questionmark => {
                        self.toggle_info_view();
                        continue;
                    }
                    Key::I if !modifiers.shift && !modifiers.alt && !modifiers.command => {
                        self.toggle_info_view();
                        continue;
                    }
                    // M always toggles the computer keyboard, like the original
                    Key::M => {
                        self.keys_on = !self.keys_on;
                        self.prefs.computer_keyboard = self.keys_on;
                        self.prefs.save();
                        self.status = if self.keys_on { "Computer MIDI Keyboard on: letters play notes.".into() } else { "Computer MIDI Keyboard off: letters are shortcuts again.".into() };
                        continue;
                    }
                    _ => {}
                }
                // letters are shortcuts (A, B, C, F, G, K, O, S, Z, X) unless the computer MIDI
                // keyboard is on and plays that letter; B stays Draw Mode either way
                if !self.keys_on || !computer_keyboard_key(&format!("{pkey:?}")) {
                    let handled = match key {
                        Key::A => {
                            self.toggle_automation_mode();
                            true
                        }
                        Key::B => {
                            self.draw_mode = !self.draw_mode;
                            true
                        }
                        Key::C => {
                            self.arm_selected();
                            true
                        }
                        Key::S => {
                            self.solo_selected();
                            true
                        }
                        // Q: hot-swap the selected device (the first one when none is selected)
                        Key::Q => {
                            if self.hot_swap.is_some() {
                                self.hot_swap = None;
                            } else {
                                self.start_hot_swap(self.sel.track(), self.sel.device().unwrap_or(0));
                            }
                            true
                        }
                        Key::Escape if self.hot_swap.is_some() => {
                            self.hot_swap = None;
                            true
                        }
                        // X: zoom back from a time selection (arrangement)
                        Key::X if self.view == View::Arrange && self.arr_zoom_back.is_some() => {
                            if let Some((z, s)) = self.arr_zoom_back.take() {
                                self.arr_zoom = z;
                                self.arr_scroll = s;
                            }
                            true
                        }
                        // 0: deactivate / activate the selected clip
                        Key::Num0 if self.sel.clip().is_some() => {
                            // (an empty slot picked: nothing to switch, no edit - #1166)
                            if !self.clip_is_elsewhere()
                                && let Some(c) = self.sel.clip().and_then(|s| self.clip_mut(s))
                            {
                                c.active = !c.active;
                                self.changed();
                            }
                            true
                        }
                        Key::O => {
                            self.metronome = !self.metronome;
                            true
                        }
                        Key::K => {
                            self.highlight_scale = !self.highlight_scale;
                            true
                        }
                        Key::F => {
                            self.pr_fold = if self.pr_fold == 1 { 0 } else { 1 };
                            self.pr_fold_h = None;
                            self.sel.set_editor(None);
                            true
                        }
                        Key::G => {
                            self.pr_fold = if self.pr_fold == 2 { 0 } else { 2 };
                            self.pr_fold_h = None;
                            self.sel.set_editor(None);
                            true
                        }
                        Key::Z => {
                            self.arr_zoom = (self.arr_zoom * 1.5).min(400.0);
                            true
                        }
                        Key::X => {
                            self.arr_zoom = (self.arr_zoom / 1.5).max(1.5);
                            true
                        }
                        _ => false,
                    };
                    if handled {
                        continue;
                    }
                }
            }
            if !self.keys_on || modifiers.alt {
                continue;
            }
            const MAP: [(Key, u8); 18] = NOTE_KEYS;
            if pressed && !repeat {
                match pkey {
                    Key::Z => {
                        self.octave = (self.octave - 1).max(-2);
                        self.status = format!("Computer keyboard octave: C{}", self.octave);
                        continue;
                    }
                    Key::X => {
                        self.octave = (self.octave + 1).min(8);
                        self.status = format!("Computer keyboard octave: C{}", self.octave);
                        continue;
                    }
                    Key::C => {
                        self.velocity = self.velocity.saturating_sub(20).max(1);
                        self.status = format!("Computer keyboard velocity: {}", self.velocity);
                        continue;
                    }
                    Key::V => {
                        self.velocity = (self.velocity + 20).min(127);
                        self.status = format!("Computer keyboard velocity: {}", self.velocity);
                        continue;
                    }
                    _ => {}
                }
            }
            if let Some((_, off)) = MAP.iter().find(|(k, _)| *k == pkey)
                && pressed
                && !repeat
                && !self.held_keys.contains_key(&pkey)
            {
                let p = ((self.octave + 2) * 12 + *off as i32).clamp(0, 127) as u8;
                self.held_keys.insert(pkey, p);
                self.live_note(p, true, self.velocity);
            }
        }
    }

    // -------------------------------------------------------------- bars

    pub(crate) fn read_engine(&mut self, now: f64) {
        // Meters, position and the tracks' playing state come from the engine's readout,
        // without its lock (the sound card's callback writes it after each block). The lock is
        // taken only to hand over changed settings, to write the readout when no sound card is
        // asking, and - without waiting - for the device views' analysis.
        let mut g = self.engine.glance();
        if g.renders != self.engine_renders.0 {
            self.engine_renders = (g.renders, now);
        }
        let stale = !self.engine.is_open() || now - self.engine_renders.1 > 0.1;
        let settings = [
            self.metronome as u8 as f64,
            self.song.xfader as f64,
            self.prefs.click_vol as f64,
            self.prefs.click_sound as f64,
            self.prefs.click_div,
            self.follow_actions_on as u8 as f64,
            self.follow_tempo as u8 as f64,
        ];
        let resend = settings != self.sent_settings || now - self.settings_at > 0.5;
        let want_probes = self.show_detail && self.detail == DetailMode::Devices;
        if let Some(mut rt) = if stale || resend { Some(self.engine.lock()) } else if want_probes { self.engine.try_lock() } else { None } {
            if stale || resend {
                rt.metronome = self.metronome;
                rt.xfader = self.song.xfader;
                rt.click_vol = self.prefs.click_vol;
                rt.click_sound = self.prefs.click_sound;
                rt.click_div = self.prefs.click_div;
                rt.follow_actions = self.follow_actions_on;
                rt.set_follow(self.follow_tempo);
                self.sent_settings = settings;
                self.settings_at = now;
            }
            if stale {
                rt.publish();
                let fresh = self.engine.glance();
                g = Glance {
                    master: [g.master[0].max(fresh.master[0]), g.master[1].max(fresh.master[1])],
                    followed: g.followed.or(fresh.followed),
                    ..fresh
                };
            }
            // analysis for the device views of the selected track
            if want_probes {
                self.probes.clear();
                if let Some(t) = self.song.track(self.sel.track()) {
                    // (the devices in racks' chains and kits' returns too, at any depth - #705)
                    let probes = &mut self.probes;
                    for d in &t.devices {
                        d.each_inside(&mut |d| {
                            if let Some(p) = rt.probe(t.uid, d.uid) {
                                probes.insert(d.uid, p);
                            }
                        });
                    }
                }
            }
        }
        if !want_probes {
            self.probes.clear();
        }
        self.rv.playing = g.playing;
        if !g.playing {
            self.jumped = None;
        }
        self.rv.beat = g.beat;
        self.rv.clock = g.clock;
        self.rv.heard_at = g.heard;
        self.rv.load = g.load;
        // Tempo Follower: the engine moved the tempo - the Set takes it (not as an undo step)
        if let Some(t) = g.followed {
            // (the tempo the engine plays: held to model::TEMPO, as the engine holds it)
            let t = clamp_tempo(t);
            // (the engine set it itself; the Set goes again only when one was handed over after
            // the follower moved the tempo - that one had the old tempo. Not on every followed
            // beat, not for hand-overs from before)
            // (a Set handed over without a count leaves the engine's count unknown, so it never
            // matches: then too. Not compared with the glance's tempo - read at another moment
            // than the follower's, it could send an older tempo back)
            if self.tempo_outside_history(t) && self.engine.syncs() != g.followed_syncs {
                self.sync_engine_now();
            }
        }
        self.rv.pdc_total = g.pdc_total;
        self.rv.sr = g.sr;
        self.rv.rec_latency = g.rec_latency;
        self.rv.preview = g.preview;
        self.rv.any_override = g.any_override;
        self.rv.tempo = g.tempo;
        crate::model::set_ui_tempo(self.song.tempo);
        // the MIDI Out light: the tracks played notes since the last frame
        if g.notes_sent != self.midi_out_seen {
            self.midi_out_seen = g.notes_sent;
            self.midi_out_at = self.ui_now;
        }
        // the tracks' playing state and meters, from their cells
        self.rv.tracks.clear();
        let mut m = Vec::new();
        for (uid, cell) in self.engine.track_cells() {
            let (playing, queued, arr_off, resume) = cell.state();
            self.rv.tracks.insert(*uid, TrackView { playing, queued, arr_off, resume });
            m.push((*uid, cell.take_peak()));
            let rms = cell.take_rms();
            let e = self.meters_rms.entry(*uid).or_insert([0.0; 2]);
            for c in 0..2 {
                e[c] = (e[c] * 0.86).max(rms[c]);
            }
        }
        let mp = g.master;
        for uid in self.engine.keep_hosted() {
            let Some(t) = self.song.all_tracks().find(|t| t.device_deep(uid).is_some()) else { continue };
            let name = t.device_deep(uid).map_or_else(String::new, crate::missing::plugin_label);
            self.notify(&format!("{name} on {} didn't start with its settings as they are: it is off until you change one of its controls. If that doesn't bring it back, take it out and put it in again", t.name));
        }
        self.rebind_plugin_windows();
        // hosted plug-in editors: service the plug-ins' GUI requests, notice windows the user
        // closed, and take the parameter edits made in them (clamped into range by Device::set)
        let mut edited = false;
        let Self { plug_editors, song, .. } = self;
        // (servicing a plug-in's window - and its closing, when the person shuts it - can switch
        // the drawing context away from AbleCraft's window: it is put back after; the person
        // saw a black window after closing a plug-in)
        let _keep = (!plug_editors.is_empty()).then(crate::glkeep::GlKeep::new);
        plug_editors.retain_mut(|(uid, ed)| {
            let edits = ed.idle();
            edited |= ed.state_changed();
            // (a plug-in in a rack too)
            let dev = song.find_device_mut(*uid);
            let there = dev.is_some();
            if let Some(d) = dev {
                for (pid, v) in edits {
                    let was = d.get(&pid);
                    d.set(&pid, v);
                    edited |= d.get(&pid) != was;
                }
            }
            ed.is_open() && there
        });
        // (a sound made in a plug-in's own window is a change to save, though no undo step takes
        // it back: AbleCraft closed without asking - #1278)
        if edited {
            self.changed_outside_history();
        }
        for (k, v) in m {
            let e = self.meters.entry(k).or_insert([0.0; 2]);
            for c in 0..2 {
                e[c] = (e[c] * 0.86).max(v[c]);
            }
            let pk = v[0].max(v[1]);
            let h = self.peak_hold.entry(k).or_insert((0.0, now));
            if pk >= h.0 || now - h.1 > 1.5 {
                *h = (pk, now);
            }
        }
        for c in 0..2 {
            self.master_meter[c] = (self.master_meter[c] * 0.86).max(mp[c]);
        }
        let pk = mp[0].max(mp[1]);
        let h = self.peak_hold.entry(self.song.master.uid).or_insert((0.0, now));
        if pk >= h.0 || now - h.1 > 1.5 {
            *h = (pk, now);
        }
    }

    /// When the first plug-in scan ends, the Set is handed to the engine again: the hosted
    /// plug-ins it couldn't make while the scan ran are made now (#708).
    fn plugin_scan_frame(&mut self) {
        let running = crate::plugins::first_scan_running();
        if self.plugin_scan_seen && !running {
            self.engine.sync_song(&self.song);
        }
        self.plugin_scan_seen = running;
    }

    /// A new Network Sync connection starts with nothing heard: what was kept beside the last one
    /// goes with it (its count of starts and stops stayed, and the difference read as a stop sent
    /// by another copy - #1079).
    fn net_new_session(&mut self) {
        self.net_tempo_seen = f64::NAN;
        self.net_playing_seen = self.rv.playing;
        self.net_run_events = 0;
    }

    /// Network Sync, once a frame: starts or stops it with its setting, sends a tempo or a start /
    /// stop made here to the other copies, and takes theirs.
    fn net_frame(&mut self) {
        if self.prefs.net_sync != self.netsync.is_some() {
            self.netsync = self.prefs.net_sync.then(|| crate::netsync::NetSync::start(self.engine.readout(), crate::netsync::PORT, false));
            self.net_new_session();
        }
        let Some(ns) = self.netsync.as_ref() else { return };
        let mut st = ns.state();
        st.start_stop = self.prefs.net_start_stop;
        st.quantum = self.song.bar_len();
        if self.net_tempo_seen.is_nan() {
            // just switched on: this copy's tempo until it hears the session's
            st.tempo = self.song.tempo;
            self.net_tempo_seen = self.song.tempo;
        }
        let mut retempo = None;
        if (self.song.tempo - self.net_tempo_seen).abs() > 1e-9 {
            // changed here
            st.set_tempo(self.song.tempo);
            self.net_tempo_seen = self.song.tempo;
        } else if (st.tempo - self.net_tempo_seen).abs() > 1e-9 {
            // changed by another copy
            self.net_tempo_seen = st.tempo;
            retempo = Some(st.tempo);
        }
        // the transport: started or stopped here goes out; from another copy, it is followed
        let mut run = None;
        if self.rv.playing != self.net_playing_seen {
            self.net_playing_seen = self.rv.playing;
            if st.start_stop && st.run != self.rv.playing {
                st.set_run(self.rv.playing);
            }
        }
        if st.run_events != self.net_run_events {
            self.net_run_events = st.run_events;
            if st.run != self.rv.playing {
                run = Some(st.run);
            }
        }
        drop(st);
        if let Some(t) = retempo {
            // (to the engine at once - not as an edit, which made an empty undo step and let go
            // of what could be redone; assistants waiting for changes hear of it)
            // (a peer sending the same tempo again: nothing to hand over)
            if self.tempo_outside_history(t) {
                self.sync_engine_now();
            }
        }
        match run {
            Some(true) => self.play(),
            Some(false) => self.stop(),
            None => {}
        }
    }

    /// Records help text for the Info View when `resp` is hovered.
    pub fn hint(&mut self, resp: &egui::Response, title: &str, text: &str) {
        if resp.hovered() {
            self.info = Some((title.to_string(), crate::commands::in_text(text)));
        }
    }

    /// A draggable divider. Returns the new size.
    pub(crate) fn splitter(&mut self, ui: &mut egui::Ui, id: &str, r: Rect, vertical: bool) -> f32 {
        let resp = self.splitter_resp(ui, id, r, vertical, Sense::DRAG);
        if vertical { resp.drag_delta().x } else { resp.drag_delta().y }
    }
    /// Shuts the bottom panel, remembering what it showed.
    pub fn close_bottom(&mut self) {
        if self.show_detail || self.info_on() || self.history_on() {
            self.bottom_hidden_info = Some((self.info_on(), self.show_detail, self.detail, self.show_second, self.history_on()));
        }
        // (the Info View's and the History panel's switches stay on - they are only hidden
        // with the panel - so they are back after a restart, and when the panel opens again)
        if self.prefs.show_info {
            self.info_hidden = true;
        }
        if self.prefs.show_history {
            self.history_hidden = true;
        }
        self.show_detail = false;
    }
    /// Opens the bottom panel the way it was when it was shut (the Device View
    /// if nothing was remembered).
    pub fn open_bottom(&mut self) {
        match self.bottom_hidden_info.take() {
            Some((info, detail, mode, second, history)) if info || detail || history => {
                self.info_hidden = !info;
                self.history_hidden = !history;
                self.show_detail = detail;
                self.detail = mode;
                self.show_second = second;
            }
            _ => {
                self.show_detail = true;
                self.show_second = false;
                self.detail = DetailMode::Devices;
            }
        }
    }
    pub(crate) fn splitter_resp(&mut self, ui: &mut egui::Ui, id: &str, r: Rect, vertical: bool, sense: Sense) -> egui::Response {
        // (a CraftLibs press target: a splitter in the accessibility tree, named for what it sizes)
        let name = match id { "browser" => "Browser Width", "arrmixer" => "Mixer Height", "browser_side" => "Places Width", "clippanel_w" => "Clip Panel Width", "detail" => "Bottom Panel Height", _ => "Divider" };
        let resp = crate::craftpress::press(ui, egui::Id::new(("split", id)), r, name, crate::craftpress::Kind::Splitter, None, sense.senses_drag());
        let hot = resp.hovered() || resp.dragged();
        if hot {
            ui.ctx().set_cursor_icon(if vertical { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
            let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new(("splitp", id))));
            let line = if vertical { Rect::from_center_size(r.center(), vec2(2.0, r.height())) } else { Rect::from_center_size(r.center(), vec2(r.width(), 2.0)) };
            lp.rect_filled(line, 0.0, shade(ACCENT(), if resp.dragged() { 1.0 } else { 0.6 }));
            self.info = Some(("Divider".into(), "Drag to resize this panel. Sizes are remembered.".into()));
        }
        resp
    }
    fn handle_drop(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| !i.raw.dropped_files.is_empty()) {
            self.outside_edit = true;
        }
        self.slot_box_frame(ctx);
        if let Some(item) = egui::DragAndDrop::payload::<BrowserItem>(ctx) {
            // ghost label under the pointer
            if let Some(p) = ctx.pointer_interact_pos() {
                let text = item.label(self);
                let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("dnd_ghost")));
                let r = Rect::from_min_size(p + vec2(12.0, 6.0), vec2(text.len() as f32 * 6.5 + 12.0, 18.0));
                let ground = shade(ACCENT(), 0.85);
                lp.rect_filled(r, crate::theme::rr(2.0), ground);
                lp.text(r.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, text, small(), crate::theme::on_fill(ground));
                // where it will land - the same drop area the release takes (the last one under
                // the pointer). A clip or sample shows a see-through copy of the clip it makes, in
                // its slot or at its beat on the lane, as long as it will be; anything else
                // outlines the lane (in the session the target column lights up instead)
                let target = self.drop_zones.iter().rev().find(|(zr, _)| zr.contains(p)).copied();
                let beats = self.drag_clip_beats(&item);
                let ghost = |r: Rect| {
                    lp.rect_filled(r, crate::theme::rr(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 70));
                    lp.rect_stroke(r, crate::theme::rr(2.0), Stroke::new(1.5, ACCENT()), StrokeKind::Inside);
                    lp.with_clip_rect(r).text(r.left_top() + vec2(4.0, 2.0), Align2::LEFT_TOP, item.label(self), small(), crate::theme::g(255));
                };
                match (target, beats) {
                    (Some((zr, DropTarget::Slot(..))), Some(_)) => ghost(zr.shrink2(vec2(1.0, 1.0))),
                    (Some((zr, DropTarget::ArrLane(_, beat))), Some(len)) => {
                        let x0 = zr.left() + ((beat - self.arr_scroll as f64) as f32) * self.arr_zoom;
                        let x1 = x0 + (len as f32 * self.arr_zoom).max(4.0);
                        let r = Rect::from_min_max(pos2(x0, zr.top() + 1.0), pos2(x1, zr.bottom() - 1.0)).intersect(zr);
                        if r.width() > 0.0 {
                            ghost(r);
                        }
                    }
                    (Some((zr, _)), _) if self.view != View::Session => {
                        lp.rect_stroke(zr, 0.0, Stroke::new(1.5, ACCENT()), StrokeKind::Inside);
                    }
                    _ => {}
                }
            }
            if ctx.input(|i| i.pointer.any_released()) {
                let pos = ctx.pointer_interact_pos();
                if let Some(item) = egui::DragAndDrop::take_payload::<BrowserItem>(ctx)
                    && let Some(p) = pos {
                        let target = self.drop_zones.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, t)| *t);
                        if let Some(t) = target {
                            self.add_item(&item, t);
                        }
                    }
            }
        }
        // a session clip dragged to another slot: move, or copy with Ctrl/Alt
        if let Some(d) = egui::DragAndDrop::payload::<ClipDrag>(ctx) {
            let d = *d;
            // (the session view draws the dragged clip's see-through copy)

            if ctx.input(|i| i.pointer.any_released()) {
                let pos = ctx.pointer_interact_pos();
                let copy = ctx.input(|i| i.modifiers.ctrl || i.modifiers.alt);
                let block = std::mem::take(&mut self.block_drag);
                if egui::DragAndDrop::take_payload::<ClipDrag>(ctx).is_some()
                    && let Some(p) = pos
                        && let Some(t) = self.drop_zones.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, t)| *t) {
                            // (one of a picked block: the whole block - #794)
                            if block && self.slot_block().is_some() {
                                self.move_slot_block(d, t, copy);
                            } else {
                                self.move_session_clip(d, t, copy);
                            }
                        }
            }
        } else {
            self.block_drag = false;
        }
        // files dragged in from the desktop
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        // onto the track under the pointer, else a new track
        let target = ctx
            .pointer_hover_pos()
            .and_then(|pp| self.drop_zones.iter().rev().find(|(r, _)| r.contains(pp)).map(|(_, t)| *t))
            .unwrap_or(DropTarget::NewTrack);
        let mut audio = vec![];
        for f in dropped {
            let p = f.path().to_path_buf();
            if !p.as_os_str().is_empty() {
                let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                if crate::model::is_audio_ext(ext.as_str()) {
                    audio.push(p);
                } else if matches!(ext.as_str(), "sfz" | "sf2" | "ackit" | "adg" | "adv") {
                    // a sampled instrument, a kit or a rack preset
                    self.add_item(&BrowserItem::Kit(p), target);
                } else if ext == "mid" || ext == "midi" {
                    // a MIDI file: its parts become new MIDI tracks
                    self.import_midi_path(&p);
                } else if ext == "als" || ext == "ablecraft" {
                    // a Set (or a Live Set from the original, read into a new Set), opened like
                    // File > Open: "Save changes?" first, then a fresh undo history
                    self.request(Pending2::OpenPath(p));
                }
            }
        }
        self.add_audio_files(audio, target);
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        ctx.request_repaint();
        if self.frame_count >= 120 && !self.shot_requested {
            self.shot_requested = true;
            let (done, saved) = (self.shot_done.clone(), self.shot_saved.clone());
            ctx.request_screenshot(move |img| {
                match save_shot(img.size, &img.pixels, &path) {
                    Ok(()) => saved.store(true, Ordering::SeqCst),
                    Err(e) => {
                        log::warn!("screenshot save failed: {e}");
                        crate::complain(format_args!("ablecraft: couldn't save {}: {e}", path.display()));
                    }
                }
                done.store(true, Ordering::SeqCst);
            });
        }
        if self.shot_done.load(Ordering::SeqCst) || self.frame_count > 3000 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

}

/// Writes `--screenshot`'s picture, `pixels` of `size`, to `path` (its folder made when it isn't there):
/// whole or not at all, so a kind of picture it can't make leaves a file of that name as it was.
fn save_shot(size: [usize; 2], pixels: &[egui::Color32], path: &std::path::Path) -> Result<(), String> {
    let bytes = pixels.iter().flat_map(|p| [p.r(), p.g(), p.b(), 255]).collect();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let picture = image::RgbaImage::from_raw(size[0] as u32, size[1] as u32, bytes).ok_or("an empty picture")?;
    let mut file = std::io::Cursor::new(vec![]);
    image::ImageFormat::from_path(path).and_then(|f| picture.write_to(&mut file, f)).map_err(|e| e.to_string())?;
    crate::files::write_atomic(path, file.into_inner())
}

fn screenshot_free(app: &App) -> bool {
    app.screenshot.is_none()
}

/// A Set saved when '1 Bar' launch quantization was kept as the bar's beats - 3 in 3/4, 3.5 in
/// 7/8 - gets '1 Bar' back (4, which follows the signature in force), for the Set and its clips.
fn old_bar_quant(s: &mut Song) {
    let bl = s.bar_len();
    let old_bar = |q: f64| q > 0.0 && (q - bl).abs() < 1e-6 && !crate::controlbar::LAUNCH_QUANTS.iter().any(|x| (x.1 - q).abs() < 1e-6);
    if old_bar(s.quant) {
        s.quant = 4.0;
    }
    for c in s.tracks.iter_mut().flat_map(|t| t.slots.iter_mut().flatten()) {
        if c.launch_quant.is_some_and(old_bar) {
            c.launch_quant = Some(4.0);
        }
    }
}

/// Writes a take (interleaved stereo frames) to `wanted`, or, when that can't be written, under the
/// same name in AbleCraft's own Recorded folder - with a number when a file there has the name. Says
/// where it is.
fn write_take(wanted: &std::path::Path, data: &[f32], sr: u32) -> Result<PathBuf, String> {
    let put = |p: &std::path::Path| {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        crate::engine::write_new_render(data, &p.to_string_lossy(), sr).map(PathBuf::from)
    };
    let e = match put(wanted) {
        Ok(at) => return Ok(at),
        Err(e) => e,
    };
    let own = crate::prefs::app_dir().join("Recorded").join(wanted.file_name().unwrap_or_default());
    if own == wanted {
        return Err(e);
    }
    put(&own).map_err(|_| e)
}

/// Of the network paths refused while a Set opened, the ones this Set names (by path, or by
/// file name for one it looked for elsewhere): a refusal made at the same moment for something
/// else - an SFZ in the browser, a preview - isn't counted for it (#326).
pub(crate) fn refused_by_set(refused: Vec<String>, song: &Song) -> Vec<String> {
    let name = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_lowercase();
    let refs = song.audio_refs();
    let paths: HashSet<&str> = refs.iter().map(|(_, a)| a.path.as_str()).collect();
    let names: HashSet<String> = refs.iter().map(|(_, a)| name(&a.path)).collect();
    refused.into_iter().filter(|r| paths.contains(r.as_str()) || names.contains(&name(r))).collect()
}

/// The largest AbleCraft Set opened (1 GB): a huge file named .ablecraft would use up the
/// memory (#408).
pub const SET_LIMIT: u64 = 1 << 30;

pub fn load_set(p: &std::path::Path) -> Result<Song, String> {
    load_set_from(p, SET_LIMIT)
}

/// A Set being opened on a worker (`App::open_path`): its file, where the worker sends what it
/// read, and the Set and edit counts when it began (another Set or an edit since wins).
pub struct OpeningSet {
    pub path: PathBuf,
    pub rx: std::sync::mpsc::Receiver<Result<Opened, String>>,
    pub set_gen: u64,
    pub edits: u64,
}

/// A Set read for opening: an AbleCraft Set with the samples on another computer it named
/// (not opened), or a Live Set with what reading it noted.
pub enum Opened {
    Set(Song, Vec<String>),
    Live(Song, crate::als::AlsNotes),
}

/// Whether `p` is named as a Live Set.
pub(crate) fn is_live_set(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("als"))
}

/// What is said of all but the first of `sets`: one window holds one Set.
pub(crate) fn sets_left_out(sets: &[PathBuf]) -> Option<String> {
    let name = |p: &PathBuf| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().to_string();
    let more: Vec<String> = sets.iter().skip(1).map(name).collect();
    (!more.is_empty()).then(|| format!("One window holds one Set: {} {} not opened", more.join(", "), if more.len() == 1 { "was" } else { "were" }))
}

/// Reads the Set at `p` and decodes its samples, for opening - on a worker (#799).
pub(crate) fn load_opened(p: &std::path::Path) -> Result<Opened, String> {
    if is_live_set(p) {
        return crate::als::load_als(p).map(|(s, notes)| Opened::Live(s, notes));
    }
    if let Ok(mut g) = crate::library::REFUSED.lock() {
        g.clear();
    }
    let s = load_set(p)?;
    let refused = crate::library::REFUSED.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default();
    Ok(Opened::Set(s, refused))
}

/// Tests: an open of a file named here waits until its sender is dropped or sends, so a test
/// can see the window go on drawing while a Set loads (#799).
#[cfg(test)]
pub(crate) static OPEN_GATES: std::sync::Mutex<Vec<(PathBuf, std::sync::mpsc::Receiver<()>)>> = std::sync::Mutex::new(Vec::new());

#[cfg(test)]
fn open_gate_wait(p: &std::path::Path) {
    let gate = OPEN_GATES.lock().ok().and_then(|mut g| g.iter().position(|(q, _)| q == p).map(|i| g.remove(i).1));
    if let Some(rx) = gate {
        let _ = rx.recv_timeout(std::time::Duration::from_secs(30));
    }
}

/// As `load_set`, refusing a file past `limit` bytes before it is read.
pub(crate) fn load_set_from(p: &std::path::Path, limit: u64) -> Result<Song, String> {
    let text = crate::files::read_text_limited(p, limit).map_err(|e| format!("Could not open {e}"))?;
    let mut s = serde_json::from_str::<Song>(&text).map_err(|e| format!("Not an AbleCraft set: {e}"))?.opened();
    s.sanitize();
    old_bar_quant(&mut s);
    // (ids past 2^52 can only come from a damaged or hand-made file: the next ones handed out
    // would wrap round onto ids in use)
    if s.next_uid > 1 << 52 {
        return Err("This Set is damaged: an id in it is out of range.".into());
    }
    // (network paths only inside the Set's own folder or a Places folder)
    let places = crate::prefs::saved_places();
    let roots: Vec<&std::path::Path> = p.parent().into_iter().chain(places.iter().map(|x| x.as_path())).collect();
    s.find_beside(p.parent().unwrap_or(std::path::Path::new("")));
    let errs = s.reload_audio(&roots);
    if let Some(e) = errs.first() {
        log::warn!("missing audio: {e}");
    }
    Ok(s)
}

impl App {
    /// View > Second Window: the mixer (every track's strip, the returns and Main) in a window
    /// of its own, to put on a second screen; closing that window turns it off again. Where the
    /// system can't open another window, it shows as a panel inside the main one.
    pub fn second_window_ui(&mut self, ctx: &egui::Context) {
        if !self.second_window {
            return;
        }
        let vid = egui::ViewportId::from_hash_of("ablecraft_second_window");
        let builder = egui::ViewportBuilder::default().with_title("AbleCraft - Mixer").with_inner_size([1200.0, 460.0]).with_min_inner_size([400.0, 300.0]);
        ctx.show_viewport_immediate(vid, builder, |ui, _class| {
            if ui.ctx().text_edit_focused() {
                clipboard_keys(ui.ctx(), clipboard_text);
            }
            // (drop targets measured in the other window mustn't catch drops in this one)
            let keep = self.drop_zones.len();
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(crate::widgets::WIN())).show(ui, |ui| {
                let r = ui.max_rect();
                self.mixer_row(ui, r);
            });
            if ui.ctx().input(|i| i.viewport().close_requested()) {
                self.second_window = false;
            }
            self.drop_zones.truncate(keep);
        });
    }
}

/// The text on the system's clipboard, if there is any.
pub(crate) fn clipboard_text() -> Option<String> {
    arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok()).filter(|t| !t.is_empty())
}

/// Ctrl+C, Ctrl+X and Ctrl+V in the window being drawn, handed to its text field as the
/// clipboard events it knows: the windows pass them on as keys (src/main.rs,
/// `clipboard_shortcuts`). For each window that has text fields, the popped-out ones too, whose
/// input is their own (#1170). `paste`: the clipboard's text.
pub(crate) fn clipboard_keys(ctx: &egui::Context, paste: impl Fn() -> Option<String>) {
    let mut add = vec![];
    for e in &ctx.input(|i| i.events.clone()) {
        if let egui::Event::Key { key, pressed: true, modifiers, .. } = e
            && modifiers.command_only() {
                match key {
                    Key::C => add.push(egui::Event::Copy),
                    Key::X => add.push(egui::Event::Cut),
                    Key::V => add.extend(paste().map(|t| egui::Event::Paste(t.replace("\r\n", "\n")))),
                    _ => {}
                }
            }
    }
    if !add.is_empty() {
        ctx.input_mut(|i| i.events.extend(add));
    }
}

/// What Collect All and Save did: samples copied, the ones not there, the ones that couldn't be
/// copied, and whether the Set was saved after it.
#[derive(Default, Debug)]
pub struct Collected {
    pub copied: usize,
    pub missing: Vec<String>,
    pub failed: Vec<String>,
    pub saved: bool,
}

/// Copies the samples `song` uses from outside its folder `home` to `into`, inside it, and points
/// the Set at the copies.
pub fn collect_samples(song: &mut Song, home: &std::path::Path, into: &std::path::Path) -> Collected {
    let mut got = Collected::default();
    let mut done: Vec<(String, String)> = vec![];
    let note = |list: &mut Vec<String>, p: &std::path::Path| {
        let n = p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string());
        if !list.contains(&n) {
            list.push(n);
        }
    };
    song.audio_refs_mut(&mut |a: &mut crate::model::AudioRef| {
        if a.path.is_empty() {
            return;
        }
        // (one in the folder already: there, or missing like any other)
        if std::path::Path::new(&a.path).starts_with(home) {
            if !std::path::Path::new(&a.path).is_file() {
                note(&mut got.missing, std::path::Path::new(&a.path));
            }
            return;
        }
        if let Some((_, to)) = done.iter().find(|(from, _)| *from == a.path) {
            a.path = to.clone();
            return;
        }
        let src = PathBuf::from(&a.path);
        if !src.is_file() {
            note(&mut got.missing, &src);
            return;
        }
        let _ = std::fs::create_dir_all(into);
        let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "sample.wav".into());
        // (a file of that name already there is used when it is the same file - the same
        // bytes, not only the same size: two kicks from two packs, alike in name and length,
        // were taken as one - #680; else a new name)
        let mut dst = into.join(&name);
        let mut k = 2;
        while dst.exists() && !crate::files::same_contents(&src, &dst) {
            let stem = std::path::Path::new(&name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let ext = std::path::Path::new(&name).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            dst = into.join(format!("{stem} {k}{ext}"));
            k += 1;
        }
        if dst.exists() || std::fs::copy(&src, &dst).is_ok() {
            let to = dst.to_string_lossy().to_string();
            done.push((a.path.clone(), to.clone()));
            a.path = to;
            got.copied += 1;
        } else {
            note(&mut got.failed, &src);
        }
    });
    got
}

impl Collected {
    /// What isn't in the Set's folder after all, for a notice; empty when everything is.
    pub fn left_out(&self) -> String {
        let list = |v: &[String]| if v.len() > 3 { format!("{} and {} more", v[..3].join(", "), v.len() - 3) } else { v.join(", ") };
        let mut s = String::new();
        if !self.missing.is_empty() {
            s.push_str(&format!(" Not found, so silent there too: {}.", list(&self.missing)));
        }
        if !self.failed.is_empty() {
            s.push_str(&format!(" Couldn't be copied: {}.", list(&self.failed)));
        }
        s
    }
}

#[cfg(test)]
thread_local! {
    /// The clock `idle_secs` reads in a test that sets it: one just started reads next to 0, where
    /// a time counted wrong is as good as a right one (#1272).
    pub(crate) static TEST_IDLE_SECS: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
    /// For tests on this thread: what the running plug-in of a device id would give as its
    /// patch (no test loads a real plug-in).
    pub(crate) static TEST_HOSTED_STATE: std::cell::RefCell<HashMap<u64, Vec<u8>>> = std::cell::RefCell::new(HashMap::new());
}

/// A rendered clip - frozen or bounced - shaped like `like`: its name, colour and launch
/// settings, playing the render `audio` (`beats` long, looping from `loop_start`) from its start.
/// What the render played through already - the Start marker, warping, pitch, gain, groove and
/// clip envelopes - is not done again (#783; Freeze kept them, and skipped the clip's beginning:
/// #1051).
fn rendered_clip(like: &Clip, audio: AudioRef, beats: f64, loop_start: f64) -> Clip {
    let mut c = like.clone();
    c.notes.clear();
    c.length = beats;
    c.gain_db = 0.0;
    c.start_marker = 0.0;
    c.end_marker = 0.0;
    c.loop_start = loop_start;
    c.warp = false;
    c.warp_markers.clear();
    c.transpose = 0.0;
    c.detune = 0.0;
    c.envelopes.clear();
    c.audio_groove = None;
    c.groove = None;
    c.audio = Some(audio);
    c
}

/// The render `whole` of track `t`'s Arrangement, its envelopes only where a clip had them: cut there, each
/// piece with those of the clip it stands for. In one clip they went on through all of it, and the track's
/// pan, its sends and their automation did nothing more anywhere on it (#1814).
fn with_envelopes_of(whole: ArrClip, t: &Track, goes_on: impl Fn(AutoTarget) -> bool) -> Vec<ArrClip> {
    let has = |a: &ArrClip, target: AutoTarget| a.clip.envelopes.iter().any(|l| l.target == target && !l.points.is_empty());
    let moved: Vec<&ArrClip> = t.arrangement.iter().filter(|a| a.clip.active && a.clip.envelopes.iter().any(|l| goes_on(l.target) && !l.points.is_empty())).collect();
    let mut out = vec![whole];
    for a in &moved {
        crate::model::split_clips_at(&mut out, a.start);
        crate::model::split_clips_at(&mut out, a.start + a.len);
    }
    for piece in &mut out {
        let middle = piece.start + piece.len / 2.0;
        piece.clip.envelopes.retain(|l| moved.iter().any(|a| a.start <= middle && middle < a.start + a.len && has(a, l.target)));
    }
    out
}

/// The loop start of a session clip's render (`session_loop`), 0 for one that doesn't loop.
fn rendered_loop_start(c: &Clip) -> f64 {
    if c.looping { crate::engine::session_loop(c).0 } else { 0.0 }
}

impl eframe::App for App {
    /// Closing the window, through craft-libs' `craft-quit` (here rather than in `ui`: eframe runs
    /// `logic` also while the window is minimized or hidden). With unsaved changes the close is
    /// held and AbleCraft's own Save / Don't Save / Cancel question shows; Quit then ends the app
    /// the platform's way (on macOS through the system, which closing the window itself can crash).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // whether a mouse button is down, read once for the frame (the history asks it)
        self.pointer_down = ctx.input(|i| i.pointer.any_down());
        // (the release frame is the view's, to finish its drag; after it the drag is over even
        // if that view never drew again - the mouse let go outside, the view closed)
        self.pointer_up_frames = if self.pointer_down { 0 } else { self.pointer_up_frames.saturating_add(1) };
        if self.pointer_up_frames >= 2 {
            self.drag = None;
        }
        self.apply_stop_drag(ctx);
        self.clip_drag_active = egui::DragAndDrop::payload::<ClipDrag>(ctx).is_some();
        // the control channel's waiting requests (src/control.rs)
        self.control_logic(ctx);
        // AI assistants (src/mcp_live.rs): here rather than in `ui`, so they work in real time
        // even while the window is minimized (eframe then runs only this); their edits reach the
        // engine and the undo history at once
        // (a column width dragged: to the engine once, when the button is up)
        if self.layout_dirty && !self.pointer_down {
            self.layout_dirty = false;
            self.dirty = true;
        }
        if self.screenshot.is_none() {
            self.mcp_logic(ctx);
            // the script running in the Script window: its next slice (src/scriptview.rs)
            self.script_logic(ctx);
            if self.ui_now - self.script.draft_at >= 5.0 {
                self.script.draft_at = self.ui_now;
                self.script_keep_draft(&crate::scripteditor::draft_path());
            }
            if self.dirty {
                self.settle_edits();
            }
            self.hold_fresh_set();
            if self.pending_commit && !ctx.input(|i| i.pointer.any_down()) && self.ui_now - self.controller_edit_at >= CONTROLLER_IDLE {
                self.commit_now();
            }
        }
        // requests made during a drag, after the release: one per frame, each handled whole as it
        // would have been then - saved, its action runs; not saved, its question is back - never
        // under a question or a file picker
        if !self.save_waiting.is_empty() && !self.pointer_down && !self.edit_drag_active() && !self.queue_blocked() {
            match self.save_waiting.pop_front() {
                Some(Deferred::Save(p, after)) => {
                    let saved = match p.or_else(|| self.path.clone()) {
                        Some(p) => self.save_to(p),
                        None => false,
                    };
                    match after {
                        Some(a) if saved => self.do_action(a),
                        Some(a) => self.pending = Some(a),
                        None => {}
                    }
                }
                Some(Deferred::Act(a)) => self.request(a),
                None => {}
            }
        }
        self.window_closing(ctx);
        if self.allow_close {
            // (the system's quit is asked for once; elsewhere the window closes itself)
            static SYSTEM_QUIT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if !*SYSTEM_QUIT.get_or_init(craft_quit::quit) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, _raw: &mut egui::RawInput) {
        // craft-libs' runtime reads its root values before every pass (src/craftui.rs)
        crate::craftui::root_input(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.ui_now = now;
        // (kept every frame: restored window state can bring egui's 0.3 s back)
        if ctx.options(|o| o.input_options.max_double_click_delay) < 0.5 {
            ctx.options_mut(|o| o.input_options.max_double_click_delay = 0.5);
        }
        self.frame_count += 1;
        // the selection stays with its clips and tracks across last frame's edits and this
        // pass's assistant calls, before any key or click acts on it (src/selkeep.rs)
        self.keep_selection();
        if self.frame_count == 2 && self.screenshot.is_none() {
            self.engine.start_output();
            if let Some(e) = self.engine.error.take() {
                self.notify(&e);
            }
            let song = self.song.clone();
            self.engine.sync_song(&song);
            self.outputs = crate::engine::list_outputs();
        }
        if self.frame_count > 2 && self.screenshot.is_none() {
            self.audio_watch(now);
            self.second_launches(&ctx);
        }
        // (closing the window and quitting: `logic`, through craft-quit)
        // ---- focus sink -------------------------------------------------
        // An invisible widget pair that is created first every frame and holds
        // keyboard focus whenever no text field needs it. The lock filter set
        // here swallows Tab and the arrow keys, so egui's built-in focus
        // traversal can never grab the menu bar: Tab only switches workviews
        // (handle_keys). The second sink catches the one-frame window after a
        // refocus, when the first sink's filter is still egui's default.
        {
            let sink_a = egui::Id::new("focus_sink");
            let sink_b = egui::Id::new("focus_sink2");
            let sink_rect = || egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1.0, 1.0));
            let resp_a = ui.interact(sink_rect(), sink_a, egui::Sense::focusable_noninteractive());
            let _resp_b = ui.interact(sink_rect(), sink_b, egui::Sense::focusable_noninteractive());
            // the sink is the window's document canvas for craft-libs' runtime (src/craftui.rs)
            crate::craftui::canvas(&ctx, sink_a);
            let focused = ctx.memory(|m| m.focused());
            if focused.is_none() {
                resp_a.request_focus();
            }
            // while a sink holds focus it eats every traversal key
            let filter = egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
            ctx.memory_mut(|m| {
                m.set_focus_lock_filter(sink_a, filter);
                m.set_focus_lock_filter(sink_b, filter);
            });
            // stray focus (a menu-bar button after its menu closed, a device
            // chooser) goes back to the sink, unless a dialog is open
            if let Some(id) = focused
                && id != sink_a && id != sink_b && !self.any_dialog_open() && !ctx.any_popup_open() && !ctx.text_edit_focused() {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                    resp_a.request_focus();
                }
        }
        if self.frame_count < 5 {
            App::apply_zoom(&ctx, self.prefs.ui_scale);
            // pictures: make the window the size of the reference screenshots, in screen pixels
            if self.screenshot.is_some() && self.frame_count == 3 {
                // (with ABLECRAFT_ZOOM the window keeps its size in pixels, so a large interface
                // zoom leaves the layout less room, as on a high-scaling screen)
                let zenv = std::env::var("ABLECRAFT_ZOOM").ok().and_then(|v| v.trim().parse::<f32>().ok()).map(|z| z.clamp(0.6, 2.0) / crate::prefs::Prefs::default().ui_scale.max(0.1)).unwrap_or(1.0);
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(2558.0, 1378.0) / ctx.zoom_factor() / ctx.native_pixels_per_point().unwrap_or(1.0) * ctx.pixels_per_point() / zenv));
            }
        }
        self.screenshot_tick(&ctx);
        self.read_engine(now);
        self.ride_frame();
        self.net_frame();
        self.plugin_scan_frame();
        if self.route_snapshot.is_none() {
            self.route_snapshot = Some(crate::model::route_tags(&self.song));
        }
        self.keep_locator_pick();
        // a click or a key while a controller's step waits: that step is kept now, before the
        // person's edit changes the Set, so one Undo doesn't take back both
        if self.controller_pending && self.pending_commit && !self.dirty && ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))) {
            self.commit_now();
        }
        self.handle_keys(&ctx);
        self.apply_stop_drag(&ctx);
        // file dialogs (craft-dialogs, src/filedlg.rs): answers run, then a queued one shows
        self.file_dialogs_frame(&ctx, _frame);
        // macOS: the system menu bar's chosen items (src/menubar.rs)
        self.system_menu_frame(&ctx);
        // (the browser sets this again while the pointer is over it)
        self.browser_hover = false;
        self.handle_midi();
        self.apply_stop_drag(&ctx);
        self.plugin_window_keys(&ctx);
        self.release_stuck_notes(&ctx);
        self.surface_feedback();
        self.grid_feedback();
        self.audio_input_tick();
        self.finish_clip_hold(&ctx);
        self.autosave_tick(now);
        self.takes_tick(now);
        self.drop_zones.clear();
        self.info_last = self.info.take();
        self.second_window_ui(&ctx);
        self.console_window(&ctx);
        self.script_window(&ctx);

        self.edge_resize(&ctx);
        egui::Panel::top("titlebar")
            .exact_size(28.0)
            .frame(egui::Frame::new().fill(crate::theme::g(32)))
            .show(ui, |ui| self.title_bar(ui, &ctx));
        egui::Panel::top("menubar")
            .exact_size(34.0)
            .frame(egui::Frame::new().fill(PANEL()).inner_margin(Margin { left: 2, right: 4, top: 3, bottom: 3 }))
            .show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("control")
            .exact_size(38.0)
            .frame(egui::Frame::new().fill(PANEL()).inner_margin(Margin::symmetric(6, 4)))
            .show(ui, |ui| self.control_bar(ui, &ctx));
        egui::Panel::bottom("status")
            .show_separator_line(false)
            .exact_size(34.0)
            .frame(egui::Frame::new().fill(PANEL()).inner_margin(Margin { left: 10, right: 8, top: 5, bottom: 5 }))
            .show(ui, |ui| self.status_bar(ui));
        // View > Console, docked above the status bar (it covers nothing)
        self.console_panel(ui);
        // View > Script, docked at the right (src/scriptview.rs)
        self.script_panel(ui);
        let full = ui.max_rect();
        // what is left between the control bar and the status bar
        let free = ui.available_rect_before_wrap();
        // the views above the bottom panel keep room for the browser's search and a few rows and
        // the clip grid's header and rows, even at large interface zooms
        let max_detail = (free.height().min(full.height() - 160.0) - 190.0).max(110.0);
        self.prefs.detail_h = self.prefs.detail_h.clamp(110.0, max_detail);
        self.prefs.browser_w = self.prefs.browser_w.clamp(150.0, (full.width() * 0.5).max(160.0));
        let mut detail_rect = None;
        // Full-Height Browser: the browser goes in first, so it reaches down beside the Detail View
        let mut browser_rect = None;
        if self.prefs.full_height_browser {
            browser_rect = self.browser_panel(ui);
        }
        // Like the original: the Clip View and the Device View can show together, stacked. The
        // Clip View (on top) is the part that resizes; the Device View keeps a fixed height and
        // has only two states, shown or hidden.
        let (clip_shown, devs_shown) = self.bottom_views();
        let devs_h = if devs_shown { DEVICE_H } else { 0.0 };
        let clip_h = if clip_shown { self.prefs.detail_h.min((max_detail - devs_h).max(110.0)) } else { 0.0 };
        // (the bottom panel opened another way than its divider - a double-clicked clip, the
        // View menu: the side panels hidden with it come back too)
        if self.show_detail {
            self.info_hidden = false;
            self.history_hidden = false;
        }
        let side_panels = self.info_on() || self.history_on();
        self.info_shown = false;
        self.history_shown = false;
        let panel_h = (clip_h + devs_h).max(if side_panels && !self.show_detail { DEVICE_H } else { 0.0 });
        let mut split_rect: Option<Rect> = None;
        if self.show_detail || side_panels {
            let r = egui::Panel::bottom("detail")
                .show_separator_line(false)
                .exact_size(panel_h)
                .frame(egui::Frame::new().fill(PANEL()).inner_margin(Margin { left: 10, right: 8, top: 4, bottom: 2 }))
                .show(ui, |ui| {
                    // the Info View sits in the bottom-left corner, the views beside it
                    let mut area = ui.max_rect();
                    // on a narrow window the side panels give way (History first) so the Clip
                    // and Device views keep room to work in
                    // (each side panel takes its width, a 2-point inset and a 10-point gap; with the
                    // views shut a panel must still fit whole, not be cut at the window's edge)
                    let views_min = if self.show_detail { 420.0 } else { 0.0 };
                    self.side_room = (area.width(), views_min);
                    let (show_info, show_hist) = Self::side_layout_ordered(area.width(), views_min, self.info_on(), self.history_on(), self.history_first);
                    // a panel just switched on that has no room: say so now, with this frame's room
                    match self.panel_request.take() {
                        Some(0) if !show_info => self.status = "Info View on, but the window is too narrow to show it beside the Clip and Device views".into(),
                        Some(1) if !show_hist && show_info => self.status = "History panel on, but there is no room for it beside the Info View and the Clip and Device views".into(),
                        Some(1) if !show_hist => self.status = "History panel on, but the window is too narrow to show it beside the Clip and Device views".into(),
                        _ => {}
                    }
                    self.info_shown = show_info;
                    self.history_shown = show_hist;
                    if show_info {
                        let ir = Rect::from_min_size(area.min + vec2(2.0, 0.0), vec2(INFO_W, area.height()));
                        self.info_view(ui, ir);
                        area.min.x = ir.right() + 10.0;
                    }
                    // the History panel beside it (src/actions.rs)
                    if show_hist {
                        let hr = Rect::from_min_size(area.min + vec2(2.0, 0.0), vec2(HISTORY_W, area.height()));
                        self.history_view(ui, hr);
                        area.min.x = hr.right() + 10.0;
                    }
                    if clip_shown && devs_shown {
                        let top = Rect::from_min_max(area.min, pos2(area.right(), area.top() + clip_h - 6.0));
                        let bot = Rect::from_min_max(pos2(area.left(), area.top() + clip_h), area.max);
                        let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(top));
                        cui.set_clip_rect(top.expand(2.0));
                        self.detail_view_mode(&mut cui, DetailMode::Clip);
                        let mut dui = ui.new_child(egui::UiBuilder::new().max_rect(bot));
                        dui.set_clip_rect(bot.expand(2.0));
                        self.detail_view_mode(&mut dui, DetailMode::Devices);
                        split_rect = Some(Rect::from_min_max(pos2(area.left(), top.bottom()), pos2(area.right(), bot.top())));
                    } else if self.show_detail {
                        let mode = if clip_shown { DetailMode::Clip } else { DetailMode::Devices };
                        let mut dui = ui.new_child(egui::UiBuilder::new().max_rect(area));
                        dui.set_clip_rect(area.expand(2.0));
                        self.detail_view_mode(&mut dui, mode);
                    }
                });
            detail_rect = Some(r.response.rect);
        }
        if !self.prefs.full_height_browser {
            browser_rect = self.browser_panel(ui);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL()).inner_margin(Margin { left: 4, right: 8, top: 8, bottom: 4 }))
            .show(ui, |ui| {
                let r = ui.max_rect();
                ui.painter().rect_filled(r, crate::theme::rr(4.0), WIN());
                let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(1.0)));
                cui.set_clip_rect(r.shrink(1.0));
                match self.view {
                    View::Session => self.session_view(&mut cui),
                    View::Arrange => self.arrange_view(&mut cui),
                }
                // the view is drawn square; what lies outside the rounded corners (a track
                // title's colour poked out there) gets the background colour again
                // (no outline: the gap around the panel is its edge; the dividers light up
                // only under the pointer - the person's note, round 95)
                crate::widgets::mask_corners(ui.painter(), r, crate::theme::rr(4.0) + 0.5, PANEL());
            });
        // dividers last, so they sit on top of everything they border
        // the bottom panel's top edge. It is one handle (one id) whether the panel is open
        // or shut, so a drag that shuts the panel keeps hold of it: pulling back up while
        // still holding opens it again. Shut, the handle sits just above the status bar.
        // With the Clip View up it resizes it (dragging on past the smallest size hides
        // it); with only the Device View it cannot go higher, and dragging it down shuts
        // the panel together with the Info View. A double-click shuts or opens it.
        {
            let open = detail_rect.is_some();
            let h = match detail_rect {
                Some(r) => Rect::from_center_size(pos2(r.center().x, r.top()), vec2(r.width(), 7.0)),
                None => Rect::from_min_max(pos2(free.left(), free.bottom() - 7.0), free.max),
            };
            // (shut, there is no grey grip drawn: the edge above the status bar still takes
            // hold and lights up under the pointer)
            let resp = self.splitter_resp(ui, "detail", h, false, Sense::click_and_drag());
            let d = resp.drag_delta().y;
            let pull_id = egui::Id::new("detail_pull");
            let hid_id = egui::Id::new("detail_pull_hid_clip");
            let mut pulled: f32 = ui.ctx().data(|dd| dd.get_temp(pull_id)).unwrap_or(0.0);
            let mut hid_clip: bool = ui.ctx().data(|dd| dd.get_temp(hid_id)).unwrap_or(false);
            if resp.double_clicked() {
                if open {
                    self.close_bottom();
                } else {
                    self.open_bottom();
                }
                pulled = 0.0;
                hid_clip = false;
            } else if d != 0.0 {
                if !open {
                    // shut: pulling up (in the same drag or a new one) opens it again
                    pulled = (pulled + d).min(0.0);
                    if pulled < -30.0 {
                        self.open_bottom();
                        pulled = 0.0;
                        // it opens where the pointer is (its top edge under the mouse) rather
                        // than jumping to its old height; from then on it follows the drag
                        if let Some(py) = ui.ctx().pointer_interact_pos().map(|p| p.y) {
                            let (clip_on, devs_on) = self.bottom_views();
                            if clip_on {
                                let devs = if devs_on { DEVICE_H } else { 0.0 };
                                let max_clip = (max_detail - devs).max(110.0);
                                self.prefs.detail_h = (free.bottom() - py - devs).clamp(110.0, max_clip);
                            }
                        }
                    }
                } else if clip_shown {
                    let max_clip = (max_detail - if devs_shown { DEVICE_H } else { 0.0 }).max(110.0);
                    let before = self.prefs.detail_h;
                    self.prefs.detail_h = (self.prefs.detail_h - d).clamp(110.0, max_clip);
                    let overshoot = if before <= 110.0 && d > 0.0 { d } else { 0.0 };
                    pulled += overshoot;
                    if pulled > 60.0 {
                        self.toggle_bottom_view(DetailMode::Clip);
                        pulled = 0.0;
                        hid_clip = true;
                    }
                } else {
                    // only the Device View (or the Info View): it shuts when pulled down; if this
                    // same drag hid the Clip View, pulling back up brings that back
                    pulled = if hid_clip { pulled + d } else { (pulled + d).max(0.0) };
                    if hid_clip && pulled < -30.0 {
                        self.toggle_bottom_view(DetailMode::Clip);
                        pulled = 0.0;
                        hid_clip = false;
                        // the piano roll comes back with its top edge under the pointer, not at
                        // its old height, and keeps following the drag
                        if let Some(py) = ui.ctx().pointer_interact_pos().map(|p| p.y) {
                            let (_, devs_on) = self.bottom_views();
                            let devs = if devs_on { DEVICE_H } else { 0.0 };
                            let max_clip = (max_detail - devs).max(110.0);
                            self.prefs.detail_h = (free.bottom() - py - devs).clamp(110.0, max_clip);
                        }
                    } else if pulled > 60.0 {
                        self.close_bottom();
                        pulled = 0.0;
                    }
                }
            } else if !resp.dragged() {
                pulled = 0.0;
                hid_clip = false;
            }
            ui.ctx().data_mut(|dd| {
                dd.insert_temp(pull_id, pulled);
                dd.insert_temp(hid_id, hid_clip);
            });
            if resp.hovered() {
                self.info = Some((
                    "Bottom Panel Edge".into(),
                    if open && !clip_shown {
                        "Drag down to shut the bottom panel; keep holding and pull back up to bring it back, or drag up the grip it leaves above the status bar. Double-click to shut or open it.".into()
                    } else if open {
                        "Drag to resize the Clip View; drag down past its smallest size to hide it, and further to shut the panel. Keep holding and pull back up to bring it back. Double-click to shut the panel.".into()
                    } else {
                        "Drag up, or double-click, to open the bottom panel again the way it was.".into()
                    },
                ));
            }
        }
        if detail_rect.is_some() {
            // the border between the two views: dragging it down far enough hides the Device View
            if let Some(sr) = split_rect {
                let id = egui::Id::new("clipdev_split");
                let resp = crate::craftpress::press(ui, id, sr, "Clip and Device Views", crate::craftpress::Kind::Splitter, None, true);
                if resp.hovered() || resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    ui.painter().rect_filled(sr, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30));
                }
                let pulled: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0.0);
                if resp.dragged() {
                    let np = pulled + resp.drag_delta().y;
                    ui.ctx().data_mut(|d| d.insert_temp(id, np));
                    if np > 60.0 {
                        self.show_second = false;
                        self.detail = DetailMode::Clip;
                        ui.ctx().data_mut(|d| d.remove::<f32>(id));
                    }
                } else if pulled != 0.0 {
                    ui.ctx().data_mut(|d| d.remove::<f32>(id));
                }
                self.hint(&resp, "Clip / Device Border", "The Device View keeps its height. Drag this border down to hide the Device View; the arrow at the bottom right brings it back.");
            }
        }
        if let Some(r) = browser_rect {
            let h = Rect::from_center_size(pos2(r.right(), r.center().y), vec2(7.0, r.height()));
            let d = self.splitter(ui, "browser", h, true);
            if d != 0.0 {
                self.prefs.browser_w = (self.prefs.browser_w + d).clamp(150.0, (full.width() * 0.5).max(160.0));
            }
        }
        // (the session mixer has a fixed height, like the original: no divider above it)
        // the arrangement's mixer section: its top edge drags between the two minimums
        if self.view == View::Arrange && self.show_mixer
            && let Some(y) = self.arr_mixer_split_y {
                let left = browser_rect.map(|r| r.right()).unwrap_or(full.left());
                let h = Rect::from_min_max(pos2(left, y - 4.0), pos2(full.right(), y + 3.0));
                let d = self.splitter(ui, "arrmixer", h, false);
                if d != 0.0 {
                    self.prefs.arr_mixer_h -= d;
                }
            }
        if ctx.input(|i| i.pointer.any_released()) && self.frame_count > 3 && self.screenshot.is_none() {
            // remember panel sizes
            self.prefs_dirty = true;
        }
        if self.prefs_dirty && !ctx.input(|i| i.pointer.any_down()) {
            self.prefs_dirty = false;
            self.prefs.save();
        }
        crate::craftdlg::set_room(ctx.content_rect().height());
        self.windows(&ctx);
        self.extra_windows(&ctx);
        self.help_windows(&ctx);
        self.libraries_window(&ctx);
        if self.screenshot.is_none() {
            self.mcp_confirm_window(&ctx);
        }
        self.handle_drop(&ctx);
        // (a Set being opened on a worker: in place when it has arrived - #799)
        self.poll_opening(&ctx);
        // (a clip's stems, put in when they are done - #1443)
        self.poll_stems(&ctx);
        // (a plug-in rescan running on a thread of its own: said when it ends - #737)
        if let Some(found) = crate::plugins::take_rescan_done() {
            self.notify(&format!("Plug-in scan: {found} CLAP/VST3 plug-ins found"));
        }
        self.draw_toast(&ctx, now);
        // (structural changes asked for while the views drew)
        for f in std::mem::take(&mut self.later) {
            f(self);
        }
        // a device whose code failed while sound played: it was switched off; said once each
        let panics = crate::engine::DSP_PANICS.load(Ordering::Relaxed);
        if panics > self.panics_told {
            self.panics_told = panics;
            self.notify("A device stopped working and was switched off (the rest of the Set plays on). Save your work; switching the device off and on again tries it once more.");
        }

        if self.dirty {
            self.settle_edits();
        } else if !self.plugin_open_queue.is_empty() && self.frame_count > self.engine_synced_frame {
            // the engine has the new plug-ins by now: open their windows (if they were kept; those in
            // a rack's chain or a kit too - #1714)
            for (uid, name) in std::mem::take(&mut self.plugin_open_queue) {
                if self.song.find_device(uid).is_some() {
                    self.open_plugin_window(uid, &name);
                }
            }
        }
        self.hold_fresh_set();
        if self.pending_commit && !ctx.input(|i| i.pointer.any_down()) && self.ui_now - self.controller_edit_at >= CONTROLLER_IDLE {
            self.commit_now();
        }
        let title = format!("AbleCraft - {}{}", self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled".into()), if self.modified { "*" } else { "" });
        // (sent when it changes - and now and then, should the window have missed one - not
        // every 30th frame whatever happened: each send is a round trip to the window system)
        let title_id = egui::Id::new("window_title");
        let last: Option<String> = ctx.data(|d| d.get_temp(title_id));
        if last.as_deref() != Some(title.as_str()) || self.frame_count % 600 == 1 {
            ctx.data_mut(|d| d.insert_temp(title_id, title.clone()));
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        // (on Linux an open plug-in editor runs on AbleCraft's frames: its timers and window events
        // are serviced each frame, so it gets them often)
        let editors_here = cfg!(target_os = "linux") && !self.plug_editors.is_empty();
        if self.rv.playing || self.engine.lock().preview.is_some() || self.master_meter[0] > 0.001 || self.toast.is_some() || self.record || editors_here {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        // the control channel (src/control.rs): due pictures, and input this pass handled
        self.control_ui(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        crate::single::closing();
        if self.screenshot.is_none() {
            self.prefs.save();
            self.script_keep_draft(&crate::scripteditor::draft_path());
        }
        // renders made this run that nothing uses any more (#475)
        self.sweep_renders();
        // notes sent to external synths end (and the MIDI-out thread gets a moment to send them
        // before the program ends)
        let out = {
            let mut rt = self.engine.lock();
            rt.release_midi_out(true);
            rt.midi_out.is_some()
        };
        if out {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

/// The focus sink, proven headlessly against the real egui: a raw Tab event can
/// never hand keyboard focus to the menu bar (or any other widget) while the
/// sink holds focus, and without the sink it would (that is the bug the person
/// saw: "pressing tab multiple times makes me go over the top menu").
#[cfg(test)]
impl App {
    /// An App for tests, with no window and no sound card: as for pictures (the default
    /// settings, no autosave or recovery), its MIDI ports closed, the engine never started.
    pub(crate) fn for_tests() -> Self {
        let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        let shot = std::env::temp_dir().join(format!("ablecraft-app-test-{}.png", std::process::id()));
        App::new(&cc, Some(shot), None, false)
    }

    /// Another Set opened, as File > Open puts it in place.
    pub(crate) fn open_for_tests(&mut self, s: Song) {
        self.replace_song(s, None);
    }

    /// Hands the edits made so far on and keeps them as one undo step, as a frame's end does.
    pub(crate) fn finish_edit(&mut self) {
        if self.dirty {
            self.settle_edits();
        }
        self.commit_now();
    }
}

/// Runs `f` on each hosted plug-in of `s`, in racks and on a frozen track's kept original too.
fn each_hosted<'a>(s: &'a Song, f: &mut dyn FnMut(&'a Device)) {
    for d in s.all_tracks().flat_map(|t| t.devices.iter().chain(t.frozen.iter().flat_map(|f| &f.devices))) {
        d.each_inside(&mut |d| {
            if crate::plugins::is_hosted(&d.kind) {
                f(d);
            }
        });
    }
}

/// The device ids of `each_hosted`.
fn hosted_ids(s: &Song) -> HashSet<u64> {
    let mut ids = HashSet::new();
    each_hosted(s, &mut |d| {
        ids.insert(d.uid);
    });
    ids
}

/// The output ports (their numbers in `ports`) that go with a pad grid's or control surface's
/// inputs `ins`, and whether they changed from the names in `kept` - which then takes the new
/// ones, and the caller resets its feedback: with no output yet nothing is built, so nothing
/// counts as sent, and a new set of outputs gets everything (#827).
fn feedback_outs(ins: &[String], ports: &[String], kept: &mut Vec<String>) -> (Vec<usize>, bool) {
    let outs: Vec<usize> = ins.iter().filter_map(|name| crate::surface::matching_output(name, ports)).collect();
    let names: Vec<String> = outs.iter().filter_map(|&i| ports.get(i).cloned()).collect();
    let changed = names != *kept;
    if changed {
        *kept = names;
    }
    (outs, changed)
}

/// A way to do something, by name, for tests that try each.
#[cfg(test)]
type Way = (&'static str, fn(&mut App));
#[cfg(test)]
#[path = "recording_tests.rs"]
mod recording_tests;
#[cfg(test)]
#[path = "bars_tests.rs"]
mod bars_tests;
#[cfg(test)]
#[path = "picks_tests.rs"]
mod picks_tests;
#[cfg(test)]
#[path = "cut_tests.rs"]
mod cut_tests;
#[cfg(test)]
#[path = "outside_tests.rs"]
mod outside_tests;
#[cfg(test)]
#[path = "files_tests.rs"]
mod files_tests;
#[cfg(test)]
#[path = "limits_tests.rs"]
mod limits_tests;
#[cfg(test)]
#[path = "import_tests.rs"]
mod import_tests;
#[cfg(test)]
#[path = "patch_tests.rs"]
mod patch_tests;
#[cfg(test)]
#[path = "song_edit_tests.rs"]
mod song_edit_tests;
#[cfg(test)]
#[path = "view_tests.rs"]
mod view_tests;
#[cfg(test)]
#[path = "interface_tests.rs"]
mod interface_tests;
#[cfg(test)]
#[path = "panel_tests.rs"]
mod panel_tests;

#[cfg(test)]
#[path = "frozen_tests.rs"]
mod frozen_tests;

#[cfg(test)]
mod app_tests {
    use super::*;

    /// A slot take whose scene is gone, or whose slot another clip took meanwhile, goes into a
    /// free slot: no clip is replaced and no take lost (#1141).
    #[test]
    fn a_take_never_replaces_another_clip() {
        let dir = crate::test_dir::TestDir::new("take-1141");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        app.song = Song::empty();
        let t = app.song.add_track(TrackKind::Audio, 0);
        app.song.fix();
        let uid = app.song.tracks[t].uid;
        app.song.tracks[t].slots[1] = Some(Clip::midi("mine", [0, 0, 0], 4.0));
        let take = || vec![0.2f32; 48_000];
        app.place_slot_take(uid, 1, (0.0, take()), 48_000.0, 0.0);
        assert_eq!(app.song.tracks[t].slots[1].as_ref().unwrap().name, "mine");
        assert!(app.song.tracks[t].slots[2].as_ref().is_some_and(|c| c.is_audio()), "{}", app.status);
        app.place_slot_take(uid, usize::MAX, (0.0, take()), 48_000.0, 0.0);
        assert!(app.song.tracks[t].slots[0].as_ref().is_some_and(|c| c.is_audio()));
    }

    /// A take recorded while the tempo lane plays 60 BPM under a Set at 120 is as long as the
    /// beats it was played over, up to the punch-out, and plays back at the speed it was
    /// recorded at (#1134); under a tempo that changes, each beat is pinned.
    #[test]
    fn a_take_under_a_tempo_lane_is_placed_and_warped_by_it() {
        let dir = crate::test_dir::TestDir::new("take-1134");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        app.song = Song::empty();
        app.song.tempo = 120.0;
        let t = app.song.add_track(TrackKind::Audio, 0);
        app.song.fix();
        let uid = app.song.tracks[t].uid;
        app.song.master.auto = vec![crate::model::tempo_lane(&[(0.0, 60.0, 0.0)])];
        (app.song.loop_start, app.song.loop_len, app.punch_out) = (4.0, 4.0, true);
        // ten seconds: beats 0 to 10
        app.place_audio_takes(HashMap::from([(uid, (0.0, vec![0.2f32; 2 * 80_000]))]), 8_000.0, 0.0);
        let a = &app.song.tracks[t].arrangement[0];
        assert!((a.start, (a.len * 1e6).round() / 1e6) == (0.0, 8.0), "{} for {}", a.start, a.len);
        assert_eq!(a.clip.audio.as_ref().unwrap().data.as_ref().unwrap().frames(), 64_000);
        assert!((a.clip.warp_bpm - 60.0).abs() < 1e-6 && a.clip.warp_markers.is_empty());
        // a tempo that changes on the way
        app.song.master.auto[0] = crate::model::tempo_lane(&[(0.0, 60.0, 0.0), (4.0, 60.0, 0.0), (4.0, 120.0, 0.0)]);
        app.place_slot_take(uid, 0, (0.0, vec![0.2f32; 2 * 48_000]), 8_000.0, 0.0);
        let c = app.song.tracks[t].slots.iter().flatten().next().expect("a clip");
        assert!((c.length - 8.0).abs() < 1e-3, "{}", c.length);
        assert!((crate::model::audio_secs(c, 4.0, 120.0) - 4.0).abs() < 1e-3 && (crate::model::audio_secs(c, 6.0, 120.0) - 5.0).abs() < 1e-3);
    }

    /// Freezing an armed track disarms it, a frozen or group track is never armed - by a mapped
    /// button, a control surface, or a Set file that says so - and one recording now isn't frozen
    /// (#1081, #1140).
    #[test]
    fn a_frozen_track_is_never_armed() {
        let dir = crate::test_dir::TestDir::new("arm-1140");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        let t = midi_with_clip(&mut app);
        let uid = app.song.tracks[t].uid;
        app.song.tracks[t].arm = true;
        app.record = true;
        app.rv.playing = true;
        app.freeze_track(t, true);
        assert!(app.song.tracks[t].frozen.is_none() && app.status.contains("recording"), "{}", app.status);
        app.record = false;
        app.rv.playing = false;
        app.freeze_track(t, true);
        assert!(app.song.tracks[t].frozen.is_some() && !app.song.tracks[t].arm, "{}", app.status);
        app.run_mapping(MapTarget::Arm(uid));
        assert!(!app.song.tracks[t].arm && app.status.contains("frozen"), "{}", app.status);
        app.song.tracks[t].arm = true;
        app.song.fix();
        assert!(!app.song.tracks[t].arm, "nor from a file");
        // (a Mackie Control's Rec button on the track's strip)
        app.surface_bank = t;
        app.status.clear();
        app.surface_act(crate::surface::Act::Arm(0));
        assert!(!app.song.tracks[t].arm && app.status.contains("frozen"), "{}", app.status);
        app.unfreeze_track(t);
        app.surface_act(crate::surface::Act::Arm(0));
        assert!(app.song.tracks[t].arm, "the same button arms it once unfrozen");
        app.freeze_track(t, true);
        // Save as Default Track takes what the track is under the freeze (#1165)
        let d = crate::session::default_track_of(&app.song.tracks[t]);
        assert!(d.kind == TrackKind::Midi && d.arrangement.is_empty() && d.frozen.is_none());
    }

    /// A new Network Sync connection forgets what the last one heard (#1079).
    #[test]
    fn a_new_network_session_starts_with_nothing_heard() {
        let mut app = App::for_tests();
        app.net_run_events = 3;
        app.rv.playing = true;
        app.net_new_session();
        assert!(app.net_run_events == 0 && app.net_playing_seen && app.net_tempo_seen.is_nan());
    }

    /// Freeze keeps the patch a hosted plug-in has now: it is what the render plays, what Unfreeze
    /// brings back and what Undo goes back to - not the one of the last save (#1046).
    #[test]
    fn freeze_keeps_the_plug_ins_patch_as_it_is() {
        let dir = crate::test_dir::TestDir::new("freeze-1046");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        let t = midi_with_clip(&mut app);
        let mut d = app.song.device("stereo_utility").unwrap();
        d.kind = "clap:test.no-such-plug-in-1046".into();
        let uid = d.uid;
        app.song.tracks[t].devices.push(d);
        app.changed();
        app.finish_edit();
        TEST_HOSTED_STATE.with(|s| s.borrow_mut().insert(uid, vec![1, 2, 3]));
        let patch = |t: &Track| t.devices.iter().find(|d| d.uid == uid).and_then(|d| d.state.clone());
        assert_eq!(patch(&app.song.tracks[t]), None, "never saved");
        app.freeze_track(t, true);
        let kept = app.song.tracks[t].frozen.as_deref().unwrap_or_else(|| panic!("frozen: {}", app.status));
        assert_eq!(patch(kept), Some(vec![1, 2, 3]));
        app.finish_edit();
        app.undo();
        assert_eq!(patch(&app.song.tracks[t]), Some(vec![1, 2, 3]), "Undo of the freeze too");
        TEST_HOSTED_STATE.with(|s| s.borrow_mut().clear());
    }

    /// Export, its stems and a bounce play the patch a hosted plug-in has now, not the one of the
    /// last save (#1046).
    #[test]
    fn exports_and_bounces_play_the_plug_ins_patch_as_it_is() {
        use crate::plugins::stand_in;
        stand_in::register();
        let dir = crate::test_dir::TestDir::new("export-1046");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        app.song = Song::empty();
        let t = midi_with_clip(&mut app);
        let c = app.song.tracks[t].slots[0].clone().unwrap();
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, c.clone())];
        app.song.tracks[t].name = "Keys".into();
        let synth = app.song.device("duo_synth").unwrap();
        let mut d = app.song.device("stereo_utility").unwrap();
        d.kind = stand_in::ID.into();
        let uid = d.uid;
        app.song.tracks[t].devices = vec![synth, d];
        app.song.fix();
        app.finish_edit();
        let peak = |c: &AudioRef| c.data.as_ref().expect("a sound").ch().iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
        let read = |p: PathBuf| AudioRef { data: Some(crate::model::load_audio(&p.to_string_lossy()).unwrap()), path: String::new() };
        // each way of rendering, from the Set as last saved: how loud it came out
        let run = |app: &mut App| -> Vec<f32> {
            let stems = dir.join("stems");
            std::fs::create_dir_all(&stems).unwrap();
            let ways: [&dyn Fn(&mut App) -> AudioRef; 4] = [
                &|a| {
                    a.export_to(&dir.join("mix.wav"));
                    read(dir.join("mix.wav"))
                },
                &|a| {
                    a.export_stems_to(stems.clone(), "wav");
                    read(stems.join("01 Keys.wav"))
                },
                &|a| a.bounce_clip(t, &c).unwrap().audio.unwrap(),
                &|a| a.bounce_piece(t, &ArrClip::new(0.0, 4.0, c.clone())).unwrap().audio.unwrap(),
            ];
            ways.iter()
                .map(|way| {
                    app.song.tracks[t].devices[1].state = Some(b"saved".to_vec());
                    peak(&way(app))
                })
                .collect()
        };
        let heard = run(&mut app);
        assert!(heard.iter().all(|p| *p > 0.01), "the saved patch plays: {heard:?}");
        TEST_HOSTED_STATE.with(|s| s.borrow_mut().insert(uid, stand_in::SILENT.to_vec()));
        let now = run(&mut app);
        TEST_HOSTED_STATE.with(|s| s.borrow_mut().clear());
        assert_eq!(now, [0.0; 4], "the mix, a stem, a bounced clip and a bounced piece with the patch as it is");
    }

    /// An input that can't be opened - unplugged, say - is tried again every 3 seconds, said
    /// once, until it opens (#1052).
    #[test]
    fn a_lost_input_is_tried_again() {
        let mut app = App::for_tests();
        app.song = Song::empty();
        let t = app.song.add_track(TrackKind::Audio, 0);
        app.song.tracks[t].arm = true;
        app.engine.stand_in_input = Some((Err("no device".into()), 0));
        let tick = |app: &mut App, now: f64| {
            app.ui_now = now;
            app.audio_input_tick();
            app.engine.stand_in_input.as_ref().unwrap().1
        };
        assert_eq!(tick(&mut app, 100.0), 1);
        assert!(app.status.contains("no device"), "{}", app.status);
        app.status.clear();
        assert_eq!((tick(&mut app, 100.1), tick(&mut app, 102.9)), (1, 1), "not every frame");
        assert_eq!((tick(&mut app, 103.1), tick(&mut app, 104.0), tick(&mut app, 106.2)), (2, 2, 3));
        assert!(app.status.is_empty(), "said once: {}", app.status);
        // plugged in again
        app.engine.stand_in_input = Some((Ok(()), 0));
        assert_eq!(tick(&mut app, 109.3), 1);
        assert!(app.status.contains("Listening to") && !app.input_failed, "{}", app.status);
    }

    /// A frozen session clip plays its render from the render's start, with nothing the render
    /// went through done again (#1051), and its Send envelope goes on (#1049); a piece bounced
    /// under a tempo lane plays at the tempo of its place (#1156); Paste Bounced Audio takes the
    /// copied piece, not the clip it was cut from (#1162).
    #[test]
    fn rendered_clips_play_what_was_heard() {
        let dir = crate::test_dir::TestDir::new("freeze-1051");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        app.song = Song::empty();
        app.song.tempo = 120.0;
        let t = app.song.add_track(TrackKind::Audio, 0);
        let sr = app.engine.lock().sr as usize;
        let mut c = Clip::midi("steps", [0, 0, 0], 8.0);
        // (a step a beat, at 120 BPM)
        c.audio = Some(AudioRef { path: "steps.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(sr as f32, vec![(0..sr * 4).map(|i| 0.1 * (1 + i / (sr / 2)) as f32).collect()]))) });
        c.looping = true;
        (c.start_marker, c.loop_start, c.end_marker, c.gain_db) = (2.0, 2.0, 6.0, 0.0);
        let flat = |target, value| AutoLane { target, points: vec![AutoPoint { beat: 0.0, value, curve: 0.0 }], unlinked: 0.0 };
        c.envelopes = vec![flat(AutoTarget::Volume, 0.5), flat(AutoTarget::Send(0), 0.7)];
        app.song.tracks[t].slots[0] = Some(c.clone());
        app.song.fix();
        app.changed();
        app.finish_edit();
        app.freeze_track(t, true);
        let f = app.song.tracks[t].slots[0].clone().unwrap_or_else(|| panic!("{}", app.status));
        assert_eq!((f.start_marker, f.loop_start, f.end_marker, f.length, f.warp), (0.0, 0.0, 0.0, 6.0, false));
        assert_eq!(f.envelopes.iter().map(|l| l.target).collect::<Vec<_>>(), [AutoTarget::Send(0)]);
        app.undo();
        // the arrangement: the tempo halves at beat 16, where the piece is
        let mut one = c.clone();
        (one.looping, one.start_marker, one.loop_start, one.end_marker) = (false, 0.0, 0.0, 0.0);
        one.envelopes.clear();
        app.song.master.auto.push(crate::model::tempo_lane(&[(0.0, 120.0, 0.0), (16.0, 120.0, 0.0), (16.0, 60.0, 0.0)]));
        one.warp = true;
        one.warp_bpm = 120.0;
        let piece = ArrClip { start: 16.0, len: 2.0, offset: 4.0, ..ArrClip::new(16.0, 2.0, one) };
        let b = app.bounce_piece(t, &piece).unwrap();
        let level = |c: &Clip, secs: f64| c.audio.as_ref().unwrap().data.as_ref().unwrap().ch()[0][(secs * sr as f64) as usize].abs();
        // (at 60 BPM each beat lasts a second: 1.5 s in is the piece's second beat, the clip's sixth)
        assert!(level(&b, 1.5) > level(&b, 0.5) * 1.1 && level(&b, 1.9) > 0.01, "{} {} {}", level(&b, 0.5), level(&b, 1.5), level(&b, 1.9));
        assert!(level(&b, 2.3) < 0.01, "and it ends with its second beat");
        app.view = View::Arrange;
        app.song.tracks[t].arrangement = vec![piece.clone()];
        app.changed();
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.copy(false);
        app.set_position(32.0);
        app.paste_bounced_audio();
        let p = app.song.tracks[t].arrangement.iter().find(|a| (a.start - 32.0).abs() < 1e-6).unwrap_or_else(|| panic!("{}", app.status)).clone();
        assert!((level(&p.clip, 0.5) - level(&b, 0.5)).abs() < 1e-3, "the piece's first beat, not the clip's");
        assert!(matches!(app.clipboard, Some(Clipboard::Arr(ref a)) if a.offset == 4.0), "the copied clip stays on the clipboard");
    }

    /// A tall note editor scrolled far down never shows space under its lowest note: the top
    /// pitch goes no lower than the rows that fit (it showed an empty black band under C-2).
    #[test]
    fn a_tall_note_editor_has_no_empty_band_under_its_lowest_note() {
        use crate::testui::Harness;
        let mut app = App::for_tests();
        app.view = View::Session;
        let t = midi_with_clip(&mut app);
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.sel.set_editor(Some(ClipSel::Slot(t, 0)));
        app.show_detail = true;
        app.detail = DetailMode::Clip;
        app.prefs.detail_h = 700.0;
        app.pr_fold = 0;
        app.finish_edit();
        let mut h = Harness::new(1600.0, 1000.0);
        crate::craftui::install(&h.ctx);
        let mut frame = eframe::Frame::_new_kittest();
        for k in 0..4 {
            if k == 2 {
                app.pr_top = 8.0;
            }
            crate::craftui::root_input(&h.ctx);
            let mut view = |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame);
            h.frame(vec![], &mut view);
        }
        let (grid, _, max_top) = app.pr_view.expect("the note editor was drawn");
        let rows = grid.height() / app.pr_eff_h;
        assert!(rows > 9.0, "a tall editor: {rows} rows");
        assert!(app.pr_top >= (rows - 1.0).floor().min(max_top), "the lowest note at the bottom edge: top pitch {} with {rows} rows", app.pr_top);
    }

    /// The control bar's numbers drag: a press on the tempo field and a drag upwards (the pointer
    /// moving, and the raw mouse movement a real mouse also sends) raises the tempo.
    #[test]
    fn the_control_bar_tempo_drags() {
        use crate::testui::Harness;
        let mut app = App::for_tests();
        app.view = View::Session;
        let mut h = Harness::new(1600.0, 1000.0);
        crate::craftui::install(&h.ctx);
        let mut frame = eframe::Frame::_new_kittest();
        let before = app.song.tempo;
        let mut run = |app: &mut App, h: &mut Harness, events: Vec<egui::Event>| {
            crate::craftui::root_input(&h.ctx);
            let mut view = |ui: &mut egui::Ui| eframe::App::ui(app, ui, &mut frame);
            h.frame(events, &mut view);
        };
        run(&mut app, &mut h, vec![]);
        run(&mut app, &mut h, vec![]);
        // (the tempo's whole-number part: its two decimals drag on their own)
        let r = h.rect_of(egui::Id::new("cb_tempo").with("int")).expect("the tempo field");
        let at = r.center();
        let button = crate::testui::button;
        run(&mut app, &mut h, vec![egui::Event::PointerMoved(at)]);
        run(&mut app, &mut h, vec![button(at, true)]);
        for k in 1..=10 {
            run(&mut app, &mut h, vec![egui::Event::PointerMoved(at - egui::vec2(0.0, k as f32 * 3.0)), egui::Event::MouseMoved(egui::vec2(0.0, -3.0))]);
        }
        run(&mut app, &mut h, vec![button(at - egui::vec2(0.0, 30.0), false)]);
        run(&mut app, &mut h, vec![]);
        assert!(app.song.tempo > before, "dragged up: {before} -> {}", app.song.tempo);
        // a drag whose raw mouse movement stops after its first move goes on with the pointer's
        // own movement (it counted nothing more: the numbers stopped dragging)
        let before = app.song.tempo;
        run(&mut app, &mut h, vec![egui::Event::PointerMoved(at)]);
        run(&mut app, &mut h, vec![button(at, true)]);
        // (raw movement for the first moves - past the few points a press must move to count as
        // a drag - then none)
        for k in 1..=4 {
            run(&mut app, &mut h, vec![egui::Event::PointerMoved(at - egui::vec2(0.0, k as f32 * 3.0)), egui::Event::MouseMoved(egui::vec2(0.0, -3.0))]);
        }
        let after_raw = app.song.tempo;
        assert!(after_raw > before, "the drag started with raw movement: {before} -> {after_raw}");
        for k in 5..=15 {
            run(&mut app, &mut h, vec![egui::Event::PointerMoved(at - egui::vec2(0.0, k as f32 * 3.0))]);
        }
        run(&mut app, &mut h, vec![button(at - egui::vec2(0.0, 45.0), false)]);
        run(&mut app, &mut h, vec![]);
        assert!(app.song.tempo > after_raw + 4.0, "kept going without raw movement: {before} -> {after_raw} -> {}", app.song.tempo);
    }

    /// The browser's search field is CraftLibs' (`TextField::search`): Ctrl+F's action puts the
    /// keys there, and what is typed fills the search without setting off AbleCraft's letter
    /// shortcuts (M switches the computer keyboard, I the Info View).
    #[test]
    fn the_craft_search_field_takes_typing_not_shortcuts() {
        use crate::testui::Harness;
        let mut app = App::for_tests();
        app.view = View::Session;
        let mut h = Harness::new(1600.0, 1000.0);
        crate::craftui::install(&h.ctx);
        let mut frame = eframe::Frame::_new_kittest();
        let (keys_before, info_before) = (app.keys_on, app.info_on());
        let key = |k: egui::Key, pressed: bool| egui::Event::Key { key: k, physical_key: Some(k), pressed, repeat: false, modifiers: Default::default() };
        let mut frames: Vec<Vec<egui::Event>> = vec![vec![], vec![]];
        frames.push(vec![]);
        frames.push(vec![]);
        for (k, c) in [(egui::Key::M, "m"), (egui::Key::I, "i")] {
            frames.push(vec![key(k, true), egui::Event::Text(c.into())]);
            frames.push(vec![key(k, false)]);
        }
        frames.push(vec![]);
        for (n, events) in frames.into_iter().enumerate() {
            if n == 2 {
                app.focus_search(&h.ctx);
            }
            crate::craftui::root_input(&h.ctx);
            let mut view = |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame);
            h.frame(events, &mut view);
        }
        assert_eq!(app.browser_filter, "mi", "the typing went into the search");
        assert_eq!((app.keys_on, app.info_on()), (keys_before, info_before), "no letter shortcut fired");
    }

    /// Save as Default Set keeps each hosted plug-in's patch as it is now, taken from its
    /// running instance, so File > New brings it back as it was (#148).
    #[test]
    fn the_default_set_keeps_the_plugins_patch() {
        use crate::plugins::stand_in;
        stand_in::register();
        let td = crate::test_dir::TestDir::new("default-set");
        let mut app = App::for_tests();
        let mut d = app.song.device("stereo_utility").unwrap();
        d.kind = stand_in::ID.into();
        let uid = d.uid;
        app.song.tracks[0].devices.push(d);
        app.finish_edit();
        app.sync_engine_now();
        let now = app.engine.lock().hosted_state(uid).expect("the stand-in runs");
        let p = td.join("Default.ablecraft");
        app.save_default_set_to(&p);
        let saved: Song = serde_json::from_str(&std::fs::read_to_string(&p).expect("the default Set")).unwrap();
        let state = saved.all_tracks().flat_map(|t| t.devices.iter()).find(|d| d.uid == uid).and_then(|d| d.state.clone());
        assert_eq!(state, Some(now), "the patch as it is now");
    }

    /// Turning the audio engine off and quitting both end every note sent to outside gear: All
    /// Notes Off goes to every port (#438).
    #[test]
    fn engine_off_and_quit_end_notes_sent_out() {
        for quit in [false, true] {
            let mut app = App::for_tests();
            let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
            app.engine.lock().midi_out = Some(tx);
            if quit {
                eframe::App::on_exit(&mut app, None);
            } else {
                app.audio_on = true;
                app.toggle_audio_engine();
                assert!(!app.audio_on);
            }
            assert!(rx.try_iter().any(|(p, _)| p == usize::MAX), "every port told, quit: {quit}");
        }
    }

    /// Duplicate, Copy to Arrangement and a recorded note's new clip never leave two clips
    /// playing over each other on one lane (#538).
    #[test]
    fn new_clips_take_their_place_on_the_lane() {
        let overlaps = |clips: &[ArrClip]| {
            let mut v: Vec<(f64, f64)> = clips.iter().map(|a| (a.start, a.start + a.len)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v.windows(2).any(|w| w[1].0 < w[0].1 - 1e-9)
        };
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let bar = app.song.bar_len();
        let clip = |name: &str| Clip::midi(name, [0, 0, 0], bar);
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, bar, clip("a")), ArrClip::new(bar, bar, clip("b"))];
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.duplicate_selected();
        assert!(!overlaps(&app.song.tracks[t].arrangement), "Duplicate");
        app.song.tracks[t].slots = vec![Some(Clip::midi("s", [0, 0, 0], bar * 2.0))];
        app.rv.beat = 0.0;
        app.clip_to_arrangement(t, 0);
        assert!(!overlaps(&app.song.tracks[t].arrangement), "Copy to Arrangement");
        // a note recorded just before a clip: the new Recording clip stops where that one starts
        let mut lane = vec![ArrClip::new(bar * 2.0, bar, clip("c"))];
        super::record_into(&mut lane, [0, 0, 0], &app.song.bar_lines(), bar * 1.5, 60, 0.5, 100);
        assert!(!overlaps(&lane), "a recorded note's clip: {:?}", lane.iter().map(|a| (a.start, a.len)).collect::<Vec<_>>());
    }

    /// Move Left / Right keep the chain's order and refuse a move off its ends (#541).
    #[test]
    fn device_moves_keep_the_chain_in_order() {
        let mut s = Song::empty();
        let arp = s.device("midi_arp").unwrap();
        let synth = s.device("subtractive_synth").unwrap();
        let rev = s.device("room_reverb").unwrap();
        let chorus = s.device("chorus").unwrap();
        let devs = vec![arp, synth, rev, chorus];
        assert!(crate::detail::can_move(&devs, 2, -1).is_err(), "the reverb can't go before the synth");
        assert!(crate::detail::can_move(&devs, 1, -1).is_err(), "the synth can't go before the arpeggiator");
        assert!(crate::detail::can_move(&devs, 0, -1).is_err(), "nothing left of the first");
        assert!(crate::detail::can_move(&devs, 3, 1).is_err(), "nothing right of the last");
        assert_eq!(crate::detail::can_move(&devs, 2, 1), Ok(3), "two effects swap");
        assert_eq!(crate::detail::can_move(&devs, 3, -1), Ok(2));
    }

    /// Ctrl+click picks on two tracks name the same clips after a track is moved above them and
    /// after a track is put in before them (#786).
    #[test]
    fn the_ctrl_click_picks_follow_a_track_move_and_insert() {
        let mut app = App::for_tests();
        app.song.tracks.clear();
        for k in 0..4 {
            let t = app.song.add_track(TrackKind::Midi, k);
            app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 4.0, Clip::midi(&format!("clip {k}"), [0, 0, 0], 4.0)));
        }
        app.song.fix();
        app.finish_edit();
        let ids = |app: &App| -> Vec<u64> { app.sel.multi().iter().map(|&(t, k)| app.song.tracks[t].arrangement[k].clip.id).collect() };
        app.sel.set_multi(vec![(1, 0), (3, 0)]);
        let picked = ids(&app);
        app.move_track(3, 1);
        assert_eq!(ids(&app), picked, "after the move: {:?}", app.sel.multi());
        app.sel.set_track(TrackRef::Track(0));
        app.insert_track(TrackKind::Audio);
        assert_eq!(ids(&app), picked, "after the insert: {:?}", app.sel.multi());
    }

    /// Deleting an earlier take lane while a pass records into a later one: the pass's notes
    /// keep going into its own take - they went into an older take, or a new lane split the take
    /// (#785).
    #[test]
    fn deleting_an_earlier_take_lane_keeps_the_pass_in_its_take() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let uid = app.song.tracks[t].uid;
        app.song.tracks[t].show_takes = true;
        app.song.tracks[t].new_take_lane();
        app.song.tracks[t].new_take_lane();
        // the pass begins: its first note makes take lane 2
        app.record_note(&[uid], 60, 0.0, 0.0, 0.5, 100);
        assert_eq!(app.song.tracks[t].takes.len(), 3);
        let pass_name = app.song.tracks[t].takes[2].name.clone();
        app.delete_take_lane(t, 0);
        app.record_note(&[uid], 62, 1.0, 1.0, 0.5, 100);
        let takes = &app.song.tracks[t].takes;
        assert_eq!(takes.len(), 2, "no new lane: {:?}", takes.iter().map(|l| l.name.clone()).collect::<Vec<_>>());
        let notes = |k: usize| takes[k].clips.iter().map(|c| c.clip.notes.len()).sum::<usize>();
        assert_eq!(takes[1].name, pass_name);
        assert_eq!((notes(0), notes(1)), (0, 2), "both notes in the pass's take");
    }

    /// A note recorded into a playing clip that loops from beat 2 lands where the clip is
    /// playing, its loop counted (#544).
    #[test]
    fn a_recorded_note_lands_where_the_clip_plays() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut c = Clip::midi("loop", [0, 0, 0], 4.0);
        c.looping = true;
        c.loop_start = 2.0;
        app.song.tracks[t].slots = vec![Some(c)];
        let uid = app.song.tracks[t].uid;
        app.rv.tracks.insert(uid, TrackView { playing: Some(crate::engine::PlayState { slot: 0, origin: 0.0, started_at: 0.0, clip: 0 }), ..Default::default() });
        // 5 beats in: the clip played 0-4, then 2-3 - it is at beat 3
        app.record_note(&[uid], 60, 5.0, 5.0, 0.25, 100);
        let notes = &app.song.tracks[t].slots[0].as_ref().unwrap().notes;
        assert_eq!(notes.len(), 1);
        assert!((notes[0].start - 3.0).abs() < 1e-9, "at beat 3: {}", notes[0].start);
    }

    /// Takes on two tracks of one name, made in one millisecond, go to two files (#543).
    #[test]
    fn takes_of_two_tracks_of_one_name_keep_their_own_files() {
        let dir = crate::test_dir::TestDir::new("takes");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        let a = app.song.add_track(TrackKind::Audio, 0);
        let b = app.song.add_track(TrackKind::Audio, 1);
        app.song.tracks[a].name = "Vox".into();
        app.song.tracks[b].name = "Vox".into();
        let data = vec![0.1f32; 4_096];
        let ca = app.take_to_clip(a, 0.0, &data, 48_000.0).expect("a take");
        let cb = app.take_to_clip(b, 0.0, &data, 48_000.0).expect("a take");
        let (pa, pb) = (ca.audio.unwrap().path, cb.audio.unwrap().path);
        assert_ne!(pa, pb);
        // (named with the track: the same millisecond can't give one name)
        let (ua, ub) = (app.song.tracks[a].uid, app.song.tracks[b].uid);
        assert!(pa.contains(&format!(" {ua} ")) && pb.contains(&format!(" {ub} ")), "{pa} {pb}");
    }

    /// A library clip dropped on a filled slot leaves that clip alone and goes into the next
    /// empty slot; dropped on a row of the new-track space it lands in that row. It wrote over a
    /// recorded clip, and the row was ignored (#722).
    #[test]
    fn a_dropped_clip_keeps_a_filled_slot_and_the_row() {
        let mut app = App::for_tests();
        while app.song.scenes.len() < 4 {
            app.insert_scene();
        }
        let mut lib = Clip::midi("Library Riff", [0, 0, 0], 4.0);
        lib.notes.push(crate::model::Note { pitch: 72, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.lib_clips.push(("riff.mid".into(), "Library Riff".into(), lib));
        let k = app.lib_clips.len() - 1;
        let t = midi_with_clip(&mut app);
        let recorded = app.song.tracks[t].slots[0].as_ref().unwrap().id;
        app.add_item(&BrowserItem::Clip(k), DropTarget::Slot(t, 0));
        assert_eq!(app.song.tracks[t].slots[0].as_ref().map(|c| c.id), Some(recorded), "the recorded clip stays");
        assert_eq!(app.song.tracks[t].slots[1].as_ref().map(|c| c.name.as_str()), Some("Library Riff"), "the dropped one in the next slot");
        app.add_item(&BrowserItem::Clip(k), DropTarget::NewTrackRow(2));
        let nt = app.song.tracks.len() - 1;
        assert!(app.song.tracks[nt].slots[2].is_some() && app.song.tracks[nt].slots[0].is_none(), "on the new track, in the row it was dropped on");
    }

    /// An instrument replaced by another dropped on its track, or swapped out by hot-swap, takes
    /// its automation lanes with it: they were left aimed at a device that was gone, and saved
    /// (#721).
    #[test]
    fn a_replaced_device_takes_its_automation_with_it() {
        let lane = |dev: u64| crate::model::AutoLane { target: AutoTarget::Device { dev, param: 0 }, points: vec![crate::model::AutoPoint { beat: 0.0, value: 0.5, curve: 0.0 }], unlinked: 0.0 };
        let aimed_at = |app: &App, t: usize, dev: u64| app.song.tracks[t].auto.iter().any(|l| matches!(l.target, AutoTarget::Device { dev: d, .. } if d == dev));
        // replaced by an instrument dropped on the track
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        let old = app.song.device("drum_sampler").unwrap();
        let ou = old.uid;
        app.song.tracks[t].devices.push(old);
        app.song.tracks[t].auto.push(lane(ou));
        let synth = app.song.device("subtractive_synth").unwrap();
        app.place_device(synth, DropTarget::Track(TrackRef::Track(t)));
        assert!(!app.song.tracks[t].devices.iter().any(|d| d.uid == ou), "the old instrument is gone");
        assert!(!aimed_at(&app, t, ou), "and its lane with it");
        // swapped out by hot-swap
        let su = app.song.tracks[t].devices.iter().find(|d| d.kind == "subtractive_synth").unwrap().uid;
        app.song.tracks[t].auto.push(lane(su));
        app.hot_swap = Some(su);
        let other = app.song.device("subtractive_synth").unwrap();
        assert!(app.hot_swap_with(other), "swapped");
        assert!(!aimed_at(&app, t, su), "the swapped-out synth's lane is gone");
    }

    /// Collect All and Save keeps two different samples of one name and size apart: the second
    /// was pointed at the first's copy, and its track played the other sound (#680).
    #[test]
    fn collect_keeps_different_samples_of_one_name_and_size_apart() {
        let dir = crate::test_dir::TestDir::new("collect-680");
        let (pa, pb) = (dir.join("packA"), dir.join("packB"));
        std::fs::create_dir_all(&pa).unwrap();
        std::fs::create_dir_all(&pb).unwrap();
        let (ka, kb) = (pa.join("Kick.wav"), pb.join("Kick.wav"));
        std::fs::write(&ka, [1u8; 2048]).unwrap();
        std::fs::write(&kb, [2u8; 2048]).unwrap();
        let set_dir = dir.join("Set");
        std::fs::create_dir_all(&set_dir).unwrap();
        let mut app = App::for_tests();
        app.path = Some(set_dir.join("Song.ablecraft"));
        for k in [&ka, &kb] {
            let t = app.song.add_track(TrackKind::Audio, app.song.tracks.len());
            let mut c = Clip::midi("kick", [0, 0, 0], 1.0);
            c.notes.clear();
            c.audio = Some(AudioRef { path: k.to_string_lossy().into(), data: None });
            app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 1.0, c));
        }
        let n = app.song.tracks.len();
        app.collect_all_and_save();
        let paths: Vec<String> = app.song.tracks[n - 2..].iter().map(|t| t.arrangement[0].clip.audio.as_ref().unwrap().path.clone()).collect();
        assert_ne!(paths[0], paths[1], "two copies, not one");
        assert_eq!(std::fs::read(&paths[0]).unwrap(), vec![1u8; 2048], "pack A's kick");
        assert_eq!(std::fs::read(&paths[1]).unwrap(), vec![2u8; 2048], "pack B's kick");
    }

    /// Capture MIDI measures a note held across Play or Stop on one steady clock: one beat held
    /// is one beat long, not thousands of beats or the 0.05 least (#678).
    #[test]
    fn capture_measures_a_note_held_across_play_or_stop() {
        for (on, off) in [((Some(100.0), 5.0), (None, 5.5)), ((None, 2_500.0), (Some(4.0), 2_500.5))] {
            let mut app = App::for_tests();
            app.song.tempo = 120.0;
            let t = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
            app.sel.set_track(TrackRef::Track(t));
            app.capture_buf = vec![(on.0, 60, true, 100, on.1, 0), (off.0, 60, false, 0, off.1, 0)];
            app.capture_midi();
            let c = app.song.tracks[t].slots.iter().flatten().next().expect("a captured clip");
            assert_eq!(c.notes.len(), 1);
            assert!((c.notes[0].len - 1.0).abs() < 1e-9, "held one beat: {} beats", c.notes[0].len);
            assert!(c.length <= app.song.bar_len() + 1e-9, "a one-bar clip: {}", c.length);
        }
    }

    /// A key held as MIDI Map mode goes on ends there: the mode takes the key's note-off, and
    /// the note sounded until the mode was off and the key played again (#677).
    #[test]
    fn midi_map_mode_lets_go_of_held_notes() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        app.song.tracks[t].monitor = 0;
        let uid = app.song.tracks[t].uid;
        app.live_key((5, 0, 60), true, 100, &[]);
        app.engine.lock().live.clear();
        let ctx = egui::Context::default();
        app.run_command(&ctx, "options.midi_map");
        assert!(app.midi_map_mode);
        let offs: Vec<(u64, bool, u8)> = app.engine.lock().live.iter().map(|e| (e.track, e.on, e.pitch)).collect();
        assert_eq!(offs, vec![(uid, false, 60)], "the held note's note-off went to the track");
    }

    /// Two notes of one pitch held at once on two channels (an MPE controller) record as two
    /// notes, each with its own start and length: kept by pitch they were one (#676).
    #[test]
    fn two_held_notes_of_one_pitch_record_as_two() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        app.song.tracks[t].arm = true;
        app.song.tracks[t].monitor = 1;
        app.sel.set_track(TrackRef::Track(t));
        app.record = true;
        let at = |app: &mut App, beat: f64| {
            let mut rt = app.engine.lock();
            rt.playing = true;
            rt.clock = beat;
            rt.beat = beat;
        };
        at(&mut app, 4.0);
        app.live_key((5, 1, 60), true, 100, &[]);
        at(&mut app, 5.0);
        app.live_key((5, 2, 60), true, 90, &[]);
        at(&mut app, 6.0);
        app.live_key((5, 1, 60), false, 0, &[]);
        at(&mut app, 8.0);
        app.live_key((5, 2, 60), false, 0, &[]);
        let mut notes: Vec<(f64, f64)> = app.song.tracks[t].arrangement.iter().flat_map(|a| a.clip.notes.iter().map(move |n| (a.start + n.start, n.len))).collect();
        notes.sort_by(|x, y| x.0.total_cmp(&y.0));
        assert_eq!(notes, vec![(4.0, 2.0), (5.0, 3.0)], "each held note recorded with its own start and length");
    }

    /// Bounce to New Track of the right piece of a split MIDI clip renders that piece - here
    /// silent, its one note being in the left piece - not the clip from its start (#783).
    #[test]
    fn bouncing_a_split_piece_renders_that_piece() {
        let td = crate::test_dir::TestDir::new("bounce-piece");
        let mut app = App::for_tests();
        app.path = Some(td.join("Set.als.json"));
        let t = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        let synth = app.song.device("subtractive_synth").unwrap();
        app.song.tracks[t].devices.push(synth);
        let mut c = Clip::midi("chord", [0, 0, 0], 16.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 1.0, vel: 120, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 16.0, c));
        crate::model::split_clips_at(&mut app.song.tracks[t].arrangement, 8.0);
        assert_eq!(app.song.tracks[t].arrangement.len(), 2);
        let loudness = |app: &App, ti: usize, k: usize| {
            let a = &app.song.tracks[ti].arrangement[k];
            let data = a.clip.audio.as_ref().and_then(|r| r.data.clone()).expect("bounced audio");
            data.ch().iter().flat_map(|ch| ch.iter()).fold(0.0f32, |m, v| m.max(v.abs()))
        };
        app.view = View::Arrange;
        for (k, loud) in [(0, true), (1, false)] {
            app.sel.set_clip(Some(ClipSel::Arr(t, k)));
            app.bounce_to_new_track();
            let nt = t + 1;
            assert_eq!(app.song.tracks[nt].arrangement.len(), 1, "a bounce track");
            let b = &app.song.tracks[nt].arrangement[0];
            assert_eq!(b.start, if k == 0 { 0.0 } else { 8.0 });
            assert_eq!((b.offset, b.clip.start_marker, b.clip.loop_start), (0.0, 0.0, 0.0));
            let peak = loudness(&app, nt, 0);
            assert_eq!(peak > 0.01, loud, "piece {k}: peak {peak}");
            app.song.tracks.remove(nt);
        }
    }

    /// With Record on, a note played reaches an unarmed track whose Monitor is In (it hears
    /// the keyboard) but is recorded only into the armed track (#782).
    #[test]
    fn an_unarmed_monitor_in_track_hears_but_does_not_record() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        let b = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        app.song.tracks[a].arm = true;
        app.song.tracks[a].monitor = 1;
        app.song.tracks[b].arm = false;
        app.song.tracks[b].monitor = 0;
        let b_uid = app.song.tracks[b].uid;
        app.sel.set_track(TrackRef::Track(a));
        app.record = true;
        let at = |app: &mut App, beat: f64| {
            let mut rt = app.engine.lock();
            rt.playing = true;
            rt.clock = beat;
            rt.beat = beat;
        };
        at(&mut app, 4.0);
        app.live_key((5, 0, 60), true, 100, &[]);
        assert!(app.engine.lock().live.iter().any(|e| e.track == b_uid && e.on), "the Monitor In track hears the note");
        at(&mut app, 5.0);
        app.live_key((5, 0, 60), false, 0, &[]);
        let count = |app: &App, t: usize| app.song.tracks[t].arrangement.iter().map(|c| c.clip.notes.len()).sum::<usize>();
        assert_eq!(count(&app, a), 1, "the armed track records the note");
        assert!(app.song.tracks[b].arrangement.is_empty(), "the unarmed track got {} recorded notes", count(&app, b));
    }

    /// Stop All Clips (and a mapped Stop All) finishes a slot that is recording: its input went
    /// on recording into the slot until the transport stopped (#675).
    #[test]
    fn stop_all_finishes_a_slot_recording() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Audio, app.song.tracks.len());
        let uid = app.song.tracks[a].uid;
        for stop in [0, 1] {
            app.engine.lock().slot_rec.insert(uid, 0);
            if stop == 0 {
                app.stop_all_clips();
            } else {
                app.run_mapping(MapTarget::StopAll);
            }
            assert!(!app.engine.lock().slot_rec.contains_key(&uid), "case {stop}: the slot stopped recording");
        }
    }

    /// A copied track pasted with another group's header picked goes after that group's
    /// members, beside the group - not between its header and its members, still in its old
    /// group (#674).
    #[test]
    fn a_pasted_track_lands_beside_a_picked_group() {
        let mut app = App::for_tests();
        app.song.tracks.clear();
        let mk = |app: &mut App, group: bool, parent: Option<u64>| {
            let i = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
            app.song.tracks[i].is_group = group;
            app.song.tracks[i].group = parent;
            (i, app.song.tracks[i].uid)
        };
        let (_, g1) = mk(&mut app, true, None);
        let (a, _) = mk(&mut app, false, Some(g1));
        let (g2i, g2) = mk(&mut app, true, None);
        let (b, _) = mk(&mut app, false, Some(g2));
        app.song.fix();
        app.clipboard = Some(Clipboard::Track(app.song.tracks[a].clone()));
        app.sel.set_track(TrackRef::Track(g2i));
        app.paste();
        let at = match app.sel.track() {
            TrackRef::Track(i) => i,
            r => panic!("the pasted track is picked: {r:?}"),
        };
        assert_eq!(at, b + 1, "after the group's member, not between its header and it");
        assert_eq!(app.song.tracks[at].group, None, "beside the group, not in the copied track's old group");
        assert_eq!(app.song.tracks[b].group, Some(g2), "the member stays in its group");
    }

    /// Something dropped into the empty space for a new track - a sample, an instrument, a
    /// session clip - makes a new track at the Set's top level, though the last tracks are in a
    /// group: it went into that group (#673).
    #[test]
    fn a_new_track_from_the_empty_space_is_in_no_group() {
        let dir = crate::test_dir::TestDir::new("drop-673");
        let wav = dir.join("hit.wav");
        crate::engine::write_render(&vec![0.2f32; 9_600], &wav.to_string_lossy(), 48_000).unwrap();
        let mut app = App::for_tests();
        // the last tracks are a group and its member
        let g = app.song.add_track(TrackKind::Audio, app.song.tracks.len());
        app.song.tracks[g].is_group = true;
        let gu = app.song.tracks[g].uid;
        let m = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        app.song.tracks[m].group = Some(gu);
        app.song.fix();
        let check = |app: &App, what: &str| {
            let t = app.song.tracks.last().unwrap();
            assert_eq!(t.group, None, "{what}: the new track is in no group");
        };
        let n = app.song.tracks.len();
        app.add_item(&BrowserItem::Sample(wav), DropTarget::NewTrack);
        assert_eq!(app.song.tracks.len(), n + 1, "a sample made a track");
        check(&app, "a sample");
        app.add_item(&BrowserItem::Instrument(0), DropTarget::NewTrackAt(0.0));
        check(&app, "an instrument");
        midi_with_clip(&mut app);
        app.sel.set_track(TrackRef::Track(m));
        app.move_session_clip(ClipDrag { ti: app.song.tracks.len() - 1, s: 0 }, DropTarget::NewTrackRow(0), true);
        check(&app, "a session clip");
    }

    /// A sample dropped (or double-clicked) onto a frozen or a group track doesn't go in, and
    /// Copy to Arrangement and Duplicate leave a frozen track alone: Unfreeze put its old clips
    /// back and the new one was lost; a group never drew it (#669).
    #[test]
    fn frozen_and_group_tracks_take_no_new_clips() {
        let dir = crate::test_dir::TestDir::new("drop-669");
        let wav = dir.join("hit.wav");
        crate::engine::write_render(&vec![0.2f32; 9_600], &wav.to_string_lossy(), 48_000).unwrap();
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Audio, app.song.tracks.len());
        app.song.tracks[a].frozen = Some(Box::new(app.song.tracks[a].clone()));
        app.add_item(&BrowserItem::Sample(wav.clone()), DropTarget::Slot(a, 0));
        assert!(app.song.tracks[a].slots[0].is_none(), "nothing dropped onto the frozen track");
        app.add_item(&BrowserItem::Sample(wav.clone()), DropTarget::ArrLane(a, 0.0));
        assert!(app.song.tracks[a].arrangement.is_empty(), "nor into its Arrangement lane");
        // a clip already in a frozen track's slot isn't copied to its Arrangement or duplicated
        let m = midi_with_clip(&mut app);
        app.song.tracks[m].frozen = Some(Box::new(app.song.tracks[m].clone()));
        app.clip_to_arrangement(m, 0);
        assert!(app.song.tracks[m].arrangement.is_empty(), "not copied to the frozen track's Arrangement");
        app.sel.set_clip(Some(ClipSel::Slot(m, 0)));
        app.duplicate_selected();
        assert!(app.song.tracks[m].slots.iter().flatten().count() == 1, "not duplicated on the frozen track");
        // a group track holds no clips
        let g = app.song.add_track(TrackKind::Audio, app.song.tracks.len());
        app.song.tracks[g].is_group = true;
        app.add_item(&BrowserItem::Sample(wav.clone()), DropTarget::Slot(g, 0));
        assert!(app.song.tracks[g].slots.iter().all(Option::is_none), "nothing dropped onto the group");
        // sent to the device chain with a frozen or a group track selected: on a new track,
        // the selected one left exactly as it was (#936)
        app.lib_clips = vec![("Lib".into(), "Test".into(), Clip::midi("Lib", [10, 20, 30], 2.0))];
        let fm = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        app.song.tracks[fm].frozen = Some(Box::new(app.song.tracks[fm].clone()));
        for (t, item) in [(a, BrowserItem::Sample(wav.clone())), (g, BrowserItem::Sample(wav.clone())), (fm, BrowserItem::Clip(0))] {
            let uid = app.song.tracks[t].uid;
            let before = |app: &App| app.song.tracks.iter().find(|x| x.uid == uid).map(|x| serde_json::to_string(&(&x.slots, &x.arrangement)).unwrap());
            let was = before(&app);
            let n = app.song.tracks.len();
            app.sel.set_track(TrackRef::Track(t));
            app.add_item(&item, DropTarget::Chain);
            assert_eq!(before(&app), was, "the selected track ({t}) is left as it was");
            assert_eq!(app.song.tracks.len(), n + 1, "the clip went on a new track");
        }
    }

    /// While the first plug-in scan runs, a hosted plug-in isn't asked of the hosts (they hold
    /// their registry locked for the whole scan, and the window waited on it): it is pending, and
    /// the Set is handed to the engine again when the scan ends, which makes it (#708).
    #[test]
    fn plugins_wait_for_the_first_scan_without_waiting_on_it() {
        let id = "vst3:0123456789ABCDEF0123456789ABCDEF";
        crate::plugins::SCAN_RUNNING_HERE.with(|r| r.set(true));
        assert_eq!(crate::plugins::create(id).err().as_deref(), Some(crate::plugins::WAITING_FOR_SCAN), "pending, not asked of the hosts");
        assert!(crate::plugins::info(id).is_none());
        let mut app = App::for_tests();
        app.plugin_scan_frame();
        let before = app.engine.syncs();
        app.plugin_scan_frame();
        assert_eq!(app.engine.syncs(), before, "nothing handed over while it runs");
        crate::plugins::SCAN_RUNNING_HERE.with(|r| r.set(false));
        app.plugin_scan_frame();
        assert_eq!(app.engine.syncs(), before + 1, "the Set handed over again when the scan ends");
    }

    /// A pad grid's and a control surface's lights never wait on a full MIDI-out queue (a port
    /// stuck): they waited with the engine locked, hanging the window and the sound; the ones
    /// that didn't go out are sent again later (#647).
    #[test]
    fn surface_lights_never_wait_on_a_full_queue() {
        use std::time::{Duration, Instant};
        let mut app = App::for_tests();
        for _ in 0..2 {
            let k = app.song.tracks.len();
            app.song.add_track(TrackKind::Midi, k);
        }
        app.midi_out_ports = vec!["Pads".into()];
        app.prefs.grid_in = vec!["Pads".into()];
        app.prefs.surface_in = vec!["Pads".into()];
        // a queue of one, already full, that nobody reads - until the watchdog empties it
        let (tx, rx) = std::sync::mpsc::sync_channel::<crate::midi_out::OutMsg>(1);
        tx.send((0, [0x90, 0, 0])).unwrap();
        // (the lights' own queue - #720)
        app.lights_tx = Some(tx);
        let watchdog = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            while rx.recv_timeout(Duration::from_millis(200)).is_ok() {}
        });
        let t = Instant::now();
        app.grid_feedback();
        app.surface_feedback();
        let took = t.elapsed();
        assert!(took < Duration::from_secs(2), "the lights waited on the full queue: {took:?}");
        // what didn't go out waits to go on a later frame
        assert!(!app.light_backlog.is_empty(), "the lights that didn't go out wait to go again");
        let _ = watchdog.join();
    }

    /// Lights queued while the pad grid's port was the first output never go out on whatever
    /// port is first after the list changes, nor anywhere once the grid has no port: they named
    /// their port by its number in the old list (#857).
    #[test]
    fn queued_lights_never_reach_a_port_that_is_no_longer_theirs() {
        let mut app = App::for_tests();
        for _ in 0..2 {
            let n = app.song.tracks.len();
            let k = app.song.add_track(TrackKind::Midi, n);
            app.song.tracks[k].slots[0] = Some(Clip::midi("c", [0, 0, 0], 4.0));
        }
        app.midi_out_ports = vec!["Pads".into(), "Fader Box".into()];
        app.prefs.grid_in = vec!["Pads".into()];
        // a full queue of one: the grid's lights wait in the backlog
        let (tx, _rx) = std::sync::mpsc::sync_channel::<crate::midi_out::OutMsg>(1);
        tx.send((1, [0xB0, 0, 0])).unwrap();
        app.lights_tx = Some(tx);
        app.grid_feedback();
        assert!(!app.light_backlog.is_empty(), "lights wait");
        // the list reordered: the grid's port is now the second
        app.midi_out_ports = vec!["Fader Box".into(), "Pads".into()];
        let (tx, rx) = std::sync::mpsc::sync_channel::<crate::midi_out::OutMsg>(1024);
        app.lights_tx = Some(tx);
        app.grid_feedback();
        let sent: Vec<(usize, [u8; 3])> = rx.try_iter().collect();
        assert!(!sent.is_empty(), "the grid's lights go out");
        assert!(sent.iter().all(|(p, _)| *p == 1), "only to the grid's port, now number 1: {sent:?}");
        // the grid given no port: what still waits goes nowhere
        let (tx, _rx2) = std::sync::mpsc::sync_channel::<crate::midi_out::OutMsg>(1);
        tx.send((0, [0xB0, 0, 0])).unwrap();
        app.lights_tx = Some(tx);
        app.song.tracks[0].slots[0] = None;
        app.grid_feedback();
        app.prefs.grid_in = vec![];
        let (tx, rx) = std::sync::mpsc::sync_channel::<crate::midi_out::OutMsg>(1024);
        app.lights_tx = Some(tx);
        app.grid_feedback();
        assert_eq!(rx.try_iter().count(), 0, "nothing goes out with the grid gone");
    }

    /// A light port that stalls a while and comes back: the lights that didn't go out go out
    /// once, on later frames, and then nothing more - #647's fix reset every light on a full
    /// queue, so each frame sent them all again and a slow port never settled; and lights never
    /// go through the notes' queue, which they crowded (#720).
    #[test]
    fn a_stalled_light_port_settles_and_leaves_the_notes_queue_alone() {
        let mut app = App::for_tests();
        for _ in 0..2 {
            let n = app.song.tracks.len();
            let k = app.song.add_track(TrackKind::Midi, n);
            app.song.tracks[k].slots[0] = Some(Clip::midi("c", [0, 0, 0], 4.0));
        }
        app.midi_out_ports = vec!["Pads".into()];
        app.prefs.grid_in = vec!["Pads".into()];
        app.prefs.surface_in = vec!["Pads".into()];
        let (ntx, nrx) = std::sync::mpsc::sync_channel::<crate::midi_out::OutMsg>(crate::midi_out::QUEUE);
        app.engine.lock().midi_out = Some(ntx);
        // a light queue of 8 that nobody reads for five frames, then is read every frame
        let (tx, rx) = std::sync::mpsc::sync_channel::<crate::midi_out::OutMsg>(8);
        app.lights_tx = Some(tx);
        for _ in 0..5 {
            app.grid_feedback();
            app.surface_feedback();
        }
        let mut per_frame = vec![];
        for _ in 0..60 {
            per_frame.push(rx.try_iter().count());
            app.grid_feedback();
            app.surface_feedback();
        }
        let total: usize = per_frame.iter().sum();
        assert!(total > 8, "the lights went out after the stall: {total}");
        assert!(per_frame[50..].iter().all(|&n| n == 0), "and then nothing more - it settled: {per_frame:?}");
        assert!(app.light_backlog.is_empty(), "nothing left waiting");
        assert_eq!(nrx.try_iter().count(), 0, "no light went through the notes' queue");
    }

    /// The output comes back at another rate mid-recording: the engine is built again, and what
    /// was recorded becomes clips - one in the arrangement where it began, one in its session
    /// slot - each as long as it was at the rate it was recorded at (#643).
    #[test]
    fn takes_survive_the_output_coming_back_at_another_rate() {
        let dir = crate::test_dir::TestDir::new("rate-takes");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        app.prefs.driver_comp_ms = 0.0;
        let a = app.song.add_track(TrackKind::Audio, 0);
        let b = app.song.add_track(TrackKind::Audio, 1);
        app.song.tracks[b].slots = vec![None; 4];
        let (ua, ub) = (app.song.tracks[a].uid, app.song.tracks[b].uid);
        app.engine.sync_song(&app.song);
        let old_sr = {
            let mut rt = app.engine.lock();
            rt.rebuild_at(44_100.0);
            rt.rec_latency = 0.0;
            // one second recorded on each track, at 44.1 kHz
            rt.takes.insert(ua, (4.0, crate::engine::Take::from_vec(vec![0.1; 2 * 44_100])));
            rt.takes.insert(ub, (0.0, crate::engine::Take::from_vec(vec![0.1; 2 * 44_100])));
            rt.slot_rec.insert(ub, 0);
            rt.rebuild_at(48_000.0);
            44_100.0
        };
        app.audio_input_tick();
        let second = app.song.tempo / 60.0;
        let arr = app.song.tracks[a].arrangement.iter().find(|c| c.clip.audio.is_some()).expect("the arrangement take is kept");
        assert!((arr.start - 4.0).abs() < 1e-9, "where it began: {}", arr.start);
        assert!((arr.len - second).abs() < 1e-3, "one second at {old_sr} Hz: {} beats, not {second}", arr.len);
        let slot = app.song.tracks[b].slots[0].as_ref().expect("the slot take is kept");
        assert!(slot.looping && (slot.length - second).abs() < 1e-3, "one second in its slot: {} beats", slot.length);
        assert!(app.engine.lock().old_rate_takes.is_empty(), "handed over once");
    }

    /// A clip of audio with no frames (a recording stopped at once) is drawn without a crash:
    /// its waveform has no peaks to read (#529).
    #[test]
    fn audio_with_no_frames_draws() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let empty = Arc::new(AudioData::new(48_000.0, vec![vec![], vec![]]));
        assert!(empty.peaks.is_empty());
        let mut c = Clip::midi("empty", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "empty.wav".into(), data: Some(empty) });
        app.song.tracks[t].slots = vec![Some(c)];
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        let ctx = egui::Context::default();
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| app.status_bar(ui)).drop_without_applying_deltas();
        }
    }

    /// The Output Channel chooser always answers: a MIDI port's channels, Ext. Out's pairs,
    /// Track In for another track or the group, nothing (greyed) for Main - and its pick is
    /// kept (Ext. Out's pair in `out_ch`).
    #[test]
    fn the_output_channel_chooser_follows_the_output_type() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Audio, 0);
        let b = app.song.add_track(TrackKind::Audio, 1);
        app.engine.channels = 8;
        let ch = |app: &App| app.out_channels(TrackRef::Track(a));
        assert_eq!(ch(&app), (vec![], String::new(), true), "Main: nothing to choose");
        app.song.tracks[a].output = crate::engine::EXT_OUT.into();
        assert_eq!(ch(&app).0, vec!["1/2", "3/4", "5/6", "7/8"]);
        assert!(crate::session::set_out_channel(&mut app.song.tracks[a], "5/6"));
        assert_eq!((app.song.tracks[a].out_ch, ch(&app).1.as_str()), (2, "5/6"));
        app.song.tracks[a].output = crate::model::track_tag(b, &app.song.tracks[b]);
        assert_eq!(ch(&app), (vec!["Track In".to_string()], "Track In".to_string(), false));
        let m = app.song.add_track(TrackKind::Midi, 0);
        app.song.tracks[m].devices.clear();
        app.midi_out_ports = vec!["Synth A".into()];
        app.song.tracks[m].output = "Synth A".into();
        let (items, cur, dim) = app.out_channels(TrackRef::Track(m));
        assert_eq!((items.len(), cur.as_str(), dim), (16, "Ch. 1", false));
        assert!(crate::session::set_out_channel(&mut app.song.tracks[m], "Ch. 10"));
        assert_eq!(app.song.tracks[m].out_ch, 9);
        assert!(!crate::session::set_out_channel(&mut app.song.tracks[m], "Track In"));
    }

    /// Every In/Out chooser has its own hover text and Info View entry.
    #[test]
    fn every_io_chooser_explains_itself() {
        for (id, title) in [("io_in", "Input Type"), ("arr_inch", "Input Channel"), ("io_out", "Output Type"), ("io_outch", "Output Channel"), ("arr_outch", "Output Channel"), ("io_mainout", "Main Output"), ("io_cue", "Cue Output")] {
            let (t, text) = crate::session::io_hint(id);
            assert_eq!(t, title, "{id}");
            assert!(text.len() > 60, "{id}: {text}");
        }
    }

    /// Convert to MIDI places each hit at its beat through the clip's warping, not along a
    /// straight line from its first frame to its last (#118).
    #[test]
    fn converted_hits_follow_the_clips_warping() {
        let sr = 48_000.0f32;
        let mut x = vec![0.0f32; 96_000];
        let mut rng = crate::dsp_common::Rng(1);
        for at in [0.25f32, 1.25] {
            let s = (at * sr) as usize;
            for i in 0..2_000 {
                x[s + i] = (rng.next() - 0.5) * 1.6 * (1.0 - i as f32 / 2_000.0);
            }
        }
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let mut c = Clip::midi("beat", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "beat.wav".into(), data: Some(Arc::new(AudioData::new(sr, vec![x]))) });
        c.warp = true;
        c.warp_bpm = 120.0;
        // the first two beats squeezed into half a second, the next two stretched over 1.5 s
        c.warp_markers = vec![[0.0, 0.0], [2.0, 0.5], [4.0, 2.0]];
        app.song.tracks[t].slots = vec![Some(c)];
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.convert_to_midi("drums");
        let starts: Vec<f64> = app.song.tracks.iter().filter_map(|tr| tr.slots.first().cloned().flatten()).filter(|c| !c.is_audio()).flat_map(|c| c.notes.into_iter().map(|n| n.start)).collect();
        assert!(!starts.is_empty(), "hits found");
        // the hit at 0.25 s is at beat 1, the one at 1.25 s at beat 3
        assert!(starts.iter().any(|b| (b - 1.0).abs() < 0.1) && starts.iter().any(|b| (b - 3.0).abs() < 0.1), "{starts:?}");
    }

    /// Convert to MIDI on a Set whose default MIDI track has an instrument and an effect: the
    /// converter's instrument takes the default one's place, and the effect stays after it - one
    /// instrument, never two (#236).
    #[test]
    fn convert_puts_one_instrument_on_a_default_track() {
        let sr = 48_000.0f32;
        let mut x = vec![0.0f32; 96_000];
        for (i, v) in x.iter_mut().enumerate().skip(12_000).take(2_000) {
            *v = if i % 2 == 0 { 0.8 } else { -0.8 };
        }
        let mut app = App::for_tests();
        let mut d = crate::model::Track::new(1, "1 MIDI", TrackKind::Midi, [0, 0, 0]);
        d.devices = vec![app.song.device("subtractive_synth").unwrap(), app.song.device("chorus").unwrap()];
        app.prefs.default_midi_track = Some(serde_json::to_string(&d).unwrap());
        let t = app.song.add_track(TrackKind::Audio, 0);
        let mut c = Clip::midi("beat", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "beat.wav".into(), data: Some(Arc::new(AudioData::new(sr, vec![x]))) });
        app.song.tracks[t].slots = vec![Some(c)];
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        let before = app.song.tracks.len();
        app.convert_to_midi("drums");
        assert_eq!(app.song.tracks.len(), before + 1, "a new track");
        let nt = app.song.tracks.iter().find(|tr| tr.kind == TrackKind::Midi && tr.devices.iter().any(|d| d.kind == "drum_synth")).expect("the converted track");
        let kinds: Vec<&str> = nt.devices.iter().map(|d| d.kind.as_str()).collect();
        assert_eq!(nt.devices.iter().filter(|d| d.is_instrument()).count(), 1, "{kinds:?}");
        assert_eq!(kinds, ["drum_synth", "chorus"], "the effect after the instrument");
    }

    /// Convert to MIDI on a 4-beat loop placed 16 beats long gives a 16-beat MIDI clip looping the
    /// same 4 beats, its play beginning where the audio's did (#829: it became a clip one pass
    /// long, looping from where the play began).
    #[test]
    fn converting_a_looping_arrangement_clip_keeps_its_length_and_loop() {
        let sr = 48_000.0f32;
        // a click at beats 0 and 2 of a 4-beat loop (2 s at 120 BPM)
        let mut x = vec![0.0f32; 96_000];
        for at in [0usize, 48_000] {
            for (i, v) in x.iter_mut().enumerate().skip(at).take(2_000) {
                *v = if i % 2 == 0 { 0.8 } else { -0.8 };
            }
        }
        for (offset, play_at) in [(0.0, 0.0), (2.0, 2.0)] {
            let mut app = App::for_tests();
            app.song.tempo = 120.0;
            let t = app.song.add_track(TrackKind::Audio, 0);
            let mut c = Clip::midi("loop", [0, 0, 0], 4.0);
            c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(Arc::new(AudioData::new(sr, vec![x.clone()]))) });
            c.looping = true;
            c.loop_start = 0.0;
            let mut a = crate::model::ArrClip::new(8.0, 16.0, c);
            a.offset = offset;
            app.song.tracks[t].arrangement = vec![a];
            app.finish_edit();
            app.view = View::Arrange;
            app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
            app.convert_to_midi("drums");
            let nt = app.song.tracks.iter().find(|tr| tr.kind == TrackKind::Midi && !tr.arrangement.is_empty()).expect("the converted track");
            let m = &nt.arrangement[0];
            assert_eq!((m.start, m.len), (8.0, 16.0), "placed where and as long as the loop (offset {offset})");
            assert!(m.clip.looping, "it loops");
            assert!((m.clip.length - 4.0).abs() < 1e-6 && m.clip.loop_start.abs() < 1e-6, "over the same 4 beats: {} from {}", m.clip.length, m.clip.loop_start);
            assert!((m.clip.start_marker - play_at).abs() < 1e-6, "its play begins where the audio's did: {}", m.clip.start_marker);
            assert!(!m.clip.notes.is_empty(), "with the clicks as notes");
        }
    }

    /// Two Sync inputs both sending MIDI clock (128 and 100 BPM), their ticks interleaved: the
    /// tempo follows the first one heard - each tick from the other started the count again, and
    /// the tempo never followed (#972).
    #[test]
    fn two_clock_inputs_still_set_the_tempo() {
        let mut app = App::for_tests();
        app.ext_sync = true;
        app.song.tempo = 90.0;
        let (a, b) = (60_000_000.0 / 128.0 / 24.0, 60_000_000.0 / 100.0 / 24.0);
        let mut ticks: Vec<(u64, usize)> = (0..96).map(|k| (1_000_000 + (k as f64 * a) as u64, 0)).chain((0..74).map(|k| (1_003_000 + (k as f64 * b) as u64, 1))).collect();
        ticks.sort();
        for (stamp, port) in ticks {
            app.follow_clock(port, [0xF8, 0, 0], stamp, stamp);
        }
        assert!((app.song.tempo - 128.0).abs() < 0.5, "the first input's tempo: {}", app.song.tempo);
    }

    /// Two Sync inputs whose own stamps count from different starts (as on Windows and Linux,
    /// each from its own connection): the first sets the tempo, and when it stops the second -
    /// its stamps far smaller - takes over by when its ticks arrive (#999: it was ignored for
    /// good, its stamps saturating against the first port's).
    #[test]
    fn a_second_clock_input_takes_over_when_the_first_stops() {
        let mut app = App::for_tests();
        app.ext_sync = true;
        app.song.tempo = 90.0;
        let (a, b) = (60_000_000.0 / 128.0 / 24.0, 60_000_000.0 / 100.0 / 24.0);
        for k in 0..97u64 {
            let o = (k as f64 * a) as u64;
            app.follow_clock(0, [0xF8, 0, 0], 5_000_000_000 + o, 10_000_000 + o);
        }
        assert!((app.song.tempo - 128.0).abs() < 0.5, "the first input's tempo: {}", app.song.tempo);
        let last0 = 10_000_000 + (96.0 * a) as u64;
        for k in 0..49u64 {
            let o = (k as f64 * b) as u64;
            app.follow_clock(1, [0xF8, 0, 0], 1_000_000 + o, last0 + 300_000 + o);
        }
        assert!((app.song.tempo - 100.0).abs() < 0.5, "the second input took over: {}", app.song.tempo);
    }

    /// With two Sync inputs, Start, Stop and Song Position from the one not followed leave the
    /// transport and the tempo alone: the followed input's tempo stays, the position isn't sent
    /// home and playback goes on (#1018: they worked the transport, and the Start handed the tempo
    /// to the other input).
    #[test]
    fn the_input_not_followed_leaves_the_transport_alone() {
        let mut app = App::for_tests();
        app.ext_sync = true;
        app.song.tempo = 90.0;
        let marker = 8.0 * app.song.bar_len();
        app.set_position(marker);
        app.play();
        let (a, b) = (60_000_000.0 / 128.0 / 24.0, 60_000_000.0 / 100.0 / 24.0);
        // port 0 at 128 BPM, followed
        for k in 0..97u64 {
            let t = 1_000_000 + (k as f64 * a) as u64;
            app.follow_clock(0, [0xF8, 0, 0], t, t);
        }
        assert!((app.song.tempo - 128.0).abs() < 0.5);
        let after = 1_000_000 + (97.0 * a) as u64;
        // port 1: Start, then its clock at 100 BPM interleaved with port 0's (port 1's first tick
        // before port 0's next), a Song Position, then Stop
        app.follow_clock(1, [0xFA, 0, 0], after, after);
        let mut ticks: Vec<(u64, usize)> = (0..96).map(|k| (after + 2_000 + (k as f64 * a) as u64, 0)).chain((0..74).map(|k| (after + 1_000 + (k as f64 * b) as u64, 1))).collect();
        ticks.sort();
        for (t, p) in ticks {
            app.follow_clock(p, [0xF8, 0, 0], t, t);
        }
        let end = after + (96.0 * a) as u64;
        app.follow_clock(1, [0xF2, 0, 0], end, end);
        app.follow_clock(1, [0xFC, 0, 0], end + 1, end + 1);
        assert!((app.song.tempo - 128.0).abs() < 0.5, "the followed input's tempo stays: {}", app.song.tempo);
        assert_eq!(app.start_marker, marker, "not sent home by the other input's Start or Song Position");
        assert!(app.engine.lock().playing, "the other input's Stop doesn't stop playback");
    }

    /// A plug-in window open when the output's sample rate changes is moved onto the instance the
    /// rebuilt engine plays: the old window is closed and the plug-in's window opened again on the
    /// new instance (#1016: it stayed on the old one, whose knobs changed nothing).
    #[test]
    fn an_open_plugin_window_follows_its_plugin_through_a_rate_change() {
        thread_local!(static OPENED: std::cell::RefCell<Vec<i32>> = const { std::cell::RefCell::new(Vec::new()) });
        struct Ed(i32);
        impl soundcraft_dsp::PluginEditor for Ed {
            fn open(&mut self) -> Result<(), String> {
                OPENED.with(|o| o.borrow_mut().push(self.0));
                Ok(())
            }
            fn close(&mut self) {
                OPENED.with(|o| o.borrow_mut().push(-self.0));
            }
            fn is_open(&self) -> bool {
                true
            }
            fn idle(&mut self) -> Vec<(String, f32)> {
                vec![]
            }
        }
        /// A stand-in hosted plug-in instance numbered `.0`, with an editor.
        struct WithEditor(i32);
        impl soundcraft_dsp::Plugin for WithEditor {
            fn info(&self) -> &'static soundcraft_dsp::PluginInfo {
                crate::fx::info("gain").unwrap()
            }
            fn prepare(&mut self, _: f32, _: usize, _: usize) {}
            fn set_param(&mut self, _: &str, _: f32) -> bool {
                false
            }
            fn param(&self, _: &str) -> Option<f32> {
                None
            }
            fn reset(&mut self) {}
            fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
            fn editor(&mut self) -> Option<Box<dyn soundcraft_dsp::PluginEditor>> {
                Some(Box::new(Ed(self.0)))
            }
        }
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let d = app.song.device("gain").unwrap();
        let uid = d.uid;
        app.song.tracks[t].devices.push(d);
        app.changed();
        app.finish_edit();
        app.engine.sync_song(&app.song);
        assert!(app.engine.lock().put_plugin(uid, Box::new(WithEditor(1))));
        app.open_plugin_window(uid, "Stand-in");
        assert_eq!(app.plug_editors.len(), 1);
        // the output comes back at another rate: a new engine, a new instance
        {
            let mut rt = app.engine.lock();
            rt.rebuild_at(44_100.0);
            assert!(rt.put_plugin(uid, Box::new(WithEditor(2))));
        }
        app.rebind_plugin_windows();
        assert_eq!(OPENED.with(|o| o.borrow().clone()), vec![1, -1, 2], "the old window closed, the new instance's opened");
        assert_eq!(app.plug_editors.len(), 1);
        // and nothing more until the next rebuild
        app.rebind_plugin_windows();
        assert_eq!(OPENED.with(|o| o.borrow().len()), 3);
    }

    /// Rescan MIDI Inputs starts the clock follower afresh: the port numbers can point at other
    /// devices and every port's stamps start again, so a clock on another port right after the
    /// rescan is followed - it was left out as "the other port" while the old one counted as
    /// running (#999).
    #[test]
    fn a_rescan_follows_the_clock_afresh() {
        let mut app = App::for_tests();
        app.ext_sync = true;
        app.song.tempo = 90.0;
        let (a, b) = (60_000_000.0 / 128.0 / 24.0, 60_000_000.0 / 100.0 / 24.0);
        for k in 0..97u64 {
            let o = (k as f64 * a) as u64;
            app.follow_clock(0, [0xF8, 0, 0], 1_000_000 + o, 1_000_000 + o);
        }
        assert!((app.song.tempo - 128.0).abs() < 0.5);
        app.midi_rescanned();
        // a clock on port 1, its first tick a millisecond after port 0's last
        let next = 1_000_000 + (96.0 * a) as u64 + 1_000;
        // (30 ticks: a tempo from them only if they were followed from the first - kept
        // waiting the quiet time, as before, there would be too few)
        for k in 0..30u64 {
            let o = (k as f64 * b) as u64;
            app.follow_clock(1, [0xF8, 0, 0], 2_000 + o, next + o);
        }
        assert!((app.song.tempo - 100.0).abs() < 0.5, "followed after the rescan: {}", app.song.tempo);
    }

    /// A sample or a library MIDI clip dropped in the middle of a clip on a lane takes the place
    /// it lands on: the clip there is cut where the drop begins, nothing plays over anything, and
    /// the dropped clip is picked - it was pushed on top (#935).
    #[test]
    fn a_dropped_sample_or_clip_takes_the_place_it_lands_on() {
        let td = crate::test_dir::TestDir::new("drop-place");
        let wav = td.join("hit.wav");
        crate::engine::write_render(&vec![0.2f32; 19_200], &wav.to_string_lossy(), 48_000).unwrap();
        let mut app = App::for_tests();
        app.lib_clips = vec![("Lib".into(), "Test".into(), crate::model::Clip::midi("Lib", [10, 20, 30], 2.0))];
        let a = app.song.add_track(TrackKind::Audio, 0);
        let m = app.song.add_track(TrackKind::Midi, 1);
        let mut audio = Clip::midi("old", [0, 0, 0], 8.0);
        audio.audio = Some(AudioRef { path: "old.wav".into(), data: Some(Arc::new(AudioData::new(48_000.0, vec![vec![0.1; 96_000]]))) });
        app.song.tracks[a].arrangement = vec![crate::model::ArrClip::new(0.0, 8.0, audio)];
        app.song.tracks[m].arrangement = vec![crate::model::ArrClip::new(0.0, 8.0, Clip::midi("old", [0, 0, 0], 8.0))];
        app.finish_edit();
        app.add_item(&BrowserItem::Sample(wav.clone()), DropTarget::ArrLane(a, 2.0));
        app.finish_edit();
        app.add_item(&BrowserItem::Clip(0), DropTarget::ArrLane(m, 2.0));
        app.finish_edit();
        for t in [a, m] {
            let lane = &app.song.tracks[t].arrangement;
            assert!(lane.windows(2).all(|w| w[0].start + w[0].len <= w[1].start + 1e-6), "nothing over anything on track {t}: {:?}", lane.iter().map(|c| (c.start, c.len)).collect::<Vec<_>>());
            assert!((lane[0].start, lane[0].len) == (0.0, 2.0), "the old clip ends where the drop begins on track {t}");
        }
        assert!(matches!(app.sel.clip(), Some(ClipSel::Arr(t, 1)) if t == m), "the dropped clip picked: {:?}", app.sel.clip());
    }

    /// A looping Session clip converted to MIDI, or sliced to a new MIDI track, loops the same
    /// stretch: (start, loop start) (0, 4) gives an 8-beat clip looping from 4, and (6, 4) a
    /// 4-beat clip looping from its start and playing from 2 - the slot arm looped from 0 (#932).
    #[test]
    fn converting_a_looping_session_clip_keeps_its_loop() {
        let sr = 48_000.0f32;
        // clicks at beats 0, 4 and 6 of an 8-beat clip (4 s at 120 BPM)
        let mut x = vec![0.0f32; 192_000];
        for at in [0usize, 96_000, 144_000] {
            for (i, v) in x.iter_mut().enumerate().skip(at).take(2_000) {
                *v = if i % 2 == 0 { 0.8 } else { -0.8 };
            }
        }
        let td = crate::test_dir::TestDir::new("convert-session-loop");
        for (start, want) in [(0.0, (8.0, 4.0, 0.0)), (6.0, (4.0, 0.0, 2.0))] {
            for slice in [false, true] {
                let mut app = App::for_tests();
                app.path = Some(td.join("Set.ablecraft"));
                app.song.tempo = 120.0;
                let t = app.song.add_track(TrackKind::Audio, 0);
                let mut c = Clip::midi("loop", [0, 0, 0], 8.0);
                c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(Arc::new(AudioData::new(sr, vec![x.clone()]))) });
                c.looping = true;
                c.loop_start = 4.0;
                c.start_marker = start;
                app.song.tracks[t].slots = vec![Some(c)];
                app.finish_edit();
                app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
                if slice {
                    app.slice_to_new_midi_track(0);
                } else {
                    app.convert_to_midi("drums");
                }
                let nt = app.song.tracks.iter().find(|tr| tr.kind == TrackKind::Midi && tr.slots.first().is_some_and(|s| s.is_some())).expect("the new track");
                let m = nt.slots[0].as_ref().unwrap();
                assert!(m.looping, "it loops (start {start}, slice {slice})");
                let got = (m.length, m.loop_start, m.start_marker);
                assert!((got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-6 && (got.2 - want.2).abs() < 1e-6, "start {start}, slice {slice}: {got:?}, not {want:?}");
            }
        }
    }

    /// Slice to New MIDI Track on a Set whose default MIDI track has an instrument, an effect,
    /// its own level, pan and output: the slices' track is a plain one with the kit as its one
    /// instrument and the new-track mixer - the default track's effect, level and routing stay off
    /// it, as off stems (#810, the person's decision); never two instruments (#265).
    #[test]
    fn slicing_makes_a_plain_track_with_one_instrument() {
        let dir = crate::test_dir::TestDir::new("slice-default");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        let mut d = crate::model::Track::new(1, "1 MIDI", TrackKind::Midi, [0, 0, 0]);
        d.devices = vec![app.song.device("subtractive_synth").unwrap(), app.song.device("room_reverb").unwrap()];
        d.volume_db = -6.0;
        d.pan = -0.3;
        d.output = "Sends Only".into();
        app.prefs.default_midi_track = Some(serde_json::to_string(&d).unwrap());
        let fresh = crate::model::Track::new(2, "fresh", TrackKind::Midi, [0, 0, 0]);
        let t = app.song.add_track(TrackKind::Audio, 0);
        let data = Arc::new(AudioData::new(48_000.0, vec![(0..96_000).map(|i| (i as f32 * 0.01).sin() * 0.5).collect()]));
        let mut c = Clip::midi("loop", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(data) });
        app.song.tracks[t].slots = vec![Some(c)];
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.slice_to_new_midi_track(3);
        let nt = app.song.tracks.iter().find(|tr| tr.kind == TrackKind::Midi && tr.name == "loop").expect("the sliced track");
        let kinds: Vec<&str> = nt.devices.iter().map(|d| d.kind.as_str()).collect();
        assert_eq!(kinds, vec!["drum_kit"], "the kit alone, the one instrument");
        assert_eq!((nt.volume_db, nt.pan), (fresh.volume_db, fresh.pan), "a new track's level and pan");
        assert_eq!(nt.output, fresh.output, "routed as a new track is");
    }

    /// Slice, Undo, slice another clip of the same name: the first slices' files are left as
    /// they were - Undo wound the Set's counter back, the same names came again and a saved Set's
    /// slices were overwritten (#853).
    #[test]
    fn slicing_after_an_undo_leaves_the_first_slices_alone() {
        let td = crate::test_dir::TestDir::new("slice-undo");
        let mut app = App::for_tests();
        app.path = Some(td.join("Set.ablecraft"));
        let t = app.song.add_track(TrackKind::Audio, 0);
        let clip = |level: f32| {
            let data = Arc::new(AudioData::new(48_000.0, vec![(0..96_000).map(|i| (i as f32 * 0.01).sin() * level).collect()]));
            let mut c = Clip::midi("Loop", [0, 0, 0], 4.0);
            c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(data) });
            c
        };
        app.song.tracks[t].slots = vec![Some(clip(0.5))];
        app.changed();
        app.finish_edit();
        let files = |dir: &std::path::Path| -> Vec<(std::path::PathBuf, Vec<u8>)> {
            let mut v: Vec<_> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| (e.path(), std::fs::read(e.path()).unwrap_or_default())).collect()).unwrap_or_default();
            v.sort();
            v
        };
        let sliced = td.join("Samples").join("Sliced");
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.slice_to_new_midi_track(3);
        app.finish_edit();
        let first = files(&sliced);
        assert!(!first.is_empty(), "slices written: {}", app.status);
        app.undo();
        assert!(app.song.tracks[t].slots[0].as_ref().is_some_and(|c| c.is_audio()), "back to the clip before the slicing");
        app.song.tracks[t].slots = vec![Some(clip(0.25))];
        app.changed();
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.slice_to_new_midi_track(3);
        let now = files(&sliced);
        for (p, bytes) in &first {
            assert!(now.iter().any(|(q, b)| q == p && b == bytes), "{} was overwritten", p.display());
        }
        assert!(now.len() > first.len(), "the second slices are files of their own");
    }

    /// Slice to New MIDI Track at hits on a warped clip: each slice and note starts where the
    /// hit plays, following the warp markers (#614).
    #[test]
    fn slicing_a_warped_clip_at_hits_follows_its_markers() {
        let dir = crate::test_dir::TestDir::new("slice-warp");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        let sr = 48_000usize;
        let mut x = vec![0.0f32; 4 * sr];
        let mut seed = 11u32;
        for hit in 0..4 {
            for i in 0..2_400 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = (seed >> 9) as f32 / (1u32 << 23) as f32 - 0.5;
                x[hit * sr + i] = n * (1.0 - i as f32 / 2_400.0);
            }
        }
        let t = app.song.add_track(TrackKind::Audio, 0);
        let data = Arc::new(AudioData::new(sr as f32, vec![x]));
        let mut c = Clip::midi("warped", [0, 0, 0], 8.0);
        c.audio = Some(AudioRef { path: "warped.wav".into(), data: Some(data) });
        c.looping = false;
        c.warp = true;
        c.warp_bpm = 120.0;
        // beat 4 plays the audio's 1 s, beat 8 its 4 s: the hits at 1, 2 and 3 s fall on beats
        // 4, 5.33 and 6.67 (a straight line from 0 to 8 beats would put them at 2, 4 and 6)
        c.warp_markers = vec![[0.0, 0.0], [4.0, 1.0], [8.0, 4.0]];
        app.song.tracks[t].slots = vec![Some(c)];
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.slice_to_new_midi_track(0);
        let nt = app.song.tracks.iter().find(|tr| tr.kind == TrackKind::Midi && tr.name == "warped").expect("the sliced track");
        let notes = &nt.slots[0].as_ref().expect("the sliced clip").notes;
        let starts: Vec<f64> = notes.iter().map(|n| n.start).collect();
        assert_eq!(starts.len(), 4, "a slice per hit: {starts:?}");
        for (got, want) in starts.iter().zip([0.0, 4.0, 16.0 / 3.0, 20.0 / 3.0]) {
            assert!((got - want).abs() < 0.08, "a note at {got}, the hit plays at {want}: {starts:?}");
        }
    }

    /// A looped arrangement clip is converted one pass at a time: each hit at its beat in the
    /// loop, not spread over the whole length the clip plays for (#118).
    #[test]
    fn a_looped_clip_converts_at_its_own_beats() {
        let sr = 48_000.0f32;
        let mut x = vec![0.0f32; 96_000];
        let mut rng = crate::dsp_common::Rng(7);
        for at in [0.25f32, 1.25] {
            let s = (at * sr) as usize;
            for i in 0..2_000 {
                x[s + i] = (rng.next() - 0.5) * 1.6 * (1.0 - i as f32 / 2_000.0);
            }
        }
        let mut app = App::for_tests();
        app.song.tempo = 120.0;
        let t = app.song.add_track(TrackKind::Audio, 0);
        let mut c = Clip::midi("loop", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(Arc::new(AudioData::new(sr, vec![x]))) });
        c.warp = true;
        c.warp_bpm = 120.0;
        c.looping = true;
        // the 2 s loop (4 beats) plays for 16 beats
        app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 16.0, c));
        app.finish_edit();
        app.view = View::Arrange;
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.convert_to_midi("drums");
        let starts: Vec<f64> = app.song.tracks.iter().flat_map(|tr| tr.slots.iter().flatten().cloned().chain(tr.arrangement.iter().map(|a| a.clip.clone()))).filter(|c| !c.is_audio()).flat_map(|c| c.notes.into_iter().map(|n| n.start)).collect();
        assert!(!starts.is_empty(), "hits found");
        // the hit at 0.25 s is at beat 0.5, the one at 1.25 s at beat 2.5
        assert!(starts.iter().any(|b| (b - 0.5).abs() < 0.1) && starts.iter().any(|b| (b - 2.5).abs() < 0.1), "{starts:?}");
        assert!(starts.iter().all(|b| *b < 4.0), "within one pass: {starts:?}");
    }

    /// Slice to New MIDI Track slices only the audio a clip plays: a slot clip to its End, an
    /// arrangement clip that loops to its loop's end (#272).
    #[test]
    fn slicing_takes_only_the_audio_played() {
        let dir = crate::test_dir::TestDir::new("slice");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        let t = app.song.add_track(TrackKind::Audio, 0);
        // 8 beats of sound at 120 BPM
        let data = Arc::new(AudioData::new(48_000.0, vec![(0..192_000).map(|i| (i as f32 * 0.01).sin() * 0.5).collect()]));
        let mut c = Clip::midi("loop", [0, 0, 0], 8.0);
        c.audio = Some(AudioRef { path: "loop.wav".into(), data: Some(data) });
        c.looping = false;
        c.end_marker = 4.0;
        app.song.tracks[t].slots = vec![Some(c.clone())];
        app.finish_edit();
        app.view = View::Session;
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.slice_to_new_midi_track(3);
        let notes = |app: &App| app.song.tracks.iter().filter_map(|tr| tr.slots.first().cloned().flatten().filter(|c| !c.is_audio()).map(|c| c.notes.len()).or_else(|| tr.arrangement.iter().find(|a| !a.clip.is_audio()).map(|a| a.clip.notes.len()))).max().unwrap_or(0);
        let slot_slices = notes(&app);
        // the same clip in the arrangement, looping its first 4 beats over 12
        let mut app2 = App::for_tests();
        app2.path = Some(dir.join("Set2.ablecraft"));
        let t2 = app2.song.add_track(TrackKind::Audio, 0);
        let mut lc = c.clone();
        lc.looping = true;
        lc.length = 4.0;
        app2.song.tracks[t2].arrangement.push(ArrClip::new(0.0, 12.0, lc));
        app2.finish_edit();
        app2.view = View::Arrange;
        app2.sel.set_clip(Some(ClipSel::Arr(t2, 0)));
        app2.slice_to_new_midi_track(3);
        let arr_slices = notes(&app2);
        let new_arr = |app: &App| app.song.tracks.iter().flat_map(|tr| tr.arrangement.iter()).find(|a| !a.clip.is_audio()).cloned().expect("a MIDI clip");
        let m = new_arr(&app2);
        assert!(m.clip.looping && (m.len - 12.0).abs() < 1e-9, "it loops over the 12 beats the clip filled: {}", m.len);
        // a 2-beat intro before the loop (loop start 2, length 8) filling 32 beats: the new
        // clip plays the intro once and then loops (#524)
        let mut app3 = App::for_tests();
        app3.path = Some(dir.join("Set3.ablecraft"));
        let t3 = app3.song.add_track(TrackKind::Audio, 0);
        let mut ic = c.clone();
        ic.looping = true;
        ic.length = 8.0;
        ic.loop_start = 2.0;
        app3.song.tracks[t3].arrangement.push(ArrClip::new(0.0, 32.0, ic));
        app3.finish_edit();
        app3.view = View::Arrange;
        app3.sel.set_clip(Some(ClipSel::Arr(t3, 0)));
        app3.slice_to_new_midi_track(3);
        let m = new_arr(&app3);
        assert!((m.len - 32.0).abs() < 1e-9, "{}", m.len);
        assert_eq!((m.clip.loop_start, m.clip.start_marker, m.clip.length), (2.0, 0.0, 8.0));
        // by the bar, where the Set changes to 3/4 at beat 8: bars of 3 beats (#523)
        let mut app4 = App::for_tests();
        app4.path = Some(dir.join("Set4.ablecraft"));
        let t4 = app4.song.add_track(TrackKind::Audio, 0);
        app4.song.sig_changes.push(crate::model::SigChange { beat: 8.0, num: 3, den: 4 });
        let mut bc = c.clone();
        bc.end_marker = 0.0;
        app4.song.tracks[t4].arrangement.push(ArrClip::new(8.0, 8.0, bc));
        app4.finish_edit();
        app4.view = View::Arrange;
        app4.sel.set_clip(Some(ClipSel::Arr(t4, 0)));
        app4.slice_to_new_midi_track(4);
        let starts: Vec<f64> = new_arr(&app4).clip.notes.iter().map(|n| n.start).collect();
        assert_eq!(starts, vec![0.0, 3.0, 6.0]);
        assert_eq!(slot_slices, 4, "to the End: 4 beats, not 8");
        assert_eq!(arr_slices, 4, "one pass of the 4-beat loop, not 12 beats read straight on");
    }

    /// A Set with automation points out of order (hand-edited, or from another program) opens
    /// with them in order, and points with no number are dropped: dragging one between its
    /// neighbours can't panic (#260).
    #[test]
    fn automation_out_of_order_is_put_in_order_on_opening() {
        use crate::model::{AutoLane, AutoPoint, AutoTarget, Clip};
        let pt = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        s.tracks[a].auto.push(AutoLane { target: AutoTarget::Volume, points: vec![pt(8.0, 0.1), pt(4.0, 0.2), pt(12.0, 0.3)], unlinked: 0.0 });
        let mut c = Clip::midi("c", [1, 2, 3], 4.0);
        c.envelopes.push(AutoLane { target: AutoTarget::Volume, points: vec![pt(3.0, 0.5), pt(1.0, 0.6)], unlinked: 0.0 });
        s.tracks[a].arrangement.push(ArrClip::new(0.0, 4.0, c));
        let dir = crate::test_dir::TestDir::new("auto-order");
        let p = dir.join("auto-order.ablecraft");
        std::fs::write(&p, serde_json::to_string(&s).unwrap()).unwrap();
        let opened = load_set(&p);
        let o = opened.expect("the Set opens");
        let beats = |l: &AutoLane| l.points.iter().map(|q| q.beat).collect::<Vec<_>>();
        assert_eq!(beats(&o.tracks[a].auto[0]), vec![4.0, 8.0, 12.0]);
        assert_eq!(beats(&o.tracks[a].arrangement[0].clip.envelopes[0]), vec![1.0, 3.0]);
        // (a Set file can't hold NaN; an edit made in AbleCraft, by an assistant say, can)
        let mut s = o;
        s.tracks[a].auto[0].points.insert(1, pt(f64::NAN, 0.5));
        s.tracks[a].auto[0].points.push(pt(16.0, f32::INFINITY));
        s.sanitize();
        assert_eq!(beats(&s.tracks[a].auto[0]), vec![4.0, 8.0, 12.0]);
    }

    /// A Set file with a timeline clip's fade levels, fades and offset, and a clip's gain,
    /// transpose, detune and warp tempo out of range loads with them held in range - inside a
    /// frozen track's kept original too, which was never looked at (#854: a fade level of -3
    /// played three times louder, upside down; a gain of 1000 dB made NaN).
    #[test]
    fn a_sets_clip_values_load_held_in_range_frozen_original_too() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let mut c = Clip::midi("c", [1, 2, 3], 4.0);
        (c.gain_db, c.transpose, c.detune, c.warp_bpm) = (1000.0, 300.0, -900.0, -5.0);
        let mut ac = ArrClip::new(0.0, 4.0, c.clone());
        (ac.fade_in_from, ac.fade_out_to, ac.fade_in, ac.fade_out, ac.offset) = (-3.0, 7.0, -2.0, 1e30, -8.0);
        s.tracks[a].arrangement.push(ac);
        s.tracks[a].slots[0] = Some(c);
        s.tracks[a].frozen = Some(Box::new(s.tracks[a].clone()));
        let dir = crate::test_dir::TestDir::new("clip-ranges");
        let p = dir.join("clip-ranges.ablecraft");
        std::fs::write(&p, serde_json::to_string(&s).unwrap()).unwrap();
        let opened = load_set(&p);
        let o = opened.expect("the Set opens");
        let t = &o.tracks[a];
        for (who, tr) in [("the track", t), ("its frozen original", t.frozen.as_deref().expect("kept"))] {
            let ac = &tr.arrangement[0];
            assert_eq!((ac.fade_in_from, ac.fade_out_to, ac.fade_in, ac.fade_out, ac.offset), (0.0, 1.0, 0.0, crate::model::MAX_BEATS, 0.0), "{who}: the timeline clip");
            for c in [&ac.clip, tr.slots[0].as_ref().unwrap()] {
                assert_eq!((c.gain_db, c.transpose, c.detune, c.warp_bpm), (24.0, 48.0, -50.0, 0.0), "{who}: the clip");
            }
        }
    }

    /// A Set file past the limit is refused before it is read: one named .ablecraft but huge
    /// can't use up the memory (#408).
    #[test]
    fn a_set_past_the_limit_is_refused() {
        let dir = crate::test_dir::TestDir::new("big-set");
        let p = dir.join("big-set.ablecraft");
        std::fs::write(&p, serde_json::to_string(&Song::empty()).unwrap()).unwrap();
        let big = load_set_from(&p, 64);
        let fine = load_set_from(&p, SET_LIMIT);
        assert!(big.is_err_and(|e| e.contains("too big")));
        assert!(fine.is_ok());
    }

    /// Only the refused network paths the opened Set names are counted for it (#326).
    #[test]
    fn only_the_sets_own_refusals_are_counted() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        let mut d = Device::new(1, "drum_sampler").unwrap();
        d.sample = Some(AudioRef { path: "//nas/loops/Kick.wav".into(), data: None });
        s.tracks[t].devices.push(d);
        let refused = vec!["//nas/loops/Kick.wav".to_string(), "//other/sfz/Piano C4.wav".to_string(), "//nas2/old/kick.WAV".to_string()];
        let got = refused_by_set(refused, &s);
        assert_eq!(got, vec!["//nas/loops/Kick.wav".to_string(), "//nas2/old/kick.WAV".to_string()]);
    }

    /// The test tone's audio is held by the app too, so the engine letting go of it frees
    /// nothing in the audio callback (#294).
    #[test]
    fn the_test_tone_is_not_freed_by_the_engine() {
        let mut app = App::for_tests();
        app.test_tone();
        let mut rt = app.engine.lock();
        let held = rt.preview.as_ref().map(|(d, _)| d.clone()).expect("the tone plays");
        drop(held);
        let (_, frees, ()) = crate::alloc_count::count(|| rt.preview = None);
        assert_eq!(frees, 0, "nothing freed where the engine lets go");
    }

    /// Launching a scene with a tempo hands the tempo over before the launch, so the engine
    /// keeps the Set it has instead of copying the whole of it under its lock (#23).
    #[test]
    fn a_scene_tempo_is_handed_over_before_the_launch() {
        let mut app = App::for_tests();
        if app.song.scenes.is_empty() {
            app.song.scenes.push(Scene::new("1".to_string()));
        }
        app.song.scenes[0].tempo = Some(151.0);
        app.finish_edit();
        let before = app.engine.lock().song.clone();
        app.launch_scene(0);
        assert!(!app.dirty, "the tempo change handed over before the launch");
        let rt = app.engine.lock();
        assert_eq!(rt.song.tempo, 151.0);
        assert!(!Arc::ptr_eq(&before, &rt.song), "the Set handed over");
        // the engine kept what was handed over: no copy of its own made under the lock
        let handed = rt.song.clone();
        drop(rt);
        app.engine.lock().launch_scene(0);
        assert!(Arc::ptr_eq(&handed, &app.engine.lock().song), "nothing copied for a tempo already there");
    }

    /// A render made this run that nothing uses is deleted at exit; one the Set, an undo step or
    /// a Set file written this run names is kept, and so is any file this run didn't make (#475).
    #[test]
    fn unused_renders_are_deleted() {
        let dir = crate::test_dir::TestDir::new("sweep");
        let mk = |n: &str| {
            let p = dir.join(n).to_string_lossy().to_string();
            crate::engine::write_render(&[0.0f32; 96], &p, 48_000).unwrap();
            p
        };
        let (in_set, in_undo, in_file, unused, older) = (mk("A Freeze 1 11.wav"), mk("B Freeze 1 12.wav"), mk("C Bounce 1 13.wav"), mk("D Freeze 1 14.wav"), mk("E Freeze 1 10.wav"));
        let mut app = App::for_tests();
        let with = |song: &mut Song, p: &str| {
            let mut d = Device::new(1, "drum_sampler").unwrap();
            d.sample = Some(AudioRef { path: p.to_string(), data: None });
            song.tracks[0].devices.push(d);
        };
        let mut step = app.song.clone();
        with(&mut step, &in_undo);
        app.undo.push(step);
        with(&mut app.song, &in_set);
        let set = dir.join("Old.ablecraft");
        std::fs::write(&set, "{\"path\": \"Samples/Bounced/C Bounce 1 13.wav\"}").unwrap();
        app.sets_written.borrow_mut().push(set);
        app.renders_made = vec![in_set.clone(), in_undo.clone(), in_file.clone(), unused.clone()];
        let gone = app.sweep_renders();
        let there = |p: &str| std::path::Path::new(p).exists();
        let found = [there(&in_set), there(&in_undo), there(&in_file), there(&unused), there(&older)];
        assert_eq!(gone, 1);
        assert_eq!(found, [true, true, true, false, true]);
    }

    /// A render only the Default Set uses outlives the run: Save as Default Set counts its file
    /// as written, as a save does (#755).
    #[test]
    fn a_render_the_default_set_uses_is_kept() {
        let td = crate::test_dir::TestDir::new("sweep-default");
        let render = td.join("F Bounce 1 15.wav").to_string_lossy().to_string();
        crate::engine::write_render(&[0.0f32; 96], &render, 48_000).unwrap();
        let mut app = App::for_tests();
        let mut d = Device::new(1, "drum_sampler").unwrap();
        d.sample = Some(AudioRef { path: render.clone(), data: None });
        app.song.tracks[0].devices.push(d);
        app.renders_made = vec![render.clone()];
        app.save_default_set_to(&td.join("Default.ablecraft"));
        // a new Set: the render is in no Set, no undo step - only in the Default Set's file
        app.song = Song::default_set();
        app.undo.clear();
        app.redo.clear();
        app.sweep_renders();
        assert!(std::path::Path::new(&render).exists(), "the Default Set's render is kept");
    }

    /// The test App starts: an empty Set, nothing to undo.
    #[test]
    fn a_test_app_starts() {
        let app = App::for_tests();
        assert!(app.undo.is_empty());
        assert!(app.midi_in.is_none());
    }

    fn midi_with_clip(app: &mut App) -> usize {
        let t = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        let col = app.song.tracks[t].color;
        let mut c = crate::model::Clip::midi("c", col, 4.0);
        c.notes.push(crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.song.tracks[t].slots[0] = Some(c);
        app.finish_edit();
        t
    }

    /// An edit not checked in full as it came in gets the full check once it is finished, before
    /// it becomes an undo step (#457, #354, #337) - and not on every frame while it goes on
    /// (#335): the frame's hand-on gives the quick repairs only.
    #[test]
    fn every_finished_edit_gets_the_full_check() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        app.song.tracks[t].slots[0].as_mut().unwrap().notes[0].len = 1e12;
        app.changed();
        app.settle_edits();
        assert!(app.song.tracks[t].slots[0].as_ref().unwrap().notes[0].len > crate::model::MAX_BEATS, "only the quick repairs per frame");
        app.commit_now();
        assert!(app.song.tracks[t].slots[0].as_ref().unwrap().notes[0].len <= crate::model::MAX_BEATS, "the full check at the step");
        assert!(app.committed.tracks[t].slots[0].as_ref().unwrap().notes[0].len <= crate::model::MAX_BEATS, "and in the kept step");
    }

    /// An assistant's call that only reads leaves the full-check flag alone (#466).
    #[test]
    fn read_only_assistant_calls_dont_ask_for_the_full_check() {
        let mut app = App::for_tests();
        let _ = app.mcp_handle(&serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
        assert!(!app.outside_edit);
    }

    /// Routing named by a track's tag follows it when a track goes in before it, through the
    /// app's own edit path (#147).
    #[test]
    fn routing_follows_its_track_in_the_app() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Audio, 0);
        let b = app.song.add_track(TrackKind::Audio, 1);
        app.song.tracks[b].input = crate::model::track_tag(a, &app.song.tracks[a]);
        app.changed();
        app.finish_edit();
        app.song.add_track(TrackKind::Audio, 0);
        app.changed();
        app.finish_edit();
        assert_eq!(app.song.tracks[2].input, crate::model::track_tag(1, &app.song.tracks[1]));
    }

    /// The picked locator stays the same one when another goes in before it, and the pick goes
    /// when it is removed (#287).
    #[test]
    fn the_picked_locator_stays_picked() {
        let mut app = App::for_tests();
        let loc = |b: f64, n: &str| crate::model::Locator { beat: b, name: n.into() };
        app.song.locators = vec![loc(8.0, "A"), loc(16.0, "B")];
        app.sel_locator = Some(1);
        app.keep_locator_pick();
        app.song.locators.push(loc(0.0, "Start"));
        app.song.locators.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        app.keep_locator_pick();
        assert_eq!(app.sel_locator, Some(2));
        app.song.locators.remove(2);
        app.keep_locator_pick();
        assert_eq!(app.sel_locator, None);
    }

    /// Separate Stems on a clip that was switched off makes stems that play: each stem's clip
    /// is switched on, standing in for the original (#522).
    #[test]
    fn stems_of_a_switched_off_clip_play() {
        let dir = crate::test_dir::TestDir::new("stems-off");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        let t = app.song.add_track(TrackKind::Audio, 0);
        let data = Arc::new(crate::model::AudioData::new(8_000.0, vec![(0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()]));
        let mut c = crate::model::Clip::midi("mix", [0, 0, 0], 4.0);
        c.audio = Some(crate::model::AudioRef { path: "mix.wav".into(), data: Some(data) });
        c.active = false;
        app.song.tracks[t].slots[0] = Some(c);
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.separate_stems();
        app.wait_for_stems();
        let stems: Vec<_> = app.song.tracks.iter().filter_map(|tr| tr.slots.first().cloned().flatten()).filter(|c| c.name.starts_with("mix ")).collect();
        assert!(!stems.is_empty(), "stems made: {}", app.status);
        assert!(stems.iter().all(|c| c.active), "every stem switched on");
    }

    /// With a default audio track saved (a reverb at -6 dB, panned), the stems' tracks are plain:
    /// no devices, unity level, centred - so together they add up to the original (#779).
    #[test]
    fn stems_ignore_the_default_audio_track() {
        let td = crate::test_dir::TestDir::new("stems-default");
        let mut app = App::for_tests();
        app.path = Some(td.join("Set.ablecraft"));
        let mut d = crate::model::Track::new(1, "1 Audio", TrackKind::Audio, [0, 0, 0]);
        d.devices = vec![app.song.device("room_reverb").unwrap()];
        d.volume_db = -6.0;
        d.pan = 0.5;
        app.prefs.default_audio_track = Some(serde_json::to_string(&d).unwrap());
        let t = app.song.add_track(TrackKind::Audio, 0);
        let data = Arc::new(crate::model::AudioData::new(8_000.0, vec![(0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()]));
        let mut c = crate::model::Clip::midi("mix", [0, 0, 0], 4.0);
        c.audio = Some(crate::model::AudioRef { path: "mix.wav".into(), data: Some(data) });
        app.song.tracks[t].slots[0] = Some(c);
        app.finish_edit();
        let before = app.song.tracks.len();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.separate_stems();
        app.wait_for_stems();
        let stems: Vec<&Track> = app.song.tracks.iter().filter(|tr| tr.name.starts_with("mix ")).collect();
        assert_eq!(stems.len(), app.song.tracks.len() - before, "stems made: {}", app.status);
        assert!(!stems.is_empty(), "stems made: {}", app.status);
        for s in stems {
            assert!(s.devices.is_empty(), "{} has {} devices", s.name, s.devices.len());
            assert_eq!((s.volume_db, s.pan), (0.0, 0.0), "{} at unity, centred", s.name);
        }
    }

    /// A block of Session slots picked, then Tab to the Arrangement: Delete (with no time
    /// selection) and Cut leave every Session clip alone - the block was emptied though it was
    /// no longer shown (#816).
    #[test]
    fn arrangement_delete_leaves_a_hidden_session_block() {
        let mut app = App::for_tests();
        app.view = View::Session;
        let (t1, t2) = (midi_with_clip(&mut app), midi_with_clip(&mut app));
        for t in [t1, t2] {
            for s in 1..4 {
                app.song.tracks[t].slots[s] = app.song.tracks[t].slots[0].clone();
            }
        }
        app.finish_edit();
        let full = |app: &App| [t1, t2].iter().map(|&t| app.song.tracks[t].slots[..4].iter().filter(|c| c.is_some()).count()).sum::<usize>();
        app.sel.set_slot_block((t1, 0), (t2, 3));
        app.toggle_view();
        assert!(app.view == View::Arrange);
        app.arr_sel = None;
        app.delete_selection();
        assert_eq!(full(&app), 8, "Delete in the Arrangement left the Session block: {}", app.status);
        app.copy(true);
        assert_eq!(full(&app), 8, "Cut in the Arrangement left the Session block: {}", app.status);
        // one picked slot too
        app.sel.set_clip(Some(ClipSel::Slot(t1, 0)));
        app.delete_selection();
        app.copy(true);
        assert_eq!(full(&app), 8, "a single Session clip stays too: {}", app.status);
        // back in the Session View, Delete takes the block
        app.toggle_view();
        app.sel.set_slot_block((t1, 0), (t2, 3));
        app.delete_selection();
        assert_eq!(full(&app), 0, "{}", app.status);
    }

    /// A clip picked in the view that isn't shown is left alone by Delete, Cut, Copy, Duplicate
    /// and Import Audio, both ways round (#1270). #816 looked at a Session clip under Delete and
    /// Cut only.
    #[test]
    fn a_clip_picked_in_the_other_view_is_left_alone() {
        let set = || {
            let mut app = App::for_tests();
            app.song = Song::empty();
            let t = app.song.add_track(TrackKind::Audio, 0);
            app.song.fix();
            let c = crate::model::Clip::midi("mine", [0, 0, 0], 4.0);
            app.song.tracks[t].slots[0] = Some(c.clone());
            app.song.tracks[t].arrangement = vec![crate::model::ArrClip::new(8.0, 4.0, c)];
            app.song.fix();
            app.finish_edit();
            (app, t)
        };
        let shape = |app: &App| (app.song.scenes.len(), app.song.tracks.iter().map(|t| (t.slots.iter().flatten().count(), t.arrangement.iter().map(|a| a.start).collect::<Vec<_>>())).collect::<Vec<_>>());
        type Act = (&'static str, fn(&mut App));
        let acts: [Act; 4] = [("Delete", App::delete_selection), ("Cut", |a| a.copy(true)), ("Copy", |a| a.copy(false)), ("Duplicate", App::duplicate_selected)];
        for picked in [ClipSel::Slot(0, 0), ClipSel::Arr(0, 0)] {
            for (what, act) in acts {
                let (mut app, _) = set();
                app.view = if matches!(picked, ClipSel::Slot(..)) { View::Session } else { View::Arrange };
                app.sel.set_clip(Some(picked));
                app.toggle_view();
                let before = shape(&app);
                let edits = app.changes;
                act(&mut app);
                app.finish_edit();
                assert_eq!((shape(&app), app.changes), (before.clone(), edits), "{what} with {picked:?} picked in the other view");
                assert!(app.clipboard.is_none(), "{what}: nothing copied");
                assert!(app.status.contains("picked clip is in the"), "{what} says why: {}", app.status);
                // (back where it shows, it works)
                app.toggle_view();
                act(&mut app);
                app.finish_edit();
                assert!(app.clipboard.is_some() || shape(&app) != before, "{what} with {picked:?} where it shows");
            }
        }
        // Import Audio in the Arrangement with a Session slot picked: onto the timeline
        let (_dir, files) = temp_wavs("other", 1);
        let (mut app, t) = set();
        app.view = View::Session;
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_clip(Some(ClipSel::Slot(t, 1)));
        app.toggle_view();
        app.import_audio_files(files);
        assert!(app.song.tracks[t].slots[1].is_none(), "not into the slot that isn't shown");
        assert_eq!(app.song.tracks[t].arrangement.len(), 2);
    }

    /// A locator the person picked stays picked while an assistant edits the Set: Delete takes
    /// it, not the track (#1207).
    #[test]
    fn an_assistants_edit_keeps_the_picked_locator() {
        let mut app = App::for_tests();
        app.prefs.mcp_level = 3;
        app.view = crate::app::View::Arrange;
        app.pick_track_header(crate::model::TrackRef::Track(0), egui::Modifiers::NONE);
        app.song.locators = vec![crate::model::Locator { beat: 8.0, name: "Verse".into() }];
        app.finish_edit();
        app.sel_locator = Some(0);
        let ctx = egui::Context::default();
        let frame = |app: &mut App| {
            let c = ctx.clone();
            app.keep_selection();
            app.keep_locator_pick();
            ctx.run_ui(egui::RawInput::default(), |_| app.handle_keys(&c)).drop_without_applying_deltas();
        };
        frame(&mut app);
        let tracks = app.song.tracks.len();
        let r = app.mcp_handle(&serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "set_mix", "arguments": {"track": 0, "volume_db": -9.0}}}));
        app.finish_edit();
        assert_eq!(app.song.tracks[0].volume_db, -9.0, "{r:?}");
        frame(&mut app);
        app.delete_selection();
        assert_eq!((app.song.locators.len(), app.song.tracks.len()), (0, tracks), "the locator went, not the track");
    }

    /// Extract Groove(s) reads the notes that sound: a badly timed one switched off gives the
    /// groove nothing, and a clip with every note off has none (#1244).
    #[test]
    fn a_groove_is_taken_from_the_notes_that_sound() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        let n = |start: f64, off: bool| Note { pitch: 60, start, len: 0.2, vel: 127, prob: 1.0, vel_dev: 0, expr: Default::default(), off };
        let c = app.song.tracks[t].slots[0].as_mut().unwrap();
        c.name = "groove 1244".into();
        c.notes = vec![n(0.0, false), n(0.1, true), n(1.1, true)];
        app.finish_edit();
        app.extract_groove(ClipSel::Slot(t, 0));
        let g = app.song.groove_pool.last().expect("a groove").groove.clone();
        let _ = std::fs::remove_file(crate::library::user_library_dir().join("Grooves").join(format!("{}.{}", g.name, crate::library::GROOVE_EXT)));
        assert_eq!((g.timing[0], g.timing[4]), (0.0, 0.0), "{:?}", g.timing);
        assert!((g.velocity[0] - 1.0).abs() < 1e-6 && g.velocity[4] < 0.0, "{:?}", g.velocity);
        let pool = app.song.groove_pool.len();
        app.song.tracks[t].slots[0].as_mut().unwrap().notes.iter_mut().for_each(|n| n.off = true);
        app.extract_groove(ClipSel::Slot(t, 0));
        assert_eq!(app.song.groove_pool.len(), pool);
        assert!(app.status.contains("no notes"), "{}", app.status);
    }

    /// Paste Bounced Audio after another Set was opened: the clip's own track is gone, though
    /// this Set has a track with the same id (#1276).
    #[test]
    fn paste_bounced_never_uses_another_sets_track() {
        let mut app = App::for_tests();
        app.view = View::Session;
        let t = midi_with_clip(&mut app);
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.copy(false);
        let other = app.song.clone();
        app.replace_song(other, None);
        let before = app.song.tracks.iter().map(|t| t.slots.iter().flatten().count()).sum::<usize>();
        app.paste_bounced_audio();
        assert!(app.status.contains("is gone"), "{}", app.status);
        assert_eq!(app.song.tracks.iter().map(|t| t.slots.iter().flatten().count()).sum::<usize>(), before);
    }

    /// Edit > Delete takes a picked device on a return track and on Main too: it was greyed out
    /// there (#1298).
    #[test]
    fn the_edit_menus_delete_takes_a_picked_device_anywhere() {
        for tr in [TrackRef::Return(0), TrackRef::Master] {
            let mut app = App::for_tests();
            app.song = Song::empty();
            app.song.add_return();
            app.song.fix();
            let d = app.song.device("room_reverb").expect("a device");
            app.song.track_mut(tr).unwrap().devices = vec![d];
            app.finish_edit();
            app.sel.set_track(tr);
            app.pick_device(0);
            let mut h = crate::testui::Harness::new(1400.0, 800.0);
            let mut view = |ui: &mut egui::Ui| app.menu_bar(ui);
            h.frame(vec![], &mut view);
            assert!(h.click_label("Edit", &mut view), "the Edit menu");
            assert!(h.click_label("Delete", &mut view), "its Delete");
            drop(view);
            assert!(app.song.track(tr).unwrap().devices.is_empty(), "{tr:?}: the device went");
        }
    }

    /// Shift+Left from the insert marker, three times, selects three grid steps left of it, and
    /// Shift+Right then takes one back: the selection grew once and then stood still (#977).
    #[test]
    fn shift_left_keeps_growing_the_time_selection() {
        let mut app = App::for_tests();
        app.view = View::Arrange;
        app.main_focus = true;
        app.start_marker = 8.0;
        let g = app.arr_grid();
        for _ in 0..3 {
            assert!(app.arrow_key(egui::Key::ArrowLeft, true));
        }
        let (a, b, _, _) = app.arr_sel.expect("a time selection");
        assert!((a - (8.0 - 3.0 * g)).abs() < 1e-9 && (b - 8.0).abs() < 1e-9, "three steps left of the marker: {a}..{b}");
        app.arrow_key(egui::Key::ArrowRight, true);
        let (a, b, _, _) = app.arr_sel.unwrap();
        assert!((a - (8.0 - 2.0 * g)).abs() < 1e-9 && (b - 8.0).abs() < 1e-9, "one taken back: {a}..{b}");
    }

    /// Delete on a Shift-picked block of slots that are all on a frozen track, or all empty,
    /// deletes nothing and makes no undo step, the Set left unmodified: it made an empty step
    /// (#978).
    #[test]
    fn deleting_a_block_with_nothing_to_delete_makes_no_step() {
        let mut app = App::for_tests();
        app.view = View::Session;
        let t = midi_with_clip(&mut app);
        let e = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
        app.changed();
        app.finish_edit();
        app.modified = false;
        for (track, why) in [(t, "on a frozen track"), (e, "of empty slots")] {
            let steps = app.undo.len();
            app.sel.set_slot_block((track, 1), (track, 0));
            app.sel.set_track(TrackRef::Track(track));
            app.delete_selected();
            app.finish_edit();
            assert_eq!(app.undo.len(), steps, "no undo step for a block {why}");
            assert!(!app.modified, "the Set isn't modified by a block {why}");
        }
    }

    /// A scene added at the end while a track is frozen gives no false "frozen" notice: the
    /// frozen track's kept original gets its empty slot with the track's own (#1002: only the
    /// track's slots grew, so the edit looked like a change to a frozen track's clips and was put
    /// back with the notice, over the command's own message).
    #[test]
    fn a_scene_added_at_the_end_leaves_a_frozen_track_alone() {
        let mut app = App::for_tests();
        app.view = View::Session;
        let t = midi_with_clip(&mut app);
        app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
        app.changed();
        app.finish_edit();
        app.status.clear();
        let scenes = app.song.scenes.len();
        app.append_scene();
        app.changed();
        app.finish_edit();
        assert_eq!(app.song.scenes.len(), scenes + 1);
        assert!(!app.status.contains("is frozen"), "no frozen notice: {}", app.status);
        let fz = app.song.tracks[t].frozen.as_deref().unwrap();
        assert_eq!(fz.slots.len(), app.song.scenes.len(), "the kept original has a slot for the new scene");
    }

    /// Insert Silence inside a frozen track's render tail (its original ends at beat 4, the render
    /// with the effects' tail at 8) moves the render as it moves every track, with no "frozen"
    /// notice (#1003: the change matched nothing in the original, so it was put back).
    #[test]
    fn a_time_edit_in_a_frozen_tracks_render_tail_goes_through() {
        let mut app = App::for_tests();
        app.view = View::Arrange;
        let t = app.song.add_track(TrackKind::Midi, 0);
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, Clip::midi("orig", [0, 0, 0], 4.0))];
        app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 8.0, Clip::midi("render", [0, 0, 0], 8.0))];
        app.changed();
        app.finish_edit();
        app.status.clear();
        app.arr_sel = Some((6.0, 10.0, t, t));
        app.insert_silence();
        app.finish_edit();
        assert!(!app.status.contains("is frozen"), "no frozen notice: {}", app.status);
        let starts: Vec<f64> = app.song.tracks[t].arrangement.iter().map(|a| a.start).collect();
        assert!(starts.iter().any(|&s| (s - 10.0).abs() < 1e-9), "the render's tail moved on by 4: {starts:?}");
    }

    /// Paste Time splits a track's lanes as Unfreeze does: copied frozen and pasted after Unfreeze,
    /// the mixer lanes drawn while frozen (volume, pan, a send) come with the paste and the clips -
    /// their envelopes inside them - come from the kept original; copied unfrozen and pasted after
    /// Freeze, the render lane gets no lane of a device it no longer has, the kept original does
    /// (#1031: the pre-freeze mixer automation came back, and device lanes landed on the render).
    #[test]
    fn paste_time_splits_lanes_as_unfreeze_does() {
        use crate::model::{AutoLane, AutoPoint};
        let ramp = |target: AutoTarget| AutoLane { target, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }, AutoPoint { beat: 4.0, value: 1.0, curve: 0.0 }], unlinked: 0.0 };
        let lane_at = |t: &Track, target: AutoTarget, beat: f64| t.auto.iter().find(|l| l.target == target).map(|l| l.value_at(beat));
        // (1) copied frozen, pasted after Unfreeze
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let d = app.song.device("subtractive_synth").unwrap();
        let dev = AutoTarget::Device { dev: d.uid, param: 0 };
        app.song.tracks[t].devices.push(d);
        let mut c = Clip::midi("notes", [0, 0, 0], 4.0);
        c.envelopes.push(ramp(AutoTarget::Volume));
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        app.song.tracks[t].auto = vec![ramp(dev)];
        app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
        // the render: its own clip, and the mixer automation drawn while frozen
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, Clip::midi("render", [0, 0, 0], 4.0))];
        app.song.tracks[t].auto = vec![ramp(AutoTarget::Volume), ramp(AutoTarget::Pan), ramp(AutoTarget::Send(0))];
        let chunk = app.song.copy_time(0.0, 4.0);
        app.unfreeze_track(t);
        app.song.paste_time(4.0, &chunk);
        let tr = &app.song.tracks[t];
        for target in [AutoTarget::Volume, AutoTarget::Pan, AutoTarget::Send(0)] {
            let v = lane_at(tr, target, 6.0).expect("the lane");
            assert!((v - 0.5).abs() < 0.05, "{target:?} at beat 6: the ramp drawn while frozen, {v}");
        }
        let pasted = tr.arrangement.iter().find(|a| (a.start - 4.0).abs() < 1e-9).expect("a clip pasted at 4");
        assert_eq!(pasted.clip.name, "notes", "the original's clip");
        assert!(!pasted.clip.envelopes.is_empty(), "with its envelope");
        assert!(lane_at(tr, dev, 6.0).is_some_and(|v| (v - 0.5).abs() < 0.05), "the device's lane from the original");
        // (2) copied unfrozen, pasted after Freeze
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let d = app.song.device("subtractive_synth").unwrap();
        let dev = AutoTarget::Device { dev: d.uid, param: 0 };
        app.song.tracks[t].devices.push(d);
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, Clip::midi("notes", [0, 0, 0], 4.0))];
        app.song.tracks[t].auto = vec![ramp(dev), ramp(AutoTarget::Volume)];
        let chunk = app.song.copy_time(0.0, 4.0);
        app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, Clip::midi("render", [0, 0, 0], 4.0))];
        app.song.tracks[t].auto.retain(|l| !matches!(l.target, AutoTarget::Device { .. }));
        app.song.paste_time(4.0, &chunk);
        let tr = &app.song.tracks[t];
        assert!(!tr.auto.iter().any(|l| l.target == dev && l.points.iter().any(|p| p.beat >= 4.0 && p.beat < 8.0)), "no device lane on the render lane");
        let fz = tr.frozen.as_deref().unwrap();
        assert!(lane_at(fz, dev, 6.0).is_some_and(|v| (v - 0.5).abs() < 0.05), "the kept original has the device's lane");
        assert!(lane_at(tr, AutoTarget::Volume, 6.0).is_some_and(|v| (v - 0.5).abs() < 0.05), "the render lane has the mixer lane");
    }

    /// Paste Time of a range copied while a track was frozen, pasted after Flatten: the track
    /// still plays the render, so it gets the render's piece - the audio clip, no lane of the
    /// synth it no longer has (#1042: it took the kept original's MIDI clip and device lanes, as
    /// after Unfreeze).
    #[test]
    fn paste_time_after_flatten_keeps_the_render() {
        use crate::model::{AudioRef, AutoLane, AutoPoint};
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let d = app.song.device("subtractive_synth").unwrap();
        let dev = AutoTarget::Device { dev: d.uid, param: 0 };
        app.song.tracks[t].devices.push(d);
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, Clip::midi("notes", [0, 0, 0], 4.0))];
        app.song.tracks[t].auto = vec![AutoLane { target: dev, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }, AutoPoint { beat: 4.0, value: 1.0, curve: 0.0 }], unlinked: 0.0 }];
        // frozen: the original kept; the track an audio track playing its render
        app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
        let mut render = Clip::midi("render", [0, 0, 0], 4.0);
        render.audio = Some(AudioRef { path: "render.wav".into(), data: None });
        let tr = &mut app.song.tracks[t];
        tr.kind = TrackKind::Audio;
        tr.devices.clear();
        tr.auto.clear();
        tr.arrangement = vec![ArrClip::new(0.0, 4.0, render)];
        let chunk = app.song.copy_time(0.0, 4.0);
        app.flatten_track(t);
        app.song.paste_time(4.0, &chunk);
        let tr = &app.song.tracks[t];
        let at4 = tr.arrangement.iter().find(|a| (a.start - 4.0).abs() < 1e-9).expect("a clip pasted at 4");
        assert!(at4.clip.audio.is_some(), "the render's audio, not the original's MIDI clip ({})", at4.clip.name);
        assert!(!tr.auto.iter().any(|l| matches!(l.target, AutoTarget::Device { .. })), "no lane of a device the track no longer has");
    }

    /// A groove taken out of the Groove Pool renumbers the grooves of a frozen track's kept
    /// original as of its clips - the original kept the old numbers, which pointed at other
    /// grooves after Unfreeze - and that edit, which moves both in step, isn't put back (#937).
    #[test]
    fn removing_a_pool_groove_renumbers_a_frozen_tracks_original_too() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        let g = |name: &str| crate::model::PoolGroove {
            groove: crate::library::GrooveFile { format: "ablecraft-groove".into(), version: 1, name: name.into(), grid: 0.25, length: 4.0, timing: vec![0.0; 16], velocity: vec![1.0; 16] },
            base: 0.25,
            quantize: 0.0,
            timing: 1.0,
            random: 0.0,
            velocity: 0.0,
        };
        app.song.groove_pool = vec![g("a"), g("b")];
        app.song.tracks[t].slots[0].as_mut().unwrap().groove = Some(1);
        app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
        app.changed();
        app.finish_edit();
        app.remove_pool_groove(0);
        app.finish_edit();
        let live = app.song.tracks[t].slots[0].as_ref().unwrap().groove;
        let kept = app.song.tracks[t].frozen.as_ref().unwrap().slots[0].as_ref().unwrap().groove;
        assert_eq!((live, kept), (Some(0), Some(0)), "both now name the groove that was second");
    }

    /// No command removes, moves, edits or adds a clip on a frozen track: its render was made
    /// from its clips and Unfreeze puts them back, so a change was lost or disagreed with the Set.
    /// Each command goes through its App method; the track's slots and arrangement stay as they
    /// were and it isn't armed (#815: block moves and deletes; #838: Capture MIDI and Session
    /// Record; and the other primitives that write clips).
    #[test]
    fn nothing_changes_a_frozen_tracks_clips() {
        let td = crate::test_dir::TestDir::new("frozen-clips");
        let mut app = App::for_tests();
        app.path = Some(td.join("Set.ablecraft"));
        app.view = View::Session;
        let t = midi_with_clip(&mut app);
        let u = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        let col = app.song.tracks[t].color;
        app.song.tracks[t].arrangement.push(crate::model::ArrClip::new(0.0, 4.0, crate::model::Clip::midi("a", col, 4.0)));
        // (a note past the clip's end: something for Crop to cut)
        if let Some(c) = app.song.tracks[t].slots[0].as_mut() {
            c.notes.push(crate::model::Note { pitch: 62, start: 5.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
        app.finish_edit();
        let uid = app.song.tracks[t].uid;
        let look = |app: &App| {
            let tr = &app.song.tracks[t];
            (serde_json::to_string(&tr.slots).unwrap(), serde_json::to_string(&tr.arrangement).unwrap(), tr.arm)
        };
        let before = look(&app);
        let pick = |app: &mut App| {
            app.view = View::Session;
            app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
            app.sel.set_track(TrackRef::Track(t));
        };
        let block = |app: &mut App| {
            app.view = View::Session;
            app.sel.set_slot_block((t, 1), (t, 0));
            app.sel.set_track(TrackRef::Track(t));
        };
        let empty = |app: &mut App| {
            app.view = View::Session;
            app.sel.set_clip(Some(ClipSel::Slot(t, 1)));
            app.sel.set_track(TrackRef::Track(t));
        };
        // (each from the same start: one command's change isn't another's)
        let orig = app.song.tracks[t].clone();
        let run = |name: &str, app: &mut App, f: &dyn Fn(&mut App)| {
            app.song.tracks[t] = orig.clone();
            f(app);
            assert_eq!(look(app), before, "{name} changed the frozen track's clips: {}", app.status);
        };
        // (and to the end of the edit: what a command, the Clip View or a key changed is put back
        // as the edit settles, whatever wrote it - #937)
        let settled = |name: &str, app: &mut App, f: &dyn Fn(&mut App)| {
            app.song.tracks[t] = orig.clone();
            f(app);
            app.changed();
            app.finish_edit();
            assert_eq!(look(app), before, "{name} changed the frozen track's clips: {}", app.status);
        };
        let with_notes = |a: &mut App| {
            pick(a);
            a.sel.set_notes(vec![0]);
        };
        settled("Quantize", &mut app, &|a| {
            with_notes(a);
            a.quantize_selected();
        });
        settled("Deactivate Notes (the 0 key)", &mut app, &|a| {
            with_notes(a);
            a.toggle_notes_active();
        });
        settled("Delete Notes", &mut app, &|a| {
            with_notes(a);
            a.delete_selected_notes();
        });
        settled("Snap to Scale", &mut app, &|a| {
            with_notes(a);
            a.snap_notes_to_scale();
        });
        settled("a Clip View edit (its write-back)", &mut app, &|a| {
            if let Some(c) = a.clip_mut(ClipSel::Slot(t, 0)) {
                c.notes.clear();
                c.name = "edited".into();
            }
        });
        settled("Follow Action Chain", &mut app, &|a| a.follow_action_chain(t, 0));
        settled("Create Fade", &mut app, &|a| {
            a.sel.set_clip(Some(ClipSel::Arr(t, 0)));
            a.create_fade();
        });
        settled("a clip's colour", &mut app, &|a| {
            if let Some(ac) = a.song.tracks[t].arrangement.first_mut() {
                ac.clip.color = [1, 2, 3];
            }
        });
        run("Delete", &mut app, &|a| {
            pick(a);
            a.delete_selected();
        });
        run("Delete of a block", &mut app, &|a| {
            block(a);
            a.delete_selected();
        });
        run("Cut", &mut app, &|a| {
            pick(a);
            a.copy(true);
        });
        run("Cut of one clip of a block", &mut app, &|a| {
            block(a);
            a.copy(true);
        });
        run("Crop", &mut app, &|a| a.crop_session_clip(t, 0));
        run("a dragged clip", &mut app, &|a| a.move_session_clip(ClipDrag { ti: t, s: 0 }, DropTarget::Slot(u, 2), false));
        run("a dragged block", &mut app, &|a| {
            block(a);
            a.move_slot_block(ClipDrag { ti: t, s: 0 }, DropTarget::Slot(u, 2), false);
        });
        run("Capture MIDI", &mut app, &|a| {
            pick(a);
            a.capture_buf = vec![(None, 60, true, 100, 0.0, 0), (None, 60, false, 0, 0.5, 0)];
            a.capture_midi();
        });
        run("Session Record", &mut app, &|a| {
            empty(a);
            a.session_record();
        });
        run("record into a slot", &mut app, &|a| a.record_into_slot(t, 1));
        run("a new MIDI clip", &mut app, &|a| a.new_midi_clip(t, 1));
        run("Insert MIDI Clip in Session", &mut app, &|a| {
            empty(a);
            a.insert_empty_midi_clip();
        });
        run("a new Arrangement MIDI clip", &mut app, &|a| a.arr_new_midi_clip(t, 8.0, 4.0));
        run("Insert MIDI Clip in the Arrangement", &mut app, &|a| {
            a.view = View::Arrange;
            a.sel.set_clip(None);
            a.sel.set_track(TrackRef::Track(t));
            a.insert_empty_midi_clip();
        });
        run("a recorded note", &mut app, &|a| a.record_note(&[uid], 60, 0.0, 8.0, 1.0, 100));
        run("a recorded audio take", &mut app, &|a| a.place_slot_take(uid, 1, (0.0, vec![0.1; 4096]), 48_000.0, 0.0));
        assert!(app.status.contains("frozen"), "it says why: {}", app.status);
        // the notes played for Capture MIDI wait for the next try
        assert_eq!(app.capture_buf.len(), 2);
        // a copy out of a frozen track leaves it as it is, and still lands
        pick(&mut app);
        app.move_session_clip(ClipDrag { ti: t, s: 0 }, DropTarget::Slot(u, 3), true);
        assert_eq!(look(&app), before);
        assert!(app.song.tracks[u].slots[3].is_some(), "the copy landed: {}", app.status);
    }

    /// Separate Stems and Slice to New MIDI Track on a frozen track's clip change nothing:
    /// switching its render off, Unfreeze brought the part back beside the stems (#781).
    #[test]
    fn stems_and_slices_leave_a_frozen_track_alone() {
        let td = crate::test_dir::TestDir::new("stems-frozen");
        let mut app = App::for_tests();
        app.path = Some(td.join("Set.ablecraft"));
        let t = app.song.add_track(TrackKind::Audio, 0);
        let data = Arc::new(crate::model::AudioData::new(8_000.0, vec![(0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()]));
        let mut c = crate::model::Clip::midi("mix", [0, 0, 0], 4.0);
        c.audio = Some(crate::model::AudioRef { path: "mix.wav".into(), data: Some(data) });
        app.song.tracks[t].slots[0] = Some(c);
        app.song.tracks[t].frozen = Some(Box::new(app.song.tracks[t].clone()));
        app.finish_edit();
        let before = app.song.tracks.len();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.separate_stems();
        app.wait_for_stems();
        assert_eq!(app.song.tracks.len(), before, "no stem tracks: {}", app.status);
        assert!(app.song.tracks[t].slots[0].as_ref().unwrap().active, "the render plays on");
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.slice_to_new_midi_track(3);
        assert_eq!(app.song.tracks.len(), before, "no sliced track: {}", app.status);
        assert!(app.status.contains("frozen"), "it says why: {}", app.status);
    }

    /// A stem that can't be written: the original clip plays on, no stem tracks are left, and
    /// the missing stem is named - switched off with a stem missing, that part of the sound was
    /// lost without a word (#754).
    #[test]
    fn a_failed_stem_leaves_the_original_playing() {
        let td = crate::test_dir::TestDir::new("stems-fail");
        let mut app = App::for_tests();
        app.path = Some(td.join("Set.ablecraft"));
        let t = app.song.add_track(TrackKind::Audio, 0);
        let data = Arc::new(crate::model::AudioData::new(8_000.0, vec![(0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()]));
        let mut c = crate::model::Clip::midi("mix", [0, 0, 0], 4.0);
        c.audio = Some(crate::model::AudioRef { path: "mix.wav".into(), data: Some(data) });
        app.song.tracks[t].slots[0] = Some(c);
        app.finish_edit();
        let tracks_before = app.song.tracks.len();
        // the drums stem's file can't be written
        crate::engine::FAIL_RENDER_WRITE.with(|f| *f.borrow_mut() = vec![" Drums.wav".into()]);
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.separate_stems();
        app.wait_for_stems();
        crate::engine::FAIL_RENDER_WRITE.with(|f| f.borrow_mut().clear());
        assert!(app.song.tracks[t].slots[0].as_ref().unwrap().active, "the original plays on");
        assert_eq!(app.song.tracks.len(), tracks_before, "no stem tracks left: {}", app.status);
        assert!(app.status.contains("Drums"), "the missing stem is named: {}", app.status);
    }

    /// A frozen (or bounced) session clip is as loud as it plays: its launch Velocity is in the
    /// render (#1227).
    #[test]
    fn a_frozen_clip_keeps_its_launch_velocity() {
        let frozen = |vel: u8, dev: i8, launch: i16| {
            let td = crate::test_dir::TestDir::new("freeze-1227");
            let mut app = App::for_tests();
            app.song = crate::model::Song::empty();
            app.path = Some(td.join("Set.ablecraft"));
            let t = app.song.add_track(TrackKind::Midi, 0);
            let mut synth = app.song.device("subtractive_synth").unwrap();
            if let Some(i) = synth.info().and_then(|i| i.params.iter().position(|p| p.id.contains("vel"))) {
                synth.params[i] = synth.info().unwrap().params[i].max;
            }
            app.song.tracks[t].devices = vec![synth];
            let mut c = crate::model::Clip::midi("c", [0, 0, 0], 2.0);
            c.notes = vec![Note { pitch: 60, start: 0.0, len: 1.0, vel, prob: 1.0, vel_dev: dev, expr: Default::default(), off: false }];
            c.launch_velocity = launch;
            app.song.tracks[t].slots[0] = Some(c);
            app.finish_edit();
            app.freeze_track(t, true);
            let c = app.song.tracks[t].slots[0].as_ref().expect("the frozen clip");
            c.audio.as_ref().and_then(|a| a.data.as_ref()).unwrap_or_else(|| panic!("rendered: {}", app.status)).ch()[0].clone()
        };
        let peak = |v: &[f32]| v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let (as_played, soft, full) = (frozen(120, 0, -60), frozen(48, 0, 0), frozen(120, 0, 0));
        assert!(peak(&full) > 1.2 * peak(&soft), "the synth hears velocity: {} and {}", peak(&full), peak(&soft));
        assert_eq!(as_played, soft, "120 at -60 % is 48");
        assert_eq!(frozen(100, 20, -50), frozen(50, 10, 0), "its Velocity Range too");
    }

    /// The tempo of a MIDI clock being followed is the engine's at once, not from the next edit on
    /// (#1267).
    #[test]
    fn a_followed_clocks_tempo_is_what_plays() {
        let mut app = App::for_tests();
        app.ext_sync = true;
        app.song.tempo = 90.0;
        app.finish_edit();
        app.sync_engine_now();
        assert_eq!(app.engine.lock().song.tempo, 90.0);
        for k in 0..97u64 {
            let t = 1_000_000 + (k as f64 * 60_000_000.0 / 128.0 / 24.0) as u64;
            app.follow_clock(0, [0xF8, 0, 0], t, t);
        }
        assert!((app.song.tempo - 128.0).abs() < 0.5, "{}", app.song.tempo);
        assert_eq!(app.engine.lock().song.tempo, app.song.tempo, "heard as shown");
    }

    /// A tempo followed from outside while a Set opens, or while the Rename dialog is open, is no
    /// edit: the Set opens and the dialog stays (#1277). An edit still wins over the Set opening.
    #[test]
    fn a_followed_tempo_lets_a_set_open() {
        let ctx = egui::Context::default();
        for edited in [false, true] {
            let mut app = App::for_tests();
            app.song.tempo = 90.0;
            app.finish_edit();
            app.renaming = Some((Rename::Track(TrackRef::Track(0)), "New".into()));
            let windows = |app: &mut App| ctx.clone().run_ui(egui::RawInput::default(), |ui| app.rename_window(ui.ctx())).drop_without_applying_deltas();
            windows(&mut app);
            let (tx, rx) = std::sync::mpsc::channel();
            app.opening = Some(OpeningSet { path: "Big.ablecraft".into(), rx, set_gen: app.set_gen, edits: app.own_edits() });
            app.ext_sync = true;
            for k in 0..97u64 {
                let t = 1_000_000 + (k as f64 * 60_000_000.0 / 128.0 / 24.0) as u64;
                app.follow_clock(0, [0xF8, 0, 0], t, t);
            }
            assert!((app.song.tempo - 128.0).abs() < 0.5, "{}", app.song.tempo);
            windows(&mut app);
            assert!(app.renaming.is_some(), "the Rename dialog stays: {}", app.status);
            if edited {
                app.song.tracks[0].name = "Mine".into();
                app.changed();
                app.finish_edit();
            }
            let mut other = crate::model::Song::empty();
            other.add_track(TrackKind::Midi, 0);
            other.tracks[0].name = "Opened".into();
            tx.send(Ok(Opened::Set(other, vec![]))).unwrap();
            app.poll_opening(&ctx);
            assert_eq!(app.song.tracks[0].name, if edited { "Mine" } else { "Opened" }, "{}", app.status);
        }
    }

    /// A launch quantization no menu offers is held as the Set opens - the Set's, and each clip's
    /// in the slots, the Arrangement, the take lanes and a frozen track's original - so launching a
    /// clip never counts 1e12 bars with the engine stopped (#1254).
    #[test]
    fn a_huge_launch_quantization_is_held_as_the_set_opens() {
        let td = crate::test_dir::TestDir::new("quant-1254");
        for (huge, kept) in [(4e12, crate::model::MAX_QUANT), (-3.0, 0.0), (8.0, 8.0)] {
            let mut app = App::for_tests();
            app.song = crate::model::Song::empty();
            let t = app.song.add_track(TrackKind::Midi, 0);
            let mut c = crate::model::Clip::midi("c", [0, 0, 0], 4.0);
            c.launch_quant = Some(huge);
            app.song.quant = huge;
            let tr = &mut app.song.tracks[t];
            tr.slots[0] = Some(c.clone());
            tr.arrangement = vec![crate::model::ArrClip::new(0.0, 4.0, c.clone())];
            tr.takes = vec![crate::model::TakeLane { clips: tr.arrangement.clone(), ..Default::default() }];
            tr.frozen = Some(Box::new(tr.clone()));
            let p = td.join("Huge.ablecraft");
            std::fs::write(&p, serde_json::to_string(&app.song).unwrap()).unwrap();
            assert!(std::fs::read_to_string(&p).unwrap().contains(&serde_json::to_string(&huge).unwrap()), "the file holds it");
            app.open_path_now(&p);
            let held = |t: &crate::model::Track| -> Vec<Option<f64>> { t.slots.iter().flatten().chain(t.arrangement.iter().map(|a| &a.clip)).chain(t.takes.iter().flat_map(|l| l.clips.iter().map(|a| &a.clip))).map(|c| c.launch_quant).collect() };
            let tr = &app.song.tracks[0];
            assert_eq!((app.song.quant, held(tr), held(tr.frozen.as_ref().expect("frozen"))), (kept, vec![Some(kept); 3], vec![Some(kept); 3]), "{}", app.status);
        }
    }

    /// The crossfader's position is the Set's: dragged it is an edit to undo, saved with the Set,
    /// and another Set brings its own (#1294).
    #[test]
    fn the_crossfader_belongs_to_the_set() {
        let td = crate::test_dir::TestDir::new("xfader-1294");
        let mut app = App::for_tests();
        app.show_xfader = true;
        app.finish_edit();
        let mut h = crate::testui::Harness::new(1400.0, 60.0);
        let mut view = |ui: &mut egui::Ui| app.status_bar(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let r = h.rect_of(egui::Id::new("xfader")).expect("the crossfader");
        h.click(egui::pos2(r.left() + 1.0, r.center().y), false, &mut view);
        drop(view);
        app.finish_edit();
        assert_eq!((app.song.xfader, app.modified), (0.0, true));
        let mut middle = app.song.clone();
        middle.xfader = 0.5;
        assert_eq!(crate::model::describe_change(&middle, &app.song), "Crossfader");
        app.read_engine(10.0);
        assert_eq!(app.engine.lock().xfader, 0.0, "heard");
        app.undo();
        assert_eq!(app.song.xfader, 0.5);
        app.redo();
        let p = td.join("A.ablecraft");
        assert!(app.save_to(p.clone()));
        app.do_action(Pending2::New);
        assert_eq!(app.song.xfader, 0.5, "a new Set starts in the middle");
        app.read_engine(20.0);
        assert_eq!(app.engine.lock().xfader, 0.5);
        app.open_path_now(&p);
        assert_eq!(app.song.xfader, 0.0, "{}", app.status);
        // one saved before had none; one out of range is held
        let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        let song = if v.get("xfader").is_some() { &mut v } else { &mut v["song"] };
        let mut s: crate::model::Song = {
            song.as_object_mut().unwrap().remove("xfader").expect("saved");
            serde_json::from_value(song.clone()).unwrap()
        };
        assert_eq!(s.xfader, 0.5);
        s.xfader = 40.0;
        s.sanitize();
        assert_eq!(s.xfader, 1.0);
    }

    /// A Separate Stems that fails at its last stem puts everything back: a later track named
    /// by its number keeps its name, clips picked on it keep pointing at it, the selected clip
    /// stays, and the stem files already written are deleted (#809: names and picked clips
    /// had moved with the stem tracks inserted before, and only the tracks were taken out).
    #[test]
    fn a_stem_failing_late_puts_names_picks_and_files_back() {
        let td = crate::test_dir::TestDir::new("stems-fail-late");
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        app.path = Some(td.join("Set.ablecraft"));
        let t = app.song.add_track(TrackKind::Audio, 0);
        let b = app.song.add_track(TrackKind::Audio, 1);
        app.song.tracks[b].name = format!("{} Bass", b + 1);
        let data = Arc::new(crate::model::AudioData::new(8_000.0, vec![(0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()]));
        let mut c = crate::model::Clip::midi("mix", [0, 0, 0], 4.0);
        c.audio = Some(crate::model::AudioRef { path: "mix.wav".into(), data: Some(data) });
        app.song.tracks[t].slots[0] = Some(c.clone());
        app.song.tracks[b].arrangement = vec![crate::model::ArrClip::new(0.0, 4.0, c)];
        app.finish_edit();
        let names: Vec<String> = app.song.tracks.iter().map(|t| t.name.clone()).collect();
        // the last stem's file can't be written
        let dir = td.join("Samples").join("Separated");
        let last = crate::stems::STEM_NAMES[crate::stems::STEM_NAMES.len() - 1];
        crate::engine::FAIL_RENDER_WRITE.with(|f| *f.borrow_mut() = vec![format!(" {last}.wav")]);
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.sel.set_multi(vec![(b, 0)]);
        app.separate_stems();
        app.wait_for_stems();
        crate::engine::FAIL_RENDER_WRITE.with(|f| f.borrow_mut().clear());
        assert!(app.status.contains(last), "the failed stem is named: {}", app.status);
        let after: Vec<String> = app.song.tracks.iter().map(|t| t.name.clone()).collect();
        assert_eq!(after, names, "the track names are as they were");
        assert_eq!(app.sel.multi(), &vec![(b, 0)], "the picked clip still points at its track");
        assert_eq!(app.sel.clip(), Some(ClipSel::Slot(t, 0)), "the selected clip stays");
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()).collect();
        assert!(left.is_empty(), "the stems written are deleted: {:?}", left.iter().map(|e| e.path()).collect::<Vec<_>>());
    }

    /// With Start Playback with Tap Tempo on and a 1/x time signature, one tap doesn't start
    /// playback at the old tempo: two taps start it at the tapped one (#414).
    #[test]
    fn tap_to_start_waits_for_a_tempo() {
        let mut app = App::for_tests();
        app.prefs.tap_starts = true;
        app.song.sig_num = 1;
        app.song.tempo = 90.0;
        app.tap_tempo(10.0);
        assert!(!app.engine.lock().playing, "one tap gives no tempo: not started");
        app.tap_tempo(10.5);
        assert!(app.engine.lock().playing, "started on the second tap");
        assert_eq!(app.song.tempo, 120.0, "at the tapped tempo");
    }

    /// Narrow Grid names the grid it lands on as the lanes' corner does: a beat narrowed is
    /// 1/8, not "1/4" (#547).
    #[test]
    fn narrow_grid_names_the_grid_it_lands_on() {
        let mut app = App::for_tests();
        app.arr_fixed = Some(1.0);
        app.arr_grid_step(true);
        assert_eq!(app.arr_fixed, Some(0.5));
        assert_eq!(app.status, format!("Grid: {}", crate::arrange::grid_fraction(0.5)));
        assert_eq!(app.status, "Grid: 1/8");
    }

    /// A recording too long to analyse in one go is refused with a note, not worked on until the
    /// memory runs out or the window seems frozen: Separate Stems (#43), Convert to MIDI (#120).
    #[test]
    fn long_recordings_are_refused_by_stems_and_convert() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        // 11 minutes at 8 kHz, at 120 BPM: 1,320 beats
        let data = Arc::new(crate::model::AudioData::new(8_000.0, vec![vec![0.1; 8_000 * 660]]));
        let mut c = crate::model::Clip::midi("long", [0, 0, 0], 1_320.0);
        c.audio = Some(crate::model::AudioRef { path: "long.wav".into(), data: Some(data) });
        c.warp = false;
        app.song.tempo = 120.0;
        app.song.tracks[t].slots[0] = Some(c);
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        let tracks = app.song.tracks.len();
        app.separate_stems();
        app.wait_for_stems();
        assert!(app.status.contains("minutes"), "{}", app.status);
        assert_eq!(app.song.tracks.len(), tracks, "no stems made");
        app.status.clear();
        app.convert_to_midi("melody");
        assert!(app.status.contains("minutes"), "{}", app.status);
        assert_eq!(app.song.tracks.len(), tracks, "no MIDI track made");
    }

    /// Opening a Set whose samples are on another computer: those aren't opened, and the note
    /// counts each sample once (#326) and says "64 or more" past the list's 64 (#341). Windows
    /// only: elsewhere `\\server\share` paths aren't network paths (`library::is_network_path`).
    #[cfg(windows)]
    #[test]
    fn samples_on_another_computer_are_counted_right() {
        let dir = crate::test_dir::TestDir::new("refused");
        let opened = |paths: &[String], name: &str| -> String {
            let mut app = App::for_tests();
            let t = app.song.add_track(TrackKind::Audio, 0);
            for (k, path) in paths.iter().enumerate() {
                let mut c = crate::model::Clip::midi("s", [0, 0, 0], 4.0);
                c.audio = Some(crate::model::AudioRef { path: path.clone(), data: None });
                app.song.tracks[t].arrangement.push(crate::model::ArrClip::new(k as f64 * 4.0, 4.0, c));
            }
            app.finish_edit();
            let p = dir.join(name);
            app.write_set(&p).unwrap();
            let mut other = App::for_tests();
            other.open_path_now(&p);
            other.status.clone()
        };
        let one = opened(&vec![r"\\nas-test\share\loop.wav".to_string(); 3], "one.ablecraft");
        let many = opened(&(0..70).map(|k| format!(r"\\nas-test\share\k{k}.wav")).collect::<Vec<_>>(), "many.ablecraft");
        assert!(one.contains(" 1 sample(s) on another computer"), "{one}");
        assert!(many.contains("64 or more sample(s)"), "{many}");
    }

    /// Freezing a track again writes a new render: the file an earlier undo step or copy points
    /// to is kept as it was (#400).
    #[test]
    fn each_freeze_writes_its_own_render() {
        let dir = crate::test_dir::TestDir::new("freeze");
        let mut app = App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        let t = app.song.add_track(TrackKind::Midi, 0);
        let synth = app.song.device("subtractive_synth").unwrap();
        app.song.tracks[t].devices = vec![synth];
        let mut c = crate::model::Clip::midi("c", [0, 0, 0], 4.0);
        c.notes.push(crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.song.tracks[t].arrangement.push(crate::model::ArrClip::new(0.0, 4.0, c));
        app.finish_edit();
        let render = |app: &App| app.song.tracks[t].arrangement.first().and_then(|a| a.clip.audio.as_ref()).map(|a| a.path.clone());
        app.freeze_track(t, true);
        let first = render(&app).expect("frozen to audio");
        app.unfreeze_track(t);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.freeze_track(t, true);
        let second = render(&app).expect("frozen again");
        let both = std::path::Path::new(&first).exists() && std::path::Path::new(&second).exists();
        // (once no undo step or the Set uses them, both are deleted at exit - #475)
        let made = app.renders_made.clone();
        app.unfreeze_track(t);
        app.undo.clear();
        app.redo.clear();
        let gone = app.sweep_renders();
        let left = std::path::Path::new(&first).exists() || std::path::Path::new(&second).exists();
        assert_ne!(first, second, "a new file for the new render");
        assert!(both);
        assert_eq!(made, vec![first.clone(), second.clone()], "each render kept track of");
        assert_eq!((gone, left), (2, false), "unused renders deleted");
    }

    /// A clip tool's notes are only ones the clip has, each once: a selection kept from before
    /// notes were deleted can't make a tool index past the end (#53).
    #[test]
    fn tools_get_only_notes_the_clip_has() {
        let mut app = App::for_tests();
        let mut c = crate::model::Clip::midi("c", [0, 0, 0], 4.0);
        for k in 0..2 {
            c.notes.push(crate::model::Note { pitch: 60, start: k as f64, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        app.sel.set_notes(vec![5, 1, 1]);
        assert_eq!(app.target_notes(&c), vec![1]);
    }

    /// Import MIDI File refuses a file with more parts than it makes tracks for (#151), and in a
    /// Set with no scenes it adds one, so the imported clip has a row to stay in (#387).
    #[test]
    fn midi_import_is_bounded_and_keeps_its_clips() {
        let dir = crate::test_dir::TestDir::new("midi-import");
        // a type 1 file of 100 tracks, one note each
        let mut many = b"MThd\0\0\0\x06\0\x01\0\x64\0\x60".to_vec();
        for _ in 0..100 {
            let ev = [0x00, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
            many.extend_from_slice(b"MTrk");
            many.extend_from_slice(&(ev.len() as u32).to_be_bytes());
            many.extend_from_slice(&ev);
        }
        std::fs::write(dir.join("many.mid"), &many).unwrap();
        let mut c = crate::model::Clip::midi("one", [0, 0, 0], 4.0);
        c.notes.push(crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        std::fs::write(dir.join("one.mid"), crate::midifile::write(&c, 120.0, (4, 4)).unwrap()).unwrap();
        let mut app = App::for_tests();
        let tracks = app.song.tracks.len();
        app.import_midi_path(&dir.join("many.mid"));
        assert_eq!(app.song.tracks.len(), tracks, "refused: {}", app.status);
        assert!(app.status.contains("up to 64"), "{}", app.status);
        app.view = View::Session;
        app.song.scenes.clear();
        app.song.fix();
        app.finish_edit();
        app.import_midi_path(&dir.join("one.mid"));
        app.finish_edit();
        assert_eq!(app.song.scenes.len(), 1);
        assert!(app.song.tracks.iter().any(|t| t.slots.first().is_some_and(|s| s.as_ref().is_some_and(|c| !c.notes.is_empty()))), "the clip stays");
    }

    /// A three-part MIDI file imported with track 2 selected: Drums, Bass and Lead come after it
    /// in the file's order, and Drums is selected - each part landed above the ones before, in
    /// reverse, with the last selected (#851).
    #[test]
    fn a_multi_part_midi_import_keeps_the_files_order() {
        let dir = crate::test_dir::TestDir::new("midi-parts");
        let mut file = b"MThd\0\0\0\x06\0\x01\0\x03\0\x60".to_vec();
        for (name, pitch) in [("Drums", 36u8), ("Bass", 40), ("Lead", 72)] {
            let mut ev = vec![0x00, 0xFF, 0x03, name.len() as u8];
            ev.extend_from_slice(name.as_bytes());
            ev.extend_from_slice(&[0x00, 0x90, pitch, 100, 0x60, 0x80, pitch, 0, 0x00, 0xFF, 0x2F, 0x00]);
            file.extend_from_slice(b"MTrk");
            file.extend_from_slice(&(ev.len() as u32).to_be_bytes());
            file.extend_from_slice(&ev);
        }
        std::fs::write(dir.join("parts.mid"), &file).unwrap();
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        for k in 0..3 {
            app.song.add_track(TrackKind::Midi, k);
        }
        app.song.fix();
        app.view = View::Arrange;
        app.sel.set_track(TrackRef::Track(1));
        app.finish_edit();
        app.import_midi_path(&dir.join("parts.mid"));
        let names: Vec<&str> = app.song.tracks[2..5].iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["Drums", "Bass", "Lead"], "{}", app.status);
        assert!(app.sel.track() == TrackRef::Track(2), "the first part is selected");
    }

    /// The Cycle 8 review's case of #851: the first track selected, a 3-part file (Piano, Bass,
    /// Drums), in the Session and the Arrangement, with and without a default MIDI track saved:
    /// the parts land after it in the file's order, the first part selected.
    #[test]
    fn a_multi_part_import_after_the_first_track_keeps_the_order() {
        let td = crate::test_dir::TestDir::new("midi-parts-851");
        let mut file = b"MThd\0\0\0\x06\0\x01\0\x03\0\x60".to_vec();
        for (name, pitch) in [("Piano", 60u8), ("Bass", 40), ("Drums", 36)] {
            let mut ev = vec![0x00, 0xFF, 0x03, name.len() as u8];
            ev.extend_from_slice(name.as_bytes());
            ev.extend_from_slice(&[0x00, 0x90, pitch, 100, 0x60, 0x80, pitch, 0, 0x00, 0xFF, 0x2F, 0x00]);
            file.extend_from_slice(b"MTrk");
            file.extend_from_slice(&(ev.len() as u32).to_be_bytes());
            file.extend_from_slice(&ev);
        }
        std::fs::write(td.join("parts.mid"), &file).unwrap();
        for view in [View::Session, View::Arrange] {
            for default_track in [false, true] {
                let mut app = App::for_tests();
                if default_track {
                    let mut d = crate::model::Track::new(1, "1 MIDI", TrackKind::Midi, [0, 0, 0]);
                    d.devices = vec![app.song.device("subtractive_synth").unwrap()];
                    app.prefs.default_midi_track = Some(serde_json::to_string(&d).unwrap());
                }
                app.view = view;
                let first = app.song.tracks[0].uid;
                app.sel.set_track(TrackRef::Track(0));
                app.finish_edit();
                app.import_midi_path(&td.join("parts.mid"));
                let at = app.song.tracks.iter().position(|t| t.uid == first).unwrap();
                let names: Vec<&str> = app.song.tracks[at + 1..at + 4].iter().map(|t| t.name.as_str()).collect();
                assert_eq!(names, vec!["Piano", "Bass", "Drums"], "Session {}, default track {default_track}: {}", view == View::Session, app.status);
                assert_eq!(app.sel.track(), TrackRef::Track(at + 1), "the first part selected");
            }
        }
    }

    /// A name of a million letters in a MIDI file is cut as it is read - it became the track's and
    /// the clip's, once for every channel, and the views lay out every name each frame - and so are
    /// the names in a Live Set (#1230).
    #[test]
    fn a_huge_name_in_a_file_is_cut() {
        let td = crate::test_dir::TestDir::new("midi-1230");
        // (its length as MIDI writes it: seven bits a byte, 1,048,576)
        let mut ev = vec![0x00, 0xFF, 0x03, 0xC0, 0x80, 0x00];
        ev.extend(std::iter::repeat_n(b'n', 1 << 20));
        for ch in 0..3u8 {
            ev.extend_from_slice(&[0x00, 0x90 | ch, 60, 100, 0x60, 0x80 | ch, 60, 0]);
        }
        ev.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
        let mut file = b"MThd\0\0\0\x06\0\x01\0\x01\0\x60MTrk".to_vec();
        file.extend_from_slice(&(ev.len() as u32).to_be_bytes());
        file.extend_from_slice(&ev);
        std::fs::write(td.join("long.mid"), &file).unwrap();
        for view in [View::Session, View::Arrange] {
            let mut app = App::for_tests();
            app.song = crate::model::Song::empty();
            app.view = view;
            app.finish_edit();
            app.import_midi_path(&td.join("long.mid"));
            let clips = |t: &crate::model::Track| -> Vec<String> { t.slots.iter().flatten().chain(t.arrangement.iter().map(|a| &a.clip)).map(|c| c.name.clone()).collect() };
            let names: Vec<String> = app.song.tracks.iter().filter(|t| !clips(t).is_empty()).flat_map(|t| clips(t).into_iter().chain([t.name.clone()])).collect();
            assert_eq!(names.len(), 6, "a track and a clip for each channel: {}", app.status);
            assert!(names.iter().all(|n| (200..=260).contains(&n.chars().count())), "{:?}", names.iter().map(String::len).collect::<Vec<_>>());
        }
    }

    /// `live_state` counts bars from 0, as `add_clip`, `transport` and `set_info` take them: the
    /// Set's start is bar 0, and the loop's start bar too (#365).
    #[test]
    fn live_state_counts_bars_from_zero() {
        let mut app = App::for_tests();
        app.song.loop_start = 8.0;
        app.finish_edit();
        // (live_state reads the frame's view of the engine, `rv`, not the engine under its lock)
        app.rv.beat = 0.0;
        let st = app.live_state();
        assert_eq!(st["bar"].as_f64(), Some(0.0), "{st}");
        assert_eq!(st["beat_in_bar"].as_f64(), Some(1.0));
        assert_eq!(st["loop"]["start_bar"].as_f64(), Some(2.0), "the loop at beat 8 starts at bar 2 counted from 0");
        app.rv.beat = 5.0;
        assert_eq!(app.live_state()["bar"].as_f64(), Some(1.0));
    }

    /// Rack edits keep the chain rules: Ungroup refuses to stack instruments or to put notes on
    /// an audio track, and says when the chains' mix goes (#404); Extract Chain makes a track
    /// only from a regular track (#74), a MIDI one for MIDI effects, and keeps a chain of two
    /// instruments (#422); deleting a chain above the picked one keeps the pick (#296).
    #[test]
    fn rack_edits_keep_the_chain_rules() {
        let mut app = App::for_tests();
        fn dev(app: &mut App, k: &str) -> crate::model::Device {
            app.song.device(k).unwrap()
        }
        let chain = |name: &str, devices: Vec<crate::model::Device>| crate::model::Chain { name: name.into(), devices, ..Default::default() };
        // Ungroup: two synths in a layered rack stay racked
        let m = app.song.add_track(TrackKind::Midi, 0);
        let (s1, s2) = (dev(&mut app, "subtractive_synth"), dev(&mut app, "duo_synth"));
        let mut rack = dev(&mut app, "rack");
        rack.chains = vec![chain("A", vec![s1]), chain("B", vec![s2])];
        app.song.tracks[m].devices = vec![rack.clone()];
        assert!(app.song.tracks[m].ungroup_rack(0).is_err());
        assert_eq!(app.song.tracks[m].devices.len(), 1, "the rack stays");
        // ...an arpeggiator on an audio track too
        let a = app.song.add_track(TrackKind::Audio, 0);
        let arp = dev(&mut app, "midi_arp");
        let mut fx_rack = dev(&mut app, "rack");
        fx_rack.chains = vec![chain("Arp", vec![arp])];
        app.song.tracks[a].devices = vec![fx_rack];
        assert!(app.song.tracks[a].ungroup_rack(0).is_err());
        // ...and one synth with a chain turned down comes out, with a note that the mix is gone
        rack.chains.truncate(1);
        rack.chains[0].vol_db = -6.0;
        let m = app.song.tracks.iter().position(|t| t.kind == TrackKind::Midi && t.devices.len() == 1 && t.devices[0].is_rack()).unwrap();
        app.song.tracks[m].devices = vec![rack.clone()];
        assert!(app.song.tracks[m].ungroup_rack(0).unwrap().is_some_and(|n| n.contains("volume")));
        assert!(app.song.tracks[m].devices[0].is_instrument());
        // ...two effect chains side by side at default levels come out in series, with a word
        // about it (#615); one plain chain comes out without one
        let (sat, verb) = (dev(&mut app, "saturator"), dev(&mut app, "room_reverb"));
        let mut par = dev(&mut app, "rack");
        par.chains = vec![chain("1", vec![sat.clone()]), chain("2", vec![verb])];
        app.song.tracks[a].devices = vec![par.clone()];
        assert!(app.song.tracks[a].ungroup_rack(0).unwrap().is_some_and(|n| n.contains("one after another")));
        assert_eq!(app.song.tracks[a].devices.len(), 2);
        par.chains = vec![chain("1", vec![sat.clone()])];
        par.chains[0].key_lo = 36;
        app.song.tracks[a].devices = vec![par.clone()];
        assert!(app.song.tracks[a].ungroup_rack(0).unwrap().is_some_and(|n| n.contains("zones")), "a key zone is said to go");
        par.chains = vec![chain("1", vec![sat])];
        app.song.tracks[a].devices = vec![par];
        assert_eq!(app.song.tracks[a].ungroup_rack(0), Ok(None), "nothing lost, nothing said");
        // ...a synth in one chain and an arpeggiator in the next would land after the synth,
        // where it changes no note: the rack stays (#664); in front of it, it comes out
        let mut layered = dev(&mut app, "rack");
        let (s1, arp) = (dev(&mut app, "subtractive_synth"), dev(&mut app, "midi_arp"));
        layered.chains = vec![chain("Synth", vec![s1.clone()]), chain("Arp", vec![arp.clone()])];
        app.song.tracks[m].devices = vec![layered.clone()];
        assert!(app.song.tracks[m].ungroup_rack(0).is_err(), "a MIDI effect after the instrument");
        assert!(app.song.tracks[m].devices[0].is_rack(), "the rack stays");
        layered.chains = vec![chain("Arp", vec![arp]), chain("Synth", vec![s1])];
        app.song.tracks[m].devices = vec![layered];
        assert!(app.song.tracks[m].ungroup_rack(0).is_ok());
        assert_eq!(app.song.tracks[m].devices.len(), 2, "arpeggiator, then synth");
        // Extract Chain from a return: nothing made, the chain stays
        app.song.add_return();
        app.finish_edit();
        let tracks = app.song.tracks.len();
        app.sel.set_track(TrackRef::Return(0));
        let verb = dev(&mut app, "room_reverb");
        assert!(!app.extract_chain(chain("Verb", vec![verb]), Default::default()));
        assert_eq!(app.song.tracks.len(), tracks);
        // from a track: MIDI effects make a MIDI track; two instruments stay in the rack
        app.sel.set_track(TrackRef::Track(0));
        let notes = vec![dev(&mut app, "midi_arp"), dev(&mut app, "midi_chord")];
        assert!(app.extract_chain(chain("Notes", notes), Default::default()));
        assert_eq!(app.song.tracks[1].kind, TrackKind::Midi);
        let two = vec![dev(&mut app, "subtractive_synth"), dev(&mut app, "duo_synth")];
        assert!(!app.extract_chain(chain("Two", two), Default::default()));
        // a chain above the picked one deleted: the same chain stays picked
        let mut r = dev(&mut app, "rack");
        r.chains = vec![chain("A", vec![]), chain("B", vec![]), chain("C", vec![]), chain("D", vec![])];
        r.sel_chain = 2;
        r.remove_chain(0);
        assert_eq!(r.chains[r.sel_chain].name, "C");
    }

    /// Saving a Set with no hosted plug-ins doesn't wait for the audio lock: an autosave while
    /// the audio thread holds it goes straight on (#68).
    #[test]
    fn saving_doesnt_wait_for_the_audio_lock() {
        let app = App::for_tests();
        let rt = app.engine.rt.clone();
        let (held_tx, held) = std::sync::mpsc::channel();
        let holder = std::thread::spawn(move || {
            let _g = rt.lock();
            held_tx.send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1500));
        });
        held.recv().unwrap();
        let t0 = std::time::Instant::now();
        let saved = app.set_json();
        let took = t0.elapsed();
        holder.join().unwrap();
        assert!(saved.is_ok());
        assert!(took < std::time::Duration::from_millis(700), "the save waited {took:?} for the audio lock");
    }

    /// A hosted plug-in that isn't running here (not installed on this machine, hosting off)
    /// keeps the state it was saved with when the Set is saved again (#258).
    #[test]
    fn a_plugin_not_running_here_keeps_its_state() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let mut d = app.song.device("gain").unwrap();
        d.kind = "vst3:not-installed-here".into();
        d.state = Some(vec![1, 2, 3, 4]);
        app.song.tracks[t].devices.push(d);
        let json = app.set_json().unwrap();
        let back: Song = serde_json::from_str(&json).unwrap();
        assert_eq!(back.tracks[t].devices[0].state.as_deref(), Some(&[1u8, 2, 3, 4][..]), "its state is kept");
    }

    /// A Set file dropped on the window with unsaved changes asks "Save changes?" first, as
    /// File > Open does, rather than opening at once (#158); and a menu action queued for after
    /// the frame doesn't run on a newly opened Set (#328).
    #[test]
    fn a_dropped_set_asks_before_it_opens() {
        let mut app = App::for_tests();
        // (as in a window: the question is asked; pictures never ask)
        app.screenshot = None;
        app.prefs.ask_save_on_close = true;
        app.song.tracks[0].name = "1 Unsaved work".into();
        app.changed();
        app.finish_edit();
        assert!(app.modified);
        let ctx = egui::Context::default();
        let raw = egui::RawInput { dropped_files: vec![Arc::new(crate::testui::Dropped(std::env::temp_dir().join("elsewhere.ablecraft")))], ..Default::default() };
        let c = ctx.clone();
        ctx.run_ui(raw, |_| app.handle_drop(&c)).drop_without_applying_deltas();
        assert!(matches!(app.pending, Some(Pending2::OpenPath(_))), "asked first");
        assert_eq!(app.song.tracks[0].name, "1 Unsaved work", "nothing replaced yet");
        // a track menu's Delete queued in that frame doesn't reach the Set opened next
        app.later.push(Box::new(|a: &mut App| a.song.tracks.clear()));
        app.replace_song(Song::default_set(), None);
        assert!(app.later.is_empty());
    }

    /// The Rename dialog closes, renaming nothing, when the Set changes under it: OK can't name
    /// whatever moved into its target's place (#81).
    #[test]
    fn rename_closes_when_the_set_changes() {
        let mut app = App::for_tests();
        let ctx = egui::Context::default();
        let c = ctx.clone();
        app.renaming = Some((Rename::Track(TrackRef::Track(0)), "Renamed".into()));
        ctx.run_ui(egui::RawInput::default(), |_| app.rename_window(&c)).drop_without_applying_deltas();
        assert!(app.renaming.is_some(), "open");
        // an assistant's edit (or an undo) moves the tracks meanwhile
        app.song.add_track(TrackKind::Audio, 0);
        app.changed();
        app.finish_edit();
        ctx.run_ui(egui::RawInput::default(), |_| app.rename_window(&c)).drop_without_applying_deltas();
        assert!(app.renaming.is_none(), "closed");
        assert!(app.song.tracks.iter().all(|t| t.name != "Renamed"));
    }

    /// A rack's Auto Select moving the shown chain as notes play is no edit: the Set and the last
    /// kept step agree, so no undo step comes of it and the Set isn't marked unsaved (#79).
    #[test]
    fn auto_select_adds_no_undo_step() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Low".into(), ..Default::default() }, crate::model::Chain { name: "High".into(), ..Default::default() }];
        let uid = rack.uid;
        app.song.tracks[t].devices = vec![rack];
        app.changed();
        app.finish_edit();
        app.modified = false;
        let steps = app.undo.len();
        for ci in [1, 0, 1] {
            app.show_playing_chain(uid, ci);
            app.finish_edit();
        }
        assert_eq!(app.song.tracks[t].devices[0].sel_chain, 1, "the list follows");
        assert_eq!(app.committed.tracks[t].devices[0].sel_chain, 1, "and the kept step with it");
        assert_eq!(app.undo.len(), steps, "no undo steps");
        assert!(!app.modified);
    }

    /// The track keys, solo and arm with a return or Main picked (#383, #388, #275, #276).
    #[test]
    fn track_keys_solo_and_arm_from_returns_and_main() {
        let mut app = App::for_tests();
        for k in 0..3 {
            app.song.add_track(TrackKind::Audio, k);
        }
        app.song.add_return();
        app.finish_edit();
        app.sel.set_track(TrackRef::Return(0));
        app.sel.set_device(Some(2));
        app.select_neighbor_track(1);
        assert_eq!(app.sel.track(), TrackRef::Track(0), "down from a return: the first track");
        assert_eq!(app.sel.device(), None, "the old device number goes");
        app.sel.set_track(TrackRef::Master);
        app.select_neighbor_track(-1);
        assert_eq!(app.sel.track(), TrackRef::Track(app.song.tracks.len() - 1), "up from Main: the last track");
        // solo: a return's solo goes when a track is soloed; Main has none
        app.song.returns[0].solo = true;
        app.sel.set_track(TrackRef::Track(0));
        app.solo_selected();
        assert!(app.song.tracks[0].solo && !app.song.returns[0].solo);
        app.finish_edit();
        app.sel.set_track(TrackRef::Master);
        app.solo_selected();
        assert!(!app.dirty, "nothing to solo on Main");
        // arm on a return: nothing changes, no undo step
        let steps = app.undo.len();
        app.sel.set_track(TrackRef::Return(0));
        app.arm_selected();
        app.finish_edit();
        assert_eq!(app.undo.len(), steps);
    }

    /// Edit MIDI Map and Edit Key Map toggle like their keys, one mode at a time, without
    /// opening Settings (#179, #420).
    #[test]
    fn map_modes_toggle_one_at_a_time() {
        let mut app = App::for_tests();
        let ctx = egui::Context::default();
        app.key_map_mode = true;
        app.run_command(&ctx, "options.midi_map");
        assert!(app.midi_map_mode && !app.key_map_mode && !app.show_prefs);
        app.run_command(&ctx, "options.key_map");
        assert!(app.key_map_mode && !app.midi_map_mode);
        app.run_command(&ctx, "options.key_map");
        assert!(!app.key_map_mode && !app.show_prefs, "off again, Settings not opened");
    }

    /// Enter launches a slot only in the Session View (#440); Space is free when another Play key
    /// is chosen (#441); Insert Silence runs only in the Arrangement (#445).
    #[test]
    fn keys_and_commands_act_only_where_they_belong() {
        let mut app = App::for_tests();
        let ctx = egui::Context::default();
        let t = midi_with_clip(&mut app);
        let uid = app.song.tracks[t].uid;
        {
            let s = app.song.clone();
            let mut rt = app.engine.lock();
            rt.sync(&s);
            rt.playing = true;
        }
        app.view = View::Arrange;
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        assert!(!app.run_command(&ctx, "session.launch_selected"), "reported as not done (#496)");
        assert!(app.engine.lock().tracks.get(&uid).is_some_and(|tr| tr.queued.is_none()), "not launched from the Arrangement");
        // (commands with nothing to act on say so)
        assert!(!app.run_command(&ctx, "edit.ungroup"), "no group picked");
        assert!(!app.run_command(&ctx, "create.fade"), "no audio clip picked");
        app.view = View::Session;
        app.run_command(&ctx, "session.launch_selected");
        assert!(app.engine.lock().tracks.get(&uid).is_some_and(|tr| tr.queued.is_some()), "launched from the Session View");
        app.prefs.key_play = "F5".into();
        assert!(!app.key_command(&ctx, egui::Key::Space, &egui::Modifiers::NONE), "Space is free");
        // a clip at beat 8 and a time selection before it: silence would move the clip
        let col = app.song.tracks[t].color;
        app.song.tracks[t].arrangement.push(crate::model::ArrClip::new(8.0, 4.0, crate::model::Clip::midi("a", col, 4.0)));
        app.arr_sel = Some((0.0, 4.0, t, t));
        app.finish_edit();
        app.view = View::Session;
        app.run_command(&ctx, "edit.insert_silence");
        assert_eq!(app.song.tracks[t].arrangement[0].start, 8.0, "no silence inserted from the Session View");
        app.view = View::Arrange;
        app.run_command(&ctx, "edit.insert_silence");
        assert_eq!(app.song.tracks[t].arrangement[0].start, 12.0, "in the Arrangement it is");
    }

    /// Deleting a device takes its lanes and modulator targets (#72); Paste Device keeps the
    /// chain rules (#284); hot-swap takes only a device of the same kind (#70) and is off once
    /// another Set comes in (#163).
    #[test]
    fn device_edits_keep_the_chain_whole() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Audio, 0);
        let eq = app.song.device("eq_three").unwrap();
        let eu = eq.uid;
        let mut lfo = app.song.device("mod_lfo").unwrap();
        lfo.mod_target = Some((eu, 0));
        app.song.tracks[a].devices = vec![lfo, eq];
        app.song.tracks[a].auto.push(crate::model::AutoLane { target: crate::model::AutoTarget::Device { dev: eu, param: 0 }, points: vec![], unlinked: 0.0 });
        app.finish_edit();
        // hot-swap the EQ for a synth: refused
        app.hot_swap = Some(eu);
        let synth = app.song.device("subtractive_synth").unwrap();
        assert!(app.hot_swap_with(synth));
        assert_eq!(app.song.tracks[a].devices[1].uid, eu, "the EQ stays");
        // paste an arpeggiator onto the audio track: refused
        app.clipboard = Some(Clipboard::Device(app.song.device("midi_arp").unwrap()));
        app.sel.set_track(TrackRef::Track(a));
        app.paste();
        assert_eq!(app.song.tracks[a].devices.len(), 2);
        // delete the EQ
        app.sel.set_clip(None);
        app.head_sel_at = None;
        app.sel.set_device(Some(1));
        app.delete_selected();
        assert_eq!(app.song.tracks[a].devices.len(), 1);
        assert!(app.song.tracks[a].auto.is_empty() && app.song.tracks[a].devices[0].mod_target.is_none());
        // another Set: hot-swap off
        app.replace_song(crate::model::Song::empty(), None);
        assert!(app.hot_swap.is_none());
    }

    /// Duplicate Time moves the time selection it took its range from, and leaves the loop
    /// brace (#409); Copy to Arrangement during a count-in lands at bar 1, not before it (#411).
    #[test]
    fn time_edits_and_copies_land_where_they_should() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        app.song.loop_start = 0.0;
        app.song.loop_len = 16.0;
        app.arr_sel = Some((32.0, 40.0, t, t));
        app.time_edit("duplicate");
        assert_eq!(app.song.loop_start, 0.0, "the loop brace stays");
        assert_eq!(app.arr_sel.map(|s| (s.0, s.1)), Some((40.0, 48.0)), "the time selection moves on");
        app.finish_edit();
        app.rv.beat = -4.0;
        let before = app.song.tracks[t].arrangement.len();
        app.clip_to_arrangement(t, 0);
        let placed = app.song.tracks[t].arrangement.len() - 1;
        assert_eq!(placed, before);
        assert!(app.song.tracks[t].arrangement[placed].start >= 0.0, "not before the song start");
    }

    /// Edit > Delete from the real menu bar, with the whole window drawn: notes left selected in
    /// a clip, then another clip clicked - that clip goes, not a note of it (#318); working in the
    /// note editor, the selected note goes and the clip stays (#261).
    #[test]
    fn edit_delete_from_the_menu_bar_deletes_what_was_picked_last() {
        use crate::testui::Harness;
        let mut app = App::for_tests();
        app.view = View::Session;
        let t = midi_with_clip(&mut app);
        let uid = app.song.tracks[t].uid;
        let second = app.song.tracks[t].slots[0].clone();
        app.song.tracks[t].slots[1] = second;
        app.song.tracks[t].slots[0].as_mut().unwrap().notes.push(crate::model::Note { pitch: 64, start: 1.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.finish_edit();
        let mut h = Harness::new(1600.0, 1000.0);
        let mut frame = eframe::Frame::_new_kittest();
        let mut view = |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        // a note picked in the first clip's editor
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.sel.set_editor(Some(ClipSel::Slot(t, 0)));
        app.sel.set_notes(vec![0]);
        app.detail = DetailMode::Clip;
        app.show_detail = true;
        app.pr_focus = true;
        let mut view = |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        assert_eq!(app.sel.notes(), &vec![0], "a note is selected in the first clip");
        // the clip in the next scene, then Edit > Delete
        let slot = h.rect_of(egui::Id::new(("slot", uid, 1usize))).expect("the second clip");
        let mut view = |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame);
        h.click(slot.center(), false, &mut view);
        drop(view);
        assert_eq!(app.sel.clip(), Some(ClipSel::Slot(t, 1)), "the second clip is picked");
        assert!(app.sel.notes().is_empty(), "picking it let go of the first clip's notes");
        // (and should a pick ever be left over in the clip now shown - the case Edit > Delete's
        // own check is for - with the note editor not in use, the menu still takes the clip)
        app.sel.set_editor(Some(ClipSel::Slot(t, 1)));
        app.sel.set_notes(vec![0]);
        app.pr_focus = false;
        // (the entry with its keys as this system writes them: "Del" here, "⌦" on macOS)
        let delete = format!("Delete {}", crate::commands::keys("edit.delete"));
        let mut view = |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame);
        assert!(h.click_label("Edit", &mut view), "the menu bar shows Edit: {:?}", h.labels());
        assert!(h.click_label(&delete, &mut view), "the Edit menu shows Delete: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        assert!(app.song.tracks[t].slots[1].is_none(), "the clip picked last went: {:?}", app.song.tracks[t].slots[1].as_ref().map(|c| c.notes.len()));
        let notes = app.song.tracks[t].slots[0].as_ref().expect("the clip stays").notes.len();
        assert_eq!(notes, 2, "the notes left selected stay");
        // working in the note editor (#261): the selected note goes, the clip stays
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.sel.set_editor(Some(ClipSel::Slot(t, 0)));
        app.sel.set_notes(vec![1]);
        app.detail = DetailMode::Clip;
        app.show_detail = true;
        app.pr_focus = true;
        let mut view = |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame);
        h.frame(vec![], &mut view);
        assert!(h.click_label("Edit", &mut view), "the menu bar shows Edit: {:?}", h.labels());
        assert!(h.click_label(&delete, &mut view), "the Edit menu shows Delete: {:?}", h.labels());
        h.frame(vec![], &mut view);
        drop(view);
        let c = app.song.tracks[t].slots[0].as_ref().expect("the clip stays");
        assert_eq!(c.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), vec![60], "only the selected note went");
    }

    /// The clip panel's Stretch ×2 and /2 with no note selected stretch the whole clip: its
    /// loop start, start and end markers and envelope points move with the notes (#171).
    #[test]
    fn stretching_a_clip_takes_its_loop_and_markers_along() {
        use crate::model::{AutoLane, AutoPoint, AutoTarget};
        use crate::testui::Harness;
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.sel.set_notes(vec![]);
        let mut nc = app.song.tracks[t].slots[0].clone().unwrap();
        nc.length = 8.0;
        nc.looping = true;
        nc.loop_start = 4.0;
        nc.start_marker = 2.0;
        nc.end_marker = 8.0;
        nc.notes[0].start = 4.0;
        nc.envelopes = vec![AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 4.0, value: 0.5, curve: 0.0 }, AutoPoint { beat: 6.0, value: 1.0, curve: 0.0 }], unlinked: 0.0 }];
        // (the panel alone, tall enough to show every section without scrolling)
        let mut h = Harness::new(320.0, 4000.0);
        let press = |h: &mut Harness, app: &mut App, nc: &mut crate::model::Clip, id: &str| {
            let area = h.area;
            let mut changed = false;
            let mut view = |ui: &mut egui::Ui| app.clip_panel(ui, area, nc, &mut changed);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            let r = h.rect_of(egui::Id::new(id)).unwrap_or_else(|| panic!("the clip panel shows {id}"));
            h.click(r.center(), false, &mut view);
            drop(view);
            assert!(changed, "{id} edits the clip");
        };
        press(&mut h, &mut app, &mut nc, "cp_x2");
        assert_eq!((nc.notes[0].start, nc.length), (8.0, 16.0), "the notes and length doubled");
        assert_eq!((nc.loop_start, nc.start_marker, nc.end_marker), (8.0, 4.0, 16.0), "the loop and markers went with them");
        assert_eq!(nc.envelopes[0].points.iter().map(|p| p.beat).collect::<Vec<_>>(), vec![8.0, 12.0], "and the envelope");
        press(&mut h, &mut app, &mut nc, "cp_d2");
        assert_eq!((nc.notes[0].start, nc.length, nc.loop_start, nc.start_marker, nc.end_marker), (4.0, 8.0, 4.0, 2.0, 8.0), "/2 puts it all back");
        assert_eq!(nc.envelopes[0].points.iter().map(|p| p.beat).collect::<Vec<_>>(), vec![4.0, 6.0]);
    }

    /// Stretch x2 and /2 with notes picked stretch them where they are, from the first of them; the
    /// clip and its other notes stay (#1395).
    #[test]
    fn stretching_picked_notes_leaves_them_in_place() {
        use crate::testui::Harness;
        for (id, want) in [("cp_x2", [(0.0, 1.0), (8.0, 2.0), (10.0, 2.0), (14.0, 2.0)]), ("cp_d2", [(0.0, 1.0), (8.0, 0.5), (8.5, 0.5), (9.5, 0.5)])] {
            let mut app = App::for_tests();
            let t = midi_with_clip(&mut app);
            app.view = View::Session;
            let c = app.song.tracks[t].slots[0].as_mut().unwrap();
            let n = c.notes[0];
            c.length = 16.0;
            c.notes = [0.0, 8.0, 9.0, 11.0].map(|start| Note { start, len: 1.0, ..n }).to_vec();
            app.finish_edit();
            app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
            app.sel.set_editor(Some(ClipSel::Slot(t, 0)));
            app.sel.set_notes(vec![2, 1, 3]);
            (app.detail, app.show_detail) = (DetailMode::Clip, true);
            let mut h = Harness::new(1500.0, 1400.0);
            let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
            h.click_id(egui::Id::new(id), false, &mut view);
            drop(view);
            let c = app.song.tracks[t].slots[0].as_ref().unwrap();
            assert_eq!(c.notes.iter().map(|n| (n.start, n.len)).collect::<Vec<_>>(), want, "{id}");
            assert_eq!(c.length, 16.0);
        }
    }

    /// Dragging the clip panel's Pitch box up moves each picked note by the same semitones, also
    /// when the selection holds a note twice - that one moved two a step (#863).
    #[test]
    fn the_pitch_box_moves_a_note_picked_twice_once() {
        use crate::testui::Harness;
        use egui::Event;
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        let mut nc = app.song.tracks[t].slots[0].clone().unwrap();
        nc.notes.push(crate::model::Note { pitch: 64, start: 1.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.sel.set_notes(vec![1, 0, 1]);
        let mut h = Harness::new(320.0, 4000.0);
        let area = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.clip_panel(ui, area, &mut nc, &mut changed);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let r = h.rect_of(egui::Id::new("cp_pitchbox")).expect("the Pitch box");
        let at = r.center();
        let b = |pressed, pos| crate::testui::button(pos, pressed);
        h.frame(vec![Event::PointerMoved(at)], &mut view);
        h.frame(vec![b(true, at)], &mut view);
        // up 30 points, a little at a time (a step is 6)
        for k in 1..=10 {
            h.frame(vec![Event::PointerMoved(at - egui::vec2(0.0, 3.0 * k as f32))], &mut view);
        }
        h.frame(vec![b(false, at - egui::vec2(0.0, 30.0))], &mut view);
        drop(view);
        assert!(changed, "the drag transposed");
        let (d0, d1) = (nc.notes[0].pitch as i32 - 60, nc.notes[1].pitch as i32 - 64);
        assert!(d0 > 0 && d0 == d1, "each note moved by the same steps: {d0} and {d1}");
    }

    /// The Clip Overview's playhead through an 8-beat clip looping 4..8, a pass and a half in:
    /// inside the loop (6 beats, 0.75 of the strip), not swept over the whole clip from 0 (#866).
    #[test]
    fn the_clip_overview_playhead_stays_in_the_loop() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        let c = app.song.tracks[t].slots[0].as_mut().unwrap();
        (c.length, c.looping, c.loop_start) = (8.0, true, 4.0);
        let c = c.clone();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        let uid = app.song.tracks[t].uid;
        app.rv.playing = true;
        app.rv.tracks.insert(uid, TrackView { playing: Some(crate::engine::PlayState { slot: 0, origin: 0.0, started_at: 0.0, clip: c.id }), ..Default::default() });
        // 8 beats through it, then 2 more round the loop: at beat 6 of the clip
        app.rv.clock = 10.0;
        let at = app.overview_playhead(&c).expect("a playhead");
        assert!((at - 0.75).abs() < 1e-3, "in the loop: {at}");
        // stopped: none
        app.rv.playing = false;
        assert_eq!(app.overview_playhead(&c), None);
    }

    /// A stopped transport with the screen's copy of "playing" a frame old (still true) stays at
    /// the insert marker: Space, a mapped Play, a clock Stop and Continue Playback decide on the
    /// engine itself - each stopped the stopped transport, which sent the playhead home (#856).
    /// The Stop button pressed with it stopped still goes home.
    #[test]
    fn a_stale_playing_flag_never_sends_a_stopped_playhead_home() {
        let ctx = egui::Context::default();
        let mut app = App::for_tests();
        let marker = 8.0 * app.song.bar_len();
        let fresh = |app: &mut App| {
            app.stop();
            app.set_position(marker);
            assert!(!app.engine.lock().playing);
            app.rv.playing = true;
        };
        // (a) Space: plays from the marker
        fresh(&mut app);
        app.toggle_play();
        assert!(app.engine.lock().playing && app.start_marker == marker, "Space plays from the marker: {}", app.start_marker);
        // (b) a mapped Play
        fresh(&mut app);
        app.run_mapping(MapTarget::Play);
        assert!(app.engine.lock().playing && app.start_marker == marker, "a mapped Play from the marker: {}", app.start_marker);
        assert_eq!(app.engine.lock().beat, marker);
        // (c) a clock Stop
        fresh(&mut app);
        app.ext_sync = true;
        app.follow_clock(0, [0xFC, 0, 0], 0, 0);
        assert_eq!(app.start_marker, marker, "a clock Stop keeps the marker");
        // (d) Continue Playback
        fresh(&mut app);
        app.run_command(&ctx, "playback.continue");
        assert_eq!(app.start_marker, marker, "Continue Playback keeps the marker");
        // (e) the Stop button pressed while stopped goes home, as it should
        app.stop();
        app.set_position(marker);
        app.rv.playing = false;
        app.run_mapping(MapTarget::Stop);
        assert_eq!(app.start_marker, 0.0, "a second Stop goes home");
    }

    /// A Session clip dragged onto a group track or a frozen track stays where it was, with a
    /// note why; onto a plain track of its kind it moves (#162).
    #[test]
    fn a_session_clip_is_not_dropped_onto_a_group_or_frozen_track() {
        use crate::model::{AudioRef, Clip};
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Audio, app.song.tracks.len());
        let member = app.song.add_track(TrackKind::Audio, app.song.tracks.len());
        let plain = app.song.add_track(TrackKind::Audio, app.song.tracks.len());
        let (ua, up) = (app.song.tracks[a].uid, app.song.tracks[plain].uid);
        app.song.group_tracks(&[member]).expect("a group");
        let at = |app: &App, u: u64| app.song.tracks.iter().position(|t| t.uid == u).unwrap();
        let g = app.song.tracks.iter().position(|t| t.is_group).expect("the group track");
        let mut clip = Clip::midi("Loop", [1, 2, 3], 4.0);
        clip.audio = Some(AudioRef { path: "loop.wav".into(), data: None });
        let ai = at(&app, ua);
        app.song.tracks[ai].slots[0] = Some(clip);
        app.finish_edit();
        app.move_session_clip(ClipDrag { ti: ai, s: 0 }, DropTarget::Slot(g, 0), false);
        assert!(app.song.tracks[g].slots[0].is_none(), "nothing lands on the group track");
        assert!(app.song.tracks[at(&app, ua)].slots[0].is_some(), "the clip stays where it was");
        assert!(app.status.contains("group"), "a note says why: {}", app.status);
        // a frozen MIDI track
        let m = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        let f = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        app.song.tracks[m].slots[0] = Some(Clip::midi("Notes", [1, 2, 3], 4.0));
        app.song.tracks[f].frozen = Some(Box::new(app.song.tracks[f].clone()));
        app.finish_edit();
        app.move_session_clip(ClipDrag { ti: m, s: 0 }, DropTarget::Slot(f, 0), false);
        assert!(app.song.tracks[f].slots[0].is_none(), "nothing lands on the frozen track");
        assert!(app.song.tracks[m].slots[0].is_some());
        assert!(app.status.contains("frozen"), "a note says why: {}", app.status);
        // (a plain audio track takes it)
        let (ai, pi) = (at(&app, ua), at(&app, up));
        app.move_session_clip(ClipDrag { ti: ai, s: 0 }, DropTarget::Slot(pi, 1), false);
        assert!(app.song.tracks[pi].slots[1].is_some(), "a plain track takes the clip");
    }

    /// Duplicate Chain from a rack chain's menu: a macro mapped onto a later chain stays on that
    /// chain, now one further down (#170).
    #[test]
    fn duplicating_a_chain_keeps_the_macros_on_their_chains() {
        use crate::model::{Chain, MacroMap};
        use crate::testui::Harness;
        let mut app = App::for_tests();
        let mut rack = app.song.device("rack").unwrap();
        let comp = app.song.device("compressor").unwrap();
        let verb = app.song.device("room_reverb").unwrap();
        rack.chains = vec![Chain { name: "One".into(), devices: vec![comp], ..Default::default() }, Chain { name: "Two".into(), devices: vec![verb], ..Default::default() }];
        rack.macro_maps = vec![MacroMap { mac: 0, chain: 1, dev: 0, param: 0, lo: 0.0, hi: 1.0 }];
        let d = rack.clone();
        let mut nd = rack;
        let mut h = Harness::new(900.0, 300.0);
        let body = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.rack_view(ui, body, &d, &mut nd, &mut changed);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let row = h.rect_of(egui::Id::new(("rk_ch", d.uid, 0usize))).expect("chain One's row");
        h.click(row.center(), true, &mut view);
        assert!(h.click_label("Duplicate Chain", &mut view), "the chain's menu: {:?}", h.labels());
        drop(view);
        assert_eq!(nd.chains.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), vec!["One", "One Copy", "Two"]);
        assert_eq!(nd.macro_maps[0].chain, 2, "the macro stays on chain Two");
    }

    /// Devices dragged from the browser into a rack's chain: a MIDI effect goes in front of the
    /// instrument and the macro mapped onto that instrument follows it (#170); a rack dropped in
    /// is refused, as the Add Device menu leaves racks out (#423).
    #[test]
    fn devices_dropped_into_a_chain() {
        use crate::model::{Chain, MacroMap};
        use crate::testui::Harness;
        let mut app = App::for_tests();
        let mut rack = app.song.device("rack").unwrap();
        let synth = app.song.device("subtractive_synth").unwrap();
        rack.chains = vec![Chain { name: "Keys".into(), devices: vec![synth], ..Default::default() }];
        rack.macro_maps = vec![MacroMap { mac: 0, chain: 0, dev: 0, param: 0, lo: 0.0, hi: 1.0 }];
        let d = rack.clone();
        let mut nd = rack;
        let mut h = Harness::new(900.0, 300.0);
        let body = h.area;
        let mut changed = false;
        let mut drop_in = |h: &mut Harness, app: &mut App, nd: &mut crate::model::Device, item: BrowserItem| {
            let mut view = |ui: &mut egui::Ui| app.rack_view(ui, body, &d, nd, &mut changed);
            h.frame(vec![], &mut view);
            let add = h.rect_of(egui::Id::new(("rk_adddev", d.uid))).expect("the chain's Add Device button");
            let at = add.center() + egui::vec2(0.0, 40.0);
            egui::DragAndDrop::set_payload(&h.ctx, item);
            h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
            h.frame(vec![crate::testui::button(at, false)], &mut view);
            h.frame(vec![], &mut view);
        };
        drop_in(&mut h, &mut app, &mut nd, BrowserItem::Effect("midi_chord"));
        let kinds = |nd: &crate::model::Device| nd.chains[0].devices.iter().map(|x| x.kind.clone()).collect::<Vec<_>>();
        assert_eq!(kinds(&nd), vec!["midi_chord", "subtractive_synth"], "the MIDI effect went in front");
        assert_eq!((nd.macro_maps[0].chain, nd.macro_maps[0].dev), (0, 1), "the macro follows the instrument");
        drop_in(&mut h, &mut app, &mut nd, BrowserItem::Effect("rack"));
        assert_eq!(kinds(&nd), vec!["midi_chord", "subtractive_synth"], "no rack inside the rack");
    }

    /// With the computer MIDI keyboard on, on an AZERTY keyboard: the key where QWERTY has A
    /// types Q, and plays its note - a mapping on "Q" doesn't fire instead; a key off the note
    /// keys still works its mapping; the metronome and draw keys go by position too (#548).
    #[test]
    fn key_mappings_skip_note_keys_by_where_they_sit() {
        use crate::model::{KeyMapping, MapTarget};
        let mut app = App::for_tests();
        let (u0, u1) = (app.song.tracks[0].uid, app.song.tracks[1].uid);
        app.song.key_maps = vec![KeyMapping::new("Q", MapTarget::Solo(u0)), KeyMapping::new("M", MapTarget::Solo(u1))];
        app.keys_on = true;
        app.finish_edit();
        let ctx = egui::Context::default();
        let press = |app: &mut App, key: egui::Key, physical: egui::Key| {
            for pressed in [true, false] {
                let ev = egui::Event::Key { key, physical_key: Some(physical), pressed, repeat: false, modifiers: Default::default() };
                ctx.run_ui(egui::RawInput { events: vec![ev], ..Default::default() }, |ui| app.handle_keys(ui.ctx())).textures_delta.clear();
            }
        };
        press(&mut app, egui::Key::Q, egui::Key::A);
        assert!(!app.song.tracks[0].solo, "the note key played its note, not the mapping on Q");
        press(&mut app, egui::Key::M, egui::Key::M);
        assert!(app.song.tracks[1].solo, "a key off the note keys works its mapping");
        // the metronome and draw keys too: Q from the A position plays, Q from its own toggles
        // (no mapping on Q now: a free Q would work it before the metronome or draw key)
        app.song.key_maps.clear();
        for metronome in [true, false] {
            (app.prefs.key_metronome, app.prefs.key_draw) = if metronome { ("Q".into(), "F9".into()) } else { ("F9".into(), "Q".into()) };
            let was = |app: &App| if metronome { app.metronome } else { app.draw_mode };
            let before = was(&app);
            press(&mut app, egui::Key::Q, egui::Key::A);
            assert_eq!(was(&app), before, "a note key doesn't toggle it (metronome: {metronome})");
            press(&mut app, egui::Key::Q, egui::Key::Q);
            assert_eq!(was(&app), !before, "a free key toggles it (metronome: {metronome})");
        }
    }

    /// A mapped knob swept from a MIDI controller, a change every frame for a second, then
    /// still: one undo step for the whole sweep, not one per change; MIDI clock tempo makes none
    /// (#281).
    #[test]
    fn a_controller_sweep_is_one_undo_step() {
        use crate::testui::Harness;
        let mut app = App::for_tests();
        let u = app.song.tracks[0].uid;
        let mut h = Harness::new(1400.0, 900.0);
        let mut frame = eframe::Frame::_new_kittest();
        for _ in 0..4 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame));
        }
        let steps = app.undo.len();
        for k in 0..20 {
            app.set_mapping_value(crate::model::MapTarget::Volume(u), k as f32 / 20.0);
            h.frame(vec![], &mut |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame));
        }
        for _ in 0..30 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame));
        }
        assert_eq!(app.undo.len(), steps + 1, "the sweep is one step");
        // MIDI clock from an input set to Sync: the tempo follows it, with no undo steps
        app.ext_sync = true;
        let steps = app.undo.len();
        let mut t = 0u64;
        for bpm in [100.0f64, 125.0] {
            for _ in 0..24 * 8 {
                t += (60_000_000.0 / bpm / 24.0) as u64;
                app.follow_clock(0, [0xF8, 0, 0], t, t);
            }
            h.frame(vec![], &mut |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame));
        }
        for _ in 0..30 {
            h.frame(vec![], &mut |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame));
        }
        assert!((app.song.tempo - 125.0).abs() < 0.5, "the tempo follows the clock: {}", app.song.tempo);
        assert_eq!(app.undo.len(), steps, "and makes no undo steps");
    }

    /// The clip panel's Start shows whole sixteenths, as the bar counter does: a start at 3.99
    /// beats is 1. 4. 4, never the impossible 1. 4. 5; End and Position the same (#421).
    #[test]
    fn the_clip_panel_shows_whole_sixteenths() {
        use crate::testui::Harness;
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        let mut nc = app.song.tracks[t].slots[0].clone().unwrap();
        nc.length = 7.99;
        nc.looping = true;
        nc.loop_start = 1.99;
        nc.start_marker = 3.99;
        let mut h = Harness::new(320.0, 4000.0);
        let area = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.clip_panel(ui, area, &mut nc, &mut changed);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.shows("1.  4.  4"), "Start in the last sixteenth of bar 1: {:?}", h.painted);
        assert!(h.shows("1.  2.  4"), "Position (the loop start) at 1.99: {:?}", h.painted);
        assert!(h.shows("2.  4.  4"), "End (the loop end) at 7.99: {:?}", h.painted);
        assert!(!h.painted.iter().any(|x| x.ends_with(".  5")), "no fifth sixteenth: {:?}", h.painted);
    }

    /// A clip that stores a Generate index past the end of the list: the picker marks the
    /// generator it uses, the last one, instead of none (#532).
    #[test]
    fn the_generate_picker_marks_the_one_in_use() {
        use crate::testui::Harness;
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        let mut nc = app.song.tracks[t].slots[0].clone().unwrap();
        nc.tool_set("gen", vec![99]);
        let mut h = Harness::new(320.0, 4000.0);
        // (the Generate section opened: it starts closed)
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::new(("clipsec", "generate")), true));
        let area = h.area;
        let mut changed = false;
        let mut view = |ui: &mut egui::Ui| app.clip_panel(ui, area, &mut nc, &mut changed);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        let chooser = h.rect_of(egui::Id::new("gen_kind")).expect("the Generate chooser");
        h.click(chooser.center(), false, &mut view);
        let last = crate::transform::GENERATORS.last().unwrap().name;
        assert!(h.picked.iter().any(|p| p == last), "{last} marked: picked {:?}", h.picked);
    }

    /// The browser's Back leaves no Show Similar Files over the section it goes back to (#534).
    #[test]
    fn going_back_in_the_browser_ends_show_similar() {
        let mut app = App::for_tests();
        app.browser_go("Places");
        app.browser_go("Samples");
        app.browser_similar = Some(std::path::PathBuf::from("kick.wav"));
        app.browser_back(-1);
        assert!(app.browser_similar.is_none(), "Show Similar Files went with the section");
    }

    /// New Set: the lane heights and shown automation lanes kept by track id are cleared, so the
    /// new Set's tracks (which may reuse the ids) start as they should (#539).
    #[test]
    fn a_new_set_forgets_the_old_sets_lane_views() {
        let mut app = App::for_tests();
        let uids: Vec<u64> = app.song.tracks.iter().map(|t| t.uid).collect();
        for &u in &uids {
            app.lane_h.insert(u, 140.0);
            app.auto_show.insert(u);
        }
        app.new_set();
        assert!(app.lane_h.is_empty(), "no lane height left from the old Set: {:?}", app.lane_h);
        assert!(app.auto_show.is_empty(), "no automation lane left shown");
    }

    /// View > Zoom In on a display scaled to 150 %: the interface grows, a step from the zoom
    /// setting - not from the window's zoom factor, which holds the system's scaling (#415).
    #[test]
    fn zoom_in_grows_the_interface_on_a_scaled_display() {
        let mut app = App::for_tests();
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.5);
        ctx.run_ui(input.clone(), |_| {}).textures_delta.clear();
        app.prefs.ui_scale = 1.0;
        App::apply_zoom(&ctx, 1.0);
        ctx.run_ui(input.clone(), |_| {}).textures_delta.clear();
        let before = ctx.zoom_factor();
        assert!(app.run_command(&ctx, "view.zoom_in"));
        ctx.run_ui(input, |_| {}).textures_delta.clear();
        assert!((app.prefs.ui_scale - 1.1).abs() < 1e-4, "the setting went up a step: {}", app.prefs.ui_scale);
        assert!(ctx.zoom_factor() > before, "the interface grew: {before} -> {}", ctx.zoom_factor());
    }

    /// Settings saved with more processing threads than this computer has cores show that
    /// count picked, not nothing, while it is in use (#535).
    #[test]
    fn a_thread_count_above_the_cores_shows_in_settings() {
        use crate::testui::Harness;
        let cores = crate::engine::perf::cores();
        // a count this computer wouldn't offer
        let Some(&many) = [4u8, 8, 16, 32, 64].iter().find(|&&v| v as usize > cores.max(2)) else { return };
        let mut app = App::for_tests();
        app.prefs.threads = many;
        app.show_prefs = true;
        app.prefs_tab = 1;
        let mut h = Harness::new(1600.0, 1000.0);
        let mut frame = eframe::Frame::_new_kittest();
        let mut view = |ui: &mut egui::Ui| eframe::App::ui(&mut app, ui, &mut frame);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        // (the picker's current choice is painted right after its label)
        let at = h.painted.iter().position(|t| t == "Processing threads").expect("the picker is drawn");
        let shown = h.painted.get(at + 1).cloned().unwrap_or_default();
        assert_eq!(shown, many.to_string(), "{many} threads shown as picked (painted after it: {:?})", &h.painted[at..(at + 4).min(h.painted.len())]);
        assert_eq!(app.prefs.threads, many, "and still in use");
    }

    /// Cut with notes selected in the note editor cuts the notes, not the clip (#157);
    /// Snap to Scale that moves no note makes no undo step (#413).
    #[test]
    fn cutting_notes_keeps_the_clip() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.detail = DetailMode::Clip;
        app.pr_focus = false;
        // a note already in the scale: nothing moves
        let steps = app.undo.len();
        app.snap_notes_to_scale();
        app.finish_edit();
        assert_eq!(app.undo.len(), steps, "no step when no note moved");
        app.sel.set_notes(vec![0]);
        app.pr_focus = true;
        app.copy(true);
        let c = app.song.tracks[t].slots[0].as_ref().expect("the clip stays");
        assert!(c.notes.is_empty(), "the selected note was cut");
        assert!(matches!(app.clipboard, Some(Clipboard::Notes(_))));
    }

    /// Key and MIDI mappings to a scene follow it when a scene goes in above it or one above it
    /// is deleted (#325); a clip pasted onto a group or a frozen track is refused (#162).
    #[test]
    fn scene_mappings_follow_and_clips_stay_off_groups() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        while app.song.scenes.len() < 6 {
            app.song.scenes.push(crate::model::Scene::new("s"));
        }
        app.song.fix();
        app.song.key_maps.push(crate::model::KeyMapping::new("5", crate::model::MapTarget::Scene(4)));
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.insert_scene();
        assert!(matches!(app.song.key_maps[0].target, crate::model::MapTarget::Scene(5)), "moved down with its scene");
        app.delete_scene(0);
        assert!(matches!(app.song.key_maps[0].target, crate::model::MapTarget::Scene(4)));
        app.finish_edit();
        // a clip on the clipboard, a frozen track picked: refused
        app.clipboard = Some(Clipboard::Clip(crate::model::Clip::midi("p", [0, 0, 0], 4.0)));
        let f = app.song.add_track(TrackKind::Midi, app.song.tracks.len());
        app.song.tracks[f].frozen = Some(Box::new(app.song.tracks[f].clone()));
        app.finish_edit();
        app.view = View::Session;
        app.sel.set_clip(Some(ClipSel::Slot(f, 1)));
        app.paste();
        assert!(app.song.tracks[f].slots[1].is_none(), "nothing pasted onto the frozen track");
    }

    /// A frozen track: an effect dropped on it is refused (#282); a scene inserted while it is
    /// frozen moves its kept clips too (#160); Unfreeze brings back only what freezing replaced,
    /// keeping the name and routing changed meanwhile (#401).
    #[test]
    fn frozen_tracks_keep_what_changed() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        let synth = app.song.device("subtractive_synth").unwrap();
        app.song.tracks[t].devices = vec![synth];
        let orig = app.song.tracks[t].clone();
        app.song.tracks[t].frozen = Some(Box::new(orig));
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        let verb = app.song.device("room_reverb").unwrap();
        app.place_device(verb, DropTarget::Track(TrackRef::Track(t)));
        assert_eq!(app.song.tracks[t].devices.len(), 1, "no effect on a frozen track");
        // a new name and routing while frozen, and a scene added
        app.song.tracks[t].name = "9 Renamed".into();
        app.song.tracks[t].output = "Sends Only".into();
        let n0 = app.song.scenes.len();
        app.sel.set_clip(None);
        app.insert_scene();
        assert_eq!(app.song.scenes.len(), n0 + 1);
        let fz_rows = app.song.tracks[t].frozen.as_ref().unwrap().slots.len();
        assert_eq!(fz_rows, app.song.tracks[t].slots.len(), "the kept original has the new row too");
        app.unfreeze_track(t);
        let tr = &app.song.tracks[t];
        assert!(tr.frozen.is_none() && tr.slots[0].is_some(), "the clip back in its row");
        assert_eq!((tr.name.as_str(), tr.output.as_str()), ("9 Renamed", "Sends Only"), "name and routing kept");
    }

    /// Capture Scene's copies are clips of their own, with new ids (#69).
    #[test]
    fn captured_clips_have_ids_of_their_own() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        let uid = app.song.tracks[t].uid;
        let id = app.song.tracks[t].slots[0].as_ref().unwrap().id;
        app.rv.tracks.insert(uid, TrackView { playing: Some(crate::engine::PlayState { slot: 0, origin: 0.0, started_at: 0.0, clip: id }), ..Default::default() });
        app.capture_scene();
        let s = app.song.scenes.len() - 1;
        let copy = app.song.tracks[t].slots[s].as_ref().expect("captured");
        assert_ne!(copy.id, id);
    }

    /// Capture Scene with a frozen track playing: after Unfreeze its new row still holds its
    /// own clip - the original's rows came back without it (#724).
    #[test]
    fn a_captured_frozen_tracks_clip_survives_unfreeze() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        let uid = app.song.tracks[t].uid;
        app.song.tracks[t].slots[0].as_mut().unwrap().name = "original".into();
        // frozen: the original kept aside, the track playing its render
        let kept = app.song.tracks[t].clone();
        app.song.tracks[t].frozen = Some(Box::new(kept));
        app.song.tracks[t].slots[0].as_mut().unwrap().name = "render".into();
        let id = app.song.tracks[t].slots[0].as_ref().unwrap().id;
        app.rv.tracks.insert(uid, TrackView { playing: Some(crate::engine::PlayState { slot: 0, origin: 0.0, started_at: 0.0, clip: id }), ..Default::default() });
        app.capture_scene();
        let s = app.song.scenes.len() - 1;
        assert_eq!(app.song.tracks[t].slots[s].as_ref().map(|c| c.name.as_str()), Some("render"), "the frozen track's row plays its render");
        app.unfreeze_track(t);
        assert_eq!(app.song.tracks[t].slots.get(s).cloned().flatten().map(|c| c.name), Some("original".to_string()), "after Unfreeze the captured row holds the original clip");
    }

    /// Locate Missing Samples is an edit like any other: an undo step and the unsaved mark
    /// (#166).
    #[test]
    fn relinking_samples_is_an_undo_step() {
        let dir = crate::test_dir::TestDir::new("relink");
        let wav = dir.join("kick.wav");
        crate::engine::write_render(&[0.0f32; 96], &wav.to_string_lossy(), 48_000).unwrap();
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut s = app.song.device("sampler").unwrap();
        s.sample = Some(crate::model::AudioRef { path: "Z:/gone/kick.wav".into(), data: None });
        app.song.tracks[t].devices.push(s);
        app.finish_edit();
        app.modified = false;
        let steps = app.undo.len();
        app.relink_from(dir.to_path_buf());
        app.finish_edit();
        assert!(app.song.tracks[t].devices[0].sample.as_ref().is_some_and(|a| a.data.is_some()), "found and loaded");
        assert_eq!(app.undo.len(), steps + 1, "an undo step");
        assert!(app.modified, "the unsaved mark");
    }

    /// A track made from the saved default track: its modulators point at its own devices, not
    /// the saved track's (#285).
    #[test]
    fn a_default_track_points_at_its_own_devices() {
        let mut app = App::for_tests();
        let mut d = crate::model::Track::new(1, "1 MIDI", TrackKind::Midi, [0, 0, 0]);
        let synth = app.song.device("subtractive_synth").unwrap();
        let su = synth.uid;
        let mut lfo = app.song.device("mod_lfo").unwrap();
        lfo.mod_target = Some((su, 0));
        d.devices = vec![lfo, synth];
        app.prefs.default_midi_track = Some(serde_json::to_string(&d).unwrap());
        let i = app.insert_track(TrackKind::Midi);
        let t = &app.song.tracks[i];
        let new_synth = t.devices.iter().find(|x| x.kind == "subtractive_synth").unwrap().uid;
        assert_ne!(new_synth, su);
        assert_eq!(t.devices[0].mod_target.map(|m| m.0), Some(new_synth));
    }

    /// A change of the person's own still waiting is kept as its own undo step before a mapped
    /// control moves, so one Undo doesn't take back both (#477).
    #[test]
    fn a_controller_move_doesnt_join_the_persons_edit() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let uid = app.song.tracks[t].uid;
        app.finish_edit();
        let steps = app.undo.len();
        app.song.tracks[t].name = "1 Renamed".into();
        app.changed();
        app.set_mapping_value(crate::model::MapTarget::Volume(uid), 0.2);
        app.finish_edit();
        assert_eq!(app.undo.len(), steps + 2, "two steps: the rename, then the fader");
    }

    fn temp_wavs(tag: &str, n: usize) -> (crate::test_dir::TestDir, Vec<PathBuf>) {
        let dir = crate::test_dir::TestDir::new(tag);
        let files: Vec<PathBuf> = (0..n).map(|k| {
            let p = dir.join(format!("{tag}{k}.wav"));
            crate::engine::write_render(&[0.0f32; 4_800], &p.to_string_lossy(), 48_000).unwrap();
            p
        }).collect();
        (dir, files)
    }

    /// Import Audio with several files puts each in a place of its own: the following empty
    /// slots, or one after another on the timeline (#164).
    #[test]
    fn importing_several_files_keeps_them_all() {
        let (_dir, files) = temp_wavs("imp", 3);
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        app.finish_edit();
        app.view = View::Session;
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.import_audio_files(files.clone());
        let filled = app.song.tracks[t].slots.iter().filter(|s| s.is_some()).count();
        assert_eq!(filled, 3, "three slots, not one replaced twice");
        app.view = View::Arrange;
        app.sel.set_clip(None);
        app.start_marker = 0.0;
        app.import_audio_files(files);
        let mut starts: Vec<f64> = app.song.tracks[t].arrangement.iter().map(|a| a.start).collect();
        starts.sort_by(f64::total_cmp);
        starts.dedup();
        assert_eq!(starts.len(), 3, "one after another: {starts:?}");
    }

    /// Several audio files dropped from the desktop on an Arrangement lane, or on a Session slot,
    /// each get a place of their own: the last one replaced the others (#1268).
    #[test]
    fn dropping_several_files_keeps_them_all() {
        let (_dir, files) = temp_wavs("drop", 3);
        for view in [View::Arrange, View::Session] {
            let mut app = App::for_tests();
            app.song = Song::empty();
            let t = app.song.add_track(TrackKind::Audio, 0);
            app.song.fix();
            app.view = view;
            app.finish_edit();
            let ctx = egui::Context::default();
            let frame = |app: &mut App, raw: egui::RawInput| {
                let c = ctx.clone();
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 800.0))), ..raw };
                ctx.run_ui(raw, |ui| {
                    app.drop_zones.clear();
                    if view == View::Arrange { app.arrange_view(ui) } else { app.session_view(ui) }
                    app.handle_drop(&c);
                })
                .drop_without_applying_deltas();
            };
            frame(&mut app, egui::RawInput::default());
            frame(&mut app, egui::RawInput::default());
            let at = app.drop_zones.iter().rev().find_map(|(r, z)| match z {
                DropTarget::ArrLane(i, _) if *i == t => Some(egui::pos2(r.left() + 200.0, r.center().y)),
                DropTarget::Slot(i, 1) if *i == t => Some(r.center()),
                _ => None,
            }).expect("a place to drop on");
            frame(&mut app, egui::RawInput { events: vec![egui::Event::PointerMoved(at)], ..Default::default() });
            let dropped_files = files.iter().map(|f| Arc::new(crate::testui::Dropped(f.clone())) as _).collect();
            frame(&mut app, egui::RawInput { events: vec![egui::Event::PointerMoved(at)], dropped_files, ..Default::default() });
            let names: Vec<String> = if view == View::Arrange {
                let mut a: Vec<_> = app.song.tracks[t].arrangement.iter().map(|a| (a.start, a.len, a.clip.name.clone())).collect();
                a.sort_by(|a, b| a.0.total_cmp(&b.0));
                assert!(a.windows(2).all(|w| (w[0].0 + w[0].1 - w[1].0).abs() < 1e-6), "one after another: {a:?}");
                assert!(a[0].0 > 0.0, "from where they were dropped");
                a.into_iter().map(|a| a.2).collect()
            } else {
                assert!(app.song.tracks[t].slots[0].is_none());
                app.song.tracks[t].slots.iter().flatten().map(|c| c.name.clone()).collect()
            };
            assert_eq!(names, ["drop0", "drop1", "drop2"]);
        }
    }

    /// Collect All and Save copies the samples from outside the Set's folder into it and points
    /// the Set at the copies (#173); Load IR's device lookup finds a device on a return (#40).
    #[test]
    fn collect_all_copies_samples_in() {
        let (_out, files) = temp_wavs("col", 1);
        let set_dir = crate::test_dir::TestDir::new("colset");
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut s = app.song.device("sampler").unwrap();
        s.sample = Some(crate::model::AudioRef { path: files[0].to_string_lossy().to_string(), data: None });
        app.song.tracks[t].devices.push(s);
        app.song.add_return();
        let verb = app.song.device("room_reverb").unwrap();
        let vu = verb.uid;
        app.song.returns[0].devices.push(verb);
        app.finish_edit();
        app.path = Some(set_dir.join("Song.ablecraft"));
        app.collect_all_and_save();
        let now = app.song.tracks[t].devices[0].sample.as_ref().unwrap().path.clone();
        let inside = std::path::Path::new(&now).starts_with(&set_dir) && std::path::Path::new(&now).is_file();
        let saved = set_dir.join("Song.ablecraft").is_file();
        let mut hit = false;
        app.edit_device(vu, |_| hit = true);
        assert!(inside, "the sample was copied into the Set's folder: {now}");
        assert!(saved, "and the Set saved");
        assert!(hit, "a device on a return is found");
    }

    /// A note recorded into the right half of a split clip lands where that half plays from
    /// (#403); a clip dragged half over another cuts the other where it lands (#405).
    #[test]
    fn recording_and_dragging_respect_the_clip_parts() {
        let mut clips = vec![ArrClip { offset: 8.0, ..ArrClip::new(8.0, 8.0, { let mut c = Clip::midi("r", [0, 0, 0], 16.0); c.looping = false; c }) }];
        record_into(&mut clips, [0, 0, 0], &Song::empty().bar_lines(), 8.0, 60, 1.0, 100);
        assert_eq!(clips[0].clip.notes[0].start, 8.0, "at the part played, not at clip beat 0");
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let a = Clip::midi("a", [0, 0, 0], 8.0);
        let b = Clip::midi("b", [0, 0, 0], 8.0);
        let bid = b.id;
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 8.0, a), ArrClip::new(4.0, 8.0, b)];
        app.finish_edit();
        app.land_arr_clip(t, 1, bid);
        let mut spans: Vec<(f64, f64)> = app.song.tracks[t].arrangement.iter().map(|x| (x.start, x.start + x.len)).collect();
        spans.sort_by(|x, y| x.0.total_cmp(&y.0));
        assert_eq!(spans, vec![(0.0, 4.0), (4.0, 12.0)], "no two clips over each other");
    }

    /// Cut with a block of slots picked takes only the clip it copied (#402); copied notes don't
    /// go into an audio clip (#412).
    #[test]
    fn cut_and_paste_take_only_what_they_hold() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        for s in 0..3 {
            app.song.tracks[t].slots[s] = Some(Clip::midi(&format!("c{s}"), [0, 0, 0], 4.0));
        }
        app.finish_edit();
        app.view = View::Session;
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_slot_block((t, 0), (t, 2));
        app.copy(true);
        let left: Vec<bool> = (0..3).map(|s| app.song.tracks[t].slots[s].is_some()).collect();
        assert_eq!(left, vec![true, true, false], "only the copied clip went");
        // notes onto an audio clip: refused
        let a = app.song.add_track(TrackKind::Audio, 1);
        let mut ac = Clip::midi("a", [0, 0, 0], 4.0);
        ac.audio = Some(crate::model::AudioRef { path: "x.wav".into(), data: None });
        app.song.tracks[a].slots[0] = Some(ac);
        app.finish_edit();
        app.clipboard = Some(Clipboard::Notes(vec![Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }]));
        app.sel.set_clip(Some(ClipSel::Slot(a, 0)));
        app.paste();
        assert!(app.song.tracks[a].slots[0].as_ref().unwrap().notes.is_empty());
    }

    /// A clip dragged carries only the automation that was under it when the drag began, not
    /// points it passes over (#161).
    #[test]
    fn a_dragged_clip_carries_only_its_own_automation() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        app.song.tracks[t].auto.push(crate::model::AutoLane { target: crate::model::AutoTarget::Volume, points: vec![crate::model::AutoPoint { beat: 2.0, value: 0.3, curve: 0.0 }, crate::model::AutoPoint { beat: 9.0, value: 0.8, curve: 0.0 }], unlinked: 0.0 });
        app.record_clip_automation(t, 0.0, 4.0);
        for _ in 0..4 {
            app.move_clip_automation(t, 4.0);
        }
        let beats: Vec<f64> = app.song.tracks[t].auto[0].points.iter().map(|p| p.beat).collect();
        assert_eq!(beats, vec![9.0, 18.0], "the clip's point went with it; the one it passed stayed");
    }

    /// A playing session clip dragged to the empty area keeps playing on the new track (#407).
    #[test]
    fn a_playing_clip_moved_to_a_new_track_keeps_playing() {
        let mut app = App::for_tests();
        let t = midi_with_clip(&mut app);
        let su = app.song.tracks[t].uid;
        let id = app.song.tracks[t].slots[0].as_ref().unwrap().id;
        {
            let s = app.song.clone();
            let mut rt = app.engine.lock();
            rt.sync(&s);
            if let Some(tr) = rt.tracks.get_mut(&su) {
                tr.playing = Some(crate::engine::PlayState { slot: 0, origin: 0.0, started_at: 0.0, clip: id });
            }
        }
        let n = app.song.tracks.len();
        app.move_session_clip(ClipDrag { ti: t, s: 0 }, DropTarget::NewTrack, false);
        assert_eq!(app.song.tracks.len(), n + 1);
        let du = app.song.tracks.iter().find(|x| x.slots.iter().flatten().any(|c| c.id == id)).map(|x| x.uid).expect("the clip on a track");
        assert_ne!(du, su);
        let rt = app.engine.lock();
        assert!(rt.tracks.get(&du).is_some_and(|tr| tr.playing.is_some()), "playing on its new track");
        assert!(rt.tracks.get(&su).is_some_and(|tr| tr.playing.is_none()));
    }

    /// Insert MIDI Clip on a Set with no tracks does nothing (#61); Consolidate Time to New
    /// Scene with nothing in the range adds no scene and no undo step (#386).
    #[test]
    fn empty_cases_do_nothing() {
        let mut app = App::for_tests();
        app.song.tracks.clear();
        app.view = View::Session;
        app.sel.set_track(TrackRef::Track(0));
        app.insert_empty_midi_clip();
        app.song.add_track(TrackKind::Midi, 0);
        app.finish_edit();
        let (scenes, steps) = (app.song.scenes.len(), app.undo.len());
        app.arr_sel = Some((64.0, 68.0, 0, 0));
        app.consolidate_time_to_scene();
        app.finish_edit();
        assert_eq!((app.song.scenes.len(), app.undo.len()), (scenes, steps));
    }
}

#[cfg(test)]
mod old_bar_tests {
    use crate::model::Song;

    /// A 3/4 Set saved with '1 Bar' kept as 3 beats (and a clip's own '1 Bar') comes back as
    /// '1 Bar' that follows the signature; a real 1/2 or 2 Bars stays.
    #[test]
    fn an_old_one_bar_launch_quantization_is_read_as_one_bar() {
        let mut s = Song::default_set();
        s.sig_num = 3;
        s.sig_den = 4;
        s.quant = 3.0;
        if let Some(Some(c)) = s.tracks.get_mut(0).and_then(|t| t.slots.get_mut(0)) {
            c.launch_quant = Some(3.0);
        } else {
            let col = s.tracks[0].color;
            let mut c = crate::model::Clip::midi("c", col, 4.0);
            c.launch_quant = Some(3.0);
            s.tracks[0].slots[0] = Some(c);
        }
        super::old_bar_quant(&mut s);
        assert_eq!(s.quant, 4.0);
        assert_eq!(s.tracks[0].slots[0].as_ref().and_then(|c| c.launch_quant), Some(4.0));
        for keep in [2.0, 8.0] {
            s.quant = keep;
            super::old_bar_quant(&mut s);
            assert_eq!(s.quant, keep);
        }
    }
}

#[cfg(test)]
mod focus_tests {
    use egui::{Context, Event, Key, RawInput};

    const SINK_A: &str = "focus_sink";
    const SINK_B: &str = "focus_sink2";

    fn pass(ctx: &mut Context, input: RawInput, f: impl FnOnce(&Context, &mut egui::Ui)) {
        ctx.begin_pass(input);
        let ui = &mut egui::Ui::new(
            ctx.clone(),
            egui::Id::new("root"),
            egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0))),
        );
        f(ctx, ui);
        // A headless pass renders nothing, so its font-texture delta stays
        // unapplied; drop it the way egui's own docs do instead of tripping
        // epaint's unapplied-delta assert in debug test builds.
        ctx.end_pass().drop_without_applying_deltas();
    }

    fn tab_press(shift: bool) -> RawInput {
        let mut input = RawInput::default();
        input.events.push(Event::Key {
            key: Key::Tab,
            physical_key: Some(Key::Tab),
            pressed: true,
            repeat: false,
            modifiers: if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE },
        });
        input
    }

    fn is_sink(id: Option<egui::Id>) -> bool {
        id == Some(egui::Id::new(SINK_A)) || id == Some(egui::Id::new(SINK_B))
    }

    /// The app's sink block: two invisible widgets first, then the menu bar's
    /// focusable buttons, plus the reclaim of any stray focus.
    fn sink_frame(ctx: &Context, ui: &mut egui::Ui) {
        let a = egui::Id::new(SINK_A);
        let b = egui::Id::new(SINK_B);
        let rect = || egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1.0, 1.0));
        let resp_a = ui.interact(rect(), a, egui::Sense::focusable_noninteractive());
        let _resp_b = ui.interact(rect(), b, egui::Sense::focusable_noninteractive());
        let focused = ctx.memory(|m| m.focused());
        if focused.is_none() {
            resp_a.request_focus();
        }
        let filter = egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
        ctx.memory_mut(|m| {
            m.set_focus_lock_filter(a, filter);
            m.set_focus_lock_filter(b, filter);
        });
        if let Some(id) = focused
            && !is_sink(Some(id)) && !ctx.text_edit_focused() {
                ctx.memory_mut(|m| m.surrender_focus(id));
                resp_a.request_focus();
            }
        // the menu bar's focusable buttons come after the sinks
        let _ = ui.button("File");
        let _ = ui.button("Edit");
    }

    #[test]
    fn without_the_sinks_tab_grabs_the_first_button() {
        // positive control: the failure mode the person reported really exists
        let mut ctx = Context::default();
        pass(&mut ctx, RawInput::default(), |_ctx, ui| {
            let _ = ui.button("File");
        });
        pass(&mut ctx, tab_press(false), |ctx, ui| {
            let _ = ui.button("File");
            let focused = ctx.memory(|m| m.focused());
            assert!(focused.is_some(), "control: egui grabs a widget on raw Tab when nothing holds focus");
            assert!(!is_sink(focused), "control: the grabbed widget is a real one");
        });
    }

    #[test]
    fn the_sinks_hold_focus_through_tab_presses() {
        let mut ctx = Context::default();
        // frame 1: sink A requests focus, frame 2: its filter locks in
        pass(&mut ctx, RawInput::default(), sink_frame);
        pass(&mut ctx, RawInput::default(), sink_frame);
        // from here on Tab (and Shift+Tab) never leaves the sinks
        for shift in [false, true, false, true, false] {
            pass(&mut ctx, tab_press(shift), |ctx, ui| {
                sink_frame(ctx, ui);
                assert!(is_sink(ctx.memory(|m| m.focused())), "focus must stay on a sink, never the menu bar");
                assert!(!ctx.text_edit_focused(), "the sink is not a text field, so shortcuts stay live");
            });
        }
    }

    #[test]
    fn even_a_tab_in_the_refocus_window_lands_on_a_sink() {
        // egui gives a freshly focused widget a default filter for one frame,
        // so a Tab in that exact frame can try to escape. The second sink is
        // the next interested widget, so focus can never reach the menu bar.
        let mut ctx = Context::default();
        pass(&mut ctx, RawInput::default(), sink_frame);
        // Tab immediately: the escape window itself
        pass(&mut ctx, tab_press(false), |ctx, ui| {
            sink_frame(ctx, ui);
        });
        let after_escape = ctx.memory(|m| m.focused());
        assert!(after_escape.is_some(), "the traversal moved focus somewhere");
        assert!(is_sink(after_escape), "even the escape lands on an invisible sink, not the menu bar");
        // and it stays on a sink (whichever one caught the escape)
        pass(&mut ctx, RawInput::default(), sink_frame);
        pass(&mut ctx, RawInput::default(), sink_frame);
        assert!(is_sink(ctx.memory(|m| m.focused())), "a sink keeps focus after the window");
    }

    fn key_press(key: Key) -> RawInput {
        let mut input = RawInput::default();
        input.events.push(Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        input
    }

    /// With craft-libs' runtime installed (src/craftui.rs), its root values set before every
    /// pass as the window's raw_input_hook does, and the sink declared as the document canvas:
    /// the keys AbleCraft's shortcuts and editors use still reach it, and focus stays on the sink.
    #[test]
    fn with_the_craft_runtime_the_keys_still_reach_ablecraft() {
        let mut ctx = Context::default();
        crate::craftui::install(&ctx);
        // (frames go through egui's own pass runner, as in the window: the runtime's hooks run there)
        let frame = |ctx: &mut Context, input: RawInput, check: &mut dyn FnMut(&Context)| {
            crate::craftui::root_input(ctx);
            let c = ctx.clone();
            ctx.run_ui(input, |ui| {
                sink_frame(&c, ui);
                crate::craftui::canvas(&c, egui::Id::new(SINK_A));
                check(&c);
            })
            // (headless: nothing renders, so the font texture deltas are dropped, as `pass` does)
            .drop_without_applying_deltas();
        };
        // AbleCraft's own zoom (View > Zoom): the runtime must keep it, not reset it to 1 (it did,
        // and every panel drew a quarter larger)
        ctx.set_zoom_factor(0.8);
        for _ in 0..3 {
            frame(&mut ctx, RawInput::default(), &mut |_| {});
        }
        assert!((ctx.zoom_factor() - 0.8).abs() < 1e-4, "zoom kept: {}", ctx.zoom_factor());
        for key in [Key::Space, Key::Escape, Key::Tab, Key::ArrowLeft, Key::ArrowUp, Key::Delete, Key::Enter, Key::F9] {
            let mut got = false;
            frame(&mut ctx, key_press(key), &mut |ctx| got = if key == Key::Escape { crate::craftui::escape_pressed(ctx) } else { ctx.input(|i| i.key_pressed(key)) });
            assert!(got, "{key:?} reaches AbleCraft with the runtime installed");
            frame(&mut ctx, RawInput::default(), &mut |_| {});
            assert!(is_sink(ctx.memory(|m| m.focused())), "after {key:?} focus is still on the sink");
        }
    }

    /// An Esc the runtime turned into a Cancel (it does with one of its components focused, and
    /// takes the key out of egui's input) still stops a slow open, lets go of a Key Map control and
    /// leaves Hot-Swap: those read only egui's key (#1022).
    #[test]
    fn esc_as_the_runtimes_cancel_stops_an_open_and_leaves_hot_swap() {
        use crate::app::{App, OpeningSet};
        use crate::model::MapTarget;
        let mut app = App::for_tests();
        let (_tx, rx) = std::sync::mpsc::channel();
        app.opening = Some(OpeningSet { path: "Big.ablecraft".into(), rx, set_gen: app.set_gen, edits: app.own_edits() });
        app.key_map_mode = true;
        app.map_sel = Some(MapTarget::Play);
        app.hot_swap = Some(1);
        let mut ctx = Context::default();
        // a pass with no Escape key in egui's input, and the runtime's Cancel
        let cancel = |ctx: &mut Context, app: &mut App| {
            crate::craftui::cancel_for_test(true);
            let c = ctx.clone();
            ctx.run_ui(RawInput::default(), |_| {
                app.poll_opening(&c);
                app.handle_keys(&c);
            })
            .drop_without_applying_deltas();
            crate::craftui::cancel_for_test(false);
        };
        cancel(&mut ctx, &mut app);
        assert!(app.opening.is_none() && app.status.contains("Stopped opening"), "the open stopped: {}", app.status);
        assert!(app.map_sel.is_none(), "the Key Map control let go of");
        assert!(app.hot_swap.is_some(), "one Esc does one thing");
        cancel(&mut ctx, &mut app);
        assert!(app.hot_swap.is_none(), "the next Esc leaves Hot-Swap");
    }

    #[test]
    fn focus_returns_to_the_sink_after_a_text_field() {
        let mut ctx = Context::default();
        pass(&mut ctx, RawInput::default(), sink_frame);
        // a text field takes focus (like the browser search field, which is
        // recreated every frame while the browser is open)
        let mut text = String::from("x");
        pass(&mut ctx, RawInput::default(), |ctx, ui| {
            let resp = ui.add(egui::TextEdit::singleline(&mut text).id(egui::Id::new("testfield")));
            resp.request_focus();
            sink_frame(ctx, ui);
        });
        assert!(ctx.text_edit_focused(), "the text field should hold focus");
        // the field goes away (search closed): focus is free for a frame,
        // then the sink claims it again before the menu bar can
        pass(&mut ctx, RawInput::default(), sink_frame);
        let free = ctx.memory(|m| m.focused());
        assert!(free.is_none() || is_sink(free), "after the field closes, no real widget holds focus");
        pass(&mut ctx, tab_press(false), |ctx, ui| {
            sink_frame(ctx, ui);
            assert!(is_sink(ctx.memory(|m| m.focused())), "focus is back on a sink");
        });
    }
}

/// The letters the computer MIDI keyboard plays or uses (notes, octave, velocity).
fn computer_keyboard_key(name: &str) -> bool {
    matches!(
        name.to_ascii_uppercase().as_str(),
        "A" | "W" | "S" | "E" | "D" | "F" | "T" | "G" | "Y" | "H" | "U" | "J" | "K" | "O" | "L" | "P" | ";" | "'" | "SEMICOLON" | "QUOTE" | "Z" | "X" | "C" | "V"
    )
}

/// The interface font: Inter, the Craft apps' interface face (OFL-1.1, bundled in assets/fonts,
/// drawn a little smaller as they do), in every theme.
pub(crate) fn install_theme_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let tweak = |scale: f32| egui::epaint::text::FontTweak { scale, ..Default::default() };
    fonts.font_data.insert("inter".into(), std::sync::Arc::new(egui::FontData::from_static(crate::manual_pdf::INTER_REGULAR).tweak(tweak(0.92))));
    fonts.font_data.insert("inter-semibold".into(), std::sync::Arc::new(egui::FontData::from_static(crate::manual_pdf::INTER_SEMIBOLD).tweak(tweak(0.92))));
    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "inter".into());
    let fallback = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    let mut semi = vec!["inter-semibold".to_string()];
    semi.extend(fallback);
    fonts.families.insert(egui::FontFamily::Name("semibold".into()), semi);
    ctx.set_fonts(fonts);
}


/// Where the Session View's keyboard focus sits, for the arrow keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessPick {
    /// a clip slot (track, scene)
    Slot(usize, usize),
    /// a track's name plate
    Head(usize),
    /// a scene in the Main column
    Scene(usize),
    /// nothing picked yet on this track: the first step lands on its first slot
    Start(usize),
}

/// One arrow-key step in the Session View, as the person's running copy of the original does it
/// (round 143): Up/Down/Left/Right move between slots; Up from the top slot picks the track's
/// name plate and Down from there comes back; Shift grows a block of slots from where it began
/// (`anchor`, returned for the new block); a picked scene steps up and down the Main column and
/// Left goes back into the grid on the last shown track. `vis` is the shown tracks in order.
pub fn session_step(cur: SessPick, anchor: Option<(usize, usize)>, dx: i64, dy: i64, shift: bool, vis: &[usize], n_sc: usize) -> (SessPick, Option<(usize, usize)>) {
    let last = n_sc.max(1) as i64 - 1;
    let along = |t: usize, d: i64| {
        let vi = vis.iter().position(|&v| v == t).unwrap_or(0) as i64;
        vis[(vi + d).clamp(0, vis.len() as i64 - 1) as usize]
    };
    match cur {
        SessPick::Scene(sc) => {
            if dy != 0 {
                (SessPick::Scene((sc as i64 + dy).clamp(0, last) as usize), None)
            } else if dx < 0 {
                (SessPick::Slot(*vis.last().unwrap(), sc), None)
            } else {
                (cur, None)
            }
        }
        SessPick::Head(t) => {
            if dy > 0 {
                (SessPick::Slot(t, 0), None)
            } else if dx != 0 {
                (SessPick::Head(along(t, dx)), None)
            } else {
                (cur, None)
            }
        }
        SessPick::Start(t) => {
            // (the first step from nothing picked: down from the top like before)
            let s = dy.clamp(0, last) as usize;
            (SessPick::Slot(along(t, dx), s), None)
        }
        SessPick::Slot(t, s) => {
            if dy < 0 && s == 0 && !shift {
                return (SessPick::Head(t), None);
            }
            let nt = along(t, dx);
            let ns = (s as i64 + dy).clamp(0, last) as usize;
            let anchor = if shift { Some(anchor.unwrap_or((t, s))) } else { None };
            (SessPick::Slot(nt, ns), anchor)
        }
    }
}

#[cfg(test)]
mod session_step_tests {
    use super::*;

    #[test]
    fn arrows_walk_the_grid_like_the_original() {
        let vis = [0, 1, 2, 3];
        // Down, then Right
        let (p, a) = session_step(SessPick::Slot(0, 0), None, 0, 1, false, &vis, 8);
        assert_eq!((p, a), (SessPick::Slot(0, 1), None));
        let (p, _) = session_step(p, None, 1, 0, false, &vis, 8);
        assert_eq!(p, SessPick::Slot(1, 1));
        // the edges hold
        assert_eq!(session_step(SessPick::Slot(3, 7), None, 1, 1, false, &vis, 8).0, SessPick::Slot(3, 7));
        // Up from the top slot picks the name plate; Down comes back to the first slot
        let (p, _) = session_step(SessPick::Slot(2, 0), None, 0, -1, false, &vis, 8);
        assert_eq!(p, SessPick::Head(2));
        assert_eq!(session_step(p, None, 1, 0, false, &vis, 8).0, SessPick::Head(3));
        assert_eq!(session_step(p, None, 0, 1, false, &vis, 8).0, SessPick::Slot(2, 0));
        // hidden tracks (a folded group's members) are stepped over
        assert_eq!(session_step(SessPick::Slot(0, 3), None, 1, 0, false, &[0, 4, 5], 8).0, SessPick::Slot(4, 3));
    }

    #[test]
    fn shift_arrows_grow_a_block_of_slots() {
        let vis = [0, 1, 2, 3];
        // from slot (1, 1): Shift+Down then Shift+Right, the block keeps its corner at (1, 1)
        let (p, a) = session_step(SessPick::Slot(1, 1), None, 0, 1, true, &vis, 8);
        assert_eq!((p, a), (SessPick::Slot(1, 2), Some((1, 1))));
        let (p, a) = session_step(p, a, 1, 0, true, &vis, 8);
        assert_eq!((p, a), (SessPick::Slot(2, 2), Some((1, 1))));
        // Shift+Up at the top grows upward instead of leaving for the name plate
        assert_eq!(session_step(SessPick::Slot(1, 0), None, 0, -1, true, &vis, 8).0, SessPick::Slot(1, 0));
        // an arrow without Shift lets the block go
        assert_eq!(session_step(p, a, 0, 1, false, &vis, 8).1, None);
    }

    #[test]
    fn a_picked_scene_steps_up_and_down() {
        let vis = [0, 1, 2];
        assert_eq!(session_step(SessPick::Scene(2), None, 0, 1, false, &vis, 8).0, SessPick::Scene(3));
        assert_eq!(session_step(SessPick::Scene(0), None, 0, -1, false, &vis, 8).0, SessPick::Scene(0));
        assert_eq!(session_step(SessPick::Scene(7), None, 0, 1, false, &vis, 8).0, SessPick::Scene(7));
        // Left goes back into the grid on the last track, same row
        assert_eq!(session_step(SessPick::Scene(4), None, -1, 0, false, &vis, 8).0, SessPick::Slot(2, 4));
    }
}

#[cfg(test)]
mod side_layout_tests {
    use super::*;

    /// The bottom area's side panels: the Info View first, History beside it only with room
    /// left, each alone when the other is off, neither on a window too narrow - and never
    /// wider than the area.
    #[test]
    fn side_panels_take_only_the_room_there_is() {
        let both = INFO_W + HISTORY_W + 24.0;
        assert_eq!(App::side_layout(both + 420.0, 420.0, true, true), (true, true));
        assert_eq!(App::side_layout(both + 400.0, 420.0, true, true), (true, false), "History gives way first");
        assert_eq!(App::side_layout(HISTORY_W + 12.0 + 420.0, 420.0, false, true), (false, true));
        // (History is narrower: it can fit where the Info View can't)
        assert_eq!(App::side_layout(INFO_W + 400.0, 420.0, true, true), (false, true));
        assert_eq!(App::side_layout(HISTORY_W + 400.0, 420.0, true, true), (false, false));
        // the views shut: they still must fit whole
        assert_eq!(App::side_layout(HISTORY_W, 0.0, false, true), (false, false));
        assert_eq!(App::side_layout(HISTORY_W + 12.0, 0.0, false, true), (false, true));
    }

    /// History asked for where both don't fit goes first; the Info View, its switch still on,
    /// is back beside it once the window is wide enough.
    #[test]
    fn history_first_keeps_the_info_view_switched_on() {
        let both = INFO_W + HISTORY_W + 24.0;
        assert_eq!(App::side_layout_ordered(both + 400.0, 420.0, true, true, true), (false, true));
        assert_eq!(App::side_layout_ordered(both + 420.0, 420.0, true, true, true), (true, true));
        assert_eq!(App::side_layout_ordered(HISTORY_W + 400.0, 420.0, true, true, true), (false, false));
    }
}

#[cfg(test)]
mod load_set_tests {
    /// A Set whose ids are past 2^52 is refused: the next ids handed out would wrap round
    /// onto ones in use (#270).
    #[test]
    fn a_set_with_ids_out_of_range_is_refused() {
        let dir = crate::test_dir::TestDir::new("uid-test");
        let p = dir.join("x.ablecraft");
        let mut s = crate::model::Song::empty();
        s.next_uid = (1 << 52) + 7;
        std::fs::write(&p, serde_json::to_string(&s).unwrap()).unwrap();
        assert!(super::load_set(&p).is_err());
        s.next_uid = 1_000;
        std::fs::write(&p, serde_json::to_string(&s).unwrap()).unwrap();
        assert!(super::load_set(&p).is_ok());
    }
}

/// Scenes named by their row number follow their row when scenes are inserted or deleted; a
/// scene given a name of its own keeps it (#542).
#[cfg(test)]
mod scene_number_tests {
    use super::*;

    #[test]
    fn numbered_scenes_follow_their_rows() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        app.song.scenes = (1..=4).map(|k| crate::model::Scene::new(k.to_string())).collect();
        app.song.scenes[2].name = "Chorus".into();
        app.song.fix();
        app.finish_edit();
        let names = |app: &App| app.song.scenes.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app.insert_scene();
        assert_eq!(names(&app), ["1", "2", "3", "Chorus", "5"]);
        app.delete_scene(0);
        assert_eq!(names(&app), ["1", "2", "Chorus", "4"]);
    }
}

/// Insert Track with a group picked goes after the group's members, beside the group; with a
/// member picked, into its group - never between a header and its members (#545).
#[cfg(test)]
mod insert_by_group_tests {
    use super::*;

    #[test]
    fn a_new_track_never_splits_a_group() {
        let mut app = App::for_tests();
        let a = app.song.add_track(TrackKind::Midi, 0);
        let b = app.song.add_track(TrackKind::Midi, a + 1);
        let (ua, ub) = (app.song.tracks[a].uid, app.song.tracks[b].uid);
        app.song.fix();
        app.finish_edit();
        let gi = app.song.group_tracks(&[a, b]).expect("grouped");
        app.song.fix();
        app.finish_edit();
        let guid = app.song.tracks[gi].uid;
        let at = |app: &App, u: u64| app.song.tracks.iter().position(|t| t.uid == u).unwrap();
        app.sel.set_track(TrackRef::Track(gi));
        let n = app.insert_track(TrackKind::Midi);
        assert_eq!(n, at(&app, ub) + 1, "after the last member");
        assert_eq!(app.song.tracks[n].group, app.song.tracks[gi].group, "beside the group");
        assert_eq!(app.song.tracks[at(&app, ua)].group, Some(guid));
        app.sel.set_track(TrackRef::Track(at(&app, ua)));
        let m = app.insert_track(TrackKind::Midi);
        assert_eq!(app.song.tracks[m].group, Some(guid), "in the picked member's group");
    }
}

/// Deleting an Arrangement clip keeps the other picked clips picked, by what they are (#546).
#[cfg(test)]
mod multi_after_delete_tests {
    use super::*;

    #[test]
    fn the_picked_clips_stay_the_same_clips() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        for k in 0..3 {
            app.song.tracks[t].arrangement.push(crate::model::ArrClip::new(k as f64 * 4.0, 4.0, crate::model::Clip::midi(&format!("c{k}"), [0, 0, 0], 4.0)));
        }
        app.finish_edit();
        app.sel.set_multi(vec![(t, 0), (t, 1), (t, 2)]);
        // (Del now takes every picked clip - #622; a single clip taken out some other way still
        // leaves the rest picked as the same clips)
        app.song.tracks[t].arrangement.remove(0);
        app.sel.arr_clip_removed(t, 0);
        let names: Vec<String> = app.sel.multi().iter().map(|&(mt, mi)| app.song.tracks[mt].arrangement[mi].clip.name.clone()).collect();
        assert_eq!(names, ["c1", "c2"]);
    }
}

/// Ctrl+C in the Session View and Ctrl+V in the Arrangement, as a real keyboard sends them (the
/// window's Copy and Paste events, not keys): the clip lands on the track, and the copy leaves a
/// line of text on the system clipboard so the next Ctrl+V comes through.
#[cfg(test)]
mod clipboard_event_tests {
    use super::*;

    #[test]
    fn copy_and_paste_events_move_a_clip_between_views() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        app.song.tracks[t].slots[0] = Some(crate::model::Clip::midi("c", [0, 0, 0], 4.0));
        app.finish_edit();
        let ctx = egui::Context::default();
        app.view = View::Session;
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        let frame = |app: &mut App, ev: egui::Event| {
            let mut out = ctx.run_ui(egui::RawInput { events: vec![ev], focused: true, ..Default::default() }, |ui| app.handle_keys(ui.ctx()));
            let copied = out.platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(t) if t.starts_with("AbleCraft")));
            out.textures_delta.clear();
            copied
        };
        assert!(frame(&mut app, egui::Event::Copy), "text left on the system clipboard");
        assert!(app.clipboard.is_some());
        app.view = View::Arrange;
        app.sel.set_clip(None);
        let _ = frame(&mut app, egui::Event::Paste("AbleCraft: Copied clip".into()));
        assert_eq!(app.song.tracks[t].arrangement.len(), 1, "pasted into the Arrangement");
    }
}

/// Opening a Set reads it and decodes its samples on a worker: the window goes on drawing with
/// the Set before in place and an "Opening..." note, and the Set opened is put in place when it
/// arrives, with its notices - an AbleCraft Set and a Live Set alike; a change made meanwhile
/// wins (#799).
#[cfg(test)]
mod open_in_background_tests {
    use super::*;
    use crate::testui::Harness;

    type S = (App, Harness, eframe::Frame);

    fn set_up() -> S {
        let mut app = App::for_tests();
        app.view = View::Session;
        app.song.tempo = 99.0;
        app.changed();
        app.finish_edit();
        let h = Harness::new(1400.0, 900.0);
        crate::craftui::install(&h.ctx);
        let mut s = (app, h, eframe::Frame::_new_kittest());
        run(&mut s);
        s
    }

    /// One frame of the whole app; returns (it would hang while a Set loads on its thread).
    fn run(s: &mut S) {
        let (app, h, frame) = s;
        crate::craftui::root_input(&h.ctx);
        let mut view = |ui: &mut egui::Ui| eframe::App::ui(app, ui, frame);
        h.frame(vec![], &mut view);
    }

    /// Frames until `done` holds (at most 10 s).
    fn until(s: &mut S, done: impl Fn(&App) -> bool) {
        let t0 = std::time::Instant::now();
        while !done(&s.0) && t0.elapsed().as_secs() < 10 {
            run(s);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// Opening `p` held back by the test gate: frames still draw, the Set before stays in
    /// place and the note says it is opening; then released. Returns the gate's sender.
    fn open_held(s: &mut S, p: &std::path::Path) {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        OPEN_GATES.lock().unwrap().push((p.to_path_buf(), rx));
        s.0.open_path(p);
        for _ in 0..3 {
            run(s);
        }
        assert_eq!(s.0.song.tempo, 99.0, "the Set before stays in place while the other loads");
        assert!(s.0.opening.is_some() && s.0.status.contains("Opening"), "the note says it is opening: {}", s.0.status);
        let _ = tx.send(());
    }

    #[test]
    fn an_ablecraft_set_opens_while_the_window_draws() {
        let td = crate::test_dir::TestDir::new("open-bg");
        // a test Set: a decoded sample, one on another computer, a tempo of its own
        let wav = td.join("hit.wav");
        let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&wav, spec).unwrap();
        for i in 0..4800 {
            w.write_sample(((i as f32 * 0.05).sin() * 8000.0) as i16).unwrap();
        }
        w.finalize().unwrap();
        let mut other = App::for_tests();
        other.song.tempo = 133.0;
        let t = other.song.add_track(TrackKind::Audio, 0);
        for (k, path) in [wav.to_string_lossy().to_string(), r"\\nas-test\share\loop.wav".to_string()].into_iter().enumerate() {
            let mut c = crate::model::Clip::midi("s", [0, 0, 0], 4.0);
            c.audio = Some(crate::model::AudioRef { path, data: None });
            other.song.tracks[t].arrangement.push(crate::model::ArrClip::new(k as f64 * 4.0, 4.0, c));
        }
        other.finish_edit();
        let p = td.join("Test Set.ablecraft");
        other.write_set(&p).unwrap();
        let mut s = set_up();
        open_held(&mut s, &p);
        until(&mut s, |a| a.song.tempo == 133.0);
        assert_eq!(s.0.song.tempo, 133.0, "the Set opened is in place once it has arrived: {}", s.0.status);
        assert_eq!(s.0.path.as_deref(), Some(p.as_path()));
        let audio = s.0.song.tracks.iter().flat_map(|t| t.arrangement.iter()).filter_map(|a| a.clip.audio.as_ref()).find(|a| a.path.ends_with("hit.wav")).expect("the sample's clip");
        assert!(audio.data.is_some(), "its sample was decoded");
        // (a `\\server\share` path is another computer on Windows only; elsewhere a sample not
        // found - `library::is_network_path`)
        let notice = if cfg!(windows) { "on another computer" } else { "not found" };
        assert!(s.0.status.contains(notice), "its notices still come: {}", s.0.status);
    }

    #[test]
    fn a_live_set_opens_while_the_window_draws() {
        use std::io::Write;
        let td = crate::test_dir::TestDir::new("open-bg-als");
        let p = td.join("Song.als");
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(crate::als::tests::SET.as_bytes()).unwrap();
        std::fs::write(&p, gz.finish().unwrap()).unwrap();
        let mut s = set_up();
        open_held(&mut s, &p);
        until(&mut s, |a| a.song.tracks.len() == 3);
        assert_eq!(s.0.song.tracks.len(), 3, "the Live Set is in place once it has arrived: {}", s.0.status);
        assert!(s.0.status.contains("Opened"), "{}", s.0.status);
    }

    #[test]
    fn a_change_made_meanwhile_wins() {
        let td = crate::test_dir::TestDir::new("open-bg-edit");
        let mut other = App::for_tests();
        other.song.tempo = 133.0;
        other.finish_edit();
        let p = td.join("Other.ablecraft");
        other.write_set(&p).unwrap();
        let mut s = set_up();
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        OPEN_GATES.lock().unwrap().push((p.clone(), rx));
        s.0.open_path(&p);
        run(&mut s);
        // an edit while it loads
        s.0.song.tempo = 100.0;
        s.0.changed();
        s.0.finish_edit();
        let _ = tx.send(());
        until(&mut s, |a| a.opening.is_none());
        assert_eq!(s.0.song.tempo, 100.0, "the edited Set stays: {}", s.0.status);
        assert!(s.0.status.contains("wasn't opened"), "it says why: {}", s.0.status);
    }
}

/// Commands with nothing to act on are reported as not done to assistants and the control
/// channel - one of each family: history, clipboard, clip edits, deleting, creating, the time
/// commands - and the same commands with something to act on as done (#741).
#[cfg(test)]
mod command_done_tests {
    use super::*;

    #[test]
    fn commands_with_nothing_to_act_on_are_not_done() {
        let ctx = egui::Context::default();
        let mut app = App::for_tests();
        app.view = View::Arrange;
        let t = app.song.add_track(TrackKind::Midi, 0);
        app.finish_edit();
        app.undo.clear();
        app.redo.clear();
        // (nothing picked but Main, which isn't duplicated or deleted)
        app.sel.set_clip(None);
        app.sel.set_track(TrackRef::Master);
        app.arr_sel = None;
        for id in ["edit.undo", "edit.redo", "edit.copy", "edit.cut", "edit.duplicate", "edit.delete", "edit.quantize", "edit.consolidate", "create.fade"] {
            assert!(!app.run_command(&ctx, id), "{id} with nothing to act on is reported as not done");
        }
        // something to act on: a clip picked
        app.song.tracks[t].arrangement.push(crate::model::ArrClip::new(0.0, 4.0, Clip::midi("c", [0, 0, 0], 4.0)));
        app.changed();
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        for id in ["edit.copy", "edit.duplicate"] {
            assert!(app.run_command(&ctx, id), "{id} with a clip picked is done");
            app.finish_edit();
        }
        assert!(app.run_command(&ctx, "edit.undo"), "an Undo with a step to undo is done");
        assert!(app.run_command(&ctx, "edit.redo"), "and a Redo after it");
    }
}

/// The dividers between the panels are CraftLibs press targets: a splitter named for what it
/// sizes, and a drag on it still hands its movement to the panel.
#[cfg(test)]
mod splitter_tests {
    use super::App;
    use egui::{Event, Rect, pos2, vec2};

    #[test]
    fn a_splitter_is_named_and_drags() {
        let mut app = App::for_tests();
        let mut h = crate::testui::Harness::new(400.0, 300.0);
        let r = Rect::from_min_size(pos2(200.0, 0.0), vec2(6.0, 300.0));
        let mut moved = 0.0f32;
        let mut view = |ui: &mut egui::Ui| moved += app.splitter(ui, "browser", r, true);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.find("Browser Width").is_some(), "named: {:?}", h.labels());
        let at = r.center();
        let b = crate::testui::button;
        h.frame(vec![Event::PointerMoved(at)], &mut view);
        h.frame(vec![b(at, true)], &mut view);
        for k in 1..=5 {
            h.frame(vec![Event::PointerMoved(at + vec2(8.0 * k as f32, 0.0))], &mut view);
        }
        h.frame(vec![b(at + vec2(40.0, 0.0), false)], &mut view);
        drop(view);
        assert!(moved > 20.0, "the drag's movement reached the panel: {moved}");
    }
}

/// A control surface or pad grid whose output port opens after the app started gets its whole
/// state once the port is there - the motor faders' places and every light - not only what
/// changes later (#827: the first feedback was counted as sent with no port to send it on).
#[cfg(test)]
mod late_output_feedback_tests {
    use super::App;

    #[test]
    fn feedback_built_before_an_output_is_sent_in_full_once_it_arrives() {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        for k in 0..3 {
            app.song.add_track(crate::model::TrackKind::Midi, k);
        }
        app.prefs.surface_in = vec!["Fader Box".into()];
        app.prefs.grid_in = vec!["Pad Grid".into()];
        let (tx, rx) = std::sync::mpsc::sync_channel::<crate::midi_out::OutMsg>(4096);
        app.lights_tx = Some(tx);
        // no output ports yet (the outputs open later)
        app.midi_out_ports = vec![];
        app.surface_feedback();
        app.grid_feedback();
        assert!(rx.try_iter().next().is_none(), "nothing can go out yet");
        // the outputs arrive
        app.midi_out_ports = vec!["Fader Box".into(), "Pad Grid".into()];
        app.surface_feedback();
        app.grid_feedback();
        let sent: Vec<crate::midi_out::OutMsg> = rx.try_iter().collect();
        let faders = sent.iter().filter(|(p, m)| *p == 0 && m[0] & 0xF0 == 0xE0).count();
        assert!(faders >= 4, "the three tracks' faders and the master's go out: {faders} of {sent:?}");
        assert!(sent.iter().any(|(p, _)| *p == 1), "the pad grid's lights go out too");
    }
}

/// Cut, Copy, Paste, Duplicate and Delete on what is picked, and where a paste goes (cycle 14).
#[cfg(test)]
mod picked_things_tests {
    use super::*;

    fn clip(name: &str, len: f64) -> Clip {
        Clip::midi(name, [0, 0, 0], len)
    }

    /// An empty Set in the Arrangement with `n` MIDI tracks named T0, T1, ...
    fn app(n: usize) -> App {
        let mut app = App::for_tests();
        app.song = Song::empty();
        for k in 0..n {
            app.song.add_track(TrackKind::Midi, k);
            app.song.tracks[k].name = format!("T{k}");
        }
        app.song.fix();
        app.view = View::Arrange;
        app.detail = DetailMode::Devices;
        app.finish_edit();
        app
    }

    fn names(app: &App) -> Vec<&str> {
        app.song.tracks.iter().map(|t| t.name.as_str()).collect()
    }

    fn pick(app: &mut App, t: TrackRef, ctrl: bool) {
        app.pick_track_header(t, egui::Modifiers { ctrl, command: ctrl, ..Default::default() });
    }

    /// Ctrl+X with several Arrangement clips picked cuts the one clip it copies (#1142).
    #[test]
    fn cut_takes_only_the_clip_it_copied() {
        let mut app = app(1);
        app.song.tracks[0].arrangement = (0..3).map(|k| ArrClip::new(k as f64 * 4.0, 4.0, clip(&format!("c{k}"), 4.0))).collect();
        app.finish_edit();
        app.sel.set_multi(vec![(0, 0), (0, 1), (0, 2)]);
        app.sel.set_clip(Some(ClipSel::Arr(0, 1)));
        app.copy(true);
        let left: Vec<&str> = app.song.tracks[0].arrangement.iter().map(|a| a.clip.name.as_str()).collect();
        assert_eq!(left, ["c0", "c2"]);
        assert!(matches!(&app.clipboard, Some(Clipboard::Arr(a)) if a.clip.name == "c1"));
    }

    /// Delete is for the thing picked last: a locator only until a track, a device or a clip is
    /// picked (#1148).
    #[test]
    fn delete_leaves_a_locator_picked_before_the_track() {
        let locators = |app: &mut App| {
            app.song.locators = vec![crate::model::Locator { beat: 8.0, name: "A".into() }];
            app.sel.set_clip(None);
            app.sel_locator = Some(0);
            app.keep_locator_pick();
        };
        // the locator alone: it goes
        let mut a = app(2);
        locators(&mut a);
        a.delete_selected();
        assert!(a.song.locators.is_empty());
        // a track's title clicked since
        locators(&mut a);
        pick(&mut a, TrackRef::Track(1), false);
        a.delete_selected();
        assert_eq!((names(&a), a.song.locators.len()), (vec!["T0"], 1));
        // a device clicked since (as its title does: the device, and no clip)
        let d = a.song.device("midi_arp").unwrap();
        a.song.tracks[0].devices.push(d);
        a.finish_edit();
        locators(&mut a);
        a.sel.set_device(Some(0));
        a.sel.set_clip(None);
        a.delete_selected();
        assert_eq!((a.song.tracks[0].devices.len(), a.song.locators.len()), (0, 1));
    }

    /// A sample dropped in the band under the Arrangement's tracks lands on the timeline (#1149).
    #[test]
    fn a_sample_in_the_empty_band_goes_on_the_timeline() {
        let mut app = app(1);
        let dir = crate::test_dir::TestDir::new("band-1149");
        let wav = dir.join("hit.wav");
        crate::engine::write_render(&vec![0.1; 48_000 * 2], &wav.to_string_lossy(), 48_000).unwrap();
        app.add_item(&BrowserItem::Sample(wav.clone()), DropTarget::NewTrackAt(16.0));
        let t = app.song.tracks.last().unwrap();
        assert_eq!(t.arrangement.iter().map(|a| a.start).collect::<Vec<_>>(), [16.0], "on the new track's lane at bar 5");
        assert!(t.slots.iter().all(Option::is_none), "and in no slot");
    }

    /// Pasted notes go after the picked ones, or at the insert mark with none picked (#1152).
    #[test]
    fn notes_are_pasted_at_the_insert_mark() {
        let mut app = app(1);
        let mut c = clip("n", 16.0);
        c.notes = vec![Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        app.set_clipboard(Clipboard::Notes(c.notes.clone()));
        app.song.tracks[0].slots[0] = Some(c);
        app.view = View::Session;
        app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
        app.sel.set_notes(vec![]);
        app.pr_insert = app.song.tracks[0].slots[0].as_ref().map(|c| (c.id, 8.0));
        app.paste();
        let starts = |app: &App| app.song.tracks[0].slots[0].as_ref().unwrap().notes.iter().map(|n| n.start).collect::<Vec<_>>();
        assert_eq!(starts(&app), [0.0, 8.0]);
        // (the pasted note is picked now: the next one goes after it)
        app.paste();
        assert_eq!(starts(&app), [0.0, 8.0, 9.0]);
    }

    /// A clip is pasted at the insert marker, wherever the grid put it (#1153); one with Loop
    /// off as long as it plays, to its End marker (#1157).
    #[test]
    fn a_clip_is_pasted_at_the_marker_as_long_as_it_plays() {
        let mut app = app(1);
        let mut c = clip("tail", 4.0);
        c.looping = false;
        c.start_marker = 1.0;
        c.end_marker = 8.0;
        app.song.tracks[0].slots[0] = Some(c.clone());
        app.set_clipboard(Clipboard::Clip(c));
        app.sel.set_track(TrackRef::Track(0));
        app.sel.set_clip(None);
        app.start_marker = 2.75;
        app.paste();
        let at = |app: &App| app.song.tracks[0].arrangement.iter().map(|a| (a.start, a.len)).collect::<Vec<_>>();
        assert_eq!(at(&app), [(2.75, 7.0)]);
        // Copy to Arrangement too
        app.song.tracks[0].arrangement.clear();
        app.clip_to_arrangement(0, 0);
        assert_eq!(at(&app), [(0.0, 7.0)]);
        // (a looping one stays its loop's length)
        let mut l = clip("loop", 4.0);
        l.end_marker = 8.0;
        assert_eq!(crate::model::once_len(&l), 4.0);
    }

    /// In the Session View a clip pasted with a track's title picked goes into that track's
    /// first empty slot, not into the Arrangement out of sight (#1154).
    #[test]
    fn a_paste_on_a_track_title_stays_in_the_session_view() {
        let mut app = app(2);
        app.view = View::Session;
        app.song.tracks[1].slots[0] = Some(clip("there", 4.0));
        app.song.tracks[1].arrangement = vec![ArrClip::new(0.0, 8.0, clip("lane", 8.0))];
        app.finish_edit();
        app.set_clipboard(Clipboard::Clip(clip("new", 4.0)));
        pick(&mut app, TrackRef::Track(1), false);
        app.paste();
        let t = &app.song.tracks[1];
        assert_eq!(t.arrangement.iter().map(|a| a.len).collect::<Vec<_>>(), [8.0], "the lane is left alone");
        assert_eq!(t.slots.iter().flatten().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["there", "new"]);
        assert_eq!(app.sel.clip(), Some(ClipSel::Slot(1, 1)));
    }

    /// Copy, Cut and Duplicate work on the picked device, then on the picked tracks and
    /// returns (#1155).
    #[test]
    fn the_shortcuts_take_the_picked_device_or_tracks() {
        let mut app = app(3);
        let d = app.song.device("midi_arp").unwrap();
        app.song.tracks[0].devices.push(d);
        app.finish_edit();
        let kinds = |app: &App| app.song.tracks[0].devices.iter().map(|d| d.kind.clone()).collect::<Vec<_>>();
        app.sel.set_track(TrackRef::Track(0));
        app.sel.set_clip(None);
        app.sel.set_device(Some(0));
        app.duplicate_selected();
        assert_eq!((kinds(&app).len(), app.song.tracks.len()), (2, 3), "the device, not its track");
        assert_ne!(app.song.tracks[0].devices[0].uid, app.song.tracks[0].devices[1].uid);
        assert_eq!(app.sel.device(), Some(1), "the copy is picked");
        app.copy(true);
        assert_eq!(kinds(&app).len(), 1);
        app.paste();
        assert_eq!(kinds(&app), ["midi_arp", "midi_arp"]);
        // two picked tracks
        pick(&mut app, TrackRef::Track(0), false);
        pick(&mut app, TrackRef::Track(2), true);
        app.copy(true);
        assert_eq!(names(&app), ["T1"]);
        pick(&mut app, TrackRef::Track(0), false);
        app.paste();
        assert_eq!(names(&app), ["T1", "T0", "T2"], "both come back, in their order");
        // a return is duplicated
        app.song.returns.push(app.song.tracks[0].clone());
        app.song.fix();
        let n = app.song.returns.len();
        pick(&mut app, TrackRef::Return(n - 1), false);
        app.duplicate_selected();
        assert_eq!(app.song.returns.len(), n + 1);
    }

    /// The track menu works on every picked track when the one clicked is among them (#1164).
    #[test]
    fn the_track_menu_takes_every_picked_track() {
        let mut app = app(4);
        pick(&mut app, TrackRef::Track(0), false);
        pick(&mut app, TrackRef::Track(2), true);
        assert_eq!(app.menu_tracks(TrackRef::Track(2)), [0, 2]);
        assert_eq!(app.menu_tracks(TrackRef::Track(1)), [1], "one that isn't picked: it alone");
        app.duplicate_tracks(&[0, 2]);
        assert_eq!(names(&app), ["T0", "T0 Copy", "T1", "T2", "T2 Copy", "T3"]);
        app.delete_tracks(&[0, 3]);
        assert_eq!(names(&app), ["T0 Copy", "T1", "T2 Copy", "T3"]);
        // a picked group stands for its own tracks: they aren't taken twice
        app.song.group_tracks(&[1, 2]);
        app.song.fix();
        let all: Vec<usize> = (0..app.song.tracks.len()).collect();
        assert_eq!(app.song.outermost(&all).len(), 3);
        let n = app.song.tracks.len();
        app.copy_tracks(&all, false);
        assert!(matches!(&app.clipboard, Some(Clipboard::Tracks(b)) if b.len() == n));
    }

    /// The menu's own rows: right-click a picked track, click Cut, Copy, Duplicate or Delete, and
    /// all the picked ones are taken (#1164).
    #[test]
    fn the_track_menus_rows_take_every_picked_track() {
        for (row, left, copied) in [
            ("Cut", vec!["T2"], 2),
            ("Copy", vec!["T0", "T1", "T2"], 2),
            ("Duplicate", vec!["T0", "T0 Copy", "T1", "T1 Copy", "T2"], 0),
            ("Delete", vec!["T2"], 0),
        ] {
            let mut app = app(3);
            pick(&mut app, TrackRef::Track(0), false);
            pick(&mut app, TrackRef::Track(1), true);
            click_track_menu(&mut app, 1, row);
            assert_eq!(names(&app), left, "{row}");
            assert_eq!(match &app.clipboard {
                Some(Clipboard::Tracks(b)) => b.len(),
                None => 0,
                Some(_) => 1,
            }, copied, "{row}");
        }
    }

    /// Clicks the row named `row` of track `t`'s right-click menu.
    pub(super) fn click_track_menu(app: &mut App, t: usize, row: &str) {
        let mut h = crate::testui::Harness::new(400.0, 1200.0);
        let mut view = |ui: &mut egui::Ui| app.track_menu(ui, TrackRef::Track(t), false);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.click_label(row, &mut view), "{row}: {:?}", h.labels());
        for f in std::mem::take(&mut app.later) {
            f(app);
        }
    }

    /// A pasted clip keeps the groove it was copied with, in another Set or after its pool
    /// changed (#1158).
    #[test]
    fn a_pasted_clip_keeps_its_own_groove() {
        use crate::model::PoolGroove;
        let groove = |name: &str, shift: f64| PoolGroove::new(crate::library::GrooveFile { format: "ablecraft-groove".into(), version: 1, name: name.into(), grid: 0.25, length: 0.5, timing: vec![0.0, shift], velocity: vec![-1.0; 2] });
        let mut app = app(1);
        app.view = View::Session;
        app.song.groove_pool = vec![groove("Light", 0.02)];
        let mut c = clip("g", 4.0);
        c.groove = Some(0);
        app.song.tracks[0].slots[0] = Some(c);
        app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
        app.copy(false);
        // pasted beside itself: the same pool entry
        app.sel.set_clip(Some(ClipSel::Slot(0, 1)));
        app.paste();
        assert_eq!((app.song.groove_pool.len(), app.song.tracks[0].slots[1].as_ref().unwrap().groove), (1, Some(0)));
        // another Set, whose pool starts with a heavy swing - by the same name
        let mut other = Song::empty();
        other.add_track(TrackKind::Midi, 0);
        other.groove_pool = vec![groove("Light", 0.2)];
        app.replace_song(other, None);
        app.view = View::Session;
        app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
        app.paste();
        let g = app.song.tracks[0].slots[0].as_ref().unwrap().groove.unwrap();
        assert_eq!(app.song.groove_pool[g].groove.timing, [0.0, 0.02], "its own feel");
        assert_eq!(app.song.groove_pool.len(), 2);
        assert_ne!(app.song.groove_pool[0].groove.name, app.song.groove_pool[1].groove.name, "told apart in the pool");
        // Paste Time's clips and a whole track's too
        app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, app.song.tracks[0].slots[0].clone().unwrap())];
        app.set_clipboard(Clipboard::Time(app.song.copy_time(0.0, 4.0)));
        app.remove_pool_groove(0);
        app.remove_pool_groove(0);
        app.start_marker = 8.0;
        app.paste();
        let c = &app.song.tracks[0].arrangement.last().unwrap().clip;
        assert_eq!(c.groove.map(|g| app.song.groove_pool[g].groove.timing.clone()), Some(vec![0.0, 0.02]), "put back in the pool");
    }

    /// Next and Previous step over the tracks inside a folded group (#1138).
    #[test]
    fn next_and_previous_pick_only_tracks_that_show() {
        let mut app = app(4);
        app.song.group_tracks(&[1, 2]);
        app.song.fix();
        let g = app.song.tracks.iter().position(|t| t.is_group).unwrap();
        app.song.tracks[g].group_folded = true;
        let last = app.song.tracks.len() - 1;
        app.sel.set_track(TrackRef::Track(g));
        app.select_neighbor_track(1);
        assert_eq!(app.sel.track(), TrackRef::Track(last));
        app.select_neighbor_track(-1);
        assert_eq!(app.sel.track(), TrackRef::Track(g));
        app.select_neighbor_track(-1);
        app.select_neighbor_track(-1);
        assert_eq!(app.sel.track(), TrackRef::Track(last), "round from the first to the last");
    }

    /// A Rename dialog open while another Set arrives closes: it named a track of the Set
    /// before by its place (#1176).
    #[test]
    fn rename_closes_when_another_set_opens() {
        let mut app = app(1);
        app.renaming = Some((Rename::Track(TrackRef::Track(0)), "Typed for the old one".into()));
        app.renaming_gen = Some(app.own_edits());
        let mut other = Song::empty();
        other.add_track(TrackKind::Midi, 0);
        app.replace_song(other, None);
        assert!(app.renaming.is_none() && app.renaming_gen.is_none());
    }

    /// Capture MIDI takes the keys still held, up to that moment; with nothing to take, what was
    /// played stays (#1151).
    #[test]
    fn capture_takes_the_keys_still_held() {
        let mut app = app(1);
        app.sel.set_track(TrackRef::Track(0));
        app.song.tempo = 60.0;
        let now = app.idle_secs();
        app.capture_buf = vec![(None, 60, true, 100, now - 3.0, 0), (None, 60, false, 0, now - 2.0, 0), (None, 64, true, 90, now - 1.0, 0), (None, 67, true, 90, now - 1.0, 0)];
        app.capture_midi();
        let c = app.song.tracks[0].slots.iter().flatten().next().expect("a clip");
        let mut got: Vec<(u8, bool)> = c.notes.iter().map(|n| (n.pitch, (n.len - 1.0).abs() < 0.2)).collect();
        got.sort_unstable();
        assert_eq!(got, [(60, true), (64, true), (67, true)], "the held chord too, as long as it was held");
        // only a key-up left over: nothing to capture, and it isn't thrown away
        app.capture_buf = vec![(None, 60, false, 0, now, 0)];
        app.capture_midi();
        assert_eq!(app.capture_buf.len(), 1);
    }

    /// A rack preset of the original's dropped in names the samples it couldn't open, beside the
    /// devices it couldn't bring (#1242).
    #[test]
    fn a_dropped_rack_preset_names_its_missing_samples() {
        let dir = crate::test_dir::TestDir::new("adg-1242");
        let rack = |devs: &str| format!("<Ableton><GroupDevicePreset><Device><InstrumentGroupDevice><Branches><InstrumentBranch><DeviceChain><MidiToAudioDeviceChain><Devices>{devs}</Devices></MidiToAudioDeviceChain></DeviceChain></InstrumentBranch></Branches></InstrumentGroupDevice></Device></GroupDevicePreset></Ableton>");
        let simpler = r#"<OriginalSimpler><Player><MultiSampleMap><SampleParts><MultiSamplePart><SampleRef><FileRef><Path Value="Q:/away/Gone Pluck.wav"/></FileRef></SampleRef></MultiSamplePart></SampleParts></MultiSampleMap></Player></OriginalSimpler>"#;
        for (devs, says, not) in [(simpler.to_string(), vec!["Gone Pluck.wav", "Locate Missing Samples"], "no AbleCraft version"), (format!("{simpler}<SomethingUnknown/>"), vec!["Gone Pluck.wav", "SomethingUnknown"], "\u{1}")] {
            let p = dir.join("Pluck.adg");
            std::fs::write(&p, rack(&devs)).unwrap();
            let mut app = app(1);
            app.sel.set_track(TrackRef::Track(0));
            app.add_item(&BrowserItem::Kit(p), DropTarget::Chain);
            assert!(app.song.tracks[0].devices.iter().any(|d| d.is_rack()), "it comes in: {}", app.status);
            let notice = app.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default();
            assert!(says.iter().all(|s| notice.contains(s)) && !notice.contains(not), "{notice}");
        }
    }

    /// A note played on the computer keyboard ends when its key comes up, whatever goes on by then:
    /// Ctrl or Alt held, a name being typed, the computer keyboard switched off (#1271).
    #[test]
    fn a_note_keys_release_always_ends_its_note() {
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let alt = egui::Modifiers { alt: true, ..Default::default() };
        let ways: [(Way, egui::Modifiers); 4] = [
            (("Ctrl held", |_| {}), ctrl),
            (("Alt held", |_| {}), alt),
            (("a name typed", |a| a.renaming = Some((Rename::Track(TrackRef::Track(0)), "x".into()))), Default::default()),
            (("the keyboard switched off", |a| a.keys_on = false), Default::default()),
        ];
        for ((what, then), modifiers) in ways {
            let mut app = app(1);
            app.keys_on = true;
            app.song.tracks[0].arm = true;
            app.finish_edit();
            let ctx = egui::Context::default();
            let key = |app: &mut App, pressed, modifiers| {
                let c = ctx.clone();
                let e = egui::Event::Key { key: Key::A, physical_key: Some(Key::A), pressed, repeat: false, modifiers };
                ctx.run_ui(egui::RawInput { events: vec![e], focused: true, ..Default::default() }, |_| app.handle_keys(&c)).drop_without_applying_deltas();
            };
            key(&mut app, true, Default::default());
            assert_eq!(app.held_keys.len(), 1, "{what}: it plays");
            app.engine.lock().live.clear();
            then(&mut app);
            key(&mut app, false, modifiers);
            assert!(app.held_keys.is_empty(), "{what}");
            let sent: Vec<bool> = app.engine.lock().live.iter().map(|e| e.on).collect();
            assert_eq!(sent, [false], "{what}: its note-off");
        }
    }

    /// Setting what is set already is no edit, so Redo stays (#1273): a scene's own tempo and
    /// signature, a tapped tempo, a controller's fader and Pan, Pan Centre, and Clear Envelope.
    #[test]
    fn setting_what_is_set_already_keeps_redo() {
        use crate::surface::Act;
        let click = |app: &mut App, id: egui::Id, menu: Option<&str>| {
            let mut h = crate::testui::Harness::new(1600.0, 900.0);
            let mut view = |ui: &mut egui::Ui| if app.view == View::Session { app.session_view(ui) } else { app.arrange_view(ui) };
            h.click_id(id, menu.is_some(), &mut view);
            if let Some(row) = menu {
                assert!(h.click_label(row, &mut view), "{row}");
            }
        };
        type Step<'a> = Box<dyn Fn(&mut App) + 'a>;
        let steps: Vec<(&str, Step)> = vec![
            ("a scene", Box::new(|a| a.launch_scene(0))),
            ("a tapped tempo", Box::new(|a| {
                a.tap_times.clear();
                a.tap_tempo(10.0);
                a.tap_tempo(10.5);
            })),
            ("a fader", Box::new(|a| a.surface_act(Act::Volume { strip: 0, db: -6.0 }))),
            ("the Main fader", Box::new(|a| a.surface_act(Act::MasterVolume(-3.0)))),
            ("Pan at its end", Box::new(|a| a.surface_act(Act::Pan { strip: 1, steps: 60 }))),
            ("Pan Centre on a controller", Box::new(|a| a.surface_act(Act::PanCentre(0)))),
            ("Pan Centre", Box::new(|a| {
                a.view = View::Session;
                a.show_mixer = true;
                click(a, egui::Id::new(("pancentre", a.song.tracks[0].uid)), None);
            })),
            ("Clear Envelope", Box::new(|a| {
                a.view = View::Arrange;
                click(a, egui::Id::new(("autolane", a.song.tracks[1].uid)), Some("Clear Envelope"));
            })),
            ("Clear All Envelopes", Box::new(|a| {
                a.view = View::Arrange;
                click(a, egui::Id::new(("autolane", a.song.tracks[1].uid)), Some("Clear All Envelopes"));
            })),
        ];
        for (what, step) in steps {
            let mut app = app(2);
            let synth = app.song.device("duo_synth").expect("an instrument");
            app.song.tracks[0].devices = vec![synth.clone()];
            app.song.tracks[1].devices = vec![synth];
            app.song.scenes = vec![crate::model::Scene::new("1".to_string())];
            app.auto_show.insert(app.song.tracks[1].uid);
            // first what each asks for is something else: every one is an edit
            app.song.scenes[0].tempo = Some(120.0);
            app.song.scenes[0].sig = Some((3, 4));
            app.song.tempo = 100.0;
            app.song.tracks[0].pan = 0.5;
            app.song.tracks[1].ensure_auto(AutoTarget::Volume, 8.0);
            app.changed();
            app.finish_edit();
            let edits = app.changes;
            step(&mut app);
            app.finish_edit();
            assert!(app.changes > edits, "{what}: a change is an edit");
            // and then it is there: something undone can still be redone after it
            app.song.tracks[0].name = "renamed".into();
            app.changed();
            app.finish_edit();
            app.undo();
            assert_eq!(app.redo.len(), 1);
            let edits = app.changes;
            step(&mut app);
            app.finish_edit();
            assert_eq!((app.redo.len(), app.changes), (1, edits), "{what}: Redo is gone");
        }
    }

    /// Commands that change nothing are no edit: Redo stays and the Set isn't marked (#1166).
    #[test]
    fn quantizing_what_is_on_the_grid_is_no_edit() {
        let mut app = app(1);
        let mut c = clip("q", 4.0);
        c.notes = vec![Note { pitch: 60, start: 1.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        app.song.tracks[0].slots[0] = Some(c);
        app.finish_edit();
        app.view = View::Session;
        app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
        app.pr_grid = 0.25;
        let changes = app.changes;
        app.quantize_selected();
        assert_eq!(app.changes, changes);
        app.song.tracks[0].slots[0].as_mut().unwrap().notes[0].start = 1.1;
        app.quantize_selected();
        assert_eq!((app.changes, app.song.tracks[0].slots[0].as_ref().unwrap().notes[0].start), (changes + 1, 1.0));
        // key 0 on an empty slot (the computer keyboard off, which takes the keys for notes)
        app.keys_on = false;
        app.finish_edit();
        app.view = View::Session;
        app.sel.set_clip(Some(ClipSel::Slot(0, 1)));
        let ctx = egui::Context::default();
        let press = egui::Event::Key { key: Key::Num0, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        let act = |app: &mut App| {
            let c = ctx.clone();
            let mut release = press.clone();
            if let egui::Event::Key { pressed, .. } = &mut release {
                *pressed = false;
            }
            ctx.run_ui(egui::RawInput { events: vec![press.clone(), release], focused: true, ..Default::default() }, |_| app.handle_keys(&c)).drop_without_applying_deltas();
        };
        let changes = app.changes;
        act(&mut app);
        assert_eq!(app.changes, changes, "an empty slot");
        app.sel.set_clip(Some(ClipSel::Slot(0, 0)));
        act(&mut app);
        assert!(app.changes > changes && !app.song.tracks[0].slots[0].as_ref().unwrap().active, "a clip is switched off");
    }
}
