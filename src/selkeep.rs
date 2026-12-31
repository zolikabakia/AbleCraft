//! The selection, and how it stays with what it belongs to across edits.
//!
//! The selection is kept as positions (track number, slot, place in the Arrangement list, device
//! number, note numbers), which every edit that adds, deletes, splits, sorts or pastes can shift.
//! `Selection` holds them with its fields private: they are read through getters and changed
//! only through setters, and every setter records the change as chosen. Once a frame (and right
//! after an Undo or Redo) `Selection::keep` runs:
//!
//! - What was set through a setter since the last run is taken as it is - whatever its value, so
//!   code that deliberately sets the same number as before (Group, a hot-swap, Delete Track) is
//!   never second-guessed, and a new path that sets the selection can't be missed: there is no
//!   other way to set it.
//! - What nothing set, while the Set changed, follows its own track, clip and device by identity
//!   (the track's and device's ids, the clip's and scene's run-time ids, which undo snapshots
//!   keep): a clip moved by Paste Time or an Undo, a scene added above, a track deleted before it.
//!   A Session slot is also a place: its clip gone (Cut, Delete), the slot stays selected to paste
//!   back into, and keeps its row by the scene's id. An Arrangement clip that is gone gives way
//!   only to a clip on its track that starts where it did (put back by an Undo, consolidated,
//!   recorded over) - never to an older clip that slid into its place in the list, or a leftover
//!   of another clip cut there. A selected track that is gone leaves Main and no device.
//! - When the selected clip becomes another clip, the picked notes (numbers into the old clip)
//!   are let go unless they were set along with it, and so are the clips picked with it unless
//!   the new one is among them. Picked notes also go when the clip's other notes were reordered
//!   or replaced under them (a sort, Quantize, an Undo).
//!
//! An assistant's change is checked more strictly right after it (src/mcp_live.rs
//! `restore_selection`: a clip moved, cut or replaced by it is let go); this runs after that.

use crate::app::{App, ClipSel};
use crate::model::{Song, TrackRef};

/// Which parts were set through a setter since the last `keep`.
#[derive(Clone, Copy, Default, Debug)]
struct Chosen {
    track: bool,
    device: bool,
    clip: bool,
    editor: bool,
    multi: bool,
    notes: bool,
}

/// The selection: the selected track and device, the selected clip, the clip the note editor
/// shows, the Arrangement clips picked with the selected one (Ctrl+click) and the picked notes.
#[derive(Clone)]
pub struct Selection {
    track: TrackRef,
    device: Option<usize>,
    clip: Option<ClipSel>,
    editor: Option<ClipSel>,
    multi: Vec<(usize, usize)>,
    notes: Vec<usize>,
    /// The other corner of a Shift block of Session slots (track, scene), the selected clip's
    /// slot being its focus: kept with the clip, so picking any clip any way lets the block go
    /// (#814: it was kept apart, and an old block came back when its focus slot was picked again).
    slot_anchor: Option<(usize, usize)>,
    chosen: Chosen,
    memo: Option<Memo>,
    /// The Arrangement time selection as last seen, every track in it by id, and the Set's edit
    /// count then (`keep_arr_sel`).
    arr_memo: Option<(ArrSel, Vec<u64>, u64)>,
    /// How many times a track, a device or a clip was picked: a locator picked before that is no
    /// longer the thing Delete takes (#1148).
    picks: u64,
}

/// The Arrangement time selection: from beat, to beat, first track, last track (`App::arr_sel`).
type ArrSel = (f64, f64, usize, usize);

impl Default for Selection {
    fn default() -> Self {
        Self { track: TrackRef::Track(0), device: None, clip: None, editor: None, multi: vec![], notes: vec![], slot_anchor: None, chosen: Chosen::default(), picks: 0, memo: None, arr_memo: None }
    }
}

