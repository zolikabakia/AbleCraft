//! Editing commands added in round 148's list: Insert Silence, Consolidate and Import MIDI File.

use crate::app::{App, ClipSel, View};
use crate::model::*;

#[cfg(test)]
mod consolidate_tests {
    use super::*;

    fn n(p: u8, s: f64, l: f64) -> Note {
        Note { pitch: p, start: s, len: l, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }
    }

    /// Consolidate takes only what is heard: not a deactivated clip's notes (#382), not notes
    /// past a non-looping clip's End marker (#62); it keeps the clips' groove and envelopes,
    /// each point where it was heard (#154).
    #[test]
    fn consolidate_takes_what_is_heard() {
        let mut t = Track::new(1, "1 MIDI", TrackKind::Midi, [0, 0, 0]);
        let mut a = Clip::midi("a", [0, 0, 0], 8.0);
        a.looping = false;
        a.end_marker = 4.0;
        a.notes = vec![n(60, 0.0, 1.0), n(62, 5.0, 1.0)];
        a.groove = Some(1);
        a.envelopes = vec![AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 2.0, value: 0.3, curve: 0.0 }], unlinked: 0.0 }];
        let mut off = Clip::midi("off", [0, 0, 0], 4.0);
        off.active = false;
        off.notes = vec![n(40, 0.0, 1.0)];
        t.arrangement = vec![ArrClip::new(0.0, 8.0, a), ArrClip::new(0.0, 4.0, off)];
        let c = t.midi_range_clip(0.0, 8.0, &[], 1.0).unwrap();
        let pitches: Vec<u8> = c.notes.iter().map(|x| x.pitch).collect();
        assert_eq!(pitches, vec![60], "not the deactivated clip's, not past the End marker");
        assert_eq!(c.groove, Some(1));
        assert_eq!(c.envelopes.len(), 1);
        // (the one point holds its level all through, as the clip played it)
        assert!(c.envelopes[0].points.iter().any(|p| p.beat == 2.0));
        for t in [0.0, 1.0, 3.0, 7.9] {
            assert!((c.envelopes[0].value_at(t) - 0.3).abs() < 1e-6, "at {t}");
        }
    }

    /// The piece of a long looping clip split near its end plays every note of each pass it
    /// holds: the passes before it, never heard, used up the note limit and the later notes were
    /// dropped (#750).
    #[test]
    fn a_late_piece_of_a_long_loop_keeps_its_notes() {
        let mut c = Clip::midi("loop", [0, 0, 0], 1.0);
        c.looping = true;
        c.notes = (0..64).map(|k| n(40 + (k % 40) as u8, k as f64 / 64.0, 1.0 / 128.0)).collect();
        // the clip running 2,000 beats, cut at 1,990: the piece holds its last 10 passes
        let mut piece = ArrClip::new(1990.0, 10.0, c);
        piece.offset = 1990.0;
        let notes = arr_clip_notes(&piece);
        assert_eq!(notes.len(), 64 * 10, "every note of each of the ten passes");
        assert_eq!(arr_point_times(&piece, 0.5).len(), 10, "an envelope point on each pass too");
    }
}

/// A looping note's first pass at or just before `offset` (where a split piece starts in its
/// clip), from its first loop pass at `el` and the loop's `span`: the passes before it are never
/// heard, and walking them used up the note limit - a piece near the end of a long loop lost its
/// notes (#750).
fn first_heard_pass(el: f64, span: f64, offset: f64) -> f64 {
    if offset <= el || span <= 0.0 {
        return el;
    }
    el + ((offset - el) / span).floor() * span
}

/// The part of arrangement clip `c` heard between `at` and `end`: its start and offset moved
/// up to `at` when it began before, its length cut at `end` - the same clip, playing the same
/// there. Consolidate walks only this part, so the note limit and the loop-wrap walk count
/// from the range, not from the clip's start (#834: the end of a long loop came out empty).
fn heard_part(c: &ArrClip, at: f64, end: f64) -> ArrClip {
    let mut p = c.clone();
    let d = (at - p.start).max(0.0);
    p.start += d;
    p.offset += d;
    p.len = ((c.start + c.len).min(end) - p.start).max(0.0);
    p
}

/// A clip's loop as it plays: its length `le`, where it starts playing `st` (its Start
/// marker), the loop's start `ls` and length `span`, and where the first time through ends
/// `first_end` (a clip that doesn't loop stops at its End marker: what comes after is never
/// heard). One place for what notes, envelope points and loop wraps are all placed by.
struct LoopGeometry {
    le: f64,
    st: f64,
    ls: f64,
    span: f64,
    first_end: f64,
}

fn loop_geometry(c: &Clip) -> LoopGeometry {
    let le = c.length.max(0.0625);
    let st = c.start_marker.clamp(0.0, le - 0.0625);
    let ls = c.loop_start.clamp(0.0, le - 0.0625);
    let span = (le - ls).max(0.0625);
    let first_end = if c.looping { le } else { clip_end(c) };
    LoopGeometry { le, st, ls, span, first_end }
}

/// The notes an arrangement clip plays, on its own timeline (beats from where it starts on the
/// arrangement), within its length: a looping clip's notes come round again each loop.
pub fn arr_clip_notes(a: &ArrClip) -> Vec<Note> {
    let c = &a.clip;
    let LoopGeometry { le, st, ls, span, first_end } = loop_geometry(c);
    let mut out = vec![];
    // (`room`: how long the note may sound before the clip's end or the loop's turn)
    let mut put = |n: &Note, el: f64, room: f64| {
        let t = el - a.offset;
        if t >= -1e-9 && t < a.len - 1e-9 {
            let mut m = *n;
            m.start = t.max(0.0);
            m.cut_to(room.min(a.len - m.start).max(1.0 / 64.0));
            m.len = m.len.max(1.0 / 64.0);
            out.push(m);
        }
    };
    // the first time through, from the start marker
    for n in &c.notes {
        let p = n.start;
        if p >= st - 1e-9 && p < first_end {
            put(n, p - st, first_end - p);
        }
    }
    // then the loop's passes, one after another, each with all its notes - from the first pass
    // heard (#750) - up to 100,000 notes, so a huge length from a file can't make billions and
    // the limit ends the range in time. (Note by note, each with all its passes, the first
    // notes used the limit up and the last ones were missing all the way through - #778)
    if c.looping {
        let mut looped: Vec<&Note> = c.notes.iter().filter(|n| n.start >= ls - 1e-9 && n.start < le).collect();
        looped.sort_by(|x, y| x.start.total_cmp(&y.start));
        let base = le - st;
        let first = ((first_heard_pass(base, span, a.offset) - base) / span).round().max(0.0);
        let mut k = (first - 1.0).max(0.0);
        let mut made = 0usize;
        'passes: while !looped.is_empty() && base + k * span - a.offset < a.len {
            for n in &looped {
                if made >= crate::transform::MAX_GEN_NOTES {
                    break 'passes;
                }
                put(n, base + (n.start - ls) + k * span, le - n.start);
                made += 1;
            }
            k += 1.0;
        }
    }
    out.sort_by(|x, y| x.start.partial_cmp(&y.start).unwrap_or(std::cmp::Ordering::Equal).then(x.pitch.cmp(&y.pitch)));
    out
}

/// Where an arrangement clip's envelope point at clip position `p` is heard, on the clip's own
/// timeline (beats from where it starts on the arrangement), within its length: once from the
/// start marker, and on each loop pass for a looping clip - as `arr_clip_notes` places notes.
fn arr_point_times(a: &ArrClip, p: f64) -> Vec<f64> {
    let c = &a.clip;
    let LoopGeometry { le, st, ls, span, first_end } = loop_geometry(c);
    let mut out = vec![];
    let mut put = |el: f64| {
        let t = el - a.offset;
        if t >= -1e-9 && t < a.len - 1e-9 {
            out.push(t.max(0.0));
        }
    };
    if p >= st - 1e-9 && p < first_end {
        put(p - st);
    }
    if c.looping && p >= ls - 1e-9 && p < le {
        let mut el = first_heard_pass((le - st) + (p - ls), span, a.offset);
        let mut passes = 0;
        while el - a.offset < a.len && passes < crate::transform::MAX_GEN_NOTES {
            put(el);
            el += span;
            passes += 1;
        }
    }
    out
}

/// Moves the Set's tempo lane back by `at` beats, so that a render starting at 0 plays at the
/// tempos from `at` on (Consolidate, a bounced Arrangement clip - #518, #1156).
pub(crate) fn tempo_from(s: &mut Song, at: f64) {
    if let Some(l) = s.master.auto.iter_mut().find(|l| l.target == AutoTarget::Tempo && !l.points.is_empty()) {
        // (the value from `at` on: a step sitting right on it counts - #777)
        let v0 = l.value_after(at);
        // (the bent segment the range starts in keeps its bend for the part left: the new
        // point at the start was straight, so the render ran at a straightened tempo while
        // the clip's length and its pins were measured on the bent one - #812, as #665)
        let curve = l.points.iter().find(|p| p.beat > at + 1e-9).map_or(0.0, |next| l.piece_curve(at, next.beat));
        l.points.retain(|p| p.beat > at + 1e-9);
        for p in &mut l.points {
            p.beat -= at;
        }
        l.points.insert(0, AutoPoint { beat: 0.0, value: v0, curve });
    }
}

impl Track {
    /// Consolidate: the MIDI clips between `at` and `at + len` become one looping clip that
    /// covers exactly that time (named and coloured after the first). False when no MIDI clip
    /// lies there.
    pub fn consolidate_midi(&mut self, at: f64, len: f64, pool: &[crate::model::PoolGroove], amount: f32) -> bool {
        let Some(clip) = self.midi_range_clip(at, len, pool, amount) else { return false };
        self.put_clip(ArrClip::new(at, len, clip));
        true
    }

