//! `ablecraft --stress [report.md]`: pushes AbleCraft hard and reports what held.
//!
//! - **Engine:** the 3-minute demo song's seven tracks copied 1, 2, 4... times, rendered at
//!   48 kHz, until it no longer keeps up with real time; the largest Set that still does (with
//!   the headroom an audio interface needs) is the result.
//! - **Editing:** thousands of random edits - tracks, groups, clips, notes, devices, returns,
//!   scenes, time edits, undo and redo - each followed by checks: the Set is consistent, the
//!   engine renders it without a single bad number, and a save opens again unchanged.
//! - **Files:** a giant Set (128 tracks x 64 scenes of clips) saved, opened and copied for undo.
//! - **Torture:** everything at once - a huge Set under a pile of effects reordered round after
//!   round (tracks, devices, scenes, clips), undone and redone, the transport hammered, blocks of
//!   every size checked, and exports in every format running on threads beside it.

use crate::engine::{Rt, flush_denormals};
use crate::model::*;
use std::time::Instant;

/// A small random number source (xorshift64) so a run repeats for a seed.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// `copies` of the demo song's tracks in one Set (each copy plays the whole arrangement).
pub fn stacked_song(copies: usize) -> Song {
    let base = crate::demo_song3::song();
    let mut s = base.clone();
    for k in 1..copies.max(1) {
        for t in &base.tracks {
            let i = s.add_track(TrackKind::Midi, s.tracks.len());
            let uid = s.tracks[i].uid;
            let mut nt = t.clone();
            nt.uid = uid;
            nt.name = format!("{} {}", t.name, k + 1);
            for d in &mut nt.devices {
                d.uid = s.uid();
            }
            // (no device automation - it would point at the old uids)
            nt.auto.clear();
            s.tracks[i] = nt;
        }
    }
    // every copy turned down alike, the first too, and no volume lane to put a fader back to
    // full: all 64 played at full level, clipping the mix (#302)
    if copies > 1 {
        for t in &mut s.tracks {
            t.volume_db -= 6.0 * (copies as f32).log2();
            t.auto.retain(|l| l.target != AutoTarget::Volume);
        }
    }
    s.fix();
    s
}

/// An offline engine for `song` playing the arrangement from `from_beat`, started as Play from
/// there: the notes begun before it are chased, so every voice of a busy part is measured, and
/// the session clock starts with the song (#452). The capacity test and the benchmark use it.
pub(crate) fn playing_from(song: &Song, sr: f32, from_beat: f64) -> Rt {
    let mut rt = Rt::new_offline(song, sr);
    rt.back_to_arrangement();
    rt.locate(from_beat);
    rt.play();
    rt
}

/// Renders `secs` of `song` from `from_beat` offline; returns times real time.
fn realtime_factor(song: &Song, from_beat: f64, secs: f64) -> f64 {
    flush_denormals();
    let sr = 48_000.0;
    let mut rt = playing_from(song, sr, from_beat);
    let total = (secs * sr as f64) as usize;
    let t0 = Instant::now();
    let mut done = 0;
    while done < total {
        let n = (total - done).min(256);
        rt.render(n);
        done += n;
    }
    secs / t0.elapsed().as_secs_f64().max(1e-9)
}

/// What the engine part found: (copies, tracks, devices, times real time) per size tried.
pub fn engine_capacity(max_copies: usize, secs: f64) -> Vec<(usize, usize, usize, f64)> {
    let mut rows = vec![];
    let mut copies = 1;
    while copies <= max_copies {
        let s = stacked_song(copies);
        let devices: usize = s.tracks.iter().chain(&s.returns).chain(std::iter::once(&s.master)).map(|t| t.devices.len()).sum();
        // the drop (bar 65): every track busy
        let f = realtime_factor(&s, 64.0 * 4.0, secs);
        rows.push((copies, s.tracks.len(), devices, f));
        if f < 1.0 {
            break;
        }
        copies *= 2;
    }
    rows
}

/// Checks the Set holds together; the first problem found, if any.
pub fn check(s: &Song) -> Result<(), String> {
    let n = s.scenes.len();
    let mut uids = std::collections::HashSet::new();
    // (Main's too: a track found by its id could be Main - #1660)
    for t in s.tracks.iter().chain(&s.returns).chain(std::iter::once(&s.master)) {
        if !uids.insert(t.uid) {
            return Err(format!("track uid {} twice", t.uid));
        }
    }
    for t in &s.tracks {
        if t.slots.len() != n || t.sends.len() != s.returns.len() {
            return Err(format!("{}: {} slots for {n} scenes, {} sends for {} returns", t.name, t.slots.len(), t.sends.len(), s.returns.len()));
        }
        // (a frozen track's kept copy has a slot for every scene too - #629)
        if let Some(fz) = t.frozen.as_deref()
            && fz.slots.len() != n {
                return Err(format!("{}: its frozen copy has {} slots for {n} scenes", t.name, fz.slots.len()));
            }
        if let Some(g) = t.group
            && !s.tracks.iter().any(|o| o.uid == g && o.is_group) {
                return Err(format!("{} is in a group that is gone", t.name));
            }
        for c in t.slots.iter().flatten().chain(t.arrangement.iter().map(|a| &a.clip)) {
            if !(c.length.is_finite() && c.length > 0.0) || c.notes.iter().any(|x| !(x.start.is_finite() && x.start >= 0.0 && x.len.is_finite() && x.len > 0.0)) {
                return Err(format!("{}: a clip with a bad length or note", t.name));
            }
        }
        let fine = |v: f64| v.is_finite() && v >= 0.0;
        if t.arrangement.iter().any(|a| !(fine(a.start) && a.len > 0.0 && a.len.is_finite() && fine(a.offset) && fine(a.fade_in) && fine(a.fade_out))) {
            return Err(format!("{}: an arrangement clip out of place", t.name));
        }
        // (a Send lane for a return that is gone: the damage #56 did - #184)
        if let Some(l) = t.auto.iter().find(|l| matches!(l.target, AutoTarget::Send(i) if i >= s.returns.len())) {
            return Err(format!("{}: a {:?} lane for a return that is gone", t.name, l.target));
        }
    }
    // (every device id once in the whole Set, racks' and kits' insides too; real numbers for
    // the tempo and every fader and send - #184)
    let mut devs = std::collections::HashSet::new();
    for t in s.tracks.iter().chain(&s.returns).chain(std::iter::once(&s.master)) {
        for d in &t.devices {
            for u in crate::model::device_uids_deep(d) {
                if !devs.insert(u) {
                    return Err(format!("{}: device id {u} twice in the Set", t.name));
                }
            }
        }
        if !t.volume_db.is_finite() || !t.pan.is_finite() || t.sends.iter().any(|v| !v.is_finite()) {
            return Err(format!("{}: a fader, pan or send that isn't a number", t.name));
        }
    }
    if !(s.tempo.is_finite() && s.tempo > 0.0) {
        return Err(format!("a tempo of {}", s.tempo));
    }
    Ok(())
}

/// Counts the edit named `what` when it changed something: on a track without devices "remove a device"
/// did nothing, and was counted (#1661). The number the next device gets isn't a change: one the track
/// refused had used it up (#1826).
fn tally(kinds: &mut std::collections::BTreeMap<&'static str, usize>, what: &'static str, was: &Song, now: &Song) {
    let same = || {
        let mut now = now.clone();
        now.next_uid = was.next_uid;
        *was == now
    };
    if was != now && !same() {
        *kinds.entry(what).or_default() += 1;
    }
}