impl Selection {
    /// The same things picked in both.
    pub fn same(&self, o: &Selection) -> bool {
        (self.track, self.device, self.clip, self.editor, self.slot_anchor) == (o.track, o.device, o.clip, o.editor, o.slot_anchor) && self.multi == o.multi && self.notes == o.notes
    }
    /// The selected track.
    pub fn track(&self) -> TrackRef {
        self.track
    }
    /// The selected device on the selected track (a number in its chain).
    pub fn device(&self) -> Option<usize> {
        self.device
    }
    /// The selected clip.
    pub fn clip(&self) -> Option<ClipSel> {
        self.clip
    }
    /// The clip the note editor was set up for.
    pub fn editor(&self) -> Option<ClipSel> {
        self.editor
    }
    /// The Arrangement clips picked with the selected one, as (track, clip).
    pub fn multi(&self) -> &Vec<(usize, usize)> {
        &self.multi
    }
    /// The picked notes, as numbers into the selected clip's notes.
    pub fn notes(&self) -> &Vec<usize> {
        &self.notes
    }

    /// How many picks of a track, a device or a clip there have been (`picks`).
    pub fn picks(&self) -> u64 {
        self.picks
    }

    /// What was set since the pick count was `picks` put the selection back where it was: none of
    /// it was a pick.
    pub fn put_back(&mut self, picks: u64) {
        self.picks = picks;
    }

    pub fn set_track(&mut self, t: TrackRef) {
        self.track = t;
        self.picks += 1;
        self.chosen.track = true;
    }
    pub fn set_device(&mut self, d: Option<usize>) {
        self.device = d;
        self.picks += u64::from(d.is_some());
        self.chosen.device = true;
    }
    pub fn set_clip(&mut self, c: Option<ClipSel>) {
        self.clip = c;
        self.picks += u64::from(c.is_some());
        self.slot_anchor = None;
        self.chosen.clip = true;
    }
    /// A Shift block of Session slots from `anchor` to `focus` (track, scene): the focus slot
    /// is the selected clip; one slot alone is no block.
    pub fn set_slot_block(&mut self, anchor: (usize, usize), focus: (usize, usize)) {
        self.set_clip(Some(ClipSel::Slot(focus.0, focus.1)));
        self.slot_anchor = (anchor != focus).then_some(anchor);
    }
    /// The other corner of the Shift block of slots, if one is picked.
    pub fn slot_anchor(&self) -> Option<(usize, usize)> {
        self.slot_anchor
    }
    pub fn set_editor(&mut self, c: Option<ClipSel>) {
        self.editor = c;
        self.chosen.editor = true;
    }
    pub fn set_multi(&mut self, m: Vec<(usize, usize)>) {
        self.multi = m;
        self.chosen.multi = true;
    }
    pub fn set_notes(&mut self, n: Vec<usize>) {
        self.notes = n;
        self.chosen.notes = true;
    }
    /// Arrangement clip `i` of track `t` was removed: its pair goes and the track's later clips,
    /// moved down one, keep being the ones picked (#546).
    pub fn arr_clip_removed(&mut self, t: usize, i: usize) {
        let m = self.multi_mut();
        m.retain(|&(mt, mi)| (mt, mi) != (t, i));
        for p in m.iter_mut().filter(|p| p.0 == t && p.1 > i) {
            p.1 -= 1;
        }
    }
    /// A track was put in at index `at`: the picked clips on it and after it moved down one, and
    /// stay the ones picked (they named clips on other tracks - #786).
    pub fn track_inserted(&mut self, at: usize) {
        if self.multi.iter().any(|p| p.0 >= at) {
            for p in self.multi_mut().iter_mut().filter(|p| p.0 >= at) {
                p.0 += 1;
            }
        }
    }
    /// The picked clips, to change in place (counts as setting them).
    pub fn multi_mut(&mut self) -> &mut Vec<(usize, usize)> {
        self.chosen.multi = true;
        &mut self.multi
    }
    /// The picked notes, to change in place (counts as setting them).
    pub fn notes_mut(&mut self) -> &mut Vec<usize> {
        self.chosen.notes = true;
        &mut self.notes
    }

    /// The rules (see the module notes), for the Set `song` at edit count `edit_gen`.
    pub fn keep(&mut self, song: &Song, edit_gen: u64) {
        self.keep_all(song, edit_gen);
    }

