//! `ablecraft --stress [report.md]`: pushes AbleCraft hard and reports what held.
//!
//! - **Engine:** the 3-minute demo song's seven tracks copied 1, 2, 4... times, rendered at
//!   48 kHz, until it no longer keeps up with real time; the largest Set that still does (with
//!   the headroom an audio interface needs) is the result.
//! - **Editing:** thousands of random edits - tracks, groups, clips, notes, devices, returns,
//!   scenes, time edits, undo and redo - each followed by checks: the Set is consistent, the
//!   engine renders it without a single bad number, and a save opens again unchanged.
//! - **Files:** a giant Set (128 tracks x 64 scenes of clips) saved, opened and copied for undo.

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
    for t in s.tracks.iter().chain(&s.returns) {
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

/// One random edit; returns its name.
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
                for k in gone.into_iter().rev() {
                    s.tracks.remove(k);
                }
            } else {
                s.tracks.remove(i);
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
            s.tracks[i].arrangement.push(ArrClip { start, len: 1.0 + d.below(32) as f64, clip: c, offset: d.unit() * 4.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0 });
            "place a clip in the arrangement"
        }
        4 if nt > 0 => {
            let i = d.below(nt);
            let kind = kinds[d.below(kinds.len())];
            if let Some(dev) = s.device(kind) {
                let at = d.below(s.tracks[i].devices.len() + 1);
                s.tracks[i].devices.insert(at, dev);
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
                s.tracks[i].devices.remove(d.below(nd));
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
                *out.kinds.entry(what).or_default() += 1;
                settle(&mut s);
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
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);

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

    /// The fuzz's check catches a note of no length or before the clip, and an arrangement
    /// clip with a NaN offset or fade.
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