    /// The envelopes of the clips `over` (their parts heard between `at` and `at + len`) joined into
    /// one clip's of that length, for the targets `keep` keeps.
    pub(crate) fn heard_envelopes(&self, over: &[ArrClip], at: f64, len: f64, keep: impl Fn(AutoTarget) -> bool) -> Vec<AutoLane> {
        let end = at + len;
        let mut out = vec![];
        // as they are heard: each one's value where each clip's part
        // starts and ends, either side of every loop wrap, and its own points in between; over
        // a clip without that envelope, and where no clip plays, what the track plays there -
        // its own lane, else its control (a clip envelope overrides the track's lane, so its
        // static value pinned a part that followed the lane - #835). (Only the points
        // inside the part heard were copied: a ramp with no point there came out flat, and a
        // clip without the envelope took the one before's last value - #613.)
        // (unlinked envelopes too, on their own loop from when each clip started, as the engine
        // plays them - they were left out - #666)
        let mut targets: Vec<AutoTarget> = vec![];
        for c in over {
            for lane in c.clip.envelopes.iter().filter(|l| !l.points.is_empty()) {
                if keep(lane.target) && !targets.contains(&lane.target) {
                    targets.push(lane.target);
                }
            }
        }
        const EPS: f64 = 1e-6;
        for target in targets {
            // (a clip's Volume envelope scales the track's: 1.0 is none)
            let fixed = if target == AutoTarget::Volume { 1.0 } else { target.current_norm(self).unwrap_or(0.5) };
            let track_lane = self.auto_lane(target).filter(|l| target != AutoTarget::Volume && !l.points.is_empty());
            let neutral = |t: f64| track_lane.map_or(fixed, |l| l.value_at(at + t));
            // (each point with the part it is of - by where that starts -, the lane it was read from
            // and the beat it stands for there: the bends are cut from it below)
            let mut pts = vec![];
            // what the track plays from `p0` to `p1`: its lane's value at each end and its points between
            // (each point with its own value: a step - two points on one beat - was read as one
            // point, and came out as a ramp, as in the clips below)
            let of_track = |p0: f64, p1: f64| {
                let own = track_lane.iter().flat_map(|l| l.points.iter()).map(|p| (p.beat - at, p.value)).filter(move |p| p.0 > p0 && p.0 < p1 - EPS);
                let points: Vec<(f64, f32)> = [p0, p1 - EPS].into_iter().map(|t| (t, neutral(t))).chain(own).collect();
                points.into_iter().map(move |(t, value)| (AutoPoint { beat: t, value, curve: 0.0 }, track_lane.map(|l| (p0, l, at + t))))
            };
            // where no clip plays
            let mut parts: Vec<(f64, f64)> = over.iter().map(|c| (c.start - at, c.start + c.len - at)).collect();
            parts.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut from = 0.0;
            for (p0, p1) in parts.into_iter().chain([(len, len)]) {
                if p0 > from + EPS {
                    pts.extend(of_track(from, p0));
                }
                from = from.max(p1);
            }
            for c in over {
                let (p0, p1) = ((c.start.max(at) - at).max(0.0), (c.start + c.len).min(end) - at);
                if p1 <= p0 + EPS {
                    continue;
                }
                let Some(lane) = c.clip.envelopes.iter().find(|l| l.target == target && !l.points.is_empty()) else {
                    pts.extend(of_track(p0, p1));
                    continue;
                };
                let mut put = |t: f64, own: Option<f32>| {
                    let el = t + at - c.start + c.offset;
                    let local = lane.beat_in_clip(crate::model::clip_pos(&c.clip, el), el);
                    pts.push((AutoPoint { beat: t, value: own.unwrap_or_else(|| lane.value_at(local)), curve: 0.0 }, Some((p0, lane, local))));
                };
                put(p0, None);
                put(p1 - EPS, None);
                if lane.unlinked > 0.0 {
                    // its points and either side of each of its own wraps, where they are heard
                    let u = lane.unlinked.max(0.0625);
                    let mut k = ((p0 + at - c.start + c.offset) / u).floor().max(0.0);
                    let mut passes = 0;
                    while passes < crate::transform::MAX_GEN_NOTES {
                        let base = c.start - c.offset + k * u - at;
                        if base >= p1 - EPS {
                            break;
                        }
                        for p in lane.points.iter().filter(|p| p.beat < u) {
                            let t = base + p.beat;
                            if t > p0 && t < p1 - EPS {
                                put(t, Some(p.value));
                            }
                        }
                        if base > p0 + EPS {
                            put(base - EPS, None);
                            put(base, None);
                        }
                        k += 1.0;
                        passes += 1;
                    }
                    continue;
                }
                // its own points where the clip plays them
                for p in &lane.points {
                    for t in arr_point_times(c, p.beat) {
                        let t = c.start + t - at;
                        if t > p0 && t < p1 - EPS {
                            put(t, Some(p.value));
                        }
                    }
                }
                // either side of each loop wrap
                if c.clip.looping {
                    let LoopGeometry { le, st, span, .. } = loop_geometry(&c.clip);
                    // (from the first pass heard - #834)
                    let mut el = first_heard_pass(le - st, span, c.offset);
                    let mut passes = 0;
                    while passes < crate::transform::MAX_GEN_NOTES {
                        let t = c.start + el - c.offset - at;
                        if t >= p1 - EPS {
                            break;
                        }
                        if t > p0 + EPS {
                            put(t - EPS, None);
                            put(t, None);
                        }
                        el += span;
                        passes += 1;
                    }
                }
            }
            pts.sort_by(|x, y| x.0.beat.total_cmp(&y.0.beat));
            pts.dedup_by(|(b, _), (a, _)| (a.beat - b.beat).abs() < EPS * 0.01 && a.value == b.value);
            // (each piece keeps the bend of the segment it is cut from, not across a wrap or from
            // one clip into the next: every bend came out straight - #1256)
            for k in 0..pts.len().saturating_sub(1) {
                if let (Some((part, lane, from)), Some((next, _, to))) = (pts[k].1, pts[k + 1].1)
                    && part == next
                {
                    pts[k].0.curve = lane.piece_curve(from, to);
                }
            }
            if !pts.is_empty() {
                out.push(AutoLane { target, points: pts.into_iter().map(|p| p.0).collect(), unlinked: 0.0 });
            }
        }
        out
    }

    /// The audio clips heard between `at` and `at + len` (a deactivated one plays nothing: a range
    /// with only those was replaced by a silent recording - #1257).
    fn heard_audio(&self, at: f64, len: f64) -> impl Iterator<Item = &ArrClip> {
        self.arrangement.iter().filter(move |c| c.clip.is_audio() && c.clip.active && c.start < at + len - 1e-9 && c.start + c.len > at + 1e-9)
    }

    /// The notes the MIDI clips play between `at` and `at + len`, as one new looping clip of
    /// that length (named and coloured after the first); None when no MIDI clip lies there.
    /// `pool` and `amount`: the Set's Groove Pool and its Amount, for clips whose grooves differ.
    pub fn midi_range_clip(&self, at: f64, len: f64, pool: &[crate::model::PoolGroove], amount: f32) -> Option<Clip> {
        let end = at + len;
        // (a deactivated clip plays nothing, so it brings nothing in)
        let over: Vec<ArrClip> = self.arrangement.iter().filter(|c| !c.clip.is_audio() && c.clip.active && c.start < end - 1e-9 && c.start + c.len > at + 1e-9).map(|c| heard_part(c, at, end)).collect();
        let first = over.iter().min_by(|x, y| x.start.partial_cmp(&y.start).unwrap_or(std::cmp::Ordering::Equal))?;
        let mut clip = Clip::midi(&first.clip.name, first.clip.color, len);
        clip.sig = first.clip.sig;
        // (its groove, when every clip had the same one, and the clips' linked envelopes, each
        // point where it was heard)
        // (and only when its steps fall in the new clip where they fell in each old one: a groove
        // counts from its clip's beat 0, and a range beginning off the groove's length swung the
        // on-beats - #1130)
        let in_step = |c: &ArrClip, pg: &crate::model::PoolGroove| {
            let LoopGeometry { le, st, span, .. } = loop_geometry(&c.clip);
            let turns = c.clip.looping && c.offset + c.len > le - st + 1e-9;
            let whole = |x: f64, l: f64| l <= 0.0 || (x - (x / l).round() * l).abs() < 1e-6;
            [pg.groove.timing.len() as f64 * pg.groove.grid, pg.base].iter().all(|&l| whole(c.start - c.offset - st - at, l) && (!turns || whole(span, l)))
        };
        let one_groove = over.iter().all(|c| c.clip.groove == first.clip.groove && c.clip.groove.and_then(|g| pool.get(g)).is_none_or(|pg| in_step(c, pg)));
        if one_groove {
            clip.groove = first.clip.groove;
        }
        clip.envelopes = self.heard_envelopes(&over, at, len, |_| true);
        for c in &over {
            // (grooves that differ: each clip's notes as its groove plays them - the new clip
            // can carry only one groove, and the others' swing was lost - #667)
            let grooved;
            let c = match c.clip.groove.and_then(|g| pool.get(g)).filter(|_| !one_groove && !c.clip.notes.is_empty()) {
                Some(pg) => {
                    let mut g = c.clone();
                    g.clip.notes = crate::model::groove_notes(&c.clip.notes, pg, amount);
                    grooved = g;
                    &grooved
                }
                None => c,
            };
            for n in arr_clip_notes(c) {
                let t = c.start + n.start - at;
                if t >= -1e-9 && t < len {
                    let mut m = n;
                    m.start = t.max(0.0);
                    m.cut_to(len - m.start);
                    clip.notes.push(m);
                }
            }
        }
        clip.notes.sort_by(|x, y| x.start.partial_cmp(&y.start).unwrap_or(std::cmp::Ordering::Equal).then(x.pitch.cmp(&y.pitch)));
        Some(clip)
    }

    /// The lane in start order (a stable sort: clips at one start keep their order) - the one
    /// sort every edit that reorders a lane uses (#934).
    pub fn sort_lane(&mut self) {
        self.arrangement.sort_by(|x, y| x.start.total_cmp(&y.start));
    }

    /// Puts `ac` on the lane in place of what lies in its time - clips crossing its edges are cut
    /// there and the part under it goes, as a paste does - and returns where it is now. The one
    /// way a new or moved clip goes on a lane, so no two clips play over each other: a dropped
    /// clip or sample was pushed on top of what was there (#538, #618, #935).
    pub fn put_clip(&mut self, ac: ArrClip) -> usize {
        let id = ac.clip.id;
        self.replace_range(ac.start, ac.len, ac);
        self.arrangement.iter().position(|a| a.clip.id == id).unwrap_or(0)
    }

    /// Takes every clip out of `at`..`at + len` (clips crossing an edge are cut there) and puts
    /// `new` in their place.
    pub fn replace_range(&mut self, at: f64, len: f64, new: ArrClip) {
        let end = at + len;
        split_clips_at(&mut self.arrangement, at);
        split_clips_at(&mut self.arrangement, end);
        self.arrangement.retain(|c| !(c.start >= at - 1e-9 && c.start + c.len <= end + 1e-9));
        self.arrangement.push(new);
        self.sort_lane();
    }
}

/// Where the hits are in `ch` between frames `from` and `to`: a rise of the sound's energy
/// (in short steps) well above what came just before, and loud enough to matter, at least
/// 60 ms after the last one. The first frame always counts.
pub fn onset_frames(ch: &[Vec<f32>], sr: f32, from: usize, to: usize) -> Vec<usize> {
    let hop = 256usize;
    let len = ch.first().map(|c| c.len()).unwrap_or(0);
    let to = to.min(len);
    let mut out = vec![from];
    if to <= from + hop {
        return out;
    }
    let energy = |a: usize| -> f32 {
        let b = (a + hop).min(to);
        let mut e = 0.0f32;
        for c in ch {
            for v in &c[a..b] {
                e += v * v;
            }
        }
        10.0 * (e / ((b - a).max(1) * ch.len().max(1)) as f32 + 1e-12).log10()
    };
    let gap = (sr * 0.06) as usize;
    let mut avg = energy(from);
    let mut i = from + hop;
    while i + hop <= to {
        let e = energy(i);
        if e > avg + 8.0 && e > -45.0 && i - *out.last().unwrap_or(&from) >= gap {
            out.push(i);
        }
        avg = avg * 0.7 + e * 0.3;
        i += hop;
    }
    out
}