    /// The Arrangement time selection across an edit: when the Set changed and nothing set the
    /// selection since, its tracks are found again by their ids (a track deleted, moved, put in
    /// or pasted above it, an Undo), and it goes when one of its end tracks is gone. It kept its
    /// track numbers, and Delete then cut clips on tracks never selected (#925). It holds only
    /// tracks that were in it: moved apart, or with another put between them, it keeps the most
    /// of them that are still side by side (its ends alone were remembered, and everything
    /// between their new places was taken in - #1128).
    fn keep_arr_sel(&mut self, now: Option<ArrSel>, song: &Song, edit_gen: u64) -> Option<ArrSel> {
        let mut out = now;
        if let Some((was, ids, seen)) = self.arr_memo.take()
            && Some(was) == now {
                if seen == edit_gen {
                    self.arr_memo = Some((was, ids, seen));
                    return now;
                }
                let ends_there = [ids.first(), ids.last()].iter().all(|u| u.is_some_and(|u| song.tracks.iter().any(|t| t.uid == *u)));
                // the longest run of neighbours that were all in it (the first such)
                let mut best: Option<(usize, usize)> = None;
                let mut from = None;
                for (i, t) in song.tracks.iter().enumerate() {
                    if !ids.contains(&t.uid) {
                        from = None;
                        continue;
                    }
                    let a = *from.get_or_insert(i);
                    if best.is_none_or(|(x, y)| i - a > y - x) {
                        best = Some((a, i));
                    }
                }
                out = best.filter(|_| ends_there).map(|(a, b)| if was.2 <= was.3 { (was.0, was.1, a, b) } else { (was.0, was.1, b, a) });
            }
        self.arr_memo = out.and_then(|o| {
            let ids = song.tracks.get(o.2.min(o.3)..=o.2.max(o.3))?.iter().map(|t| t.uid).collect();
            Some((o, ids, edit_gen))
        });
        out
    }

    fn keep_all(&mut self, song: &Song, edit_gen: u64) {
        let clip_before = self.clip;
        let block = self.memo.as_mut().filter(|m| m.edit_gen != edit_gen && !self.chosen.clip).and_then(|m| m.block.take());
        self.keep_parts(song, edit_gen);
        // (the clip followed to another place: the block's other corner no longer names its
        // slots - #814)
        if self.clip != clip_before {
            self.slot_anchor = None;
        } else if let (Some(b), Some(_)) = (block, self.slot_anchor) {
            self.slot_anchor = b.corner(song, self.clip);
        }
        let block = self.block(song);
        if let Some(m) = self.memo.as_mut() {
            m.block = block;
        }
    }

    /// The Shift block of slots picked, by its tracks and scenes.
    fn block(&self, song: &Song) -> Option<Block> {
        let (Some(anchor), Some(ClipSel::Slot(t, s))) = (self.slot_anchor, self.clip) else { return None };
        let tracks = song.tracks.get(t.min(anchor.0)..=t.max(anchor.0))?.iter().map(|t| t.uid).collect();
        let scenes = song.scenes.get(s.min(anchor.1)..=s.max(anchor.1))?.iter().map(|s| s.id).collect();
        Some(Block { tracks, scenes, anchor: (song.tracks[anchor.0].uid, song.scenes[anchor.1].id) })
    }