/// One random edit; returns its name. (Devices are put and moved only by the app's own rules -
/// `Track::put_device`, `Track::move_device` - so the fuzz never builds a chain the app can't
/// make: its own copy of the rules missed cases - #867, #938.)
fn edit(s: &mut Song, d: &mut Dice, kinds: &[&'static str]) -> &'static str {
    let nt = s.tracks.len();
    match d.below(16) {
        0 => {
            let k = if d.below(2) == 0 { TrackKind::Midi } else { TrackKind::Audio };
            s.add_track(k, d.below(nt + 1));
            "add a track"
        }
        1 if nt > 1 => {
            let i = d.below(nt);
            if s.tracks[i].is_group {
                let mut gone = s.descendants(s.tracks[i].uid);
                gone.push(i);
                gone.sort_unstable();
                gone.dedup();
                // (as the app does: the tracks after it are numbered anew - #1656)
                s.moving_tracks(|s| {
                    for k in gone.into_iter().rev() {
                        s.tracks.remove(k);
                    }
                });
            } else {
                s.moving_tracks(|s| s.tracks.remove(i));
            }
            "delete a track"
        }
        2 if nt > 0 => {
            let i = d.below(nt);
            let sc = d.below(s.scenes.len());
            let len = [1.0, 2.0, 4.0, 8.0, 16.0][d.below(5)];
            let mut c = Clip::midi("Fuzz", CLIP_COLORS[d.below(CLIP_COLORS.len())], len);
            for _ in 0..d.below(40) {
                c.notes.push(Note { pitch: d.below(128) as u8, start: d.unit() * len, len: 0.05 + d.unit() * 2.0, vel: 1 + d.below(127) as u8, prob: d.unit() as f32, vel_dev: (d.below(41) as i8) - 20, expr: Default::default(), off: false });
            }
            if let Some(slot) = s.tracks[i].slots.get_mut(sc) {
                *slot = Some(c);
            }
            "put a clip in a slot"
        }
        3 if nt > 0 => {
            let i = d.below(nt);
            let mut c = Clip::midi("Fuzz", CLIP_COLORS[0], 4.0);
            c.notes.push(Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            let start = (d.below(64) as f64) * 1.0;
            s.tracks[i].arrangement.push(ArrClip { start, len: 1.0 + d.below(32) as f64, clip: c, offset: d.unit() * 4.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 });
            "place a clip in the arrangement"
        }
        4 if nt > 0 => {
            let i = d.below(nt);
            let kind = kinds[d.below(kinds.len())];
            if let Some(dev) = s.device(kind) {
                // (where the app puts it, or not at all when the app refuses)
                let at = d.below(s.tracks[i].devices.len() + 1);
                let _ = s.tracks[i].put_device(dev, Some(at), &[]);
            }
            "add a device"
        }
        5 if nt > 0 => {
            let i = d.below(nt);
            let nd = s.tracks[i].devices.len();
            if nd > 0 {
                let k = d.below(nd);
                if let Some(info) = s.tracks[i].devices[k].info()
                    && !info.params.is_empty() {
                        let pi = &info.params[d.below(info.params.len())];
                        let v = pi.min + (pi.max - pi.min) * d.unit() as f32;
                        let id = pi.id;
                        s.tracks[i].devices[k].set(id, v);
                    }
            }
            "turn a device's control"
        }
        6 if nt > 0 => {
            let i = d.below(nt);
            let nd = s.tracks[i].devices.len();
            if nd > 0 {
                // (what was aimed at it goes too - its lanes, clip envelopes and modulator
                // targets, inside racks as well - as the app's own delete does: left behind they
                // made a Set the app can't make - #820)
                let gone = crate::model::device_uids_deep(&s.tracks[i].devices.remove(d.below(nd)));
                crate::model::forget_devices(&mut s.tracks[i], &gone);
            }
            "remove a device"
        }
        7 if nt > 2 => {
            let a = d.below(nt - 1);
            let sel: Vec<usize> = (a..(a + 1 + d.below(3)).min(nt)).collect();
            s.group_tracks(&sel);
            "group tracks"
        }
        8 => {
            if let Some(g) = s.tracks.iter().position(|t| t.is_group) {
                s.ungroup(g);
            }
            "ungroup"
        }
        9 => {
            if s.returns.len() < 6 {
                s.add_return();
            } else {
                // (the app's own routine: it takes out the removed return's send and lanes - the
                // last one cut away was #56's bug, copied here, so the fuzz couldn't see it - #184)
                s.remove_return(d.below(s.returns.len()));
            }
            "add or remove a return"
        }
        10 => {
            if d.below(2) == 0 && s.scenes.len() < 64 {
                s.scenes.push(Scene::new(format!("{}", s.scenes.len() + 1)));
            } else if s.scenes.len() > 1 {
                // (the app's own routine, not a copy of its steps - #629)
                s.delete_scene(d.below(s.scenes.len()));
            }
            "add or remove a scene"
        }
        11 => {
            s.delete_time(d.below(32) as f64, 1.0 + d.below(8) as f64);
            "delete time"
        }
        12 => {
            s.insert_time(d.below(32) as f64, 1.0 + d.below(8) as f64);
            "insert time"
        }
        13 => {
            s.duplicate_time(d.below(16) as f64, 1.0 + d.below(8) as f64);
            "duplicate time"
        }
        14 if nt > 0 => {
            let t = &mut s.tracks[d.below(nt)];
            t.volume_db = -70.0 + d.unit() as f32 * 76.0;
            t.mute = d.below(5) == 0;
            t.solo = d.below(9) == 0;
            "move a fader, mute, solo"
        }
        _ => {
            s.tempo = 40.0 + d.unit() * 200.0;
            "change the tempo"
        }
    }
}

/// What the editing part found.
pub struct FuzzResult {
    pub steps: usize,
    pub undos: usize,
    pub saves: usize,
    pub renders: usize,
    pub kinds: std::collections::BTreeMap<&'static str, usize>,
    pub max_tracks: usize,
    /// Notes the engine played over the renders (slots launched and the placed clips reached).
    pub notes: u64,
}

/// The cleanup the fuzz gives a Set after each edit and after reading a saved one back: the
/// app's (`Song::sanitize`, which the app runs after an edit is done and `load_set` on opening),
/// not the lighter `fix` the app runs every frame of a drag (#340).
fn settle(s: &mut Song) {
    s.sanitize();
}

/// `steps` random edits from `seed`, with undo/redo, checks, renders and save round trips.
pub fn edit_fuzz(steps: usize, seed: u64) -> Result<FuzzResult, String> {
    let mut d = Dice(seed | 1);
    let kinds: Vec<&'static str> = crate::fx::all_devices().iter().map(|i| i.id).filter(|k| !k.starts_with("ext_") && !crate::plugins::is_hosted(k)).collect();
    let mut s = crate::demo_song3::song();
    let (mut undo, mut redo): (Vec<Song>, Vec<Song>) = (vec![], vec![]);
    let mut out = FuzzResult { steps, undos: 0, saves: 0, renders: 0, kinds: Default::default(), max_tracks: 0, notes: 0 };
    // (scenes launch at once, and a jump plays the notes already sounding there, so a short
    // render hears the clips - #298)
    s.quant = 0.0;
    let mut rt = Rt::new_offline(&s, 48_000.0);
    rt.chase = true;
    rt.back_to_arrangement();
    rt.play();
    for step in 0..steps {
        match d.below(10) {
            0 if !undo.is_empty() => {
                if let Some(prev) = undo.pop() {
                    redo.push(std::mem::replace(&mut s, prev));
                    out.undos += 1;
                }
            }
            1 if !redo.is_empty() => {
                if let Some(next) = redo.pop() {
                    undo.push(std::mem::replace(&mut s, next));
                }
            }
            _ => {
                undo.push(s.clone());
                if undo.len() > 200 {
                    undo.remove(0);
                }
                redo.clear();
                let what = edit(&mut s, &mut d, &kinds);
                settle(&mut s);
                if let Some(was) = undo.last() {
                    tally(&mut out.kinds, what, was, &s);
                }
            }
        }
        out.max_tracks = out.max_tracks.max(s.tracks.len());
        check(&s).map_err(|e| format!("step {step}: {e}"))?;
        // the engine follows every edit; a short block now and then must hold only real numbers
        rt.sync(&s);
        if step % 4 == 0 {
            // (now and then a scene launched and the playhead moved onto the placed clips: it
            // played under a second from the start, so most clips and every slot went unheard
            // - #298)
            if step % 8 == 0 && !s.scenes.is_empty() {
                rt.launch_scene(d.below(s.scenes.len()));
            }
            if step % 12 == 0 {
                let end = s.arrangement_end().max(4.0);
                rt.beat = (d.below(1000) as f64 / 1000.0) * end;
                rt.chase_pending = true;
            }
            rt.render(256);
            out.renders += 1;
            out.notes = rt.notes_sent;
            if let Some(bad) = rt.out.iter().find(|x| !x.is_finite()) {
                return Err(format!("step {step}: the engine gave {bad}"));
            }
            // (a device that panicked is switched off and silenced, and the sound stays finite:
            // it counts as a problem all the same - #550)
            let (faulted, panics) = crate::engine::faults(&rt);
            if !faulted.is_empty() || panics > 0 {
                return Err(format!("step {step}: a device crashed during the render ({}{panics} panic(s))", if faulted.is_empty() { String::new() } else { format!("{}; ", faulted.join(", ")) }));
            }
        }
        if step % 50 == 0 {
            let text = serde_json::to_string(&s).map_err(|e| format!("step {step}: save: {e}"))?;
            let mut back: Song = serde_json::from_str(&text).map_err(|e| format!("step {step}: open: {e}"))?;
            settle(&mut back);
            let notes = |s: &Song| s.tracks.iter().map(|t| t.slots.iter().flatten().map(|c| c.notes.len()).sum::<usize>() + t.arrangement.iter().map(|a| a.clip.notes.len()).sum::<usize>()).sum::<usize>();
            let again = serde_json::to_string(&back).unwrap_or_default();
            if back.tracks.len() != s.tracks.len() || notes(&back) != notes(&s) || again != text {
                let at = text.bytes().zip(again.bytes()).position(|(a, b)| a != b).unwrap_or(text.len().min(again.len()));
                let near = |t: &str| t.get(at.saturating_sub(80)..(at + 60).min(t.len())).unwrap_or("").to_string();
                return Err(format!("step {step}: a saved Set opened differently\n  saved:  ...{}\n  opened: ...{}", near(&text), near(&again)));
            }
            out.saves += 1;
        }
    }
    Ok(out)
}

/// How hard `torture` pushes.
#[derive(Clone, Copy, Debug)]
pub struct TortureCfg {
    /// Copies of the demo song's seven tracks (`stacked_song`).
    pub copies: usize,
    /// Effects added to every track, return and the Main track before the rounds start.
    pub fx_per_track: usize,
    /// Rounds of edits and transport changes.
    pub rounds: usize,
    /// Exports made while editing, on threads of their own.
    pub exports: usize,
    /// At most this many exports running at once.
    pub parallel: usize,
    pub seed: u64,
}

/// What `torture` did.
#[derive(Debug, Default)]
pub struct TortureResult {
    pub tracks: usize,
    pub devices: usize,
    pub max_devices: usize,
    pub kinds: std::collections::BTreeMap<&'static str, usize>,
    pub undos: usize,
    pub redos: usize,
    pub blocks: usize,
    pub frames: u64,
    pub plays: usize,
    pub stops: usize,
    pub locates: usize,
    pub launches: usize,
    pub exports: usize,
    pub export_bytes: u64,
    pub saves: usize,
    pub notes: u64,
    /// The slowest render block of 256 frames or more, in ms per 1,000 frames.
    pub worst_block_ms: f64,
}

/// Every device in the Set, racks' and kits' insides too.
fn device_count(s: &Song) -> usize {
    s.tracks.iter().chain(&s.returns).chain(std::iter::once(&s.master)).flat_map(|t| &t.devices).map(|d| crate::model::device_uids_deep(d).len()).sum()
}

/// A device of `kind` with every control set to a random value in its range.
fn random_device(s: &mut Song, d: &mut Dice, kind: &str) -> Option<Device> {
    let mut dev = s.device(kind)?;
    if let Some(info) = dev.info() {
        for (k, p) in info.params.iter().enumerate() {
            if let Some(v) = dev.params.get_mut(k) {
                *v = if p.choices.is_empty() { p.min + (p.max - p.min) * d.unit() as f32 } else { d.below(p.choices.len()) as f32 };
            }
        }
    }
    Some(dev)
}

/// Swaps scenes `a` and `b`, every track's slots (and frozen copies') with them.
fn swap_scenes(s: &mut Song, a: usize, b: usize) {
    s.scenes.swap(a, b);
    for t in &mut s.tracks {
        if a.max(b) < t.slots.len() {
            t.slots.swap(a, b);
        }
        if let Some(fz) = t.frozen.as_deref_mut()
            && a.max(b) < fz.slots.len()
        {
            fz.slots.swap(a, b);
        }
    }
}

/// Keeps the modulator targets of `d` (and of the devices inside it) that are among `keep`.
fn aim_only_at(d: &mut crate::model::Device, keep: &[u64]) {
    if d.mod_target.is_some_and(|m| !keep.contains(&m.0)) {
        d.mod_target = None;
    }
    d.mod_more.retain(|m| keep.contains(&m.0));
    for c in d.chains.iter_mut().chain(d.kit_returns.iter_mut()) {
        for x in c.devices.iter_mut() {
            aim_only_at(x, keep);
        }
    }
}

/// Mostly reordering: tracks, devices (in a chain and between tracks), scenes and clips; with
/// effects added and taken out, controls moved, tempo and loop changed. Returns the edit's name.
fn torture_edit(s: &mut Song, d: &mut Dice, effects: &[&'static str]) -> &'static str {
    let nt = s.tracks.len();
    match d.below(14) {
        0 | 1 if nt > 1 => {
            let (from, onto) = (d.below(nt), d.below(nt));
            s.move_track_block(from, onto);
            "move a track"
        }
        2 | 3 if nt > 0 => {
            let t = &mut s.tracks[d.below(nt)];
            let n = t.devices.len();
            if n > 1 {
                let _ = t.move_device(d.below(n), d.below(n));
            }
            "move a device in its chain"
        }
        4 if nt > 1 => {
            // (an effect only: an instrument moved onto an audio track, or a second one, is
            // not a move the app allows)
            let (a, b) = (d.below(nt), d.below(nt));
            let k = d.below(s.tracks[a].devices.len().max(1));
            if a != b && s.tracks[a].frozen.is_none() && s.tracks[b].frozen.is_none() && s.tracks[a].devices.get(k).is_some_and(|x| !x.is_instrument() && !crate::fx::is_midi_fx(&x.kind)) {
                let dev = s.tracks[a].devices.remove(k);
                // (what was aimed at it on the track it left goes - its lanes, clip envelopes and
                // modulator targets - as the app's own move does; clearing only the lanes left the
                // rest aimed at a device that left - #820)
                crate::model::forget_devices(&mut s.tracks[a], &crate::model::device_uids_deep(&dev));
                // (and a modulator moved keeps only the targets on its new track: those it left
                // behind are devices it can no longer reach - #820)
                let mut dev = dev;
                let mut here: Vec<u64> = s.tracks[b].devices.iter().flat_map(crate::model::device_uids_deep).collect();
                here.extend(crate::model::device_uids_deep(&dev));
                aim_only_at(&mut dev, &here);
                let at = d.below(s.tracks[b].devices.len() + 1);
                let _ = s.tracks[b].put_device(dev, Some(at), &[]);
            }
            "move a device to another track"
        }
        5 if s.scenes.len() > 1 => {
            let n = s.scenes.len();
            swap_scenes(s, d.below(n), d.below(n));
            "move a scene"
        }
        6 if nt > 1 && !s.scenes.is_empty() => {
            let (a, b) = (d.below(nt), d.below(nt));
            let (sa, sb) = (d.below(s.scenes.len()), d.below(s.scenes.len()));
            // (between tracks of a kind: MIDI clips stay on MIDI tracks, audio on audio)
            if s.tracks[a].kind == s.tracks[b].kind && !s.tracks[a].is_group && !s.tracks[b].is_group {
                let c = s.tracks[a].slots.get_mut(sa).and_then(Option::take);
                if let Some(slot) = s.tracks[b].slots.get_mut(sb) {
                    *slot = c;
                }
            }
            "move a clip to another slot"
        }
        7 | 8 => {
            let all = s.tracks.len() + s.returns.len() + 1;
            let k = d.below(all);
            let kind = effects[d.below(effects.len())];
            if let Some(dev) = random_device(s, d, kind) {
                let t = if k < s.tracks.len() { &mut s.tracks[k] } else if k < all - 1 { &mut s.returns[k - s.tracks.len()] } else { &mut s.master };
                let at = d.below(t.devices.len() + 1);
                let _ = t.put_device(dev, Some(at), &[]);
            }
            "add an effect"
        }
        9 if nt > 0 => {
            let t = &mut s.tracks[d.below(nt)];
            if let Some(k) = t.devices.iter().position(|x| !x.is_instrument()) {
                let gone = crate::model::device_uids_deep(&t.devices.remove(k));
                // (its lanes, clip envelopes and the modulators aimed at it go too - #820)
                crate::model::forget_devices(t, &gone);
            }
            "take an effect out"
        }
        10 | 11 if nt > 0 => {
            let t = &mut s.tracks[d.below(nt)];
            let n = t.devices.len();
            if n > 0 {
                let dev = &mut t.devices[d.below(n)];
                if let Some(info) = dev.info() {
                    let np = info.params.len().min(dev.params.len());
                    if np > 0 {
                        let k = d.below(np);
                        let p = &info.params[k];
                        dev.params[k] = if p.choices.is_empty() { p.min + (p.max - p.min) * d.unit() as f32 } else { d.below(p.choices.len()) as f32 };
                    }
                }
                if d.below(8) == 0 {
                    dev.on = !dev.on;
                }
            }
            "move a control"
        }
        12 => {
            s.tempo = 40.0 + d.unit() * 260.0;
            "change the tempo"
        }
        _ => {
            s.loop_on = d.below(2) == 0;
            s.loop_start = (d.below(64) as f64) * 4.0;
            s.loop_len = [0.25, 1.0, 4.0, 16.0][d.below(4)];
            "change the loop"
        }
    }
}

/// The transport pushed around, then `blocks` render blocks of odd sizes, each checked.
fn torture_play(rt: &mut Rt, s: &Song, d: &mut Dice, out: &mut TortureResult, blocks: usize) -> Result<(), String> {
    match d.below(8) {
        0 => {
            rt.play();
            out.plays += 1;
        }
        1 => {
            rt.stop();
            out.stops += 1;
        }
        2 => {
            // stop and start again at once, as a hammered space bar does
            for _ in 0..1 + d.below(6) {
                rt.stop();
                rt.play();
            }
            out.stops += 1;
            out.plays += 1;
        }
        3 | 4 => {
            rt.locate(d.unit() * s.arrangement_end().max(4.0));
            out.locates += 1;
        }
        5 if !s.scenes.is_empty() => {
            rt.launch_scene(d.below(s.scenes.len()));
            out.launches += 1;
        }
        6 => rt.stop_all_clips(),
        _ => rt.back_to_arrangement(),
    }
    for _ in 0..blocks {
        let n = [1, 7, 64, 128, 256, 333, 512, 1024, 2048, 4096][d.below(10)];
        let t0 = Instant::now();
        rt.render(n);
        let ms = t0.elapsed().as_secs_f64() * 1000.0 * 1000.0 / n as f64;
        // (blocks of 256 frames and up: a block of one frame is mostly its own overhead)
        if n >= 256 {
            out.worst_block_ms = out.worst_block_ms.max(ms);
        }
        out.blocks += 1;
        out.frames += n as u64;
        if let Some(bad) = rt.out.iter().find(|x| !x.is_finite()) {
            return Err(format!("the engine gave {bad} in a block of {n}"));
        }
        let (faulted, panics) = crate::engine::faults(rt);
        if !faulted.is_empty() || panics > 0 {
            return Err(format!("a device crashed during the render ({}{panics} panic(s))", if faulted.is_empty() { String::new() } else { format!("{}; ", faulted.join(", ")) }));
        }
    }
    out.notes = rt.notes_sent;
    Ok(())
}

/// The loudest an export of the stress test may be, in dB: its piles of effects with their controls
/// anywhere are loud, but not this loud.
const LOUDEST_DB: f32 = 120.0;

/// One export of `s` on a thread of its own: a random format, the loop or a short whole Set,
/// sometimes a stem. The file must be there and hold more than its header.
fn torture_export(s: Song, dir: std::path::PathBuf, k: usize, pick: u64, live: std::sync::Arc<std::sync::atomic::AtomicUsize>) -> std::thread::JoinHandle<Result<u64, String>> {
    // (counted from now until the thread ends, a panic too)
    struct Live(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl Drop for Live {
        fn drop(&mut self) {
            self.0.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
        }
    }
    live.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    let live = Live(live);
    std::thread::spawn(move || {
        let _live = live;
        use crate::engine::{ExportFormat, ExportOpts, ExportRange};
        let formats = [ExportFormat::Wav, ExportFormat::Flac, ExportFormat::Aiff, ExportFormat::Ogg, ExportFormat::Mp3, ExportFormat::Alac, ExportFormat::Aac];
        let format = formats[(pick % formats.len() as u64) as usize];
        let mut s = s;
        // (a short piece: the loop, at most two bars of it, so the many exports finish)
        s.loop_len = s.loop_len.clamp(0.25, 8.0);
        let o = ExportOpts {
            sr: [44_100, 48_000, 96_000][(pick / 7 % 3) as usize],
            bits: if format == ExportFormat::Flac || format == ExportFormat::Alac { 24 } else { [16, 24, 32][(pick / 21 % 3) as usize] },
            range: ExportRange::Loop,
            format,
            normalize: pick.is_multiple_of(2),
            tail_secs: 0.5,
            stems: false,
            kbps: 192,
            xfader: 0.5,
        };
        // now and then one track alone, as Export's stems do
        if pick.is_multiple_of(5) && !s.tracks.is_empty() {
            s = crate::engine::stem_song(&s, (pick / 5) as usize % s.tracks.len());
        }
        let path = dir.join(format!("export-{k}.{}", format.ext()));
        let p = path.to_string_lossy().to_string();
        let x = crate::engine::export_with(&s, &p, &o).map_err(|e| format!("export {k} ({format:?}): {e}"))?;
        // (a device that crashed or gave broken numbers, and a peak no Set comes near: the peak was
        // asked only whether it is NaN, which it never is - #1486)
        if !x.secs.is_finite() || x.secs <= 0.0 || !x.peak.is_finite() || x.peak > LOUDEST_DB || !x.trouble.is_empty() {
            return Err(format!("export {k} ({format:?}): {} s, peak {} dB; {}", x.secs, x.peak, x.trouble.join("; ")));
        }
        let bytes = std::fs::metadata(&path).map(|m| m.len()).map_err(|e| format!("export {k} ({format:?}): no file: {e}"))?;
        if bytes < 128 {
            return Err(format!("export {k} ({format:?}): only {bytes} bytes"));
        }
        let _ = std::fs::remove_file(&path);
        Ok(bytes)
    })
}

#[cfg(test)]
thread_local! {
    /// For tests: a round at which `torture` fails on purpose, and the count of its export
    /// threads still running, for the test to read after it returns.
    static FAIL_AT_ROUND: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    static LAST_EXPORTS_LIVE: std::cell::RefCell<Option<std::sync::Arc<std::sync::atomic::AtomicUsize>>> = const { std::cell::RefCell::new(None) };
}

/// Pushes the engine, the Set and the exports all at once, as hard as `cfg` says: a huge Set
/// buried in effects, then round after round of reordering (tracks, devices, scenes, clips),
/// effects added and taken out, controls moved, undo and redo, with the transport hammered
/// (play, stop, locate, scene launches) and render blocks of every size checked for bad numbers
/// and crashed devices, while exports in every format run on threads beside it and save round
/// trips check the Set comes back the same.
pub fn torture(cfg: TortureCfg) -> Result<TortureResult, String> {
    flush_denormals();
    let mut d = Dice(cfg.seed | 1);
    let effects: Vec<&'static str> = crate::fx::all_devices()
        .iter()
        .filter(|i| !i.is_instrument && !i.id.starts_with("ext_") && !crate::plugins::is_hosted(i.id) && !crate::fx::is_midi_fx(i.id))
        .map(|i| i.id)
        .filter(|k| Device::new(0, k).is_some_and(|x| !x.is_instrument()))
        .collect();
    if effects.is_empty() {
        return Err("no effects to add".into());
    }
    let mut s = stacked_song(cfg.copies);
    // buried in effects: every track, return and the Main track
    for ti in 0..s.tracks.len() + s.returns.len() + 1 {
        for _ in 0..cfg.fx_per_track {
            let kind = effects[d.below(effects.len())];
            if let Some(dev) = random_device(&mut s, &mut d, kind) {
                let t = if ti < s.tracks.len() { &mut s.tracks[ti] } else if ti < s.tracks.len() + s.returns.len() { &mut s.returns[ti - s.tracks.len()] } else { &mut s.master };
                t.devices.push(dev);
            }
        }
    }
    s.sanitize();
    check(&s).map_err(|e| format!("the Set before the rounds: {e}"))?;
    let mut out = TortureResult { tracks: s.tracks.len(), devices: device_count(&s), ..Default::default() };
    // (a folder of its own for the exports, gone with all it holds when the run ends, failed or not)
    struct Folder(std::path::PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = Folder(std::env::temp_dir().join(format!("ablecraft-torture-{}-{stamp}", std::process::id())));
    std::fs::create_dir_all(&dir.0).map_err(|e| format!("a folder for the exports: {e}"))?;
    let mut rt = Rt::new_offline(&s, 48_000.0);
    rt.chase = true;
    rt.back_to_arrangement();
    rt.play();
    let (mut undo, mut redo): (Vec<Song>, Vec<Song>) = (vec![], vec![]);
    let mut running: Vec<std::thread::JoinHandle<Result<u64, String>>> = vec![];
    let live = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    #[cfg(test)]
    LAST_EXPORTS_LIVE.with(|l| *l.borrow_mut() = Some(live.clone()));
    let every = (cfg.rounds / cfg.exports.max(1)).max(1);
    let mut started = 0;
    let finish = |h: std::thread::JoinHandle<Result<u64, String>>, out: &mut TortureResult| -> Result<(), String> {
        let bytes = h.join().map_err(|_| "an export thread panicked".to_string())??;
        out.exports += 1;
        out.export_bytes += bytes;
        Ok(())
    };
    // (the rounds in a closure of their own: whatever they end with, every export started is
    // waited for below before the folder they write into goes - a failed round returned with
    // them still rendering, timing and writing into a folder being deleted - #821)
    let rounds = (|| -> Result<(), String> {
        for round in 0..cfg.rounds {
            #[cfg(test)]
            if FAIL_AT_ROUND.with(|f| f.get()) == Some(round) {
                return Err(format!("round {round}: failed on purpose"));
            }
            match d.below(12) {
                0 if !undo.is_empty() => {
                    if let Some(prev) = undo.pop() {
                        redo.push(std::mem::replace(&mut s, prev));
                        out.undos += 1;
                    }
                }
                1 if !redo.is_empty() => {
                    if let Some(next) = redo.pop() {
                        undo.push(std::mem::replace(&mut s, next));
                        out.redos += 1;
                    }
                }
                _ => {
                    undo.push(s.clone());
                    if undo.len() > 64 {
                        undo.remove(0);
                    }
                    redo.clear();
                    // a burst of edits at once, as a drag over many frames makes
                    for _ in 0..1 + d.below(4) {
                        let was = s.clone();
                        let what = torture_edit(&mut s, &mut d, &effects);
                        tally(&mut out.kinds, what, &was, &s);
                    }
                    s.sanitize();
                }
            }
            check(&s).map_err(|e| format!("round {round}: {e}"))?;
            out.max_devices = out.max_devices.max(device_count(&s));
            rt.sync(&s);
            let blocks = 1 + d.below(3);
            torture_play(&mut rt, &s, &mut d, &mut out, blocks).map_err(|e| format!("round {round}: {e}"))?;
            if round % every == 0 && started < cfg.exports {
                while running.len() >= cfg.parallel.max(1) {
                    finish(running.remove(0), &mut out).map_err(|e| format!("round {round}: {e}"))?;
                }
                running.push(torture_export(s.clone(), dir.0.clone(), started, d.next(), live.clone()));
                started += 1;
            }
            if round % 97 == 0 {
                let text = serde_json::to_string(&s).map_err(|e| format!("round {round}: save: {e}"))?;
                let mut back: Song = serde_json::from_str(&text).map_err(|e| format!("round {round}: open: {e}"))?;
                back.sanitize();
                if serde_json::to_string(&back).unwrap_or_default() != text {
                    return Err(format!("round {round}: a saved Set opened differently"));
                }
                out.saves += 1;
            }
        }
        Ok(())
    })();
    let mut failed = rounds.err();
    for h in running {
        if let Err(e) = finish(h, &mut out) {
            failed.get_or_insert(e);
        }
    }
    if let Some(e) = failed {
        return Err(e);
    }
    // the end: everything stopped, and the engine still gives real numbers
    rt.stop();
    rt.stop_all_clips();
    for _ in 0..8 {
        rt.render(1024);
        if let Some(bad) = rt.out.iter().find(|x| !x.is_finite()) {
            return Err(format!("after the last stop the engine gave {bad}"));
        }
    }
    out.notes = rt.notes_sent;
    Ok(out)
}

/// How long the engine is held for one edit of `s` (a fader moved), the old way (copying and
/// freeing the Set inside) and now (both outside): (before, now) in seconds, best of 20.
pub fn sync_wait(s: &Song) -> (f64, f64) {
    sync_wait_seen(s, |_, _| {})
}

#[cfg(test)]
thread_local! {
    /// How many "before" syncs freed the old Set inside their timing (tests count it).
    static FREED_IN_TIMING: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `sync_wait`, with `seen` shown the first track's fader in the Set the engine held just before
/// and just after each timed sync (a test checks every timed sync is a real edit). Only the
/// numbers are copied: holding on to the Set itself kept it alive, so freeing it left the timed
/// sync and "Wait before" read low (#638).
fn sync_wait_seen(s: &Song, mut seen: impl FnMut(f32, f32)) -> (f64, f64) {
    let mut s = s.clone();
    let mut rt = Rt::new_offline(&s, 48_000.0);
    let (mut before, mut now) = (f64::MAX, f64::MAX);
    for k in 0..20 {
        // (from -1 dB: round 0 set 0 dB, where a track usually is already, and timed a sync with
        // nothing to do too)
        s.tracks[0].volume_db = -(k as f32) - 1.0;
        let prev = rt.song.tracks[0].volume_db;
        #[cfg(test)]
        let old_set = std::sync::Arc::downgrade(&rt.song);
        let t0 = Instant::now();
        rt.sync(&s);
        before = before.min(t0.elapsed().as_secs_f64());
        // (a test checks the old Set was freed inside that timing: "before" includes the free)
        #[cfg(test)]
        if old_set.strong_count() == 0 {
            FREED_IN_TIMING.with(|n| n.set(n.get() + 1));
        }
        seen(prev, rt.song.tracks[0].volume_db);
        // (a change of its own for this one too: it timed a sync with nothing left to do - #299)
        s.tracks[0].volume_db = -(k as f32) - 1.5;
        let copy = std::sync::Arc::new(crate::model::grooved(&s));
        let prev = rt.song.tracks[0].volume_db;
        let t0 = Instant::now();
        let old = rt.sync_with(&s, copy);
        now = now.min(t0.elapsed().as_secs_f64());
        seen(prev, rt.song.tracks[0].volume_db);
        drop(old);
        crate::engine::let_go_now();
    }
    (before, now)
}

/// A giant Set: 128 tracks x 64 scenes, every slot a clip of 64 notes.
pub fn giant_song() -> Song {
    let mut s = Song::empty();
    s.scenes = (1..=64).map(|i| Scene::new(format!("{i}"))).collect();
    for k in 0..128 {
        s.add_track(TrackKind::Midi, k);
    }
    s.fix();
    for (k, t) in s.tracks.iter_mut().enumerate() {
        for (sc, slot) in t.slots.iter_mut().enumerate() {
            let mut c = Clip::midi("Clip", CLIP_COLORS[(k + sc) % CLIP_COLORS.len()], 16.0);
            for i in 0..64 {
                c.notes.push(Note { pitch: 36 + ((i * 7 + k) % 48) as u8, start: i as f64 * 0.25, len: 0.2, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            }
            *slot = Some(c);
        }
    }
    s
}

/// The whole stress run; returns the report (Markdown).
pub fn run() -> String {
    let mut r = String::from("# AbleCraft stress test\n\nMade with `ablecraft --stress`.\n\n");
    let cores = crate::engine::perf::cores();

    r += "## Engine: how big a Set plays in real time\n\nThe 3-minute demo song's seven tracks copied again and again, rendered at 48 kHz in 256-sample blocks from the drop (bar 65, every track busy), 10 s each.\n\n| Copies | Tracks | Devices | Times real time |\n|---|---|---|---|\n";
    let rows = engine_capacity(64, 10.0);
    for (c, t, dv, f) in &rows {
        r += &format!("| {c} | {t} | {dv} | {f:.1}x |\n");
    }
    let ok = rows.iter().rfind(|x| x.3 >= 1.5);
    if let Some((_, t, dv, f)) = ok {
        r += &format!("\nLargest Set with room to spare (at least 1.5x real time): **{t} tracks, {dv} devices** ({f:.1}x), on {cores} logical cores.\n");
    }

    r += "\n## While editing: how long the audio thread waits\n\nEvery edit (every frame of a knob drag) hands the engine the changed Set while the audio thread waits. Before, the engine's copy of the Set was made, and the old one freed, inside that wait; now both happen outside it (`Rt::sync_with`). Best of 20 edits each.\n\n| Set | Wait before | Wait now |\n|---|---|---|\n";
    for (name, s) in [("the 3-minute song x 64 (448 tracks)", stacked_song(64)), ("giant Set (8,192 clips, 524,288 notes)", giant_song())] {
        let (before, now) = sync_wait(&s);
        r += &format!("| {name} | {:.2} ms | {:.2} ms |\n", before * 1000.0, now * 1000.0);
    }

    r += "\n## Editing: random edits\n\n";
    let t0 = Instant::now();
    match edit_fuzz(5000, 0x5EED_AB1E) {
        Ok(f) => {
            r += &format!(
                "{} random edits in {:.1} s ({} undos, up to {} tracks): after each the Set was checked (unique tracks, slots and sends matching scenes and returns, groups that exist, clips and notes with real positions), {} short renders held only real numbers, and {} save-and-open round trips gave the same Set back. **No problems.**\n\n| Edit | Times |\n|---|---|\n",
                f.steps,
                t0.elapsed().as_secs_f64(),
                f.undos,
                f.max_tracks,
                f.renders,
                f.saves
            );
            for (k, n) in &f.kinds {
                r += &format!("| {k} | {n} |\n");
            }
        }
        Err(e) => r += &format!("**Problem:** {e}\n"),
    }

    r += "\n## Torture: everything at once\n\n";
    let cfg = TortureCfg { copies: 8, fx_per_track: 24, rounds: 3000, exports: 48, parallel: cores.clamp(2, 8), seed: 0x70_27_0E };
    let t0 = Instant::now();
    match torture(cfg) {
        Ok(f) => {
            r += &format!(
                "The 3-minute song x {} ({} tracks) buried under {} effects on every track, return and the Main track ({} devices at the start, up to {}), then {} rounds of reordering tracks, devices, scenes and clips, effects added and taken out, controls moved, {} undos and {} redos, with the transport hammered ({} plays, {} stops, {} locates, {} scene launches) and {} render blocks of 1 to 4,096 frames ({:.0} s of sound, the slowest {:.2} ms per 1,000 frames) checked for bad numbers and crashed devices, while {} exports in seven formats ({:.1} MB) ran {} at a time beside it and {} save round trips gave the same Set back. Took {:.0} s. **No problems.**\n\n| Edit | Times |\n|---|---|\n",
                cfg.copies,
                f.tracks,
                cfg.fx_per_track,
                f.devices,
                f.max_devices,
                cfg.rounds,
                f.undos,
                f.redos,
                f.plays,
                f.stops,
                f.locates,
                f.launches,
                f.blocks,
                f.frames as f64 / 48_000.0,
                f.worst_block_ms,
                f.exports,
                f.export_bytes as f64 / 1e6,
                cfg.parallel,
                f.saves,
                t0.elapsed().as_secs_f64()
            );
            for (k, n) in &f.kinds {
                r += &format!("| {k} | {n} |\n");
            }
        }
        Err(e) => r += &format!("**Problem:** {e}\n"),
    }

    r += "\n## Files: a giant Set\n\n";
    let g = giant_song();
    let notes: usize = g.tracks.iter().map(|t| t.slots.iter().flatten().map(|c| c.notes.len()).sum::<usize>()).sum();
    // indented JSON (how Sets were saved before) against compact JSON (how they are now)
    let t0 = Instant::now();
    let pretty = serde_json::to_string_pretty(&g).unwrap_or_default();
    let save_pretty = t0.elapsed().as_secs_f64();
    let t0 = Instant::now();
    let pretty_back: Result<Song, _> = serde_json::from_str(&pretty);
    let open_pretty = t0.elapsed().as_secs_f64();
    drop(pretty_back);
    let t0 = Instant::now();
    let text = serde_json::to_string(&g).unwrap_or_default();
    let save = t0.elapsed().as_secs_f64();
    let t0 = Instant::now();
    let back: Result<Song, _> = serde_json::from_str(&text);
    let open = t0.elapsed().as_secs_f64();
    let t0 = Instant::now();
    let copy = g.clone();
    let clone = t0.elapsed().as_secs_f64();
    // (whole: the Set read back writes the very same text, clips, notes and scenes included)
    let same = back.as_ref().ok().and_then(|b| serde_json::to_string(b).ok()).is_some_and(|t| t == text) && copy.tracks.len() == g.tracks.len();
    r += &format!(
        "128 tracks x 64 scenes = {} clips, {notes} notes. One undo step (a copy of the Set) takes {:.1} ms. {}\n\n| Saved as | Size | Write | Read |\n|---|---|---|---|\n| indented JSON (before) | {:.1} MB | {:.0} ms | {:.0} ms |\n| compact JSON (now) | {:.1} MB | {:.0} ms | {:.0} ms |\n",
        g.tracks.len() * g.scenes.len(),
        clone * 1000.0,
        if same { "It opened whole." } else { "**It did not open whole.**" },
        pretty.len() as f64 / 1e6,
        save_pretty * 1000.0,
        open_pretty * 1000.0,
        text.len() as f64 / 1e6,
        save * 1000.0,
        open * 1000.0,
    );
    // (the exit code reads this line: a Set that does not come back whole fails the run)
    if !same {
        r += "\n**Problem:** the giant Set did not open whole after saving\n";
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each track's devices (inside racks too), by the track's id.
    fn devices_by_track(s: &Song) -> std::collections::HashMap<u64, Vec<u64>> {
        s.tracks.iter().map(|t| (t.uid, t.devices.iter().flat_map(crate::model::device_uids_deep).collect())).collect()
    }

    /// What the app never leaves: a modulator aimed at a device not on its track, or anything on
    /// a track - its lanes, its clips' envelopes, its modulators - still aimed at a device that
    /// left that track since `before`. (A clip moved to another track keeps envelopes aimed at
    /// devices of its old one, doing nothing - the app does that too, so it isn't counted.)
    fn dangling(before: &std::collections::HashMap<u64, Vec<u64>>, s: &Song) -> Vec<String> {
        let mut out = vec![];
        for t in &s.tracks {
            let here: Vec<u64> = t.devices.iter().flat_map(crate::model::device_uids_deep).collect();
            let left: Vec<u64> = before.get(&t.uid).map(|b| b.iter().copied().filter(|u| !here.contains(u)).collect()).unwrap_or_default();
            let mut t2 = t.clone();
            crate::model::every_lane_list(&mut t2, &mut |lanes| {
                for l in lanes.iter() {
                    if let crate::model::AutoTarget::Device { dev, .. } = l.target
                        && left.contains(&dev) {
                            out.push(format!("{}: a lane or envelope still aimed at {dev}, which left", t.name));
                        }
                }
            });
            for d in &t.devices {
                d.each_inside(&mut |d| out.extend(d.mod_targets().iter().filter(|m| !here.contains(&m.0)).map(|m| format!("{}: a modulator aimed at {}", t.name, m.0))));
            }
        }
        out
    }

    /// The stress and torture runs' device edits - remove a device, move one to another track,
    /// take an effect out - leave nothing aimed at a device that left, as the app's own edits
    /// do (#820: only the track's lanes were cleared, or nothing, so the runs checked Sets the
    /// app can't make).
    #[test]
    fn the_runs_device_edits_leave_nothing_aimed_at_a_device_gone() {
        let make = || {
            let mut s = Song::empty();
            for k in 0..4 {
                let i = s.add_track(TrackKind::Midi, k);
                let synth = s.device("subtractive_synth").unwrap();
                let rev = s.device("plate_reverb").unwrap();
                let mut lfo = s.device("mod_lfo").unwrap();
                lfo.mod_target = Some((rev.uid, 0));
                let target = crate::model::AutoTarget::Device { dev: rev.uid, param: 0 };
                let lane = || crate::model::AutoLane { target, points: vec![crate::model::AutoPoint { beat: 0.0, value: 0.3, curve: 0.0 }], unlinked: 0.0 };
                let mut c = crate::model::Clip::midi("c", [0, 0, 0], 4.0);
                c.envelopes = vec![lane()];
                let t = &mut s.tracks[i];
                t.devices = vec![synth, rev, lfo];
                t.auto = vec![lane()];
                t.slots[0] = Some(c);
            }
            s.fix();
            s
        };
        let s0 = make();
        assert!(dangling(&devices_by_track(&s0), &s0).is_empty(), "the Set made is sound to begin with");
        let mut seen = std::collections::BTreeSet::new();
        for seed in 1..400u64 {
            let mut s = make();
            let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            for _ in 0..6 {
                let before = devices_by_track(&s);
                let what = if seed % 2 == 0 { edit(&mut s, &mut d, &["plate_reverb"]) } else { torture_edit(&mut s, &mut d, &["plate_reverb"]) };
                let bad = dangling(&before, &s);
                assert!(bad.is_empty(), "after \"{what}\" (seed {seed}): {bad:?}");
                seen.insert(what);
            }
        }
        for k in ["remove a device", "move a device to another track", "take an effect out"] {
            assert!(seen.contains(k), "the runs tried \"{k}\": {seen:?}");
        }
    }

    /// An export of the stress test whose device crashes, gives sound that is no number, or is louder
    /// than anything can be, is a problem found: it said none (#1486).
    #[test]
    fn a_broken_export_is_a_problem() {
        use crate::plugins::stand_in;
        stand_in::register();
        let dir = crate::test_dir::TestDir::new("stress-1486");
        let export = |state: &[u8], gain: f32, volume_db: f32| {
            let mut s = Song::empty();
            let t = s.add_track(TrackKind::Audio, 0);
            let mut c = Clip::midi("tone", [0, 0, 0], 4.0);
            c.audio = Some(crate::model::AudioRef { path: "tone.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(48_000.0, vec![vec![gain; 96_000]]))) });
            s.tracks[t].arrangement.push(ArrClip::new(0.0, 4.0, c));
            let mut d = s.device("stereo_utility").unwrap();
            (d.kind, d.state) = (stand_in::ID.into(), Some(state.to_vec()));
            s.tracks[t].devices = if state.is_empty() { vec![] } else { vec![d] };
            s.tracks[t].volume_db = volume_db;
            // (pick 1: FLAC at 44.1 kHz, not a stem)
            torture_export(s, dir.to_path_buf(), 0, 1, Default::default()).join().unwrap()
        };
        assert!(export(b"plays", 0.2, 0.0).is_ok());
        assert!(export(stand_in::BREAKS, 0.2, 0.0).is_err_and(|e| e.contains("crashed")));
        assert!(export(stand_in::NO_NUMBER, 0.2, 0.0).is_err_and(|e| e.contains("broken sound")));
        assert!(export(b"plays", 1e9, 0.0).is_err_and(|e| e.contains("peak 1")), "180 dB");
        // (past any number in the mix itself: no device)
        let e = export(b"", f32::MAX, 6.0).unwrap_err();
        assert!(e.contains("samples of the mix were broken"), "{e}");
    }

    /// A torture round that fails returns only after every export it started has ended, so no
    /// export keeps rendering or writing into the folder taken away (#821: the error returned
    /// with them still running).
    #[test]
    fn a_failed_torture_round_waits_for_its_exports() {
        FAIL_AT_ROUND.with(|f| f.set(Some(40)));
        let r = torture(TortureCfg { copies: 1, fx_per_track: 2, rounds: 100, exports: 20, parallel: 6, seed: 0xFA11 });
        FAIL_AT_ROUND.with(|f| f.set(None));
        assert!(r.as_ref().is_err_and(|e| e.contains("failed on purpose")), "{:?}", r.as_ref().err());
        let live = LAST_EXPORTS_LIVE.with(|l| l.borrow().clone()).expect("the run's export count");
        assert_eq!(live.load(std::sync::atomic::Ordering::Acquire), 0, "no export of the failed run is still running");
    }

    /// Everything at once, small enough for every test run: a Set under a pile of effects,
    /// reordered, undone and redone round after round while the transport is hammered, blocks
    /// of every size render real numbers, and exports in every format run beside it.
    #[test]
    fn torture_holds_up() {
        let f = torture(TortureCfg { copies: 1, fx_per_track: 6, rounds: 300, exports: 7, parallel: 3, seed: 0xBAD_5EED }).unwrap();
        assert!(f.kinds.get("move a track").copied().unwrap_or(0) > 10, "{:?}", f.kinds);
        assert!(f.kinds.get("move a device in its chain").copied().unwrap_or(0) > 10, "{:?}", f.kinds);
        assert!(f.kinds.get("move a scene").copied().unwrap_or(0) > 5, "{:?}", f.kinds);
        assert!(f.devices >= 7 * 6 && f.max_devices >= f.devices, "{} devices, up to {}", f.devices, f.max_devices);
        assert!(f.plays > 0 && f.stops > 0 && f.locates > 0 && f.launches > 0, "{f:?}");
        assert!(f.undos > 0 && f.redos > 0, "{f:?}");
        assert_eq!(f.exports, 7, "every export finished");
        assert!(f.export_bytes > 7 * 128 && f.saves > 0 && f.notes > 0, "{f:?}");
    }

    /// The same at a size nobody would make: 16 copies of the song (112 tracks) under 48
    /// effects each - about 5,700 devices - for 5,000 rounds and 64 exports, 4 at a time. (Each
    /// export builds an engine of its own, about 0.3 MB a device: 32 copies, 8 at a time, asked
    /// for more than 43 GB.)
    /// Run on purpose: `cargo test --release -- --ignored torture_at_an_ungodly_size --nocapture`.
    #[test]
    #[ignore = "takes many minutes: run it on purpose"]
    fn torture_at_an_ungodly_size() {
        let t0 = Instant::now();
        let f = torture(TortureCfg { copies: 16, fx_per_track: 48, rounds: 5000, exports: 64, parallel: 4, seed: 0x0DD_5EED }).unwrap();
        println!("{f:#?}\ntook {:.0} s", t0.elapsed().as_secs_f64());
        assert_eq!(f.exports, 64);
    }

    /// The stacked Set turns every copy down alike, the first too, and keeps no volume lane
    /// to put a fader back to full (#302).
    #[test]
    fn every_stacked_copy_is_turned_down_alike() {
        let base = crate::demo_song3::song();
        let s = stacked_song(4);
        let n = base.tracks.len();
        assert_eq!(s.tracks.len(), n * 4);
        for (k, t) in s.tracks.iter().enumerate() {
            let want = base.tracks[k % n].volume_db - 12.0;
            assert!((t.volume_db - want).abs() < 1e-4, "{}: {} dB, not {want}", t.name, t.volume_db);
            assert!(t.auto.iter().all(|l| l.target != AutoTarget::Volume), "{}: no volume lane", t.name);
        }
    }

    /// Both columns of the stress report's sync timing time a real edit: every timed sync hands
    /// the engine a Set whose fader differs from the one it held (the "Wait now" one timed a
    /// sync of the Set already synced, with nothing to do - #299).
    #[test]
    fn every_timed_sync_is_a_real_edit() {
        let mut timed = 0;
        let mut same = 0;
        sync_wait_seen(&crate::model::demo_song(), |prev, next| {
            timed += 1;
            if prev == next {
                same += 1;
            }
        });
        assert_eq!(timed, 40, "two timed syncs a round, 20 rounds");
        assert_eq!(same, 0, "no timed sync without a change");
    }

    /// The "Wait before" column times the old way whole: the old Set is freed inside each timed
    /// sync, not kept alive by the test's observer and freed after (#638).
    #[test]
    fn the_before_column_times_freeing_the_old_set() {
        FREED_IN_TIMING.with(|n| n.set(0));
        let _ = sync_wait_seen(&crate::model::demo_song(), |_, _| {});
        assert_eq!(FREED_IN_TIMING.with(|n| n.get()), 20, "freed inside all 20 timed syncs");
    }

    /// 400 seeds of the fuzz's edits leave Sets the app could make: no instrument or MIDI
    /// effect on an audio or group track, at most one instrument on a MIDI track, its MIDI
    /// effects before it - any device went anywhere (#867).
    #[test]
    fn the_fuzz_puts_devices_only_where_the_app_lets_them_go() {
        let kinds: Vec<&'static str> = crate::fx::all_devices().iter().map(|i| i.id).filter(|k| !k.starts_with("ext_") && !crate::plugins::is_hosted(k)).collect();
        let effects: Vec<&'static str> = kinds.iter().copied().filter(|k| crate::fx::info(k).is_some_and(|i| !i.is_instrument) && !crate::fx::is_midi_fx(k)).collect();
        // (the edit fuzz and the torture run alike, checked after every step - #938)
        for (torture, seeds) in [(false, 0..400u64), (true, 0..400u64)] {
            for seed in seeds {
                let mut d = Dice(seed * 2 + 1);
                let mut s = crate::demo_song3::song();
                for step in 0..30 {
                    let what = if torture { torture_edit(&mut s, &mut d, &effects) } else { edit(&mut s, &mut d, &kinds) };
                    assert_chains_the_app_could_make(&s, &format!("{} seed {seed} step {step} ({what})", if torture { "torture" } else { "edit" }));
                }
            }
        }
    }

    /// Every chain in `s` (tracks, returns, Main) is one the app can make: an instrument or MIDI
    /// effect only on a MIDI track that isn't a group, one instrument at most, and the order
    /// MIDI effects - instrument - audio effects.
    fn assert_chains_the_app_could_make(s: &Song, at: &str) {
        for t in s.tracks.iter().chain(s.returns.iter()).chain(std::iter::once(&s.master)) {
            let inst = t.devices.iter().filter(|x| x.is_instrument()).count();
            let mfx = t.devices.iter().filter(|x| crate::fx::is_midi_fx(&x.kind)).count();
            let midi_track = s.tracks.iter().any(|x| x.uid == t.uid) && t.kind == TrackKind::Midi && !t.is_group;
            if !midi_track {
                assert!(inst == 0 && mfx == 0, "{at}: {} holds an instrument or MIDI effect", t.name);
            }
            assert!(inst <= 1, "{at}: {} holds {inst} instruments", t.name);
            assert!(t.devices.windows(2).all(|w| w[0].chain_rank() <= w[1].chain_rank()), "{at}: {} has a device out of order: {:?}", t.name, t.devices.iter().map(|x| x.kind.as_str()).collect::<Vec<_>>());
        }
    }

    /// The fuzz cleans a Set as the app does after an edit and on opening (`sanitize`): an
    /// automation lane out of order is put in order and a clip of a huge length is cut back -
    /// what the lighter `fix` leaves as it is, so the fuzz checked Sets the app would have
    /// cleaned (#340).
    #[test]
    fn the_fuzz_cleans_a_set_as_the_app_does() {
        let mut s = crate::demo_song3::song();
        let pts = |beats: &[f64]| beats.iter().map(|&beat| crate::model::AutoPoint { beat, value: 0.5, curve: 0.0 }).collect();
        s.tracks[0].auto.push(crate::model::AutoLane { target: AutoTarget::Volume, points: pts(&[8.0, 2.0, 4.0]), unlinked: 0.0 });
        let a = s.tracks.iter().position(|t| !t.arrangement.is_empty()).expect("a track with a placed clip");
        s.tracks[a].arrangement[0].len = 1e300;
        settle(&mut s);
        let lane = s.tracks[0].auto.last().expect("the lane");
        assert!(lane.points.is_sorted_by(|x, y| x.beat <= y.beat), "points in order");
        assert!(s.tracks[a].arrangement[0].len <= crate::model::MAX_BEATS, "the clip length held: {}", s.tracks[a].arrangement[0].len);
    }

    /// The capacity test starts mid-song as Play from there does: a note begun before the
    /// start sounds from the first blocks, so the busy part's voices are all measured (#452).
    #[test]
    fn the_capacity_test_hears_notes_begun_before_its_start() {
        let mut s = Song::empty();
        let ti = s.add_track(TrackKind::Midi, 0);
        s.fix();
        let synth = s.device("subtractive_synth").unwrap();
        s.tracks[ti].devices.push(synth);
        let mut c = Clip::midi("held", [0, 0, 0], 16.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 16.0, vel: 110, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        s.tracks[ti].arrangement.push(ArrClip::new(0.0, 16.0, c));
        s.fix();
        let mut rt = playing_from(&s, 48_000.0, 8.0);
        let mut peak = 0.0f32;
        for _ in 0..20 {
            rt.render(256);
            peak = rt.out.iter().fold(peak, |m, v| m.max(v.abs()));
        }
        assert!(rt.notes_sent > 0 && peak > 1e-3, "the held note sounds from the start: {} notes, peak {peak}", rt.notes_sent);
    }

    /// A shorter run of the random edits: every check holds at every step.
    #[test]
    fn random_edits_keep_the_set_whole() {
        let f = edit_fuzz(600, 0xC0FF_EE11).unwrap_or_else(|e| panic!("{e}"));
        assert!(f.kinds.len() >= 12, "most kinds of edit ran: {:?}", f.kinds);
        assert!(f.undos > 20 && f.saves >= 12 && f.renders >= 150);
        assert!(f.notes > 40, "the Sets it made were played: {} notes", f.notes);
    }

    /// The fuzz deletes a track as the app does - the numbered names after it follow - and its report
    /// counts only edits that changed something (#1656, #1661).
    #[test]
    fn the_fuzz_deletes_as_the_app_does_and_counts_what_it_did() {
        let mut d = Dice(0x1656);
        let (mut deleted, mut idle, mut refused) = (0, 0, 0);
        // (an instrument, which an audio track refuses, and an effect)
        let kinds = [crate::fx::instruments()[0].id, "stereo_utility"];
        for _ in 0..4_000 {
            let mut s = Song::empty();
            for k in 0..4 {
                s.add_track(TrackKind::Audio, k);
            }
            s.fix();
            let was = s.clone();
            let what = edit(&mut s, &mut d, &kinds);
            settle(&mut s);
            let mut kinds = Default::default();
            tally(&mut kinds, what, &was, &s);
            match what {
                "delete a track" => {
                    deleted += 1;
                    let names: Vec<&str> = s.tracks.iter().map(|t| t.name.as_str()).collect();
                    assert_eq!(names, ["1 Audio", "2 Audio", "3 Audio"]);
                    assert_eq!(kinds.len(), 1);
                }
                "turn a device's control" | "remove a device" | "ungroup" => {
                    idle += 1;
                    assert!(kinds.is_empty(), "{what} did nothing");
                }
                "add a device" => {
                    let put = s.tracks.iter().any(|t| !t.devices.is_empty());
                    refused += usize::from(!put);
                    assert_eq!(kinds.len(), usize::from(put), "{what}, put in: {put}");
                }
                _ => {}
            }
            if deleted > 3 && idle > 9 && refused > 2 {
                return;
            }
        }
        panic!("{deleted} deleted, {idle} did nothing, {refused} refused");
    }

    /// The fuzz's check catches a Send lane for a return that is gone, a device id or a track id twice
    /// (Main's too), NaN in the mixer, and a frozen track's kept copy out of step with the scenes.
    #[test]
    fn the_check_catches_damage_the_fuzz_used_to_miss() {
        // (#184: a Send lane for a return that is gone, a device id twice, NaN in the mixer)
        let s = stacked_song(1);
        check(&s).unwrap();
        let mut b = s.clone();
        let gone = b.returns.len();
        b.tracks[0].auto.push(crate::model::AutoLane { target: AutoTarget::Send(gone), points: vec![], unlinked: 0.0 });
        assert!(check(&b).is_err(), "a lane for a return that is gone");
        let mut b = s.clone();
        let d = b.tracks.iter().flat_map(|t| t.devices.iter()).next().cloned().expect("a device");
        b.tracks.last_mut().unwrap().devices.push(d);
        assert!(check(&b).is_err(), "a device id twice");
        for on_return in [false, true] {
            let mut b = s.clone();
            let main = b.master.uid;
            if on_return {
                if b.returns.is_empty() {
                    b.add_return();
                }
                b.returns[0].uid = main;
            } else {
                b.tracks[0].uid = main;
            }
            assert!(check(&b).is_err_and(|e| e.contains("uid")), "Main's id on a track (a return: {on_return}) (#1660)");
        }
        let mut b = s.clone();
        b.tracks[0].volume_db = f32::NAN;
        assert!(check(&b).is_err(), "a NaN fader");
        // removing a return the app's way leaves no lane for it
        let mut b = s.clone();
        while b.returns.len() < 2 {
            b.add_return();
        }
        b.tracks[0].auto.push(crate::model::AutoLane { target: AutoTarget::Send(1), points: vec![], unlinked: 0.0 });
        b.remove_return(1);
        check(&b).unwrap();
        // (#629) a frozen track's kept copy out of step with the scenes is caught, and deleting
        // a scene the app's way keeps it in step
        let mut b = s.clone();
        while b.scenes.len() < 3 {
            b.scenes.push(crate::model::Scene::new(format!("{}", b.scenes.len() + 1)));
        }
        b.fix();
        let f = b.tracks[0].clone();
        b.tracks[0].frozen = Some(Box::new(f));
        check(&b).unwrap();
        let mut bad = b.clone();
        bad.tracks[0].frozen.as_deref_mut().unwrap().slots.pop();
        assert!(check(&bad).is_err(), "a frozen copy a slot short");
        assert!(b.delete_scene(1));
        check(&b).unwrap();
    }

    /// The fuzz's check catches a note of no length or before the clip, and an arrangement
    /// clip with a NaN offset or fade.
    #[test]
    fn the_check_catches_bad_notes_and_offsets() {
        let s = stacked_song(1);
        check(&s).unwrap();
        let ti = s.tracks.iter().position(|t| t.slots.iter().flatten().any(|c| !c.notes.is_empty())).expect("a clip with notes");
        let si = s.tracks[ti].slots.iter().position(|c| c.as_ref().is_some_and(|c| !c.notes.is_empty())).unwrap();
        for (start, len) in [(0.0, -0.5), (0.0, 0.0), (-1.0, 0.5)] {
            let mut b = s.clone();
            let n = &mut b.tracks[ti].slots[si].as_mut().unwrap().notes[0];
            n.start = start;
            n.len = len;
            assert!(check(&b).is_err(), "a note at {start} of length {len}");
        }
        let mut b = s.clone();
        let mut a = crate::model::ArrClip::new(0.0, 4.0, crate::model::Clip::midi("c", [0, 0, 0], 4.0));
        a.offset = f64::NAN;
        b.tracks[0].arrangement.push(a.clone());
        assert!(check(&b).is_err(), "a NaN offset");
        let mut b = s.clone();
        a.offset = 0.0;
        a.fade_in = f64::NAN;
        b.tracks[0].arrangement.push(a);
        assert!(check(&b).is_err(), "a NaN fade");
    }

    /// The stacked Set holds the copies, each with its own uids, and stays consistent.
    #[test]
    fn stacked_sets_are_consistent() {
        let s = stacked_song(3);
        assert_eq!(s.tracks.len(), 21);
        check(&s).unwrap();
        let mut uids: Vec<u64> = s.tracks.iter().flat_map(|t| t.devices.iter().map(|d| d.uid)).collect();
        let n = uids.len();
        uids.sort_unstable();
        uids.dedup();
        assert_eq!(uids.len(), n, "device uids are unique");
    }
}