/// The beat (into the clip) where its audio reaches `secs` - the inverse of `audio_secs`.
pub(crate) fn beat_of_secs(c: &Clip, secs: f64, tempo: f64) -> f64 {
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    while audio_secs(c, hi, tempo) < secs && hi < 1e6 {
        hi *= 2.0;
    }
    for _ in 0..60 {
        let mid = (lo + hi) * 0.5;
        if audio_secs(c, mid, tempo) < secs {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) * 0.5
}

/// An audio clip with the timing it is heard with, so its beats can be found in its audio (and
/// back) with `audio_secs`: a warped one as it is; an unwarped one warped at the speed it plays
/// at - the tempo in force where it stands (`placed`: its start and offset in the Arrangement),
/// not the Set's own (#1133), and faster or slower when it is transposed, like tape (#1093).
/// Under a tempo that changes along the clip each beat is pinned.
pub(crate) fn as_heard(song: &Song, clip: &Clip, placed: Option<(f64, f64)>) -> Clip {
    let mut c = clip.clone();
    if !c.is_audio() || (c.warp && c.warp_bpm > 0.0) {
        return c;
    }
    let speed = crate::model::clip_pitch(&Clip { envelopes: vec![], ..clip.clone() }, 0.0, 0.0);
    c.warp = true;
    c.warp_markers.clear();
    c.warp_bpm = song.tempo / speed;
    let Some((start, offset)) = placed.filter(|p| tempo_at(song, p.0).is_some()) else { return c };
    // (the beat of the Arrangement where the clip's own beat `b` plays, the first time round)
    let begins = crate::model::clip_pos(clip, offset);
    let bpm = |b: f64| tempo_at(song, start + (b - begins).max(0.0)).unwrap_or(song.tempo).max(1.0);
    c.warp_bpm = bpm(begins) / speed;
    let end = crate::model::clip_end(clip);
    let step = (end / 4096.0).max(1.0);
    let beats: Vec<f64> = (1..).map(|k| k as f64 * step).take_while(|b| *b < end).chain([end]).collect();
    if beats.iter().any(|&b| (bpm(b) - bpm(begins)).abs() > 1e-3) {
        for b in beats {
            let secs = b * 60.0 / bpm(b) * speed;
            // (never back in the audio: where the tempo leaps up, the pins wait for it)
            if c.warp_markers.last().is_none_or(|p| secs > p[1]) {
                c.warp_markers.push([b, secs]);
            }
        }
    }
    c
}

/// Audio Quantize: the clip's hits moved `amount` of the way onto the `grid` (beats) by warp
/// markers pinned at them (`c` is the clip `as_heard`, so an unwarped one keeps its timing).
/// Returns how many hits were pinned; with none, `c` is best thrown away.
pub fn quantize_audio(c: &mut Clip, grid: f64, amount: f64, tempo: f64) -> usize {
    let Some(data) = c.audio.as_ref().and_then(|a| a.data.clone()) else { return 0 };
    let sr = data.sr.max(1.0);
    let len = data.ch().first().map(|x| x.len()).unwrap_or(0);
    let hits = onset_frames(data.ch(), sr, 0, len);
    let g = grid.max(1.0 / 64.0);
    // (every marker there already is kept - hand-placed ones included, which were thrown
    // away - and the hits are pinned between them, a hit right at one left to it - #266)
    let mut kept: Vec<[f64; 2]> = c.warp_markers.clone();
    kept.sort_by(|a, b| a[1].total_cmp(&b[1]));
    let mut placed: Vec<[f64; 2]> = vec![];
    for f in hits.into_iter().skip(1) {
        let s = f as f64 / sr as f64;
        if kept.iter().any(|k| (k[1] - s).abs() < 0.02) {
            continue;
        }
        let b = beat_of_secs(c, s, tempo);
        let t = (b / g).round() * g;
        let nb = b + (t - b) * amount.clamp(0.0, 1.0);
        // in order with the markers on either side and the pins before it (two hits wanting
        // one grid line: the first keeps it)
        let after = kept.iter().filter(|k| k[1] < s).map(|k| k[0]).chain(placed.last().map(|p| p[0])).fold(0.0f64, f64::max);
        let before = kept.iter().find(|k| k[1] > s).map_or(f64::MAX, |k| k[0]);
        if nb <= after + 1e-6 || nb >= before - 1e-6 || placed.last().is_some_and(|p| s <= p[1] + 1e-6) || nb <= 1e-6 {
            continue;
        }
        placed.push([nb, s]);
    }
    let n = placed.len();
    if n == 0 {
        return 0;
    }
    kept.extend(placed);
    kept.sort_by(|a, b| a[1].total_cmp(&b[1]));
    c.warp_markers = kept;
    n
}

/// The slice choices of Slice to New MIDI Track: (name, beats per slice; 0 = at the hits).
pub const SLICE_BY: [(&str, f64); 5] = [("At Hits (Transients)", 0.0), ("1/16", 0.25), ("1/8", 0.5), ("1/4", 1.0), ("1 Bar", 0.0)];

/// The warp pins of audio consolidated from beat `at` for `len` beats (`secs` long) under the
/// Set's tempo lane: a beat every `len / 4096` (at least one) pinned to the second the render
/// put it at, each measured on from the one before. Measured each from the range's start, as
/// #718's fix did, a long range under a tempo lane took millions of lane lookups on the window's
/// thread and froze it (#752).
pub(crate) fn warp_pins(song: &Song, at: f64, len: f64, secs: f64) -> Vec<[f64; 2]> {
    let step = (len / 4096.0).max(1.0);
    let mut pins: Vec<[f64; 2]> = vec![];
    let (mut b, mut prev, mut so_far) = (step, 0.0, 0.0);
    while b < len - 1e-9 {
        so_far += secs_between(song, at + prev, at + b);
        pins.push([b, so_far]);
        prev = b;
        b += step;
    }
    pins.push([len, secs]);
    pins
}

/// Audio `secs` long that was made while the Set played from beat `at` for `len` beats, warped so
/// that it plays in time there: at the tempo it was made at - on average over the range, under a
/// tempo lane (#518) - with each beat pinned to where it is when that tempo changes inside the
/// range (one tempo can't line the audio up then - #718, #1134).
pub(crate) fn warp_as_played(c: &mut Clip, song: &Song, at: f64, len: f64, secs: f64) {
    c.warp = true;
    c.warp_bpm = if secs > 1e-9 && tempo_at(song, at).is_some() { len * 60.0 / secs } else { song.tempo };
    let spb = 60.0 / c.warp_bpm.max(1.0);
    let pins = warp_pins(song, at, len, secs);
    // (off by more than a millisecond anywhere)
    if pins.iter().any(|m| (m[1] - m[0] * spb).abs() > 1e-3) {
        c.warp_markers = pins;
    }
}

/// `s` as a part of a file name: letters, digits, spaces and '-' kept, anything else '_'.
pub(crate) fn safe_file_name(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect()
}

/// A command's closing message with what went wrong on the way: the errors after it, or - when
/// nothing came of it (`none`) because of them - in its place. (Each error had a message of its
/// own, which the closing one replaced before it was drawn - #1259.)
/// The largest MIDI file read (one is a few hundred KB; the whole of a huge file named .mid was
/// read on the window's thread - #1390).
const MIDI_LIMIT: u64 = 64 << 20;

/// `said`, and the frozen tracks it says nothing of, by name: their sound is a render, and what
/// they hold comes back when they are unfrozen, so nothing is put in them (#1391).
fn with_frozen(said: &str, frozen: &[String]) -> String {
    match frozen {
        [] => said.to_string(),
        [one] => format!("{said}. {one} is frozen and was left out: unfreeze it to have it in"),
        many => format!("{said}. {} are frozen and were left out: unfreeze them to have them in", many.join(", ")),
    }
}

fn with_errors(said: &str, none: bool, failed: &[String]) -> String {
    match failed {
        [] => said.to_string(),
        _ if none => failed.join("; "),
        _ => format!("{said}, but not everything: {}", failed.join("; ")),
    }
}

impl App {
    /// Consolidate Time to New Scene: what every track plays in the time selection (or the
    /// loop brace) becomes a clip in a new scene at the end - MIDI tracks' notes, audio tracks'
    /// sound rendered - so an arrangement part can be launched from the Session View.
    pub fn consolidate_time_to_scene(&mut self) {
        let (at, len) = self.time_range();
        let s = self.song.scenes.len();
        // (the clips made first: the scene is added only when there is something to put in it)
        let mut made = vec![];
        let mut failed = vec![];
        let mut frozen = vec![];
        for ti in 0..self.song.tracks.len() {
            let t = &self.song.tracks[ti];
            if t.frozen.is_some() && t.heard_audio(at, len).next().is_some() {
                frozen.push(t.name.clone());
            }
            if t.is_group || t.frozen.is_some() {
                continue;
            }
            let clip = if t.heard_audio(at, len).next().is_some() {
                self.render_audio_range(ti, at, len).map_err(|e| failed.push(e)).ok()
            } else {
                t.midi_range_clip(at, len, &self.song.groove_pool, self.song.groove_amount)
            };
            if let Some(mut c) = clip {
                c.looping = true;
                made.push((ti, c));
            }
        }
        let n = made.len();
        if n == 0 {
            self.notify(&with_errors(&with_frozen(if frozen.is_empty() { "Nothing plays in that time: no scene was added" } else { "Nothing else plays in that time: no scene was added" }, &frozen), true, &failed));
            return;
        }
        self.song.scenes.push(Scene::new(format!("{}", s + 1)));
        for t in &mut self.song.tracks {
            if t.slots.len() < s + 1 {
                t.slots.resize(s + 1, None);
            }
            if t.no_stop.len() < s + 1 {
                t.no_stop.resize(s + 1, false);
            }
        }
        for (ti, c) in made {
            self.song.tracks[ti].slots[s] = Some(c);
        }
        self.song.fix();
        self.notify(&with_errors(&with_frozen(&format!("Scene {} holds {n} clip{} from the arrangement", s + 1, if n == 1 { "" } else { "s" }), &frozen), false, &failed));
        self.changed();
    }

    /// Slice to New MIDI Track: the selected audio clip cut into slices - at its hits, or one
    /// every 1/16, 1/8, 1/4 or bar - each on its own pad of a drum kit (from C1 up) on a new
    /// MIDI track, with a MIDI clip that plays them back in order, in the same place.
    pub fn slice_to_new_midi_track(&mut self, by: usize) {
        if self.clip_out_of_sight() {
            return;
        }
        let Some(sel) = self.sel.clip() else {
            self.notify("Select an audio clip to slice");
            return;
        };
        // (which part plays, when, and how the new clip loops: the one rule Convert to MIDI uses
        // too - `model::played_region`, #272, #524, #932)
        let Some(crate::convert::Source { ti, clip, slot, arr_start, arr_len, region }) = self.clip_source(sel) else { return };
        // (a frozen track's clip is its render, not a part of its own - #781)
        if self.song.tracks.get(ti).is_some_and(|t| t.frozen.is_some()) {
            self.notify("That track is frozen: unfreeze it first to slice its clip");
            return;
        }
        let Some(data) = clip.audio.as_ref().and_then(|a| a.data.clone()) else {
            self.notify("That isn't an audio clip (or its audio isn't loaded)");
            return;
        };
        let (b0, b1) = (region.from, region.to);
        let tempo = self.song.tempo;
        let sr = data.sr.max(1.0);
        let frame_at = |b: f64| ((crate::model::audio_secs(&clip, b, tempo) * sr as f64).max(0.0) as usize).min(data.ch().first().map(|c| c.len()).unwrap_or(0));
        let (f0, f1) = (frame_at(b0), frame_at(b1));
        if f1 <= f0 + 64 {
            self.notify("The clip is too short to slice");
            return;
        }
        // slice starts, in beats from the clip's start
        // (a bar as long as the clip's own signature or, in the Arrangement, the bar where it
        // stands says - #523)
        let bar = match (clip.sig, arr_start) {
            (None, Some(st)) => self.song.bar_info(st).2,
            _ => self.song.clip_bar_len(&clip),
        };
        let step = if by == 4 { bar } else { SLICE_BY.get(by).map(|s| s.1).unwrap_or(0.0) };
        let mut starts: Vec<f64> = if step > 0.0 {
            let mut v = vec![];
            let mut b = 0.0;
            while b0 + b < b1 - 1e-6 {
                v.push(b);
                b += step;
            }
            v
        } else {
            // (each hit's frame back to the beat where it plays: through the warp markers, as
            // the slice edges go to frames - a straight line cut warped clips off their hits -
            // #614)
            onset_frames(data.ch(), sr, f0, f1).into_iter().map(|f| (beat_of_secs(&clip, f as f64 / sr as f64, tempo) - b0).max(0.0)).collect()
        };
        let room = crate::fx::KIT_PADS - crate::fx::KIT_FIRST_SHOWN as usize;
        starts.truncate(room);
        let dir = self.render_dir("Sliced");
        let safe = safe_file_name(&clip.name);
        let stamp = self.file_stamp(&dir);
        let Some(mut kit) = self.song.device("drum_kit") else { return };
        kit.pads = vec![None; crate::fx::KIT_PADS];
        kit.pads_by_note = true;
        kit.preset = clip.name.clone();
        // (the slices play as the clip did: its Gain in their sound, its Transpose and Detune on
        // every pad - #1129)
        let gain = soundcraft_dsp::db_to_gain(clip.gain_db);
        let tune = clip.transpose + clip.detune / 100.0;
        if tune != 0.0 {
            kit.pad_mix = vec![crate::model::PadMix { tune, ..Default::default() }; crate::fx::KIT_PADS];
        }
        let mut midi = Clip::midi(&clip.name, clip.color, b1 - b0);
        region.shape(&mut midi);
        let mut lost = 0usize;
        for (k, &sb) in starts.iter().enumerate() {
            let eb = starts.get(k + 1).copied().unwrap_or(b1 - b0);
            let (fa, fb) = (frame_at(b0 + sb), frame_at(b0 + eb));
            if fb <= fa {
                continue;
            }
            // the slice's sound, with a 2 ms fade at its end so it doesn't click
            let fade = ((sr * 0.002) as usize).min((fb - fa) / 2).max(1);
            let mut inter = Vec::with_capacity((fb - fa) * 2);
            for i in fa..fb {
                let g = gain * if fb - i < fade { (fb - i) as f32 / fade as f32 } else { 1.0 };
                let l = data.ch()[0][i];
                let r = data.ch().get(1).map(|c| c[i]).unwrap_or(l);
                inter.push(l * g);
                inter.push(r * g);
            }
            let path = dir.join(format!("{} {stamp} {:02}.wav", safe.trim(), k + 1)).to_string_lossy().to_string();
            if crate::engine::write_render(&inter, &path, sr as u32).is_err() {
                lost += 1;
                continue;
            }
            let Ok(audio) = load_audio(&path) else {
                lost += 1;
                continue;
            };
            let pad = crate::fx::KIT_FIRST_SHOWN as usize + k;
            kit.pads[pad] = Some(AudioRef { path, data: Some(audio) });
            midi.notes.push(Note { pitch: pad as u8, start: sb, len: (eb - sb).max(1.0 / 64.0), vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        if midi.notes.is_empty() {
            self.notify("No slices could be made");
            return;
        }
        // the new track right after the clip's own: a plain one - the slices stand in for the
        // audio, as stems do, so the saved default MIDI track's effects, level and routing stay
        // off them (#810, the person's decision; Convert to MIDI and MIDI import keep it)
        self.sel.set_track(TrackRef::Track(ti));
        let nt = self.insert_plain_track(TrackKind::Midi);
        let t = &mut self.song.tracks[nt];
        t.name = clip.name.clone();
        // (the kit is the track's instrument: in the place of any it came with, never two - #265)
        let _ = t.put_device(kit, None, &[]);
        let n = midi.notes.len();
        if let Some(s) = slot {
            if t.slots.len() <= s {
                t.slots.resize(s + 1, None);
            }
            t.slots[s] = Some(midi);
            self.sel.set_clip(Some(ClipSel::Slot(nt, s)));
        } else if let Some(st) = arr_start {
            // (looping, it fills the place the clip filled; else as long as what it plays)
            let len = if midi.looping { arr_len } else { b1 - b0 };
            t.arrangement.push(ArrClip::new(st, len, midi));
        }
        // (a slice that couldn't be written is said, not left out without a word - #754)
        let note = if lost > 0 { format!(" ({lost} slice{} couldn't be written and are silent - is the disk full?)", if lost == 1 { "" } else { "s" }) } else { String::new() };
        self.notify(&format!("Sliced into {n} pads on a new track{note}"));
        self.changed();
    }

    /// Separate Stems to New Audio Tracks: the selected audio clip's sound split into vocals,
    /// drums, bass and the rest (src/stems.rs), each on a new audio track right after the
    /// clip's own, in the same place and with the same timing (a copy of the clip playing its
    /// stem); the original clip is switched off, so together they sound as it did.
    pub fn separate_stems(&mut self) {
        if self.clip_out_of_sight() {
            return;
        }
        let Some(sel) = self.sel.clip() else {
            self.notify("Select an audio clip to separate");
            return;
        };
        let (ti, clip, place) = match sel {
            ClipSel::Slot(ti, s) => match self.song.tracks.get(ti).and_then(|t| t.slots.get(s)).and_then(|c| c.clone()) {
                Some(c) => (ti, c, (Some(s), None)),
                None => return,
            },
            ClipSel::Arr(ti, k) => match self.song.tracks.get(ti).and_then(|t| t.arrangement.get(k)).cloned() {
                Some(a) => (ti, a.clip.clone(), (None, Some(a))),
                None => return,
            },
        };
        // (a frozen track's clip is its render: switched off, Unfreeze brought the part back
        // beside its stems, playing twice - #781)
        if self.song.tracks.get(ti).is_some_and(|t| t.frozen.is_some()) {
            self.notify("That track is frozen: unfreeze it first to separate its clip");
            return;
        }
        let Some(data) = clip.audio.as_ref().and_then(|a| a.data.clone()) else {
            self.notify("That isn't an audio clip (or its audio isn't loaded)");
            return;
        };
        if !crate::stems::fits(data.frames(), data.sr) {
            self.notify(&format!("Separate Stems takes recordings up to {} minutes: cut this one shorter first", (crate::stems::MAX_SECS / 60.0) as u32));
            return;
        }
        let stems = crate::stems::separate(data.ch(), data.sr);
        let dir = self.render_dir("Separated");
        let safe = safe_file_name(&clip.name);
        let stamp = self.file_stamp(&dir);
        let (slot, arr) = place;
        let mut after = ti;
        let mut made = 0;
        // (a stem that couldn't be written)
        let mut failed: Vec<&str> = vec![];
        // (what a failure puts back: the Set, the selection and the edit marks as they were, and
        // the stem files written deleted - inserting tracks renames the later ones still named
        // by their number and moves picked clips' track numbers, which taking the new tracks out
        // again didn't undo - #809)
        let before = (self.song.clone(), self.sel.clone(), self.changes, self.dirty);
        let mut written: Vec<String> = vec![];
        for (stem, name) in stems.iter().zip(crate::stems::STEM_NAMES) {
            let frames = stem.first().map(|c| c.len()).unwrap_or(0);
            let mut inter = Vec::with_capacity(frames * 2);
            for i in 0..frames {
                let l = stem[0][i];
                inter.push(l);
                inter.push(stem.get(1).map(|c| c[i]).unwrap_or(l));
            }
            let path = dir.join(format!("{} {stamp} {name}.wav", safe.trim())).to_string_lossy().to_string();
            if crate::engine::write_render(&inter, &path, data.sr as u32).is_err() {
                failed.push(name);
                continue;
            }
            written.push(path.clone());
            let Ok(audio) = load_audio(&path) else {
                failed.push(name);
                continue;
            };
            // a copy of the clip (its warping, loop and markers) playing the stem
            let mut c = clip.clone();
            // (on, even when the clip it came from was switched off: the stems stand in for it - #522)
            c.active = true;
            c.name = format!("{} {name}", clip.name);
            c.audio = Some(AudioRef { path, data: Some(audio) });
            self.sel.set_track(TrackRef::Track(after));
            // (plain: the default audio track's effects and level on each stem kept them from
            // adding up to the original - #779)
            let nt = self.insert_plain_track(TrackKind::Audio);
            let t = &mut self.song.tracks[nt];
            t.name = format!("{} {name}", clip.name);
            if let Some(s) = slot {
                if t.slots.len() <= s {
                    t.slots.resize(s + 1, None);
                }
                t.slots[s] = Some(c);
            } else if let Some(a) = &arr {
                t.arrangement.push(ArrClip { clip: c, ..a.clone() });
            }
            after = nt;
            made += 1;
        }
        if made == 0 {
            self.notify("The stems couldn't be written");
            return;
        }
        // (a stem that couldn't be written: the ones made are taken back and the original plays
        // on - switched off with a stem missing, that part of its sound was gone without a word;
        // left on beside the others, they would play twice - #754)
        if !failed.is_empty() {
            (self.song, self.sel, self.changes, self.dirty) = before;
            for p in &written {
                let _ = std::fs::remove_file(p);
            }
            self.notify(&format!("Separate Stems couldn't write the {} stem{}: nothing was changed (is the disk full?)", failed.join(", "), if failed.len() == 1 { "" } else { "s" }));
            return;
        }
        // the original clip off: the stems together sound as it did
        match sel {
            ClipSel::Slot(t, s) => {
                if let Some(Some(c)) = self.song.tracks.get_mut(t).and_then(|tr| tr.slots.get_mut(s)) {
                    c.active = false;
                }
            }
            ClipSel::Arr(t, k) => {
                if let Some(a) = self.song.tracks.get_mut(t).and_then(|tr| tr.arrangement.get_mut(k)) {
                    a.clip.active = false;
                }
            }
        }
        self.sel.set_track(TrackRef::Track(ti));
        self.notify(&format!("Separated into {made} stems on new tracks (the original clip is switched off)"));
        self.changed();
    }

    /// The tracks and time a command works on: the arrangement's time selection (its tracks), or
    /// a picked arrangement clip (its track and its time).
    fn arr_target(&self) -> Option<(Vec<usize>, f64, f64)> {
        if let Some((a, b, t0, t1)) = self.arr_sel
            && (b - a).abs() > 1e-6 {
                return Some((self.arr_sel_tracks(t0, t1), a.min(b).max(0.0), (b - a).abs()));
            }
        if let Some(ClipSel::Arr(ti, k)) = self.shown_clip() {
            let c = self.song.tracks.get(ti)?.arrangement.get(k)?;
            return Some((vec![ti], c.start, c.len));
        }
        None
    }

    /// Insert Silence (Ctrl+I in the Arrangement): opens up empty time, as long as the time
    /// selection (or the loop brace), at its start, on every track at once.
    pub fn insert_silence(&mut self) {
        let (a, len) = self.time_range();
        self.song.insert_time(a, len);
        self.time_edit_settle = true;
        self.sel.set_clip(None);
        self.notify("Inserted silence");
        self.changed();
    }

    /// Consolidate (Ctrl+J): on each chosen track, the clips in the chosen time become one new
    /// clip - MIDI clips' notes joined, audio clips rendered (with their gain and fades, before
    /// the track's devices) into a new sample.
    pub fn consolidate(&mut self) {
        let Some((tracks, at, len)) = self.arr_target() else {
            self.notify("Select some time or a clip in the Arrangement to consolidate");
            return;
        };
        let mut done = 0;
        let mut failed = vec![];
        // (the tracks consolidated: the new clip is picked among them only - a same-sized clip on
        // another track was picked, and the next edit hit it - #922)
        let mut joined = Vec::new();
        // (the Groove Pool, for MIDI clips whose grooves differ - #667)
        let (pool, amount) = (self.song.groove_pool.clone(), self.song.groove_amount);
        let mut frozen = vec![];
        for ti in tracks {
            let Some(t) = self.song.tracks.get(ti) else { continue };
            if t.frozen.is_some() && t.heard_audio(at, len).next().is_some() {
                frozen.push(t.name.clone());
            }
            if t.is_group || t.frozen.is_some() {
                continue;
            }
            if t.heard_audio(at, len).next().is_some() {
                match self.render_audio_range(ti, at, len) {
                    Ok(clip) => {
                        self.song.tracks[ti].put_clip(ArrClip::new(at, len, clip));
                        done += 1;
                        joined.push(ti);
                    }
                    Err(e) => failed.push(e),
                }
            } else if self.song.tracks[ti].consolidate_midi(at, len, &pool, amount) {
                done += 1;
                joined.push(ti);
            }
        }
        if done > 0 {
            self.sel.set_clip(joined.iter().find_map(|&ti| self.song.tracks[ti].arrangement.iter().position(|c| (c.start - at).abs() < 1e-9 && (c.len - len).abs() < 1e-9).map(|k| ClipSel::Arr(ti, k))));
            self.notify(&with_errors(&with_frozen(&format!("Consolidated {done} track{}", if done == 1 { "" } else { "s" }), &frozen), false, &failed));
            self.changed();
        } else {
            self.notify(&with_errors(&with_frozen("No clips there to consolidate", &frozen), true, &failed));
        }
    }

    /// The folder new audio of kind `sub` (Sliced, Separated, Consolidated, Frozen, Bounced,
    /// Recorded) is written to: `Samples/<sub>` beside the Set, or `<sub>` in AbleCraft's folder
    /// before it is saved; made if it isn't there (a failure shows when the file is written).
    pub(crate) fn render_dir(&self, sub: &str) -> std::path::PathBuf {
        let dir = match &self.path {
            Some(p) => p.parent().map(|d| d.join("Samples").join(sub)).unwrap_or_else(|| crate::prefs::app_dir().join(sub)),
            None => crate::prefs::app_dir().join(sub),
        };
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    /// A number for new files in `dir` (slices, stems, consolidated audio) that no file there
    /// has yet as a word of its name. The Set's own counter alone (`song.uid`) came round again
    /// after an Undo, which winds it back, and the new files overwrote ones a saved Set still
    /// used (#853).
    fn file_stamp(&mut self, dir: &std::path::Path) -> u64 {
        let taken: Vec<String> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        loop {
            let s = self.song.uid();
            let w = s.to_string();
            if !taken.iter().any(|n| n.split([' ', '.']).any(|x| x == w)) {
                return s;
            }
        }
    }

    /// Renders a track's audio clips between `at` and `at + len` (no devices, full level) into a
    /// new audio clip, saved beside the Set (or in AbleCraft's folder).
    fn render_audio_range(&mut self, ti: usize, at: f64, len: f64) -> Result<Clip, String> {
        let t = self.song.tracks.get(ti).ok_or("No such track")?.clone();
        let mut s = self.song.clone();
        {
            let o = &mut s.tracks[ti];
            o.devices.clear();
            o.auto.clear();
            split_clips_at(&mut o.arrangement, at);
            split_clips_at(&mut o.arrangement, at + len);
            o.arrangement.retain(|c| c.start >= at - 1e-9 && c.start + c.len <= at + len + 1e-9);
            for c in &mut o.arrangement {
                c.start -= at;
            }
        }
        // the tempo lane moved back with the clips, so the render plays at the tempos of
        // at..at+len, not of 0..len (#518)
        tempo_from(&mut s, at);
        let secs = crate::model::secs_between(&self.song, at, at + len);
        let sr = (self.engine.lock().sr as u32).max(8000);
        let (mut data, _) = crate::engine::render_track(&s, ti, sr)?;
        // exactly the chosen time (no tail), as long as the tempo lane makes it: it lines up
        // with what was there
        let frames = (secs * sr as f64).round() as usize;
        data.resize(frames * 2, 0.0);
        let dir = self.render_dir("Consolidated");
        let safe = safe_file_name(&t.name);
        let stamp = self.file_stamp(&dir);
        let path = dir.join(format!("{} {:.0}-{:.0} {}.wav", safe.trim(), at, at + len, stamp)).to_string_lossy().to_string();
        crate::engine::write_render(&data, &path, sr).map_err(|e| format!("Couldn't write the consolidated audio: {e}"))?;
        let audio = load_audio(&path).map_err(|e| format!("Couldn't read the consolidated audio back: {e}"))?;
        let first = t.heard_audio(at, len).min_by(|x, y| x.start.partial_cmp(&y.start).unwrap_or(std::cmp::Ordering::Equal));
        let (name, color) = first.map(|c| (c.clip.name.clone(), c.clip.color)).unwrap_or((t.name.clone(), t.color));
        let mut c = Clip::midi(&name, color, len);
        c.looping = false;
        // (what the clips did to the devices and sends goes on in the new clip: the render has
        // neither - #1123)
        let over: Vec<ArrClip> = t.heard_audio(at, len).map(|c| heard_part(c, at, at + len)).collect();
        c.envelopes = t.heard_envelopes(&over, at, len, |t| matches!(t, AutoTarget::Send(_) | AutoTarget::Device { .. }));
        c.audio = Some(AudioRef { path, data: Some(audio) });
        // (warped at the tempo it was rendered at when the clips it replaces followed the tempo:
        // made unwarped, it ran ahead or behind once the tempo changed - #153)
        if t.heard_audio(at, len).any(|a| a.clip.warp) {
            warp_as_played(&mut c, &self.song, at, len, secs);
        }
        Ok(c)
    }

    /// Import MIDI File: each part of the file (a track, or a channel of one) becomes a new MIDI
    /// track with its notes as one clip - in the Arrangement from the start (Arrangement View)
    /// or in the first scene's slot (Session View). The file's tempo is offered, not forced.
    pub fn import_midi_path(&mut self, path: &std::path::Path) {
        self.outside_edit = true;
        let data = match crate::files::read_bytes_limited(path, MIDI_LIMIT, "too big to be a MIDI file") {
            Ok(d) => d,
            Err(e) => {
                self.notify(&e);
                return;
            }
        };
        let f = match crate::midifile::parse(&data) {
            Ok(f) => f,
            Err(e) => {
                self.notify(&format!("{}: {e}", path.display()));
                return;
            }
        };
        if f.parts.is_empty() {
            self.notify("The MIDI file has no notes");
            return;
        }
        // (each part becomes a track: a small file can name tens of thousands)
        const MAX_PARTS: usize = 64;
        if f.parts.len() > MAX_PARTS {
            self.notify(&format!("{}: {} parts - AbleCraft imports MIDI files with up to {MAX_PARTS}.", path.display(), f.parts.len()));
            return;
        }
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "MIDI".into());
        let bar = self.song.bar_len();
        let arrange = self.view == View::Arrange;
        // (a Set with no scenes gets one: a clip in a slot with no scene would be dropped)
        if !arrange && self.song.scenes.is_empty() {
            self.song.scenes.push(crate::model::Scene::new("1"));
            self.song.fix();
        }
        let mut first_new = None;
        for part in &f.parts {
            let ti = self.insert_track(TrackKind::Midi);
            first_new.get_or_insert(ti);
            let end = part.notes.iter().map(|n| n.start + n.len).fold(0.0f64, f64::max);
            // (to a bar line: in the Arrangement the ones drawn there)
            let len = if arrange { self.song.bar_lines().ceil(end) } else { ((end / bar).ceil().max(1.0)) * bar };
            let name = if f.parts.len() == 1 && (part.name.is_empty() || part.name.starts_with("Channel")) { stem.clone() } else { part.name.clone() };
            let t = &mut self.song.tracks[ti];
            if !name.is_empty() {
                t.name = name.clone();
            }
            let mut clip = Clip::midi(&name, t.color, len);
            clip.notes = part.notes.clone();
            if arrange {
                t.arrangement.push(ArrClip::new(0.0, len, clip));
            } else {
                if t.slots.is_empty() {
                    t.slots.resize(self.song.scenes.len().max(1), None);
                }
                t.slots[0] = Some(clip);
            }
        }
        if let Some(ti) = first_new {
            self.sel.set_track(TrackRef::Track(ti));
        }
        let tempo_note = f.tempo.filter(|bpm| (bpm - self.song.tempo).abs() > 0.01).map(|bpm| format!(" (the file's tempo is {bpm:.2})")).unwrap_or_default();
        self.notify(&format!("Imported {} part{} from {}{tempo_note}", f.parts.len(), if f.parts.len() == 1 { "" } else { "s" }, stem));
        self.changed();
    }

    /// File > Import MIDI File...: picks a .mid file.
    pub fn import_midi_file(&mut self) {
        let dialog = craft_dialogs::FileDialog::open().filter("MIDI file", &["mid", "midi"]);
        self.ask_file(dialog, |app, _, p| app.import_midi_path(&p));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Consolidated audio keeps what its clips' envelopes did to the track's devices and sends,
    /// with the returns left out of the file (#1123); a soloed return doesn't silence it (#1122).
    #[test]
    fn consolidated_audio_keeps_its_device_and_send_envelopes() {
        let dir = crate::test_dir::TestDir::new("consolidate-1123");
        let (mut app, t) = warped_audio_app(&dir, "tone", (0..48_000 * 4).map(|i| (i as f32 * 0.05).sin() * 0.5).collect(), 8.0);
        let d = app.song.device("auto_filter").or_else(|| app.song.device("stereo_utility")).unwrap();
        let dev = AutoTarget::Device { dev: d.uid, param: 0 };
        app.song.tracks[t].devices.push(d);
        let ramp = |target| AutoLane { target, points: vec![AutoPoint { beat: 0.0, value: 0.2, curve: 0.0 }, AutoPoint { beat: 8.0, value: 0.8, curve: 0.0 }], unlinked: 0.0 };
        let plain = app.render_audio_range(t, 0.0, 8.0).expect("renders");
        assert!(plain.envelopes.is_empty());
        app.song.tracks[t].arrangement[0].clip.envelopes = vec![ramp(dev), ramp(AutoTarget::Send(0)), ramp(AutoTarget::Volume)];
        app.song.returns[0].solo = true;
        let c = app.render_audio_range(t, 0.0, 8.0).expect("renders");
        let mut kept: Vec<AutoTarget> = c.envelopes.iter().map(|l| l.target).collect();
        kept.sort_by_key(|t| format!("{t:?}"));
        assert_eq!(kept, [dev, AutoTarget::Send(0)], "the volume is in the audio");
        assert!((c.envelopes.iter().find(|l| l.target == dev).unwrap().value_at(4.0) - 0.5).abs() < 0.01);
        let audio = |c: &Clip| c.audio.as_ref().unwrap().data.as_ref().unwrap().ch()[0].clone();
        let (a, b) = (audio(&plain), audio(&c));
        let at = 48_000 * 2;
        let peak = |v: &[f32]| v[at..at + 4_800].iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak(&b) > 0.1, "not silent");
        // (half way the volume envelope stands at half: nothing else is in it)
        assert!((peak(&b) / peak(&a) - 0.5).abs() < 0.02, "{} of {}", peak(&b), peak(&a));
    }

    /// Bent envelopes keep their bends when their clips are consolidated: a whole segment, one the
    /// range cuts, a looping clip's, an unlinked one's, the track's own lane under a clip without
    /// one, and an audio clip's Send envelope (#1256).
    #[test]
    fn consolidated_envelopes_keep_their_bends() {
        let bent = |target, span: f64, unlinked| AutoLane { target, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 1.0 }, AutoPoint { beat: span * 0.75, value: 1.0, curve: -0.6 }, AutoPoint { beat: span, value: 0.2, curve: 0.0 }], unlinked };
        let clip = |len: f64, env: Vec<AutoLane>| {
            let mut c = Clip::midi("c", [0, 0, 0], len);
            c.notes = vec![Note { pitch: 60, start: 0.0, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
            c.envelopes = env;
            c
        };
        let pan = AutoTarget::Pan;
        // (what: the clips, the track's lane, the range)
        type Case = (&'static str, Vec<ArrClip>, Option<AutoLane>, f64, f64);
        let cases: Vec<Case> = vec![
            ("whole", vec![ArrClip::new(0.0, 4.0, clip(4.0, vec![bent(pan, 4.0, 0.0)]))], None, 0.0, 4.0),
            ("cut by the range", vec![ArrClip::new(0.0, 8.0, clip(8.0, vec![bent(pan, 8.0, 0.0)]))], None, 2.0, 5.0),
            ("looping", vec![ArrClip::new(0.0, 12.0, clip(4.0, vec![bent(pan, 4.0, 0.0)]))], None, 0.0, 12.0),
            ("unlinked", vec![ArrClip::new(0.0, 8.0, clip(4.0, vec![bent(pan, 3.0, 3.0)]))], None, 0.0, 8.0),
            ("over the track's lane", vec![ArrClip::new(0.0, 4.0, clip(4.0, vec![])), ArrClip::new(4.0, 4.0, clip(4.0, vec![bent(pan, 4.0, 0.0)]))], Some(bent(pan, 4.0, 0.0)), 0.0, 8.0),
        ];
        for (what, clips, lane, at, len) in cases {
            let mut app = crate::app::App::for_tests();
            app.song = Song::empty();
            let t = app.song.add_track(TrackKind::Midi, 0);
            let track = &mut app.song.tracks[t];
            track.arrangement = clips;
            track.auto.extend(lane);
            let heard = |t: &Track, b: f64| {
                let c = t.arrangement.iter().find(|c| b >= c.start && b < c.start + c.len).expect("a clip");
                let el = b - c.start + c.offset;
                c.clip.envelopes.iter().find(|l| l.target == pan).map_or_else(|| t.auto_lane(pan).unwrap().value_at(b), |l| l.value_in_clip(crate::model::clip_pos(&c.clip, el), el))
            };
            let beats: Vec<f64> = (0..(len * 16.0) as usize).map(|k| at + k as f64 / 16.0 + 0.01).collect();
            let before: Vec<f32> = beats.iter().map(|b| heard(&app.song.tracks[t], *b)).collect();
            app.arr_sel = Some((at, at + len, t, t));
            app.consolidate();
            assert_eq!(app.song.tracks[t].arrangement.iter().filter(|c| c.start == at && c.len == len).count(), 1, "{what}: {}", app.status);
            for (b, was) in beats.iter().zip(before) {
                let now = heard(&app.song.tracks[t], *b);
                assert!((now - was).abs() < 0.03, "{what}: {now} at beat {b}, {was} before");
            }
        }
        // an audio clip's Send envelope
        let dir = crate::test_dir::TestDir::new("consolidate-1256");
        let (mut app, t) = warped_audio_app(&dir, "tone", vec![0.2; 48_000 * 2], 4.0);
        app.song.tracks[t].arrangement[0].clip.envelopes = vec![bent(AutoTarget::Send(0), 4.0, 0.0)];
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.consolidate();
        let l = app.song.tracks[t].arrangement[0].clip.envelopes[0].clone();
        assert!((l.value_at(1.5) - bent(AutoTarget::Send(0), 4.0, 0.0).value_at(1.5)).abs() < 0.03, "{l:?}: {}", app.status);
    }

    /// A deactivated audio clip plays nothing: consolidating a range with only that says so and
    /// leaves it, to a new scene too, and one beside a heard clip doesn't name the new clip or
    /// decide its warp (#1257).
    #[test]
    fn consolidating_a_deactivated_audio_clip_leaves_it() {
        let dir = crate::test_dir::TestDir::new("consolidate-1257");
        let (mut app, t) = warped_audio_app(&dir, "tone", vec![0.2; 48_000 * 4], 4.0);
        app.song.tracks[t].arrangement[0].clip.active = false;
        app.finish_edit();
        let (id, scenes) = (app.song.tracks[t].arrangement[0].clip.id, app.song.scenes.len());
        app.view = View::Arrange;
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.consolidate();
        assert_eq!(app.status, "No clips there to consolidate");
        app.arr_sel = Some((0.0, 4.0, t, t));
        app.consolidate_time_to_scene();
        assert!(app.status.starts_with("Nothing plays in that time"), "{}", app.status);
        assert_eq!((app.song.scenes.len(), app.song.tracks[t].arrangement.len(), app.song.tracks[t].arrangement[0].clip.id), (scenes, 1, id));
        let mut on = app.song.tracks[t].arrangement[0].clone();
        (on.start, on.clip.active, on.clip.warp, on.clip.name) = (4.0, true, false, "Heard".into());
        app.song.tracks[t].arrangement.push(on);
        app.arr_sel = Some((0.0, 8.0, t, t));
        app.consolidate();
        let c = &app.song.tracks[t].arrangement[0].clip;
        assert!(c.name == "Heard" && !c.warp, "{} (warped: {})", c.name, c.warp);
    }

    /// Consolidate that can't write the audio says why, alone and beside a track that worked, and
    /// so does Consolidate Time to New Scene (#1259).
    #[test]
    fn a_consolidate_that_fails_says_why() {
        type Way = (&'static str, fn(&mut App));
        let ways: [Way; 2] = [("Consolidated 1 track", |a| a.consolidate()), ("holds 1 clip", |a| a.consolidate_time_to_scene())];
        for (worked, run) in ways {
            for tracks in [1usize, 2] {
                let dir = crate::test_dir::TestDir::new("consolidate-1259");
                let (mut app, t) = warped_audio_app(&dir, "tone", vec![0.2; 48_000 * 2], 4.0);
                if tracks == 2 {
                    let b = app.song.add_track(TrackKind::Audio, 1);
                    app.song.tracks[b].arrangement = app.song.tracks[t].arrangement.clone();
                }
                app.finish_edit();
                app.arr_sel = Some((0.0, 4.0, 0, tracks - 1));
                // (the last track's file, by the number its name will have)
                let stamp = app.song.clone().uid() + tracks as u64 - 1;
                crate::engine::FAIL_RENDER_WRITE.with(|f| *f.borrow_mut() = vec![format!(" {stamp}.wav")]);
                run(&mut app);
                crate::engine::FAIL_RENDER_WRITE.with(|f| f.borrow_mut().clear());
                assert!(app.status.contains("Couldn't write the consolidated audio"), "{tracks}: {}", app.status);
                assert_eq!(app.status.contains(worked), tracks == 2, "{tracks}: {}", app.status);
            }
        }
    }

    /// An App with its Set in `dir`, at 120 BPM, and an audio track holding `samples` (mono,
    /// 48 kHz) as a clip `name` warped at 120 BPM, `beats` long, at beat 0. Gives it and the track.
    fn warped_audio_app(dir: &crate::test_dir::TestDir, name: &str, samples: Vec<f32>, beats: f64) -> (crate::app::App, usize) {
        let mut app = crate::app::App::for_tests();
        app.path = Some(dir.join("Set.ablecraft"));
        app.song.tempo = 120.0;
        let t = app.song.add_track(TrackKind::Audio, 0);
        let data = std::sync::Arc::new(AudioData::new(48_000.0, vec![samples]));
        let mut c = Clip::midi(name, [0, 0, 0], beats);
        c.audio = Some(AudioRef { path: format!("{}.wav", name.to_lowercase()), data: Some(data) });
        c.warp = true;
        c.warp_bpm = 120.0;
        app.song.tracks[t].arrangement.push(ArrClip::new(0.0, beats, c));
        (app, t)
    }

    /// Two seconds of 48 kHz audio with three hits a little off beats 1, 2 and 3 at 120 BPM
    /// (40 and 30 ms late, 20 ms early).
    fn three_late_hits() -> Vec<f32> {
        let sr = 48000.0;
        let mut l = vec![0.0f32; 96000];
        for (k, late) in [(1usize, 0.04f32), (2, 0.03), (3, -0.02)] {
            let at = ((k as f32 * 0.5 + late) * sr) as usize;
            for i in 0..1500 {
                l[at + i] = (i as f32 * 0.3).sin() * 0.8 * (1.0 - i as f32 / 1500.0);
            }
        }
        l
    }

    fn n(pitch: u8, start: f64) -> Note {
        Note { pitch, start, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }
    }

    #[test]
    fn a_looping_clip_plays_its_notes_each_time_round() {
        let mut c = Clip::midi("Loop", [0, 0, 0], 2.0);
        c.notes = vec![n(60, 0.0), n(62, 1.0)];
        // four beats of a two-beat loop: each note twice
        let a = ArrClip::new(8.0, 4.0, c);
        let got: Vec<(f64, u8)> = arr_clip_notes(&a).iter().map(|x| (x.start, x.pitch)).collect();
        assert_eq!(got, vec![(0.0, 60), (1.0, 62), (2.0, 60), (3.0, 62)]);
    }

    #[test]
    fn consolidate_joins_midi_clips_and_the_gap_between() {
        let mut s = Song::default_set_with(1);
        let t = &mut s.tracks[0];
        let mut a = Clip::midi("A", [1, 2, 3], 1.0);
        a.notes = vec![n(60, 0.0)];
        let mut b = Clip::midi("B", [4, 5, 6], 1.0);
        b.notes = vec![n(64, 0.5)];
        t.arrangement = vec![
            ArrClip::new(0.0, 1.0, a),
            ArrClip::new(3.0, 1.0, b),
        ];
        assert!(t.consolidate_midi(0.0, 4.0, &[], 1.0));
        assert_eq!(t.arrangement.len(), 1);
        let c = &t.arrangement[0];
        assert_eq!((c.start, c.len, c.clip.name.as_str(), c.clip.length), (0.0, 4.0, "A", 4.0));
        let got: Vec<(f64, u8)> = c.clip.notes.iter().map(|x| (x.start, x.pitch)).collect();
        assert_eq!(got, vec![(0.0, 60), (3.5, 64)]);
    }

    #[test]
    fn hits_are_found_where_the_sound_jumps() {
        let sr = 48000.0;
        // silence, then three short bursts half a second apart
        let mut l = vec![0.0f32; 96000];
        for k in 0..3 {
            let at = 6000 + k * 24000;
            for i in 0..2000 {
                l[at + i] = ((i as f32 * 0.3).sin()) * 0.8 * (1.0 - i as f32 / 2000.0);
            }
        }
        let on = onset_frames(&[l.clone(), l], sr, 0, 96000);
        // the start, then each burst (found within a hop of where it begins)
        assert_eq!(on.len(), 4, "{on:?}");
        for (k, f) in on[1..].iter().enumerate() {
            let want = 6000 + k * 24000;
            assert!((*f as i64 - want as i64).abs() <= 256, "{f} vs {want}");
        }
    }

    /// A clip with no hits to pin is left as it was: not warped, its tempo untouched (#521).
    #[test]
    fn audio_quantize_with_no_hits_leaves_the_clip_alone() {
        let mut c = Clip::midi("Quiet", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "x.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(48000.0, vec![vec![0.0; 96000]; 2]))) });
        c.warp_bpm = 97.0;
        assert_eq!(quantize_audio(&mut c, 1.0, 1.0, 120.0), 0);
        assert!(!c.warp);
        assert_eq!(c.warp_bpm, 97.0);
        assert!(c.warp_markers.is_empty());
    }

    #[test]
    fn audio_quantize_pins_hits_to_the_grid() {
        // hits a little late of each beat (120 BPM: a beat is half a second)
        let (sr, l) = (48000.0, three_late_hits());
        let mut c = Clip::midi("Loop", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "x.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(sr, vec![l.clone(), l]))) });
        let mut s = Song::empty();
        s.tempo = 120.0;
        let mut c = as_heard(&s, &c, None);
        let n = quantize_audio(&mut c, 1.0, 1.0, 120.0);
        assert_eq!(n, 3);
        assert!(c.warp);
        // each hit is now heard on its beat
        for (k, m) in c.warp_markers.iter().enumerate() {
            assert!((m[0] - (k + 1) as f64).abs() < 1e-9, "{:?}", c.warp_markers);
        }
    }

    /// Consolidating MIDI keeps each envelope point only where its clip is heard: a point in a
    /// trimmed-off part stays out, and a looping clip's point comes round each pass (#519).
    #[test]
    fn consolidated_envelopes_are_where_the_clips_play() {
        let mut t = Track::new(1, "t", TrackKind::Midi, [0, 0, 0]);
        let env = |pts: &[(f64, f32)]| AutoLane { target: AutoTarget::Volume, points: pts.iter().map(|&(beat, value)| AutoPoint { beat, value, curve: 0.0 }).collect(), unlinked: 0.0 };
        // A: 8 beats long, ramping 0 to 1 over its first 3 beats, trimmed to 0..2
        let mut a = Clip::midi("A", [0, 0, 0], 8.0);
        a.envelopes = vec![env(&[(0.0, 0.0), (3.0, 1.0)])];
        // B: a 1-beat loop ramping 0.2 to 0.8 over its first half, placed for 2 beats at 2..4
        let mut b = Clip::midi("B", [0, 0, 0], 1.0);
        b.looping = true;
        b.envelopes = vec![env(&[(0.0, 0.2), (0.5, 0.8)])];
        t.arrangement = vec![ArrClip::new(0.0, 2.0, a), ArrClip::new(2.0, 2.0, b)];
        let c = t.midi_range_clip(0.0, 4.0, &[], 1.0).expect("a clip");
        assert_eq!(c.envelopes.len(), 1);
        let l = &c.envelopes[0];
        // what each clip played, where it played it: A's trimmed-off rise to 1 isn't heard over
        // B's time, and B's ramp comes round on both passes
        for (at, want) in [(1.0, 1.0 / 3.0), (1.99, 1.99 / 3.0), (2.25, 0.5), (2.75, 0.8), (3.0, 0.2), (3.25, 0.5), (3.9, 0.8)] {
            assert!((l.value_at(at) - want as f32).abs() < 0.01, "at {at}: {} (want {want})", l.value_at(at));
        }
    }

    /// Consolidating keeps a clip envelope's level where no point of it falls in the part
    /// heard, and gives a clip without that envelope the level it plays at without one (#613).
    #[test]
    fn consolidated_envelopes_keep_their_level_between_points() {
        let mut t = Track::new(1, "t", TrackKind::Midi, [0, 0, 0]);
        // A: a Pan envelope from 0 at beat 0 to 1 at beat 8, played from beat 4 for 4 beats
        let mut a = Clip::midi("A", [0, 0, 0], 8.0);
        a.looping = false;
        a.envelopes = vec![AutoLane { target: AutoTarget::Pan, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }, AutoPoint { beat: 8.0, value: 1.0, curve: 0.0 }], unlinked: 0.0 }];
        let mut arr = ArrClip::new(0.0, 4.0, a);
        arr.offset = 4.0;
        // B: no Pan envelope, at 4..8 (the track's pan is centre)
        let b = Clip::midi("B", [0, 0, 0], 4.0);
        t.arrangement = vec![arr, ArrClip::new(4.0, 4.0, b)];
        let c = t.midi_range_clip(0.0, 8.0, &[], 1.0).expect("a clip");
        let l = c.envelopes.iter().find(|l| l.target == AutoTarget::Pan).expect("the Pan envelope");
        for (at, want) in [(0.0, 0.5), (2.0, 0.75), (3.99, 1.0), (4.5, 0.5), (7.9, 0.5)] {
            assert!((l.value_at(at) - want).abs() < 0.01, "at {at}: {} (want {want})", l.value_at(at));
        }
    }

    /// Consolidating the last 10 beats of a 1-beat loop of 64 notes placed for 2,000 beats keeps
    /// the notes heard there: the note limit counted from the clip's start ran out near beat
    /// 1,563, and an empty clip took the music's place (#834).
    #[test]
    fn consolidating_the_end_of_a_long_loop_keeps_its_notes() {
        let mut t = Track::new(1, "t", TrackKind::Midi, [0, 0, 0]);
        let mut c = Clip::midi("Loop", [0, 0, 0], 1.0);
        c.looping = true;
        c.notes = (0..64).map(|k| Note { len: 1.0 / 64.0, ..n(60, k as f64 / 64.0) }).collect();
        // (a Pan envelope on it: its loop wraps walked from the range too)
        c.envelopes = vec![AutoLane { target: AutoTarget::Pan, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }, AutoPoint { beat: 0.5, value: 1.0, curve: 0.0 }], unlinked: 0.0 }];
        t.arrangement = vec![ArrClip::new(0.0, 2_000.0, c)];
        assert!(t.consolidate_midi(1_990.0, 10.0, &[], 1.0));
        let got = t.arrangement.iter().find(|a| (a.start - 1_990.0).abs() < 1e-9).expect("the consolidated clip");
        assert_eq!(got.clip.notes.len(), 640, "every note of the last 10 beats");
        let l = got.clip.envelopes.iter().find(|l| l.target == AutoTarget::Pan).expect("the Pan envelope");
        for (at, want) in [(0.25, 0.5), (9.25, 0.5), (9.75, 1.0)] {
            assert!((l.value_at(at) - want).abs() < 0.01, "at {at}: {} (want {want})", l.value_at(at));
        }
    }

    /// After Consolidate, the part from a clip without a Pan envelope still follows the track's
    /// Pan lane (a clip envelope overrides the track's lane, and it was pinned at the track's
    /// static pan), and so does a gap where no clip played (#835).
    #[test]
    fn a_consolidated_part_without_an_envelope_follows_the_track_lane() {
        let mut t = Track::new(1, "t", TrackKind::Midi, [0, 0, 0]);
        let lane = |pts: &[(f64, f32)]| AutoLane { target: AutoTarget::Pan, points: pts.iter().map(|&(beat, value)| AutoPoint { beat, value, curve: 0.0 }).collect(), unlinked: 0.0 };
        // the track's Pan sweeps from left at beat 0 to right at beat 12
        t.auto = vec![lane(&[(0.0, 0.0), (12.0, 1.0)])];
        // A at 0..4 with its own Pan held at 0.2; B at 4..8 with none; nothing at 8..12
        let mut a = Clip::midi("A", [0, 0, 0], 4.0);
        a.envelopes = vec![lane(&[(0.0, 0.2)])];
        let b = Clip::midi("B", [0, 0, 0], 4.0);
        t.arrangement = vec![ArrClip::new(0.0, 4.0, a), ArrClip::new(4.0, 4.0, b)];
        let c = t.midi_range_clip(0.0, 12.0, &[], 1.0).expect("a clip");
        let l = c.envelopes.iter().find(|l| l.target == AutoTarget::Pan).expect("the Pan envelope");
        let sweep = |b: f64| (b / 12.0) as f32;
        for at in [1.0, 3.9] {
            assert!((l.value_at(at) - 0.2).abs() < 0.01, "A's own at {at}: {}", l.value_at(at));
        }
        for at in [4.0, 5.0, 6.0, 7.9, 8.5, 10.0, 11.9] {
            assert!((l.value_at(at) - sweep(at)).abs() < 0.01, "the track's sweep at {at}: {} (want {})", l.value_at(at), sweep(at));
        }
    }

    /// Consolidating clips whose grooves differ keeps each one's swing: its notes come in as its
    /// groove plays them (the new clip carries one groove, and a swung clip's part played
    /// straight - #667).
    #[test]
    fn consolidated_clips_keep_their_own_grooves() {
        let mut t = Track::new(1, "t", TrackKind::Midi, [0, 0, 0]);
        let pool = vec![crate::model::PoolGroove::new(crate::model::swing_groove("Swing 16ths 66", 0.25, 66.0))];
        let sixteenths = |c: &mut Clip| c.notes = (0..8).map(|k| crate::model::Note { pitch: 60, start: k as f64 * 0.25, len: 0.1, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
        // A swung, B straight
        let mut a = Clip::midi("A", [0, 0, 0], 2.0);
        sixteenths(&mut a);
        a.groove = Some(0);
        let mut b = Clip::midi("B", [0, 0, 0], 2.0);
        sixteenths(&mut b);
        t.arrangement = vec![ArrClip::new(0.0, 2.0, a.clone()), ArrClip::new(2.0, 2.0, b)];
        let c = t.midi_range_clip(0.0, 4.0, &pool, 1.0).expect("a clip");
        assert_eq!(c.groove, None, "one clip has no groove: none for the new clip");
        let swung = crate::model::groove_notes(&a.notes, &pool[0], 1.0);
        assert!((swung[1].start - 0.25).abs() > 1e-3, "the groove moves the off-beat sixteenth");
        let starts: Vec<f64> = c.notes.iter().map(|n| n.start).collect();
        for (k, n) in swung.iter().enumerate() {
            assert!((starts[k] - n.start).abs() < 1e-9, "A's sixteenth {k} as its groove played it: {} not {}", starts[k], n.start);
        }
        for k in 0..8 {
            assert!((starts[8 + k] - (2.0 + k as f64 * 0.25)).abs() < 1e-9, "B stays straight");
        }
    }

    /// Consolidating keeps an unlinked clip envelope as it was heard - its own loop, from when
    /// the clip started, whatever the clip's position (#666).
    #[test]
    fn consolidated_unlinked_envelopes_keep_moving() {
        let mut t = Track::new(1, "t", TrackKind::Midi, [0, 0, 0]);
        // a 4-beat clip with a 1-beat unlinked ramp 0 to 1, played from 1 beat in, at 0..3
        let mut a = Clip::midi("A", [0, 0, 0], 4.0);
        a.looping = false;
        let p = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        a.envelopes = vec![AutoLane { target: AutoTarget::Volume, points: vec![p(0.0, 0.0), p(1.0, 1.0)], unlinked: 1.0 }];
        let mut arr = ArrClip::new(0.0, 3.0, a);
        arr.offset = 0.5;
        t.arrangement = vec![arr];
        let c = t.midi_range_clip(0.0, 3.0, &[], 1.0).expect("a clip");
        let l = c.envelopes.iter().find(|l| l.target == AutoTarget::Volume).expect("the unlinked envelope comes along");
        // (heard at elapsed = t + 0.5: its loop restarts at t = 0.5, 1.5, 2.5)
        for (at, want) in [(0.0, 0.5), (0.25, 0.75), (0.75, 0.25), (1.0, 0.5), (1.45, 0.95), (2.0, 0.5), (2.75, 0.25)] {
            assert!((l.value_at(at) - want).abs() < 0.01, "at {at}: {} (want {want})", l.value_at(at));
        }
    }

    /// Consolidating under a tempo lane renders at the tempos of the range, and as long as the
    /// range lasts (#518).
    #[test]
    fn consolidate_follows_the_tempo_lane() {
        let dir = crate::test_dir::TestDir::new("consolidate-lane");
        let (mut app, t) = warped_audio_app(&dir, "Loop", vec![0.2f32; 48_000 * 40], 80.0);
        // 120 BPM until beat 64, then 60 BPM
        app.song.master.auto.push(tempo_lane(&[(0.0, 120.0, 0.0), (64.0, 120.0, 0.0), (64.001, 60.0, 0.0)]));
        let out = app.render_audio_range(t, 64.0, 8.0).expect("renders");
        let frames = out.audio.as_ref().and_then(|a| a.data.as_ref()).map(|d| d.frames()).unwrap_or(0);
        // 8 beats at 60 BPM: 8 s
        assert!((frames as f64 / 48_000.0 - 8.0).abs() < 0.05, "{} s", frames as f64 / 48_000.0);
        assert!((out.warp_bpm - 60.0).abs() < 0.5, "warped at {}", out.warp_bpm);
        assert!(out.warp_markers.is_empty(), "one tempo over the range: no pins needed");
    }

    /// Consolidate starting exactly on a two-point tempo step (both points at beat 64) renders
    /// at the tempo after it: at the one before, the 8 s clip held 4 s of sound and 4 of silence
    /// (#777).
    #[test]
    fn consolidate_on_a_tempo_step_renders_at_the_tempo_after_it() {
        let td = crate::test_dir::TestDir::new("consolidate-step");
        let (mut app, t) = warped_audio_app(&td, "Loop", vec![0.2f32; 48_000 * 40], 80.0);
        app.song.master.auto.push(tempo_lane(&[(0.0, 120.0, 0.0), (64.0, 120.0, 0.0), (64.0, 60.0, 0.0), (100.0, 60.0, 0.0)]));
        let out = app.render_audio_range(t, 64.0, 8.0).expect("renders");
        let d = out.audio.as_ref().and_then(|a| a.data.clone()).expect("audio");
        let ch = &d.ch()[0];
        assert!((ch.len() as f64 / 48_000.0 - 8.0).abs() < 0.05, "{} s", ch.len() as f64 / 48_000.0);
        let last = ch[ch.len() - 48_000..ch.len() - 4_800].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(last > 0.1, "the last second sounds: {last}");
    }

    /// A 1-beat loop of 64 sixteenths, each its own pitch, placed for 2,000 beats - 128,000
    /// notes, past the 100,000-note limit: every pitch is there up to where the limit ends the
    /// range; note by note the first pitches took the limit and the last were missing all the
    /// way through (#778).
    #[test]
    fn a_loop_past_the_note_limit_keeps_every_pitch_until_it_ends() {
        let mut c = Clip::midi("dense", [0, 0, 0], 1.0);
        c.looping = true;
        c.notes = (0..64).map(|k| Note { pitch: k as u8, start: k as f64 / 64.0, len: 1.0 / 64.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
        let a = ArrClip::new(0.0, 2000.0, c);
        let notes = arr_clip_notes(&a);
        assert!(notes.len() <= crate::transform::MAX_GEN_NOTES + 64, "{}", notes.len());
        let end = notes.iter().map(|n| n.start).fold(0.0, f64::max);
        for p in 0..64u8 {
            let last = notes.iter().filter(|n| n.pitch == p).map(|n| n.start).fold(-1.0, f64::max);
            assert!(last >= end - 1.0, "pitch {p} last plays at beat {last}, the range ends at {end}");
        }
    }

    /// A long warped range under a tempo lane: its warp pins are measured each from the one
    /// before, so the lane is looked up about as often as the range has sixteenths - measured
    /// each from the range's start they took millions of lookups and froze the window - and they
    /// land where measuring from the start puts them (#752).
    #[test]
    fn warp_pins_measure_on_from_pin_to_pin() {
        let mut s = Song::empty();
        s.master.auto.push(tempo_lane(&[(0.0, 120.0, 0.0), (512.0, 60.0, 0.0)]));
        let len = 512.0;
        let secs = secs_between(&s, 0.0, len);
        crate::model::TEMPO_LOOKUPS.with(|c| c.set(0));
        let pins = warp_pins(&s, 0.0, len, secs);
        let lookups = crate::model::TEMPO_LOOKUPS.with(|c| c.get());
        assert!(lookups < 4 * 16 * 512, "{lookups} lane lookups for {} pins", pins.len());
        for p in pins.iter().step_by(37) {
            let want = secs_between(&s, 0.0, p[0]);
            assert!((p[1] - want).abs() < 1e-6, "pin at beat {}: {} s, measured from the start {want} s", p[0], p[1]);
        }
    }

    /// Consolidated warped audio over a range where the tempo changes plays each beat where the
    /// render put it: pinned beat by beat, not stretched at one average tempo (#718).
    #[test]
    fn consolidated_audio_keeps_time_across_a_tempo_change() {
        let dir = crate::test_dir::TestDir::new("consolidate-change");
        let (mut app, t) = warped_audio_app(&dir, "Loop", vec![0.2f32; 48_000 * 10], 8.0);
        // 120 BPM over beats 0-4, 60 BPM over 4-8
        app.song.master.auto.push(tempo_lane(&[(0.0, 120.0, 0.0), (4.0, 120.0, 0.0), (4.0, 60.0, 0.0)]));
        let out = app.render_audio_range(t, 0.0, 8.0).expect("renders");
        // 2 s then 4 s: each beat of the clip reads the audio where the render put that beat
        for (beat, want) in [(2.0, 1.0), (4.0, 2.0), (6.0, 4.0), (8.0, 6.0)] {
            let got = crate::model::audio_secs(&out, beat, 120.0);
            assert!((got - want).abs() < 0.01, "beat {beat}: {got} s of audio, not {want}");
        }
    }

    /// Consolidating under a bent tempo segment that starts before the range renders at the
    /// bent tempo: each beat of the clip is in the render where the Set's own lane puts it
    /// (#812: the shifted lane's new start point was straight, so the render ran at a
    /// straightened tempo).
    #[test]
    fn consolidating_under_a_bent_tempo_segment_keeps_its_bend() {
        let dir = crate::test_dir::TestDir::new("consolidate-bent");
        // a ramp: each sample's value says which moment of the recording it is
        let (mut app, t) = warped_audio_app(&dir, "Ramp", (0..48_000 * 12).map(|i| i as f32 / 1.0e6).collect(), 16.0);
        // 120 down to 60 BPM over beats 0-16, bent
        app.song.master.auto.push(tempo_lane(&[(0.0, 120.0, 0.8), (16.0, 60.0, 0.0)]));
        let out = app.render_audio_range(t, 4.0, 8.0).expect("renders");
        let audio = out.audio.as_ref().and_then(|a| a.data.clone()).expect("audio");
        let at = |x: f64| {
            // where the Set's lane puts beat 4 + x in the render, and what is there
            let secs = secs_between(&app.song, 4.0, 4.0 + x);
            let i = (secs * audio.sr as f64).round() as usize;
            audio.ch()[0][i.min(audio.frames() - 1)] as f64
        };
        // the clip plays its beat b from 0.5 s per beat into the recording (120 BPM)
        let (a, b) = (at(2.0), at(6.0));
        let want = (4.0 + 2.0) / (4.0 + 6.0);
        assert!(a > 0.0 && b > 0.0, "{a} {b}");
        assert!((a / b - want).abs() < 0.01, "beats 6 and 10 of the clip where the bent lane puts them: {} vs {want}", a / b);
    }

    /// Consolidated audio follows the tempo as the warped clips it replaces did (#153).
    #[test]
    fn consolidated_warped_audio_stays_warped() {
        let dir = crate::test_dir::TestDir::new("consolidate");
        let (mut app, t) = warped_audio_app(&dir, "Loop", vec![0.2f32; 96_000], 4.0);
        let mut c = app.song.tracks[t].arrangement[0].clip.clone();
        let warped = app.render_audio_range(t, 0.0, 4.0).expect("renders");
        c.warp = false;
        app.song.tracks[t].arrangement[0].clip = c;
        let plain = app.render_audio_range(t, 0.0, 4.0).expect("renders");
        assert!(warped.warp && warped.warp_bpm == app.song.tempo, "follows the tempo");
        assert!(!plain.warp, "unwarped audio stays unwarped");
    }

    /// Slices play as the clip they stand in for: an unwarped clip under a 60 BPM tempo lane is
    /// cut where it plays (a second a beat - #1133), at its Gain, and every pad is tuned by its
    /// Transpose and Detune (#1129). Audio Quantize warps it at that tempo too, not at the Set's.
    #[test]
    fn slices_and_quantize_follow_what_the_clip_plays() {
        let dir = crate::test_dir::TestDir::new("slice-1129");
        // each sample's value says which moment of the recording it is; a hit each second
        let ramp: Vec<f32> = (0..48_000 * 10).map(|i| i as f32 / 1.0e6 + if i % 48_000 > 47_000 { 0.4 } else { 0.0 }).collect();
        let (mut app, t) = warped_audio_app(&dir, "Ramp", ramp, 8.0);
        app.song.master.auto.push(tempo_lane(&[(0.0, 60.0, 0.0)]));
        let c = &mut app.song.tracks[t].arrangement[0].clip;
        (c.warp, c.gain_db) = (false, -6.0206);
        let quarters = SLICE_BY.iter().position(|s| s.1 == 1.0).unwrap();
        app.view = View::Arrange;
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.slice_to_new_midi_track(quarters);
        let kit = app.song.tracks[t + 1].devices.iter().find(|d| d.kind == "drum_kit").expect(&app.status);
        let pads: Vec<_> = kit.pads.iter().flatten().collect();
        assert_eq!(pads.len(), 8);
        for (k, p) in pads.iter().enumerate() {
            let first = p.data.as_ref().unwrap().ch()[0][0];
            assert!((first - k as f32 * 0.048 * 0.5).abs() < 1e-3, "slice {k} begins at {first}");
        }
        assert!(kit.pad_mix.iter().all(|m| m.tune == 0.0));
        let c = &mut app.song.tracks[t].arrangement[0].clip;
        (c.warp, c.warp_bpm, c.transpose, c.detune) = (true, 60.0, 5.0, 50.0);
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.slice_to_new_midi_track(quarters);
        assert_eq!(crate::fx::kit_pad_mix(&app.song.tracks[t + 1].devices[0], crate::fx::KIT_FIRST_SHOWN as usize).tune, 5.5);
        // quantized: pinned, and still a second a beat
        let c = &mut app.song.tracks[t].arrangement[0].clip;
        (c.warp, c.transpose, c.detune) = (false, 0.0, 0.0);
        app.sel.set_clip(Some(ClipSel::Arr(t, 0)));
        app.pr_grid = 1.0;
        app.quantize_selected();
        let c = &app.song.tracks[t].arrangement[0].clip;
        assert!(c.warp && c.warp_bpm == 60.0 && !c.warp_markers.is_empty(), "{} {}", c.warp_bpm, app.status);
        // transposed and unwarped, it plays faster: its beats lie closer together in the audio
        let mut up = c.clone();
        (up.warp, up.transpose) = (false, 12.0);
        assert!((audio_secs(&as_heard(&app.song, &up, Some((0.0, 0.0))), 2.0, 60.0) - 4.0).abs() < 1e-9);
    }

    /// Clips sharing a groove keep it when consolidated only while its steps stay where they
    /// were; a range beginning off the groove's length writes the grooved notes in (#1130).
    #[test]
    fn a_consolidated_groove_keeps_its_steps() {
        let groove = crate::library::GrooveFile { timing: vec![0.0, 0.08], grid: 0.25, ..crate::library::groove_from_notes("Swing", &[], 0.5) };
        let pool = [crate::model::PoolGroove { groove, base: 0.25, quantize: 0.0, timing: 1.0, random: 0.0, velocity: 0.0 }];
        let mut t = Song::default_set_with(1).tracks.remove(0);
        let mut c = Clip::midi("C", [0, 0, 0], 8.0);
        c.groove = Some(0);
        c.notes = (0..32).map(|k| Note { pitch: 60, start: k as f64 * 0.25, len: 0.1, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
        t.arrangement = vec![ArrClip::new(0.0, 8.0, c)];
        let heard = |c: &Clip| match c.groove {
            Some(g) => crate::model::groove_notes(&c.notes, &pool[g], 1.0),
            None => c.notes.clone(),
        };
        for (at, keeps) in [(1.0, true), (0.25, false)] {
            let out = t.midi_range_clip(at, 4.0, &pool, 1.0).unwrap();
            assert_eq!(out.groove.is_some(), keeps, "from {at}");
            for n in heard(&out).iter().filter(|n| n.start > 0.0) {
                let in_set = n.start + at;
                let step = (in_set / 0.25).floor() as i64;
                let late = in_set - step as f64 * 0.25;
                assert!((late - if step % 2 == 1 { 0.08 } else { 0.0 }).abs() < 1e-6, "from {at}: a note at {in_set}");
            }
        }
    }

    /// A note cut at the clip's end or the range's keeps its curves' part up to there, at their
    /// own speed (#1131).
    #[test]
    fn a_cut_notes_curve_isnt_squeezed() {
        let mut n = Note { pitch: 60, start: 0.0, len: 4.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        n.expr.add(0, 0.0, 0.0);
        n.expr.add(0, 1.0, 12.0);
        let mut c = Clip::midi("C", [0, 0, 0], 4.0);
        c.notes = vec![n];
        let mut t = Song::default_set_with(1).tracks.remove(0);
        t.arrangement = vec![ArrClip::new(0.0, 2.0, c)];
        let end = |n: &Note| (n.len, n.expr.value(0, 1.0).unwrap());
        assert_eq!(end(&arr_clip_notes(&t.arrangement[0])[0]), (2.0, 6.0));
        assert_eq!(end(&t.midi_range_clip(0.0, 1.0, &[], 1.0).unwrap().notes[0]), (1.0, 3.0));
        t.arrangement[0].len = 4.0;
        assert_eq!(end(&t.midi_range_clip(0.0, 4.0, &[], 1.0).unwrap().notes[0]), (4.0, 12.0), "a whole note as it was");
    }

    /// Audio Quantize keeps hand-placed warp markers and pins the hits between them (#266).
    #[test]
    fn audio_quantize_keeps_hand_placed_markers() {
        let (sr, l) = (48000.0, three_late_hits());
        let mut c = Clip::midi("Loop", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "x.wav".into(), data: Some(std::sync::Arc::new(AudioData::new(sr, vec![l.clone(), l]))) });
        c.warp = true;
        c.warp_bpm = 120.0;
        // a marker placed by hand between the second and third hits
        let hand = [2.5, 1.27];
        c.warp_markers = vec![hand];
        let n = quantize_audio(&mut c, 1.0, 1.0, 120.0);
        assert!(c.warp_markers.contains(&hand), "the hand-placed marker stays: {:?}", c.warp_markers);
        assert_eq!(n, 3, "{:?}", c.warp_markers);
        assert!(c.warp_markers.windows(2).all(|w| w[0][0] < w[1][0] && w[0][1] < w[1][1]), "in order: {:?}", c.warp_markers);
    }

    #[test]
    fn insert_time_opens_a_gap() {
        let mut s = Song::default_set_with(1);
        s.tracks[0].arrangement = vec![ArrClip::new(4.0, 2.0, Clip::midi("C", [0, 0, 0], 2.0))];
        s.insert_time(2.0, 4.0);
        assert_eq!(s.tracks[0].arrangement[0].start, 8.0);
    }
}