    fn keep_parts(&mut self, song: &Song, edit_gen: u64) {
        let chosen = std::mem::take(&mut self.chosen);
        let memo = self.memo.take();
        // (another track picked, with no edit and no device of its own: the number left named a
        // device in the old track's chain - now one on this track the person never picked - #753)
        if let Some(m) = memo.as_ref()
            && chosen.track
            && !chosen.device
            && song.track(self.track).map(|t| t.uid) != m.track_uid {
                self.device = None;
            }
        if let Some(m) = memo.as_ref().filter(|m| m.edit_gen != edit_gen) {
            // the track (a return too): by its id, or none (Main) when it is gone - and then no
            // device either
            if !chosen.track && !matches!(self.track, TrackRef::Master)
                && let Some(uid) = m.track_uid {
                    let now = song.tracks.iter().position(|t| t.uid == uid).map(TrackRef::Track).or_else(|| song.returns.iter().position(|t| t.uid == uid).map(TrackRef::Return));
                    match now {
                        Some(r) => self.track = r,
                        None => {
                            self.track = TrackRef::Master;
                            if !chosen.device {
                                self.device = None;
                            }
                        }
                    }
                }
            // the device: by its id on the same track; a number left from another track's chain
            // goes
            if !chosen.device {
                if song.track(self.track).map(|t| t.uid) == m.track_uid {
                    if let Some(du) = m.device_uid {
                        self.device = song.track(self.track).and_then(|t| t.devices.iter().position(|d| d.uid == du));
                    }
                } else {
                    self.device = None;
                }
            }
            // the clip, the note editor's clip and the clips picked with it: each by identity
            if !chosen.clip
                && let (Some(p), Some(at)) = (m.clip, self.clip) {
                    self.clip = find_place(song, p, at);
                }
            if !chosen.editor
                && let (Some(p), Some(at)) = (m.editor, self.editor) {
                    self.editor = find_place(song, p, at);
                }
            if !chosen.multi {
                self.multi = self
                    .multi
                    .iter()
                    .zip(&m.multi)
                    .filter_map(|(&(t, k), &p)| match find_place(song, p?, ClipSel::Arr(t, k)) {
                        Some(ClipSel::Arr(t, k)) => Some((t, k)),
                        _ => None,
                    })
                    .collect();
            }
        }
        // another clip selected (a click, a command, an assistant, or the one before is gone):
        // the picked notes belonged to the old one, and the picked clips go with it unless the
        // new one is among them
        let now_id = self.clip.and_then(|c| clip_identity(song, c));
        // (nothing edited and nothing picked since the last frame: last frame's check stands -
        // working it out hashes every note of the clip, too much for every idle frame)
        let still = memo.as_ref().is_some_and(|m| m.edit_gen == edit_gen) && !chosen.notes && !chosen.clip && !chosen.editor;
        let mut check = match &memo {
            Some(m) if still => m.notes_check,
            _ => notes_check(song, self.clip, &self.notes),
        };
        if let Some(m) = memo.as_ref().filter(|_| !still) {
            let was_id = m.clip.and_then(|p| Some((p.track, p.clip?)));
            if now_id != was_id {
                if !chosen.notes {
                    self.notes.clear();
                }
                let in_multi = matches!(self.clip, Some(ClipSel::Arr(t, k)) if self.multi.contains(&(t, k)));
                if !in_multi && !chosen.multi {
                    self.multi.clear();
                }
            } else if !chosen.notes && !self.notes.is_empty() && check != m.notes_check {
                // the same clip, its other notes reordered or replaced under the picks
                self.notes.clear();
            }
            if self.notes.is_empty() {
                check = notes_check(song, self.clip, &self.notes);
            }
        }
        self.memo = Some(Memo {
            edit_gen,
            track_uid: song.track(self.track).map(|t| t.uid),
            device_uid: self.device.and_then(|i| song.track(self.track)?.devices.get(i).map(|d| d.uid)),
            clip: self.clip.and_then(|c| place_of(song, c)),
            editor: self.editor.and_then(|c| place_of(song, c)),
            multi: self.multi.iter().map(|&(t, k)| place_of(song, ClipSel::Arr(t, k))).collect(),
            notes_check: check,
            block: None,
        });
    }
}

/// The selection as the last `keep` left it, by identity.
#[derive(Clone)]
struct Memo {
    /// The Set's edit count then: the selection only needs following after a change.
    edit_gen: u64,
    track_uid: Option<u64>,
    device_uid: Option<u64>,
    clip: Option<Place>,
    editor: Option<Place>,
    multi: Vec<Option<Place>>,
    /// A quick check of the selected clip's notes outside the picked ones (`notes_check`).
    notes_check: Option<u64>,
    block: Option<Block>,
}

/// A Shift block of Session slots by the ids of its tracks and scenes, and its corner's: a scene put
/// in or taken out inside it moved its rows, and Delete took clips never picked (#1549).
#[derive(Clone)]
struct Block {
    tracks: Vec<u64>,
    scenes: Vec<u64>,
    anchor: (u64, u64),
}

impl Block {
    /// Where its corner is now, with the selected clip at `focus`; none when the corner is gone, or
    /// when a slot with a clip in it that was not in the block would be: the block is let go.
    fn corner(&self, song: &Song, focus: Option<ClipSel>) -> Option<(usize, usize)> {
        let ClipSel::Slot(t, s) = focus.filter(|f| matches!(f, ClipSel::Slot(t, s) if *t < song.tracks.len() && *s < song.scenes.len()))? else { return None };
        let a = (song.tracks.iter().position(|x| x.uid == self.anchor.0)?, song.scenes.iter().position(|x| x.id == self.anchor.1)?);
        let new_clip = |t: &crate::model::Track, k: usize| (!self.tracks.contains(&t.uid) || !self.scenes.contains(&song.scenes[k].id)) && t.slots.get(k).is_some_and(|c| c.is_some());
        let fits = song.tracks[t.min(a.0)..=t.max(a.0)].iter().all(|t| (s.min(a.1)..=s.max(a.1)).all(|k| !new_clip(t, k)));
        fits.then_some(a)
    }
}

/// Where a selected clip is, by identity: its track's id and its own id; for a slot the scene's
/// id (an empty slot - the clip cut or deleted - is still a place to paste into), for an
/// Arrangement clip where it starts.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    track: u64,
    clip: Option<u64>,
    scene: Option<u64>,
    start: f64,
}

fn place_of(song: &Song, c: ClipSel) -> Option<Place> {
    match c {
        ClipSel::Slot(t, s) => {
            let tr = song.tracks.get(t)?;
            Some(Place { track: tr.uid, clip: tr.slots.get(s).and_then(|c| c.as_ref()).map(|c| c.id), scene: Some(song.scenes.get(s)?.id), start: 0.0 })
        }
        ClipSel::Arr(t, k) => {
            let tr = song.tracks.get(t)?;
            let a = tr.arrangement.get(k)?;
            Some(Place { track: tr.uid, clip: Some(a.clip.id), scene: None, start: a.start })
        }
    }
}

/// The selected clip's identity (track id, clip id), for "is it another clip now".
fn clip_identity(song: &Song, c: ClipSel) -> Option<(u64, u64)> {
    let p = place_of(song, c)?;
    Some((p.track, p.clip?))
}

/// Where `p` is now, of the same kind as `was` (a slot or the Arrangement; see the module notes).
fn find_place(song: &Song, p: Place, was: ClipSel) -> Option<ClipSel> {
    let t = song.tracks.iter().position(|t| t.uid == p.track);
    match was {
        ClipSel::Slot(..) => {
            let t = t?;
            let slots = &song.tracks[t].slots;
            if let Some(id) = p.clip
                && let Some(s) = slots.iter().position(|c| c.as_ref().is_some_and(|c| c.id == id)) {
                    return Some(ClipSel::Slot(t, s));
                }
            let s = song.scenes.iter().position(|sc| Some(sc.id) == p.scene)?;
            (s < slots.len()).then_some(ClipSel::Slot(t, s))
        }
        ClipSel::Arr(_, k) => {
            let id = p.clip?;
            if let Some(t) = t {
                let arr = &song.tracks[t].arrangement;
                if arr.get(k).is_some_and(|a| a.clip.id == id) {
                    return Some(ClipSel::Arr(t, k));
                }
                if let Some(at) = arr.iter().position(|a| a.clip.id == id) {
                    return Some(ClipSel::Arr(t, at));
                }
            }
            // moved to another track
            for (ti, tr) in song.tracks.iter().enumerate() {
                if let Some(at) = tr.arrangement.iter().position(|a| a.clip.id == id) {
                    return Some(ClipSel::Arr(ti, at));
                }
            }
            // gone: a clip on its track that starts where it did took its place
            let t = t?;
            song.tracks[t].arrangement.iter().position(|a| (a.start - p.start).abs() < 1e-9).map(|at| ClipSel::Arr(t, at))
        }
    }
}

/// A quick check of a clip's notes other than the picked ones (`picked`), by their place in the
/// list: when it changes while the picks stayed as they were, the notes were reordered or
/// replaced (Quantize, a sort, Undo) and the picked numbers may name other notes now. (Moving the
/// picked notes themselves leaves it alone.) One pass over the notes, the picks as a mask.
fn notes_check(song: &Song, c: Option<ClipSel>, picked: &[usize]) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    let clip = match c? {
        ClipSel::Slot(t, s) => song.tracks.get(t)?.slots.get(s)?.as_ref()?,
        ClipSel::Arr(t, k) => &song.tracks.get(t)?.arrangement.get(k)?.clip,
    };
    let mut mask = vec![false; clip.notes.len()];
    for &i in picked {
        if let Some(m) = mask.get_mut(i) {
            *m = true;
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    clip.notes.len().hash(&mut h);
    for (i, n) in clip.notes.iter().enumerate() {
        if !mask[i] {
            (i, n.pitch, n.start.to_bits(), n.len.to_bits()).hash(&mut h);
        }
    }
    Some(h.finish())
}

impl App {
    /// Runs once a frame, before anything acts on the selection, and right after an Undo or
    /// Redo (see the module notes).
    pub fn keep_selection(&mut self) {
        self.sel.keep(&self.song, self.edit_gen);
        self.arr_sel = self.sel.keep_arr_sel(self.arr_sel, &self.song, self.edit_gen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ArrClip, Clip, TrackKind};

    fn set() -> Song {
        let mut s = Song::empty();
        for k in 0..3 {
            s.add_track(TrackKind::Midi, k);
        }
        for t in 0..3 {
            for b in 0..3 {
                s.tracks[t].arrangement.push(ArrClip::new(b as f64 * 4.0, 4.0, Clip::midi("c", [0, 0, 0], 4.0)));
            }
            s.tracks[t].slots[0] = Some(Clip::midi("s", [0, 0, 0], 4.0));
        }
        s.fix();
        s
    }

    /// A selection set through the setters and recorded (as the frame that set it would).
    fn sel(song: &Song, track: usize, clip: Option<ClipSel>) -> Selection {
        let mut s = Selection::default();
        s.set_track(TrackRef::Track(track));
        s.set_clip(clip);
        s.set_editor(clip);
        s.keep(song, 0);
        s
    }

    /// An idle frame - nothing edited, nothing picked - doesn't hash the selected clip's notes
    /// again: with a big clip that was an allocation and a pass over every note each frame (#385).
    #[test]
    fn an_idle_frame_checks_nothing_again() {
        let mut song = set();
        let c = song.tracks[1].arrangement[1].clip.notes.len();
        assert_eq!(c, 0);
        for k in 0..20_000 {
            song.tracks[1].arrangement[1].clip.notes.push(crate::model::Note { pitch: 60, start: k as f64 * 0.01, len: 0.01, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        let mut s = sel(&song, 1, Some(ClipSel::Arr(1, 1)));
        s.set_notes(vec![0, 1]);
        s.keep(&song, 0);
        let (allocs, _, _) = crate::alloc_count::count(|| s.keep(&song, 0));
        assert_eq!(allocs, 0, "an idle frame allocated");
        assert_eq!(s.notes(), &vec![0, 1], "the picks stay");
        // an edit: checked again (the picked notes' clip changed under them)
        song.tracks[1].arrangement[1].clip.notes.remove(5);
        s.keep(&song, 1);
        assert!(s.notes().is_empty(), "the clip's notes changed under the picks: let go");
    }

    /// An edit that moves the selected clip in its list (Paste Time before it) leaves the same
    /// clip selected; one that removes it lets it go, not replaced by an older clip that slid
    /// into its place.
    #[test]
    fn the_selected_clip_follows_its_clip() {
        let mut song = set();
        let mut s = sel(&song, 1, Some(ClipSel::Arr(1, 1)));
        s.set_notes(vec![0, 1]);
        s.keep(&song, 0);
        let id = song.tracks[1].arrangement[1].clip.id;
        song.tracks[1].arrangement.insert(0, ArrClip::new(20.0, 4.0, Clip::midi("new", [0, 0, 0], 4.0)));
        s.keep(&song, 1);
        assert_eq!(s.clip(), Some(ClipSel::Arr(1, 2)));
        assert_eq!(song.tracks[1].arrangement[2].clip.id, id);
        assert_eq!(s.notes(), &vec![0, 1], "the same clip: its picked notes stay");
        song.tracks[1].arrangement.remove(2);
        s.keep(&song, 2);
        assert_eq!(s.clip(), None);
        assert!(s.notes().is_empty(), "no clip: no picked notes");
    }

    /// Undo after Paste Time: the clip comes back to its old place in the list and stays
    /// selected (by its id, which the undo snapshot kept) - not its neighbour at the old number.
    #[test]
    fn undo_keeps_the_clip_not_the_number() {
        let before = set();
        let mut song = before.clone();
        song.tracks[1].arrangement.insert(0, ArrClip::new(20.0, 4.0, Clip::midi("pasted", [0, 0, 0], 4.0)));
        let mut s = sel(&song, 1, Some(ClipSel::Arr(1, 2)));
        let id = song.tracks[1].arrangement[2].clip.id;
        // the undo: the Set as it was
        song = before;
        s.keep(&song, 1);
        assert_eq!(s.clip(), Some(ClipSel::Arr(1, 1)));
        assert_eq!(song.tracks[1].arrangement[1].clip.id, id);
        // a clip put back where a replaced one started is selected again (undo of a paste
        // over it); a leftover of another clip elsewhere is not
        let mut s = sel(&song, 1, Some(ClipSel::Arr(1, 1)));
        song.tracks[1].arrangement[1] = ArrClip::new(4.0, 4.0, Clip::midi("B", [0, 0, 0], 4.0));
        s.keep(&song, 2);
        assert_eq!(s.clip(), Some(ClipSel::Arr(1, 1)));
        song.tracks[1].arrangement[1] = ArrClip::new(5.0, 3.0, Clip::midi("leftover", [0, 0, 0], 3.0));
        s.keep(&song, 3);
        assert_eq!(s.clip(), None);
    }

    /// What code sets is kept as set, even the same number as before (a new group, a swapped-in
    /// device) - never followed back to what was there.
    #[test]
    fn a_selection_set_on_purpose_is_kept() {
        let mut song = set();
        let mut s = sel(&song, 1, None);
        s.set_device(Some(0));
        s.keep(&song, 0);
        // a group inserted at 1 and selected: the same number as before, set on purpose
        song.add_track(TrackKind::Midi, 1);
        s.set_track(TrackRef::Track(1));
        s.set_device(Some(0));
        s.keep(&song, 1);
        assert_eq!((s.track(), s.device()), (TrackRef::Track(1), Some(0)));
        // nothing set: the track inserted before it moves the selection with its track
        song.add_track(TrackKind::Midi, 0);
        s.keep(&song, 2);
        assert_eq!(s.track(), TrackRef::Track(2));
    }

    /// Another track picked with no edit (a click on one of its clip slots): the device number
    /// picked on the old track goes, rather than naming a device on the new one; picked again
    /// on the same track, or set with the track, it stays (#753).
    #[test]
    fn another_track_picked_lets_the_device_go() {
        let song = set();
        let mut s = sel(&song, 1, None);
        s.set_device(Some(0));
        s.keep(&song, 0);
        // the same track picked again: the device stays
        s.set_track(TrackRef::Track(1));
        s.keep(&song, 0);
        assert_eq!(s.device(), Some(0), "the same track: the device stays");
        // another track, no edit
        s.set_track(TrackRef::Track(2));
        s.keep(&song, 0);
        assert_eq!((s.track(), s.device()), (TrackRef::Track(2), None), "the old track's device number goes");
        // a track and a device set together: kept
        s.set_track(TrackRef::Track(1));
        s.set_device(Some(0));
        s.keep(&song, 0);
        assert_eq!(s.device(), Some(0));
    }

    /// A deleted selected track leaves Main and no device; a track deleted before it moves the
    /// selection with its track.
    #[test]
    fn the_selected_track_follows_its_track() {
        let mut song = set();
        let mut s = sel(&song, 2, None);
        s.set_device(Some(0));
        s.keep(&song, 0);
        song.tracks.remove(0);
        s.keep(&song, 1);
        assert_eq!(s.track(), TrackRef::Track(1));
        song.tracks.remove(1);
        s.keep(&song, 2);
        assert_eq!((s.track(), s.device()), (TrackRef::Master, None));
    }

    /// Another clip selected: the notes picked in the old one and the clips picked with it are
    /// let go - unless they were set along with it.
    #[test]
    fn picks_go_with_the_clip_they_were_made_in() {
        let song = set();
        let mut s = sel(&song, 0, Some(ClipSel::Arr(0, 0)));
        s.set_multi(vec![(0, 0), (1, 0)]);
        s.set_notes(vec![3]);
        s.keep(&song, 0);
        s.set_clip(Some(ClipSel::Arr(1, 0)));
        s.set_notes(vec![0]);
        s.keep(&song, 0);
        assert_eq!((s.multi().len(), s.notes().clone()), (2, vec![0]));
        s.set_clip(Some(ClipSel::Arr(2, 2)));
        s.keep(&song, 0);
        assert!(s.notes().is_empty() && s.multi().is_empty());
    }

    /// A cut leaves its slot selected (to paste back into); a selected empty slot keeps its row
    /// when a scene is added above.
    #[test]
    fn a_selected_slot_stays_a_place_to_paste_into() {
        let mut song = set();
        let mut s = sel(&song, 0, Some(ClipSel::Slot(0, 0)));
        song.tracks[0].slots[0] = None;
        s.keep(&song, 1);
        assert_eq!(s.clip(), Some(ClipSel::Slot(0, 0)), "cut: the slot stays selected");
        song.scenes.insert(0, crate::model::Scene::new("new"));
        for t in &mut song.tracks {
            t.slots.insert(0, Some(Clip::midi("x", [0, 0, 0], 4.0)));
        }
        s.keep(&song, 2);
        assert_eq!(s.clip(), Some(ClipSel::Slot(0, 1)), "a scene above: the empty slot moves down with its row");
    }

    /// A picked clip dragged to another track stays picked; a return deleted before the selected
    /// one leaves it and its device selected.
    #[test]
    fn picks_and_returns_are_found_where_they_went() {
        let mut song = set();
        let mut s = sel(&song, 0, Some(ClipSel::Arr(0, 0)));
        s.set_multi(vec![(0, 0), (1, 0)]);
        s.keep(&song, 0);
        let moved = song.tracks[1].arrangement.remove(0);
        song.tracks[2].arrangement.push(moved);
        s.keep(&song, 1);
        assert_eq!(s.multi(), &vec![(0, 0), (2, 3)]);
        while song.returns.len() < 2 {
            song.add_return();
        }
        let dev = song.returns[1].devices.len();
        let verb = song.device("room_reverb").unwrap();
        song.returns[1].devices.push(verb);
        let mut r = Selection::default();
        r.set_track(TrackRef::Return(1));
        r.set_device(Some(dev));
        r.keep(&song, 1);
        song.returns.remove(0);
        r.keep(&song, 2);
        assert_eq!((r.track(), r.device()), (TrackRef::Return(0), Some(dev)));
    }

    /// Picked notes go when the clip's other notes are reordered under them, and stay when only
    /// the picked notes move.
    #[test]
    fn picked_notes_go_when_the_notes_are_reordered() {
        let mut song = set();
        for k in 0..4u8 {
            song.tracks[0].arrangement[0].clip.notes.push(crate::model::Note { pitch: 60 + k, start: k as f64, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        let mut s = sel(&song, 0, Some(ClipSel::Arr(0, 0)));
        s.set_notes(vec![1]);
        s.keep(&song, 0);
        song.tracks[0].arrangement[0].clip.notes[1].start += 0.25;
        s.keep(&song, 1);
        assert_eq!(s.notes(), &vec![1], "the picked note moved: still picked");
        song.tracks[0].arrangement[0].clip.notes.reverse();
        s.keep(&song, 2);
        assert!(s.notes().is_empty(), "reordered: the number would name another note");
    }

    /// A time selection holds only tracks that were in it: an end track moved away, or a track
    /// put in between, takes no other track in (#1128).
    #[test]
    fn a_time_selection_never_grows_over_other_tracks() {
        let song = |order: &[u64]| {
            let mut s = Song::empty();
            for (k, u) in order.iter().enumerate() {
                s.add_track(TrackKind::Midi, k);
                s.tracks[k].uid = *u;
            }
            s
        };
        let keep = |from: (usize, usize), after: &[u64]| {
            let before = song(&[11, 12, 13, 14, 15, 16]);
            let mut sel = Selection::default();
            let now = Some((0.0, 16.0, from.0, from.1));
            assert_eq!(sel.keep_arr_sel(now, &before, 1), now);
            assert_eq!(sel.keep_arr_sel(now, &before, 1), now, "an idle frame");
            sel.keep_arr_sel(now, &song(after), 2).map(|s| (s.2, s.3))
        };
        // tracks 1 and 2 selected, track 1 dragged to the end: one of them is left, not all six
        let left = keep((0, 1), &[12, 13, 14, 15, 16, 11]);
        assert_eq!(left, Some((0, 0)));
        // one put in between
        assert_eq!(keep((0, 2), &[11, 99, 12, 13, 14, 15, 16]), Some((2, 3)));
        // moved together, or a middle one taken out: they stay
        assert_eq!(keep((0, 1), &[13, 14, 11, 12, 15, 16]), Some((2, 3)));
        assert_eq!(keep((2, 0), &[11, 13, 14, 15, 16]), Some((1, 0)));
        // an end track gone: none
        assert_eq!(keep((0, 1), &[12, 13, 14, 15, 16]), None);
    }
}
