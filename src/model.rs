//! The song: tracks, clips, scenes, devices. Everything the user edits and saves.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const CLIP_COLORS: [[u8; 3]; 16] = [
    [248, 240, 48], [184, 248, 0], [128, 248, 96], [32, 248, 168],
    [8, 216, 248], [0, 144, 248], [136, 96, 248], [216, 64, 184],
    [248, 56, 88], [248, 104, 8], [200, 152, 32], [144, 112, 72],
    [248, 168, 80], [240, 240, 120], [152, 184, 136], [128, 160, 184],
];

/// The colours a new Set starts with: (MIDI, MIDI, audio, audio, return A, return B, main).
/// Watching ten new Sets in the original showed the rule: each Set picks one of a fixed
/// number of schemes (the same scheme came up twice), the two MIDI tracks share a family of
/// neighbouring colours, the two audio tracks another, and the returns and the main track a
/// third. AbleCraft builds its own twelve schemes that way from its clip palette.
pub fn set_color_scheme(seed: u64) -> [[u8; 3]; 7] {
    let n = CLIP_COLORS.len();
    let s = (seed % 12) as usize;
    let pick = |i: usize| CLIP_COLORS[i % n];
    // the MIDI pair starts somewhere round the palette, the audio pair two to five steps on,
    // the returns and main about half-way round
    let m = (s * 5) % n;
    let a = m + 2 + s % 4;
    let r = m + 7 + (s * 3) % 5;
    [pick(m), pick(m + 1), pick(a), pick(a + 1), pick(r), pick(r + 1), pick(r + 2)]
}

/// How many colour schemes [`set_color_scheme`] has.
pub const COLOR_SCHEMES: u64 = 12;

/// The scheme the last new Set got (`u64::MAX`: none yet). AbleCraft starts it from the one kept
/// in Settings, so the next launch never repeats the last one.
static LAST_SCHEME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);

/// The scheme the last new Set got, if any.
pub fn last_scheme() -> Option<u64> {
    let s = LAST_SCHEME.load(std::sync::atomic::Ordering::Relaxed);
    (s < COLOR_SCHEMES).then_some(s)
}

/// Takes `s` as the last scheme used (from Settings at start).
pub fn note_scheme(s: Option<u64>) {
    LAST_SCHEME.store(s.filter(|s| *s < COLOR_SCHEMES).unwrap_or(u64::MAX), std::sync::atomic::Ordering::Relaxed);
}

/// A scheme picked at random, never the last one. The clock's nanoseconds are mixed first:
/// Windows' clock moves in 100 ns steps, so its nanoseconds alone always gave one of three
/// schemes (every multiple of 100 is 0, 4 or 8 counted in twelves).
pub fn random_scheme() -> u64 {
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let s = pick_scheme(mix(t ^ (u64::from(std::process::id()) << 32) ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15)), last_scheme());
    note_scheme(Some(s));
    s
}

/// splitmix64: every bit of `x` moves every bit of the result.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// A scheme from the random number `x`: any of the twelve, or one of the other eleven than `last`.
fn pick_scheme(x: u64, last: Option<u64>) -> u64 {
    match last {
        Some(last) => (last + 1 + x % (COLOR_SCHEMES - 1)) % COLOR_SCHEMES,
        None => x % COLOR_SCHEMES,
    }
}

#[cfg(test)]
mod scheme_tests {
    use super::*;

    /// Clock readings in Windows' 100 ns steps reach every scheme once mixed (unmixed they gave
    /// only three), and a new pick is never the last one.
    #[test]
    fn every_scheme_comes_up_and_none_twice_running() {
        let mut seen = [false; COLOR_SCHEMES as usize];
        let mut last = None;
        for i in 0..2000u64 {
            let s = pick_scheme(mix(1_700_000_000_000_000_000 + i * 100), last);
            assert!(s < COLOR_SCHEMES);
            assert_ne!(Some(s), last, "the same scheme twice running");
            seen[s as usize] = true;
            last = Some(s);
        }
        assert!(seen.iter().all(|s| *s), "every scheme comes up: {seen:?}");
        let unmixed: std::collections::BTreeSet<u64> = (0..2000u64).map(|i| (1_700_000_000_000_000_000 + i * 100) % COLOR_SCHEMES).collect();
        assert_eq!(unmixed.len(), 3, "(the old way: three schemes)");
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub pitch: u8,
    pub start: f64,
    pub len: f64,
    pub vel: u8,
    /// the chance (0..1) that the note plays each time it comes round
    #[serde(default = "full_chance")]
    pub prob: f32,
    /// Velocity Range: each time the note plays its velocity is picked at random between
    /// `vel` and `vel + vel_dev` (negative reaches below), so repeats don't all hit the same.
    #[serde(default)]
    pub vel_dev: i8,
    /// The note's own expression (the MPE tab): pitch bend, slide and pressure curves.
    #[serde(default, skip_serializing_if = "Expr::is_empty")]
    pub expr: Expr,
    /// Switched off (Deactivate Note, the 0 key): kept in the clip and drawn grey, but not
    /// played.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

/// A track's Chain Mixer, if it has one (as on the person's running copy of the original: the
/// fold button shows on a track whose instrument is a rack or a drum kit): the instrument's
/// device index and what it shows - a rack's chains, or a kit's pads that hold a sample.
pub fn chain_mixer(t: &Track) -> Option<(usize, Vec<usize>)> {
    let di = t.devices.iter().position(|d| d.is_instrument())?;
    let d = &t.devices[di];
    let list: Vec<usize> = if d.kind == "drum_kit" {
        (0..d.pads.len()).filter(|&i| d.pads[i].is_some()).collect()
    } else if d.is_rack() {
        (0..d.chains.len()).collect()
    } else {
        return None;
    };
    (!list.is_empty()).then_some((di, list))
}

fn def_pad_view() -> u8 {
    36
}

/// The note Ctrl+arrows step to in the note editor (as on the person's running copy of the
/// original): Up/Down (`same_pitch` false) walk every note in time order, a chord from its lowest
/// note up; Left/Right (`same_pitch` true) walk the notes of the same pitch. None at either end.
pub fn step_note(notes: &[Note], from: usize, forward: bool, same_pitch: bool) -> Option<usize> {
    let cur = notes.get(from)?;
    let key = |k: usize| (notes[k].start, notes[k].pitch, k);
    let mut order: Vec<usize> = (0..notes.len()).filter(|&k| !same_pitch || notes[k].pitch == cur.pitch).collect();
    order.sort_by(|&a, &b| key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal));
    let at = order.iter().position(|&k| k == from)?;
    if forward {
        order.get(at + 1).copied()
    } else {
        at.checked_sub(1).map(|i| order[i])
    }
}

/// A kit saved when it had 16 pads from C1 (pad 0 = C1): its pads move to their notes.
pub fn migrate_kit_pads(d: &mut Device) {
    if d.kind != "drum_kit" || d.pads_by_note {
        return;
    }
    let shift = 36usize;
    if !d.pads.is_empty() {
        let mut pads = vec![None; shift];
        pads.append(&mut d.pads);
        pads.resize(crate::fx::KIT_PADS, None);
        d.pads = pads;
    }
    if !d.pad_mix.is_empty() {
        let mut mix = vec![PadMix::default(); shift];
        mix.append(&mut d.pad_mix);
        mix.resize(crate::fx::KIT_PADS, PadMix::default());
        d.pad_mix = mix;
    }
    d.sel_pad = d.sel_pad.saturating_add(shift).min(crate::fx::KIT_PADS - 1);
    d.pad_view = 36;
    d.pads_by_note = true;
}

fn def_pan_l() -> f32 {
    -1.0
}

fn def_pan_r() -> f32 {
    1.0
}

fn full_chance() -> f32 {
    1.0
}

/// How many breakpoints each expression lane of a note can hold.
pub const EXPR_PTS: usize = 8;

/// A note's expression lanes (MPE): breakpoints (position 0..1 through the note, value) for
/// pitch bend (semitones, -12..12), slide (0..1) and pressure (0..1), sorted by position.
/// `n` says how many points each lane uses. Fixed-size so notes stay plain values.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Expr {
    pub n: [u8; 3],
    pub pts: [[[f32; 2]; EXPR_PTS]; 3],
}

/// `v` held between `lo` and `hi`, or `or` when it isn't a number; `changed` when that moved it.
fn held32(v: &mut f32, lo: f32, hi: f32, or: f32, changed: &mut bool) {
    let w = if v.is_finite() { v.clamp(lo, hi) } else { or };
    if w != *v {
        *v = w;
        *changed = true;
    }
}

/// What each expression lane stands at without points: no bend, half slide, no pressure.
pub const EXPR_REST: [f32; 3] = [0.0, 0.5, 0.0];

/// The three expression lanes.
pub const EXPR_LANES: [(&str, f32, f32); 3] = [("Pitch", -12.0, 12.0), ("Slide", 0.0, 1.0), ("Pressure", 0.0, 1.0)];

impl Note {
    /// Cut to `len` beats when it is longer: its expression keeps the part up to there, at its
    /// own speed (the whole curve was squeezed into what was left - #1131).
    pub fn cut_to(&mut self, len: f64) {
        if len < self.len - 1e-9 {
            if !self.expr.is_empty() {
                self.expr = self.expr.split((len / self.len) as f32).0;
            }
            self.len = len;
        }
    }

    /// `len` beats long, its expression at its own speed: cut when that is shorter (`cut_to`),
    /// holding its last value when it is longer (the curve was stretched - #1369).
    pub fn set_len(&mut self, len: f64) {
        self.cut_to(len);
        if len > self.len {
            let k = (self.len / len) as f32;
            self.expr.pts.iter_mut().flatten().for_each(|p| p[0] *= k);
        }
        self.len = len;
    }

    /// Plays on through `x`, a later note of its pitch: as long as both, `x`'s expression heard where
    /// `x` was (#1708). A lane `x` has no points in goes on as this note's.
    pub fn join(&mut self, x: &Note) {
        let (from, until) = (x.start - self.start, x.start + x.len - self.start);
        let (was, len) = (*self, until.max(self.len));
        self.set_len(len);
        for l in 0..EXPR_LANES.len() {
            let Some(first) = x.expr.value(l, 0.0) else { continue };
            // (this note's value `b` beats in: at rest, as far as it has no curve)
            let own = |b: f64| was.expr.value(l, (b / was.len.max(1e-9)) as f32).unwrap_or(EXPR_REST[l]);
            let at = |b: f64| (b / len).clamp(0.0, 1.0) as f32;
            let mine = |keep: &dyn Fn(f64) -> bool| was.expr.lane(l).iter().map(|p| (p[0] as f64 * was.len, p[1])).filter(|p| keep(p.0)).map(|(b, v)| [at(b), v]).collect::<Vec<_>>();
            let mut pts = vec![];
            if from > 1e-9 {
                pts.push([0.0, own(0.0)]);
                pts.extend(mine(&|b| b < from));
                pts.push([at(from), own(from)]);
            }
            pts.push([at(from), first]);
            pts.extend(x.expr.lane(l).iter().map(|p| [at(from + p[0] as f64 * x.len), p[1]]));
            pts.push([at(until), x.expr.value(l, 1.0).unwrap_or(first)]);
            if until < was.len - 1e-9 {
                pts.push([at(until), own(until)]);
                pts.extend(mine(&|b| b > until));
            }
            self.expr.draw(l, pts);
        }
    }

    /// The part of the note from `from` beats into it, `len` beats long, with the part of its
    /// expression heard there (#1369).
    pub fn part(&self, from: f64, len: f64) -> Note {
        let mut n = *self;
        if from > 1e-9 {
            if !self.expr.is_empty() {
                n.expr = self.expr.split((from / self.len) as f32).1;
            }
            n.start += from;
            n.len = (self.len - from).max(1e-6);
        }
        n.set_len(len);
        n
    }
}

impl Expr {
    pub fn is_empty(&self) -> bool {
        self.n == [0, 0, 0]
    }
    /// How many points lane `l` uses: never more than it holds (a Set file can say more).
    fn count(&self, l: usize) -> usize {
        (self.n[l] as usize).min(EXPR_PTS)
    }
    /// The points of lane `l` in use.
    pub fn lane(&self, l: usize) -> &[[f32; 2]] {
        &self.pts[l][..self.count(l)]
    }
    /// Counts a Set file gave beyond what a lane holds are brought back to it (`Song::sanitize`);
    /// whether anything was.
    pub fn tidy(&mut self) -> bool {
        let mut changed = false;
        for (l, &(_, lo, hi)) in EXPR_LANES.iter().enumerate() {
            let n = self.count(l);
            changed |= n != self.n[l] as usize;
            self.n[l] = n as u8;
            // (each point within the note and its lane's range, in order: a file can say anything -
            // a bend of 1e30 semitones went to the instrument as it was, #1388 - and dragging a
            // point between neighbours out of order would panic)
            for p in self.pts[l][..n].iter_mut() {
                held32(&mut p[0], 0.0, 1.0, 0.0, &mut changed);
                held32(&mut p[1], lo, hi, 0.0, &mut changed);
            }
            if !self.pts[l][..n].is_sorted_by(|a, b| a[0] <= b[0]) {
                self.pts[l][..n].sort_by(|a, b| a[0].total_cmp(&b[0]));
                changed = true;
            }
        }
        changed
    }
    /// The expression cut at `f` (0..1 through the note) for a note split there: each half
    /// keeps its own part of every curve, stretched over its own length, with the value at the
    /// cut as its end and start (a rise isn't heard twice).
    pub fn split(&self, f: f32) -> (Expr, Expr) {
        let f = f.clamp(1e-4, 1.0 - 1e-4);
        let (mut a, mut b) = (Expr::default(), Expr::default());
        for l in 0..3 {
            let pts = self.lane(l);
            if pts.is_empty() {
                continue;
            }
            // (on a step - two points at the cut - the left half ends on the value before it and
            // the right one starts on the value after: it slid there from the one before - #1387)
            let on = |p: &&[f32; 2]| (p[0] - f).abs() < 1e-5;
            let at = pts.iter().find(on).map(|p| p[1]).or_else(|| self.value(l, f)).unwrap_or(0.0);
            let next = pts.iter().rfind(on).map_or(at, |p| p[1]);
            // (a lane holds EXPR_PTS points and the cut point takes one: when a half has too
            // many, the ones next to the cut go - each half keeps its far end, the curve's own
            // start and end, and the cut value carries the curve on across the gap)
            let before: Vec<[f32; 2]> = pts.iter().filter(|p| p[0] < f && !on(p)).map(|p| [p[0] / f, p[1]]).collect();
            let after: Vec<[f32; 2]> = pts.iter().filter(|p| p[0] > f && !on(p)).map(|p| [(p[0] - f) / (1.0 - f), p[1]]).collect();
            for p in before.iter().take(EXPR_PTS - 1) {
                a.add(l, p[0], p[1]);
            }
            a.add(l, 1.0, at);
            b.add(l, 0.0, next);
            for p in after.iter().skip(after.len().saturating_sub(EXPR_PTS - 1)) {
                b.add(l, p[0], p[1]);
            }
        }
        (a, b)
    }
    /// Lane `l` drawn through `pts` (in order, 0..1 through the note): all of them that matter, and
    /// where a lane hasn't room for those, the ones the curve changes least without go.
    fn draw(&mut self, l: usize, mut pts: Vec<[f32; 2]>) {
        // (how far the curve would be from point `k` without it)
        let off = |pts: &[[f32; 2]], k: usize| {
            let [t, v] = pts[k];
            let (a, b) = (k.checked_sub(1).map(|j| pts[j]), pts.get(k + 1).copied());
            let without = match (a, b) {
                (Some(a), Some(b)) if b[0] - a[0] < 1e-6 => return 0.0,
                (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]),
                (Some(p), None) | (None, Some(p)) => p[1],
                (None, None) => return f32::MAX,
            };
            (v - without).abs()
        };
        while let Some((k, d)) = (0..pts.len()).map(|k| (k, off(&pts, k))).min_by(|a, b| a.1.total_cmp(&b.1)) {
            if d > 1e-5 && pts.len() <= EXPR_PTS {
                break;
            }
            pts.remove(k);
        }
        self.n[l] = 0;
        for [t, v] in pts {
            self.add(l, t, v);
        }
    }
    /// Lane `l`'s value at `t` (0..1 through the note): straight lines between the points,
    /// flat before the first and after the last. None when the lane has no points.
    pub fn value(&self, l: usize, t: f32) -> Option<f32> {
        let pts = self.lane(l);
        let first = pts.first()?;
        if t <= first[0] {
            return Some(first[1]);
        }
        for w in pts.windows(2) {
            if t <= w[1][0] {
                let span = (w[1][0] - w[0][0]).max(1e-6);
                return Some(w[0][1] + (w[1][1] - w[0][1]) * (t - w[0][0]) / span);
            }
        }
        pts.last().map(|p| p[1])
    }
    /// Adds a point to lane `l` (kept in order; a full lane takes no more). Returns its index.
    pub fn add(&mut self, l: usize, t: f32, v: f32) -> Option<usize> {
        let n = self.count(l);
        if n >= EXPR_PTS {
            return None;
        }
        let at = self.lane(l).iter().position(|p| p[0] > t).unwrap_or(n);
        for k in (at..n).rev() {
            self.pts[l][k + 1] = self.pts[l][k];
        }
        self.pts[l][at] = [t.clamp(0.0, 1.0), v];
        self.n[l] = (n + 1) as u8;
        Some(at)
    }
    pub fn remove(&mut self, l: usize, k: usize) {
        let n = self.count(l);
        if k >= n {
            return;
        }
        for j in k..n - 1 {
            self.pts[l][j] = self.pts[l][j + 1];
        }
        self.n[l] = (n - 1) as u8;
    }
    /// Moves point `k` of lane `l`, keeping it between its neighbours.
    pub fn set(&mut self, l: usize, k: usize, t: f32, v: f32) {
        let n = self.count(l);
        if k >= n {
            return;
        }
        let lo = if k > 0 { self.pts[l][k - 1][0] } else { 0.0 };
        let hi = if k + 1 < n { self.pts[l][k + 1][0] } else { 1.0 };
        // (`max`/`min`, not `clamp`: neighbours out of order can't panic)
        self.pts[l][k] = [t.max(lo).min(hi.max(lo)), v];
    }
}

/// The expression sounding at clip position `pos`: of the notes sounding there that have any,
/// the one that started last. (pitch bend in semitones, slide, pressure; a lane without points
/// gives its resting value: no bend, half slide, no pressure). A switched-off note makes no
/// sound and bends none (#1125).
pub fn expression_at(c: &Clip, pos: f64) -> Option<(f32, f32, f32)> {
    let n = c.notes.iter().filter(|n| !n.off && !n.expr.is_empty() && pos >= n.start && pos < n.start + n.len.max(1e-6)).max_by(|a, b| a.start.total_cmp(&b.start))?;
    let t = ((pos - n.start) / n.len.max(1e-6)) as f32;
    let lane = |l: usize| n.expr.value(l, t).unwrap_or(EXPR_REST[l]);
    Some((lane(0), lane(1), lane(2)))
}

/// Every note of `c` sounding at `pos` that has expression, with its own (place in the clip's
/// notes, pitch, bend in semitones, slide, pressure) - per-note expression for instruments that
/// take it (the place makes the note's id, so it reaches the note through MIDI effects).
/// One after another, no list made: the engine asks every block (#1068). A switched-off note
/// has none (#1125).
pub fn expressions_at(c: &Clip, pos: f64) -> impl Iterator<Item = (usize, u8, f32, f32, f32)> + '_ {
    c.notes
        .iter()
        .enumerate()
        .filter(move |(_, n)| !n.off && !n.expr.is_empty() && pos >= n.start && pos < n.start + n.len.max(1e-6))
        .map(move |(i, n)| {
            let t = ((pos - n.start) / n.len.max(1e-6)) as f32;
            let lane = |l: usize| n.expr.value(l, t).unwrap_or(EXPR_REST[l]);
            (i, n.pitch, lane(0), lane(1), lane(2))
        })
}

/// The scales the Key & Scale chip offers: a name and semitone steps from the root.
pub const SCALES: &[(&str, &[u8])] = &[
    ("Major", &[0, 2, 4, 5, 7, 9, 11]),
    ("Minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("Dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("Phrygian", &[0, 1, 3, 5, 7, 8, 10]),
    ("Lydian", &[0, 2, 4, 6, 7, 9, 11]),
    ("Mixolydian", &[0, 2, 4, 5, 7, 9, 10]),
    ("Harmonic Minor", &[0, 2, 3, 5, 7, 8, 11]),
    ("Minor Blues", &[0, 3, 5, 6, 7, 10]),
    ("Major Pentatonic", &[0, 2, 4, 7, 9]),
    ("Minor Pentatonic", &[0, 3, 5, 7, 10]),
    // more scales (appended, so saved Sets keep their scale index)
    ("Locrian", &[0, 1, 3, 5, 6, 8, 10]),
    ("Whole Tone", &[0, 2, 4, 6, 8, 10]),
    ("Half-whole Dim.", &[0, 1, 3, 4, 6, 7, 9, 10]),
    ("Whole-half Dim.", &[0, 2, 3, 5, 6, 8, 9, 11]),
    ("Harmonic Major", &[0, 2, 4, 5, 7, 8, 11]),
    ("Dorian #4", &[0, 2, 3, 6, 7, 9, 10]),
    ("Phrygian Dominant", &[0, 1, 4, 5, 7, 8, 10]),
    ("Melodic Minor", &[0, 2, 3, 5, 7, 9, 11]),
    ("Lydian Augmented", &[0, 2, 4, 6, 8, 9, 11]),
    ("Lydian Dominant", &[0, 2, 4, 6, 7, 9, 10]),
    ("Super Locrian", &[0, 1, 3, 4, 6, 8, 10]),
    ("8-Tone Spanish", &[0, 1, 3, 4, 5, 6, 8, 10]),
    ("Bhairav", &[0, 1, 4, 5, 7, 8, 11]),
    ("Hungarian Minor", &[0, 2, 3, 6, 7, 8, 11]),
    ("Hirajoshi", &[0, 2, 3, 7, 8]),
    ("In-Sen", &[0, 1, 5, 7, 10]),
    ("Iwato", &[0, 1, 5, 6, 10]),
    ("Kumoi", &[0, 2, 3, 7, 9]),
    ("Pelog Selisir", &[0, 1, 3, 7, 8]),
    ("Pelog Tembung", &[0, 1, 5, 7, 8]),
    ("Chromatic", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
];

/// The scale chooser's order (indices into [`SCALES`]): the common modes first, then the rest.
pub const SCALE_ORDER: [usize; 31] = [0, 1, 2, 5, 4, 3, 10, 11, 12, 13, 7, 9, 8, 6, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30];

/// The 12 note names, C-based.
pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
/// The same with both spellings of the black keys, for the root-note chooser.
pub const NOTE_NAMES_DUAL: [&str; 12] = ["C", "C#/Db", "D", "D#/Eb", "E", "F", "F#/Gb", "G", "G#/Ab", "A", "A#/Bb", "B"];

/// Decoded audio kept in memory, planar f32.
#[derive(Debug)]
pub struct AudioData {
    pub sr: f32,
    /// min/max pairs for drawing, one per `PEAK_STEP` frames (of channel 0+1 mixed).
    pub peaks: Vec<(f32, f32)>,
    /// The channels, held once: what the instruments play and what `ch` reads (they were kept
    /// twice, so a Set's samples took twice the memory).
    pub sample: Arc<soundcraft_dsp::SampleBuffer>,
}

pub const PEAK_STEP: usize = 256;

impl AudioData {
    pub fn new(sr: f32, ch: Vec<Vec<f32>>) -> Self {
        let frames = ch.first().map(|c| c.len()).unwrap_or(0);
        let mut peaks = Vec::with_capacity(frames / PEAK_STEP + 1);
        let mut i = 0;
        while i < frames {
            let end = (i + PEAK_STEP).min(frames);
            let (mut lo, mut hi) = (0f32, 0f32);
            for f in i..end {
                let mut v = 0.0;
                for c in &ch {
                    v += c[f];
                }
                v /= ch.len().max(1) as f32;
                lo = lo.min(v);
                hi = hi.max(v);
            }
            peaks.push((lo, hi));
            i = end;
        }
        let sample = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: sr, channels: ch });
        Self { sr, peaks, sample }
    }
    /// The channels (one or two), as decoded.
    pub fn ch(&self) -> &Vec<Vec<f32>> {
        &self.sample.channels
    }
    pub fn frames(&self) -> usize {
        self.ch().first().map(|c| c.len()).unwrap_or(0)
    }
    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / self.sr.max(1.0) as f64
    }
}

/// The audio file types AbleCraft opens (file dialogs, the browser, drops).
pub const AUDIO_EXTS: &[&str] = &["wav", "wave", "mp3", "flac", "ogg", "oga", "opus", "aiff", "aif", "m4a", "mp4", "alac", "aac"];

/// Whether a (lower-case) file extension is an audio file AbleCraft opens.
pub fn is_audio_ext(ext: &str) -> bool {
    AUDIO_EXTS.contains(&ext)
}

/// Loads an audio file into memory through craft-libs' `craft-audio` and its own pure-Rust
/// decoders: WAV and AIFF (any bit depth), MP3, AAC and ALAC (M4A/MP4), Opus, FLAC and Ogg
/// Vorbis. Mono and stereo are kept; a file with more channels keeps its first two (front left
/// and right), as before.
pub fn load_audio(path: &str) -> Result<Arc<AudioData>, String> {
    // (a file already decoded and still in use - by another clip, sampler zone or SoundFont
    // region - is handed out again, not decoded again: a loop used by 60 clips was 60 copies)
    let stamp = std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()));
    if let Some(st) = stamp
        && let Some(d) = DECODED.lock().ok().and_then(|m| m.get(path).filter(|(s, _)| *s == st).and_then(|(_, w)| w.upgrade())) {
            return Ok(d);
        }
    let d = decode_file(path)?;
    if let (Some(st), Ok(mut m)) = (stamp, DECODED.lock()) {
        // (entries whose audio is gone are dropped as new ones come)
        m.retain(|_, (_, w)| w.strong_count() > 0);
        m.insert(path.to_string(), (st, Arc::downgrade(&d)));
    }
    Ok(d)
}

/// The decoded files still in use, by path, with the size and time they had when decoded.
type DecodedFiles = std::collections::HashMap<String, ((u64, Option<std::time::SystemTime>), std::sync::Weak<AudioData>)>;
static DECODED: std::sync::LazyLock<std::sync::Mutex<DecodedFiles>> = std::sync::LazyLock::new(Default::default);

fn decode_file(path: &str) -> Result<Arc<AudioData>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let ext = std::path::Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (sr, mut ch) = decode_audio(&bytes, &ext).map_err(|e| format!("{path}: {e}"))?;
    ch.truncate(2);
    // (a sample that isn't a number - a damaged or float file - is silence: one NaN would stay in
    // a reverb's response, a granular voice, for good)
    for c in ch.iter_mut() {
        for v in c.iter_mut().filter(|v| !v.is_finite()) {
            *v = 0.0;
        }
    }
    if ch.first().is_none_or(|c| c.is_empty()) {
        return Err(format!("{path}: no audio decoded"));
    }
    if ch.len() == 2 && ch[1].len() != ch[0].len() {
        ch.pop();
    }
    // (the file's own rate, however low - one below 8 kHz was raised to it and played too high
    // and too fast - #479, #121; only 0 is made 1)
    Ok(Arc::new(AudioData::new(sr.max(1) as f32, ch)))
}

/// Decodes a whole audio file: its sample rate and one `Vec` per channel (full scale ±1).
/// `craft_audio::decode` reads the formats with a native codec in its general reader; FLAC and
/// Ogg Vorbis, which that reader hands to symphonia in craft-audio's full build, go to
/// craft-audio's own FLAC and Vorbis decoders instead (no symphonia in AbleCraft).
fn decode_audio(bytes: &[u8], ext: &str) -> Result<(u32, Vec<Vec<f32>>), String> {
    use craft_audio::Container;
    let hint = (!ext.is_empty()).then_some(ext);
    match craft_audio::detect_container(bytes, hint) {
        Some(Container::Flac) => {
            let d = craft_audio::flac::decode(bytes).map_err(|e| format!("FLAC: {e}"))?;
            let scale = 1.0 / (1u64 << (d.info.bits_per_sample.clamp(1, 32) - 1)) as f32;
            let ch = d.channels.iter().map(|c| c.iter().map(|&v| v as f32 * scale).collect()).collect();
            Ok((d.info.sample_rate, ch))
        }
        Some(Container::Ogg) if !bytes.windows(8).take(512).any(|w| w == b"OpusHead") => {
            let d = craft_audio::vorbis::decoder::decode_ogg(bytes).map_err(|e| format!("Ogg Vorbis: {e}"))?;
            Ok((d.sample_rate, d.channels))
        }
        _ => {
            let (info, buf) = craft_audio::decode(bytes, hint).map_err(|e| e.to_string())?;
            Ok((info.sample_rate.max(buf.sample_rate), buf.channels))
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct AudioRef {
    pub path: String,
    #[serde(skip)]
    pub data: Option<Arc<AudioData>>,
}

/// The same file, with the same audio in memory (its samples aren't looked through).
impl PartialEq for AudioRef {
    fn eq(&self, o: &Self) -> bool {
        self.path == o.path && self.data.as_ref().map(Arc::as_ptr) == o.data.as_ref().map(Arc::as_ptr)
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum LaunchMode {
    #[default]
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum FollowAction {
    #[default]
    None,
    Next,
    Previous,
    First,
    Last,
    Any,
    Other,
    Stop,
    /// Start the same clip again from its beginning.
    PlayAgain,
    /// Launch the clip in this scene row (counted from 0; shown as "Jump to N" from 1): Create
    /// Follow Action Chain's way back to where the chain starts (#619). Kept on its clip when
    /// scenes are added or deleted (`Song::remap_scene_rows`).
    Jump(usize),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Clip {
    /// Clip envelopes (the clip view's Envelopes tab): drawn on the clip's own timeline (beats
    /// from its start) and looping with it. Volume scales the track's volume (1 = 100%); pan,
    /// sends and device controls follow the line while the clip plays.
    #[serde(default)]
    pub envelopes: Vec<AutoLane>,
    /// The Groove Pool groove this clip plays with (an index into `Song::groove_pool`); the
    /// notes themselves stay as written until Commit.
    #[serde(default)]
    pub groove: Option<usize>,
    pub name: String,
    /// Edit Info Text: a note shown in the Info View when the pointer is over the clip.
    #[serde(default)]
    pub info: String,
    /// The clip's own time signature (the clip panel's Signature); None = the Set's.
    #[serde(default)]
    pub sig: Option<(u32, u32)>,
    pub color: [u8; 3],
    /// Loop length in beats (quarter notes).
    pub length: f64,
    pub looping: bool,
    /// Where the loop starts (beats from the clip's start); the loop ends at `length`. The clip
    /// plays from its start to the loop end once, then repeats from here.
    #[serde(default)]
    pub loop_start: f64,
    /// Where playing starts (beats from the clip's beginning): the clip begins here, then
    /// loops from the loop start (or, not looping, runs to its end).
    #[serde(default)]
    pub start_marker: f64,
    /// Where a clip that doesn't loop stops playing (beats from its beginning); 0 means at the
    /// loop end. A looping clip ignores it.
    #[serde(default)]
    pub end_marker: f64,
    /// The clip panel's Transform / Generate choices and settings last used on this clip
    /// (keyed by tool), so each clip comes back with its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<(String, Vec<i32>)>,
    /// Warp (audio clips): the clip follows the Set's tempo. `warp_bpm` is the tempo the audio
    /// was played at; `warp_mode` how it is stretched (see WARP_MODES). Off, the audio plays at
    /// its own speed whatever the tempo.
    #[serde(default)]
    pub warp: bool,
    #[serde(default)]
    pub warp_bpm: f64,
    #[serde(default)]
    pub warp_mode: u8,
    /// Warp markers: [beat in the clip, seconds into the audio], sorted by beat. Each pins a
    /// moment of the audio to a beat; between them the audio is stretched to fit (from the
    /// clip's start, which is pinned to the audio's start, unless a marker sits at beat 0).
    /// After the last one the audio runs at `warp_bpm`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warp_markers: Vec<[f64; 2]>,
    /// An audio clip's pitch: semitones and cents. Warped (other than Repitch) it keeps its
    /// timing; unwarped it plays faster or slower, like tape.
    #[serde(default)]
    pub transpose: f32,
    #[serde(default)]
    pub detune: f32,
    /// While playing: the pool groove an audio clip follows, as (grid, how far each grid step
    /// moves), set by `grooved` (not saved).
    #[serde(skip)]
    pub audio_groove: Option<(f64, Vec<f64>)>,
    #[serde(default)]
    pub launch_mode: LaunchMode,
    #[serde(default)]
    pub launch_quant: Option<f64>,
    #[serde(default)]
    pub legato: bool,
    #[serde(default)]
    pub follow_action: FollowAction,
    #[serde(default = "default_follow_after")]
    pub follow_after: u8,
    #[serde(default)]
    pub launch_velocity: i16,
    pub notes: Vec<Note>,
    #[serde(default)]
    pub audio: Option<AudioRef>,
    #[serde(default)]
    pub gain_db: f32,
    /// A deactivated clip stays in its slot, drawn grey, and makes no sound.
    #[serde(default = "yes")]
    pub active: bool,
    /// Which clip this is while AbleCraft runs (not saved): a new clip gets a new one, an
    /// edited, moved or copied clip keeps it. Tells a clip that was replaced in the same place
    /// from the one that was there (an assistant's change and the person's selection).
    #[serde(skip, default = "new_clip_id")]
    pub id: u64,
}

static NEXT_CLIP_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// A fresh clip id (`Clip::id`), never given out twice in a run; ids only grow.
pub fn new_clip_id() -> u64 {
    NEXT_CLIP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn default_follow_after() -> u8 {
    1
}
/// `true`: the serde default of the settings and Set fields that start on.
pub(crate) fn yes() -> bool {
    true
}

impl Clip {
    /// The settings this clip remembers for a tool (see `tools`).
    pub fn tool_get(&self, key: &str) -> Option<&[i32]> {
        self.tools.iter().find(|t| t.0 == key).map(|t| t.1.as_slice())
    }
    /// Remembers a tool's settings on this clip; true when they changed.
    pub fn tool_set(&mut self, key: &str, v: Vec<i32>) -> bool {
        match self.tools.iter_mut().find(|t| t.0 == key) {
            Some(t) if t.1 == v => false,
            Some(t) => {
                t.1 = v;
                true
            }
            None => {
                self.tools.push((key.to_string(), v));
                true
            }
        }
    }
    pub fn midi(name: &str, color: [u8; 3], length: f64) -> Self {
        Self {
            sig: None,
            info: String::new(),
            name: name.into(), color, length, looping: true,
            launch_mode: LaunchMode::Trigger, launch_quant: None, legato: false,
            follow_action: FollowAction::None, follow_after: 1, launch_velocity: 0, groove: None, envelopes: vec![], loop_start: 0.0, start_marker: 0.0, end_marker: 0.0, tools: vec![], warp: false, warp_bpm: 0.0, warp_mode: 0, warp_markers: vec![], transpose: 0.0, detune: 0.0, audio_groove: None,
            notes: vec![], audio: None, gain_db: 0.0, active: true, id: new_clip_id(),
        }
    }
    pub fn is_audio(&self) -> bool {
        self.audio.is_some()
    }
}

/// A clip placed on the arrangement timeline. `len` may exceed the clip's loop length
/// (the clip then repeats) or be shorter (it is cut).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ArrClip {
    pub start: f64,
    pub len: f64,
    pub clip: Clip,
    /// Where in the clip (beats) playback begins: set when a clip is split.
    #[serde(default)]
    pub offset: f64,
    /// Audio clips: fade-in and fade-out lengths in beats (0 = none), dragged from the clip's
    /// top corners or made with Create Fades.
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    /// The level (0..1) the fade-in starts from and the fade-out ends at: 0 for a fade the
    /// person made; more for a piece cut out of a fade (`ArrClip::split`), which carries on
    /// from where the whole clip's fade had got to, so the cut makes no jump.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_in_from: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_out_to: f64,
    /// A piece cut off a clip (`ArrClip::split`): the notes that sounded across the cut go on from its
    /// start. One made shorter by its edge leaves them out, as ever.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chase: bool,
    /// With `chase`: where in the clip (as `offset`) the clip it was cut from began to play. A note that
    /// began before that wasn't heard there, and isn't in the piece (#1737).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub chase_from: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Clip {
    /// Its Jump follow action to the row `f` gives for its own, or none when that row is gone.
    pub fn follow_row(&mut self, f: &impl Fn(usize) -> Option<usize>) {
        if let FollowAction::Jump(k) = self.follow_action {
            self.follow_action = f(k).map_or(FollowAction::None, FollowAction::Jump);
        }
    }

    /// Its Send envelopes by the numbers the returns `now` have, of those of `was`; a gone return's go.
    pub fn follow_returns(&mut self, was: &[u64], now: &[u64]) {
        self.envelopes.retain_mut(|l| follow_return(&mut l.target, was, now));
    }
}

/// A Send lane's return by its number in `now`, from the one it had in `was`; false when it is gone.
fn follow_return(target: &mut AutoTarget, was: &[u64], now: &[u64]) -> bool {
    let AutoTarget::Send(i) = target else { return true };
    let at = was.get(*i).and_then(|u| now.iter().position(|r| r == u));
    *i = at.unwrap_or(*i);
    at.is_some()
}

impl ArrClip {
    /// `clip` placed at `start` for `len` beats, from its beginning, with no fades.
    pub fn new(start: f64, len: f64, clip: Clip) -> Self {
        Self { start, len, clip, offset: 0.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 }
    }

    /// The clip as a Session slot plays what is placed here: from where this piece begins in it to
    /// where the piece ends, a looping clip round that stretch (#1373: the whole clip it was cut
    /// from played). A piece longer than one pass keeps the clip's loop; its fades stay behind,
    /// which a slot has none of.
    pub fn into_session_clip(self) -> Clip {
        // (the notes held across the cut it begins with: notes of its own from there - #1607)
        let held = self.held_notes();
        let mut c = self.clip;
        let (from, end) = (clip_pos(&c, self.offset), clip_end(&c));
        let to = from + self.len;
        if self.offset.abs() < 1e-9 && to > end - 1e-9 {
            return c;
        }
        c.start_marker = from;
        // (an unlinked envelope runs on the time since the launch: from where it was at the cut - #1803)
        c.envelopes.iter_mut().for_each(|l| l.begin_at(self.offset));
        if to < end + 1e-9 || !c.looping {
            for n in &held {
                c.notes.retain(|o| (o.pitch, o.start) != (n.0.pitch, n.0.start));
                c.notes.push(n.1);
            }
        }
        if to < end + 1e-9 {
            if c.looping {
                (c.loop_start, c.length) = (from, to);
            } else {
                c.end_marker = to;
            }
        }
        c
    }

    /// The notes that sound across the cut this piece begins with (`chase`): each as it is in the clip,
    /// and what is left of it there, at its place in the clip. (Which pass of its loop that is in makes
    /// no difference: no note sounds past the loop's end.)
    pub fn held_notes(&self) -> Vec<(Note, Note)> {
        let c = &self.clip;
        let (at, end) = (clip_pos(c, self.offset), if c.looping { c.length.max(0.0625) } else { clip_end(c) });
        if !self.chase || at >= end {
            return vec![];
        }
        // (a pass of the loop begins at the loop's start, the first at the Start marker: what lies
        // before that isn't playing)
        let first = self.offset < end - clip_start(c);
        let from = if c.looping && !first { c.loop_start.clamp(0.0, end - 0.0625) } else { clip_start(c) };
        let heard = self.chase_from - self.offset + at;
        let sounds = |n: &&Note| n.start >= from - 1e-9 && n.start >= heard - 1e-9 && n.start < at - 1e-9 && n.start + n.len.min(end - n.start) > at + 1e-9;
        c.notes.iter().filter(sounds).map(|n| (*n, n.part(at - n.start, n.start + n.len.min(end - n.start) - at))).collect()
    }

    /// It begins `by` beats further into its clip, as a piece of what was heard: the notes sounding
    /// there go on.
    pub(crate) fn cut_off(&mut self, by: f64) {
        if !std::mem::replace(&mut self.chase, true) {
            self.chase_from = self.offset;
        }
        self.offset += by;
    }

    /// Cuts the clip at `at` (inside it) into two pieces that play exactly as the whole did. A
    /// fade that ends before the cut stays with its piece; one the cut runs through carries on
    /// in the other piece from the level it had reached there (no dip, no jump).
    pub fn split(self, at: f64) -> (ArrClip, ArrClip) {
        let (s, e) = (self.start, self.start + self.len);
        let mut left = self.clone();
        left.len = at - s;
        let mut right = self;
        // (two clips now: the right piece is a new one)
        right.clip.id = new_clip_id();
        right.cut_off(at - s);
        right.start = at;
        right.len = e - at;
        // the fade-in: the left piece keeps it (its ramp may run past the cut); the right one
        // goes on with what is left of it
        let into = at - s;
        if left.fade_in > into + 1e-9 {
            right.fade_in = left.fade_in - into;
            right.fade_in_from = left.fade_in_from + (1.0 - left.fade_in_from) * into / left.fade_in;
        } else {
            right.fade_in = 0.0;
            right.fade_in_from = 0.0;
        }
        // the fade-out, the other way round
        let before = e - at;
        if right.fade_out > before + 1e-9 {
            left.fade_out = right.fade_out - before;
            left.fade_out_to = right.fade_out_to + (1.0 - right.fade_out_to) * before / right.fade_out;
        } else {
            left.fade_out = 0.0;
            left.fade_out_to = 0.0;
        }
        (left, right)
    }

    /// The fades as the engine plays them: (fade-in, fade-out) in beats, and the levels they
    /// start from and end at.
    pub fn fades(&self) -> ((f64, f64), (f64, f64)) {
        ((self.fade_in, self.fade_out), (self.fade_in_from, self.fade_out_to))
    }
}

/// A time signature change in the arrangement, from `beat` (a bar line) onwards.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SigChange {
    pub beat: f64,
    pub num: u32,
    pub den: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Locator {
    pub beat: f64,
    pub name: String,
}

// ---------------------------------------------------------------- automation

/// One drawn point of an automation envelope.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct AutoPoint {
    pub beat: f64,
    /// Normalized 0..1 (0 = the control's lowest position, 1 = its highest).
    pub value: f32,
    /// How the line to the next point bends (-1..1, 0 straight): above 0 it starts slowly and
    /// speeds up, below 0 it starts quickly and eases in. Bent by Alt-dragging the line.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub curve: f32,
}

fn is_zero_f32(x: &f32) -> bool {
    *x == 0.0
}

/// Where a bent segment is at `t` (0..1 along it) for its `curve` (-1..1, 0 straight).
pub fn curved(t: f64, curve: f32) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let c = curve.clamp(-1.0, 1.0) as f64;
    if c.abs() < 1e-4 {
        t
    } else if c > 0.0 {
        t.powf(1.0 + 4.0 * c)
    } else {
        1.0 - (1.0 - t).powf(1.0 - 4.0 * c)
    }
}

/// The mean of `curved` from `a` to `b` (0..1 along the segment).
pub fn curved_mean(a: f64, b: f64, curve: f32) -> f64 {
    let c = curve.clamp(-1.0, 1.0) as f64;
    if c.abs() < 1e-4 || b - a < 1e-9 {
        return (curved(a, curve) + curved(b, curve)) * 0.5;
    }
    // (what `curved` adds up to from 0)
    let p = 1.0 + 4.0 * c.abs();
    let sum = |t: f64| t.powf(p + 1.0) / (p + 1.0);
    if c > 0.0 { (sum(b) - sum(a)) / (b - a) } else { 1.0 - (sum(1.0 - a) - sum(1.0 - b)) / (b - a) }
}

/// A track volume (dB) as an envelope's value.
pub fn volume_norm(db: f32) -> f32 {
    ((db + 70.0) / 76.0).clamp(0.0, 1.0)
}

/// A track's pan as an envelope's value.
pub fn pan_norm(pan: f32) -> f32 {
    ((pan + 1.0) * 0.5).clamp(0.0, 1.0)
}

/// What an envelope draws on.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum AutoTarget {
    Volume,
    Pan,
    /// Send to return `i`, linear 0..1.
    Send(usize),
    /// A device parameter, addressed by device uid and parameter index.
    Device { dev: u64, param: u8 },
    /// An audio clip's transposition (clip envelopes only): -48..+48 semitones.
    Transpose,
    /// An audio clip's sample offset (clip envelopes only): jumps the audio by -8..+8
    /// sixteenths.
    SampleOffset,
    /// The song's tempo (the Main track's lane): 20..999 BPM, as a Set's own (`tempo_to_norm`).
    Tempo,
}

/// The Set's tempo as the interface has it now (for a new tempo lane's starting value).
static UI_TEMPO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0x405E_0000_0000_0000);

pub fn set_ui_tempo(bpm: f64) {
    UI_TEMPO.store(bpm.to_bits(), std::sync::atomic::Ordering::Relaxed);
}
fn ui_tempo() -> f64 {
    f64::from_bits(UI_TEMPO.load(std::sync::atomic::Ordering::Relaxed))
}

/// A tempo as a tempo lane's value (0..1): the slowest a Set may be (20 BPM) at the bottom, the
/// fastest (999) at the top, each octave of speed the same height. A lane went from 60 to 240
/// only, so a Set outside that changed speed as soon as it got one (#1136).
pub fn tempo_to_norm(bpm: f64) -> f32 {
    let (lo, hi) = (TEMPO.start(), TEMPO.end());
    ((bpm.max(1.0) / lo).ln() / (hi / lo).ln()).clamp(0.0, 1.0) as f32
}
/// The tempo a tempo lane's value stands for, to a thousandth of a BPM (what an f32 holds: a
/// point at 120 plays at 120, not 119.99998).
pub fn norm_to_tempo(v: f32) -> f64 {
    let (lo, hi) = (TEMPO.start(), TEMPO.end());
    (lo * (hi / lo).powf(v.clamp(0.0, 1.0) as f64) * 1000.0).round() / 1000.0
}

/// The Main track's tempo lane through `points` (beat, BPM, curve), for tests.
#[cfg(test)]
pub fn tempo_lane(points: &[(f64, f64, f32)]) -> AutoLane {
    AutoLane { target: AutoTarget::Tempo, points: points.iter().map(|&(beat, bpm, curve)| AutoPoint { beat, value: tempo_to_norm(bpm), curve }).collect(), unlinked: 0.0 }
}

/// The tempo lane's range now; a Set saved before `Song::tempo_lane` says 0 (60 to 240 BPM).
const TEMPO_LANE: u8 = 1;

/// `Track::freeze_rules` of a track frozen now.
pub const FREEZE_RULES: u8 = 2;

/// Seconds from beat `a` to beat `b`, at the tempo the tempo lane sets along the way (or the
/// Set's tempo without one): a render's length follows the lane as its playing does - sized by
/// the Set's tempo alone, an export of a song slowing down was cut short (#208).
pub fn secs_between(song: &Song, a: f64, b: f64) -> f64 {
    if b <= a {
        return 0.0;
    }
    if tempo_at(song, a).is_none() {
        return (b - a) * 60.0 / song.tempo.max(1.0);
    }
    let step: f64 = 1.0 / 16.0;
    let (mut t, mut secs) = (a, 0.0);
    while t < b {
        let d = step.min(b - t);
        let bpm = tempo_at(song, t + d * 0.5).unwrap_or(song.tempo).max(1.0);
        secs += d * 60.0 / bpm;
        t += d;
    }
    secs
}

#[cfg(test)]
thread_local! {
    /// For tests: how often the tempo lane was looked up on this thread (`tempo_at`).
    pub(crate) static TEMPO_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// And how many points `AutoLane::value_at` looked at to find its place.
    pub(crate) static LANE_POINTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The beat reached `secs` seconds after beat `a`: `secs_between` the other way round.
pub fn beat_after(song: &Song, a: f64, secs: f64) -> f64 {
    if tempo_at(song, a).is_none() {
        return a + secs * song.tempo.max(1.0) / 60.0;
    }
    let step: f64 = 1.0 / 16.0;
    let (mut t, mut left) = (a, secs);
    while left > 0.0 {
        let bpm = tempo_at(song, t + step * 0.5).unwrap_or(song.tempo).max(1.0);
        let d = step * 60.0 / bpm;
        if d >= left {
            return t + left * bpm / 60.0;
        }
        left -= d;
        t += step;
    }
    t
}

/// The tempo the song's tempo lane sets at `beat`, when it has one.
pub fn tempo_at(song: &Song, beat: f64) -> Option<f64> {
    #[cfg(test)]
    TEMPO_LOOKUPS.with(|n| n.set(n.get() + 1));
    song.master.auto_lane(AutoTarget::Tempo).filter(|l| !l.points.is_empty()).map(|l| norm_to_tempo(l.value_at(beat)))
}

/// A drawn envelope. Points stay sorted by beat; values are normalized.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AutoLane {
    pub target: AutoTarget,
    pub points: Vec<AutoPoint>,
    /// A clip envelope's own loop length in beats (0 = linked: it follows the clip's
    /// position and loop). Unlinked, it runs from when the clip started and loops on its own.
    #[serde(default)]
    pub unlinked: f64,
}

impl AutoLane {
    /// A clip envelope's value with the clip at `local` beats (its own position) after playing
    /// for `elapsed` beats: linked lanes read `local`, unlinked ones their own loop.
    pub fn value_in_clip(&self, local: f64, elapsed: f64) -> f32 {
        self.value_at(self.beat_in_clip(local, elapsed))
    }

    /// The envelope's own beat there.
    pub fn beat_in_clip(&self, local: f64, elapsed: f64) -> f64 {
        if self.unlinked > 0.0 { elapsed.max(0.0).rem_euclid(self.unlinked) } else { local }
    }

    /// The envelope's value at `beat`: held before the first and after the last
    /// point, straight-lined between neighbours.
    pub fn value_at(&self, beat: f64) -> f32 {
        let Some(first) = self.points.first() else { return 0.0 };
        if beat <= first.beat {
            return first.value;
        }
        let Some(last) = self.points.last() else { return first.value };
        if beat >= last.beat {
            return last.value;
        }
        // (the first point there or later, halved down to: a long tempo lane, looked at for each piece of
        // a clip's sound begun in the middle, was gone through from its start every time - #1877)
        let k = self.points.partition_point(|p| {
            #[cfg(test)]
            LANE_POINTS.with(|n| n.set(n.get() + 1));
            p.beat < beat
        });
        let (Some(a), Some(b)) = (k.checked_sub(1).and_then(|k| self.points.get(k)), self.points.get(k)) else { return last.value };
        let span = (b.beat - a.beat).max(1e-9);
        a.value + (b.value - a.value) * curved((beat - a.beat) / span, a.curve) as f32
    }

    /// The value just after `beat`: where points sit on it (a step), the last one's - `value_at`
    /// gives the one before the step (#719).
    pub fn value_after(&self, beat: f64) -> f32 {
        self.points.iter().rev().find(|p| (p.beat - beat).abs() < 1e-9).map_or_else(|| self.value_at(beat), |p| p.value)
    }

    /// An unlinked envelope begun `by` beats into its own loop, as loud and as bent as it was from there.
    fn begin_at(&mut self, by: f64) {
        let len = self.unlinked;
        let by = if len > 0.0 { by.rem_euclid(len) } else { 0.0 };
        if by < 1e-9 || len - by < 1e-9 || self.points.is_empty() {
            return;
        }
        // (the stretch `a` to `b` of its loop, `shift` beats later)
        let part = |a: f64, b: f64, shift: f64| {
            let mut v = vec![AutoPoint { beat: a, value: self.value_after(a), curve: 0.0 }];
            v.extend(self.points.iter().filter(|p| p.beat > a + 1e-9 && p.beat < b - 1e-9).cloned());
            v.push(AutoPoint { beat: b, value: self.value_at(b), curve: 0.0 });
            for k in 0..v.len() - 1 {
                v[k].curve = self.piece_curve(v[k].beat, v[k + 1].beat);
            }
            v.iter_mut().for_each(|p| p.beat += shift);
            v
        };
        self.points = [part(by, len, -by), part(0.0, by, len - by)].concat();
    }

    /// The bend of the lane between `from` and `to` (within one segment) as a curve of its own,
    /// for a segment an edit cuts: the piece keeps the segment's shape (exactly for a whole
    /// segment, and for the piece where a bend starts; elsewhere the closest bend, matched at its
    /// middle) instead of being bent again by the whole segment's curve (#665).
    pub fn piece_curve(&self, from: f64, to: f64) -> f32 {
        if to - from < 1e-9 {
            return 0.0;
        }
        let mid = 0.5 * (from + to);
        let Some(w) = self.points.windows(2).find(|w| w[0].beat <= mid && mid < w[1].beat) else { return 0.0 };
        let (p, q) = (w[0], w[1]);
        let span = q.beat - p.beat;
        if span < 1e-9 || p.curve.abs() < 1e-4 {
            return 0.0;
        }
        let (u0, u1) = (((from - p.beat) / span).clamp(0.0, 1.0), ((to - p.beat) / span).clamp(0.0, 1.0));
        if u0 < 1e-9 && u1 > 1.0 - 1e-9 {
            return p.curve;
        }
        let (y0, y1) = (curved(u0, p.curve), curved(u1, p.curve));
        if (y1 - y0).abs() < 1e-12 {
            return 0.0;
        }
        let m = ((curved(0.5 * (u0 + u1), p.curve) - y0) / (y1 - y0)).clamp(1e-6, 1.0 - 1e-6);
        // (the inverse of `curved` at the middle: 0.5^(1+4c) = m, or 1 - 0.5^(1-4c) = m)
        let half = 0.5f64.ln();
        let c = if m <= 0.5 { (m.ln() / half - 1.0) / 4.0 } else { (1.0 - (1.0 - m).ln() / half) / 4.0 };
        c.clamp(-1.0, 1.0) as f32
    }

    /// Bends for a point list cut from this lane, `orig[k]` the beat of this lane point `k`
    /// stands for: each point's curve becomes the bend of this lane between the beats it and the
    /// next stand for (`piece_curve`: a whole segment keeps its own curve, a cut one the bend of
    /// what was cut, a seam that runs backwards none) - one rule for every edit that cuts a lane
    /// up and puts the pieces together again (#665, #981).
    pub fn rebend(&self, pts: &mut [AutoPoint], orig: &[f64]) {
        for k in 0..pts.len().saturating_sub(1) {
            pts[k].curve = self.piece_curve(orig[k], orig[k + 1]);
        }
    }
}

/// `find_device_deep`, to change it (inside racks and kit returns, at any depth).
pub fn find_device_deep_mut(devs: &mut [Device], uid: u64) -> Option<&mut Device> {
    for d in devs {
        if d.uid == uid {
            return Some(d);
        }
        for c in d.chains.iter_mut().chain(d.kit_returns.iter_mut()) {
            if let Some(x) = find_device_deep_mut(&mut c.devices, uid) {
                return Some(x);
            }
        }
    }
    None
}

/// A device by id among `devs` and, inside racks and drum kits, their chains' and kit returns'
/// devices (at any depth).
pub fn find_device_deep(devs: &[Device], uid: u64) -> Option<&Device> {
    for d in devs {
        if d.uid == uid {
            return Some(d);
        }
        for c in d.chains.iter().chain(d.kit_returns.iter()) {
            if let Some(x) = find_device_deep(&c.devices, uid) {
                return Some(x);
            }
        }
    }
    None
}

impl Track {
    /// Whether the track can be armed: an audio or MIDI track, not a group nor frozen - they
    /// record nothing, and show no Arm button (#616, #1081).
    pub fn can_arm(&self) -> bool {
        matches!(self.kind, TrackKind::Midi | TrackKind::Audio) && !self.is_group && self.frozen.is_none()
    }

    /// Whether the track holds clips to play or render: on the timeline or in a slot.
    pub fn has_clips(&self) -> bool {
        !self.arrangement.is_empty() || self.slots.iter().any(Option::is_some)
    }

    /// An empty MIDI track: no devices and no clips (a sample dropped on one makes it an audio
    /// track).
    pub fn is_empty_midi(&self) -> bool {
        self.kind == TrackKind::Midi && self.devices.is_empty() && !self.has_clips()
    }

    /// A device on this track by id, inside racks too.
    pub fn device_deep(&self, uid: u64) -> Option<&Device> {
        find_device_deep(&self.devices, uid)
    }

    /// The track as Unfreeze would bring it back: itself, when it isn't frozen.
    pub fn original(&self) -> &Track {
        self.frozen.as_deref().unwrap_or(self)
    }

    /// Whether this is a MIDI track (frozen or not: a frozen MIDI track plays its render as an
    /// audio track, but its clips are MIDI clips) that isn't a group - the kind of track Insert
    /// MIDI Clip goes to; whether it may take one now is `App::no_clips_here`'s (#852).
    pub fn takes_midi_clips(&self) -> bool {
        self.original().kind == TrackKind::Midi && !self.is_group
    }

    /// The lane drawing on `target`, if this track has one.
    pub fn auto_lane(&self, target: AutoTarget) -> Option<&AutoLane> {
        self.auto.iter().find(|l| l.target == target)
    }
    pub fn auto_lane_mut(&mut self, target: AutoTarget) -> Option<&mut AutoLane> {
        self.auto.iter_mut().find(|l| l.target == target)
    }

    /// `lane` in place of the one drawing on its target, or as a new one.
    pub fn set_auto_lane(&mut self, lane: AutoLane) {
        match self.auto_lane_mut(lane.target) {
            Some(l) => *l = lane,
            None => self.auto.push(lane),
        }
    }

    /// The lane for `target`, creating it flat at the control's current value
    /// if it doesn't exist yet.
    pub fn ensure_auto(&mut self, target: AutoTarget, end_beat: f64) -> &mut AutoLane {
        if self.auto_lane(target).is_none() {
            let v = target.current_norm(self).unwrap_or(0.5);
            let end = end_beat.max(16.0);
            self.auto.push(AutoLane {
                target,
                points: vec![AutoPoint { beat: 0.0, value: v, curve: 0.0 }, AutoPoint { beat: end, value: v, curve: 0.0 }],
                unlinked: 0.0,
            });
        }
        self.auto_lane_mut(target).unwrap()
    }
}

impl AutoTarget {
    /// The name shown in the lane's chooser.
    pub fn name(&self, t: &Track) -> String {
        match self {
            AutoTarget::Volume => "Volume".into(),
            AutoTarget::Pan => "Pan".into(),
            AutoTarget::Send(i) => format!("Send {}", return_letter(*i)),
            AutoTarget::Device { dev, param } => t
                .device_deep(*dev)
                .and_then(|d| d.info().and_then(|i| i.params.get(*param as usize)).map(|pi| format!("{}: {}", d.display_name(), pi.name)))
                .unwrap_or_else(|| "Device".into()),
            AutoTarget::Transpose => "Transposition".into(),
            AutoTarget::SampleOffset => "Sample Offset".into(),
            AutoTarget::Tempo => "Song Tempo".into(),
        }
    }

    /// Whether it goes when its track is frozen: it moves a device, which is in the render then, not
    /// the mixer or one of the Surround Panners `panners` (`Track::panner_ids`).
    pub fn leaves_with_freeze(&self, panners: &[u64]) -> bool {
        matches!(self, AutoTarget::Device { dev, .. } if !panners.contains(dev))
    }

    /// The control's current static value, normalized to 0..1.
    pub fn current_norm(&self, t: &Track) -> Option<f32> {
        match self {
            AutoTarget::Volume => Some(volume_norm(t.volume_db)),
            AutoTarget::Pan => Some(pan_norm(t.pan)),
            AutoTarget::Send(i) => t.sends.get(*i).copied(),
            AutoTarget::Device { dev, param } => {
                let d = t.device_deep(*dev)?;
                let pi = d.info()?.params.get(*param as usize)?;
                d.params.get(*param as usize).map(|v| pi.to_normalized(*v))
            }
            AutoTarget::Transpose | AutoTarget::SampleOffset => Some(0.5),
            AutoTarget::Tempo => Some(tempo_to_norm(ui_tempo())),
        }
    }

    /// What a normalized envelope value means for the real control.
    pub fn denorm(&self, t: &Track, v: f32) -> Option<f32> {
        match self {
            AutoTarget::Volume => Some(v * 76.0 - 70.0),
            AutoTarget::Pan => Some(v * 2.0 - 1.0),
            AutoTarget::Send(_) => Some(v),
            AutoTarget::Device { dev, param } => {
                let d = t.device_deep(*dev)?;
                let pi = d.info()?.params.get(*param as usize)?;
                Some(pi.from_normalized(v))
            }
            AutoTarget::Transpose => Some(v * 96.0 - 48.0),
            AutoTarget::SampleOffset => Some(((v - 0.5) * 16.0).round()),
            AutoTarget::Tempo => Some(norm_to_tempo(v) as f32),
        }
    }

    /// The value with its unit, for readouts.
    pub fn format(&self, t: &Track, v: f32) -> String {
        match self {
            AutoTarget::Volume => crate::widgets::fmt_db(v),
            AutoTarget::Pan => crate::widgets::fmt_pan(v),
            AutoTarget::Send(_) => format!("{}%", (v * 100.0).round() as i32),
            AutoTarget::Device { dev, param } => t
                .device_deep(*dev)
                .and_then(|d| d.info().and_then(|i| i.params.get(*param as usize)).map(|pi| pi.format(v)))
                .unwrap_or_default(),
            AutoTarget::Transpose => format!("{:+.1} st", v),
            AutoTarget::SampleOffset => format!("{:+} 16ths", v.round() as i32),
            AutoTarget::Tempo => format!("{v:.2} BPM"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Device {
    pub uid: u64,
    pub kind: String,
    /// Edit Info Text: a note shown in the Info View when the pointer is over the device's title.
    #[serde(default)]
    pub info: String,
    pub on: bool,
    pub params: Vec<f32>,
    #[serde(default)]
    pub preset: String,
    #[serde(default)]
    pub sample: Option<AudioRef>,
    #[serde(default)]
    pub folded: bool,
    /// Drum Sampler Kit: one sample per pad (pad 1 = note 36).
    #[serde(default)]
    pub pads: Vec<Option<AudioRef>>,
    /// Multi Sampler: its samples, each over its own keys and velocities.
    #[serde(default)]
    pub zones: Vec<Zone>,
    /// Drum Sampler Kit: each pad's own level, pan, mute, solo, choke group and tuning.
    #[serde(default)]
    pub pad_mix: Vec<PadMix>,
    /// Drum Sampler Kit view: the selected pad, and whether the chain list and the
    /// selected pad's own panel are shown.
    #[serde(default)]
    pub sel_pad: usize,
    /// A drum kit's first shown pad (its bank view: 16 pads from here; C1 at first).
    #[serde(default = "def_pad_view")]
    pub pad_view: u8,
    /// A drum kit's pads are kept by note (pad 36 = C1). Kits saved before every note had a
    /// pad kept only C1 and up from index 0; they are moved into place when the Set opens.
    #[serde(default)]
    pub pads_by_note: bool,
    #[serde(default)]
    pub show_chains: bool,
    #[serde(default = "yes")]
    pub show_pad_panel: bool,
    /// The title bar shows the preset's name (on) or the device's own name (off).
    #[serde(default = "yes")]
    pub show_preset_name: bool,
    /// Hi-Quality (its menu): the effect runs at twice the sample rate, so distortion's new
    /// high partials don't fold back as harsh tones (aliasing)
    #[serde(default)]
    pub hq: bool,
    /// Hosted CLAP/VST3 plug-ins: their complete internal state as an opaque blob. Filled from
    /// the running plug-in when the Set is saved, loaded into the fresh instance when it reopens.
    #[serde(default)]
    pub state: Option<Vec<u8>>,
    /// Which patch of the plug-in's this is, counted up when an edit gives it another (Reset to
    /// Defaults): the running plug-in takes `state` when it runs with another number, so Undo and
    /// Redo bring back the patch of each step (#1419).
    #[serde(default, skip_serializing_if = "first_patch")]
    pub patch_no: u32,
    /// A modulator's mapping: the device (by id) and control (by index) it moves.
    #[serde(default)]
    pub mod_target: Option<(u64, u8)>,
    /// More controls the modulator moves (after `mod_target`). A target whose id is the
    /// track's own means its mixer: 0 = volume, 1 = pan.
    #[serde(default)]
    pub mod_more: Vec<(u64, u8)>,
    /// A hosted plug-in's controls shown on its device (by index; picked with Configure).
    /// Like the original, a plug-in shows none until some are picked - its own window has them
    /// all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown_params: Vec<u32>,
    /// Sidechain: the track (by id) whose sound this compressor, gate or auto filter listens
    /// to instead of its own input (a kick ducking a bass, say). None = its own input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidechain: Option<u64>,
    /// A rack's Auto Select: the chain list follows the chain that takes the notes played.
    #[serde(default)]
    pub auto_select: bool,
    /// A drum kit's own return chains (A and B): effects the pads' sends feed, shared by the
    /// kit (a room reverb for every drum, say), mixed back into the kit's sound.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kit_returns: Vec<Chain>,
    /// A rack: its chains (each a row of devices, played side by side and mixed), its
    /// macros' mappings, and which chain and which device in it the rack view shows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chains: Vec<Chain>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub macro_maps: Vec<MacroMap>,
    #[serde(default)]
    pub sel_chain: usize,
    #[serde(default)]
    pub sel_in_chain: usize,
    /// A rack's stored macro settings ("variations"): a name and the eight macro values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub macro_vars: Vec<(String, [f32; 8])>,
    /// A hosted plug-in's name, maker and format, saved with it: on a computer without the
    /// plug-in, its place in the chain still says what it was (and a copy in another format can
    /// be offered in its place).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<PluginTag>,
}

/// What a hosted plug-in was, kept in the Set beside its id (see `Device::plugin`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginTag {
    pub name: String,
    #[serde(default)]
    pub vendor: String,
    /// "CLAP" or "VST3".
    #[serde(default)]
    pub format: String,
}

impl PluginTag {
    /// The tag for plug-in `id` from the last scan's list, when it is in it.
    pub fn of(id: &str) -> Option<PluginTag> {
        crate::plugins::list().into_iter().find(|e| crate::plugins::same_plugin(id, &e.id)).map(|e| PluginTag { name: e.name, vendor: e.vendor, format: e.format.to_string() })
    }
}

/// One chain of a rack: its devices, its own volume, pan, mute and solo, and its zones - the
/// notes (key range) and velocities that reach it, and the part of the rack's Chain Selector
/// (0..127) it plays in, fading in and out over `sel_fade` at the edges.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Chain {
    pub name: String,
    pub devices: Vec<Device>,
    #[serde(default)]
    pub vol_db: f32,
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub solo: bool,
    #[serde(default)]
    pub key_lo: u8,
    #[serde(default = "full_127")]
    pub key_hi: u8,
    #[serde(default = "one_u8")]
    pub vel_lo: u8,
    #[serde(default = "full_127")]
    pub vel_hi: u8,
    #[serde(default)]
    pub sel_lo: u8,
    #[serde(default = "full_127")]
    pub sel_hi: u8,
    #[serde(default)]
    pub sel_fade: u8,
}

fn half() -> f32 {
    0.5
}
fn full_127() -> u8 {
    127
}
fn one_u8() -> u8 {
    1
}

impl Default for Chain {
    fn default() -> Self {
        Self { name: String::new(), devices: vec![], vol_db: 0.0, pan: 0.0, mute: false, solo: false, key_lo: 0, key_hi: 127, vel_lo: 1, vel_hi: 127, sel_lo: 0, sel_hi: 127, sel_fade: 0 }
    }
}

impl Chain {
    /// The chain's settings without its devices (what the engine keeps for its zones).
    pub fn clone_zones(&self) -> Chain {
        Chain { devices: vec![], ..self.clone_shallow() }
    }
    fn clone_shallow(&self) -> Chain {
        Chain { name: String::new(), devices: vec![], vol_db: self.vol_db, pan: self.pan, mute: self.mute, solo: self.solo, key_lo: self.key_lo, key_hi: self.key_hi, vel_lo: self.vel_lo, vel_hi: self.vel_hi, sel_lo: self.sel_lo, sel_hi: self.sel_hi, sel_fade: self.sel_fade }
    }
}

/// How loud a chain plays with the Chain Selector at `sel`: 1 inside its zone, fading to 0 over
/// `fade` steps beyond each edge, 0 further out.
pub fn chain_select_gain(c: &Chain, sel: f32) -> f32 {
    let (lo, hi) = (c.sel_lo.min(c.sel_hi) as f32, c.sel_lo.max(c.sel_hi) as f32);
    if sel >= lo && sel <= hi {
        return 1.0;
    }
    let fade = c.sel_fade as f32;
    if fade <= 0.0 {
        return 0.0;
    }
    let off = if sel < lo { lo - sel } else { sel - hi };
    (1.0 - off / fade).clamp(0.0, 1.0)
}

/// A rack macro (0..7) moving a control of a device inside the rack (by chain, device and
/// control index), between `lo` and `hi` of the control's travel (0..1).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct MacroMap {
    pub mac: u8,
    pub chain: usize,
    pub dev: usize,
    pub param: usize,
    pub lo: f32,
    pub hi: f32,
}

impl Device {
    /// Whether the device is a rack.
    pub fn is_rack(&self) -> bool {
        self.kind == "rack"
    }
    /// A rack whose every chain holds only MIDI effects: the engine runs it on the notes, as one
    /// (`midi_only_rack` in src/engine.rs, the same rule).
    fn is_midi_rack(&self) -> bool {
        self.is_rack() && !self.chains.is_empty() && self.chains.iter().all(|c| !c.devices.is_empty() && c.devices.iter().all(|x| crate::fx::is_midi_fx(&x.kind)))
    }
    /// What the chain rules see in this device: an instrument (a rack with one counts), a MIDI
    /// effect (a rack of nothing else too - #1721), or anything else.
    pub fn role(&self) -> DeviceRole {
        if self.is_instrument() {
            DeviceRole::Instrument
        } else if crate::fx::is_midi_fx(&self.kind) || self.is_midi_rack() {
            DeviceRole::MidiEffect
        } else {
            DeviceRole::Other
        }
    }

    /// A rack's macro mappings after a chain went in at `at`: those on it or after it move one
    /// on, so each stays on its own chain.
    pub fn macros_after_chain_insert(&mut self, at: usize) {
        for m in self.macro_maps.iter_mut().filter(|m| m.chain >= at) {
            m.chain += 1;
        }
    }

    /// A rack's macro mappings after a device went in at `at` in chain `chain`: those on it or
    /// after it move one on, so each stays on its own device.
    pub fn macros_after_device_insert(&mut self, chain: usize, at: usize) {
        for m in self.macro_maps.iter_mut().filter(|m| m.chain == chain && m.dev >= at) {
            m.dev += 1;
        }
    }

    /// Device `d` put into a rack's chain `chain` by the rule tracks have (`Track::put_device`): an
    /// instrument takes the place of the one there, before the audio effects (put last, it was
    /// heard without them, and the one before not at all - #1475). Where it went.
    pub fn put_in_chain(&mut self, chain: usize, d: Device) -> usize {
        if d.is_instrument() {
            while let Some(k) = self.chains[chain].devices.iter().position(Device::is_instrument) {
                self.take_from_chain(chain, k);
            }
        }
        let at = place_in_chain(&self.chains[chain].devices, d.role(), None);
        self.chains[chain].devices.insert(at, d);
        self.macros_after_device_insert(chain, at);
        at
    }

    /// Device `at` taken out of a rack's chain `chain`: the macro mappings on it go, and those on
    /// the devices after it stay on theirs.
    pub fn take_from_chain(&mut self, chain: usize, at: usize) -> Device {
        self.macro_maps.retain(|m| !(m.chain == chain && m.dev == at));
        for m in self.macro_maps.iter_mut().filter(|m| m.chain == chain && m.dev > at) {
            m.dev -= 1;
        }
        self.chains[chain].devices.remove(at)
    }

    /// A rack's chain taken out: the macro mappings on it go and those after it move up a
    /// place, and the chain picked stays the same one (one above it going moves the pick up; the
    /// picked one going starts the next at its first device).
    pub fn remove_chain(&mut self, ci: usize) -> Option<Chain> {
        if ci >= self.chains.len() {
            return None;
        }
        let gone = self.chains.remove(ci);
        self.macro_maps.retain(|m| m.chain != ci);
        for m in self.macro_maps.iter_mut().filter(|m| m.chain > ci) {
            m.chain -= 1;
        }
        if ci < self.sel_chain {
            self.sel_chain -= 1;
        } else if ci == self.sel_chain {
            self.sel_in_chain = 0;
        }
        self.sel_chain = self.sel_chain.min(self.chains.len().saturating_sub(1));
        Some(gone)
    }

    pub fn rack_has_instrument(&self) -> bool {
        self.chains.iter().any(|c| c.devices.iter().any(|d| d.is_instrument() || d.rack_has_instrument()))
    }
}

/// Where a device may go in a track's chain (see `Track::put_device`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceRole {
    Instrument,
    MidiEffect,
    Other,
}

impl Device {
    /// Where a device stands in a chain: MIDI effects (0), then the instrument (1), then audio
    /// effects (2) - the order every chain keeps.
    pub fn chain_rank(&self) -> u8 {
        match self.role() {
            DeviceRole::MidiEffect => 0,
            DeviceRole::Instrument => 1,
            DeviceRole::Other => 2,
        }
    }
}

/// The furthest frame a zone's start, end or loop start may name (2^40: some 290 days at
/// 44.1 kHz, so no real sample is cut; past it the frame counts overflowed - #770).
pub const MAX_ZONE_FRAME: usize = 1 << 40;

/// One sample of a Multi Sampler and where it plays: its keys and velocities (inclusive), the
/// key it sounds at its own pitch, fine tuning (cents), level (dB), pan (-1..1) and whether it
/// loops while the key is held.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Zone {
    pub sample: AudioRef,
    pub key_lo: u8,
    pub key_hi: u8,
    pub root: u8,
    pub vel_lo: u8,
    pub vel_hi: u8,
    #[serde(default)]
    pub tune: f32,
    #[serde(default)]
    pub gain_db: f32,
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub looped: bool,
    /// the part of the sample it plays, in frames (`end` 0 = to the sample's end): slices of
    /// one sample are zones over the same sound
    #[serde(default)]
    pub start: usize,
    #[serde(default)]
    pub end: usize,
    /// Warp: the part lasts `beats` at the Set's tempo whatever note plays it (0 beats: worked
    /// out from the file name's tempo, else the Set's)
    #[serde(default)]
    pub warp: bool,
    #[serde(default)]
    pub beats: f64,
    /// Where a looped zone's loop starts, in frames from its start (0: the whole part loops,
    /// as zones always did; a SoundFont's sustain loop sets it)
    #[serde(default)]
    pub loop_start: usize,
    /// One-shot: a note-off doesn't end it - it plays its part to the end (a drum hit from an
    /// SFZ instrument's `loop_mode=one_shot`, cut off at note-off before - #715)
    #[serde(default)]
    pub one_shot: bool,
    /// How far each key moves the pitch, in cents (100: a semitone; 0: the same on every key, a
    /// noise layer of an SFZ instrument)
    #[serde(default = "semitone")]
    pub track: f32,
}

fn semitone() -> f32 {
    100.0
}

impl Zone {
    /// A sample over every key and velocity, at its own pitch on `root`.
    pub fn whole(sample: AudioRef, root: u8) -> Self {
        Self { sample, key_lo: 0, key_hi: 127, root, vel_lo: 1, vel_hi: 127, tune: 0.0, gain_db: 0.0, pan: 0.0, looped: false, start: 0, end: 0, warp: false, beats: 0.0, loop_start: 0, one_shot: false, track: semitone() }
    }
    /// How many beats the warped part lasts: its own setting, else its length at the tempo its
    /// file name gives (or `tempo`), to the nearest beat.
    pub fn warp_beats(&self, tempo: f64) -> f64 {
        if self.beats > 0.0 {
            return self.beats;
        }
        let Some(data) = self.sample.data.as_ref() else { return 4.0 };
        let frames = data.frames();
        let end = if self.end == 0 || self.end > frames { frames } else { self.end };
        let secs = end.saturating_sub(self.start) as f64 / data.sr.max(1.0) as f64;
        let bpm = self.name_bpm().unwrap_or(tempo);
        (secs * bpm / 60.0).round().max(1.0)
    }

    /// The tempo its sample's file name gives, whatever the folders are called ("Loops 120bpm" -
    /// #1135).
    pub fn name_bpm(&self) -> Option<f64> {
        let file = self.sample.path.rsplit(['/', '\\']).next()?;
        bpm_from_name(file.rsplit_once('.').map_or(file, |(stem, _)| stem))
    }
}

/// One drum pad's mixing in a kit: level (dB), pan (-1..1), mute, solo, choke group (0 = none;
/// pads in the same group cut each other off) and tuning in semitones.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PadMix {
    pub vol: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub choke: u8,
    pub tune: f32,
    /// How much of the pad goes to the kit's own return chains A and B (0..1).
    #[serde(default)]
    pub sends: [f32; 2],
}

impl Device {
    /// Devices that can listen to another track's sound (Sidechain).
    pub fn takes_sidechain(kind: &str) -> bool {
        matches!(kind, "compressor" | "expander_gate" | "auto_filter")
    }

    pub fn new(uid: u64, kind: &str) -> Option<Self> {
        let info = crate::fx::info(kind)?;
        Some(Self {
            info: String::new(),
            uid,
            kind: kind.into(),
            on: true,
            params: info.params.iter().map(|p| p.default).collect(),
            preset: String::new(),
            sample: None,
            folded: false,
            pads: vec![],
            zones: vec![],
            pad_mix: vec![],
            sel_pad: if kind == "drum_kit" { crate::fx::KIT_FIRST_SHOWN as usize } else { 0 },
            pad_view: crate::fx::KIT_FIRST_SHOWN,
            pads_by_note: true,
            show_chains: false,
            show_pad_panel: true,
            show_preset_name: true,
            hq: false,
            state: None,
            patch_no: 0,
            mod_target: None,
            mod_more: vec![],
            shown_params: vec![], sidechain: None, auto_select: false, kit_returns: vec![],
            chains: vec![],
            macro_maps: vec![],
            sel_chain: 0,
            sel_in_chain: 0,
            macro_vars: vec![],
            plugin: if crate::plugins::is_hosted(kind) { PluginTag::of(kind) } else { None },
        })
    }
    pub fn info(&self) -> Option<&'static soundcraft_dsp::PluginInfo> {
        crate::fx::info(&self.kind)
    }
    /// Whether it plays notes: an instrument, or a rack with one in some chain - an instrument rack.
    pub fn is_instrument(&self) -> bool {
        self.info().map(|i| i.is_instrument).unwrap_or(false) || (self.kind == "rack" && self.rack_has_instrument())
    }
    /// Gives every control the device has no value for yet (it was saved before the control
    /// was added) its default.
    pub fn fill_params(&mut self) {
        if let Some(info) = self.info()
            && self.params.len() < info.params.len() {
                let have = self.params.len();
                self.params.extend(info.params[have..].iter().map(|p| p.default));
            }
    }
    pub fn set(&mut self, id: &str, v: f32) {
        if let Some(info) = self.info()
            && let Some(i) = info.params.iter().position(|p| p.id == id) {
                // (a device saved before a control was added has fewer values: fill them in)
                if self.params.len() < info.params.len() {
                    let have = self.params.len();
                    self.params.extend(info.params[have..].iter().map(|p| p.default));
                }
                self.params[i] = info.params[i].clamp(v);
            }
    }
    /// A control's value by its id (its default when the device has no value for it yet).
    pub fn get(&self, id: &str) -> Option<f32> {
        let info = self.info()?;
        let i = info.params.iter().position(|p| p.id == id)?;
        Some(self.params.get(i).copied().unwrap_or(info.params[i].default))
    }
    /// Runs `f` on the device and on every one inside it (rack chains and kit returns, at any
    /// depth).
    pub fn each_deep(&mut self, f: &mut dyn FnMut(&mut Device)) {
        f(self);
        for c in self.chains.iter_mut().chain(self.kit_returns.iter_mut()) {
            for d in &mut c.devices {
                d.each_deep(f);
            }
        }
    }

    /// `each_deep` for looking only.
    pub fn each_inside<'a>(&'a self, f: &mut dyn FnMut(&'a Device)) {
        f(self);
        for d in self.chains.iter().chain(&self.kit_returns).flat_map(|c| &c.devices) {
            d.each_inside(f);
        }
    }

    /// Runs `f` on the device and on every one inside it, as `each_deep`, each with its name after
    /// `prefix` and the racks it is in ("Rack \u{203A} Filter").
    pub fn each_named(&self, prefix: &str, f: &mut dyn FnMut(&Device, &str)) {
        let name = format!("{prefix}{}", self.display_name());
        f(self, &name);
        let inside = format!("{name} \u{203A} ");
        for d in self.chains.iter().chain(&self.kit_returns).flat_map(|c| &c.devices) {
            d.each_named(&inside, f);
        }
    }

    /// Takes away what ties the device, and every one inside it, to the Set it is in: the tracks
    /// they listen to, and the controls outside it their modulators move (their ids are other
    /// things in another Set - #1090). A modulator goes on moving the devices inside it.
    pub fn leave_set(&mut self) {
        let own = device_uids_deep(self);
        self.each_deep(&mut |d| {
            d.sidechain = None;
            let mut inside = d.mod_targets().into_iter().filter(|t| own.contains(&t.0));
            d.mod_target = inside.next();
            d.mod_more = inside.collect();
        });
    }

    /// Every control a modulator moves.
    pub fn mod_targets(&self) -> Vec<(u64, u8)> {
        self.mod_target.into_iter().chain(self.mod_more.iter().copied()).collect()
    }

    /// Maps the modulator to `t`, or unmaps it when it is already mapped there.
    pub fn toggle_mod_target(&mut self, t: (u64, u8)) {
        if self.mod_target == Some(t) {
            self.mod_target = if self.mod_more.is_empty() { None } else { Some(self.mod_more.remove(0)) };
        } else if let Some(k) = self.mod_more.iter().position(|x| *x == t) {
            self.mod_more.remove(k);
        } else if self.mod_target.is_none() {
            self.mod_target = Some(t);
        } else {
            self.mod_more.push(t);
        }
    }

    pub fn display_name(&self) -> String {
        if !self.preset.is_empty() {
            return self.preset.clone();
        }
        // (a plug-in's saved name: also when it isn't installed here, where its id alone is all
        // the device would otherwise have)
        if let Some(t) = self.plugin.as_ref().filter(|t| !t.name.is_empty()) {
            return t.name.clone();
        }
        device_title(&self.kind)
    }
}

/// AbleCraft's own names for the borrowed devices.
pub fn device_title(kind: &str) -> String {
    match kind {
        "subtractive_synth" => "Poly Synth".into(),
        "drum_synth" => "Drum Kit".into(),
        "sampler" => "Sampler".into(),
        "eq_7band" => "Seven-Band EQ".into(),
        "eq_1band" => "Filter EQ".into(),
        "mod_delay" => "Delay".into(),
        "room_reverb" => "Reverb".into(),
        "pitch_shifter" => "Shifter".into(),
        "plate_reverb" => "Plate Reverb".into(),
        "maximizer" => "Limiter".into(),
        "lofi" => "Bit Crusher".into(),
        "gain" => "Gain".into(),
        k => crate::fx::info(k).map(|i| i.name.to_string()).unwrap_or_else(|| k.into()),
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum TrackKind {
    Midi,
    Audio,
    Return,
    Master,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Track {
    pub uid: u64,
    /// Its column's width in the Session View (dragged at the right edge of its title bar,
    /// like the original); 0 is the usual width.
    #[serde(default)]
    pub col_w: f32,
    /// The Chain Mixer is unfolded: its instrument rack's chains (or its drum kit's pads) show
    /// as columns of their own beside it in the Session View.
    #[serde(default)]
    pub chains_open: bool,
    /// Freeze Track: the track as it was before freezing (Unfreeze puts it back); while set, the
    /// track plays its rendered audio instead of its devices.
    #[serde(default)]
    pub frozen: Option<Box<Track>>,
    /// How far a frozen track follows today's rules (0: frozen by an AbleCraft that didn't say):
    /// 1 when its Monitor was looked at on opening (`Song::opened`), `FREEZE_RULES` when it was
    /// frozen with its Surround Panners left at work, so one missing now was taken off (#1471).
    #[serde(default)]
    pub freeze_rules: u8,
    /// Group Tracks: this track is a group (its members' sound is summed through it).
    #[serde(default)]
    pub is_group: bool,
    /// The group this track belongs to, by the group track's uid.
    #[serde(default)]
    pub group: Option<u64>,
    /// A group folded shut: its members' columns and lanes are hidden.
    #[serde(default)]
    pub group_folded: bool,
    pub name: String,
    /// Edit Info Text: a note shown in the Info View when the pointer is over the track's name.
    #[serde(default)]
    pub info: String,
    pub color: [u8; 3],
    pub kind: TrackKind,
    pub devices: Vec<Device>,
    pub volume_db: f32,
    pub pan: f32,
    /// Track Delay (ms): the track's sound played this much later (or, negative, earlier -
    /// every other track then waits instead), to line up a sound that speaks late or early.
    #[serde(default)]
    pub delay_ms: f32,
    /// Track Tuning: this track's instruments play in their own tuning (a name from `TUNINGS`),
    /// or in a Scala scale loaded for it (`tuning_scale`, each step in cents above the Set's
    /// key, the last the repeat); empty: the Set's tuning.
    #[serde(default)]
    pub tuning: String,
    #[serde(default)]
    pub tuning_scale: Vec<f32>,
    /// Take lanes (Arrangement View): recording passes kept under the track, to comp the best
    /// parts of each into its main lane; and whether they show.
    #[serde(default)]
    pub takes: Vec<TakeLane>,
    #[serde(default)]
    pub show_takes: bool,
    /// Split Stereo Pan Mode (the pan control's right-click menu): the left and the right
    /// channel each placed on their own, `pan_l` and `pan_r` (-1 = left .. 1 = right), instead
    /// of one pan for both.
    #[serde(default)]
    pub split_pan: bool,
    #[serde(default = "def_pan_l")]
    pub pan_l: f32,
    #[serde(default = "def_pan_r")]
    pub pan_r: f32,
    pub mute: bool,
    pub solo: bool,
    pub arm: bool,
    /// Send amounts (linear 0..1) to each return track.
    pub sends: Vec<f32>,
    /// Crossfader assignment: 0 = none, 1 = A, 2 = B.
    #[serde(default)]
    pub xfade: u8,
    /// Return tracks: the sends into this return are taken before the track faders (Pre)
    /// instead of after them (Post), switched from the main track's Sends section.
    #[serde(default)]
    pub send_pre: bool,
    /// Where the track takes its input from ("" = the default: All Ins / Ext. In), the input
    /// channel (0 = all) and where its output goes ("" = Main, or No Output for a MIDI track
    /// without an instrument), as picked in the mixer's In/Out section.
    #[serde(default)]
    pub input: String,
    #[serde(default)]
    pub in_ch: u8,
    #[serde(default)]
    pub output: String,
    /// The MIDI channel (0..15 for 1..16) a MIDI track sends on when its MIDI To is an external
    /// MIDI port.
    #[serde(default)]
    pub out_ch: u8,
    /// Drawn envelopes (arrangement automation).
    #[serde(default)]
    pub auto: Vec<AutoLane>,
    pub slots: Vec<Option<Clip>>,
    /// Remove Stop Button: slots (by scene row) whose stop button was taken away; launching
    /// that scene leaves the track playing instead of stopping it.
    #[serde(default)]
    pub no_stop: Vec<bool>,
    pub arrangement: Vec<ArrClip>,
    /// Monitoring: 0 = In (always hear the input), 1 = Auto (when armed), 2 = Off.
    #[serde(default = "def_monitor")]
    pub monitor: u8,
}

/// A control a computer key can work (Key Map mode). Tracks are named by their id, so a
/// mapping follows its track when tracks move.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum MapTarget {
    /// A clip slot: launches its clip, or stops the track from an empty slot.
    Slot(u64, usize),
    Scene(usize),
    TrackStop(u64),
    StopAll,
    Activator(u64),
    Solo(u64),
    Arm(u64),
    Play,
    Stop,
    /// A device's on/off switch (by device id).
    DeviceOn(u64),
    /// A device control (device id, control index): a knob flips between its lowest and
    /// highest setting, a switch toggles, a list steps to its next choice.
    DeviceParam(u64, u8),
    /// A track's mixer volume, pan, or send to return `k` (track id).
    Volume(u64),
    Pan(u64),
    Send(u64, u8),
}

fn first_patch(no: &u32) -> bool {
    *no == 0
}

/// What a mapped key does to a device control: a list steps to its next choice (round and
/// round), a switch toggles, a knob flips between `lo` and `hi` (0..1 of its travel, the
/// mapping's Min and Max; 0 and 1: its lowest and highest setting).
pub fn key_press_value_in(pi: &soundcraft_dsp::ParamInfo, v: f32, lo: f32, hi: f32) -> f32 {
    match pi.unit {
        soundcraft_dsp::Unit::Choice => {
            let n = pi.choices.len().max(1) as f32;
            let k = (v - pi.min).round() + 1.0;
            pi.min + if k >= n { 0.0 } else { k }
        }
        _ => pi.from_normalized(flip_norm(pi.to_normalized(v), lo, hi)),
    }
}

/// A knob's next position under its key: the far end of its Min..Max range from where it is.
pub fn flip_norm(cur: f32, lo: f32, hi: f32) -> f32 {
    let mid = (lo + hi) * 0.5;
    let at_hi = if hi >= lo { cur >= mid } else { cur <= mid };
    if at_hi { lo } else { hi }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct KeyMapping {
    /// The key's name as the keyboard reports it ("A", "1", "Space").
    pub key: String,
    pub target: MapTarget,
    /// The range a knob flips over (0..1 of its travel); None = the control's default range.
    #[serde(default)]
    pub lo: Option<f32>,
    #[serde(default)]
    pub hi: Option<f32>,
}

impl KeyMapping {
    pub fn new(key: &str, target: MapTarget) -> Self {
        Self { key: key.into(), target, lo: None, hi: None }
    }

    /// Whether the mapping works a knob (so Min and Max mean something).
    pub fn has_range(&self) -> bool {
        target_has_range(self.target)
    }

    /// The mapping's Min and Max (0..1 of the knob's travel). A track's volume goes up to 0 dB
    /// unless set otherwise.
    pub fn range(&self) -> (f32, f32) {
        target_range(self.target, self.lo, self.hi)
    }
}

/// Where a looping clip is on its own timeline `el` beats after it started: from its start to
/// the loop end once, then round and round between the loop start and the loop end. A clip
/// that doesn't loop just goes on.
pub fn clip_pos(c: &Clip, el: f64) -> f64 {
    let le = c.length.max(0.0625);
    let p = clip_start(c) + el.max(0.0);
    if !c.looping {
        return p;
    }
    let ls = c.loop_start.clamp(0.0, le - 0.0625);
    if p < le { p } else { ls + (p - le).rem_euclid(le - ls) }
}

/// The stretches of its own timeline a clip plays one after another, from `offset` beats after its
/// play began: `clip_pos` for a whole pass at a time.
pub struct ClipPasses {
    from: f64,
    loop_start: f64,
    end: f64,
    looping: bool,
}

impl ClipPasses {
    pub fn new(c: &Clip, offset: f64) -> Self {
        let end = clip_end(c);
        ClipPasses { from: clip_pos(c, offset), loop_start: c.loop_start.clamp(0.0, end - 0.0625), end, looping: c.looping }
    }

    /// How long each round of the loop is.
    pub fn round(&self) -> f64 {
        self.end - self.loop_start
    }

    /// The pass played `el` beats on, from 0 (a clip that doesn't loop has one).
    pub fn at(&self, el: f64) -> usize {
        let first = self.end - self.from;
        if !self.looping || el < first { 0 } else { 1 + ((el - first) / self.round() + 1e-9) as usize }
    }

    /// Pass `k`: the beats after `offset` it begins, and from where to where in the clip it goes
    /// (nowhere, when the clip has ended before it).
    pub fn pass(&self, k: usize) -> (f64, f64, f64) {
        match k {
            0 => (0.0, self.from, self.end.max(self.from)),
            _ if !self.looping => (f64::MAX, self.end, self.end),
            _ => (self.end - self.from + (k - 1) as f64 * self.round(), self.loop_start, self.end),
        }
    }
}

/// What part of a clip plays, and how a clip made from it (Convert to MIDI, Slice to New MIDI
/// Track) plays and loops the same way: beats `from..to` of the clip, where in them its play
/// begins (`play_at`) and its loop starts (`loop_at`, None when it doesn't loop). The one rule for
/// both: a Session clip that loops counts as looped; an Arrangement clip as long as it is placed
/// (#829, and #932: the slot arm and the slicer each had their own copy, and a looping Session
/// clip's MIDI looped another stretch).
pub struct PlayedRegion {
    pub from: f64,
    pub to: f64,
    pub play_at: f64,
    pub loop_at: Option<f64>,
    /// How many beats the made clip has before `from`, for a groove that counts from the clip's start
    /// (`in_step`); what is made of `from..to` lies that much later in it.
    pub lead: f64,
}

/// The part of `c` that plays: in a Session slot (`placed` None), or placed in the Arrangement
/// with its offset and length (`placed`: (offset, len)). See `PlayedRegion`.
pub fn played_region(c: &Clip, placed: Option<(f64, f64)>) -> PlayedRegion {
    let end = clip_end(c);
    let ls = c.loop_start.clamp(0.0, (end - 0.0625).max(0.0));
    // (where its play begins; and whether it plays round its loop)
    let (b0, looped, played_to) = match placed {
        // (to its End when it doesn't loop: past it is audio never heard - #118)
        None => (clip_start(c), c.looping, end),
        // (one pass of what it plays, from where its play begins; a looping clip placed longer
        // than one pass converts its whole loop - #118, #829)
        Some((offset, len)) => {
            let b0 = clip_pos(c, offset);
            (b0, c.looping && b0 + len > end + 1e-9, (b0 + len).min(end))
        }
    };
    let from = if looped { b0.min(ls) } else { b0 };
    // (the shortest a clip can be - and a loop as long as it is: a loop under a quarter beat was made
    // one, its stutter at half the speed, and a short piece took in sound past its end - #1610)
    let to = if looped { end } else { played_to }.max(from + 0.0625);
    PlayedRegion { from, to, play_at: b0 - from, loop_at: looped.then_some(ls - from), lead: 0.0 }
}

impl PlayedRegion {
    /// The made clip begins a whole number of `pattern`s (beats; a groove's) into the one it comes
    /// from, at `from` or before it: its groove moves each note as the one it comes from moves its
    /// sound. Counted from a play or loop beginning inside the pattern, it did so the wrong way round
    /// (#1536).
    pub fn in_step(mut self, pattern: f64) -> Self {
        if pattern > 1e-6 {
            let lead = self.from.rem_euclid(pattern);
            self.lead = if lead < 1e-6 || pattern - lead < 1e-6 { 0.0 } else { lead };
        }
        self
    }

    /// How long the made clip is (beats).
    pub fn beats(&self) -> f64 {
        self.to - self.from + self.lead
    }

    /// Makes `midi` (a clip `beats` long) play from where the region's play begins and loop
    /// where it loops (not at all when it doesn't).
    pub fn shape(&self, midi: &mut Clip) {
        let last = (self.beats() - 0.0625).max(0.0);
        match self.loop_at {
            Some(ls) => {
                midi.looping = true;
                midi.loop_start = (ls + self.lead).clamp(0.0, last);
                midi.start_marker = (self.play_at + self.lead).clamp(0.0, last);
            }
            None => {
                midi.looping = false;
                midi.start_marker = self.lead;
            }
        }
    }
}

/// Return `i`'s letter: A, B, C ... (round to A after Z).
pub fn return_letter(i: usize) -> char {
    (b'A' + i as u8 % 26) as char
}

/// The number a track's activator shows: a track's from 1, a return's letter, none for Main.
pub fn track_number(tr: TrackRef) -> String {
    match tr {
        TrackRef::Track(i) => format!("{}", i + 1),
        TrackRef::Return(i) => format!("{}", return_letter(i)),
        TrackRef::Master => String::new(),
    }
}

/// A short name for what changed from `a` to `b`, for the Undo History list ("2 Bass: Volume",
/// "Add Track", "Edit Notes"...). The first difference found names the step.
pub fn describe_change(a: &Song, b: &Song) -> String {
    let js = |v: &dyn erased::Ser| v.json();
    if (a.tempo - b.tempo).abs() > 1e-9 {
        return format!("Tempo {:.2}", b.tempo);
    }
    if a.sig_num != b.sig_num || a.sig_den != b.sig_den || js(&a.sig_changes) != js(&b.sig_changes) {
        return "Time Signature".into();
    }
    if a.xfader != b.xfader {
        return "Crossfader".into();
    }
    if a.tracks.len() != b.tracks.len() {
        if b.tracks.len() > a.tracks.len() {
            let new = b.tracks.iter().find(|t| !a.tracks.iter().any(|o| o.uid == t.uid));
            return format!("Add Track{}", new.map(|t| format!(" ({})", t.name)).unwrap_or_default());
        }
        return "Delete Track".into();
    }
    if a.returns.len() != b.returns.len() {
        return if b.returns.len() > a.returns.len() { "Add Return Track" } else { "Delete Return Track" }.into();
    }
    if a.scenes.len() != b.scenes.len() {
        return if b.scenes.len() > a.scenes.len() { "Insert Scene" } else { "Delete Scene" }.into();
    }
    let order_a: Vec<u64> = a.tracks.iter().map(|t| t.uid).collect();
    let order_b: Vec<u64> = b.tracks.iter().map(|t| t.uid).collect();
    if order_a != order_b {
        return "Move Track".into();
    }
    let pairs = a.tracks.iter().zip(b.tracks.iter()).chain(a.returns.iter().zip(b.returns.iter())).chain(std::iter::once((&a.master, &b.master)));
    for (ta, tb) in pairs {
        let who = &tb.name;
        if ta.name != tb.name {
            return "Rename Track".into();
        }
        if ta.devices.len() != tb.devices.len() {
            if tb.devices.len() > ta.devices.len() {
                let new = tb.devices.iter().find(|d| !ta.devices.iter().any(|o| o.uid == d.uid));
                return format!("{who}: Add {}", new.map(|d| d.info().map(|i| i.name.to_string()).unwrap_or_else(|| d.kind.clone())).unwrap_or_else(|| "Device".into()));
            }
            return format!("{who}: Delete Device");
        }
        for (da, db) in ta.devices.iter().zip(tb.devices.iter()) {
            let dn = db.info().map(|i| i.name.to_string()).unwrap_or_else(|| db.kind.clone());
            if da.uid != db.uid {
                return format!("{who}: Move Device");
            }
            if da.on != db.on {
                return format!("{dn}: {}", if db.on { "On" } else { "Off" });
            }
            if da.preset != db.preset {
                return format!("{dn}: Preset {}", db.preset);
            }
            if let Some(k) = da.params.iter().zip(db.params.iter()).position(|(x, y)| (x - y).abs() > 1e-9) {
                let pn = db.info().and_then(|i| i.params.get(k)).map(|p| p.name.to_string()).unwrap_or_else(|| "Control".into());
                return format!("{dn}: {pn}");
            }
            if js(da) != js(db) {
                return format!("{dn}: Change");
            }
        }
        if (ta.volume_db - tb.volume_db).abs() > 1e-9 {
            return format!("{who}: Volume");
        }
        if (ta.pan - tb.pan).abs() > 1e-9 {
            return format!("{who}: Pan");
        }
        if ta.mute != tb.mute {
            return format!("{who}: Track Activator");
        }
        if ta.solo != tb.solo {
            return format!("{who}: Solo");
        }
        if ta.arm != tb.arm {
            return format!("{who}: Arm");
        }
        if js(&ta.sends) != js(&tb.sends) {
            return format!("{who}: Send");
        }
        let filled = |t: &Track| t.slots.iter().filter(|s| s.is_some()).count();
        if filled(ta) != filled(tb) {
            return format!("{who}: {} Clip", if filled(tb) > filled(ta) { "Add" } else { "Delete" });
        }
        for (sa, sb) in ta.slots.iter().zip(tb.slots.iter()) {
            if let (Some(ca), Some(cb)) = (sa, sb) {
                if js(&ca.notes) != js(&cb.notes) {
                    return format!("{}: Edit Notes", cb.name);
                }
                if js(ca) != js(cb) {
                    return format!("{}: Change Clip", cb.name);
                }
            }
        }
        if ta.arrangement.len() != tb.arrangement.len() {
            return format!("{who}: {} Clip", if tb.arrangement.len() > ta.arrangement.len() { "Add" } else { "Delete" });
        }
        for (aa, ab) in ta.arrangement.iter().zip(tb.arrangement.iter()) {
            if js(&aa.clip.notes) != js(&ab.clip.notes) {
                return format!("{}: Edit Notes", ab.clip.name);
            }
            if js(aa) != js(ab) {
                return format!("{who}: Edit Arrangement");
            }
        }
        if js(&ta.auto) != js(&tb.auto) {
            return format!("{who}: Edit Automation");
        }
        if ta.color != tb.color {
            return format!("{who}: Color");
        }
        if ta.input != tb.input || ta.output != tb.output || ta.in_ch != tb.in_ch || ta.out_ch != tb.out_ch || ta.monitor != tb.monitor {
            return format!("{who}: Routing");
        }
        if js(ta) != js(tb) {
            return format!("{who}: Change");
        }
    }
    if a.loop_on != b.loop_on || (a.loop_start - b.loop_start).abs() > 1e-9 || (a.loop_len - b.loop_len).abs() > 1e-9 {
        return "Loop".into();
    }
    if js(&a.scenes) != js(&b.scenes) {
        return "Change Scene".into();
    }
    if js(&a.key_maps) != js(&b.key_maps) || js(&a.midi_maps) != js(&b.midi_maps) {
        return "Mapping".into();
    }
    if js(&a.groove_pool) != js(&b.groove_pool) || (a.groove_amount - b.groove_amount).abs() > 1e-9 {
        return "Groove Pool".into();
    }
    "Change".into()
}

/// Serializes anything that can be saved, for comparing two versions of it.
mod erased {
    pub trait Ser {
        fn json(&self) -> String;
    }
    impl<T: serde::Serialize> Ser for T {
        fn json(&self) -> String {
            serde_json::to_string(self).unwrap_or_default()
        }
    }
}

/// Trims a recorded audio take (interleaved stereo) that began at beat `start`: the first
/// `lat` frames are dropped (the input arrives that late, so the rest lines up with what was
/// heard), then whatever lies before `punch_in` or from `punch_out` on is cut. `sr` is the rate
/// it was recorded at; beats and frames are matched along `song`'s tempo lane, as it was played
/// (#1134). Returns the take's new start and its frames (empty when nothing is left).
pub fn trim_take(song: &Song, start: f64, data: &[f32], sr: f64, lat: usize, punch_in: Option<f64>, punch_out: Option<f64>) -> (f64, Vec<f32>) {
    let frames = data.len() / 2;
    let mut a = lat.min(frames);
    let mut b = frames;
    let beat_of = |i: usize| beat_after(song, start, (i - lat.min(i)) as f64 / sr.max(1e-9));
    // (rounded first: 3.0000000001 frames are 3)
    let frame_of = |beat: f64| (secs_between(song, start, beat) * sr * 1e6).round() / 1e6;
    if let Some(pi) = punch_in {
        let k = frame_of(pi).ceil() as usize + lat;
        a = a.max(k.min(frames));
    }
    if let Some(po) = punch_out {
        let k = frame_of(po).floor() as usize + lat;
        b = b.min(k);
    }
    if a >= b {
        return (beat_of(a.min(frames)), vec![]);
    }
    (beat_of(a), data[a * 2..b * 2].to_vec())
}

/// How a warped audio clip is stretched to the Set's tempo: the grain length (seconds) the
/// pitch-keeping modes cut the audio into - short grains keep drums tight, long ones keep held
/// sounds smooth - or, for Repitch, none: the audio is sped up or slowed down, pitch and all.
pub const WARP_MODES: &[(&str, f64)] = &[("Rhythmic", 0.025), ("Tonal", 0.06), ("Texture", 0.11), ("Repitch", 0.0), ("Smooth", 0.045)];

/// Seconds into a clip's audio at `beats` into the clip: at the audio's own tempo when the
/// clip is warped, else at the Set's tempo (the audio then simply plays at its own speed).
pub fn audio_secs(c: &Clip, beats: f64, tempo: f64) -> f64 {
    let bpm = if c.warp && c.warp_bpm > 0.0 { c.warp_bpm } else { tempo };
    let spb = 60.0 / bpm.max(1.0);
    if !c.warp || c.warp_markers.is_empty() {
        return beats * spb;
    }
    // straight lines between the pins: the clip's start (or a marker at beat 0, which moves
    // where the audio starts), then each marker
    let mut prev = c.warp_markers.iter().find(|m| m[0] <= 1e-9).copied().unwrap_or([0.0, 0.0]);
    for m in c.warp_markers.iter().filter(|m| m[0] > 1e-9) {
        if beats <= m[0] {
            let span = (m[0] - prev[0]).max(1e-9);
            return prev[1] + (beats - prev[0]) / span * (m[1] - prev[1]);
        }
        prev = *m;
    }
    prev[1] + (beats - prev[0]) * spb
}

/// Where in a grooved audio clip's own (straight) timeline the sound at output beat `o` comes
/// from: the groove moves each grid step of the audio by its shift and stretches the audio
/// between steps to fit, so this undoes that. Without a groove, `o` itself.
pub fn ungroove(c: &Clip, o: f64) -> f64 {
    let Some((g, d)) = &c.audio_groove else { return o };
    if *g <= 0.0 || d.is_empty() {
        return o;
    }
    let n = d.len() as i64;
    let dk = |k: i64| d[k.rem_euclid(n) as usize];
    let k0 = (o / g).floor() as i64;
    for k in [k0, k0 - 1, k0 + 1] {
        let (a, b) = (dk(k), dk(k + 1));
        let u = (o - k as f64 * g - a) / (1.0 + (b - a) / g);
        if (-1e-9..=g + 1e-9).contains(&u) {
            return k as f64 * g + u;
        }
    }
    o
}

/// An audio clip's pitch at clip beat `beat`: its Transpose and Detune plus a drawn
/// Transposition envelope, as a playback-speed factor (1 = as recorded).
pub fn clip_pitch(c: &Clip, beat: f64, elapsed: f64) -> f64 {
    pitch_factor(c, c.envelopes.iter().find(|l| l.target == AutoTarget::Transpose).map(|l| l.value_in_clip(beat, elapsed)))
}

/// `clip_pitch` with its Transposition envelope, if it has one, at `value`.
pub fn pitch_factor(c: &Clip, value: Option<f32>) -> f64 {
    let env = value.map_or(0.0, |v| v as f64 * 96.0 - 48.0);
    2f64.powf((c.transpose as f64 + c.detune as f64 / 100.0 + env) / 12.0)
}

/// How far a Sample Offset envelope jumps an audio clip's playback now, in beats (whole
/// sixteenths, -8..+8 of them).
pub fn clip_offset(c: &Clip, beat: f64, elapsed: f64) -> f64 {
    c.envelopes.iter().find(|l| l.target == AutoTarget::SampleOffset).map(|l| ((l.value_in_clip(beat, elapsed) as f64 - 0.5) * 16.0).round() * 0.25).unwrap_or(0.0)
}

/// Adds a warp marker at `beat`, pinning the audio that plays there now (nothing moves yet).
/// Returns its index.
pub fn add_warp_marker(c: &mut Clip, beat: f64, tempo: f64) -> usize {
    let secs = audio_secs(c, beat, tempo);
    let at = c.warp_markers.iter().position(|m| m[0] > beat).unwrap_or(c.warp_markers.len());
    c.warp_markers.insert(at, [beat.max(0.0), secs]);
    at
}

/// Moves warp marker `k` to `beat` (kept between its neighbours, a 1/64 beat from each; with no
/// room for that it stays: it went past the next one, and the audio jumped back there - #1260);
/// the audio it pins comes along, stretching the audio on either side.
pub fn move_warp_marker(c: &mut Clip, k: usize, beat: f64) {
    let n = c.warp_markers.len();
    if k >= n {
        return;
    }
    let lo = if k > 0 { c.warp_markers[k - 1][0] + 1.0 / 64.0 } else { 0.0 };
    let hi = if k + 1 < n { c.warp_markers[k + 1][0] - 1.0 / 64.0 } else { f64::MAX };
    if hi >= lo {
        c.warp_markers[k][0] = beat.clamp(lo, hi);
    }
}

/// A clip's audio tempo guessed from its file name ("Loop 124 BPM", "drums_90bpm"), if any.
pub fn bpm_from_name(name: &str) -> Option<f64> {
    let low = name.to_lowercase();
    // (every "bpm" in it until one has its number: "BPM Pack 90bpm" - #1135)
    low.match_indices("bpm").find_map(|(at, _)| bpm_before(&low, at))
}

/// The tempo written just before byte `at` of `low`, if one is.
fn bpm_before(low: &str, at: usize) -> Option<f64> {
    let digits: String = low[..at].trim_end_matches([' ', '_', '-']).chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<Vec<_>>().into_iter().rev().collect();
    // (a dot before it may belong to the name: "Loop.128bpm", "Kit 01.128bpm" - #1807)
    let mut left = digits.as_str();
    loop {
        if let Some(b) = left.parse::<f64>().ok().filter(|b| (40.0..=300.0).contains(b)) {
            return Some(b);
        }
        left = left.split_once('.')?.1;
    }
}

/// The tempos a Set (and a warped clip) can have, in BPM: every place that sets or takes one
/// holds it to this.
pub const TEMPO: std::ops::RangeInclusive<f64> = 20.0..=999.0;

/// `bpm` held to `TEMPO`.
pub fn clamp_tempo(bpm: f64) -> f64 {
    bpm.clamp(*TEMPO.start(), *TEMPO.end())
}

/// `Song::bar_beat`: `bar_at` the other way round.
fn beat_at(first: f64, sigs: &[SigChange], bar: f64) -> f64 {
    let (mut idx, mut start, mut len) = (0i64, 0.0f64, first.max(0.0625));
    for c in sigs {
        let (i, _, _) = bar_at(first, sigs, c.beat);
        if i as f64 > bar + 1e-9 {
            // (a signature put in the middle of a bar ends it there)
            return (start + (bar - idx as f64) * len).min(c.beat);
        }
        (idx, start, len) = (i, c.beat, bar_at(first, sigs, c.beat).2);
    }
    start + (bar - idx as f64) * len
}

/// `Song::bar_info`, from the first signature's bar length and the changes after it.
fn bar_at(first: f64, sigs: &[SigChange], beat: f64) -> (i64, f64, f64) {
    let mut seg_start = 0.0f64;
    let mut seg_len = first.max(0.0625);
    let mut bars = 0i64;
    for c in sigs {
        if c.beat > beat + 1e-9 {
            break;
        }
        // (a bar cut short is a bar, however short: rounded, one under half counted for none, and
        // the next had its number too - #1546)
        bars += ((c.beat - seg_start) / seg_len - 1e-3).ceil().max(0.0) as i64;
        seg_start = c.beat;
        seg_len = (c.num.max(1) as f64 * 4.0 / c.den.max(1) as f64).max(0.0625);
    }
    let k = ((beat - seg_start) / seg_len + 1e-9).floor();
    // (before the Set's start - a count-in, or the wait for other copies - its bars are counted
    // back from it by its first signature)
    let k = if beat < 0.0 { k } else { k.max(0.0) };
    (bars + k as i64, seg_start + k * seg_len, seg_len)
}

/// The arrangement's grid lines (`Song::grid_lines`): they start again at every bar line, as they
/// are drawn, so after a time signature change what is snapped is on them. (Counted from the
/// song's start, a clip snapped beside the bar lines - #1282.)
pub struct GridLines {
    grid: f64,
    /// Every so many bars; none: a note value, counted from each bar line
    bars: Option<i64>,
    bar: f64,
    sigs: Vec<SigChange>,
}

impl GridLines {
    /// The lines at or before `beat`, and after it.
    fn around(&self, beat: f64) -> (f64, f64) {
        let bar = |b: f64| bar_at(self.bar, &self.sigs, b);
        let (idx, start, _) = bar(beat.max(0.0));
        // (a bar ends at the latest where the signature changes: the lines ran on past the change,
        // beside the bar line drawn there - #1574)
        let ends = |b: f64| {
            let (_, start, len) = bar(b);
            self.sigs.iter().map(|c| c.beat).filter(|c| *c > b + 1e-9).fold(start + len, f64::min)
        };
        let Some(n) = self.bars else {
            let a = start + ((beat.max(0.0) - start) / self.grid + 1e-9).floor() * self.grid;
            return (a, (a + self.grid).min(ends(beat.max(0.0))));
        };
        // (a grid of 1, 2, 4... bars, whatever their length: every nth bar from the first)
        let mut a = start;
        for _ in 0..idx.rem_euclid(n) {
            a = bar((a - 1e-6).max(0.0)).1;
        }
        let end = (0..n).fold(a, |b, _| ends(b));
        (a, end)
    }

    /// Whether the grid is whole bars.
    pub fn in_bars(&self) -> bool {
        self.bars.is_some()
    }

    /// The line nearest `beat` (none is before the start).
    pub fn nearest(&self, beat: f64) -> f64 {
        let (a, b) = self.around(beat);
        if beat - a < b - beat { a } else { b }
    }

    /// The line at `beat`, or the first after it (never the song's start).
    pub fn ceil(&self, beat: f64) -> f64 {
        self.around((beat - 1e-6).max(0.0)).1
    }

    /// The line at `beat`, or the last before it.
    pub fn at(&self, beat: f64) -> f64 {
        self.around(beat).0
    }

    /// As `step`, but no nearer than a sixteenth note where the grid is that wide: as short as a
    /// loop or a selection from `beat` gets.
    pub fn apart(&self, beat: f64, on: bool) -> f64 {
        let to = self.step(beat, on);
        if (to - beat).abs() < self.grid.min(0.25) - 1e-6 { self.step(to, on) } else { to }
    }

    /// The line after `beat`, or before it.
    pub fn step(&self, beat: f64, on: bool) -> f64 {
        if on { self.around(beat + 1e-6).1 } else { self.around((beat - 1e-6).max(0.0)).0 }
    }
}

/// Changes a warped clip's tempo, keeping the same stretch of audio between its markers (they
/// are in beats, so they scale with it).
pub fn set_warp_bpm(c: &mut Clip, bpm: f64) -> f64 {
    let bpm = clamp_tempo(bpm);
    // (no tempo yet: the one asked for, as it will be kept - a 10 asked for is 20)
    let old = if c.warp_bpm > 0.0 { c.warp_bpm } else { bpm };
    let k = bpm / old;
    scale_clip_time(c, k);
    // (the warp markers' beats move with the clip; the seconds of audio they pin stay)
    for m in c.warp_markers.iter_mut() {
        m[0] *= k;
    }
    c.warp_bpm = bpm;
    k
}

/// Stretches a clip's own timeline by `k`: its length, loop start, start and end markers, and
/// its envelopes' points (an unlinked envelope's own loop too) - so loop and markers stay where
/// the notes or the audio are. The notes themselves are the caller's (all, or a selection).
pub fn scale_clip_time(c: &mut Clip, k: f64) {
    c.length *= k;
    c.loop_start *= k;
    c.start_marker *= k;
    c.end_marker *= k;
    for l in c.envelopes.iter_mut() {
        for p in l.points.iter_mut() {
            p.beat *= k;
        }
        l.unlinked *= k;
    }
}

/// Duplicate Loop: the loop's notes - from the loop start - copied after it, and the clip made
/// longer by the loop's span; an intro before the loop start isn't played again inside the loop.
pub fn duplicate_loop(c: &mut Clip) {
    let l = c.length;
    // the part that plays: the loop (its start to the loop end), or - Loop off - Start to the
    // End marker. (#663's fix moved the End marker on by a span that was the whole clip, so
    // the part past the End, never heard, came to play between the two halves - #751)
    let (a, e) = if c.looping {
        (c.loop_start.clamp(0.0, l), l)
    } else {
        (clip_start(c), clip_end(c))
    };
    let span = e - a;
    if span <= 1e-9 {
        return;
    }
    // its notes again right after it, and what lay after it moved on by as much - past the End
    // it stays unheard
    let copy: Vec<Note> = c.notes.iter().filter(|n| n.start >= a && n.start < e).map(|n| Note { start: n.start + span, ..*n }).collect();
    for n in c.notes.iter_mut() {
        if n.start >= e {
            n.start += span;
        } else {
            // (one held past the end was cut there on each pass: it rang on over the second half -
            // #1462)
            n.cut_to(e - n.start);
        }
    }
    c.notes.extend(copy);
    c.length = l.max(e) + span;
    // (a clip that doesn't loop stops at its End marker: moved on with the copy, or the new half
    // never played - #663)
    if !c.looping && c.end_marker > 0.0 {
        c.end_marker = e + span;
    }
    // linked envelopes repeat in the new half, as the notes do (they held their last value);
    // their points after the part move on with it. Each new point is noted with the beat of the
    // lane it stands for, and every bend is then taken from the lane as it was (`rebend`): a
    // bent segment the loop end or the copy cuts keeps its shape (#981)
    for env in c.envelopes.iter_mut().filter(|env| env.unlinked <= 0.0 && !env.points.is_empty()) {
        let (from, to) = (env.value_at(a), env.value_at(e));
        let at_start = env.points.iter().any(|p| (p.beat - a).abs() < 1e-9);
        let mut new: Vec<AutoPoint> = vec![];
        let mut orig: Vec<f64> = vec![];
        let mut put = |p: AutoPoint, o: f64| {
            new.push(p);
            orig.push(o);
        };
        for p in env.points.iter().filter(|p| p.beat < e - 1e-9) {
            put(*p, p.beat);
        }
        put(AutoPoint { beat: e, value: to, curve: 0.0 }, e);
        if !at_start {
            put(AutoPoint { beat: e, value: from, curve: 0.0 }, a);
        }
        for p in env.points.iter().filter(|p| p.beat >= a - 1e-9 && p.beat < e - 1e-9) {
            put(AutoPoint { beat: p.beat + span, ..*p }, p.beat);
        }
        put(AutoPoint { beat: e + span, value: to, curve: 0.0 }, e);
        for p in env.points.iter().filter(|p| p.beat > e + 1e-9) {
            put(AutoPoint { beat: p.beat + span, ..*p }, p.beat);
        }
        env.rebend(&mut new, &orig);
        env.points = new;
    }
}

/// A key and scale (`Song::key_scale`): cheap to copy, for scale checks drawn every frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyScale {
    pub key: u8,
    pub scale: u8,
}

impl KeyScale {
    /// The nearest pitch in this key and scale (the lower one on a tie).
    pub fn snap(&self, pitch: i32) -> u8 {
        let p = pitch.clamp(0, 127);
        if self.has(p as u8) {
            return p as u8;
        }
        for d in 1..12 {
            if p + d <= 127 && self.has((p + d) as u8) {
                if p - d >= 0 && self.has((p - d) as u8) {
                    return (p - d) as u8;
                }
                return (p + d) as u8;
            }
            if p - d >= 0 && self.has((p - d) as u8) {
                return (p - d) as u8;
            }
        }
        p as u8
    }

    /// Whether `pitch` belongs to this key and scale.
    pub fn has(&self, pitch: u8) -> bool {
        let steps = SCALES.get(self.scale as usize).map(|s| s.1).unwrap_or(&[]);
        let rel = (pitch as i32 - self.key as i32).rem_euclid(12) as u8;
        steps.contains(&rel)
    }
}

/// Clip `c` made `len` beats long - in what it plays too: a clip that doesn't loop and has an
/// End marker stops at the new length (the marker moves there). Every change of how long a
/// clip is goes through here: setting `length` alone left such a clip stopping at its old End
/// marker, the notes after it never heard (#841).
pub fn set_clip_len(c: &mut Clip, len: f64) {
    c.length = len;
    if !c.looping && c.end_marker > 0.0 {
        c.end_marker = len;
    }
}

/// Where what a clip plays ends: at the loop's end, or - for one that doesn't loop - at its End
/// marker, when it has one. That can lie before the loop's end or past it.
pub fn clip_end(c: &Clip) -> f64 {
    if c.looping || c.end_marker <= 0.0 { c.length.max(0.0625) } else { c.end_marker.max(0.0625) }
}

/// Where a clip's play begins: at its Start marker, held a little before `clip_end` - so past the
/// loop's length in a clip that doesn't loop and ends later than that (#1484).
pub fn clip_start(c: &Clip) -> f64 {
    c.start_marker.clamp(0.0, clip_end(c) - 0.0625)
}

/// The part of a clip that plays, for the tools that move its notes: one that was heard stays heard.
/// A note that starts at the clip's end, or before what each pass plays, never sounds (#1445, #1454,
/// #1483).
#[derive(Clone, Copy, Debug)]
pub struct PlaySpan {
    looping: bool,
    start: f64,
    loop_start: f64,
    end: f64,
}

impl PlaySpan {
    pub fn of(c: &Clip) -> Self {
        let end = clip_end(c);
        Self { looping: c.looping, start: clip_start(c), loop_start: if c.looping { c.loop_start.clamp(0.0, end - 0.0625) } else { 0.0 }, end }
    }

    /// The first beat that plays with what is at `at` (the loop; before it, the way in from the Start
    /// marker), or None when nothing at `at` plays.
    fn from(&self, at: f64) -> Option<f64> {
        let e = 1e-9;
        if at >= self.end {
            None
        } else if self.looping && at >= self.loop_start - e {
            Some(self.loop_start)
        } else {
            (at >= self.start - e).then_some(self.start)
        }
    }

    /// Where a note at `was` goes when it is moved to `to`: past the end, round to the loop's start,
    /// as the next pass comes in there, or - in a clip that doesn't loop - just inside it; before what
    /// plays with it, at its first beat. A note that wasn't heard goes where it is sent.
    pub fn keep(&self, was: f64, to: f64) -> f64 {
        let Some(from) = self.from(was) else { return to.max(0.0) };
        if to < self.end - 1e-9 {
            return to.max(from);
        }
        if self.looping {
            self.loop_start + (to - self.end).max(0.0).rem_euclid(self.end - self.loop_start)
        } else {
            was.max(self.end - 1.0 / 32.0)
        }
    }

    /// Whether a note at `at` would play with one at `with`.
    pub fn plays_with(&self, at: f64, with: f64) -> bool {
        self.from(with).is_none_or(|from| at >= from)
    }

    /// `at`, no later than the clip's end.
    pub fn until(&self, at: f64) -> f64 {
        at.min(self.end)
    }
}

/// Whether a control is a knob (so a mapping's Min and Max mean something).
pub fn target_has_range(t: MapTarget) -> bool {
    matches!(t, MapTarget::DeviceParam(..) | MapTarget::Volume(_) | MapTarget::Pan(_) | MapTarget::Send(..))
}

/// A mapping's Min and Max (0..1 of the knob's travel); a track's volume goes up to 0 dB unless
/// set otherwise.
pub fn target_range(t: MapTarget, lo: Option<f32>, hi: Option<f32>) -> (f32, f32) {
    let dflt_hi = match t {
        MapTarget::Volume(_) => {
            let tr = Track::new(0, "", TrackKind::Audio, [0, 0, 0]);
            AutoTarget::Volume.current_norm(&tr).unwrap_or(1.0)
        }
        _ => 1.0,
    };
    (lo.unwrap_or(0.0), hi.unwrap_or(dflt_hi))
}

/// What on a MIDI controller works a control: a knob or fader (CC) or a pad or key (note),
/// each with its channel (0-15).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum MidiSource {
    Cc { ch: u8, num: u8 },
    Note { ch: u8, note: u8 },
}

impl MidiSource {
    /// "CC 21", "Note 36" (with the channel in front when it is not 1: "2/CC 21").
    pub fn label(&self) -> String {
        let (ch, s) = match self {
            MidiSource::Cc { ch, num } => (*ch, format!("CC {num}")),
            MidiSource::Note { ch, note } => (*ch, format!("Note {note}")),
        };
        if ch == 0 { s } else { format!("{}/{s}", ch + 1) }
    }
}

/// MIDI Map mode's assignments: a controller's knob, fader, pad or key and the control it
/// works. A knob sets a knob anywhere between Min and Max; a pad or key works a button.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MidiMapping {
    pub src: MidiSource,
    pub target: MapTarget,
    #[serde(default)]
    pub lo: Option<f32>,
    #[serde(default)]
    pub hi: Option<f32>,
}

impl MidiMapping {
    pub fn range(&self) -> (f32, f32) {
        target_range(self.target, self.lo, self.hi)
    }
}

fn def_groove_amount() -> f32 {
    1.0
}

/// One groove in the Groove Pool, with the original's per-groove settings: Base (the grid
/// notes are pulled to), Quantize, Timing, Random and Velocity (each 0..1).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PoolGroove {
    pub groove: crate::library::GrooveFile,
    pub base: f64,
    pub quantize: f32,
    pub timing: f32,
    pub random: f32,
    pub velocity: f32,
}

impl PoolGroove {
    pub fn new(groove: crate::library::GrooveFile) -> Self {
        let base = groove.grid;
        Self { groove, base, quantize: 0.0, timing: 1.0, random: 0.0, velocity: 0.0 }
    }
}

/// Notes as they sound with a pool groove: pulled toward the Base grid by Quantize, moved to the
/// groove's timing by Timing, given the groove's loudness by Velocity, and nudged by Random
/// (the same nudge every time, so a loop plays the same on each pass); Global Amount scales
/// Timing, Random and Velocity. Each note stays in what the clip plays (`PlaySpan`): one pulled onto
/// the loop's end, or before its start, was silent on every pass (#1454).
pub fn groove_notes(c: &Clip, pg: &PoolGroove, global: f32) -> Vec<Note> {
    let notes = &c.notes;
    let mut out = notes.to_vec();
    let base = pg.base.max(1.0 / 32.0);
    for n in out.iter_mut() {
        let q = (n.start / base).round() * base;
        n.start += (q - n.start) * pg.quantize.clamp(0.0, 1.0) as f64;
    }
    let g = global.clamp(0.0, 1.3);
    crate::library::apply_groove(&pg.groove, &mut out, (pg.timing * g).clamp(0.0, 1.3) as f64, (pg.velocity * g).clamp(0.0, 1.0));
    if pg.random > 0.0 {
        for (i, n) in out.iter_mut().enumerate() {
            // a fixed pseudo-random number per note, from its place, pitch and order
            let mut h = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((n.pitch as u64) << 32) ^ (notes[i].start * 960.0) as u64;
            h ^= h >> 29;
            h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            h ^= h >> 32;
            let r = (h % 10_000) as f64 / 10_000.0 - 0.5;
            n.start = (n.start + r * base * 0.5 * (pg.random * g) as f64).max(0.0);
        }
    }
    let span = PlaySpan::of(c);
    for (n, was) in out.iter_mut().zip(notes) {
        n.start = span.keep(was.start, n.start);
    }
    out
}

/// The Song as it plays: every clip that has a pool groove gets its grooved notes.
pub fn grooved(song: &Song) -> Song {
    let mut s = song.clone();
    if s.groove_pool.is_empty() {
        return s;
    }
    let pool = s.groove_pool.clone();
    let amt = s.groove_amount;
    let fix = |c: &mut Clip| {
        if let Some(pg) = c.groove.and_then(|g| pool.get(g)) {
            if !c.notes.is_empty() {
                c.notes = groove_notes(c, pg, amt);
            }
            // a warped audio clip follows the groove's timing: each grid step of its audio
            // plays as far early or late as the groove says
            if c.audio.is_some() && c.warp && pg.groove.grid > 0.0 && !pg.groove.timing.is_empty() {
                let k = (pg.timing * amt.clamp(0.0, 1.3)).clamp(0.0, 1.3) as f64;
                let g = pg.groove.grid;
                c.audio_groove = Some((g, pg.groove.timing.iter().map(|t| (t * k).clamp(-g * 0.45, g * 0.45)).collect()));
            }
        }
    };
    for t in s.tracks.iter_mut() {
        for c in t.slots.iter_mut().flatten() {
            fix(c);
        }
        for a in t.arrangement.iter_mut() {
            fix(&mut a.clip);
        }
    }
    // (applied: the copy keeps no pool, so grooving it again - the engine rebuilt from its own
    // copy when the output's rate changes - changes nothing; the engine never reads the pool)
    s.groove_pool.clear();
    s
}

/// A built-in swing groove (name, grid, swing %) as a groove file: every second step late.
pub fn swing_groove(name: &str, grid: f64, pct: f64) -> crate::library::GrooveFile {
    crate::library::GrooveFile {
        format: "ablecraft-groove".into(),
        version: 1,
        name: name.into(),
        grid,
        length: grid * 2.0,
        timing: vec![0.0, (pct - 50.0) / 50.0 * grid],
        velocity: vec![-1.0, -1.0],
    }
}

fn def_monitor() -> u8 {
    1
}

impl Track {
    /// Ungroup: the rack at `di` gives way to its devices, chain after chain - only when the
    /// result keeps the chain rules (one instrument at most; instruments and MIDI effects only on
    /// a MIDI track, in their order). Ok with a note when the chains' mix or the rack's macros were lost; Err,
    /// the track unchanged, with why not.
    pub fn ungroup_rack(&mut self, di: usize) -> Result<Option<String>, String> {
        let Some(rk) = self.devices.get(di).filter(|d| d.is_rack()) else { return Err("That isn't a rack.".into()) };
        let inside: Vec<&Device> = rk.chains.iter().flat_map(|c| c.devices.iter()).collect();
        let insts = inside.iter().filter(|x| x.is_instrument()).count() + self.devices.iter().enumerate().filter(|(k, x)| *k != di && x.is_instrument()).count();
        let notes = inside.iter().any(|x| x.role() != DeviceRole::Other);
        if insts > 1 {
            return Err("Ungroup would put more than one instrument on the track, where only the last would be heard: the rack stays.".into());
        }
        if notes && self.kind != TrackKind::Midi {
            return Err("The rack holds an instrument or MIDI effects, which work only on a MIDI track: the rack stays.".into());
        }
        // (the chain's order kept too - MIDI effects, then the instrument, then the effects on
        // sound: a MIDI effect landing after the instrument changes no note - #664)
        let rank = |x: &Device| match x.role() {
            DeviceRole::MidiEffect => 0,
            DeviceRole::Instrument => 1,
            DeviceRole::Other => 2,
        };
        let sorted = |o: &[u8]| o.windows(2).all(|w| w[0] <= w[1]);
        let mut order: Vec<u8> = self.devices.iter().map(rank).collect();
        order.remove(di);
        // (judged only when the rest of the track keeps the order: an odd one from a file isn't
        // this rack's doing)
        let was_kept = sorted(&order);
        order.splice(di..di, inside.iter().map(|x| rank(x)));
        if was_kept && !sorted(&order) {
            return Err("Ungroup would put a MIDI effect after the instrument, or an effect before it, where it would work differently: the rack stays.".into());
        }
        let rk = self.devices.remove(di);
        // (what aimed at the rack itself - its macros' lanes and envelopes, a modulator on it -
        // goes with it; its chains' devices keep their ids, and what aims at them - #748)
        forget_devices(self, &[rk.uid]);
        let mixed = rk.chains.iter().any(|c| c.vol_db != 0.0 || c.pan != 0.0 || c.mute) || !rk.macro_maps.is_empty();
        // (said too: chains side by side become one after another, and their zones go - #615)
        let parallel = rk.chains.iter().filter(|c| !c.devices.is_empty()).count() > 1;
        let zoned = rk.chains.iter().any(|c| c.solo || c.key_lo != 0 || c.key_hi != 127 || c.vel_lo > 1 || c.vel_hi != 127 || c.sel_lo != 0 || c.sel_hi != 127);
        // (a rack that is off leaves its devices off: the track would suddenly play through them
        // - #1132)
        for (k, mut dv) in rk.chains.into_iter().flat_map(|c| c.devices).enumerate() {
            dv.on &= rk.on;
            self.devices.insert(di + k, dv);
        }
        let mut lost: Vec<&str> = Vec::new();
        if !rk.on {
            lost.push("the rack was off, so its devices are off");
        }
        if parallel {
            lost.push("the chains played side by side and now play one after another, which changes the sound");
        }
        if mixed {
            lost.push("the chains' volume, pan and mute and the rack's macros are gone");
        }
        if zoned {
            lost.push("the chains' solo and their key, velocity and Chain Select zones are gone");
        }
        Ok((!lost.is_empty()).then(|| format!("Ungrouped: {} (Undo brings the rack back).", lost.join("; "))))
    }

    /// Puts `d` into this track's chain by the rules the interface keeps everywhere: an
    /// instrument only on a MIDI track, taking the place of the one there (and of `also`, the
    /// engine's instruments not known as such here), after the MIDI effects; a MIDI effect only
    /// on a MIDI track, after the other MIDI effects (before the instrument); anything else at
    /// `at` (or the end). A frozen track takes nothing: Unfreeze would drop it. Returns where it
    /// went, or why not - in words for the person or an assistant.
    pub fn put_device(&mut self, d: Device, at: Option<usize>, also: &[u64]) -> Result<usize, String> {
        if self.frozen.is_some() {
            return Err(format!("{} is frozen: unfreeze it to change its devices.", self.name));
        }
        let name = d.display_name();
        match d.role() {
            DeviceRole::Instrument => {
                if self.kind != TrackKind::Midi {
                    return Err(format!("{name} is an instrument: it goes on a MIDI track."));
                }
                // (what aimed at the instrument replaced goes with it - its lanes, envelopes and
                // modulator targets stayed, aimed at no device, and moved a later one given its
                // id - #747, as #721 for the device view)
                let gone: Vec<u64> = self.devices.iter().filter(|x| x.is_instrument() || also.contains(&x.uid)).flat_map(device_uids_deep).collect();
                self.devices.retain(|x| !x.is_instrument() && !also.contains(&x.uid));
                forget_devices(self, &gone);
            }
            DeviceRole::MidiEffect => {
                if self.kind != TrackKind::Midi {
                    return Err(format!("{name} is a MIDI effect: it goes on a MIDI track."));
                }
            }
            DeviceRole::Other => {}
        }
        let i = place_in_chain(&self.devices, d.role(), at);
        self.devices.insert(i, d);
        Ok(i)
    }

    /// Device `from` moved to place `to` in the chain, as the app lets one move: the chain stays
    /// MIDI effects, then the instrument, then audio effects (`Device::chain_rank`); refused (the
    /// chain as it was) otherwise. The device drag, Move Left/Right and the fuzz all keep this one
    /// rule - the torture run moved devices anywhere (#867, #938).
    pub fn move_device(&mut self, from: usize, to: usize) -> Result<usize, &'static str> {
        if from >= self.devices.len() || to >= self.devices.len() {
            return Err("The device can't move: it is at the end of the chain already.");
        }
        // (how many pairs stand the wrong way round: a chain saved with a rack of MIDI effects after
        // the instrument, where it could be moved before #1721, still lets its others be moved)
        let wrong = |devs: &[Device]| devs.iter().enumerate().map(|(i, a)| devs[i + 1..].iter().filter(|b| a.chain_rank() > b.chain_rank()).count()).sum::<usize>();
        let before = wrong(&self.devices);
        let d = self.devices.remove(from);
        self.devices.insert(to, d);
        if wrong(&self.devices) <= before {
            Ok(to)
        } else {
            let d = self.devices.remove(to);
            self.devices.insert(from, d);
            Err("The device can't move there: MIDI effects come before the instrument, audio effects after it.")
        }
    }

    pub fn new(uid: u64, name: &str, kind: TrackKind, color: [u8; 3]) -> Self {
        Self {
            is_group: false,
            group: None,
            group_folded: false,
            frozen: None,
            freeze_rules: 0,
            info: String::new(),
            uid,
            name: name.into(),
            color,
            kind,
            devices: vec![],
            volume_db: 0.0,
            pan: 0.0,
            delay_ms: 0.0,
            tuning: String::new(),
            tuning_scale: vec![],
            takes: vec![],
            show_takes: false,
            split_pan: false,
            pan_l: -1.0,
            pan_r: 1.0,
            mute: false,
            solo: false,
            arm: false,
            sends: vec![],
            xfade: 0,
            send_pre: false,
            input: String::new(),
            in_ch: 0,
            output: String::new(),
            out_ch: 0,
            auto: vec![],
            slots: vec![],
            no_stop: vec![],
            arrangement: vec![],
            monitor: 1,
            col_w: 0.0,
            chains_open: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub name: String,
    #[serde(default)]
    pub tempo: Option<f64>,
    /// A time signature the Set switches to when the scene launches.
    #[serde(default)]
    pub sig: Option<(u32, u32)>,
    /// Which scene this is while AbleCraft runs (not saved; from the clip ids' counter): a
    /// selected slot - empty or not - stays in its row when scenes are added or removed above.
    #[serde(skip, default = "new_clip_id")]
    pub id: u64,
}

impl Scene {
    /// A new scene named `name`, with no tempo or signature of its own.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), tempo: None, sig: None, id: new_clip_id() }
    }
}

/// The Main Out menus' name for a 5.1 mix.
pub const SURROUND_OUT: &str = "5.1 (1-6)";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Song {
    /// Key Map mode's assignments: a computer key and the control it works.
    #[serde(default)]
    pub key_maps: Vec<KeyMapping>,
    /// Options > Delay Compensation: tracks whose devices hold the sound back (look-ahead,
    /// spectral effects, plug-ins) are lined up again with the rest of the mix (on by default).
    #[serde(default = "yes")]
    pub delay_comp: bool,
    /// The Set's tuning (a name from `TUNINGS`; empty = equal temperament), pitched from the
    /// Set's key.
    #[serde(default)]
    pub tuning: String,
    /// A tuning loaded from a file: its twelve distances from equal temperament (cents), kept
    /// in the Set so it plays the same without the file. Empty for the built-in tunings.
    #[serde(default)]
    pub tuning_cents: Vec<f32>,
    /// A tuning with any number of notes per octave (from a Scala file): each note's pitch
    /// above the key in cents, the last being the repeat interval (usually the octave).
    /// Takes over from the twelve-note tunings when set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tuning_scale: Vec<f32>,
    /// MIDI Map mode's assignments.
    #[serde(default)]
    pub midi_maps: Vec<MidiMapping>,
    /// The Groove Pool: the grooves clips in this Set can play with, each with its settings.
    #[serde(default)]
    pub groove_pool: Vec<PoolGroove>,
    /// The Groove Pool's Global Amount (0..1.3): scales every groove's timing, random and
    /// velocity at once.
    #[serde(default = "def_groove_amount")]
    pub groove_amount: f32,
    /// The Main track's Solo/Cue switch: in Cue mode the tracks' Solo buttons become cue
    /// (headphone) buttons that don't silence the rest of the mix.
    #[serde(default)]
    pub cue_mode: bool,
    /// The Main track's cue (preview) volume in dB: how loud browser previews play.
    #[serde(default)]
    pub cue_db: f32,
    /// Where the crossfader stands (0 = A, 1 = B). It was the window's, not the Set's: another
    /// Set opened with it at one side was partly silent (#1294).
    #[serde(default = "half")]
    pub xfader: f32,
    /// The sound card output pairs (0 = 1/2, 1 = 3/4...) the cue (headphones: browser
    /// previews, the metronome and cued tracks) and the main mix play through. When they
    /// differ, the cue has its own pair; when they match, it all plays through Main.
    #[serde(default)]
    pub cue_out: u8,
    #[serde(default)]
    pub main_out: u8,
    /// Main Out 5.1 (`SURROUND_OUT` in the Main Out menus): the Set is mixed for six speakers (L R C LFE Ls Rs) - tracks with a
    /// Surround Panner are placed around the room; the rest play from the front pair
    #[serde(default)]
    pub surround: bool,
    /// Which range the tempo lane's values stand for (`TEMPO_LANE`): an older file's are
    /// converted when it is opened (`Song::opened` - #1136)
    #[serde(default)]
    tempo_lane: u8,
    pub tempo: f64,
    pub sig_num: u32,
    pub sig_den: u32,
    /// Time signature changes along the arrangement (sorted by beat).
    #[serde(default)]
    pub sig_changes: Vec<SigChange>,
    pub tracks: Vec<Track>,
    pub returns: Vec<Track>,
    pub master: Track,
    pub scenes: Vec<Scene>,
    pub loop_start: f64,
    pub loop_len: f64,
    pub loop_on: bool,
    pub next_uid: u64,
    /// Launch quantization in beats (0 = none).
    pub quant: f64,
    #[serde(default)]
    pub locators: Vec<Locator>,
    /// Musical key: root note offset from C (0..11).
    #[serde(default)]
    pub key: u8,
    /// Scale index into [`SCALES`].
    #[serde(default)]
    pub scale: u8,
    /// Scale awareness on/off (the purple control-bar toggle).
    #[serde(default = "yes")]
    pub scale_on: bool,
}

/// Whether a track's name is one it was given with its number ("3 Audio", "2 MIDI"), not one the
/// person typed ("Room Audio" - #1375).
pub fn is_default_name(name: &str) -> bool {
    name.split_once(' ').is_some_and(|(n, kind)| n.parse::<u32>().is_ok() && matches!(kind, "Audio" | "MIDI"))
}

/// Which track a UI action means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackRef {
    Track(usize),
    Return(usize),
    Master,
}

/// The folder Locate Missing Samples looks in beside the Places: the sample's own, only when it
/// is on this computer - a network folder a Set names is never trusted, so it can't make Windows
/// send the person's sign-in there (#262).
pub(crate) fn own_folder(path: &str) -> std::path::PathBuf {
    std::path::Path::new(path).parent().filter(|p| !crate::library::is_network_path(p)).map(|p| p.to_path_buf()).unwrap_or_default()
}

/// The sample's own folder is looked in only when it is on this computer (#262).
#[cfg(test)]
mod own_folder_tests {
    #[test]
    fn a_network_folder_is_never_looked_in() {
        // (network paths are a Windows thing: elsewhere "//attacker/share" is a local folder)
        if cfg!(windows) {
            assert_eq!(super::own_folder(r"\\attacker\share\kick.wav"), std::path::PathBuf::new());
            assert_eq!(super::own_folder("//attacker/share/kick.wav"), std::path::PathBuf::new());
        }
        let local = std::env::temp_dir().join("kick.wav");
        assert_eq!(super::own_folder(&local.to_string_lossy()), std::env::temp_dir());
    }
}

/// A MIDI To of `t` kept with the numbers Linux gave its port is named without them (#1522).
pub(crate) fn plain_port(t: &mut Track) {
    if t.kind == TrackKind::Midi {
        t.output = crate::midi_in::port_name(&t.output).to_string();
    }
}

impl Song {
    /// A Set as read from its file, brought up to date: a tempo lane saved when its range was
    /// 60 to 240 BPM keeps its tempos (and its ramps: both ranges are even in octaves - #1136).
    pub fn opened(mut self) -> Self {
        if self.tempo_lane < TEMPO_LANE {
            for p in self.master.auto.iter_mut().filter(|l| l.target == AutoTarget::Tempo).flat_map(|l| l.points.iter_mut()) {
                p.value = tempo_to_norm(120.0 * 2f64.powf(p.value.clamp(0.0, 1.0) as f64 * 2.0 - 1.0));
            }
        }
        self.tempo_lane = TEMPO_LANE;
        for t in &mut self.tracks {
            plain_port(t);
            if let Some(f) = t.frozen.as_deref_mut() {
                plain_port(f);
            }
        }
        // (a MIDI track frozen before Freeze put its Monitor to Auto: In is for its keyboard, and
        // the audio track it is while frozen played the sound card's input. Once: set to In by
        // hand since, it stays so - #1495)
        for t in &mut self.tracks {
            if t.freeze_rules == 0 && t.frozen.as_deref().is_some_and(|f| f.kind != t.kind) {
                t.freeze_rules = 1;
                if t.monitor == 0 {
                    t.monitor = 1;
                }
            }
        }
        self
    }

    pub fn empty() -> Self {
        let mut s = Self {
            key_maps: vec![],
            delay_comp: true,
            tuning: String::new(),
            tuning_cents: vec![],
            tuning_scale: vec![],
            midi_maps: vec![],
            groove_pool: vec![],
            groove_amount: 1.0,
            cue_mode: false,
            cue_db: 0.0,
            xfader: 0.5,
            cue_out: 0,
            main_out: 0,
            surround: false,
            tempo_lane: TEMPO_LANE,
            tempo: 120.0,
            sig_num: 4,
            sig_den: 4,
            sig_changes: vec![],
            tracks: vec![],
            returns: vec![],
            master: Track::new(1, "Main", TrackKind::Master, [200, 200, 200]),
            scenes: (1..=8).map(|i| Scene::new(format!("{i}"))).collect(),
            loop_start: 0.0,
            loop_len: 16.0,
            loop_on: false,
            next_uid: 2,
            quant: 4.0,
            locators: vec![],
            key: 0,
            scale: 0,
            scale_on: true,
        };
        let a = s.uid();
        let mut ra = Track::new(a, "A Reverb", TrackKind::Return, CLIP_COLORS[11]);
        ra.devices.push(s.device("room_reverb").map(|mut d| {
            d.set("mix", 100.0);
            d
        }).unwrap_or_else(|| unreachable_device(a)));
        let b = s.uid();
        let mut rb = Track::new(b, "B Delay", TrackKind::Return, CLIP_COLORS[10]);
        if let Some(mut d) = s.device("mod_delay") {
            d.set("mix", 100.0);
            d.set("time", 375.0);
            rb.devices.push(d);
        }
        s.returns.push(ra);
        s.returns.push(rb);
        s.fix();
        s
    }

    /// The Set a new document starts with, like the original: two MIDI and two audio tracks,
    /// two returns (reverb, delay), eight empty scenes and nothing loaded.
    /// Its colours are a scheme picked at random, never the one the last new Set had.
    pub fn default_set() -> Self {
        Self::default_set_with(random_scheme())
    }

    /// The new Set with the colour scheme `seed` picks (see [`set_color_scheme`]).
    pub fn default_set_with(seed: u64) -> Self {
        let mut s = Self::empty();
        let scheme = set_color_scheme(seed);
        for (i, k) in [TrackKind::Midi, TrackKind::Midi, TrackKind::Audio, TrackKind::Audio].into_iter().enumerate() {
            s.add_track(k, i);
            s.tracks[i].color = scheme[i];
        }
        // like the original's (the person's picture): the two audio tracks take one input
        // channel each: the first input 1, the second input 2 (checked on the person's
        // running copy and pictures)
        s.tracks[2].in_ch = 1;
        s.tracks[3].in_ch = 2;
        for (k, r) in s.returns.iter_mut().enumerate() {
            r.color = scheme[4 + k.min(1)];
        }
        s.master.color = scheme[6];
        s
    }

    /// Gives every device in `ds` - inside racks and kit returns too, at any depth - a new id,
    /// and points modulators among them at the new ids. Returns the (old, new) pairs, for the
    /// lanes that point at them (`remap_lanes`). For a copy of a track, chain or device: the
    /// copy is its own, not a second name for the original's devices.
    pub fn renew_device_ids(&mut self, ds: &mut [Device]) -> Vec<(u64, u64)> {
        self.renew_device_ids_as(ds, &[])
    }

    /// `renew_device_ids`, a device that is in `known` - another view of the same devices, renewed
    /// before - getting the new id it has there. The pairs returned hold those too.
    fn renew_device_ids_as(&mut self, ds: &mut [Device], known: &[(u64, u64)]) -> Vec<(u64, u64)> {
        let mut map = known.to_vec();
        each_device(ds, &mut |d| {
            let new = known.iter().find(|m| m.0 == d.uid).map_or_else(|| self.uid(), |m| m.1);
            map.push((d.uid, new));
            d.uid = new;
        });
        retarget_mods(ds, &map);
        map
    }

    /// A copied track's devices get new ids, its lanes and clip envelopes following - and the
    /// same for a frozen track's kept original, so Unfreeze on the copy brings back devices of
    /// its own, not the source track's; a Surround Panner, in both, gets one new id: Unfreeze
    /// knows it by that (#1544). `from` is the id of the track it was copied from (`t`
    /// already has its new one): a modulator on the track's own volume or pan names its track,
    /// so it follows to the copy (#662).
    pub fn renew_copy_ids(&mut self, t: &mut Track, from: u64) {
        let own = [(from, t.uid)];
        let map = self.renew_device_ids(&mut t.devices);
        retarget_mods(&mut t.devices, &own);
        remap_track(t, &map);
        if let Some(fz) = t.frozen.as_deref_mut() {
            fz.uid = t.uid;
            let map = self.renew_device_ids_as(&mut fz.devices, &map);
            retarget_mods(&mut fz.devices, &own);
            remap_track(fz, &map);
        }
    }

    pub fn uid(&mut self) -> u64 {
        // (`fix` keeps ids far below the top, so this never wraps round to one in use)
        self.next_uid = self.next_uid.saturating_add(1);
        self.next_uid
    }

    /// The groups track `i` sits in, nearest first (a guard stops a bad file's loop).
    pub fn ancestors(&self, i: usize) -> Vec<u64> {
        let mut out = Vec::new();
        let mut cur = self.tracks.get(i).and_then(|t| t.group);
        while let Some(g) = cur {
            if out.contains(&g) || out.len() > 64 {
                break;
            }
            let Some(gt) = self.tracks.iter().find(|t| t.uid == g && t.is_group) else { break };
            out.push(g);
            cur = gt.group;
        }
        out
    }

    /// The tracks of `picks` that aren't inside another picked group (a group stands for its
    /// tracks), in the Set's order.
    pub fn outermost(&self, picks: &[usize]) -> Vec<usize> {
        let mut v: Vec<usize> = picks.iter().copied().filter(|&i| i < self.tracks.len()).collect();
        v.sort_unstable();
        v.dedup();
        let groups: Vec<u64> = v.iter().filter(|&&i| self.tracks[i].is_group).map(|&i| self.tracks[i].uid).collect();
        v.retain(|&i| !self.ancestors(i).iter().any(|g| groups.contains(g)));
        v
    }

    /// Track `i` with everything inside it when it is a group (in their order): what Cut, Copy
    /// and Duplicate take of a group.
    pub fn track_block(&self, i: usize) -> Vec<Track> {
        let Some(t) = self.tracks.get(i) else { return vec![] };
        let mut out = vec![t.clone()];
        if t.is_group {
            out.extend(self.descendants(t.uid).into_iter().map(|k| self.tracks[k].clone()));
        }
        out
    }

    /// Puts a copy of `block` (from `track_block`) in at `at`: every track and device a new id,
    /// the tracks inside pointing at their copied group, the first one in group `root_group`.
    /// Returns how many tracks went in.
    pub fn insert_track_block(&mut self, at: usize, block: Vec<Track>, root_group: Option<u64>) -> usize {
        self.moving_tracks(|s| s.insert_block_there(at, block, root_group))
    }

    fn insert_block_there(&mut self, at: usize, block: Vec<Track>, root_group: Option<u64>) -> usize {
        let map: Vec<(u64, u64)> = block.iter().map(|t| (t.uid, self.uid())).collect();
        let to = |u: u64| map.iter().find(|m| m.0 == u).map(|m| m.1);
        let n = block.len();
        let at = at.min(self.tracks.len());
        // (a sidechain keyed from a track inside the block keys from its copy, at any rack depth)
        let keys = |ds: &mut [Device]| {
            each_device(ds, &mut |d| {
                if let Some(n) = d.sidechain.and_then(to) {
                    d.sidechain = Some(n);
                }
            });
        };
        for (k, mut t) in block.into_iter().enumerate() {
            let from = t.uid;
            t.uid = to(t.uid).unwrap_or(t.uid);
            t.group = if k == 0 { root_group } else { t.group.and_then(to).or(root_group) };
            keys(&mut t.devices);
            // (what a frozen track keeps for Unfreeze too - #1126)
            if let Some(fz) = t.frozen.as_deref_mut() {
                keys(&mut fz.devices);
            }
            self.renew_copy_ids(&mut t, from);
            t.fresh_clip_ids();
            self.tracks.insert(at + k, t);
        }
        self.fix();
        n
    }

    /// Moves track `from` - a group with everything inside it - to where track `onto` is: before
    /// it when moving left, after the whole of it (a group with its tracks) when moving right. It
    /// joins the group `onto` sits in, so groups stay whole runs. False when nothing moves (onto
    /// a track inside the moved group, or the same place).
    pub fn move_track_block(&mut self, from: usize, onto: usize) -> bool {
        self.moving_tracks(|s| s.move_block_there(from, onto))
    }

    fn move_block_there(&mut self, from: usize, onto: usize) -> bool {
        let n = self.tracks.len();
        if from >= n || onto >= n || from == onto {
            return false;
        }
        let uid = self.tracks[from].uid;
        let mut block = vec![from];
        if self.tracks[from].is_group {
            block.extend(self.descendants(uid));
        }
        block.sort_unstable();
        block.dedup();
        if block.contains(&onto) {
            return false;
        }
        let onto_uid = self.tracks[onto].uid;
        let right = onto > from;
        let mut moved: Vec<Track> = block.iter().rev().map(|&i| self.tracks.remove(i)).collect();
        moved.reverse();
        let Some(oi) = self.tracks.iter().position(|t| t.uid == onto_uid) else { return false };
        let at = if right {
            let last = if self.tracks[oi].is_group { self.descendants(onto_uid).into_iter().max().unwrap_or(oi) } else { oi };
            last + 1
        } else {
            oi
        };
        moved[0].group = self.tracks[oi].group;
        for (k, t) in moved.into_iter().enumerate() {
            self.tracks.insert((at + k).min(self.tracks.len()), t);
        }
        self.fix();
        true
    }

    /// Every track inside group `uid`, at any depth, in track order.
    pub fn descendants(&self, uid: u64) -> Vec<usize> {
        (0..self.tracks.len()).filter(|&i| self.ancestors(i).contains(&uid)).collect()
    }

    /// Who is heard while something is soloed: for each track, whether its own output plays,
    /// and for each return, whether it plays. With nothing soloed (or Solo used as Cue) all play.
    /// A soloed track plays with everything its sound goes through - its groups, the tracks its
    /// Audio To leads to - and, for a group, the tracks inside it: only the soloed track itself
    /// played, so soloing a track in a group (or a group) silenced it (#756). The returns play
    /// while tracks are soloed; a soloed return plays alone among the returns, and the tracks'
    /// own outputs go quiet while their sends to it keep feeding it: it lit up and changed
    /// nothing (#757).
    pub fn solo_heard(&self) -> (Vec<bool>, Vec<bool>) {
        let n = self.tracks.len();
        let rets: Vec<bool> = self.returns.iter().map(|r| r.solo).collect();
        let any_track = self.tracks.iter().any(|t| t.solo);
        let any_ret = rets.iter().any(|s| *s);
        if self.cue_mode || !(any_track || any_ret) {
            return (vec![true; n], vec![true; self.returns.len()]);
        }
        let mut heard = vec![false; n];
        if any_track {
            let plan = routing_plan(self);
            // (itself and what is inside it, then where each one's sound goes - a group, a track
            // it sends Audio To - or its notes: the track it sends MIDI To, and those taking MIDI
            // From it, whose instrument plays them - #1127 - and on from there)
            let mut next: Vec<usize> = (0..n).filter(|&k| self.tracks[k].solo).flat_map(|s| self.descendants(self.tracks[s].uid).into_iter().chain([s])).collect();
            while let Some(k) = next.pop() {
                if std::mem::replace(&mut heard[k], true) {
                    continue;
                }
                next.extend(plan.audio_to[k].into_iter().chain(plan.midi_to[k]));
                next.extend((0..n).filter(|&i| plan.midi_from[i] == Some(k)));
            }
        }
        let rets = if any_ret { rets } else { vec![true; self.returns.len()] };
        (heard, rets)
    }

    /// Group Tracks: the tracks `sel` (and everything inside the groups among them) go into a new
    /// group track, put where the first of them was, the rest following it in their order. When
    /// they all sat in the same group, the new group goes inside that one. Returns its index.
    pub fn group_tracks(&mut self, sel: &[usize]) -> Option<usize> {
        self.moving_tracks(|s| s.group_these(sel))
    }

    fn group_these(&mut self, sel: &[usize]) -> Option<usize> {
        let mut sel: Vec<usize> = sel.iter().copied().filter(|&i| i < self.tracks.len()).collect();
        sel.sort_unstable();
        sel.dedup();
        if sel.is_empty() {
            return None;
        }
        let sel_uids: Vec<u64> = sel.iter().map(|&i| self.tracks[i].uid).collect();
        // the outermost picks: those not already inside another picked group
        let top: Vec<usize> = sel.iter().copied().filter(|&i| !self.ancestors(i).iter().any(|a| sel_uids.contains(a))).collect();
        let mut moving: Vec<usize> = Vec::new();
        for &i in &top {
            moving.push(i);
            if self.tracks[i].is_group {
                moving.extend(self.descendants(self.tracks[i].uid));
            }
        }
        moving.sort_unstable();
        moving.dedup();
        // the new group goes into the nearest group all the picks share (none: the top level)
        let chain0 = self.ancestors(top[0]);
        let others: Vec<Vec<u64>> = top[1..].iter().map(|&i| self.ancestors(i)).collect();
        let shared = chain0.iter().position(|g| others.iter().all(|c| c.contains(g)));
        let parent = shared.map(|k| chain0[k]);
        // (when the first pick sits deeper than that, the new group goes after the whole of the
        // group holding it there - not into the middle of it, which would split it)
        let depth = shared.unwrap_or(chain0.len());
        let outer = if depth > 0 { chain0.get(depth - 1).copied() } else { None };
        let top_uids: Vec<u64> = top.iter().map(|&i| self.tracks[i].uid).collect();
        let color = self.tracks[top[0]].color;
        let first = moving[0];
        let uid = self.uid();
        let mut g = Track::new(uid, "", TrackKind::Audio, color);
        g.is_group = true;
        g.monitor = 0;
        g.input = "No Input".into();
        g.group = parent;
        let mut moved: Vec<Track> = moving.iter().rev().map(|&i| self.tracks.remove(i)).collect();
        moved.reverse();
        for t in &mut moved {
            if top_uids.contains(&t.uid) {
                t.group = Some(uid);
            }
        }
        let at = match outer {
            Some(gu) => {
                let gi = self.tracks.iter().position(|t| t.uid == gu);
                self.descendants(gu).into_iter().max().or(gi).map_or(first, |k| k + 1)
            }
            None => first,
        }
        .min(self.tracks.len());
        // (named for its place, as every new track is: counted by the groups, two could end up
        // with one name - #1461)
        g.name = format!("{} Group", at + 1);
        self.tracks.insert(at, g);
        for (k, t) in moved.into_iter().enumerate() {
            self.tracks.insert(at + 1 + k, t);
        }
        self.fix();
        Some(at)
    }

    /// Ungroup: group track `gi` goes; what was inside it moves up into the group it sat in.
    pub fn ungroup(&mut self, gi: usize) -> bool {
        self.moving_tracks(|s| s.ungroup_there(gi))
    }

    fn ungroup_there(&mut self, gi: usize) -> bool {
        let Some((uid, parent)) = self.tracks.get(gi).filter(|t| t.is_group).map(|t| (t.uid, t.group)) else { return false };
        for t in &mut self.tracks {
            if t.group == Some(uid) {
                t.group = parent;
            }
        }
        self.tracks.remove(gi);
        self.fix();
        true
    }

    /// Puts track `ti` (with everything inside it, if it is a group) into group `gid`, or takes
    /// it out with None. It moves to the end of the group it joins (or just after the group it
    /// leaves). A group can't go inside itself or one of its own groups. Returns its new index.
    pub fn set_group(&mut self, ti: usize, gid: Option<u64>) -> Option<usize> {
        self.moving_tracks(|s| s.set_group_there(ti, gid))
    }

    fn set_group_there(&mut self, ti: usize, gid: Option<u64>) -> Option<usize> {
        let t = self.tracks.get(ti)?;
        let (uid, old, is_group) = (t.uid, t.group, t.is_group);
        if old == gid {
            return Some(ti);
        }
        let inside = if is_group { self.descendants(uid) } else { Vec::new() };
        if let Some(g) = gid
            && (g == uid || inside.iter().any(|&d| self.tracks[d].uid == g) || !self.tracks.iter().any(|o| o.uid == g && o.is_group)) {
                return None;
            }
        // leaving towards the outside (out of the group, or into one of its own groups)?
        let leaving = old.is_some_and(|o| gid.is_none() || self.tracks.iter().position(|x| x.uid == o).is_some_and(|oi| self.ancestors(oi).contains(&gid.unwrap_or(0))));
        // (leaving, it goes after the outermost group it leaves - the one just inside where it
        // goes - so that group's members stay in one run: after the group it was in, it split an
        // outer group's run - #921)
        let chain = self.ancestors(ti);
        let outer_left = match gid {
            None => chain.last().copied(),
            Some(g) => chain.iter().position(|&a| a == g).and_then(|p| p.checked_sub(1)).map(|p| chain[p]),
        };
        let mut block = vec![ti];
        block.extend(inside);
        block.sort_unstable();
        let mut moved: Vec<Track> = block.iter().rev().map(|&i| self.tracks.remove(i)).collect();
        moved.reverse();
        for m in &mut moved {
            if m.uid == uid {
                m.group = gid;
            }
        }
        let anchor = if leaving { outer_left.or(old) } else { gid };
        let at = match anchor.and_then(|a| self.tracks.iter().position(|x| x.uid == a)) {
            Some(ai) => self.descendants(self.tracks[ai].uid).into_iter().max().unwrap_or(ai) + 1,
            None => ti.min(self.tracks.len()),
        };
        for (k, m) in moved.into_iter().enumerate() {
            self.tracks.insert(at + k, m);
        }
        self.fix();
        self.tracks.iter().position(|x| x.uid == uid)
    }

    pub fn device(&mut self, kind: &str) -> Option<Device> {
        let id = self.uid();
        Device::new(id, kind)
    }

    pub fn bar_len(&self) -> f64 {
        self.sig_num as f64 * 4.0 / self.sig_den.max(1) as f64
    }

    /// A clip's bar length in beats: its own time signature, or the Set's.
    pub fn clip_bar_len(&self, c: &Clip) -> f64 {
        match c.sig {
            Some((n, d)) => (n.max(1) as f64 * 4.0 / d.max(1) as f64).max(0.0625),
            None => self.bar_len(),
        }
    }

    /// The bar that `beat` falls in, with the time signature changes: (bar index from 0, the
    /// bar's first beat, its length in beats).
    pub fn bar_info(&self, beat: f64) -> (i64, f64, f64) {
        bar_at(self.bar_len(), &self.sig_changes, beat)
    }

    /// `beat` in bars from 0, as the ruler counts them, the time signature changes with it: 2.5 is
    /// the middle of the third bar.
    pub fn bar_of(&self, beat: f64) -> f64 {
        let (idx, start, len) = self.bar_info(beat);
        idx as f64 + (beat - start) / len
    }

    /// The beat where bar `bar` (from 0, a part of one too) begins: `bar_of` the other way round.
    pub fn bar_beat(&self, bar: f64) -> f64 {
        beat_at(self.bar_len(), &self.sig_changes, bar)
    }

    /// `beat` as the bar, the beat in it and the sixteenth in that, each from 0, as the ruler counts
    /// (`widgets::bbs_parts` says how it is rounded).
    pub fn bbs(&self, beat: f64) -> (i64, i64, i64) {
        let ticks = craft_midi::PPQ as f64;
        let beat = if beat.is_finite() { (beat.max(0.0) * ticks).round() / ticks } else { 0.0 };
        let (bar, start, len) = self.bar_info(beat);
        let (over, beats, six) = crate::widgets::bbs_parts(beat - start, len);
        (bar + over, beats, six)
    }

    /// The arrangement's grid lines for a grid of `grid` beats, to snap to: whole bars from the
    /// length of the Set's first bar on.
    pub fn grid_lines(&self, grid: f64) -> GridLines {
        let bar = self.bar_len();
        GridLines { bars: (grid >= bar - 1e-9).then(|| (grid / bar).round().max(1.0) as i64), ..self.note_lines(grid) }
    }

    /// The lines of a note value of `grid` beats, however long the Set's first bar is: a half note in
    /// a Set that begins in 2/4 is half a bar once it is in 4/4 (#1550).
    pub fn note_lines(&self, grid: f64) -> GridLines {
        GridLines { grid, bars: None, bar: self.bar_len(), sigs: self.sig_changes.clone() }
    }

    /// The arrangement's bar lines.
    pub fn bar_lines(&self) -> GridLines {
        self.grid_lines(self.bar_len())
    }

    /// The time signature in force at `beat` (see the test below).
    pub fn sig_at(&self, beat: f64) -> (u32, u32) {
        self.sig_changes.iter().rev().find(|c| c.beat <= beat + 1e-9).map(|c| (c.num, c.den)).unwrap_or((self.sig_num, self.sig_den))
    }

    /// Adds (or replaces) a time signature change at the bar line at or before `beat`, keeping
    /// the current signature there; returns the bar line used.
    pub fn add_sig_change(&mut self, beat: f64) -> f64 {
        let (_, start, _) = self.bar_info(beat.max(0.0));
        let (num, den) = self.sig_at(start);
        self.sig_changes.retain(|c| (c.beat - start).abs() > 1e-6);
        self.sig_changes.push(SigChange { beat: start, num, den });
        self.sig_changes.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        start
    }

    /// The scale's name, safe against a bad index.
    pub fn scale_name(&self) -> &'static str {
        SCALES.get(self.scale as usize).map(|s| s.0).unwrap_or("Major")
    }

    /// Whether `pitch` belongs to the song's key and scale.
    pub fn in_scale(&self, pitch: u8) -> bool {
        self.key_scale().has(pitch)
    }

    /// The Set's key and scale on their own: what scale checks need, without the whole Set.
    pub fn key_scale(&self) -> KeyScale {
        KeyScale { key: self.key, scale: self.scale }
    }

    /// Every clip in the Set has an id of its own (`Clip::id`): a copy made anywhere (duplicate,
    /// paste, a pasted track, a Ctrl-drag, stems, a cut) that still shares one gets a new id -
    /// the one met later, in track, scene and Arrangement order. (The usual copies are given new
    /// ids where they are made; this catches the rest.) Scenes and take lanes have theirs likewise, also
    /// in a Set just opened, whose lanes come without (#1809).
    pub fn unique_clip_ids(&mut self) {
        let mut seen = std::collections::HashSet::new();
        // (scenes too: a duplicated scene is a scene of its own)
        for sc in self.scenes.iter_mut() {
            if !seen.insert(sc.id) {
                sc.id = new_clip_id();
                seen.insert(sc.id);
            }
        }
        for t in self.tracks.iter_mut() {
            for c in t.clips_mut() {
                if !seen.insert(c.id) {
                    c.id = new_clip_id();
                    seen.insert(c.id);
                }
            }
            for l in &mut t.takes {
                if l.id == 0 || !seen.insert(l.id) {
                    l.id = new_clip_id();
                    seen.insert(l.id);
                }
            }
        }
    }

    /// Keeps slots and sends in step with scenes and returns.
    pub fn fix(&mut self) {
        self.unique_clip_ids();
        // (a track that can't be armed isn't, whatever a file says: it shows no button to
        // disarm it - #1140)
        for t in &mut self.tracks {
            t.arm &= t.can_arm();
        }
        let r = self.returns.len();
        // every device, inside racks and kit returns at any depth, on every track (the Main
        // track too): drum kits from before every note had a pad get their pads moved, and
        // devices saved before a control was added get its default (the panel reads every
        // control; a short list crashed it); and the largest id in use
        fn devices(ds: &mut [Device], top: &mut u64) {
            each_device(ds, &mut |d| {
                *top = (*top).max(d.uid);
                migrate_kit_pads(d);
                d.fill_params();
            });
        }
        // automation lanes and clip envelopes: finite points, in order (dragging a point between
        // neighbours out of order would panic, and a NaN beat breaks every lookup)
        let mut top = 0u64;
        for t in self.all_tracks_mut() {
            top = top.max(t.uid);
            devices(&mut t.devices, &mut top);
            // (and a frozen track's kept original: Unfreeze brings its ids back)
            if let Some(fz) = t.frozen.as_deref_mut() {
                top = top.max(fz.uid);
                devices(&mut fz.devices, &mut top);
            }
            // (a Send lane for a return that isn't there drives nothing)
            every_lane_list(t, &mut |lanes| lanes.retain(|l| !matches!(l.target, AutoTarget::Send(k) if k >= r)));
        }
        // (ids handed out next are past every one in use: a Set from elsewhere could say less)
        self.next_uid = self.next_uid.max(top);
        self.fix_set_wide();
    }

    /// The cleanup that reads every note and point (`fix` runs on every edit, every frame of a
    /// drag; this runs when a Set comes in and after an edit is done): automation lanes and
    /// clip envelopes finite and in order, and clip, note and timeline lengths the editors can
    /// draw.
    pub fn sanitize(&mut self) -> bool {
        /// A tuning's pitches lie within ten octaves of its key (`library::parse_scala_scale`).
        const MAX_CENTS: f32 = 12_000.0;
        // (whether anything was repaired: the caller hands the engine the Set again only then)
        let mut changed = false;
        fn tidy_lanes(lanes: &mut [AutoLane], changed: &mut bool) {
            for l in lanes {
                held(&mut l.unlinked, 0.0, MAX_BEATS, 0.0, changed);
                // (a value is a share of its control's range: a Volume point of 1000 from a file
                // was 75,930 dB, an infinite level - #1124)
                for p in &mut l.points {
                    if p.beat.is_finite() {
                        held(&mut p.beat, 0.0, MAX_BEATS, 0.0, changed);
                    }
                    if p.value.is_finite() {
                        held32(&mut p.value, 0.0, 1.0, 0.0, changed);
                    }
                    held32(&mut p.curve, -1.0, 1.0, 0.0, changed);
                }
                let n = l.points.len();
                l.points.retain(|p| p.beat.is_finite() && p.value.is_finite());
                *changed |= l.points.len() != n;
                if !l.points.is_sorted_by(|a, b| a.beat <= b.beat) {
                    l.points.sort_by(|a, b| a.beat.total_cmp(&b.beat));
                    *changed = true;
                }
            }
        }
        fn held(v: &mut f64, lo: f64, hi: f64, or: f64, changed: &mut bool) {
            let w = if v.is_finite() { v.clamp(lo, hi) } else { or };
            if w != *v {
                *v = w;
                *changed = true;
            }
        }
        /// One track tidied, and the original a frozen track keeps for Unfreeze the same way
        /// (it was never looked at: Unfreeze brought back whatever the file held - #854).
        fn tidy_track(t: &mut Track, changed: &mut bool) {
            tidy_lanes(&mut t.auto, changed);
            // (its mixer strip within what its controls reach: an infinite level from a file went
            // straight into the mix - #1124)
            held32(&mut t.volume_db, -70.0, 6.0, 0.0, changed);
            for v in [&mut t.pan, &mut t.pan_l, &mut t.pan_r] {
                held32(v, -1.0, 1.0, 0.0, changed);
            }
            for v in &mut t.sends {
                held32(v, 0.0, 1.0, 0.0, changed);
            }
            let most = crate::engine::MAX_TRACK_DELAY_MS;
            held32(&mut t.delay_ms, -most, most, 0.0, changed);
            for v in &mut t.tuning_scale {
                held32(v, -MAX_CENTS, MAX_CENTS, 0.0, changed);
            }
            for a in t.arrangement.iter_mut().chain(t.takes.iter_mut().flat_map(|l| l.clips.iter_mut())) {
                held(&mut a.start, 0.0, MAX_BEATS, 0.0, changed);
                // (a piece cut shorter than a sixteenth of a beat stays that short: stretched, it
                // lay over the one cut from it - #1384)
                if a.len <= 0.0 {
                    a.len = 1.0 / 16.0;
                    *changed = true;
                }
                held(&mut a.len, 1e-6, MAX_BEATS, 4.0, changed);
                // (where it plays from, its fades and their levels: a level of -3 from a file
                // turned the sound over three times louder - #854)
                for v in [&mut a.offset, &mut a.fade_in, &mut a.fade_out] {
                    held(v, 0.0, MAX_BEATS, 0.0, changed);
                }
                held(&mut a.fade_in_from, 0.0, 1.0, 0.0, changed);
                held(&mut a.fade_out_to, 0.0, 1.0, 0.0, changed);
            }
            for c in t.clips_mut() {
                tidy_lanes(&mut c.envelopes, changed);
                // (warp markers finite, within reach, and in order: a stretch between two huge
                // ones divides infinity by infinity)
                let n = c.warp_markers.len();
                c.warp_markers.retain(|m| m.iter().all(|v| v.is_finite() && v.abs() <= MAX_BEATS));
                *changed |= c.warp_markers.len() != n;
                if !c.warp_markers.is_sorted_by(|a, b| a[0] <= b[0]) {
                    c.warp_markers.sort_by(|a, b| a[0].total_cmp(&b[0]));
                    *changed = true;
                }
                // (a length and notes the editors can draw: a note or clip a million times too
                // long froze them - from a file, an import or an assistant)
                held(&mut c.length, 1.0 / 16.0, MAX_BEATS, 4.0, changed);
                // (its level, pitch and warp tempo within what the clip panel and the importers
                // set: a gain of 1000 dB made infinite samples and NaN in every effect after it -
                // #854)
                held32(&mut c.gain_db, -70.0, 24.0, 0.0, changed);
                held32(&mut c.transpose, -48.0, 48.0, 0.0, changed);
                held32(&mut c.detune, -50.0, 50.0, 0.0, changed);
                held(&mut c.warp_bpm, 0.0, 999.0, 0.0, changed);
                if let Some(q) = &mut c.launch_quant {
                    held(q, 0.0, MAX_QUANT, 4.0, changed);
                }
                for v in [&mut c.loop_start, &mut c.start_marker, &mut c.end_marker] {
                    held(v, 0.0, MAX_BEATS, 0.0, changed);
                }
                let n = c.notes.len();
                c.notes.retain(|n| n.start.is_finite() && n.len.is_finite() && n.len > 0.0 && (0.0..=MAX_BEATS).contains(&n.start));
                *changed |= c.notes.len() != n;
                for n in c.notes.iter_mut().filter(|n| n.len > MAX_BEATS) {
                    n.len = MAX_BEATS;
                    *changed = true;
                }
                // (a pitch past 127 - from a damaged file - would index past the 128-entry
                // tables the MIDI effects keep)
                for n in &mut c.notes {
                    if n.pitch > 127 || n.vel > 127 {
                        (n.pitch, n.vel) = (n.pitch.min(127), n.vel.min(127));
                        *changed = true;
                    }
                    held32(&mut n.prob, 0.0, 1.0, 1.0, changed);
                    if n.expr.n != [0; 3] {
                        *changed |= n.expr.tidy();
                    }
                }
            }
            // every device, inside racks at any depth: settings and sample zones within range
            each_device(&mut t.devices, &mut |d| {
                // (a setting that isn't a number, or past its range, gets its default or its
                // nearest end: `clamp` alone keeps NaN)
                if let Some(info) = d.info() {
                    for (v, pi) in d.params.iter_mut().zip(info.params.iter()) {
                        let w = if v.is_finite() { pi.clamp(*v) } else { pi.default };
                        if w != *v {
                            *v = w;
                            *changed = true;
                        }
                    }
                }
                for z in d.zones.iter_mut() {
                    // (as wide as the importers make them: a SoundFont zone keeps the rest of
                    // an out-of-range root key in its tune, and zones go down to -120 dB)
                    for (v, lo, hi) in [(&mut z.gain_db, -144.0, 24.0), (&mut z.tune, -12_700.0, 12_700.0), (&mut z.pan, -1.0, 1.0), (&mut z.track, -1200.0, 1200.0)] {
                        held32(v, lo, hi, 0.0, changed);
                    }
                    // (frame places no sample reaches: one past 2^40 overflowed on its way to
                    // the audio thread, and the wrong part played - #770)
                    for f in [&mut z.start, &mut z.end, &mut z.loop_start] {
                        if *f > MAX_ZONE_FRAME {
                            *f = MAX_ZONE_FRAME;
                            *changed = true;
                        }
                    }
                }
                // (a kit has a pad for each note: one past them was shown in the Chain Mixer, and
                // moving its fader ended the program - #1464)
                let n = d.pads.len() + d.pad_mix.len();
                d.pads.truncate(crate::fx::KIT_PADS);
                d.pad_mix.truncate(crate::fx::KIT_PADS);
                *changed |= d.pads.len() + d.pad_mix.len() != n;
                // (the pads' and chains' own levels - #1124)
                for m in &mut d.pad_mix {
                    held32(&mut m.vol, -70.0, 12.0, 0.0, changed);
                    held32(&mut m.pan, -1.0, 1.0, 0.0, changed);
                    held32(&mut m.tune, -48.0, 48.0, 0.0, changed);
                    for v in &mut m.sends {
                        held32(v, 0.0, 1.0, 0.0, changed);
                    }
                }
                // (its macros: how far each mapping goes, and the values kept with a variation)
                for m in &mut d.macro_maps {
                    held32(&mut m.lo, 0.0, 1.0, 0.0, changed);
                    held32(&mut m.hi, 0.0, 1.0, 1.0, changed);
                }
                for v in d.macro_vars.iter_mut().flat_map(|m| &mut m.1) {
                    held32(v, 0.0, 127.0, 0.0, changed);
                }
                for c in d.chains.iter_mut().chain(d.kit_returns.iter_mut()) {
                    held32(&mut c.vol_db, -70.0, 6.0, 0.0, changed);
                    held32(&mut c.pan, -1.0, 1.0, 0.0, changed);
                }
            });
            if let Some(fz) = t.frozen.as_deref_mut() {
                tidy_track(fz, changed);
            }
        }
        for t in self.all_tracks_mut() {
            tidy_track(t, &mut changed);
        }
        // the Set's own values: its loop, cue level, tunings, scene tempos and grooves (#1124)
        held(&mut self.loop_start, 0.0, MAX_BEATS, 0.0, &mut changed);
        // (a locator at beat 1e300 put the playhead where a block's length no longer moves it, and
        // signature changes there ran the bar count over - #1460)
        for beat in self.locators.iter_mut().map(|l| &mut l.beat).chain(self.sig_changes.iter_mut().map(|c| &mut c.beat)) {
            held(beat, 0.0, MAX_BEATS, 0.0, &mut changed);
        }
        // (the engine counts a launch's bars one by one: 4e12 beats from a file stopped the sound
        // and then the window - #1254)
        held(&mut self.quant, 0.0, MAX_QUANT, 4.0, &mut changed);
        held(&mut self.loop_len, 0.0, MAX_BEATS, 16.0, &mut changed);
        held32(&mut self.cue_db, -70.0, 6.0, 0.0, &mut changed);
        held32(&mut self.xfader, 0.0, 1.0, 0.5, &mut changed);
        for v in self.tuning_cents.iter_mut().chain(&mut self.tuning_scale) {
            held32(v, -MAX_CENTS, MAX_CENTS, 0.0, &mut changed);
        }
        // (a knob mapped up to 1e39 of its way gave a volume that is no number, and that reached the
        // mix - #1389)
        let ranges = self.key_maps.iter_mut().map(|m| (&mut m.lo, &mut m.hi)).chain(self.midi_maps.iter_mut().map(|m| (&mut m.lo, &mut m.hi)));
        for (lo, hi) in ranges {
            for (v, or) in [(lo, 0.0), (hi, 1.0)] {
                if let Some(v) = v {
                    held32(v, 0.0, 1.0, or, &mut changed);
                }
            }
        }
        for t in self.scenes.iter_mut().filter_map(|s| s.tempo.as_mut()) {
            held(t, *TEMPO.start(), *TEMPO.end(), 120.0, &mut changed);
        }
        held32(&mut self.groove_amount, 0.0, 1.3, 1.0, &mut changed);
        for g in &mut self.groove_pool {
            held(&mut g.base, 1.0 / 32.0, 64.0, 0.25, &mut changed);
            held(&mut g.groove.grid, 0.0, 64.0, 0.25, &mut changed);
            for v in [&mut g.quantize, &mut g.random, &mut g.velocity] {
                held32(v, 0.0, 1.0, 0.0, &mut changed);
            }
            held32(&mut g.timing, 0.0, 1.3, 1.0, &mut changed);
            for v in &mut g.groove.timing {
                held(v, -64.0, 64.0, 0.0, &mut changed);
            }
            for v in &mut g.groove.velocity {
                held32(v, -1.0, 1.0, -1.0, &mut changed);
            }
        }
        self.fix();
        changed
    }

    /// The Set-wide values `fix` repairs.
    fn fix_set_wide(&mut self) {
        let (n, r) = (self.scenes.len(), self.returns.len());
        // a tempo and time signature every beat calculation can use
        if !self.tempo.is_finite() {
            self.tempo = 120.0;
        }
        self.tempo = clamp_tempo(self.tempo);
        let sig = |num: &mut u32, den: &mut u32| {
            *num = (*num).clamp(1, 99);
            *den = if den.is_power_of_two() { (*den).clamp(1, 64) } else { 4 };
        };
        sig(&mut self.sig_num, &mut self.sig_den);
        for s in self.sig_changes.iter_mut() {
            sig(&mut s.num, &mut s.den);
        }
        // (in order, one per beat: bars are counted from the first change on)
        tidy_sigs(&mut self.sig_changes);
        for t in &mut self.tracks {
            t.slots.resize(n, None);
            t.no_stop.resize(n, false);
            t.sends.resize(r, 0.0);
            // (a frozen track's kept original gets the new scenes' empty slots with it, never
            // cut: its slots were left short and the frozen track looked edited, put back with
            // a false notice - #1002)
            if let Some(fz) = t.frozen.as_deref_mut()
                && fz.slots.len() < n {
                    fz.slots.resize(n, None);
                }
        }
        for t in &mut self.returns {
            t.slots.clear();
            t.sends.resize(r, 0.0);
        }
        self.master.slots.clear();
        self.master.sends.clear();
    }

    pub fn track(&self, r: TrackRef) -> Option<&Track> {
        match r {
            TrackRef::Track(i) => self.tracks.get(i),
            TrackRef::Return(i) => self.returns.get(i),
            TrackRef::Master => Some(&self.master),
        }
    }
    pub fn track_mut(&mut self, r: TrackRef) -> Option<&mut Track> {
        match r {
            TrackRef::Track(i) => self.tracks.get_mut(i),
            TrackRef::Return(i) => self.returns.get_mut(i),
            TrackRef::Master => Some(&mut self.master),
        }
    }

    pub fn all_tracks(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().chain(self.returns.iter()).chain(std::iter::once(&self.master))
    }
    pub fn all_tracks_mut(&mut self) -> impl Iterator<Item = &mut Track> {
        self.tracks.iter_mut().chain(self.returns.iter_mut()).chain(std::iter::once(&mut self.master))
    }

    /// The device with id `uid`, wherever it is: on any track, a return or Main, in a rack's chain
    /// or a kit's return at any depth. What finds a device by its id does it here or with
    /// `find_device_mut` (mappings looked at the tracks' own devices alone, and stopped working
    /// once the device was grouped - #1469).
    pub fn find_device(&self, uid: u64) -> Option<&Device> {
        self.all_tracks().find_map(|t| find_device_deep(&t.devices, uid))
    }

    /// The track whose own chain device `uid` is in (not one in a rack), and its place there.
    pub fn chain_place(&self, uid: u64) -> Option<(TrackRef, usize)> {
        let refs = (0..self.tracks.len()).map(TrackRef::Track).chain((0..self.returns.len()).map(TrackRef::Return)).chain([TrackRef::Master]);
        refs.filter_map(|r| Some((r, self.track(r)?.devices.iter().position(|d| d.uid == uid)?))).next()
    }

    /// `find_device`, to change it.
    pub fn find_device_mut(&mut self, uid: u64) -> Option<&mut Device> {
        self.all_tracks_mut().find_map(|t| find_device_deep_mut(&mut t.devices, uid))
    }

    /// End of the last arrangement clip, in beats.
    pub fn arrangement_end(&self) -> f64 {
        self.tracks
            .iter()
            .flat_map(|t| t.arrangement.iter())
            .map(|c| c.start + c.len)
            .fold(0.0, f64::max)
    }

    pub fn add_track(&mut self, kind: TrackKind, at: usize) -> usize {
        self.moving_tracks(|s| s.add_track_there(kind, at))
    }

    /// Does `edit`, which puts in, takes out or moves tracks, and has the tracks still named by
    /// their number ("4 Audio" in the fourth place) named by the place they have after it. (Only a
    /// new or a deleted track did: grouping left the numbers behind, and a later track could get
    /// a name already there - #1461.)
    pub fn moving_tracks<R>(&mut self, edit: impl FnOnce(&mut Self) -> R) -> R {
        let numbered: Vec<(u64, usize)> = self.tracks.iter().enumerate().filter(|(i, t)| t.name.starts_with(&format!("{} ", i + 1))).map(|(i, t)| (t.uid, i)).collect();
        let r = edit(self);
        for (i, t) in self.tracks.iter_mut().enumerate() {
            if let Some(&(_, was)) = numbered.iter().find(|n| n.0 == t.uid).filter(|n| n.1 != i)
                && let Some(rest) = t.name.strip_prefix(&format!("{} ", was + 1))
            {
                t.name = format!("{} {rest}", i + 1);
            }
        }
        r
    }

    fn add_track_there(&mut self, kind: TrackKind, at: usize) -> usize {
        let uid = self.uid();
        let color = CLIP_COLORS[((uid % CLIP_COLORS.len() as u64) as usize * 5) % CLIP_COLORS.len()];
        let at = at.min(self.tracks.len());
        // the new track is named for the place it lands in
        let name = match kind {
            TrackKind::Audio => format!("{} Audio", at + 1),
            _ => format!("{} MIDI", at + 1),
        };
        let t = Track::new(uid, &name, kind, color);
        self.tracks.insert(at, t);
        self.fix();
        at
    }

    /// Deletes scene `s` (never the last one left): its row of slots on every track, a frozen
    /// track's kept copy included, the scene numbers after it, and everything that points at a
    /// scene row. False when nothing was deleted. (`App::delete_scene` and the edit fuzz both
    /// run this one routine - #629.)
    pub fn delete_scene(&mut self, s: usize) -> bool {
        if self.scenes.len() <= 1 || s >= self.scenes.len() {
            return false;
        }
        self.scenes.remove(s);
        self.renumber_scenes(s, -1);
        for t in &mut self.tracks {
            if s < t.slots.len() {
                t.slots.remove(s);
            }
            if let Some(fz) = t.frozen.as_deref_mut().filter(|fz| s < fz.slots.len()) {
                fz.slots.remove(s);
            }
            if s < t.no_stop.len() {
                t.no_stop.remove(s);
            }
        }
        let gone = s;
        self.remap_scene_rows(move |k| if k == gone { None } else if k > gone { Some(k - 1) } else { Some(k) });
        true
    }

    /// Scenes from row `from` on moved by `shift` rows (1 inserted above: 1; one deleted: -1):
    /// those still named by their old row number take the new one, as tracks named by their
    /// number do, so no stray number shows beside the row's own (#542).
    pub fn renumber_scenes(&mut self, from: usize, shift: i64) {
        for (i, sc) in self.scenes.iter_mut().enumerate().skip(from) {
            let old = i as i64 + 1 - shift;
            if old >= 1 && sc.name == old.to_string() {
                sc.name = (i + 1).to_string();
            }
        }
    }

    /// Keys and controllers mapped to a clip slot or a scene follow their row when scenes are
    /// inserted or deleted (`f`: a row's new number; None: the row went, and so do they).
    pub fn remap_scene_rows(&mut self, f: impl Fn(usize) -> Option<usize>) {
        let row = |t: &MapTarget| match t {
            MapTarget::Slot(_, s) | MapTarget::Scene(s) => Some(*s),
            _ => None,
        };
        self.key_maps.retain(|m| row(&m.target).is_none_or(|s| f(s).is_some()));
        self.midi_maps.retain(|m| row(&m.target).is_none_or(|s| f(s).is_some()));
        for t in self.key_maps.iter_mut().map(|m| &mut m.target).chain(self.midi_maps.iter_mut().map(|m| &mut m.target)) {
            if let MapTarget::Slot(_, s) | MapTarget::Scene(s) = t
                && let Some(n) = f(*s) {
                    *s = n;
                }
        }
        // a Jump follow action keeps its clip: to its new row, or none when that row went
        // (the clips in the Arrangement and the take lanes too, which may be put in a slot - #1806)
        for t in self.tracks.iter_mut() {
            t.each_clip_mut(&mut |c| c.follow_row(&f));
        }
    }

    /// Removes return `i`: every track's send to it (the returns' own too), the Send lanes and
    /// mappings that drive it; those to the returns after it move down one, so each keeps its
    /// own return.
    pub fn remove_return(&mut self, i: usize) {
        if i >= self.returns.len() {
            return;
        }
        self.returns.remove(i);
        for t in self.all_tracks_mut() {
            if i < t.sends.len() {
                t.sends.remove(i);
            }
            // (the track's lanes and its clips' envelopes - a frozen original's too)
            every_lane_list(t, &mut |lanes| {
                lanes.retain(|l| l.target != AutoTarget::Send(i));
                for l in lanes.iter_mut() {
                    if let AutoTarget::Send(k) = &mut l.target
                        && *k > i
                    {
                        *k -= 1;
                    }
                }
            });
        }
        let gone = |t: &MapTarget| matches!(t, MapTarget::Send(_, k) if *k as usize == i);
        self.key_maps.retain(|m| !gone(&m.target));
        self.midi_maps.retain(|m| !gone(&m.target));
        for t in self.key_maps.iter_mut().map(|m| &mut m.target).chain(self.midi_maps.iter_mut().map(|m| &mut m.target)) {
            if let MapTarget::Send(_, k) = t
                && *k as usize > i {
                    *k -= 1;
                }
        }
        self.fix();
    }

    pub fn add_return(&mut self) {
        let uid = self.uid();
        let letter = return_letter(self.returns.len());
        let mut t = Track::new(uid, &format!("{letter} Return"), TrackKind::Return, [160, 160, 180]);
        if let Some(mut d) = self.device("room_reverb") {
            d.set("mix", 100.0);
            t.devices.push(d);
        }
        self.returns.push(t);
        self.fix();
    }

    /// Every sample the Set refers to: clips in slots, on the timeline and in take lanes, the
    /// devices' samples, pads and zones - inside racks and kit returns too, at any depth - and
    /// the same inside a frozen track's kept original (for Unfreeze).
    pub fn audio_refs_mut(&mut self, f: &mut dyn FnMut(&mut AudioRef)) {
        for t in self.all_tracks_mut() {
            t.audio_refs_mut(f);
        }
    }

    /// Every sample the Set uses, with the name of the track it is on: clips (take lanes too),
    /// Sampler, Drum Kit and Multi Sampler samples at any depth of racks, and frozen tracks'
    /// kept originals (the File Manager's list; `audio_refs_mut` is the editing twin).
    pub fn audio_refs(&self) -> Vec<(&str, &AudioRef)> {
        fn devices<'a>(ds: &'a [Device], name: &'a str, out: &mut Vec<(&'a str, &'a AudioRef)>) {
            for d in ds {
                d.each_inside(&mut |d| {
                    out.extend(d.sample.iter().map(|a| (name, a)));
                    out.extend(d.pads.iter().flatten().map(|a| (name, a)));
                    out.extend(d.zones.iter().map(|z| (name, &z.sample)));
                });
            }
        }
        fn track<'a>(t: &'a Track, name: &'a str, out: &mut Vec<(&'a str, &'a AudioRef)>) {
            let clips = t.slots.iter().flatten().chain(t.arrangement.iter().map(|c| &c.clip)).chain(t.takes.iter().flat_map(|l| l.clips.iter().map(|c| &c.clip)));
            out.extend(clips.filter_map(|c| c.audio.as_ref()).map(|a| (name, a)));
            devices(&t.devices, name, out);
            if let Some(fz) = t.frozen.as_deref() {
                track(fz, name, out);
            }
        }
        let mut out = vec![];
        for t in self.all_tracks() {
            track(t, &t.name, &mut out);
        }
        out
    }

    /// Looks again for every sample the Set refers to but hasn't got (a Set opened from another
    /// program or computer), in `folders` (and their subfolders): by the end of its own path,
    /// then by its name. Returns how many were found and how many are still missing.
    pub fn relink_missing(&mut self, folders: &[std::path::PathBuf]) -> (usize, usize) {
        let mut found = 0;
        let mut missing = 0;
        self.audio_refs_mut(&mut |a: &mut AudioRef| {
            if a.data.is_some() || a.path.is_empty() {
                return;
            }
            let here = own_folder(&a.path);
            match crate::library::locate_sample(&Some(a.path.clone()), &None, &here, folders).and_then(|f| {
                let fs = f.to_string_lossy().to_string();
                load_audio(&fs).ok().map(|d| (fs, d))
            }) {
                Some((fs, d)) => {
                    a.path = fs;
                    a.data = Some(d);
                    found += 1;
                }
                None => missing += 1,
            }
        });
        (found, missing)
    }

    /// A sample named by its place beside the Set ("Samples/Kick.wav"), as in one made to be moved
    /// to any computer, gets its whole path when it is there in the Set's folder `home` (#1500).
    pub fn find_beside(&mut self, home: &std::path::Path) {
        self.audio_refs_mut(&mut |a: &mut AudioRef| {
            let p = std::path::Path::new(&a.path);
            if p.is_relative() && !p.has_root() && home.join(p).is_file() {
                a.path = home.components().chain(p.components()).collect::<std::path::PathBuf>().to_string_lossy().to_string();
            }
        });
    }

    /// The other way round: every sample inside `home` by its place in it, with `/` between
    /// folders on every computer.
    pub fn name_beside(&mut self, home: &std::path::Path) {
        self.audio_refs_mut(&mut |a: &mut AudioRef| {
            if let Ok(p) = std::path::Path::new(&a.path).strip_prefix(home) {
                a.path = p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            }
        });
    }

    /// Loads the audio of every sample the Set refers to (after opening a saved Set: the audio
    /// itself isn't in the file). A network path is only opened inside one of `roots` (the
    /// Set's own folder, the Places): a Set from anywhere can't make AbleCraft connect to
    /// another computer (`library::may_open`). Returns the errors.
    pub fn reload_audio(&mut self, roots: &[&std::path::Path]) -> Vec<String> {
        let mut errors = vec![];
        self.audio_refs_mut(&mut |a: &mut AudioRef| {
            if a.data.is_none() && !a.path.is_empty() {
                if !crate::library::may_open(std::path::Path::new(&a.path), roots) {
                    errors.push(format!("{}: a network path, not opened", a.path));
                    return;
                }
                match load_audio(&a.path) {
                    Ok(d) => a.data = Some(d),
                    Err(e) => errors.push(e),
                }
            }
        });
        errors
    }
}

// ------------------------------------------------------------------ time editing
// Cut/Copy/Paste/Duplicate/Delete Time work on a range of the timeline on every track at once:
// clips crossing the range edges are split, later clips, automation points and locators move.

/// One track's part of a `TimeChunk`: its uid, its clips, and each lane's points by target.
pub type ChunkTrack = (u64, Vec<ArrClip>, Vec<(AutoTarget, Vec<AutoPoint>)>);

/// One take lane's part of a `TimeChunk`: its clips and comped ranges (relative to the start).
pub type ChunkTake = (Vec<ArrClip>, Vec<(f64, f64)>, (u64, String));

/// Puts `v` in `x`; whether that changed it. A drag asks this every frame: held still, it is no
/// edit - no undo step, Redo kept (#978, #1166). So is a tempo set to what it is (#1273).
pub fn moved(x: &mut f64, v: f64) -> bool {
    let differs = (*x - v).abs() > 1e-9;
    if differs {
        *x = v;
    }
    differs
}

/// How long `c` plays from its start marker, once through: a clip that doesn't loop goes on to
/// its End marker (`clip_end`), whatever its loop length says.
pub fn once_len(c: &Clip) -> f64 {
    if c.looping {
        return c.length;
    }
    clip_end(c) - clip_start(c)
}

impl TimeChunk {
    /// Whether track `t` (its original, when it is frozen) is of the kind it was when it was copied.
    fn of_its_kind(&self, t: &Track) -> bool {
        self.from.iter().find(|f| f.0 == t.uid).is_none_or(|f| f.1 == t.original().kind)
    }

    /// Whether `t`, copied frozen and not frozen now, was Unfrozen: Flatten keeps the render. A MIDI
    /// track is one again then; an audio track has some device Flatten takes away, wherever it
    /// was moved, whatever was added or deleted since (#1042, #1545). One that had none sounds the
    /// same either way, and gets its own clips.
    fn unfrozen_since(&self, t: &Track) -> bool {
        self.from.iter().find(|f| f.0 == t.uid).is_some_and(|(_, kind, devs)| {
            t.kind == *kind && (*kind != TrackKind::Audio || devs.is_empty() || devs.iter().any(|&u| t.device_deep(u).is_some()))
        })
    }

    /// Its Send lanes, the clips' too, by the numbers `returns` (their ids now) have; those of a
    /// return that is gone go with it (#1458).
    fn sends_to(&mut self, returns: &[u64]) {
        let was = std::mem::take(&mut self.returns);
        if was != returns {
            for t in self.tracks.iter_mut().chain(self.frozen.iter_mut()) {
                t.2.retain_mut(|l| follow_return(&mut l.0, &was, returns));
            }
            for c in self.clips_mut() {
                c.clip.follow_returns(&was, returns);
            }
        }
        self.returns = returns.to_vec();
    }

    /// Every clip in it, take lanes and frozen tracks' kept ones too.
    pub fn clips_mut(&mut self) -> impl Iterator<Item = &mut ArrClip> {
        let lanes = self.tracks.iter_mut().chain(self.frozen.iter_mut()).flat_map(|t| t.1.iter_mut());
        lanes.chain(self.takes.iter_mut().flat_map(|t| t.1.iter_mut()).flat_map(|l| l.0.iter_mut()))
    }
}

/// A range of the arrangement taken out (or copied) of every track, for Paste Time.
#[derive(Clone, Debug)]
pub struct TimeChunk {
    pub len: f64,
    /// (track uid - the returns' and the Main track's too - clips with starts relative to the
    /// range start, and each automation lane's points by what the lane controls)
    pub tracks: Vec<ChunkTrack>,
    /// The frozen tracks' kept originals' part, by their track's uid (#749)
    pub frozen: Vec<ChunkTrack>,
    /// Every track's kind and the ids of the devices Flatten takes away (all but its Surround
    /// Panners) - a frozen one's original's -, by track uid: what `unfrozen_since` goes by; one of
    /// another kind was flattened since (#1457)
    pub from: Vec<(u64, TrackKind, Vec<u64>)>,
    /// The returns' ids, in their order: a Send lane says its return by number (#1458)
    pub returns: Vec<u64>,
    /// The range's time signature changes and locators (relative to its start)
    pub sigs: Vec<SigChange>,
    /// Each track's take lanes in the range: per lane, its clips and comped ranges (relative to
    /// the range start) and which lane it is, by its id and its name; by track uid
    pub takes: Vec<(u64, Vec<ChunkTake>)>,
    pub locators: Vec<Locator>,
}

/// A take lane: one recording pass (or a lane made with Insert Take Lane), its clips on the
/// track's timeline, and the ranges (beats) currently comped from it into the main lane.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct TakeLane {
    pub name: String,
    /// Which lane this is while AbleCraft runs (not saved), as `Scene::id`; 0 until `Song::unique_clip_ids`.
    #[serde(skip)]
    pub id: u64,
    #[serde(default)]
    pub clips: Vec<ArrClip>,
    #[serde(default)]
    pub comped: Vec<(f64, f64)>,
}

/// `ranges` without `[a, b)`; what is left of each range cut by it.
pub fn ranges_without(ranges: &[(f64, f64)], a: f64, b: f64) -> Vec<(f64, f64)> {
    let mut out = vec![];
    for &(s, e) in ranges {
        if e <= a || s >= b {
            out.push((s, e));
            continue;
        }
        if s < a {
            out.push((s, a));
        }
        if e > b {
            out.push((b, e));
        }
    }
    out
}

/// `ranges` with `[a, b)` added, touching and overlapping ranges joined, in order.
pub fn ranges_with(ranges: &[(f64, f64)], a: f64, b: f64) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = ranges.to_vec();
    v.push((a, b));
    v.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out: Vec<(f64, f64)> = vec![];
    for (s, e) in v {
        match out.last_mut() {
            Some(last) if s <= last.1 + 1e-9 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
}

impl Track {
    /// The track's clips: its slots', its lane's and its take lanes' (not what a frozen track
    /// keeps for Unfreeze: `each_clip_mut`).
    pub fn clips_mut(&mut self) -> impl Iterator<Item = &mut Clip> {
        let lanes = self.arrangement.iter_mut().chain(self.takes.iter_mut().flat_map(|l| l.clips.iter_mut()));
        self.slots.iter_mut().flatten().chain(lanes.map(|a| &mut a.clip))
    }

    /// Runs `f` on every clip the track holds, and on those a frozen track keeps for Unfreeze.
    pub fn each_clip_mut(&mut self, f: &mut dyn FnMut(&mut Clip)) {
        for c in self.clips_mut() {
            f(c);
        }
        if let Some(z) = self.frozen.as_deref_mut() {
            z.each_clip_mut(f);
        }
    }

    /// Its sends, and its and its clips' Send lanes, by the numbers the returns `now` have, of those of
    /// `was` when it was copied; those of a return that is gone go with it (#1804).
    pub fn follow_returns(&mut self, was: &[u64], now: &[u64]) {
        let set = std::mem::take(&mut self.sends);
        self.sends = now.iter().map(|r| was.iter().position(|w| w == r).and_then(|k| set.get(k)).copied().unwrap_or(0.0)).collect();
        every_lane_list(self, &mut |lanes| lanes.retain_mut(|l| follow_return(&mut l.target, was, now)));
    }

    /// Gives every clip on the track a new id (`Clip::id`): for a copy of a track, whose
    /// clips are new clips.
    pub fn fresh_clip_ids(&mut self) {
        for c in self.clips_mut() {
            c.id = new_clip_id();
        }
    }

    /// A new, empty take lane at the bottom ("Take N"); its index. The lanes show.
    pub fn new_take_lane(&mut self) -> usize {
        // (one past the highest number there: by how many there are, one came twice once another
        // lane was deleted - #1711)
        let n = self.takes.iter().filter_map(|l| l.name.strip_prefix("Take ")?.trim().parse::<u32>().ok()).max().unwrap_or(0).saturating_add(1);
        self.takes.push(TakeLane { name: format!("Take {n}"), id: new_clip_id(), ..Default::default() });
        self.show_takes = true;
        self.takes.len() - 1
    }

    /// A frozen track as it was before: the kind, the clips, the devices and their automation that
    /// freezing replaced come back; what was changed since - the name, colour, group, routing,
    /// mixer and its automation - stays. So does what was done to its Surround Panners, which went
    /// on working while it was frozen (#1337): their settings and automation, and one taken off
    /// (#1471). One an older AbleCraft took away with the other devices comes back like them.
    /// False when it isn't frozen.
    pub fn unfreeze(&mut self) -> bool {
        let Some(orig) = self.frozen.take() else { return false };
        let mut orig = *orig;
        let rules = std::mem::take(&mut self.freeze_rules);
        if self.kind != orig.kind {
            // (its render, an audio clip, had Monitor put to Auto: `App::freeze_track` - #1467)
            self.monitor = orig.monitor;
        }
        self.kind = orig.kind;
        // each panner of the original with the live one it is: by its id, else - on a copy made
        // before both got one new id (#1544) - in their order
        let (live, old) = (self.panner_ids(), orig.panner_ids());
        let strays = |a: &[u64], b: &[u64]| a.iter().copied().filter(|u| !b.contains(u)).collect::<Vec<_>>();
        let (missing, unknown) = (strays(&old, &live), strays(&live, &old));
        let copied: Vec<(u64, u64)> = missing.iter().copied().zip(unknown).collect();
        each_device(&mut orig.devices, &mut |d| d.uid = copied.iter().find(|m| m.0 == d.uid).map_or(d.uid, |m| m.1));
        retarget_mods(&mut orig.devices, &copied);
        remap_track(&mut orig, &copied);
        if rules >= FREEZE_RULES || missing.len() < old.len() {
            let gone = missing[copied.len()..].to_vec();
            orig.devices.retain(|d| !gone.contains(&d.uid));
            forget_devices(&mut orig, &gone);
        }
        for d in &mut orig.devices {
            if let Some(l) = self.devices.iter().find(|l| l.uid == d.uid) {
                *d = l.clone();
            }
        }
        self.devices = orig.devices;
        self.arrangement = orig.arrangement;
        self.slots = orig.slots;
        let kept = |l: &AutoLane| !l.target.leaves_with_freeze(&live);
        self.auto.retain(kept);
        self.auto.extend(orig.auto.into_iter().filter(|l| !kept(l)));
        true
    }

    /// Every sample the track refers to, its kept original's too (`Song::audio_refs_mut`).
    pub(crate) fn audio_refs_mut(&mut self, f: &mut dyn FnMut(&mut AudioRef)) {
        for c in self.clips_mut() {
            if let Some(a) = &mut c.audio {
                f(a);
            }
        }
        device_audio_refs(&mut self.devices, f);
        if let Some(fz) = self.frozen.as_deref_mut() {
            fz.audio_refs_mut(f);
        }
    }

    /// The ids of the Surround Panners in the track's chain: Freeze leaves them at work, moved by
    /// their own lanes (#1337).
    pub fn panner_ids(&self) -> Vec<u64> {
        self.devices.iter().filter(|d| d.kind == "surround_panner").map(|d| d.uid).collect()
    }

    /// The take lanes go: the track's clips are now a render of what was comped, for good, and a
    /// take put among them would play without the devices, or - a MIDI take - not at all (#1374).
    pub fn drop_takes(&mut self) {
        self.takes.clear();
        self.show_takes = false;
    }

    /// Comping: `[a, b)` of take lane `lane` goes into the main lane in place of what was
    /// there; the take lanes remember which take each range came from.
    pub fn comp_take(&mut self, lane: usize, a: f64, b: f64) {
        if b <= a + 1e-9 || lane >= self.takes.len() {
            return;
        }
        let parts: Vec<ArrClip> = clips_in(&self.takes[lane].clips, a, b).into_iter().map(|mut c| {
            c.start += a;
            c
        }).collect();
        split_clips_at(&mut self.arrangement, a);
        split_clips_at(&mut self.arrangement, b);
        self.arrangement.retain(|c| !(c.start >= a - 1e-9 && c.start + c.len <= b + 1e-9));
        self.arrangement.extend(parts);
        self.sort_lane();
        for (k, l) in self.takes.iter_mut().enumerate() {
            l.comped = ranges_without(&l.comped, a, b);
            if k == lane {
                l.comped = ranges_with(&l.comped, a, b);
            }
        }
    }
}

/// Splits every clip that crosses `at` into two, so nothing straddles it.
pub fn split_clips_at(clips: &mut Vec<ArrClip>, at: f64) {
    let mut out = Vec::with_capacity(clips.len() + 2);
    for c in clips.drain(..) {
        let (s, e) = (c.start, c.start + c.len);
        if s < at - 1e-9 && e > at + 1e-9 {
            let (left, right) = c.split(at);
            out.push(left);
            out.push(right);
        } else {
            out.push(c);
        }
    }
    *clips = out;
}

/// The parts of `clips` inside `[a, b)`, with starts relative to `a`.
fn clips_in(clips: &[ArrClip], a: f64, b: f64) -> Vec<ArrClip> {
    let mut v: Vec<ArrClip> = clips.to_vec();
    split_clips_at(&mut v, a);
    split_clips_at(&mut v, b);
    v.into_iter()
        .filter(|c| c.start >= a - 1e-9 && c.start + c.len <= b + 1e-9)
        .map(|mut c| {
            c.start -= a;
            c
        })
        .collect()
}

/// Runs `f` on every device in `ds` and inside them (`Device::each_deep`).
fn each_device(ds: &mut [Device], f: &mut dyn FnMut(&mut Device)) {
    for d in ds {
        d.each_deep(f);
    }
}

/// Every sample the devices `ds` refer to, at any depth (`Song::audio_refs_mut`).
pub(crate) fn device_audio_refs(ds: &mut [Device], f: &mut dyn FnMut(&mut AudioRef)) {
    each_device(ds, &mut |d| {
        if let Some(a) = &mut d.sample {
            f(a);
        }
        for a in d.pads.iter_mut().flatten() {
            f(a);
        }
        for z in d.zones.iter_mut() {
            f(&mut z.sample);
        }
    });
}

/// Modulators in `ds` (inside racks and kit returns too) pointed by `map`'s (old, new) ids: at
/// renewed devices, or a copied track's own mixer.
pub(crate) fn retarget_mods(ds: &mut [Device], map: &[(u64, u64)]) {
    let to = |u: u64| map.iter().find(|m| m.0 == u).map_or(u, |m| m.1);
    each_device(ds, &mut |d| {
        if let Some(t) = d.mod_target.as_mut() {
            t.0 = to(t.0);
        }
        for t in d.mod_more.iter_mut() {
            t.0 = to(t.0);
        }
    });
}

/// A copied track's lanes - its automation, and every clip's envelopes (slots, timeline, take
/// lanes) - pointed at its renewed device ids (`Song::renew_device_ids`).
pub fn remap_track(t: &mut Track, map: &[(u64, u64)]) {
    remap_lanes(&mut t.auto, map);
    for c in t.clips_mut() {
        remap_lanes(&mut c.envelopes, map);
    }
}

/// Whether the Set holds a hosted plug-in (VST3, CLAP), inside racks and kit returns too.
pub fn has_hosted(song: &Song) -> bool {
    song.all_tracks().any(|t| crate::missing::uses_plugins(&t.devices))
}

/// Every list of lanes a track holds: its automation and each clip's envelopes (slots,
/// timeline, take lanes), and the same in a frozen track's kept original.
pub fn every_lane_list(t: &mut Track, f: &mut dyn FnMut(&mut Vec<AutoLane>)) {
    f(&mut t.auto);
    for c in t.clips_mut() {
        f(&mut c.envelopes);
    }
    if let Some(fz) = t.frozen.as_deref_mut() {
        every_lane_list(fz, f);
    }
}

/// The ids of `d` and of every device inside it (rack chains and kit returns, at any depth).
pub fn device_uids_deep(d: &Device) -> Vec<u64> {
    let mut out = vec![];
    d.each_inside(&mut |d| out.push(d.uid));
    out
}

/// Where a device of `role` goes among `devs`, a track's or a rack chain's: an instrument (in the
/// place of the one there) and a MIDI effect after the MIDI effects, anything else at `at` or the
/// end, never in front of what makes the notes and the sound it works on.
fn place_in_chain(devs: &[Device], role: DeviceRole, at: Option<usize>) -> usize {
    let midi_fx = |x: &Device| x.role() == DeviceRole::MidiEffect;
    if role != DeviceRole::Other {
        return devs.iter().take_while(|x| midi_fx(x)).count();
    }
    let first = devs.iter().position(|x| !midi_fx(x) && !x.is_instrument()).unwrap_or(devs.len());
    let after_notes = devs.iter().rposition(|x| midi_fx(x) || x.is_instrument()).map_or(0, |k| k + 1).max(first);
    at.unwrap_or(devs.len()).clamp(after_notes, devs.len())
}

/// Devices `gone` left track `t`: their automation lanes and clip envelopes go, and no
/// modulator on the track keeps them as a target (an id used again later would be moved by it).
pub fn forget_devices(t: &mut Track, gone: &[u64]) {
    every_lane_list(t, &mut |lanes| lanes.retain(|l| !matches!(l.target, AutoTarget::Device { dev, .. } if gone.contains(&dev))));
    each_device(&mut t.devices, &mut |d| {
        if d.mod_target.is_some_and(|m| gone.contains(&m.0)) {
            d.mod_target = None;
        }
        d.mod_more.retain(|m| !gone.contains(&m.0));
    });
}

/// Points automation lanes at renewed device ids (`Song::renew_device_ids`).
pub fn remap_lanes(lanes: &mut [AutoLane], map: &[(u64, u64)]) {
    for l in lanes {
        if let AutoTarget::Device { dev, .. } = &mut l.target
            && let Some(m) = map.iter().find(|m| m.0 == *dev) {
                *dev = m.1;
            }
    }
}

/// A name out of a file, at most 256 characters of it (as an assistant's: `given_name` in
/// src/mcp.rs): the views lay out every name in full each frame, and one of 50 MB froze them
/// (#1230).
pub fn short_name(name: &str) -> String {
    name.chars().take(256).collect()
}

/// The furthest a clip, a note or a position on the timeline may reach, in beats (a million:
/// about two days at 120 BPM). Past it the editors' bar-by-bar loops would freeze the window.
pub const MAX_BEATS: f64 = 1e6;
/// The longest launch quantization, in beats: 8 Bars, the last of the control bar's choices.
pub const MAX_QUANT: f64 = 32.0;

/// Time signature changes in order, one per beat (the last one given for a beat wins).
pub fn tidy_sigs(s: &mut Vec<SigChange>) {
    s.retain(|c| c.beat.is_finite() && c.beat >= 0.0);
    // (stable: of changes on one beat, the order given is kept, so the last stays last)
    s.sort_by(|x, y| x.beat.total_cmp(&y.beat));
    let mut out: Vec<SigChange> = Vec::with_capacity(s.len());
    for c in s.drain(..) {
        match out.last_mut() {
            Some(l) if (l.beat - c.beat).abs() < 1e-9 => *l = c,
            _ => out.push(c),
        }
    }
    *s = out;
}

/// `[a, a+len)` taken out of one track's timeline (its clips, automation and take lanes), the
/// gap closed.
fn delete_time_in(t: &mut Track, a: f64, len: f64) {
    let b = a + len;
    let cut = |clips: &mut Vec<ArrClip>| {
        split_clips_at(clips, a);
        split_clips_at(clips, b);
        clips.retain(|c| !(c.start >= a - 1e-9 && c.start + c.len <= b + 1e-9));
        for c in clips.iter_mut() {
            if c.start >= b - 1e-9 {
                c.start -= len;
            }
        }
    };
    cut(&mut t.arrangement);
    for l in &mut t.takes {
        cut(&mut l.clips);
        l.comped = ranges_without(&l.comped, a, b).into_iter().map(|(s, e)| if s >= b - 1e-9 { (s - len, e - len) } else { (s, e) }).collect();
    }
    for l in &mut t.auto {
        // (the values at the cut's edges are held: the line across the cut would otherwise be
        // drawn again from the points either side - a fade over the whole cut)
        let (va, vb) = (l.value_at(a), l.value_at(b));
        let after = l.points.iter().any(|p| p.beat >= a);
        // (the segments the cut's edges split keep their bends - #665)
        let before = l.points.iter().rposition(|p| p.beat < a);
        let left = before.map_or(0.0, |i| l.piece_curve(l.points[i].beat, a));
        let right = l.points.iter().find(|p| p.beat >= b).map_or(0.0, |p| l.piece_curve(b, p.beat));
        l.points.retain(|p| !(p.beat >= a && p.beat < b));
        for p in &mut l.points {
            if p.beat >= b {
                p.beat -= len;
            }
        }
        if after {
            if let Some(i) = before {
                l.points[i].curve = left;
            }
            let at = l.points.partition_point(|p| p.beat < a);
            l.points.insert(at, AutoPoint { beat: a, value: vb, curve: right });
            if (va - vb).abs() > 1e-6 {
                l.points.insert(at, AutoPoint { beat: a, value: va, curve: 0.0 });
            }
        }
    }
    // (a frozen track's original, which Unfreeze brings back, keeps in line with it: it came
    // back at its old beats - #520)
    if let Some(fz) = t.frozen.as_deref_mut() {
        delete_time_in(fz, a, len);
    }
}

/// A gap of `len` opened at `at` in one track's timeline (clips, automation, take lanes).
fn insert_time_in(t: &mut Track, at: f64, len: f64) {
    let open = |clips: &mut Vec<ArrClip>| {
        split_clips_at(clips, at);
        for c in clips.iter_mut() {
            if c.start >= at - 1e-9 {
                c.start += len;
            }
        }
    };
    open(&mut t.arrangement);
    for l in &mut t.takes {
        open(&mut l.clips);
        let mut comped = Vec::with_capacity(l.comped.len() + 1);
        for &(s, e) in &l.comped {
            if s >= at - 1e-9 {
                comped.push((s + len, e + len));
            } else if e > at + 1e-9 {
                comped.push((s, at));
                comped.push((at + len, e + len));
            } else {
                comped.push((s, e));
            }
        }
        l.comped = comped;
    }
    for l in &mut t.auto {
        // (the value at the gap is held across it)
        let v = l.value_at(at);
        let after = l.points.iter().any(|p| p.beat >= at);
        // (the segment the gap splits keeps its bend either side of it - #665)
        let before = l.points.iter().rposition(|p| p.beat < at);
        let next = l.points.iter().find(|p| p.beat >= at).map(|p| p.beat);
        let (left, right) = match (before, next) {
            (Some(i), Some(n)) => (l.piece_curve(l.points[i].beat, at), l.piece_curve(at, n)),
            _ => (0.0, 0.0),
        };
        for p in &mut l.points {
            if p.beat >= at {
                p.beat += len;
            }
        }
        if after {
            if let Some(i) = before {
                l.points[i].curve = left;
            }
            let k = l.points.partition_point(|p| p.beat < at);
            l.points.insert(k, AutoPoint { beat: at + len, value: v, curve: right });
            l.points.insert(k, AutoPoint { beat: at, value: v, curve: 0.0 });
        }
    }
    // (the frozen original too, for Unfreeze - #520)
    if let Some(fz) = t.frozen.as_deref_mut() {
        insert_time_in(fz, at, len);
    }
}

/// One track's part of `[a, a+len)` for a `TimeChunk` (kept under `uid`): its clips and each
/// lane's points, with the values at the range's edges, so the pasted piece starts and ends as
/// the original did.
fn piece_of(t: &Track, uid: u64, a: f64, len: f64) -> ChunkTrack {
    let b = a + len;
    let pts = t
        .auto
        .iter()
        .filter(|l| !l.points.is_empty())
        .map(|l| {
            // (after a step that sits on the start, the value after it - #719)
            let mut v = vec![AutoPoint { beat: 0.0, value: l.value_after(a), curve: 0.0 }];
            v.extend(l.points.iter().filter(|p| p.beat > a + 1e-9 && p.beat < b - 1e-6).map(|p| AutoPoint { beat: p.beat - a, ..*p }));
            v.push(AutoPoint { beat: (len - 1e-6).max(0.0), value: l.value_at(b), curve: 0.0 });
            // (each piece keeps its bend; those the edges cut, the bend of what was cut - #665)
            let orig: Vec<f64> = v.iter().map(|p| p.beat + a).collect();
            l.rebend(&mut v, &orig);
            (l.target, v)
        })
        .collect();
    (uid, clips_in(&t.arrangement, a, b), pts)
}

/// A piece pasted into lane `l` from `at` to `end` framed by the lane's own values either side
/// of it (`v_in` up to it, `v_out` from its end): the lane outside the piece stays as it was.
/// One rule for every lane: a lane made for the paste held only its two flat end points and
/// ramped to the piece (#811); an existing lane with no point after the piece ramped from its
/// end (#850); and the held point `insert_time` put at the piece's start was taken out with the
/// gap, so a ramp before it changed (#920).
fn frame_piece(l: &mut AutoLane, at: f64, end: f64, v_in: f32, v_out: f32) {
    if at > 1e-6 && !l.points.iter().any(|p| p.beat > at - 2e-6 && p.beat < at) {
        l.points.push(AutoPoint { beat: at - 1e-6, value: v_in, curve: 0.0 });
    }
    if !l.points.iter().any(|p| (p.beat - end).abs() < 1e-9) {
        l.points.push(AutoPoint { beat: end, value: v_out, curve: 0.0 });
    }
    l.points.sort_by(|x, y| x.beat.total_cmp(&y.beat));
}


/// Whether `target` drives something on a track with `devices`: a lane of a device no longer there
/// moves nothing, and would move whatever got its id later (#1459).
fn drives(target: AutoTarget, devices: &[Device]) -> bool {
    !matches!(target, AutoTarget::Device { dev, .. } if find_device_deep(devices, dev).is_none())
}

/// Clip `c` of a `TimeChunk` as it goes in at `at` on a track with `devices`: a new clip, wherever it
/// lands - before the original too.
fn pasted_clip(c: &ArrClip, at: f64, devices: &[Device]) -> ArrClip {
    let mut c = c.clone();
    c.start += at;
    c.clip.id = new_clip_id();
    c.clip.envelopes.retain(|l| drives(l.target, devices));
    c
}

/// A `TimeChunk` piece pasted into track `t` at `at` (up to `end`), into the gap `insert_time`
/// opened.
fn paste_piece(t: &mut Track, at: f64, end: f64, piece: &ChunkTrack) {
    let (_, clips, lanes) = piece;
    for c in clips {
        t.arrangement.push(pasted_clip(c, at, &t.devices));
    }
    for (target, pts) in lanes {
        if pts.is_empty() || !drives(*target, &t.devices) {
            continue;
        }
        let held = target.current_norm(t).unwrap_or(0.5);
        let l = t.ensure_auto(*target, end);
        // (the lane's values at both edges of the gap `insert_time` left, before the piece takes
        // its place; a lane with no points holds the control's own value)
        let (v_in, v_out) = if l.points.is_empty() { (held, held) } else { (l.value_at(at), l.value_after(end)) };
        // (the pasted piece replaces the held gap)
        l.points.retain(|p| !(p.beat >= at && p.beat < end));
        l.points.extend(pts.iter().map(|p| AutoPoint { beat: p.beat + at, ..*p }));
        frame_piece(l, at, end, v_in, v_out);
    }
    t.sort_lane();
}

impl Song {
    /// Copies `[a, a+len)` of every track (clips and automation; the returns' and the Main
    /// track's automation - tempo too - included).
    pub fn copy_time(&self, a: f64, len: f64) -> TimeChunk {
        let b = a + len;
        let tracks = self.all_tracks().map(|t| piece_of(t, t.uid, a, len)).collect();
        // (and each frozen track's kept original, by its track's id: Copy and Paste Time left it
        // a silent gap, which Unfreeze brought back - #749)
        // (without the lanes of the panners still at work: those are the frozen track's - #1547)
        let original = |t: &Track| {
            let (mut piece, live) = (piece_of(t.frozen.as_deref()?, t.uid, a, len), t.panner_ids());
            piece.2.retain(|l| !matches!(l.0, AutoTarget::Device { dev, .. } if live.contains(&dev)));
            Some(piece)
        };
        let frozen = self.all_tracks().filter_map(original).collect();
        let baked = |t: &Track| {
            let panners = t.panner_ids();
            t.devices.iter().map(|d| d.uid).filter(|u| !panners.contains(u)).collect()
        };
        let from = self.all_tracks().map(|t| (t.uid, t.original().kind, baked(t.original()))).collect();
        let returns = self.returns.iter().map(|r| r.uid).collect();
        // (with the signature in force at its start, so it is pasted in that one)
        let (num, den) = self.sig_at(a);
        let mut sigs: Vec<SigChange> = vec![SigChange { beat: 0.0, num, den }];
        sigs.extend(self.sig_changes.iter().filter(|s| s.beat > a && s.beat < b).map(|s| SigChange { beat: s.beat - a, ..s.clone() }));
        let locators = self.locators.iter().filter(|l| l.beat >= a && l.beat < b).map(|l| Locator { beat: l.beat - a, ..l.clone() }).collect();
        // (the take lanes' recordings and comps in the range too: cut and pasted, they come back)
        let takes = self
            .all_tracks()
            .filter(|t| !t.takes.is_empty())
            .map(|t| {
                let lanes = t
                    .takes
                    .iter()
                    .map(|l| {
                        let comped = l.comped.iter().filter_map(|&(s, e)| {
                            let (s, e) = (s.max(a), e.min(b));
                            (e > s + 1e-9).then_some((s - a, e - a))
                        });
                        (clips_in(&l.clips, a, b), comped.collect(), (l.id, l.name.clone()))
                    })
                    .collect();
                (t.uid, lanes)
            })
            .collect();
        TimeChunk { len, tracks, frozen, from, returns, sigs, locators, takes }
    }

    /// Removes `[a, a+len)` from every track - the returns, the Main track (its tempo lane),
    /// take lanes, time signature changes and locators too - and closes the gap.
    pub fn delete_time(&mut self, a: f64, len: f64) {
        let b = a + len;
        for t in self.all_tracks_mut() {
            delete_time_in(t, a, len);
        }
        // the signature in force after the cut stays: the last change inside it moves to its
        // start (a change at its end, now there too, wins - it came later)
        let carried = self.sig_changes.iter().filter(|s| s.beat > a && s.beat < b).max_by(|x, y| x.beat.total_cmp(&y.beat)).cloned();
        let at_end = self.sig_changes.iter().any(|s| (s.beat - b).abs() < 1e-9);
        self.sig_changes.retain(|s| !(s.beat > a && s.beat < b));
        for s in &mut self.sig_changes {
            if s.beat >= b {
                s.beat -= len;
            }
        }
        if let (Some(c), false) = (carried, at_end) {
            self.sig_changes.retain(|s| (s.beat - a).abs() >= 1e-9);
            self.sig_changes.push(SigChange { beat: a, ..c });
        }
        tidy_sigs(&mut self.sig_changes);
        self.locators.retain(|l| !(l.beat >= a && l.beat < b));
        for l in &mut self.locators {
            if l.beat >= b {
                l.beat -= len;
            }
        }
    }

    /// Opens a gap of `len` at `at` on every track (later content moves right - on the returns,
    /// the Main track, take lanes, time signature changes and locators too).
    pub fn insert_time(&mut self, at: f64, len: f64) {
        for t in self.all_tracks_mut() {
            insert_time_in(t, at, len);
        }
        for s in &mut self.sig_changes {
            if s.beat >= at && s.beat > 0.0 {
                s.beat += len;
            }
        }
        for l in &mut self.locators {
            if l.beat >= at {
                l.beat += len;
            }
        }
    }

    /// Inserts a copied chunk at `at`, pushing later content right. Automation goes to the lane
    /// that controls the same thing (made when it isn't there), whatever order the lanes are in.
    pub fn paste_time(&mut self, at: f64, chunk: &TimeChunk) {
        let mut chunk = chunk.clone();
        chunk.sends_to(&self.returns.iter().map(|r| r.uid).collect::<Vec<_>>());
        let chunk = &chunk;
        // (the signature in force where it goes comes back after the pasted piece)
        let (num, den) = self.sig_at(at);
        self.insert_time(at, chunk.len);
        let end = at + chunk.len;
        for (uid, lanes) in &chunk.takes {
            // (flattened since, a MIDI track's takes have nowhere to play - #1457)
            let Some(t) = self.all_tracks_mut().find(|t| t.uid == *uid).filter(|t| chunk.of_its_kind(t)) else { continue };
            // (onto the lanes they came from, and a new one of that name for a lane deleted since: by
            // their places a take went on the next lane up - #1809)
            // (by name only one that isn't another of them: two lanes may share a name)
            let theirs = |l: &TakeLane| lanes.iter().any(|(_, _, (id, _))| *id != 0 && *id == l.id);
            let mut put: Vec<usize> = vec![];
            for (clips, comped, (id, name)) in lanes {
                let here = |is: &dyn Fn(&TakeLane) -> bool| (0..t.takes.len()).find(|k| !put.contains(k) && is(&t.takes[*k]));
                let at_id = here(&|l| *id != 0 && l.id == *id);
                let k = at_id.or_else(|| here(&|l| l.name == *name && !theirs(l))).unwrap_or_else(|| {
                    let k = t.new_take_lane();
                    t.takes[k].name = name.clone();
                    k
                });
                put.push(k);
                let lane = &mut t.takes[k];
                for c in clips {
                    lane.clips.push(pasted_clip(c, at, &t.devices));
                }
                lane.clips.sort_by(|x, y| x.start.total_cmp(&y.start));
                for &(s, e) in comped {
                    lane.comped = ranges_with(&lane.comped, s + at, e + at);
                }
            }
        }
        // each track's pieces go by whether it is frozen now, not when it was copied: frozen or
        // unfrozen in between, its clips went onto the render lane and the kept original got the
        // gap, or the render's audio landed on the MIDI track (#1021). A frozen track's kept
        // original gets its own piece - or the track's, copied before it was frozen - so Unfreeze
        // brings back the pasted part, not the silent gap `insert_time` left (#749)
        for piece in &chunk.tracks {
            let uid = piece.0;
            // (the original's piece, when it was copied frozen)
            let mut kept = chunk.frozen.iter().find(|f| f.0 == uid);
            let Some(t) = self.all_tracks_mut().find(|t| t.uid == uid) else { continue };
            // (a Flattened track still plays the render, and takes the render's piece - #1042)
            if t.frozen.is_none() && !chunk.unfrozen_since(t) {
                kept = None;
            }
            // (lanes split as Unfreeze splits them: the devices' lanes go with the kept original,
            // the mixer's - volume, pan, sends - and the Surround Panners' stay with the track
            // (#1547); clip envelopes travel inside their clips - #1031)
            let panners = [t.panner_ids(), t.original().panner_ids()].concat();
            let stay: Vec<_> = piece.2.iter().filter(|l| !l.0.leaves_with_freeze(&panners)).cloned().collect();
            if let Some(fz) = t.frozen.as_deref_mut() {
                paste_piece(fz, at, end, kept.unwrap_or(piece));
                // the render lane: its own piece when it was copied frozen; else the piece's mixer
                // and panner lanes only - its clips aren't in the render, nor are its other devices
                match kept {
                    Some(_) => paste_piece(t, at, end, piece),
                    None => paste_piece(t, at, end, &(uid, vec![], stay)),
                }
            } else {
                match kept {
                    // copied frozen: the original's clips and device lanes, the render's mixer and
                    // panner lanes (drawn while frozen, kept by Unfreeze)
                    Some(k) => {
                        let devices = k.2.iter().filter(|l| matches!(l.0, AutoTarget::Device { .. })).cloned();
                        paste_piece(t, at, end, &(uid, k.1.clone(), devices.chain(stay).collect()));
                    }
                    // copied before it was frozen, and flattened since: its MIDI clips would lie
                    // silent on the audio track it is now (#1457)
                    None if !chunk.of_its_kind(t) && !chunk.frozen.iter().any(|f| f.0 == uid) => paste_piece(t, at, end, &(uid, vec![], stay)),
                    None => paste_piece(t, at, end, piece),
                }
            }
        }
        // the range's time signature changes and locators come with it
        let end = at + chunk.len;
        if !chunk.sigs.is_empty() && !self.sig_changes.iter().any(|s| (s.beat - end).abs() < 1e-9) {
            self.sig_changes.push(SigChange { beat: end, num, den });
        }
        self.sig_changes.extend(chunk.sigs.iter().map(|s| SigChange { beat: s.beat + at, ..s.clone() }));
        tidy_sigs(&mut self.sig_changes);
        // (one of those added at the piece's edges that says what is already in force is left
        // out; the Set's own changes stay as they are)
        let mut cur = (self.sig_num, self.sig_den);
        self.sig_changes.retain(|s| {
            let edge = (s.beat - at).abs() < 1e-9 || (s.beat - end).abs() < 1e-9;
            let keep = !edge || (s.num, s.den) != cur;
            if keep {
                cur = (s.num, s.den);
            }
            keep
        });
        self.locators.extend(chunk.locators.iter().map(|l| Locator { beat: l.beat + at, ..l.clone() }));
        self.locators.sort_by(|x, y| x.beat.total_cmp(&y.beat));
    }

    /// Duplicates `[a, a+len)` right after itself.
    pub fn duplicate_time(&mut self, a: f64, len: f64) {
        let chunk = self.copy_time(a, len);
        self.paste_time(a + len, &chunk);
    }
}

#[cfg(test)]
mod time_tests {
    use super::*;

    /// Paste Time into a track that has no lane for a pasted target: the new lane holds the
    /// control's own value up to the piece and goes back to it right after (#811: it ramped from
    /// the piece's last value to the control's value at beat 16).
    #[test]
    fn a_pasted_piece_in_a_new_lane_returns_to_the_controls_value() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        s.tracks[a].auto = vec![AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }, AutoPoint { beat: 4.0, value: 1.0, curve: 0.0 }], unlinked: 0.0 }];
        let chunk = s.copy_time(0.0, 4.0);
        // the lane gone, the fader at its own place
        s.tracks[a].auto.clear();
        s.tracks[a].volume_db = -32.0;
        let held = AutoTarget::Volume.current_norm(&s.tracks[a]).unwrap();
        s.paste_time(4.0, &chunk);
        let l = s.tracks[a].auto_lane(AutoTarget::Volume).expect("a lane for the pasted piece");
        assert!((l.value_at(2.0) - held).abs() < 1e-3, "before the piece, the fader's value: {} vs {held} {:?}", l.value_at(2.0), l.points);
        assert!((l.value_at(6.0) - 0.5).abs() < 1e-3, "in the piece, its own ramp: {}", l.value_at(6.0));
        for b in [8.5, 10.0, 15.0] {
            assert!((l.value_at(b) - held).abs() < 1e-3, "after the piece, back at the fader's value at {b}: {} vs {held} {:?}", l.value_at(b), l.points);
        }
    }

    /// A pasted or duplicated piece leaves an existing lane as it was outside the piece: with
    /// no point after the paste point it doesn't ramp from the piece's end (#850), and a ramp
    /// running through the paste point keeps its values before it (#920).
    #[test]
    fn a_pasted_piece_leaves_an_existing_lane_alone_outside_it() {
        let pt = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        let lane = |pts: Vec<AutoPoint>| vec![AutoLane { target: AutoTarget::Volume, points: pts, unlinked: 0.0 }];
        let at = |s: &Song, b: f64| s.tracks[0].auto_lane(AutoTarget::Volume).unwrap().value_at(b);
        // (1) a flat lane with nothing after beat 8; a piece ending at 0.9 pasted at 16
        let mut s = Song::empty();
        s.add_track(TrackKind::Audio, 0);
        s.tracks[0].auto = lane(vec![pt(0.0, 0.1), pt(4.0, 0.9)]);
        let chunk = s.copy_time(0.0, 4.0);
        s.tracks[0].auto = lane(vec![pt(0.0, 0.5), pt(8.0, 0.5)]);
        s.paste_time(16.0, &chunk);
        for b in [12.0, 16.0 - 1e-3, 20.5, 70.0] {
            assert!((at(&s, b) - 0.5).abs() < 1e-3, "outside the piece at {b}: {} {:?}", at(&s, b), s.tracks[0].auto[0].points);
        }
        // (2) a ramp from 0 at beat 0 to 1 at beat 32; [24, 28) pasted at 16
        let mut s = Song::empty();
        s.add_track(TrackKind::Audio, 0);
        s.tracks[0].auto = lane(vec![pt(0.0, 0.0), pt(32.0, 1.0)]);
        let chunk = s.copy_time(24.0, 4.0);
        s.paste_time(16.0, &chunk);
        assert!((at(&s, 8.0) - 0.25).abs() < 1e-3, "before the piece the ramp is as it was: {}", at(&s, 8.0));
        assert!((at(&s, 16.0 - 1e-3) - 0.5).abs() < 1e-2, "up to the piece: {}", at(&s, 16.0 - 1e-3));
        assert!((at(&s, 20.0) - 0.5).abs() < 1e-3, "after it, where the ramp was moved on to: {}", at(&s, 20.0));
        // (3) Duplicate Time of [8, 12) on a lane that rose to 1 by beat 4
        let mut s = Song::empty();
        s.add_track(TrackKind::Audio, 0);
        s.tracks[0].auto = lane(vec![pt(0.0, 0.0), pt(4.0, 1.0)]);
        s.duplicate_time(8.0, 4.0);
        for b in [13.0, 17.0, 40.0] {
            assert!((at(&s, b) - 1.0).abs() < 1e-3, "after the copy at {b}: {}", at(&s, b));
        }
    }

    /// Paste Time on a lane with points after the paste point leaves the automation before it as
    /// it was: the held point `insert_time` put at the paste point fell inside the range the piece
    /// replaces, and the ramp before it ran on to the piece's first value (#920; the framing rule
    /// of #850 covers it).
    #[test]
    fn paste_time_keeps_the_automation_before_the_paste_point() {
        let pt = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        let mut s = Song::empty();
        s.add_track(TrackKind::Audio, 0);
        s.tracks[0].auto = vec![AutoLane { target: AutoTarget::Volume, points: vec![pt(0.0, 0.0), pt(32.0, 1.0)], unlinked: 0.0 }];
        let chunk = s.copy_time(24.0, 4.0);
        s.paste_time(16.0, &chunk);
        let l = s.tracks[0].auto_lane(AutoTarget::Volume).unwrap();
        for b in [4.0, 8.0, 12.0, 15.5] {
            assert!((l.value_at(b) - b as f32 / 32.0).abs() < 1e-3, "beat {b} as before: {} {:?}", l.value_at(b), l.points);
        }
    }

    /// Time edits hold automation at their edges (#264), keep the signature in force after a
    /// cut (#267), bring a cut range's signatures and locators back on paste (#268), and a Set's
    /// signature changes are put in order (#269).
    #[test]
    fn time_edits_keep_edges_signatures_and_locators() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        s.tracks[a].auto = vec![AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }, AutoPoint { beat: 100.0, value: 1.0, curve: 0.0 }], unlinked: 0.0 }];
        s.delete_time(10.0, 80.0);
        let l = &s.tracks[a].auto[0];
        // just after the cut, the volume the audio there played at (0.9), not a line from 0 to 1
        assert!((l.value_at(10.0 + 1e-6) - 0.9).abs() < 1e-3 && (l.value_at(10.0 - 1e-3) - 0.1).abs() < 1e-3, "{:?}", l.points);
        assert!((l.value_at(20.0) - 1.0).abs() < 1e-3);
        // the signature in force after a cut stays
        let mut s = Song::empty();
        s.sig_changes = vec![SigChange { beat: 32.0, num: 3, den: 4 }];
        s.delete_time(30.0, 4.0);
        assert_eq!(s.sig_changes, vec![SigChange { beat: 30.0, num: 3, den: 4 }]);
        // cut then paste brings the range's signature and locator back
        let mut s = Song::empty();
        s.sig_changes = vec![SigChange { beat: 40.0, num: 7, den: 8 }];
        s.locators = vec![Locator { beat: 40.0, name: "Drop".into() }];
        // (and a take lane's recording with its comped range in the range, #381)
        let ta = s.add_track(TrackKind::Audio, 0);
        let take = ArrClip { start: 40.0, len: 4.0, clip: Clip::midi("take", [0, 0, 0], 4.0), offset: 0.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 };
        s.tracks[ta].takes = vec![TakeLane { name: "Take 1".into(), clips: vec![take], comped: vec![(40.0, 44.0)], ..Default::default() }];
        let chunk = s.copy_time(32.0, 16.0);
        s.delete_time(32.0, 16.0);
        s.paste_time(64.0, &chunk);
        assert!(s.sig_changes.iter().any(|c| c.beat == 72.0 && c.num == 7));
        // (the piece starts in the 4/4 it was cut from, and the 7/8 in force where it went -
        // carried there by the cut - comes back after it, #320)
        assert_eq!(s.sig_at(64.0), (4, 4));
        assert_eq!(s.sig_at(80.0), (7, 8));
        assert!(s.locators.iter().any(|l| l.beat == 72.0 && l.name == "Drop"));
        let lane = &s.tracks[ta].takes[0];
        assert!(lane.clips.iter().any(|c| c.start == 72.0 && c.clip.name == "take"), "{:?}", lane.clips.iter().map(|c| c.start).collect::<Vec<_>>());
        assert_eq!(lane.comped, vec![(72.0, 76.0)]);
        // a piece copied from inside a 3/4 stretch is pasted in 3/4 (#320)
        let mut s = Song::empty();
        s.sig_changes = vec![SigChange { beat: 4.0, num: 3, den: 4 }, SigChange { beat: 12.0, num: 4, den: 4 }];
        let chunk = s.copy_time(8.0, 3.0);
        s.paste_time(32.0, &chunk);
        assert_eq!(s.sig_at(32.0), (3, 4));
        assert_eq!(s.sig_at(35.0), (4, 4));
        // out of order in a file: put in order
        let mut s = Song::empty();
        s.sig_changes = vec![SigChange { beat: 64.0, num: 3, den: 4 }, SigChange { beat: 16.0, num: 6, den: 8 }];
        s.fix();
        assert_eq!(s.sig_changes.iter().map(|c| c.beat).collect::<Vec<_>>(), vec![16.0, 64.0]);
    }

    /// Delete Time moves everything after the range: the Main track's tempo lane, a time
    /// signature change and a take lane with its comped range (#54); Paste Time puts automation
    /// on the lane that controls the same thing, even after lanes were removed (#57).
    #[test]
    fn time_edits_move_every_lane() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        s.master.auto.push(AutoLane { target: AutoTarget::Tempo, points: vec![AutoPoint { beat: 0.0, value: 0.2, curve: 0.0 }, AutoPoint { beat: 128.0, value: 0.8, curve: 0.0 }], unlinked: 0.0 });
        s.sig_changes.push(SigChange { beat: 64.0, num: 3, den: 4 });
        let clip = ArrClip { start: 40.0, len: 8.0, clip: Clip::midi("t", [0, 0, 0], 8.0), offset: 0.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 };
        s.tracks[a].takes = vec![TakeLane { name: "Take 1".into(), clips: vec![clip], comped: vec![(40.0, 48.0)], ..Default::default() }];
        s.delete_time(32.0, 32.0);
        assert_eq!(s.master.auto[0].points.last().map(|p| p.beat), Some(96.0), "the tempo ramp moves");
        assert_eq!(s.sig_changes.last().map(|c| c.beat), Some(32.0), "the 3/4 change moves");
        assert!(s.tracks[a].takes[0].clips.is_empty() && s.tracks[a].takes[0].comped.is_empty(), "the take inside the range goes");
        s.insert_time(0.0, 16.0);
        assert_eq!(s.master.auto[0].points.last().map(|p| p.beat), Some(112.0));
        assert_eq!(s.sig_changes.last().map(|c| c.beat), Some(48.0));
        // by target: [Volume, Pan] copied, Volume deleted, pasted - Pan gets Pan's points
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        s.tracks[a].auto = vec![
            AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 1.0, value: 0.9, curve: 0.0 }], unlinked: 0.0 },
            AutoLane { target: AutoTarget::Pan, points: vec![AutoPoint { beat: 2.0, value: 0.1, curve: 0.0 }], unlinked: 0.0 },
        ];
        let chunk = s.copy_time(0.0, 4.0);
        s.tracks[a].auto.remove(0);
        s.paste_time(8.0, &chunk);
        let pan = s.tracks[a].auto_lane(AutoTarget::Pan).unwrap();
        assert!(pan.points.iter().any(|p| p.beat == 10.0 && p.value == 0.1) && !pan.points.iter().any(|p| p.value == 0.9), "{:?}", pan.points);
        let vol = s.tracks[a].auto_lane(AutoTarget::Volume).expect("the volume lane is made again");
        assert!(vol.points.iter().any(|p| p.beat == 9.0 && p.value == 0.9));
    }

    /// An undo step keeps a whole copy of the Set, but recorded sound is shared between the
    /// copies (`AudioRef.data` is an `Arc`), so a step is only the notes, automation and settings.
    /// This measures that (as compact JSON, about the size the copy holds) and keeps it small:
    /// the reason craft-shared-vec's shared undo lists aren't needed (docs/CRAFT-LIBS-REFACTOR.md).
    #[test]
    fn an_undo_step_stays_small() {
        let demo = demo_song();
        let bytes = serde_json::to_vec(&demo).unwrap().len();
        eprintln!("one undo step of the demo Set: about {} KB", bytes / 1024);
        // 200 steps (the default undo limit) under 64 MB
        assert!(bytes * 200 < 64 << 20, "an undo step of the demo Set is {bytes} bytes");
        let copy = demo.clone();
        let a = demo.tracks.iter().flat_map(|t| t.slots.iter().flatten()).find_map(|c| c.audio.as_ref()?.data.clone());
        let b = copy.tracks.iter().flat_map(|t| t.slots.iter().flatten()).find_map(|c| c.audio.as_ref()?.data.clone());
        if let (Some(a), Some(b)) = (a, b) {
            assert!(Arc::ptr_eq(&a, &b), "copies of a Set share its recorded sound");
        }
    }

    fn song_with(clips: &[(f64, f64)]) -> Song {
        let mut s = Song::default_set();
        let col = s.tracks[0].color;
        for (start, len) in clips {
            s.tracks[0].arrangement.push(ArrClip::new(*start, *len, Clip::midi("c", col, *len)));
        }
        s
    }

    #[test]
    fn comping_puts_part_of_a_take_into_the_main_lane() {
        // the main lane: one 16-beat clip "main"; two takes over the same 16 beats
        let mut s = song_with(&[(0.0, 16.0)]);
        let t = &mut s.tracks[0];
        let col = t.color;
        let take = |name: &str| ArrClip::new(0.0, 16.0, Clip::midi(name, col, 16.0));
        let a = t.new_take_lane();
        t.takes[a].clips.push(take("A"));
        let b = t.new_take_lane();
        t.takes[b].clips.push(take("B"));
        assert!(t.show_takes);
        assert_eq!((t.takes[0].name.as_str(), t.takes[1].name.as_str()), ("Take 1", "Take 2"));
        // beats 4-8 from take B, then 6-12 from take A
        t.comp_take(b, 4.0, 8.0);
        t.comp_take(a, 6.0, 12.0);
        let parts: Vec<(f64, f64, String, f64)> = t.arrangement.iter().map(|c| (c.start, c.len, c.clip.name.clone(), c.offset)).collect();
        assert_eq!(
            parts,
            vec![(0.0, 4.0, "c".into(), 0.0), (4.0, 2.0, "B".into(), 4.0), (6.0, 6.0, "A".into(), 6.0), (12.0, 4.0, "c".into(), 12.0)]
        );
        // each take remembers what the track plays from it
        assert_eq!(t.takes[b].comped, vec![(4.0, 6.0)]);
        assert_eq!(t.takes[a].comped, vec![(6.0, 12.0)]);
        // joining touching ranges; cutting a hole
        assert_eq!(ranges_with(&[(0.0, 2.0)], 2.0, 3.0), vec![(0.0, 3.0)]);
        assert_eq!(ranges_without(&[(0.0, 10.0)], 4.0, 6.0), vec![(0.0, 4.0), (6.0, 10.0)]);
    }

    #[test]
    fn the_start_marker_plays_first_then_the_loop_repeats() {
        let mut c = Clip::midi("c", [200, 100, 50], 8.0);
        c.looping = true;
        c.loop_start = 2.0;
        c.start_marker = 5.0;
        assert_eq!(clip_pos(&c, 0.0), 5.0);
        assert_eq!(clip_pos(&c, 2.5), 7.5);
        // reaching the loop end goes back to the loop start, not to the start marker
        assert_eq!(clip_pos(&c, 3.0), 2.0);
        assert_eq!(clip_pos(&c, 9.0), 2.0);
        c.looping = false;
        assert_eq!(clip_pos(&c, 1.0), 6.0);
        // with Loop off the End marker decides where it stops; it may lie past the loop
        assert_eq!(clip_end(&c), 8.0);
        c.end_marker = 12.0;
        assert_eq!(clip_end(&c), 12.0);
        c.end_marker = 1.0;
        assert!(clip_end(&c) > clip_start(&c), "an End before the Start: the start gives way");
        c.looping = true;
        assert_eq!(clip_end(&c), 8.0);
    }

    /// The grid's lines end on a time signature change that cuts a bar short, and go on from it, for note
    /// values and for bars: they ran on past it, beside the bar line drawn (#1574).
    #[test]
    fn grid_lines_end_on_a_signature_change() {
        let mut s = Song::empty();
        (s.sig_num, s.sig_den) = (2, 4);
        s.sig_changes = vec![SigChange { beat: 12.5, num: 5, den: 4 }, SigChange { beat: 17.0, num: 2, den: 4 }];
        let walk = |grid: f64, from: f64, to: f64| {
            let (g, mut b, mut on) = (s.grid_lines(grid), from, vec![]);
            while b < to {
                b = g.step(b, true);
                on.push(b);
            }
            let mut back = vec![b];
            while b > from {
                b = g.step(b, false);
                back.push(b);
            }
            back.reverse();
            assert_eq!(back[1..], on[..], "grid {grid}: the same lines back");
            on
        };
        assert_eq!(walk(1.0, 11.0, 19.0), [12.0, 12.5, 13.5, 14.5, 15.5, 16.5, 17.0, 18.0, 19.0]);
        assert_eq!(walk(2.0, 10.0, 19.0), [12.0, 12.5, 17.0, 19.0], "bars");
        assert_eq!(walk(4.0, 8.0, 23.0), [12.0, 17.0, 21.0, 25.0], "every second bar line");
        let g = s.grid_lines(1.0);
        assert_eq!((g.nearest(12.4), g.ceil(12.1), g.ceil(16.6), g.at(12.7)), (12.5, 12.5, 17.0, 12.5));
    }

    #[test]
    fn audio_takes_lose_their_latency_and_keep_inside_the_punch() {
        // 4 frames a beat, a take of 8 beats (32 frames) from beat 0, frame k holding k
        let data: Vec<f32> = (0..32).flat_map(|k| [k as f32, k as f32]).collect();
        // two frames of latency: the take starts with what came in two frames later
        let mut s = Song::empty();
        s.tempo = 60.0;
        let (st, d) = trim_take(&s, 0.0, &data, 4.0, 2, None, None);
        assert_eq!(st, 0.0);
        assert_eq!(d[0], 2.0);
        assert_eq!(d.len(), 60);
        // punch in at beat 2 and out at beat 5: frames for beats 2..5 only
        let (st, d) = trim_take(&s, 0.0, &data, 4.0, 0, Some(2.0), Some(5.0));
        assert_eq!(st, 2.0);
        assert_eq!((d[0], d[d.len() - 1]), (8.0, 19.0));
        // a take wholly outside the punch leaves nothing
        let (_, d) = trim_take(&s, 0.0, &data, 4.0, 0, Some(10.0), None);
        assert!(d.is_empty());
    }

    /// A beat found from its seconds is the beat those seconds were measured to, also along a
    /// tempo that changes (#1134).
    #[test]
    fn a_beat_is_found_back_from_its_seconds() {
        let mut s = Song::empty();
        s.tempo = 90.0;
        assert!((beat_after(&s, 3.0, 2.0) - 6.0).abs() < 1e-9);
        s.master.auto.push(tempo_lane(&[(0.0, 120.0, 0.3), (8.0, 60.0, 0.3), (16.0, 200.0, 0.3)]));
        for (a, b) in [(0.0, 5.0), (3.3, 12.71), (10.0, 40.0)] {
            assert!((beat_after(&s, a, secs_between(&s, a, b)) - b).abs() < 1e-3, "{a} to {b}");
        }
    }

    #[test]
    fn undo_steps_get_names() {
        let a = Song::default_set();
        let mut b = a.clone();
        b.tempo += 2.0;
        assert!(describe_change(&a, &b).starts_with("Tempo"));
        let mut b = a.clone();
        b.tracks[0].volume_db -= 3.0;
        assert_eq!(describe_change(&a, &b), format!("{}: Volume", b.tracks[0].name));
        let mut b = a.clone();
        b.add_track(TrackKind::Audio, 0);
        assert!(describe_change(&a, &b).starts_with("Add Track"));
        let mut b = a.clone();
        b.tracks[1].solo = !b.tracks[1].solo;
        assert_eq!(describe_change(&a, &b), format!("{}: Solo", b.tracks[1].name));
        assert_eq!(describe_change(&a, &a.clone()), "Change");
    }

    /// A note split in two: each half keeps its part of a curve (a 0 -> +12 rise is heard once,
    /// half in each), meeting at the value at the cut.
    #[test]
    fn a_split_note_cuts_its_expression() {
        let mut e = Expr::default();
        e.add(0, 0.0, 0.0);
        e.add(0, 1.0, 12.0);
        let (a, b) = e.split(0.5);
        assert_eq!((a.value(0, 0.0), a.value(0, 1.0)), (Some(0.0), Some(6.0)));
        assert_eq!((b.value(0, 0.0), b.value(0, 1.0)), (Some(6.0), Some(12.0)));
        assert!((a.value(0, 0.5).unwrap() - 3.0).abs() < 1e-5 && (b.value(0, 0.5).unwrap() - 9.0).abs() < 1e-5);
        assert!(a.lane(1).is_empty() && b.lane(2).is_empty(), "lanes without points stay empty");
        // a full lane cut near its start: the right half still ends where the curve did
        let mut full = Expr::default();
        for k in 0..EXPR_PTS {
            full.add(0, k as f32 / (EXPR_PTS - 1) as f32, k as f32);
        }
        let (_, right) = full.split(0.05);
        assert_eq!(right.lane(0).len(), EXPR_PTS);
        assert_eq!(right.value(0, 1.0), Some((EXPR_PTS - 1) as f32));
    }

    /// A Set file saying a lane has more points than it holds can't crash an edit.
    #[test]
    fn an_overfull_expression_lane_is_held_to_its_size() {
        let mut e = Expr::default();
        for k in 0..EXPR_PTS {
            e.add(0, k as f32 / 8.0, 0.0);
        }
        e.n[0] = 40;
        e.set(0, EXPR_PTS - 1, 1.0, 1.0);
        e.remove(0, EXPR_PTS - 1);
        assert_eq!(e.lane(0).len(), EXPR_PTS - 1);
        assert!(e.add(0, 0.5, 0.0).is_some());
        let mut f = Expr { n: [200, 9, 0], ..Default::default() };
        f.tidy();
        assert_eq!(f.n, [EXPR_PTS as u8, EXPR_PTS as u8, 0]);
    }

    #[test]
    fn a_note_carries_its_own_expression() {
        let mut c = Clip::midi("e", [1, 2, 3], 4.0);
        c.notes.push(Note { pitch: 60, start: 1.0, len: 2.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        assert_eq!(expression_at(&c, 1.5), None, "no expression drawn yet");
        let e = &mut c.notes[0].expr;
        e.add(0, 0.0, 0.0);
        e.add(0, 1.0, 2.0);
        e.add(2, 0.5, 1.0);
        // halfway through the note: a semitone up, pressure at its point
        let (b, s, pr) = expression_at(&c, 2.0).expect("sounding");
        assert!((b - 1.0).abs() < 1e-4 && (s - 0.5).abs() < 1e-6 && (pr - 1.0).abs() < 1e-6);
        assert_eq!(expression_at(&c, 3.5), None, "after the note ends");
        // points stay in order; saving keeps them; a plain note saves nothing extra
        c.notes[0].expr.add(0, 0.5, -1.0);
        assert_eq!(c.notes[0].expr.lane(0).iter().map(|p| p[0]).collect::<Vec<_>>(), vec![0.0, 0.5, 1.0]);
        let back: Clip = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back.notes[0].expr, c.notes[0].expr);
        let plain = Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        assert!(!serde_json::to_string(&plain).unwrap().contains("expr"));
    }

    #[test]
    fn warped_audio_follows_its_own_tempo() {
        let mut c = Clip::midi("a", [1, 2, 3], 8.0);
        // not warped: beats run at the Set's tempo
        assert!((audio_secs(&c, 4.0, 120.0) - 2.0).abs() < 1e-9);
        c.warp = true;
        c.warp_bpm = 60.0;
        // warped: four beats of a 60 BPM loop are four seconds of its audio, whatever the Set
        assert!((audio_secs(&c, 4.0, 120.0) - 4.0).abs() < 1e-9);
        assert!((audio_secs(&c, 4.0, 90.0) - 4.0).abs() < 1e-9);
        // doubling its tempo doubles its length in beats (the same audio)
        set_warp_bpm(&mut c, 120.0);
        assert!((c.length - 16.0).abs() < 1e-9);
        assert_eq!(bpm_from_name("Funk Loop 96 BPM"), Some(96.0));
        assert_eq!(bpm_from_name("drums_124bpm_A"), Some(124.0));
        assert_eq!(bpm_from_name("Kick 01"), None);
        assert_eq!(bpm_from_name("BPM Pack drums 90bpm"), Some(90.0));
        // (a zone's sample: its own name, not its folder's - #1135)
        for path in ["D:\\Loops 120bpm\\drums 90bpm.wav", "/home/me/BPM Pack/drums 90 bpm.wav"] {
            assert_eq!(Zone::whole(AudioRef { path: path.into(), data: None }, 60).name_bpm(), Some(90.0), "{path}");
        }
        assert_eq!(Zone::whole(AudioRef { path: "/Loops 120bpm/drums.wav".into(), data: None }, 60).name_bpm(), None);
    }

    #[test]
    fn a_groove_moves_an_audio_clips_steps() {
        let mut c = Clip::midi("a", [1, 2, 3], 4.0);
        // eighths, every second one a tenth of a beat late
        c.audio_groove = Some((0.5, vec![0.0, 0.1]));
        // the straight off-beat (source 0.5) now sounds at 0.6
        assert!((ungroove(&c, 0.6) - 0.5).abs() < 1e-9);
        // downbeats stay; in between the audio stretches
        assert!((ungroove(&c, 1.0) - 1.0).abs() < 1e-9);
        assert!(ungroove(&c, 0.3) < 0.3);
        // and nothing moves without a groove
        c.audio_groove = None;
        assert_eq!(ungroove(&c, 0.6), 0.6);
        // pitch: an octave up doubles, the envelope adds to the knob
        c.transpose = 12.0;
        assert!((clip_pitch(&c, 0.0, 0.0) - 2.0).abs() < 1e-9);
        c.envelopes.push(AutoLane { target: AutoTarget::Transpose, points: vec![AutoPoint { beat: 0.0, value: 0.375, curve: 0.0 }], unlinked: 0.0 });
        assert!((clip_pitch(&c, 0.0, 0.0) - 1.0).abs() < 1e-6, "12 + (0.375 * 96 - 48) = 0");
        // an unlinked envelope loops on its own: a two-beat ramp read after five beats of play
        let mut l = AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }, AutoPoint { beat: 2.0, value: 1.0, curve: 0.0 }], unlinked: 0.0 };
        assert!((l.value_in_clip(1.0, 5.0) - 0.5).abs() < 1e-6, "linked reads the clip position");
        l.unlinked = 2.0;
        assert!((l.value_in_clip(1.0, 5.0) - 0.5).abs() < 1e-6 && (l.value_in_clip(0.0, 4.5) - 0.25).abs() < 1e-6, "unlinked reads its own loop");
        // sample offset: the middle is none, the top eight sixteenths ahead
        c.envelopes.push(AutoLane { target: AutoTarget::SampleOffset, points: vec![AutoPoint { beat: 0.0, value: 1.0, curve: 0.0 }], unlinked: 0.0 });
        assert!((clip_offset(&c, 0.0, 0.0) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn warp_markers_pin_the_audio_to_beats() {
        let mut c = Clip::midi("a", [1, 2, 3], 8.0);
        c.warp = true;
        c.warp_bpm = 120.0;
        // a marker at beat 4 pins the audio at 2 s; nothing moves yet
        let k = add_warp_marker(&mut c, 4.0, 120.0);
        assert!((audio_secs(&c, 2.0, 120.0) - 1.0).abs() < 1e-9);
        // dragged to beat 2: the first two seconds of audio now fit into two beats (twice as
        // fast), the audio after it carries on at the clip's own tempo from there
        move_warp_marker(&mut c, k, 2.0);
        assert!((audio_secs(&c, 1.0, 120.0) - 1.0).abs() < 1e-9);
        assert!((audio_secs(&c, 2.0, 120.0) - 2.0).abs() < 1e-9);
        assert!((audio_secs(&c, 4.0, 120.0) - 3.0).abs() < 1e-9);
        // a marker can't pass its neighbours
        add_warp_marker(&mut c, 6.0, 120.0);
        move_warp_marker(&mut c, 1, 1.0);
        assert!(c.warp_markers[1][0] > c.warp_markers[0][0]);
    }

    #[test]
    fn each_clip_keeps_its_own_tool_settings() {
        let mut a = Clip::midi("a", [1, 2, 3], 4.0);
        let b = Clip::midi("b", [1, 2, 3], 4.0);
        assert!(a.tool_set("gen:Euclidean", vec![16, 5, 0]));
        assert!(!a.tool_set("gen:Euclidean", vec![16, 5, 0]), "the same values change nothing");
        assert!(a.tool_set("gen", vec![1]));
        assert_eq!(a.tool_get("gen:Euclidean"), Some(&[16, 5, 0][..]));
        assert_eq!(b.tool_get("gen:Euclidean"), None);
        // saved with the clip; a clip without any leaves nothing in the file
        let back: Clip = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!(back.tool_get("gen"), Some(&[1][..]));
        assert!(!serde_json::to_string(&b).unwrap().contains("tools"));
    }

    #[test]
    fn delete_time_splits_crossing_clips_and_closes_the_gap() {
        // one clip 0..8, one 12..16; delete 4..8 (one bar)
        let mut s = song_with(&[(0.0, 8.0), (12.0, 4.0)]);
        s.delete_time(4.0, 4.0);
        let a: Vec<(f64, f64)> = s.tracks[0].arrangement.iter().map(|c| (c.start, c.len)).collect();
        assert_eq!(a, vec![(0.0, 4.0), (8.0, 4.0)]);
    }

    /// Copies share no clip id once the Set is tidied (the first keeps it), and a cut makes the
    /// right piece a clip of its own.
    #[test]
    fn every_clip_has_an_id_of_its_own() {
        let mut s = Song::empty();
        s.add_track(TrackKind::Midi, 0);
        s.fix();
        let c = Clip::midi("a", [0, 0, 0], 4.0);
        let first = c.id;
        s.tracks[0].slots[0] = Some(c.clone());
        s.tracks[0].arrangement.push(ArrClip::new(0.0, 8.0, c.clone()));
        s.tracks[0].arrangement.push(ArrClip::new(8.0, 4.0, c));
        s.fix();
        let ids: Vec<u64> = std::iter::once(s.tracks[0].slots[0].as_ref().unwrap().id).chain(s.tracks[0].arrangement.iter().map(|a| a.clip.id)).collect();
        assert_eq!(ids[0], first);
        assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(), 3, "{ids:?}");
        let (l, r) = s.tracks[0].arrangement[0].clone().split(4.0);
        assert_eq!(l.clip.id, ids[1]);
        assert_ne!(r.clip.id, l.clip.id);
        // Paste Time puts in new clips - even before the originals, which keep their ids
        let chunk = s.copy_time(0.0, 8.0);
        s.paste_time(0.0, &chunk);
        s.fix();
        let pasted = &s.tracks[0].arrangement[0];
        assert!(pasted.start < 1e-9 && pasted.clip.id != ids[1]);
        assert!(s.tracks[0].arrangement.iter().any(|a| a.clip.id == ids[1] && (a.start - 8.0).abs() < 1e-9));
        // a copied track's clips are new clips
        let mut t = s.tracks[0].clone();
        t.fresh_clip_ids();
        assert!(t.arrangement.iter().zip(&s.tracks[0].arrangement).all(|(a, b)| a.clip.id != b.clip.id));
    }

    #[test]
    fn duplicate_time_copies_the_range_after_itself() {
        let mut s = song_with(&[(0.0, 4.0), (4.0, 4.0)]);
        s.duplicate_time(0.0, 4.0);
        let a: Vec<(f64, f64)> = s.tracks[0].arrangement.iter().map(|c| (c.start, c.len)).collect();
        assert_eq!(a, vec![(0.0, 4.0), (4.0, 4.0), (8.0, 4.0)]);
    }

    /// Paste Time goes by whether each track is frozen when it is pasted, not when it was copied:
    /// copied unfrozen and frozen since, the MIDI clip goes into the kept original and none onto
    /// the render lane; copied frozen and unfrozen since, the original's MIDI clip comes back and
    /// none of the render's audio lands on the MIDI track (#1021).
    #[test]
    fn paste_time_matches_each_track_as_it_is_now() {
        let render = || {
            let mut r = Clip::midi("render", [0, 0, 0], 4.0);
            r.audio = Some(AudioRef { path: "render.wav".into(), data: None });
            r
        };
        let has = |clips: &[ArrClip], audio: bool, at: f64| clips.iter().any(|c| c.clip.audio.is_some() == audio && (c.start - at).abs() < 1e-9);
        // (1) copied unfrozen, frozen since
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, Clip::midi("notes", [0, 0, 0], 4.0))];
        let chunk = s.copy_time(0.0, 4.0);
        s.tracks[t].frozen = Some(Box::new(s.tracks[t].clone()));
        s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, render())];
        s.paste_time(4.0, &chunk);
        assert!(!s.tracks[t].arrangement.iter().any(|c| c.clip.audio.is_none()), "no MIDI clip on the render lane");
        assert!(has(&s.tracks[t].frozen.as_ref().unwrap().arrangement, false, 4.0), "the kept original holds the pasted MIDI clip");
        // (2) copied frozen, unfrozen since
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, Clip::midi("notes", [0, 0, 0], 4.0))];
        s.tracks[t].frozen = Some(Box::new(s.tracks[t].clone()));
        s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, render())];
        let chunk = s.copy_time(0.0, 4.0);
        let original = *s.tracks[t].frozen.take().unwrap();
        s.tracks[t] = original;
        s.paste_time(4.0, &chunk);
        assert!(!s.tracks[t].arrangement.iter().any(|c| c.clip.audio.is_some()), "no audio from the render on the MIDI track");
        assert!(has(&s.tracks[t].arrangement, false, 4.0), "the original's MIDI clip pasted");
    }

    #[test]
    fn cut_then_paste_time_restores_the_length() {
        let mut s = song_with(&[(0.0, 8.0)]);
        let chunk = s.copy_time(2.0, 2.0);
        s.delete_time(2.0, 2.0);
        assert!((s.arrangement_end() - 6.0).abs() < 1e-9);
        s.paste_time(2.0, &chunk);
        assert!((s.arrangement_end() - 8.0).abs() < 1e-9);
        // the middle piece keeps playing from where it was cut
        let mid = s.tracks[0].arrangement.iter().find(|c| (c.start - 2.0).abs() < 1e-9).unwrap();
        assert!((mid.offset - 2.0).abs() < 1e-9);
    }

    /// A bent fade copied, pasted, cut and duplicated keeps its bend - where an edit cuts a
    /// segment too, either side of the cut (#665).
    #[test]
    fn time_edits_keep_bent_automation() {
        let p = |beat: f64, value: f32, curve: f32| AutoPoint { beat, value, curve };
        let bent = AutoLane { target: AutoTarget::Volume, points: vec![p(0.0, 0.0, 0.8), p(8.0, 1.0, 0.0)], unlinked: 0.0 };
        let mut s = song_with(&[(0.0, 8.0)]);
        s.tracks[0].auto = vec![bent.clone()];
        let near = |got: f32, want: f32, what: &str| assert!((got - want).abs() < 0.03, "{what}: {got} not {want}");
        // a piece out of the middle, pasted after the end, plays as it did there
        let chunk = s.copy_time(2.0, 4.0);
        s.paste_time(8.0, &chunk);
        for t in [0.5, 1.0, 2.0, 3.0, 3.5] {
            near(s.tracks[0].auto[0].value_at(8.0 + t), bent.value_at(2.0 + t), &format!("pasted, {t} in"));
        }
        // a gap opened inside the fade: either side bends as before
        let mut s = song_with(&[(0.0, 8.0)]);
        s.tracks[0].auto = vec![bent.clone()];
        s.insert_time(4.0, 2.0);
        for b in [1.0, 2.0, 3.0, 3.9] {
            near(s.tracks[0].auto[0].value_at(b), bent.value_at(b), &format!("before the gap, {b}"));
        }
        for b in [4.5, 5.0, 6.0, 7.0] {
            near(s.tracks[0].auto[0].value_at(b + 2.0), bent.value_at(b), &format!("after the gap, {b}"));
        }
        // time cut from inside it: either side bends as before
        let mut s = song_with(&[(0.0, 8.0)]);
        s.tracks[0].auto = vec![bent.clone()];
        s.delete_time(2.0, 2.0);
        near(s.tracks[0].auto[0].value_at(1.0), bent.value_at(1.0), "before the cut");
        for b in [5.0, 6.0, 7.0] {
            near(s.tracks[0].auto[0].value_at(b - 2.0), bent.value_at(b), &format!("after the cut, {b}"));
        }
    }

    /// Copy and Duplicate Time over a range that starts on a step take the value after the
    /// step, not the one before it (#719).
    #[test]
    fn a_copy_starting_on_a_step_starts_after_it() {
        let p = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        let mut s = song_with(&[(0.0, 8.0)]);
        s.tracks[0].auto = vec![AutoLane { target: AutoTarget::Volume, points: vec![p(0.0, 0.2), p(4.0, 0.2), p(4.0, 0.9), p(8.0, 0.9)], unlinked: 0.0 }];
        s.duplicate_time(4.0, 4.0);
        let l = &s.tracks[0].auto[0];
        for b in [8.0, 9.0, 10.0, 11.9] {
            assert!((l.value_at(b) - 0.9).abs() < 1e-4, "the copy holds 0.9 at {b}: {}", l.value_at(b));
        }
    }
}

fn unreachable_device(uid: u64) -> Device {
    Device { uid, kind: "gain".into(), info: String::new(), on: true, params: vec![], preset: String::new(), sample: None, folded: false, pads: vec![], zones: vec![], pad_mix: vec![], sel_pad: 0, pad_view: 36, pads_by_note: true, show_chains: false, show_pad_panel: true, show_preset_name: true, hq: false, state: None, patch_no: 0, mod_target: None, mod_more: vec![], shown_params: vec![], sidechain: None, auto_select: false, kit_returns: vec![], chains: vec![], macro_maps: vec![], sel_chain: 0, sel_in_chain: 0, macro_vars: vec![], plugin: None }
}

#[cfg(test)]
mod auto_tests {
    use super::*;

    #[test]
    fn envelope_holds_and_interpolates() {
        let lane = AutoLane {
            target: AutoTarget::Volume,
            points: vec![AutoPoint { beat: 4.0, value: 0.25, curve: 0.0 }, AutoPoint { beat: 8.0, value: 0.75, curve: 0.0 }], unlinked: 0.0
        };
        assert!((lane.value_at(0.0) - 0.25).abs() < 1e-6, "holds before the first point");
        assert!((lane.value_at(4.0) - 0.25).abs() < 1e-6);
        assert!((lane.value_at(6.0) - 0.5).abs() < 1e-6, "interpolates between points");
        assert!((lane.value_at(8.0) - 0.75).abs() < 1e-6);
        assert!((lane.value_at(99.0) - 0.75).abs() < 1e-6, "holds after the last point");
    }

    #[test]
    fn volume_target_maps_db() {
        let mut t = Track::new(1, "T", TrackKind::Midi, CLIP_COLORS[0]);
        t.volume_db = 0.0;
        let norm = AutoTarget::Volume.current_norm(&t).unwrap();
        assert!((norm - 0.921).abs() < 0.01);
        assert!((AutoTarget::Volume.denorm(&t, norm).unwrap() - 0.0).abs() < 0.01);
        t.volume_db = -70.0;
        assert!(AutoTarget::Volume.current_norm(&t).unwrap() < 0.01);
    }
}

// ------------------------------------------------------------------ presets

/// Browser presets for the borrowed instruments and effects: (name, device kind, param overrides).
pub type Preset = (&'static str, &'static str, &'static [(&'static str, f32)]);

pub const INSTRUMENT_PRESETS: &[Preset] = &[
    ("Poly Synth", "subtractive_synth", &[]),
    // round 88: more sounds - guitars from the plucked-string model, and more basses, keys,
    // pads, leads and bells (AbleCraft's own settings and names)
    ("Nylon Guitar", "string_synth", &[("decay", 72.0), ("brightness", 32.0), ("position", 22.0), ("body", 72.0), ("release", 170.0), ("level", -4.0)]),
    ("Steel Guitar", "string_synth", &[("decay", 82.0), ("brightness", 72.0), ("position", 14.0), ("body", 55.0), ("release", 220.0), ("level", -5.0)]),
    ("Muted Guitar", "string_synth", &[("decay", 22.0), ("brightness", 40.0), ("position", 30.0), ("body", 50.0), ("release", 35.0), ("level", -3.0)]),
    ("Bright Guitar Pluck", "string_synth", &[("decay", 86.0), ("brightness", 88.0), ("position", 9.0), ("body", 35.0), ("release", 260.0), ("level", -6.0)]),
    ("Bass Guitar", "string_synth", &[("decay", 62.0), ("brightness", 24.0), ("position", 34.0), ("body", 28.0), ("release", 90.0), ("level", -2.0)]),
    ("Zither Pluck", "string_synth", &[("decay", 92.0), ("brightness", 60.0), ("position", 12.0), ("body", 85.0), ("release", 600.0), ("level", -7.0)]),
    ("Warm Tine Piano", "epiano", &[("tine", 35.0), ("hardness", 30.0), ("decay", 2600.0), ("release", 300.0), ("trem_depth", 0.0), ("level", -6.0)]),
    ("Tremolo Tines", "epiano", &[("tine", 55.0), ("hardness", 50.0), ("decay", 3200.0), ("release", 350.0), ("trem_rate", 5.0), ("trem_depth", 45.0), ("level", -6.0)]),
    ("Vibe Bars", "mallet_synth", &[("material", 80.0), ("decay", 2200.0), ("brightness", 60.0), ("hardness", 35.0), ("release", 700.0), ("level", -6.0)]),
    ("Hollow Marimba", "mallet_synth", &[("material", 15.0), ("decay", 600.0), ("brightness", 45.0), ("hardness", 55.0), ("release", 200.0), ("level", -5.0)]),
    ("FM Slap Bass", "fm_synth", &[("ratio", 1.0), ("index", 6.0), ("feedback", 15.0), ("mod_decay", 120.0), ("decay", 300.0), ("sustain", 40.0), ("release", 60.0), ("level", -6.0)]),
    ("FM Bell Pad", "fm_synth", &[("ratio", 3.5), ("index", 2.5), ("mod_decay", 2500.0), ("attack", 400.0), ("decay", 3000.0), ("sustain", 60.0), ("release", 2000.0), ("level", -12.0)]),
    ("Super Saw Lead", "wavetable_synth", &[("position", 85.0), ("detune", 45.0), ("cutoff", 6000.0), ("resonance", 15.0), ("attack", 5.0), ("sustain", 80.0), ("release", 250.0), ("level", -10.0)]),
    ("Wide Sweep Pad", "wavetable_synth", &[("position", 30.0), ("detune", 35.0), ("cutoff", 1200.0), ("resonance", 25.0), ("env_pos", 60.0), ("attack", 900.0), ("decay", 2500.0), ("sustain", 70.0), ("release", 2200.0), ("level", -12.0)]),
    ("Dirty Square Bass", "subtractive_synth", &[("osc1_wave", 2.0), ("osc2_wave", 2.0), ("osc2_semitones", -12.0), ("cutoff", 600.0), ("resonance", 30.0), ("filter_env_amount", 55.0), ("filter_decay", 160.0), ("amp_decay", 300.0), ("amp_sustain", 60.0), ("amp_release", 60.0), ("level", -6.0)]),
    ("Soft Choir Pad", "subtractive_synth", &[("osc1_wave", 3.0), ("osc2_wave", 0.0), ("osc2_detune", 18.0), ("cutoff", 1100.0), ("resonance", 5.0), ("amp_attack", 900.0), ("amp_decay", 2000.0), ("amp_sustain", 85.0), ("amp_release", 2400.0), ("filter_env_amount", 10.0), ("level", -11.0)]),
    ("Round Bass", "subtractive_synth", &[("osc1_wave", 0.0), ("osc2_wave", 1.0), ("osc2_semitones", -12.0), ("cutoff", 420.0), ("resonance", 35.0), ("filter_env_amount", 45.0), ("amp_decay", 260.0), ("amp_sustain", 55.0), ("amp_release", 80.0), ("filter_decay", 180.0), ("level", -4.0)]),
    ("Soft Pad", "subtractive_synth", &[("osc1_wave", 0.0), ("osc2_wave", 3.0), ("osc2_detune", 12.0), ("cutoff", 1400.0), ("resonance", 10.0), ("amp_attack", 600.0), ("amp_decay", 1500.0), ("amp_sustain", 80.0), ("amp_release", 1800.0), ("filter_env_amount", 15.0), ("level", -10.0)]),
    ("Glass Pluck", "subtractive_synth", &[("osc1_wave", 1.0), ("osc2_wave", 2.0), ("osc2_semitones", 12.0), ("cutoff", 900.0), ("resonance", 40.0), ("filter_env_amount", 70.0), ("filter_decay", 220.0), ("filter_sustain", 0.0), ("amp_decay", 420.0), ("amp_sustain", 0.0), ("amp_release", 300.0), ("level", -8.0)]),
    ("Bright Lead", "subtractive_synth", &[("osc1_wave", 0.0), ("osc2_wave", 0.0), ("osc2_detune", 18.0), ("cutoff", 3800.0), ("resonance", 30.0), ("glide", 60.0), ("amp_sustain", 90.0), ("level", -9.0)]),
    ("Sampler", "sampler", &[]),
    // ---- more Sounds (indices above stay fixed: templates and the demo refer to them)
    ("Sub Bass", "subtractive_synth", &[("osc1_wave", 2.0), ("osc2_wave", 2.0), ("osc2_semitones", -12.0), ("osc_mix", 35.0), ("cutoff", 300.0), ("resonance", 5.0), ("filter_env_amount", 10.0), ("amp_attack", 3.0), ("amp_sustain", 90.0), ("amp_release", 120.0), ("level", -3.0)]),
    ("Acid Bass", "subtractive_synth", &[("osc1_wave", 0.0), ("osc_mix", 0.0), ("cutoff", 350.0), ("resonance", 80.0), ("filter_env_amount", 85.0), ("filter_decay", 160.0), ("filter_sustain", 0.0), ("amp_decay", 200.0), ("amp_sustain", 60.0), ("glide", 70.0), ("level", -8.0)]),
    ("Wobble Bass", "subtractive_synth", &[("osc1_wave", 1.0), ("osc2_wave", 0.0), ("osc2_semitones", -12.0), ("cutoff", 700.0), ("resonance", 55.0), ("filter_env_amount", 40.0), ("filter_attack", 120.0), ("filter_decay", 400.0), ("amp_sustain", 85.0), ("level", -6.0)]),
    ("Electric Keys", "subtractive_synth", &[("osc1_wave", 2.0), ("osc2_wave", 3.0), ("osc2_semitones", 12.0), ("osc_mix", 30.0), ("cutoff", 2600.0), ("resonance", 5.0), ("amp_decay", 1400.0), ("amp_sustain", 20.0), ("amp_release", 500.0), ("velocity", 85.0), ("level", -8.0)]),
    ("Organ Bars", "subtractive_synth", &[("osc1_wave", 2.0), ("osc2_wave", 2.0), ("osc2_semitones", 12.0), ("osc2_detune", 2.0), ("osc_mix", 45.0), ("cutoff", 6000.0), ("filter_env_amount", 0.0), ("amp_attack", 4.0), ("amp_sustain", 100.0), ("amp_release", 40.0), ("velocity", 0.0), ("level", -10.0)]),
    ("Toy Piano", "subtractive_synth", &[("osc1_wave", 3.0), ("osc2_wave", 2.0), ("osc2_semitones", 19.0), ("osc_mix", 25.0), ("cutoff", 5000.0), ("amp_decay", 600.0), ("amp_sustain", 0.0), ("amp_release", 250.0), ("level", -9.0)]),
    ("Saw Lead", "subtractive_synth", &[("osc1_wave", 0.0), ("osc2_wave", 0.0), ("osc2_detune", 9.0), ("cutoff", 5200.0), ("resonance", 20.0), ("filter_env_amount", 20.0), ("amp_sustain", 95.0), ("amp_release", 150.0), ("level", -10.0)]),
    ("Square Lead", "subtractive_synth", &[("osc1_wave", 1.0), ("osc2_wave", 1.0), ("osc2_semitones", 12.0), ("osc_mix", 30.0), ("cutoff", 3000.0), ("glide", 40.0), ("amp_sustain", 90.0), ("level", -10.0)]),
    ("Warm Strings", "subtractive_synth", &[("osc1_wave", 0.0), ("osc2_wave", 0.0), ("osc2_detune", 22.0), ("cutoff", 1800.0), ("resonance", 5.0), ("filter_env_amount", 5.0), ("amp_attack", 450.0), ("amp_sustain", 90.0), ("amp_release", 1200.0), ("level", -11.0)]),
    ("Dark Pad", "subtractive_synth", &[("osc1_wave", 0.0), ("osc2_wave", 1.0), ("osc2_semitones", -12.0), ("osc2_detune", 15.0), ("cutoff", 650.0), ("resonance", 25.0), ("amp_attack", 1200.0), ("amp_sustain", 85.0), ("amp_release", 2500.0), ("level", -9.0)]),
    ("Brass Stab", "subtractive_synth", &[("osc1_wave", 0.0), ("osc2_wave", 0.0), ("osc2_detune", 6.0), ("cutoff", 900.0), ("resonance", 15.0), ("filter_env_amount", 60.0), ("filter_attack", 40.0), ("filter_decay", 350.0), ("amp_attack", 25.0), ("amp_sustain", 70.0), ("amp_release", 180.0), ("level", -9.0)]),
    ("Soft Mallet", "subtractive_synth", &[("osc1_wave", 2.0), ("osc2_wave", 3.0), ("osc2_semitones", 24.0), ("osc_mix", 20.0), ("cutoff", 3500.0), ("amp_attack", 1.0), ("amp_decay", 700.0), ("amp_sustain", 0.0), ("amp_release", 400.0), ("level", -7.0)]),
    ("Chord Stab", "subtractive_synth", &[("osc1_wave", 0.0), ("osc2_wave", 1.0), ("osc2_detune", 10.0), ("cutoff", 1500.0), ("resonance", 35.0), ("filter_env_amount", 50.0), ("filter_decay", 140.0), ("filter_sustain", 0.0), ("amp_decay", 220.0), ("amp_sustain", 0.0), ("amp_release", 120.0), ("level", -8.0)]),
    ("Noise Riser", "subtractive_synth", &[("osc1_wave", 0.0), ("osc2_wave", 1.0), ("osc2_detune", 45.0), ("cutoff", 300.0), ("resonance", 60.0), ("filter_env_amount", 100.0), ("filter_attack", 4000.0), ("filter_sustain", 100.0), ("amp_attack", 2000.0), ("amp_sustain", 100.0), ("amp_release", 800.0), ("level", -14.0)]),
    // ---- AbleCraft's own instruments (the first entry of each kind is the plain device)
    ("FM Synth", "fm_synth", &[]),
    ("FM Growl Bass", "fm_synth", &[("ratio", 1.0), ("index", 5.0), ("feedback", 35.0), ("mod_decay", 250.0), ("decay", 400.0), ("sustain", 70.0), ("release", 90.0), ("level", -8.0)]),
    ("FM Glass Bell", "fm_synth", &[("ratio", 3.5), ("index", 4.0), ("mod_decay", 900.0), ("attack", 1.0), ("decay", 2500.0), ("sustain", 0.0), ("release", 1500.0), ("level", -10.0)]),
    ("FM Reed Lead", "fm_synth", &[("ratio", 2.0), ("index", 2.5), ("feedback", 20.0), ("mod_decay", 3000.0), ("attack", 20.0), ("sustain", 85.0), ("release", 200.0), ("level", -10.0)]),
    ("FM Tine Keys", "fm_synth", &[("ratio", 14.0), ("index", 1.8), ("mod_decay", 120.0), ("decay", 1800.0), ("sustain", 15.0), ("release", 400.0), ("level", -8.0)]),
    ("Wavetable Synth", "wavetable_synth", &[]),
    ("Choir Morph Pad", "wavetable_synth", &[("position", 85.0), ("detune", 18.0), ("cutoff", 4000.0), ("env_pos", -20.0), ("attack", 900.0), ("decay", 2000.0), ("sustain", 85.0), ("release", 2200.0), ("level", -12.0)]),
    ("Buzz Saw Lead", "wavetable_synth", &[("position", 45.0), ("detune", 25.0), ("cutoff", 7000.0), ("resonance", 25.0), ("attack", 5.0), ("sustain", 90.0), ("release", 180.0), ("level", -12.0)]),
    ("Morph Bass", "wavetable_synth", &[("position", 20.0), ("detune", 6.0), ("cutoff", 900.0), ("resonance", 35.0), ("env_pos", 50.0), ("decay", 300.0), ("sustain", 60.0), ("release", 90.0), ("level", -8.0)]),
    ("Electric Piano", "epiano", &[]),
    ("Bright Tines", "epiano", &[("tine", 75.0), ("hardness", 70.0), ("decay", 2500.0), ("level", -7.0)]),
    ("Mellow Suitcase", "epiano", &[("tine", 20.0), ("hardness", 30.0), ("decay", 4000.0), ("trem_rate", 4.0), ("trem_depth", 60.0), ("level", -6.0)]),
    ("Mallet Physics", "mallet_synth", &[]),
    ("Wooden Bar", "mallet_synth", &[("material", 0.0), ("decay", 900.0), ("brightness", 40.0), ("hardness", 35.0)]),
    ("Metal Bowl", "mallet_synth", &[("material", 100.0), ("decay", 5000.0), ("brightness", 65.0), ("hardness", 20.0)]),
    ("Thumb Piano", "mallet_synth", &[("material", 55.0), ("decay", 700.0), ("brightness", 35.0), ("hardness", 60.0)]),
    ("String Physics", "string_synth", &[]),
    ("Nylon Pluck", "string_synth", &[("decay", 65.0), ("brightness", 35.0), ("position", 25.0), ("body", 70.0)]),
    ("Harp Pluck", "string_synth", &[("decay", 85.0), ("brightness", 55.0), ("position", 15.0), ("body", 30.0)]),
    ("Plucked Bass", "string_synth", &[("decay", 75.0), ("brightness", 25.0), ("position", 35.0), ("body", 55.0), ("level", -2.0)]),
    ("Kick Synth", "kick_synth", &[]),
    ("Deep Kick", "kick_synth", &[("tune", 45.0), ("decay", 700.0), ("pitch_env", 50.0)]),
    ("Punch Kick", "kick_synth", &[("tune", 60.0), ("decay", 260.0), ("pitch_env", 85.0), ("drive", 40.0)]),
    ("Snare Synth", "snare_synth", &[]),
    ("Tight Snare", "snare_synth", &[("tune", 220.0), ("decay", 140.0), ("snap", 75.0)]),
    ("Hi-Hat Synth", "hat_synth", &[]),
    ("Open Hat", "hat_synth", &[("decay", 450.0), ("tone", 40.0)]),
    ("Clap Synth", "clap_synth", &[]),
    ("Room Clap", "clap_synth", &[("decay", 600.0), ("spread", 80.0)]),
    ("Tom Synth", "tom_synth", &[]),
    ("Floor Tom", "tom_synth", &[("tune", 85.0), ("decay", 600.0)]),
    ("Cymbal Synth", "cymbal_synth", &[]),
    ("Ride Cymbal", "cymbal_synth", &[("tune", 6500.0), ("decay", 2600.0), ("tone", 65.0)]),
    // an empty sample kit: sixteen pads waiting for samples
    ("Drum Sampler Kit", "drum_kit", &[]),
    // the granular instruments (drop a sample on them)
    ("Multi Sampler", "multi_sampler", &[]),
    ("Cycle Blend", "cycle_blend", &[]),
    ("Duo Synth", "duo_synth", &[]),
    // (AbleCraft's own settings: each shows off one engine pairing and the expression slots)
    ("Duo Pluck Keys", "duo_synth", &[("a_type", 2.0), ("a_shape", 60.0), ("b_type", 3.0), ("b_shape", 40.0), ("b_level", 35.0), ("sustain", 0.0), ("decay", 1800.0), ("cutoff", 5000.0), ("f_env", 20.0)]),
    ("Duo Breath Pad", "duo_synth", &[("a_type", 0.0), ("a_shape", 40.0), ("b_type", 1.0), ("b_shape", 30.0), ("b_level", 25.0), ("attack", 900.0), ("release", 2500.0), ("cutoff", 1200.0), ("m3_src", 1.0), ("m3_dst", 1.0), ("m3_amt", 15.0), ("lfo_rate", 0.3)]),
    ("Duo Organ", "duo_synth", &[("a_type", 3.0), ("a_shape", 70.0), ("b_type", 3.0), ("b_pitch", 12.0), ("b_detune", 0.0), ("b_shape", 50.0), ("b_level", 45.0), ("sustain", 100.0), ("cutoff", 9000.0), ("f_env", 0.0)]),
    ("Duo Expressive Lead", "duo_synth", &[("a_shape", 66.0), ("b_shape", 100.0), ("b_detune", 12.0), ("cutoff", 900.0), ("res", 45.0), ("m1_amt", 80.0), ("m3_src", 5.0), ("m3_dst", 0.0), ("m3_amt", 4.0)]),
    ("One-Shot Sampler", "drum_sampler", &[]),
    // (AbleCraft's own settings: a pitched drop, a metallic ring, a dirty crunch)
    ("Sampled Drop", "drum_sampler", &[("pitch_env", 24.0), ("pitch_decay", 80.0), ("decay", 600.0)]),
    ("Ring Hit", "drum_sampler", &[("effect", 2.0), ("fx_amount", 70.0), ("fx_freq", 620.0), ("decay", 900.0)]),
    ("Crunch Hit", "drum_sampler", &[("effect", 5.0), ("fx_amount", 65.0), ("cutoff", 9000.0)]),
    ("FM Smear", "drum_sampler", &[("effect", 1.0), ("fx_amount", 40.0), ("fx_freq", 90.0)]),
    ("External Instrument", "ext_inst", &[]),
    ("Grain Player", "grain_player", &[]),
    ("Frozen Moment", "grain_player", &[("spray", 15.0), ("size", 120.0), ("density", 40.0), ("scan", 0.0), ("attack", 200.0), ("release", 1500.0)]),
    ("Stutter Grains", "grain_player", &[("spray", 5.0), ("size", 30.0), ("density", 12.0), ("shape", 3.0), ("attack", 2.0), ("release", 200.0)]),
    ("Grain Cloud", "grain_cloud", &[]),
    ("Slow Smear", "grain_cloud", &[("spray", 900.0), ("size", 400.0), ("density", 30.0), ("scan", 5.0), ("reverse", 40.0), ("octaves", 0.0), ("attack", 1500.0), ("release", 5000.0)]),
    ("Shimmer Cloud", "grain_cloud", &[("spray", 400.0), ("size", 180.0), ("density", 60.0), ("octaves", 45.0), ("pitch_spray", 8.0), ("cutoff", 9000.0)]),
];

/// The kinds of AbleCraft's own instruments, in the order the browser shows them with the
/// borrowed ones (each one's first preset is the plain device).
pub const OWN_INSTRUMENT_KINDS: &[&str] = &[
    "fm_synth", "wavetable_synth", "epiano", "mallet_synth", "string_synth",
    "kick_synth", "snare_synth", "hat_synth", "clap_synth", "tom_synth", "cymbal_synth", "drum_kit",
    "grain_player", "grain_cloud", "drum_sampler", "ext_inst", "duo_synth", "multi_sampler", "cycle_blend",
];

/// A finer Sounds tag inside a category (Bass > Synth Bass), for the second row of chips.
pub fn sound_subcategory(name: &str) -> Option<&'static str> {
    Some(match name {
        "Sub Bass" => "Sub Bass",
        "Round Bass" | "Acid Bass" | "Wobble Bass" | "FM Growl Bass" | "Morph Bass" => "Synth Bass",
        "Plucked Bass" => "Picked Bass",
        "Electric Keys" | "Bright Tines" | "Mellow Suitcase" | "FM Tine Keys" => "Electric Piano",
        "Organ Bars" => "Organ",
        "Toy Piano" => "Toy Keys",
        "Soft Mallet" | "Wooden Bar" | "Thumb Piano" => "Wooden",
        "Metal Bowl" | "FM Glass Bell" => "Metal",
        "Nylon Pluck" => "Nylon",
        "Harp Pluck" => "Harp",
        "Glass Pluck" => "Synth Pluck",
        "Deep Kick" | "Punch Kick" => "Kick",
        "Tight Snare" => "Snare",
        "Open Hat" => "Hi-Hat",
        "Room Clap" => "Clap",
        "Floor Tom" => "Tom",
        "Ride Cymbal" => "Cymbal",
        _ => return None,
    })
}

/// The Sounds category of each instrument preset (same order as [`INSTRUMENT_PRESETS`]).
pub fn sound_category(name: &str) -> &'static str {
    match name {
        "Round Bass" | "Sub Bass" | "Acid Bass" | "Wobble Bass" | "FM Growl Bass" | "Morph Bass" | "Plucked Bass" | "Bass Guitar" | "FM Slap Bass" | "Dirty Square Bass" => "Bass",
        "Soft Pad" | "Dark Pad" | "Choir Morph Pad" | "FM Bell Pad" | "Wide Sweep Pad" | "Soft Choir Pad" => "Pad",
        "Glass Pluck" | "Nylon Pluck" | "Harp Pluck" | "Nylon Guitar" | "Steel Guitar" | "Muted Guitar" | "Bright Guitar Pluck" | "Zither Pluck" => "Guitar & Plucked",
        "Bright Lead" | "Saw Lead" | "Square Lead" | "FM Reed Lead" | "Buzz Saw Lead" | "Super Saw Lead" => "Synth Lead",
        "Electric Keys" | "Organ Bars" | "Toy Piano" | "Bright Tines" | "Mellow Suitcase" | "FM Tine Keys" | "Warm Tine Piano" | "Tremolo Tines" => "Piano & Keys",
        "Warm Strings" => "Strings",
        "Brass Stab" => "Brass",
        "Soft Mallet" | "Wooden Bar" | "Metal Bowl" | "Thumb Piano" | "FM Glass Bell" | "Vibe Bars" | "Hollow Marimba" => "Mallets",
        "Deep Kick" | "Punch Kick" | "Tight Snare" | "Open Hat" | "Room Clap" | "Floor Tom" | "Ride Cymbal" => "Drums",
        "Chord Stab" => "Synth Rhythmic",
        "Noise Riser" => "Effects",
        _ => "Synth Keys",
    }
}

/// Presets for the audio effects, shown inside each effect in the browser.
pub const EFFECT_PRESETS: &[Preset] = &[
    // modulators (AbleCraft's own): map them after loading
    ("Slow Sweep", "mod_lfo", &[("sync", 1.0), ("sync_rate", 12.0), ("shape", 1.0), ("depth", 45.0)]),
    ("Quarter Pulse", "mod_lfo", &[("sync", 1.0), ("sync_rate", 8.0), ("shape", 4.0), ("depth", 35.0)]),
    ("Wobble 1/8", "mod_lfo", &[("sync", 1.0), ("sync_rate", 5.0), ("shape", 0.0), ("depth", 60.0)]),
    ("Random Steps", "mod_lfo", &[("sync", 1.0), ("sync_rate", 2.0), ("shape", 5.0), ("depth", 40.0)]),
    ("Gentle Drift", "mod_lfo", &[("sync", 0.0), ("rate", 0.15), ("shape", 0.0), ("depth", 20.0)]),
    ("Pumping Duck", "mod_env", &[("gain", 12.0), ("rise", 2.0), ("fall", 180.0), ("depth", -70.0)]),
    ("Follow Brighten", "mod_env", &[("gain", 6.0), ("rise", 15.0), ("fall", 300.0), ("depth", 50.0)]),
    ("Small Room", "room_reverb", &[("decay", 0.6), ("size", 25.0), ("mix", 20.0), ("pre_delay", 5.0)]),
    ("Large Hall", "room_reverb", &[("decay", 4.5), ("size", 95.0), ("mix", 30.0), ("pre_delay", 35.0), ("damping", 5000.0)]),
    ("Ambience", "room_reverb", &[("decay", 1.0), ("size", 60.0), ("mix", 15.0), ("diffusion", 90.0)]),
    ("Bright Plate", "plate_reverb", &[("decay", 1.8), ("damping", 16000.0), ("mix", 25.0)]),
    ("Vocal Plate", "plate_reverb", &[("decay", 2.2), ("pre_delay", 60.0), ("low_cut", 250.0), ("mix", 22.0)]),
    ("Slapback", "mod_delay", &[("time", 110.0), ("feedback", 5.0), ("mix", 25.0)]),
    ("Dub Echo", "mod_delay", &[("time", 375.0), ("feedback", 65.0), ("mix", 35.0), ("lpf", 2500.0)]),
    ("Tape Wobble", "mod_delay", &[("time", 300.0), ("feedback", 40.0), ("mod_rate", 0.6), ("mod_depth", 40.0), ("lpf", 5000.0)]),
    ("Gentle Glue", "compressor", &[("threshold", -18.0), ("ratio", 2.0), ("attack", 30.0), ("release", 200.0), ("makeup", 2.0)]),
    ("Punchy Drums", "compressor", &[("threshold", -24.0), ("ratio", 6.0), ("attack", 15.0), ("release", 80.0), ("makeup", 5.0)]),
    ("Vocal Leveler", "compressor", &[("threshold", -22.0), ("ratio", 3.0), ("attack", 5.0), ("release", 150.0), ("makeup", 4.0)]),
    ("Warm Tape", "saturator", &[("drive", 8.0), ("tone", 9000.0), ("output", -3.0)]),
    ("Hard Clip", "saturator", &[("drive", 24.0), ("bias", 15.0), ("output", -10.0)]),
    ("Wide Chorus", "chorus", &[("rate", 0.4), ("depth", 70.0), ("spread", 100.0), ("mix", 45.0)]),
    ("Jet Flange", "flanger", &[("rate", 0.12), ("depth", 90.0), ("feedback", 75.0)]),
    ("Slow Phase", "phaser", &[("rate", 0.15), ("depth", 80.0), ("feedback", 50.0)]),
    ("Retro 8-Bit", "lofi", &[("bits", 6.0), ("sample_rate", 8000.0)]),
    ("Loud Master", "maximizer", &[("threshold", -6.0), ("ceiling", -0.3)]),
    ("Wooden Box", "resonant_body", &[("type", 1.0), ("tune", 180.0), ("decay", 40.0), ("material", 30.0)]),
    ("Steel Plate", "resonant_body", &[("type", 4.0), ("tune", 320.0), ("decay", 80.0), ("material", 85.0), ("inharm", 30.0)]),
    ("Robot Voice", "vocoder", &[("carrier", 2.0), ("pitch", 90.0), ("release", 20.0)]),
    ("Whisper", "vocoder", &[("carrier", 0.0), ("release", 60.0), ("formant", 3.0)]),
    ("Gritty Bus", "multi_drive", &[("routing", 1.0), ("drive1", 9.0), ("drive2", 4.0), ("tone", 20.0)]),
    ("Feedback Scream", "multi_drive", &[("routing", 1.0), ("feedback", 70.0), ("fb_time", 8.0), ("drive1", 18.0)]),
    ("Cathedral", "dual_reverb", &[("algorithm", 0.0), ("decay", 9.0), ("size", 95.0), ("mix", 35.0)]),
    ("Shimmer Pad", "dual_reverb", &[("algorithm", 2.0), ("decay", 7.0), ("shimmer", 60.0), ("mix", 45.0)]),
    ("Frozen Moment", "spectral_time", &[("freeze", 1.0), ("mix", 70.0)]),
    ("Smeared Echoes", "spectral_time", &[("time", 400.0), ("tilt", 60.0), ("spray", 40.0), ("feedback", 60.0)]),
    ("Haze", "spectral_blur", &[("amount", 85.0), ("halo", 60.0), ("mix", 60.0)]),
    ("Drone in C", "spectral_resonator", &[("pitch", 36.0), ("harmonics", 24.0), ("decay", 3000.0)]),
    ("Snappy Drums", "band_shaper", &[("low_attack", 40.0), ("mid_attack", 50.0), ("high_attack", 30.0), ("mid_sustain", -30.0)]),
    ("Warm Master", "color_limiter", &[("gain", 4.0), ("saturation", 45.0), ("color", -20.0)]),
    ("Hard Tune", "pitch_correct", &[("speed", 1.0), ("scale", 1.0)]),
    ("Gentle Tune", "pitch_correct", &[("speed", 120.0), ("amount", 70.0)]),
];

pub const DRUM_PRESETS: &[Preset] = &[
    ("Electro Kit", "drum_synth", &[]),
    ("Deep Kit", "drum_synth", &[("kick_tune", -4.0), ("kick_decay", 900.0), ("snare_tune", -3.0), ("snare_snappy", 40.0), ("tom_tune", -5.0)]),
    ("Tight Kit", "drum_synth", &[("kick_decay", 220.0), ("kick_tune", 3.0), ("snare_decay", 130.0), ("snare_snappy", 85.0), ("hat_decay", 40.0), ("open_hat_decay", 250.0)]),
    // round 88: more drum sets
    ("Boomy 808 Kit", "drum_synth", &[("kick_tune", -7.0), ("kick_decay", 1600.0), ("snare_tune", -2.0), ("snare_snappy", 55.0), ("hat_decay", 35.0), ("open_hat_decay", 300.0), ("tom_tune", -6.0)]),
    ("Lo-Fi Dusty Kit", "drum_synth", &[("kick_tune", -2.0), ("kick_decay", 380.0), ("snare_tune", -5.0), ("snare_snappy", 30.0), ("snare_decay", 260.0), ("hat_decay", 60.0), ("cymbal_decay", 700.0)]),
    ("Bright Pop Kit", "drum_synth", &[("kick_tune", 2.0), ("kick_decay", 420.0), ("snare_tune", 4.0), ("snare_snappy", 75.0), ("hat_decay", 70.0), ("open_hat_decay", 420.0), ("tom_tune", 3.0)]),
    ("Deep House Kit", "drum_synth", &[("kick_tune", -3.0), ("kick_decay", 650.0), ("snare_snappy", 60.0), ("hat_decay", 45.0), ("open_hat_decay", 380.0), ("cymbal_decay", 1200.0)]),
];

/// A preset by its name (instruments, effects or drum kits). The demo Set and the templates
/// pick their sounds this way: by list position they drifted when presets were added, and the
/// demo's "2 Bass" had become the Nylon Guitar's settings on a synth.
pub fn preset_named(name: &str) -> &'static Preset {
    INSTRUMENT_PRESETS.iter().chain(EFFECT_PRESETS).chain(DRUM_PRESETS).find(|p| p.0 == name).unwrap_or(&INSTRUMENT_PRESETS[0])
}

pub fn apply_preset(d: &mut Device, p: &Preset) {
    for (id, v) in p.2 {
        d.set(id, *v);
    }
    d.preset = if p.0 == device_title(p.1) { String::new() } else { p.0.into() };
}

// ------------------------------------------------------------------ demo set

/// A small original demo set so the program opens with something to play.
pub fn demo_song() -> Song {
    let mut s = Song::empty();
    s.tempo = 122.0;
    // the reference Set is in C Major with Scale Mode on
    s.key = 0;
    s.scale = 0;
    s.scale_on = true;
    let bar = 4.0;

    // drums
    let di = s.add_track(TrackKind::Midi, 0);
    let mut kit = s.device("drum_synth").unwrap_or_else(|| unreachable_device(0));
    apply_preset(&mut kit, &DRUM_PRESETS[0]);
    let comp = s.device("compressor");
    {
        let t = &mut s.tracks[di];
        t.name = "1 Drums".into();
        t.color = CLIP_COLORS[0];
        t.devices.push(kit);
        t.devices.extend(comp);
        t.sends = vec![0.08, 0.0];
    }
    let mut groove = Clip::midi("Groove", CLIP_COLORS[0], bar * 2.0);
    for b in 0..8 {
        let st = b as f64;
        groove.notes.push(Note { pitch: 36, start: st, len: 0.25, vel: if b % 4 == 0 { 120 } else { 105 }, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        groove.notes.push(Note { pitch: 42, start: st + 0.5, len: 0.25, vel: 80, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        if b % 2 == 1 {
            groove.notes.push(Note { pitch: 38, start: st, len: 0.25, vel: 110, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
    }
    groove.notes.push(Note { pitch: 46, start: 7.5, len: 0.5, vel: 90, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
    groove.notes.push(Note { pitch: 39, start: 7.75, len: 0.25, vel: 70, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
    let mut basic = Clip::midi("Four Floor", CLIP_COLORS[0], bar);
    for b in 0..4 {
        basic.notes.push(Note { pitch: 36, start: b as f64, len: 0.25, vel: 115, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        basic.notes.push(Note { pitch: 42, start: b as f64 + 0.5, len: 0.25, vel: 70, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
    }
    let mut fill = groove.clone();
    fill.name = "Fill".into();
    fill.color = CLIP_COLORS[0];
    for k in 0..8 {
        fill.notes.push(Note { pitch: [50, 48, 45, 43][k / 2], start: 6.0 + k as f64 * 0.25, len: 0.25, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
    }
    fill.notes.push(Note { pitch: 49, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });

    // bass
    let bi = s.add_track(TrackKind::Midi, 1);
    let mut synth = s.device("subtractive_synth").unwrap_or_else(|| unreachable_device(0));
    apply_preset(&mut synth, preset_named("Round Bass"));
    let sat = s.device("saturator");
    let mut flt = s.device("auto_filter");
    if let Some(f) = &mut flt {
        f.set("freq", 900.0);
        f.set("res", 35.0);
        f.set("lfo_amount", 30.0);
        f.set("lfo_sync", 1.0);
        f.set("lfo_sync_rate", 11.0);
    }
    let flt_uid = flt.as_ref().map(|f| f.uid);
    {
        let t = &mut s.tracks[bi];
        t.name = "2 Bass".into();
        t.color = CLIP_COLORS[2];
        t.devices.push(synth);
        t.devices.extend(sat);
        t.devices.extend(flt);
        t.volume_db = -3.0;
    }
    let mut line = Clip::midi("Bassline", CLIP_COLORS[2], bar * 2.0);
    let seq: [(f64, u8); 10] = [(0.0, 33), (0.75, 33), (1.5, 45), (2.0, 33), (3.0, 36), (4.0, 29), (4.75, 29), (5.5, 41), (6.0, 31), (7.0, 31)];
    for (st, p) in seq {
        line.notes.push(Note { pitch: p, start: st, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
    }
    let mut root = Clip::midi("Root Pulse", CLIP_COLORS[2], bar);
    for k in 0..8 {
        root.notes.push(Note { pitch: 33, start: k as f64 * 0.5 + 0.5, len: 0.25, vel: 95, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
    }

    // keys
    let ki = s.add_track(TrackKind::Midi, 2);
    let mut pad = s.device("subtractive_synth").unwrap_or_else(|| unreachable_device(0));
    apply_preset(&mut pad, preset_named("Soft Pad"));
    let chorus = s.device("chorus");
    {
        let t = &mut s.tracks[ki];
        t.name = "3 Keys".into();
        t.color = CLIP_COLORS[3];
        t.devices.push(pad);
        t.devices.extend(chorus);
        t.sends = vec![0.35, 0.12];
        t.volume_db = -4.0;
    }
    let mut chords = Clip::midi("Chords", CLIP_COLORS[3], bar * 2.0);
    for (i, chord) in [[57u8, 60, 64, 67], [53, 57, 60, 64], [55, 59, 62, 65], [55, 59, 62, 67]].iter().enumerate() {
        for &p in chord {
            chords.notes.push(Note { pitch: p, start: i as f64 * 2.0, len: 1.9, vel: 85, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
    }
    let mut stabs = Clip::midi("Stabs", CLIP_COLORS[3], bar);
    for st in [0.5, 1.5, 2.5, 3.25] {
        for p in [69u8, 72, 76] {
            stabs.notes.push(Note { pitch: p, start: st, len: 0.25, vel: 90, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
    }

    // lead
    let li = s.add_track(TrackKind::Midi, 3);
    let mut lead = s.device("subtractive_synth").unwrap_or_else(|| unreachable_device(0));
    apply_preset(&mut lead, preset_named("Glass Pluck"));
    let mut echo = s.device("tempo_echo");
    if let Some(e) = &mut echo {
        e.set("ping_pong", 1.0);
        e.set("mix", 28.0);
    }
    {
        let t = &mut s.tracks[li];
        t.name = "4 Pluck".into();
        t.color = CLIP_COLORS[1];
        t.devices.push(lead);
        t.devices.extend(echo);
        t.sends = vec![0.2, 0.3];
        t.volume_db = -6.0;
    }
    let mut arp = Clip::midi("Arp", CLIP_COLORS[1], bar * 2.0);
    let pat = [69u8, 72, 76, 79, 76, 72];
    for k in 0..16 {
        arp.notes.push(Note { pitch: pat[k % pat.len()], start: k as f64 * 0.5, len: 0.4, vel: 80 + (k % 3) as u8 * 10, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
    }

    // audio track (empty, for samples dropped from the browser)
    let ai = s.add_track(TrackKind::Audio, 4);
    s.tracks[ai].name = "5 Audio".into();
    s.tracks[ai].color = CLIP_COLORS[11];

    // main output chain
    let eq = s.device("eq_7band");
    let lim = s.device("maximizer");
    let spec = s.device("spectrum");
    s.master.devices.extend(eq);
    s.master.devices.extend(lim);
    s.master.devices.extend(spec);
    s.locators = vec![Locator { beat: 0.0, name: "Intro".into() }, Locator { beat: 16.0, name: "Groove".into() }, Locator { beat: 48.0, name: "Fill".into() }];

    // session layout
    s.tracks[di].slots[0] = Some(basic.clone());
    s.tracks[di].slots[1] = Some(groove.clone());
    s.tracks[di].slots[2] = Some(groove.clone());
    s.tracks[di].slots[3] = Some(fill.clone());
    s.tracks[bi].slots[1] = Some(root.clone());
    s.tracks[bi].slots[2] = Some(line.clone());
    s.tracks[bi].slots[3] = Some(line.clone());
    s.tracks[ki].slots[0] = Some(chords.clone());
    s.tracks[ki].slots[2] = Some(chords.clone());
    s.tracks[ki].slots[3] = Some(stabs.clone());
    s.tracks[li].slots[2] = Some(arp.clone());
    s.tracks[li].slots[3] = Some(arp.clone());
    s.scenes[0].name = "Intro".into();
    s.scenes[1].name = "Build".into();
    s.scenes[2].name = "Main".into();
    s.scenes[3].name = "Peak".into();

    // arrangement
    let place = |c: &Clip, start: f64, len: f64| ArrClip::new(start, len, c.clone());
    s.tracks[di].arrangement = vec![place(&basic, 0.0, 16.0), place(&groove, 16.0, 32.0), place(&fill, 48.0, 8.0)];
    s.tracks[bi].arrangement = vec![place(&root, 8.0, 8.0), place(&line, 16.0, 40.0)];
    s.tracks[ki].arrangement = vec![place(&chords, 0.0, 32.0), place(&stabs, 32.0, 16.0), place(&chords, 48.0, 8.0)];
    s.tracks[li].arrangement = vec![place(&arp, 24.0, 32.0)];
    s.loop_start = 16.0;
    s.loop_len = 16.0;

    // automation: the keys swell into the drop, the bass filter sweeps open
    s.tracks[ki].auto.push(AutoLane {
        target: AutoTarget::Volume,
        points: vec![
            AutoPoint { beat: 0.0, value: volume_norm(-14.0), curve: 0.0 },
            AutoPoint { beat: 16.0, value: volume_norm(-14.0), curve: 0.0 },
            AutoPoint { beat: 32.0, value: volume_norm(-4.0), curve: 0.0 },
            AutoPoint { beat: 44.0, value: volume_norm(-4.0), curve: 0.0 },
            AutoPoint { beat: 48.0, value: volume_norm(-9.0), curve: 0.0 },
        ], unlinked: 0.0
    });
    if let Some(uid) = flt_uid {
        let prep = {
            let t = &s.tracks[bi];
            t.devices.iter().find(|d| d.uid == uid).and_then(|d| {
                let info = d.info()?;
                let idx = info.params.iter().position(|p| p.id == "freq")?;
                let pi = &info.params[idx];
                Some((idx, pi.to_normalized(700.0), pi.to_normalized(2400.0)))
            })
        };
        if let Some((idx, lo, hi)) = prep {
            s.tracks[bi].auto.push(AutoLane {
                target: AutoTarget::Device { dev: uid, param: idx as u8 },
                points: vec![
                    AutoPoint { beat: 0.0, value: lo, curve: 0.0 },
                    AutoPoint { beat: 24.0, value: lo, curve: 0.0 },
                    AutoPoint { beat: 40.0, value: hi, curve: 0.0 },
                    AutoPoint { beat: 56.0, value: lo, curve: 0.0 },
                ], unlinked: 0.0
            });
        }
    }
    // (the same clip sits in several places: each copy gets an id of its own, so editing one
    // never jumps to its twin)
    s.fix();
    s
}

// ------------------------------------------------------------------ libraries

/// Tunings for the browser's Tunings section: (name, how far each of the twelve notes above
/// the Set's key lies from equal temperament, in cents). Historical temperaments computed from
/// their interval ratios.
pub const TUNINGS: &[(&str, [f32; 12])] = &[
    ("12-TET (Equal Temperament)", [0.0; 12]),
    ("Just Intonation", [0.0, 11.73, 3.91, 15.64, -13.69, -1.96, -9.78, 1.96, 13.69, -15.64, 17.6, -11.73]),
    ("Pythagorean", [0.0, -9.78, 3.91, -5.87, 7.82, -1.96, 11.73, 1.96, -7.82, 5.87, -3.91, 9.78]),
    ("Quarter-comma Meantone", [0.0, -23.95, -6.84, 10.26, -13.69, 3.42, -20.53, -3.42, -27.37, -10.26, 6.84, -17.11]),
    ("Werckmeister III", [0.0, -9.78, -7.82, -5.87, -9.78, -1.96, -11.73, -3.91, -7.82, -11.73, -3.91, -7.82]),
];

/// The cents table of a tuning by name (equal temperament when the name is unknown).
pub fn tuning_table(name: &str) -> [f32; 12] {
    TUNINGS.iter().find(|t| t.0 == name).map(|t| t.1).unwrap_or([0.0; 12])
}

/// A track's own tuning as a 128-note table (from the Set's key), or None when it plays in the
/// Set's.
pub fn track_tuning_table(s: &Song, t: &Track) -> Option<[f32; 128]> {
    if t.tuning_scale.len() >= 2 {
        return Some(scale_table(&t.tuning_scale, s.key));
    }
    if t.tuning.is_empty() || !TUNINGS.iter().any(|x| x.0 == t.tuning) {
        return None;
    }
    let twelve = tuning_table(&t.tuning);
    Some(std::array::from_fn(|n| twelve[(n as i32 - s.key as i32).rem_euclid(12) as usize]))
}

/// The Set's tuning as each MIDI note's distance from equal temperament (cents).
pub fn song_tuning_table(s: &Song) -> [f32; 128] {
    if s.tuning_scale.len() >= 2 {
        return scale_table(&s.tuning_scale, s.key);
    }
    let twelve = song_tuning(s);
    std::array::from_fn(|n| twelve[(n as i32 - s.key as i32).rem_euclid(12) as usize])
}

/// A scale of any size as a 128-note table: `scale` holds each step's pitch in cents above the
/// key (the last being the repeat interval). The key in the middle octave (MIDI 60 + key)
/// keeps its usual pitch; each note above or below is one step of the scale.
pub fn scale_table(scale: &[f32], key: u8) -> [f32; 128] {
    let n = scale.len().max(1) as i32;
    let period = scale.last().copied().unwrap_or(1200.0);
    let deg = |d: i32| if d == 0 { 0.0 } else { scale[(d - 1) as usize] };
    let reference = 60 + (key % 12) as i32;
    std::array::from_fn(|m| {
        let steps = m as i32 - reference;
        let cents = steps.div_euclid(n) as f32 * period + deg(steps.rem_euclid(n));
        (cents - steps as f32 * 100.0).clamp(-9600.0, 9600.0)
    })
}

/// The Set's tuning table: one loaded from a file, or a built-in one by name.
pub fn song_tuning(s: &Song) -> [f32; 12] {
    if s.tuning_cents.len() == 12 {
        let mut t = [0.0; 12];
        t.copy_from_slice(&s.tuning_cents);
        t
    } else {
        tuning_table(&s.tuning)
    }
}

/// Swing grooves for the browser: (name, grid in beats, swing percent 50..75).
pub const GROOVES: &[(&str, f64, f64)] = &[
    ("Straight 8ths", 0.5, 50.0),
    ("Swing 8ths 55", 0.5, 55.0),
    ("Swing 8ths 60", 0.5, 60.0),
    ("Swing 8ths 66", 0.5, 66.0),
    ("Straight 16ths", 0.25, 50.0),
    ("Swing 16ths 54", 0.25, 54.0),
    ("Swing 16ths 58", 0.25, 58.0),
    ("Swing 16ths 62", 0.25, 62.0),
    ("Swing 16ths 66", 0.25, 66.0),
    ("Shuffle 16ths 71", 0.25, 71.0),
];

/// Starting Sets in the Templates library.
pub const TEMPLATES: &[&str] = &["Default Set", "Demo Song", "Beat Starter", "Band Recording"];

pub fn template_song(i: usize) -> Song {
    match i {
        1 => demo_song(),
        2 => {
            let mut s = Song::default_set();
            s.tempo = 124.0;
            if let Some(mut d) = s.device("drum_synth") {
                apply_preset(&mut d, &DRUM_PRESETS[0]);
                s.tracks[0].devices.push(d);
                s.tracks[0].name = "1 Drums".into();
            }
            if let Some(mut d) = s.device("subtractive_synth") {
                apply_preset(&mut d, preset_named("Round Bass"));
                s.tracks[1].devices.push(d);
                s.tracks[1].name = "2 Bass".into();
            }
            s
        }
        3 => {
            let mut s = Song::default_set();
            for (i, n) in ["1 Keys", "2 Lead", "3 Vocal", "4 Guitar"].iter().enumerate() {
                s.tracks[i].name = (*n).into();
            }
            if let Some(mut d) = s.device("subtractive_synth") {
                apply_preset(&mut d, preset_named("Soft Pad"));
                s.tracks[0].devices.push(d);
            }
            if let Some(mut d) = s.device("subtractive_synth") {
                apply_preset(&mut d, preset_named("Bright Lead"));
                s.tracks[1].devices.push(d);
            }
            for t in 2..4 {
                if let Some(d) = s.device("compressor") {
                    s.tracks[t].devices.push(d);
                }
                s.tracks[t].monitor = 1;
            }
            s
        }
        _ => Song::default_set(),
    }
}

/// Ready-made MIDI clips for the Clips library: (group, name, clip). Taken from the demo
/// song's own clips, so they are AbleCraft's own material.
pub fn library_clips() -> Vec<(String, String, Clip)> {
    let demo = demo_song();
    let mut out: Vec<(String, String, Clip)> = vec![];
    for t in &demo.tracks {
        if t.kind != TrackKind::Midi {
            continue;
        }
        let group = t.name.split_once(' ').map(|(_, n)| n.to_string()).unwrap_or_else(|| t.name.clone());
        for c in t.slots.iter().flatten() {
            if !out.iter().any(|(g, n, _)| *g == group && *n == c.name) {
                out.push((group.clone(), c.name.clone(), c.clone()));
            }
        }
    }
    out
}
#[cfg(test)]
mod set_tests {
    use super::*;

    #[test]
    fn a_new_set_takes_one_of_twelve_colour_schemes_with_paired_families() {
        let schemes: std::collections::HashSet<[[u8; 3]; 7]> = (0..100u64).map(set_color_scheme).collect();
        assert_eq!(schemes.len(), 12, "there should be a fixed set of schemes");
        let s = Song::default_set_with(5);
        assert_eq!(s.tracks.len(), 4);
        // the two MIDI tracks are palette neighbours, and so are the two audio tracks
        let idx = |c: [u8; 3]| CLIP_COLORS.iter().position(|x| *x == c).unwrap();
        let n = CLIP_COLORS.len();
        assert_eq!((idx(s.tracks[0].color) + 1) % n, idx(s.tracks[1].color));
        assert_eq!((idx(s.tracks[2].color) + 1) % n, idx(s.tracks[3].color));
    }

    #[test]
    fn inserting_a_track_renumbers_the_numbered_names_after_it() {
        let mut s = Song::default_set_with(1);
        s.add_track(TrackKind::Audio, 1);
        let names: Vec<&str> = s.tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["1 MIDI", "2 Audio", "3 MIDI", "4 Audio", "5 Audio"]);
    }
}
// ------------------------------------------------------------------ routing

/// Every In/Out tag now, by id: tracks ("3-Keys") and returns ("A-Reverb").
pub fn route_tags(song: &Song) -> Vec<(u64, String)> {
    let mut v: Vec<(u64, String)> = song.tracks.iter().enumerate().map(|(i, t)| (t.uid, track_tag(i, t))).collect();
    v.extend(song.returns.iter().enumerate().map(|(k, r)| (r.uid, format!("{}-{}", return_letter(k), r.name.split_once(' ').map(|(_, x)| x).unwrap_or(&r.name)))));
    v
}

/// Tags name a track by its place and name, so an insert, a delete, a move or a rename changes
/// them: every input and output that named a track by its tag in `before` names it by its tag
/// now (all at once, from `before`), and one that named a track now gone is cleared (back to
/// the default) - never left to land on another track of that number or name. Returns whether
/// any changed.
pub fn retag_routes(song: &mut Song, before: &[(u64, String)]) -> bool {
    let now = route_tags(song);
    let map: Vec<(String, String)> = before
        .iter()
        .filter_map(|(u, old)| match now.iter().find(|(v, _)| v == u) {
            Some((_, new)) if new != old => Some((old.clone(), new.clone())),
            None => Some((old.clone(), String::new())),
            _ => None,
        })
        .collect();
    if map.is_empty() {
        return false;
    }
    let mut changed = false;
    for t in song.all_tracks_mut() {
        for f in [&mut t.input, &mut t.output] {
            if let Some((_, n)) = map.iter().find(|(o, _)| o == f) {
                *f = n.clone();
                changed = true;
            }
        }
    }
    changed
}

/// How a track is named in the In/Out lists: "number-name" ("3-Keys"), like the original's.
pub fn track_tag(i: usize, t: &Track) -> String {
    format!("{}-{}", i + 1, t.name.split_once(' ').map(|(_, rest)| rest).unwrap_or(&t.name))
}

/// Where a track's "Audio From" takes its sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioSrc {
    /// Another track's sound after its devices (before its fader).
    Track(usize),
    /// A return track's output (one 64-frame block later).
    Return(usize),
    /// The main output (Main, or Resampling), one block later.
    Main,
}

/// The routing picked in the tracks' In/Out choosers, resolved to track indexes, and an order
/// to work through the tracks so every source is done before the tracks it feeds. A choice
/// that would feed a track back into itself is left out (the original doesn't allow loops).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoutePlan {
    pub order: Vec<usize>,
    /// Audio To another track: this track's sound (after its fader) goes there instead of Main.
    pub audio_to: Vec<Option<usize>>,
    pub audio_from: Vec<Option<AudioSrc>>,
    /// MIDI To another track (a MIDI track without an instrument) and MIDI From another track.
    pub midi_to: Vec<Option<usize>>,
    pub midi_from: Vec<Option<usize>>,
}

impl RoutePlan {
    pub fn is_plain(&self) -> bool {
        self.audio_to.iter().all(Option::is_none) && self.audio_from.iter().all(Option::is_none) && self.midi_to.iter().all(Option::is_none) && self.midi_from.iter().all(Option::is_none)
    }
}

/// Finds a track from its In/Out tag ("3-Bass"); when the number no longer matches (tracks were
/// moved), the name alone decides. What isn't a number and a name is no track's: a MIDI port called
/// "USB-MIDI" played into the track "1 MIDI" (#1386).
fn track_by_tag(song: &Song, tag: &str) -> Option<usize> {
    if tag.is_empty() {
        return None;
    }
    if let Some(i) = song.tracks.iter().enumerate().position(|(i, t)| track_tag(i, t) == tag) {
        return Some(i);
    }
    let (number, name) = tag.split_once('-')?;
    if number.parse::<usize>().is_err() {
        return None;
    }
    song.tracks.iter().position(|t| t.name.split_once(' ').map(|(_, rest)| rest).unwrap_or(&t.name) == name)
}

pub fn routing_plan(song: &Song) -> RoutePlan {
    let n = song.tracks.len();
    let mut plan = RoutePlan { order: vec![], audio_to: vec![None; n], audio_from: vec![None; n], midi_to: vec![None; n], midi_from: vec![None; n] };
    // edges src -> dst, added only when they keep the graph free of loops
    let mut edges: Vec<Vec<usize>> = vec![vec![]; n];
    let reaches = |edges: &Vec<Vec<usize>>, from: usize, to: usize| -> bool {
        let mut seen = vec![false; edges.len()];
        let mut stack = vec![from];
        while let Some(x) = stack.pop() {
            if x == to {
                return true;
            }
            if !std::mem::replace(&mut seen[x], true) {
                stack.extend(edges[x].iter().copied());
            }
        }
        false
    };
    let link = |edges: &mut Vec<Vec<usize>>, src: usize, dst: usize| -> bool {
        if src == dst || reaches(edges, dst, src) {
            return false;
        }
        edges[src].push(dst);
        true
    };
    for (i, t) in song.tracks.iter().enumerate() {
        let has_inst = t.devices.iter().any(|d| d.is_instrument());
        let midi_out = t.kind == TrackKind::Midi && !has_inst;
        let group = t.group.and_then(|g| song.tracks.iter().position(|o| o.uid == g && o.is_group));
        if let (Some(d), false) = (group, midi_out) {
            // a group member: its sound (after its fader) is summed into the group track
            if link(&mut edges, i, d) {
                plan.audio_to[i] = Some(d);
            }
        } else if let Some(d) = track_by_tag(song, &t.output) {
            if midi_out {
                if song.tracks[d].kind == TrackKind::Midi && link(&mut edges, i, d) {
                    plan.midi_to[i] = Some(d);
                }
            } else if song.tracks[d].kind == TrackKind::Audio && link(&mut edges, i, d) {
                plan.audio_to[i] = Some(d);
            }
        }
        match t.kind {
            TrackKind::Midi => {
                if let Some(s) = track_by_tag(song, &t.input)
                    && song.tracks[s].kind == TrackKind::Midi && link(&mut edges, s, i) {
                        plan.midi_from[i] = Some(s);
                    }
            }
            TrackKind::Audio => {
                let inp = t.input.as_str();
                if inp == "Resampling" || inp == "Main" {
                    plan.audio_from[i] = Some(AudioSrc::Main);
                } else if let Some(k) = song.returns.iter().enumerate().position(|(k, r)| format!("{}-{}", return_letter(k), r.name.split_once(' ').map(|(_, x)| x).unwrap_or(&r.name)) == inp) {
                    plan.audio_from[i] = Some(AudioSrc::Return(k));
                } else if let Some(s) = track_by_tag(song, inp)
                    && link(&mut edges, s, i) {
                        plan.audio_from[i] = Some(AudioSrc::Track(s));
                    }
            }
            _ => {}
        }
    }
    // sources first; otherwise the tracks keep their own order
    let mut indeg = vec![0usize; n];
    for e in &edges {
        for &d in e {
            indeg[d] += 1;
        }
    }
    let mut done = vec![false; n];
    while plan.order.len() < n {
        let Some(i) = (0..n).find(|&i| !done[i] && indeg[i] == 0) else { break };
        done[i] = true;
        plan.order.push(i);
        for &d in &edges[i] {
            indeg[d] -= 1;
        }
    }
    plan
}

#[cfg(test)]
mod routing_tests {
    use super::*;

    #[test]
    fn group_members_feed_their_group() {
        let mut s = Song::default_set();
        s.tracks.truncate(2);
        let g = s.uid();
        let mut gt = Track::new(g, "Group", TrackKind::Audio, [200, 200, 200]);
        gt.is_group = true;
        s.tracks.insert(0, gt);
        s.tracks[1].group = Some(g);
        s.tracks[2].group = Some(g);
        s.fix();
        let plan = routing_plan(&s);
        assert_eq!(plan.audio_to[0], None, "the group itself goes to Main");
        // members with an instrument (or audio tracks) go to the group
        for i in 1..3 {
            let t = &s.tracks[i];
            let sounding = t.kind == TrackKind::Audio || t.devices.iter().any(|d| d.is_instrument());
            if sounding {
                assert_eq!(plan.audio_to[i], Some(0), "{} feeds the group", t.name);
            }
        }
        // sources come before the group in the processing order
        let pos = |i: usize| plan.order.iter().position(|&x| x == i).unwrap();
        assert!(pos(1) < pos(0) || plan.audio_to[1].is_none());
    }

    #[test]
    fn several_tracks_and_groups_inside_groups() {
        let mut s = Song::empty();
        for k in 0..4 {
            s.add_track(TrackKind::Audio, k);
        }
        s.fix();
        let uids: Vec<u64> = s.tracks.iter().map(|t| t.uid).collect();
        // tracks 1 and 3 into one group: it sits where track 1 was, both right after it
        let g = s.group_tracks(&[1, 3]).unwrap();
        assert_eq!(g, 1);
        let gu = s.tracks[g].uid;
        assert_eq!(s.tracks[2].uid, uids[1]);
        assert_eq!(s.tracks[3].uid, uids[3]);
        assert_eq!(s.descendants(gu), vec![2, 3]);
        // one member grouped again: the new group goes inside the first
        let g2 = s.group_tracks(&[3]).unwrap();
        let g2u = s.tracks[g2].uid;
        assert_eq!(s.tracks[g2].group, Some(gu), "nested inside the outer group");
        let inner = s.tracks.iter().position(|t| t.uid == uids[3]).unwrap();
        assert_eq!(s.ancestors(inner), vec![g2u, gu]);
        // the inner member's sound goes to the inner group, the inner group to the outer one
        let plan = routing_plan(&s);
        assert_eq!(plan.audio_to[inner], Some(g2));
        assert_eq!(plan.audio_to[g2], Some(g));
        // a group can't go into its own member group
        assert!(s.set_group(g, Some(g2u)).is_none());
        // taking track 0 into the outer group moves it to the group's end
        let ni = s.set_group(0, Some(gu)).unwrap();
        assert_eq!(s.tracks[ni].uid, uids[0]);
        assert_eq!(*s.descendants(gu).last().unwrap(), ni);
        // ungrouping the outer group: the inner group and the loose members go to Main again
        let gi = s.tracks.iter().position(|t| t.uid == gu).unwrap();
        assert!(s.ungroup(gi));
        assert!(s.tracks.iter().all(|t| t.group != Some(gu)));
        let g2i = s.tracks.iter().position(|t| t.uid == g2u).unwrap();
        assert_eq!(s.tracks[g2i].group, None);
        assert_eq!(s.descendants(g2u).len(), 1);
    }

    /// A track taken out of a group inside another group, to the top level, goes after the
    /// outer group's last member: it went after the inner group, splitting the outer group's run
    /// of tracks, which drawing, folding and moving need in one piece (#921).
    #[test]
    fn leaving_a_nested_group_keeps_the_outer_group_in_one_run() {
        let mut s = Song::empty();
        for k in 0..3 {
            s.add_track(TrackKind::Audio, k);
        }
        s.fix();
        let uids: Vec<u64> = s.tracks.iter().map(|t| t.uid).collect();
        let o = s.group_tracks(&[0, 1, 2]).unwrap();
        let ou = s.tracks[o].uid;
        let a = s.tracks.iter().position(|t| t.uid == uids[0]).unwrap();
        let b = s.tracks.iter().position(|t| t.uid == uids[1]).unwrap();
        let i = s.group_tracks(&[a, b]).unwrap();
        let iu = s.tracks[i].uid;
        let order = |s: &Song| s.tracks.iter().map(|t| t.uid).collect::<Vec<_>>();
        assert_eq!(order(&s), vec![ou, iu, uids[0], uids[1], uids[2]], "O, I, A, B, C");
        let b = s.tracks.iter().position(|t| t.uid == uids[1]).unwrap();
        let ni = s.set_group(b, None).unwrap();
        assert_eq!(order(&s), vec![ou, iu, uids[0], uids[2], uids[1]], "B after C, O's run whole");
        assert_eq!(s.tracks[ni].group, None);
        // into the outer group from the inner one: right after the inner group's members, the
        // outer group still in one run
        let a = s.tracks.iter().position(|t| t.uid == uids[0]).unwrap();
        s.set_group(a, Some(ou)).unwrap();
        assert_eq!(order(&s), vec![ou, iu, uids[0], uids[2], uids[1]], "A was the inner group's last but one");
        let mut s2 = Song::empty();
        for k in 0..3 {
            s2.add_track(TrackKind::Audio, k);
        }
        s2.fix();
        let u2: Vec<u64> = s2.tracks.iter().map(|t| t.uid).collect();
        let o2 = s2.group_tracks(&[0, 1, 2]).unwrap();
        let o2u = s2.tracks[o2].uid;
        let i2 = s2.group_tracks(&[1, 2]).unwrap(); // A and B
        let i2u = s2.tracks[i2].uid;
        let a2 = s2.tracks.iter().position(|t| t.uid == u2[0]).unwrap();
        s2.set_group(a2, Some(o2u)).unwrap();
        assert_eq!(order(&s2), vec![o2u, i2u, u2[1], u2[0], u2[2]], "O, I2, B, A, C");
    }

    /// A clip, note or arrangement place far too long for the editors to draw (from a file, an
    /// import or an assistant) is held to `MAX_BEATS` when the Set is checked (#28, #67).
    #[test]
    fn huge_lengths_are_held_in_reach() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        let note = |start: f64, len: f64| Note { pitch: 60, start, len, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        let mut c = Clip::midi("huge", [0, 0, 0], 1e300);
        c.loop_start = 1e17;
        c.notes = vec![note(0.0, 1e12), note(1e300, 1.0)];
        s.tracks[t].slots[0] = Some(c.clone());
        s.tracks[t].arrangement.push(ArrClip { start: 1e300, len: 1e300, clip: c, offset: 0.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 });
        assert!(s.sanitize());
        let c = s.tracks[t].slots[0].as_ref().unwrap();
        assert!(c.length <= MAX_BEATS && c.loop_start <= MAX_BEATS);
        assert_eq!(c.notes.len(), 1, "the note a world away goes");
        assert!(c.notes[0].len <= MAX_BEATS);
        let a = &s.tracks[t].arrangement[0];
        assert!(a.start <= MAX_BEATS && a.len <= MAX_BEATS && a.clip.length <= MAX_BEATS);
    }

    /// Duplicate Loop copies only the loop's notes, after the loop: an intro before the loop
    /// start isn't played again inside it (#172).
    #[test]
    fn duplicate_loop_copies_only_the_loop() {
        let note = |start: f64| Note { pitch: 60, start, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        let mut c = Clip::midi("c", [0, 0, 0], 8.0);
        c.looping = true;
        c.loop_start = 4.0;
        c.notes = vec![note(0.0), note(5.0)];
        duplicate_loop(&mut c);
        assert_eq!(c.length, 12.0, "the loop 4-8 doubled to 4-12");
        let starts: Vec<f64> = c.notes.iter().map(|n| n.start).collect();
        assert_eq!(starts, [0.0, 5.0, 9.0], "the loop's note copied, not the intro's");
    }

    /// Duplicate Loop on a clip with Loop off and an End marker: the End marker moves on with
    /// the copy, so the new half plays; a linked envelope repeats in it instead of holding its
    /// last value (#663).
    #[test]
    fn duplicate_loop_plays_the_new_half_with_its_envelope() {
        let note = |start: f64| Note { pitch: 60, start, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        c.looping = false;
        c.end_marker = 4.0;
        c.notes = vec![note(1.0)];
        let p = |beat: f64, value: f32| AutoPoint { beat, value, curve: 0.0 };
        c.envelopes.push(AutoLane { target: AutoTarget::Volume, points: vec![p(0.0, 0.0), p(4.0, 1.0)], unlinked: 0.0 });
        duplicate_loop(&mut c);
        assert_eq!(c.length, 8.0);
        assert_eq!(clip_end(&c), 8.0, "the copy plays to its end");
        let e = &c.envelopes[0];
        for (at, want) in [(2.0, 0.5), (4.5, 0.125), (6.0, 0.5), (7.9, 0.975)] {
            assert!((e.value_at(at) - want).abs() < 1e-3, "at {at}: {} not {want}", e.value_at(at));
        }
    }

    /// Duplicate Loop keeps a clip envelope's bends where the loop end and the copy cut a bent
    /// segment: the first half plays as before, and the new half replays the loop, within 0.03
    /// (each cut piece was bent again by the whole segment's curve, or straightened - #981).
    #[test]
    fn duplicate_loop_keeps_a_bend_that_runs_past_the_loop_end() {
        let p = |beat: f64, value: f32, curve: f32| AutoPoint { beat, value, curve };
        for points in [vec![p(2.0, 0.0, -0.8), p(10.0, 1.0, 0.0)], vec![p(0.0, 0.0, 0.0), p(5.0, 0.2, -0.8), p(11.0, 1.0, 0.0)]] {
            let mut c = Clip::midi("c", [0, 0, 0], 8.0);
            c.looping = true;
            c.loop_start = 4.0;
            c.envelopes.push(AutoLane { target: AutoTarget::Volume, points: points.clone(), unlinked: 0.0 });
            let old = c.envelopes[0].clone();
            duplicate_loop(&mut c);
            let new = &c.envelopes[0];
            for k in 0..400 {
                let t = 4.0 + k as f64 * 0.01;
                let d = (new.value_at(t) - old.value_at(t)).abs();
                assert!(d < 0.03, "{points:?}: the first half at {t}: {} against {}", new.value_at(t), old.value_at(t));
                if k > 0 {
                    let d = (new.value_at(t + 4.0) - old.value_at(t)).abs();
                    assert!(d < 0.03, "{points:?}: the new half at {}: {} against the loop's {}", t + 4.0, new.value_at(t + 4.0), old.value_at(t));
                }
            }
        }
    }

    /// Duplicate Loop on a clip with Loop off whose End marker is before its length: Start to
    /// End is doubled - the never-heard part past the End moves on past the new End and stays
    /// unheard; it came to play between the two halves (#751).
    #[test]
    fn duplicate_loop_doubles_start_to_end_when_the_loop_is_off() {
        let note = |pitch: u8, start: f64| Note { pitch, start, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        let mut c = Clip::midi("c", [0, 0, 0], 8.0);
        c.looping = false;
        c.end_marker = 4.0;
        c.notes = vec![note(60, 0.0), note(70, 5.0)];
        duplicate_loop(&mut c);
        assert_eq!(clip_end(&c), 8.0, "Start to End doubled: it plays to 8");
        let mut heard: Vec<(f64, u8)> = c.notes.iter().filter(|n| n.start < clip_end(&c)).map(|n| (n.start, n.pitch)).collect();
        heard.sort_by(|x, y| x.0.total_cmp(&y.0));
        assert_eq!(heard, vec![(0.0, 60), (4.0, 60)], "0-4 twice, nothing of the part never heard");
        assert!(c.notes.iter().any(|n| n.pitch == 70 && n.start >= clip_end(&c)), "the note past the End stays past it");
    }

    #[test]
    fn pool_grooves_play_live_and_leave_the_notes_alone() {
        let mut s = Song::default_set();
        let ti = s.tracks.iter().position(|t| t.kind == TrackKind::Midi).unwrap();
        let mut c = Clip::midi("Straight", [200, 200, 200], 4.0);
        for k in 0..16 {
            c.notes.push(Note { pitch: 60, start: k as f64 * 0.25, len: 0.2, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        c.groove = Some(0);
        s.tracks[ti].slots[0] = Some(c.clone());
        s.groove_pool.push(PoolGroove::new(swing_groove("Swing 16ths 66", 0.25, 66.0)));
        let played = grooved(&s);
        let pn = &played.tracks[ti].slots[0].as_ref().unwrap().notes;
        // every second 1/16 comes late by (66-50)/50 of a step; the written notes don't move
        assert!((pn[1].start - (0.25 + 0.08)).abs() < 1e-9, "{}", pn[1].start);
        assert!((pn[2].start - 0.5).abs() < 1e-9);
        assert!((s.tracks[ti].slots[0].as_ref().unwrap().notes[1].start - 0.25).abs() < 1e-12);
        // Global Amount at 0 plays it straight; Quantize pulls a loose note onto the Base grid
        s.groove_amount = 0.0;
        assert!((grooved(&s).tracks[ti].slots[0].as_ref().unwrap().notes[1].start - 0.25).abs() < 1e-12);
        let mut pg = PoolGroove::new(swing_groove("x", 0.25, 50.0));
        pg.quantize = 1.0;
        let mut loose = Clip::midi("Loose", [200, 200, 200], 4.0);
        loose.notes = vec![Note { pitch: 60, start: 0.27, len: 0.1, vel: 90, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        assert!((groove_notes(&loose, &pg, 1.0)[0].start - 0.25).abs() < 1e-9);
        // Random nudges the same way on every pass
        pg.random = 1.0;
        assert_eq!(groove_notes(&loose, &pg, 1.0), groove_notes(&loose, &pg, 1.0));
    }

    #[test]
    fn a_mapped_key_flips_knobs_toggles_switches_and_steps_lists() {
        let info = crate::fx::info("mod_lfo").unwrap();
        let rate = &info.params[0];
        let sync = &info.params[1];
        let shape = &info.params[3];
        assert_eq!(key_press_value_in(rate, rate.default, 0.0, 1.0), rate.max.min(key_press_value_in(rate, rate.default, 0.0, 1.0)).max(rate.min));
        assert_eq!(key_press_value_in(rate, rate.max, 0.0, 1.0), rate.min);
        assert_eq!(key_press_value_in(rate, rate.min, 0.0, 1.0), rate.max);
        assert_eq!(key_press_value_in(sync, 1.0, 0.0, 1.0), 0.0);
        assert_eq!(key_press_value_in(sync, 0.0, 0.0, 1.0), 1.0);
        let last = (shape.choices.len() - 1) as f32;
        assert_eq!(key_press_value_in(shape, 0.0, 0.0, 1.0), 1.0);
        assert_eq!(key_press_value_in(shape, last, 0.0, 1.0), 0.0, "a list goes round");
    }

    #[test]
    fn every_preset_names_real_controls() {
        for (name, kind, params) in INSTRUMENT_PRESETS.iter().chain(DRUM_PRESETS.iter()).chain(EFFECT_PRESETS.iter()) {
            let info = crate::fx::info(kind).unwrap_or_else(|| panic!("{name}: no device {kind}"));
            for (id, v) in params.iter() {
                let pi = info.params.iter().find(|p| p.id == *id).unwrap_or_else(|| panic!("{name}: {kind} has no control {id}"));
                assert!(*v >= pi.min - 1e-3 && *v <= pi.max + 1e-3, "{name}: {id} = {v} is outside {}..{}", pi.min, pi.max);
            }
        }
        // the guitars are filed under Guitar & Plucked
        for g in ["Nylon Guitar", "Steel Guitar", "Muted Guitar"] {
            assert_eq!(sound_category(g), "Guitar & Plucked");
        }
    }

    #[test]
    fn tunings_match_their_interval_ratios() {
        let dev = |ratio: f64, semis: f64| (1200.0 * ratio.log2() - semis * 100.0) as f32;
        let just = tuning_table("Just Intonation");
        for (k, r) in [(4, 5.0 / 4.0), (7, 3.0 / 2.0), (9, 5.0 / 3.0), (11, 15.0 / 8.0), (3, 6.0 / 5.0)] {
            assert!((just[k] - dev(r, k as f64)).abs() < 0.02, "just {k}");
        }
        let pyth = tuning_table("Pythagorean");
        assert!((pyth[7] - dev(1.5, 7.0)).abs() < 0.02);
        assert!((pyth[2] - dev(9.0 / 8.0, 2.0)).abs() < 0.02);
        // quarter-comma meantone: pure major thirds
        let mt = tuning_table("Quarter-comma Meantone");
        assert!((mt[4] - dev(1.25, 4.0)).abs() < 0.02);
        // unknown names and equal temperament are all zero; every table starts on the root
        assert_eq!(tuning_table("nothing"), [0.0; 12]);
        assert!(TUNINGS.iter().all(|t| t.1[0] == 0.0));
    }

    #[test]
    fn midi_mappings_name_their_source_and_are_saved() {
        assert_eq!(MidiSource::Cc { ch: 0, num: 21 }.label(), "CC 21");
        assert_eq!(MidiSource::Note { ch: 9, note: 36 }.label(), "10/Note 36");
        let mut s = Song::default_set();
        let u = s.tracks[0].uid;
        s.midi_maps.push(MidiMapping { src: MidiSource::Cc { ch: 0, num: 7 }, target: MapTarget::Volume(u), lo: None, hi: Some(0.5) });
        let back: Song = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.midi_maps, s.midi_maps);
        assert_eq!(back.midi_maps[0].range(), (0.0, 0.5));
    }

    #[test]
    fn a_knob_key_flips_over_its_min_and_max() {
        assert_eq!(flip_norm(0.2, 0.25, 0.75), 0.75);
        assert_eq!(flip_norm(0.75, 0.25, 0.75), 0.25);
        // Min above Max flips the other way round
        assert_eq!(flip_norm(0.9, 0.8, 0.1), 0.1);
        assert_eq!(flip_norm(0.1, 0.8, 0.1), 0.8);
        // a track's volume key goes up to 0 dB unless set otherwise
        let m = KeyMapping::new("V", MapTarget::Volume(1));
        let (lo, hi) = m.range();
        let t = Track::new(0, "", TrackKind::Audio, [0, 0, 0]);
        assert_eq!(lo, 0.0);
        assert!((AutoTarget::Volume.denorm(&t, hi).unwrap()).abs() < 0.01);
        assert!(m.has_range() && !KeyMapping::new("P", MapTarget::Play).has_range());
    }

    #[test]
    fn key_mappings_are_saved_with_the_set() {
        let mut s = Song::default_set();
        let u = s.tracks[0].uid;
        s.key_maps.push(KeyMapping::new("Q", MapTarget::Slot(u, 2)));
        s.key_maps.push(KeyMapping::new("1", MapTarget::Scene(0)));
        s.key_maps.push(KeyMapping::new("Space", MapTarget::Arm(u)));
        let text = serde_json::to_string(&s).unwrap();
        let back: Song = serde_json::from_str(&text).unwrap();
        assert_eq!(back.key_maps, s.key_maps);
        // an older Set without mappings still opens
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        v.as_object_mut().unwrap().remove("key_maps");
        let old: Song = serde_json::from_value(v).unwrap();
        assert!(old.key_maps.is_empty());
    }

    #[test]
    fn removed_stop_buttons_keep_step_with_the_scenes() {
        let mut s = Song::default_set();
        s.fix();
        for t in &s.tracks {
            assert_eq!(t.no_stop.len(), t.slots.len());
            assert!(t.no_stop.iter().all(|v| !v), "every slot starts with its stop button");
        }
    }

    fn set() -> Song {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let b = s.add_track(TrackKind::Audio, 1);
        let c = s.add_track(TrackKind::Audio, 2);
        s.tracks[a].name = "1 Lead".into();
        s.tracks[b].name = "2 Bus".into();
        s.tracks[c].name = "3 Print".into();
        s
    }

    #[test]
    fn plain_set_keeps_its_order() {
        let p = routing_plan(&set());
        assert!(p.is_plain());
        assert_eq!(p.order, vec![0, 1, 2]);
    }

    #[test]
    fn a_source_is_worked_out_before_the_track_it_feeds() {
        let mut s = set();
        // 3-Print takes its sound from 2-Bus; 2-Bus... nothing; the lead (an instrument track
        // once it has one) sends its sound to 2-Bus
        s.tracks[2].input = "2-Bus".into();
        let mut inst = s.device("subtractive_synth").expect("synth");
        inst.uid = 999;
        s.tracks[0].devices.push(inst);
        s.tracks[0].output = "2-Bus".into();
        let p = routing_plan(&s);
        assert_eq!(p.audio_to[0], Some(1));
        assert_eq!(p.audio_from[2], Some(AudioSrc::Track(1)));
        let pos = |i: usize| p.order.iter().position(|&x| x == i).unwrap();
        assert!(pos(0) < pos(1) && pos(1) < pos(2));
    }

    #[test]
    fn loops_are_refused() {
        let mut s = set();
        s.tracks[1].input = "3-Print".into();
        s.tracks[2].input = "2-Bus".into();
        let p = routing_plan(&s);
        // the first choice stands, the one closing the loop is ignored
        assert_eq!(p.audio_from[1], Some(AudioSrc::Track(2)));
        assert_eq!(p.audio_from[2], None);
        assert_eq!(p.order.len(), 3);
    }

    #[test]
    fn tags_still_find_a_moved_track_by_name() {
        let mut s = set();
        s.tracks[2].input = "7-Bus".into();
        assert_eq!(routing_plan(&s).audio_from[2], Some(AudioSrc::Track(1)));
    }
}

#[cfg(test)]
mod sig_tests {
    use super::*;

    #[test]
    fn bars_follow_time_signature_changes() {
        let mut s = Song::default_set();
        s.sig_num = 4;
        s.sig_den = 4;
        // 4/4 for two bars, then 3/4
        s.sig_changes.push(SigChange { beat: 8.0, num: 3, den: 4 });
        assert_eq!(s.bar_info(0.0), (0, 0.0, 4.0));
        assert_eq!(s.bar_info(7.9).0, 1);
        assert_eq!(s.bar_info(8.0), (2, 8.0, 3.0));
        assert_eq!(s.bar_info(11.0), (3, 11.0, 3.0));
        assert_eq!(s.sig_at(12.0), (3, 4));
        // a change placed mid-bar snaps to the bar line before it
        let at = s.add_sig_change(12.5);
        assert_eq!(at, 11.0);
        // a clip with its own signature has its own bar length
        let mut c = Clip::midi("x", [1, 2, 3], 4.0);
        assert_eq!(s.clip_bar_len(&c), 4.0);
        c.sig = Some((7, 8));
        assert_eq!(s.clip_bar_len(&c), 3.5);
    }
}

#[cfg(test)]
mod relink_tests {
    use super::*;

    #[test]
    fn missing_samples_are_found_by_the_end_of_their_path() {
        // a Set made on another computer: its sample sat under "Z:/Old/Library/..."; here the
        // same library lives in a folder the person picks
        let root = crate::test_dir::TestDir::new("relink");
        let dir = root.join("Library").join("Samples").join("Loops");
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("take.wav");
        let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&wav, spec).unwrap();
        for i in 0..480 {
            w.write_sample(((i as f32 * 0.1).sin() * 8000.0) as i16).unwrap();
        }
        w.finalize().unwrap();
        let mut s = Song::default_set_with(1);
        let col = s.tracks[2].color;
        let mut c = Clip::midi("Take", col, 4.0);
        c.audio = Some(AudioRef { path: "Z:/Old/Library/Samples/Loops/take.wav".into(), data: None });
        s.tracks[2].slots[0] = Some(c);
        let mut c2 = Clip::midi("Gone", col, 4.0);
        c2.audio = Some(AudioRef { path: "Z:/Old/Library/Samples/Loops/never-there.wav".into(), data: None });
        s.tracks[2].slots[1] = Some(c2);
        let (found, missing) = s.relink_missing(&[root.join("Library")]);
        assert_eq!((found, missing), (1, 1));
        let a = s.tracks[2].slots[0].as_ref().unwrap().audio.as_ref().unwrap();
        assert!(a.data.is_some());
        assert!(std::path::Path::new(&a.path).ends_with("take.wav"));
    }
}

#[cfg(test)]
mod tuning_table_tests {
    use super::*;

    #[test]
    fn scales_of_any_size_map_one_step_per_key() {
        // five equal steps to the octave (240 cents each), from C
        let t = scale_table(&[240.0, 480.0, 720.0, 960.0, 1200.0], 0);
        assert!(t[60].abs() < 1e-3);
        // the next key up is one step: 240 cents above, so 140 more than usual
        assert!((t[61] - 140.0).abs() < 1e-3);
        // five keys up is the octave: 1200 cents, where usually there would be 500
        assert!((t[65] - 700.0).abs() < 1e-3);
        // and below
        assert!((t[59] + 140.0).abs() < 1e-3);
        // a twelve-note Set keeps its per-note offsets in every octave
        let mut s = Song::default_set_with(1);
        s.tuning = "Just Intonation".into();
        let tab = song_tuning_table(&s);
        let twelve = song_tuning(&s);
        assert!((tab[64] - twelve[4]).abs() < 1e-4 && (tab[76] - twelve[4]).abs() < 1e-4);
    }
}

#[cfg(test)]
mod step_note_tests {
    use super::*;

    #[test]
    fn ctrl_arrows_walk_notes_like_the_original() {
        let n = |pitch: u8, start: f64| Note { pitch, start, len: 0.25, vel: 100, prob: 1.0, vel_dev: 0, expr: Expr::default(), off: false };
        // C4 and G3 at 1.1, E3 at 1.2, C4 at 1.3 (stored in the order they were drawn)
        let notes = [n(72, 0.0), n(64, 0.25), n(72, 0.5), n(67, 0.0)];
        // Up from G3: the C4 above it, then on in time to E3, then C4 at 1.3, then nowhere
        assert_eq!(step_note(&notes, 3, true, false), Some(0));
        assert_eq!(step_note(&notes, 0, true, false), Some(1));
        assert_eq!(step_note(&notes, 1, true, false), Some(2));
        assert_eq!(step_note(&notes, 2, true, false), None);
        // Down goes back the same way and stops at the first
        assert_eq!(step_note(&notes, 1, false, false), Some(0));
        assert_eq!(step_note(&notes, 0, false, false), Some(3));
        assert_eq!(step_note(&notes, 3, false, false), None);
        // Right/Left stay on the pitch: C4 at 1.1 to C4 at 1.3, skipping the E3 between
        assert_eq!(step_note(&notes, 0, true, true), Some(2));
        assert_eq!(step_note(&notes, 2, true, true), None);
        assert_eq!(step_note(&notes, 2, false, true), Some(0));
        assert_eq!(step_note(&notes, 3, true, true), None);
    }
}

#[cfg(test)]
mod sanitize_tests {
    use super::*;

    /// A damaged Set's bad values are repaired when it comes in: a pitch past 127 (#437), a
    /// Multi Sampler zone at infinite gain (#372), a device setting that isn't a number.
    #[test]
    fn bad_values_from_a_file_are_repaired() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        c.notes = vec![Note { pitch: 200, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        s.tracks[a].slots[0] = Some(c);
        let mut ms = s.device("multi_sampler").unwrap();
        ms.zones = vec![Zone::whole(AudioRef { path: "x.wav".into(), data: None }, 60)];
        // (serde reads 1e300 as infinity: that goes to 0 dB; a huge finite one is held to +24)
        ms.zones[0].gain_db = 1e30;
        ms.zones[0].tune = f32::NAN;
        let mut verb = s.device("room_reverb").unwrap();
        verb.params[0] = f32::NAN;
        s.tracks[a].devices = vec![ms, verb];
        assert!(s.sanitize());
        assert_eq!(s.tracks[a].slots[0].as_ref().unwrap().notes[0].pitch, 127);
        let z = &s.tracks[a].devices[0].zones[0];
        assert!(z.gain_db == 24.0 && z.tune == 0.0, "{} {}", z.gain_db, z.tune);
        s.tracks[a].devices[0].zones[0].gain_db = f32::INFINITY;
        s.sanitize();
        assert_eq!(s.tracks[a].devices[0].zones[0].gain_db, 0.0);
        assert!(s.tracks[a].devices[1].params[0].is_finite());
        assert!(!s.sanitize(), "nothing left to repair");
        // an SFZ note name with a huge octave is refused, not overflowed (#238)
        assert_eq!(crate::sfz::note_value("c2000000000"), None);
        assert_eq!(crate::sfz::note_value("c4"), Some(60));
    }
}

#[cfg(test)]
mod cycle14_tests {
    use super::*;

    /// Every level a Set file can say is held to what its control reaches: the tracks' (and a
    /// frozen one's original), the pads', the chains', the lanes', the cue's, and the notes',
    /// scenes', loop's, tunings' and grooves' values (#1124).
    #[test]
    fn no_infinite_level_comes_in_from_a_file() {
        let inf = f32::INFINITY;
        let mut s = Song::empty();
        s.add_return();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut kit = s.device("drum_kit").unwrap();
        kit.pad_mix = vec![PadMix { vol: 1e30, pan: f32::NAN, sends: [inf, 5.0], ..Default::default() }];
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { vol_db: inf, pan: -9.0, devices: vec![kit], ..Default::default() }];
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        c.notes = vec![Note { pitch: 60, start: 0.0, len: 1.0, vel: 255, prob: f32::NAN, vel_dev: 0, expr: Default::default(), off: false }];
        c.envelopes = vec![AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: 1000.0, curve: inf }], unlinked: f64::NAN }];
        let t = &mut s.tracks[a];
        (t.volume_db, t.pan, t.delay_ms, t.sends) = (inf, 7.0, -1e9, vec![1e39f64 as f32]);
        t.auto = c.envelopes.clone();
        t.devices = vec![rack];
        t.slots[0] = Some(c);
        t.frozen = Some(Box::new(t.clone()));
        (s.master.volume_db, s.cue_db, s.loop_start, s.loop_len) = (900.0, inf, f64::NAN, f64::INFINITY);
        s.scenes[0].tempo = Some(f64::INFINITY);
        s.tuning_cents = vec![f32::NAN; 12];
        s.groove_pool = vec![PoolGroove { base: f64::NAN, timing: inf, ..PoolGroove::new(crate::library::groove_from_notes("g", &[], 1.0)) }];
        s.groove_pool[0].groove.timing[0] = f64::INFINITY;
        assert!(s.sanitize());
        for t in [&s.tracks[a], s.tracks[a].frozen.as_deref().unwrap()] {
            assert_eq!((t.volume_db, t.pan, t.delay_ms, t.sends[0]), (0.0, 1.0, -crate::engine::MAX_TRACK_DELAY_MS, 0.0));
            let ch = &t.devices[0].chains[0];
            assert_eq!((ch.vol_db, ch.pan), (0.0, -1.0));
            let m = ch.devices[0].pad_mix.iter().find(|m| m.vol != 0.0).expect("the pad's level");
            assert_eq!((m.vol, m.pan, m.sends), (12.0, 0.0, [0.0, 1.0]));
            let c = t.slots[0].as_ref().unwrap();
            assert_eq!((c.notes[0].vel, c.notes[0].prob), (127, 1.0));
            for l in [&t.auto[0], &c.envelopes[0]] {
                assert_eq!((l.points[0].value, l.points[0].curve, l.unlinked), (1.0, 0.0, 0.0));
            }
        }
        assert_eq!((s.master.volume_db, s.cue_db, s.loop_start, s.loop_len, s.scenes[0].tempo), (6.0, 0.0, 0.0, 16.0, Some(120.0)));
        assert!(s.tuning_cents.iter().all(|c| *c == 0.0));
        let g = &s.groove_pool[0];
        assert_eq!((g.base, g.timing, g.groove.timing[0]), (0.25, 1.0, 0.0));
        assert!(!s.sanitize(), "nothing left to repair");
    }

    /// A switched-off note bends nothing: the one sounding under it keeps its own pitch (#1125).
    #[test]
    fn a_switched_off_note_bends_nothing() {
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        let mut n = Note { pitch: 72, start: 1.0, len: 2.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
        n.expr.add(0, 0.0, 12.0);
        c.notes = vec![n];
        assert!(expression_at(&c, 2.0).is_some() && expressions_at(&c, 2.0).count() == 1);
        c.notes[0].off = true;
        assert!(expression_at(&c, 2.0).is_none() && expressions_at(&c, 2.0).count() == 0);
    }

    /// A copied group's frozen track is keyed from the copy's tracks after Unfreeze, not from the
    /// original group's (#1126).
    #[test]
    fn a_copied_frozen_track_is_keyed_from_its_own_group() {
        let mut s = Song::empty();
        let g = s.add_track(TrackKind::Audio, 0);
        s.tracks[g].is_group = true;
        let (kick, bass) = (s.add_track(TrackKind::Audio, 1), s.add_track(TrackKind::Audio, 2));
        let (gu, ku) = (s.tracks[g].uid, s.tracks[kick].uid);
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(ku);
        s.tracks[kick].group = Some(gu);
        s.tracks[bass].group = Some(gu);
        let mut orig = s.tracks[bass].clone();
        orig.devices = vec![comp];
        s.tracks[bass].frozen = Some(Box::new(orig));
        let block = s.track_block(g);
        assert_eq!(s.insert_track_block(3, block, None), 3);
        let key = s.tracks[5].frozen.as_ref().unwrap().devices[0].sidechain;
        assert_eq!(key, Some(s.tracks[4].uid));
        assert_ne!(key, Some(ku));
    }

    /// Soloing a MIDI track that plays another track's instrument plays that track too, and
    /// where its sound goes: sent there with MIDI To, or taken with MIDI From (#1127).
    #[test]
    fn a_soloed_midi_track_is_heard_through_the_instrument_it_plays() {
        for to in [true, false] {
            let mut s = Song::empty();
            for _ in 0..4 {
                s.add_track(TrackKind::Midi, 0);
            }
            for (k, name) in ["Part", "Keys", "Other", "Bus"].iter().enumerate() {
                s.tracks[k].name = (*name).into();
            }
            (s.tracks[3].kind, s.tracks[3].is_group) = (TrackKind::Audio, true);
            let (part, bus) = (s.tracks[0].uid, s.tracks[3].uid);
            let synth = s.device("subtractive_synth").unwrap();
            s.tracks[1].devices = vec![synth];
            s.tracks[1].group = Some(bus);
            if to {
                s.tracks[0].output = track_tag(1, &s.tracks[1]);
            } else {
                s.tracks[1].input = track_tag(0, &s.tracks[0]);
            }
            s.tracks[0].solo = true;
            assert_eq!(s.solo_heard().0, vec![true, true, false, true], "MIDI To: {to} ({part})");
        }
    }

    /// Ungrouping a rack that is off leaves its devices off, and says so (#1132).
    #[test]
    fn an_ungrouped_rack_that_was_off_stays_silent() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { devices: vec![s.device("chorus").unwrap()], ..Default::default() }];
        rack.on = false;
        s.tracks[a].devices = vec![rack];
        let said = s.tracks[a].ungroup_rack(0).unwrap().expect("said");
        assert!(!s.tracks[a].devices[0].on && said.contains("off"), "{said}");
    }

    /// A Set at 45 BPM keeps it when it gets a tempo lane, and a lane saved when its range was
    /// 60 to 240 BPM plays the tempos it did, along its ramps too (#1136).
    #[test]
    fn a_tempo_lane_reaches_every_tempo_and_old_ones_stay() {
        assert_eq!(norm_to_tempo(tempo_to_norm(45.0)), 45.0);
        let mut v = serde_json::to_value(Song::empty()).unwrap();
        v.as_object_mut().unwrap().remove("tempo_lane").expect("a new Set says its range");
        // (as it was saved: 120 BPM at 0.5, 240 at 1, 60 at 0, bent)
        v["master"]["auto"] = serde_json::json!([{ "target": "Tempo", "points": [{ "beat": 0.0, "value": 0.5, "curve": 0.4 }, { "beat": 16.0, "value": 1.0 , "curve": 0.0 }, { "beat": 32.0, "value": 0.0, "curve": 0.0 }] }]);
        let s = serde_json::from_value::<Song>(v).unwrap().opened();
        let was = |beat: f64| {
            let n = if beat < 16.0 { 0.5 + 0.5 * curved(beat / 16.0, 0.4) } else { 1.0 - (beat - 16.0) / 16.0 };
            120.0 * 2f64.powf(n * 2.0 - 1.0)
        };
        for b in [0.0, 5.0, 11.0, 16.0, 20.0, 31.0] {
            let now = tempo_at(&s, b).unwrap();
            assert!((now - was(b)).abs() < 2e-3, "beat {b}: {now}, was {}", was(b));
        }
        // saved and opened again it is left as it is
        let again = serde_json::from_str::<Song>(&serde_json::to_string(&s).unwrap()).unwrap().opened();
        assert_eq!(tempo_at(&again, 5.0), tempo_at(&s, 5.0));
    }
}

#[cfg(test)]
mod return_tests {
    use super::*;

    /// Deleting a return takes its sends, Send lanes and Send clip envelopes with it, and those
    /// to the returns after it move down one, so each still drives its own return (#56, #380).
    #[test]
    fn deleting_a_return_keeps_every_send_on_its_own_return() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        while s.returns.len() < 3 {
            s.add_return();
        }
        s.fix();
        s.tracks[a].sends = vec![0.1, 0.2, 0.3];
        let lane = |k: usize| AutoLane { target: AutoTarget::Send(k), points: vec![AutoPoint { beat: 0.0, value: 0.5, curve: 0.0 }], unlinked: 0.0 };
        s.tracks[a].auto = vec![lane(0), lane(1)];
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        c.envelopes = vec![lane(0), lane(2)];
        s.tracks[a].slots[0] = Some(c);
        s.remove_return(0);
        assert_eq!(s.tracks[a].sends, vec![0.2, 0.3]);
        assert_eq!(s.tracks[a].auto.iter().map(|l| l.target).collect::<Vec<_>>(), vec![AutoTarget::Send(0)]);
        let env = &s.tracks[a].slots[0].as_ref().unwrap().envelopes;
        assert_eq!(env.iter().map(|l| l.target).collect::<Vec<_>>(), vec![AutoTarget::Send(1)], "the envelope on old C now drives C at its new place");
    }
}

#[cfg(test)]
mod group_block_tests {
    use super::*;

    /// The File Manager's list holds every sample the Set uses: a take lane's clip, a sampler
    /// inside a rack, a drum pad and a frozen track's kept original, not only the clips.
    #[test]
    fn every_sample_the_set_uses_is_listed() {
        let r = |p: &str| AudioRef { path: p.into(), data: None };
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut take = ArrClip::new(0.0, 4.0, Clip::midi("t", [0, 0, 0], 4.0));
        take.clip.audio = Some(r("take.wav"));
        let l = s.tracks[a].new_take_lane();
        s.tracks[a].takes[l].clips.push(take);
        let mut sampler = s.device("sampler").expect("a sampler");
        sampler.sample = Some(r("rack.wav"));
        let mut rack = s.device("rack").expect("a rack");
        rack.chains.push(Chain { devices: vec![sampler], ..Default::default() });
        s.tracks[a].devices.push(rack);
        let mut kit = s.device("drum_kit").expect("a kit");
        kit.pads = vec![None, Some(r("pad.wav"))];
        s.tracks[a].devices.push(kit);
        let mut orig = s.tracks[a].clone();
        orig.devices.clear();
        orig.takes.clear();
        orig.slots[0] = Some(Clip::midi("o", [0, 0, 0], 4.0));
        if let Some(c) = orig.slots[0].as_mut() {
            c.audio = Some(r("frozen.wav"));
        }
        s.tracks[a].frozen = Some(Box::new(orig));
        let paths: Vec<&str> = s.audio_refs().iter().map(|(_, a)| a.path.as_str()).collect();
        for want in ["take.wav", "rack.wav", "pad.wav", "frozen.wav"] {
            assert!(paths.contains(&want), "{want} listed: {paths:?}");
        }
    }

    /// The chain rules every way in keeps: an instrument only on a MIDI track and only one, MIDI
    /// effects before it, effects never in front of it, nothing on a frozen track.
    #[test]
    fn devices_are_put_by_the_chain_rules() {
        let mut s = Song::empty();
        let m = s.add_track(TrackKind::Midi, 0);
        let a = s.add_track(TrackKind::Audio, 1);
        let synth = s.device("subtractive_synth").unwrap();
        let synth2 = s.device("duo_synth").unwrap();
        let arp = s.device("midi_arp").unwrap();
        let verb = s.device("room_reverb").unwrap();
        let eq = s.device("eq_three").unwrap();
        assert!(s.tracks[a].put_device(synth.clone(), None, &[]).is_err(), "no instrument on an audio track");
        assert!(s.tracks[a].put_device(arp.clone(), None, &[]).is_err(), "no MIDI effect on an audio track");
        let t = &mut s.tracks[m];
        t.put_device(verb, None, &[]).unwrap();
        t.put_device(synth, None, &[]).unwrap();
        t.put_device(synth2, None, &[]).unwrap();
        t.put_device(arp, None, &[]).unwrap();
        t.put_device(eq, Some(0), &[]).unwrap();
        let kinds: Vec<&str> = t.devices.iter().map(|d| d.kind.as_str()).collect();
        assert_eq!(kinds, vec!["midi_arp", "duo_synth", "eq_three", "room_reverb"]);
        let mut f = s.tracks[m].clone();
        f.frozen = Some(Box::new(f.clone()));
        let d = s.device("room_reverb").unwrap();
        assert!(f.put_device(d, None, &[]).unwrap_err().contains("frozen"));
    }

    /// A device in a drum kit's return chain is found by its id (its lanes get a name and a
    /// start value, #384); a deleted device takes its lanes, envelopes and modulator targets
    /// with it (#72); a rack's macros stay on their chain and device when chains and devices go
    /// in before them (#170).
    #[test]
    fn device_ids_and_macro_places_stay_right() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let verb = s.device("room_reverb").unwrap();
        let vu = verb.uid;
        let mut kit = s.device("drum_kit").unwrap();
        kit.kit_returns = vec![Chain { name: "A".into(), devices: vec![verb], ..Default::default() }];
        let ku = kit.uid;
        assert!(find_device_deep(std::slice::from_ref(&kit), vu).is_some(), "found in the kit's return");
        let mut lfo = s.device("mod_lfo").unwrap();
        lfo.mod_target = Some((vu, 0));
        lfo.mod_more = vec![(vu, 1)];
        s.tracks[a].devices = vec![lfo, kit];
        s.tracks[a].auto.push(AutoLane { target: AutoTarget::Device { dev: vu, param: 0 }, points: vec![], unlinked: 0.0 });
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        c.envelopes.push(AutoLane { target: AutoTarget::Device { dev: vu, param: 1 }, points: vec![], unlinked: 0.0 });
        s.tracks[a].slots[0] = Some(c);
        let t = &mut s.tracks[a];
        let gone = device_uids_deep(&t.devices.remove(1));
        assert!(gone.contains(&ku) && gone.contains(&vu));
        forget_devices(t, &gone);
        assert!(t.auto.is_empty() && t.slots[0].as_ref().unwrap().envelopes.is_empty(), "its lanes went");
        assert!(t.devices[0].mod_target.is_none() && t.devices[0].mod_more.is_empty(), "no modulator aims at it");
        // macros
        let mut rack = s.device("rack").unwrap();
        rack.macro_maps = vec![MacroMap { mac: 0, chain: 1, dev: 0, param: 0, lo: 0.0, hi: 1.0 }, MacroMap { mac: 1, chain: 0, dev: 1, param: 0, lo: 0.0, hi: 1.0 }];
        rack.macros_after_chain_insert(1);
        assert_eq!(rack.macro_maps[0].chain, 2, "a chain copied in before it");
        rack.macros_after_device_insert(0, 0);
        assert_eq!((rack.macro_maps[1].chain, rack.macro_maps[1].dev), (0, 2), "a MIDI effect put in front of it");
    }

    /// Routing named by track tags follows its track: an insert before it, a rename, and a
    /// delete whose tag another track takes over (#147).
    #[test]
    fn routing_follows_its_track() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let b = s.add_track(TrackKind::Audio, 1);
        s.tracks[b].input = track_tag(a, &s.tracks[a]);
        assert_eq!(s.tracks[b].input, "1-Audio");
        // a track goes in before both: "1 Audio" becomes "2 Audio"
        let before = route_tags(&s);
        s.add_track(TrackKind::Audio, 0);
        assert!(retag_routes(&mut s, &before));
        assert_eq!(s.tracks[2].input, "2-Audio", "still the same track");
        let plan = routing_plan(&s);
        assert_eq!(plan.audio_from[2], Some(AudioSrc::Track(1)));
        // renamed
        let before = route_tags(&s);
        s.tracks[1].name = "2 Drums".into();
        retag_routes(&mut s, &before);
        assert_eq!(s.tracks[2].input, "2-Drums");
        // deleted: not taken over by another track of that name
        s.tracks[0].name = "1 Drums".into();
        let before = route_tags(&s);
        s.tracks.remove(1);
        retag_routes(&mut s, &before);
        assert_eq!(s.tracks[1].input, "", "the input that named the deleted track is cleared");
    }

    /// Changing a warped clip's tempo moves its warp markers' beats and its envelopes with it
    /// (#59, #273), and a tempo asked for below the lowest is taken as that lowest (#273).
    #[test]
    fn a_warped_clips_tempo_moves_everything_with_it() {
        let mut c = Clip::midi("w", [0, 0, 0], 8.0);
        c.warp_bpm = 120.0;
        c.warp_markers = vec![[2.0, 1.0]];
        c.envelopes = vec![AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 4.0, value: 0.5, curve: 0.0 }], unlinked: 0.0 }];
        // (the clip's beats scale by new / old tempo, as its length always did)
        set_warp_bpm(&mut c, 60.0);
        assert_eq!(c.length, 4.0);
        assert_eq!(c.warp_markers[0], [1.0, 1.0], "the beat moves, the second of audio stays");
        assert_eq!(c.envelopes[0].points[0].beat, 2.0);
        let mut d = Clip::midi("x", [0, 0, 0], 8.0);
        set_warp_bpm(&mut d, 10.0);
        assert_eq!((d.length, d.warp_bpm), (8.0, 20.0), "no tempo yet: nothing stretched");
    }

    /// A group dragged by its header moves with its tracks; a track dragged out of a group
    /// joins the group it lands in, so every group stays one run (#71).
    #[test]
    fn a_dragged_group_moves_whole() {
        let mut s = Song::empty();
        for k in 0..3 {
            s.add_track(TrackKind::Audio, k);
        }
        let g = s.group_tracks(&[0, 1]).unwrap();
        let gu = s.tracks[g].uid;
        let c = s.tracks.len() - 1;
        let cu = s.tracks[c].uid;
        // the group onto C (to its right): C, then the group with both its tracks
        assert!(s.move_track_block(g, c));
        let gi = s.tracks.iter().position(|t| t.uid == gu).unwrap();
        assert_eq!(s.tracks[0].uid, cu);
        assert_eq!(s.descendants(gu), vec![gi + 1, gi + 2], "the group's tracks right behind it");
        // a member dragged left onto C leaves the group
        let a = gi + 1;
        let au = s.tracks[a].uid;
        assert!(s.move_track_block(a, 0));
        assert_eq!(s.tracks[0].uid, au);
        assert_eq!(s.tracks[0].group, None);
        let gi = s.tracks.iter().position(|t| t.uid == gu).unwrap();
        assert_eq!(s.descendants(gu), vec![gi + 1], "the group still one run");
        // onto a track inside the moved group: nothing
        assert!(!s.move_track_block(gi, gi + 1));
        // a track dragged right onto a group lands after the whole group, not inside it
        let mut s = Song::empty();
        for k in 0..3 {
            s.add_track(TrackKind::Audio, k);
        }
        let xu = s.tracks[0].uid;
        let g = s.group_tracks(&[1, 2]).unwrap();
        let gu = s.tracks[g].uid;
        let x = s.tracks.iter().position(|t| t.uid == xu).unwrap();
        assert!(s.move_track_block(x, g));
        assert_eq!(s.tracks.last().map(|t| t.uid), Some(xu), "after the group's tracks");
        assert_eq!(s.tracks.last().and_then(|t| t.group), None);
        assert_eq!(s.descendants(gu).len(), 2);
    }

    /// A key and scale on their own answer as the Set does (the note editor uses them instead
    /// of copying the whole Set every frame, #66).
    #[test]
    fn key_scale_answers_as_the_set() {
        let mut s = Song::empty();
        s.key = 2;
        s.scale = 1;
        let ks = s.key_scale();
        for p in 0..128u8 {
            assert_eq!(ks.has(p), s.in_scale(p));
        }
    }

    /// A sample's channels are held once - the instruments' buffer is what `ch` reads - not a
    /// second copy of them (#271).
    #[test]
    fn a_sample_is_held_once() {
        let ch = vec![vec![0.25f32; 100_000], vec![0.5f32; 100_000]];
        let (allocs, _, d) = crate::alloc_count::count(|| AudioData::new(48_000.0, ch));
        assert!(std::ptr::eq(d.ch(), &d.sample.channels), "one copy");
        assert!(allocs <= 2, "only the peaks and the shared buffer are made: {allocs}");
        assert_eq!(d.frames(), 100_000);
    }

    /// A file decoded once is shared while in use: a second load is the same audio, not a
    /// second copy (#232, #373); a changed file is decoded afresh.
    #[test]
    fn a_file_in_use_is_decoded_once() {
        let td = crate::test_dir::TestDir::new("decode");
        let p = td.join("decode.wav");
        let ps = p.to_string_lossy().to_string();
        crate::engine::write_render(&[0.1f32; 960], &ps, 48_000).unwrap();
        let a = load_audio(&ps).unwrap();
        let b = load_audio(&ps).unwrap();
        assert!(Arc::ptr_eq(&a, &b), "the same decoded audio");
        drop((a, b));
        crate::engine::write_render(&[0.1f32; 1_920], &ps, 48_000).unwrap();
        let c = load_audio(&ps).unwrap();
        assert_eq!(c.frames(), 960, "the file as it is now");
    }

    /// The small demo Set's clips each have an id of their own, so editing one never jumps to
    /// a copy of it.
    #[test]
    fn the_demo_clips_have_ids_of_their_own() {
        let s = demo_song();
        let mut seen = std::collections::HashSet::new();
        for t in &s.tracks {
            for c in t.slots.iter().flatten().chain(t.arrangement.iter().map(|a| &a.clip)) {
                assert!(seen.insert(c.id), "{} shares its id", c.name);
            }
        }
    }

    /// A group is copied with every track inside it: the copies point at the copied group, the
    /// originals stay in theirs, and every id is new (#159, #288).
    #[test]
    fn a_group_is_copied_with_its_tracks() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let b = s.add_track(TrackKind::Audio, 1);
        let g = s.group_tracks(&[a, b]).expect("a group");
        let block = s.track_block(g);
        assert_eq!(block.len(), 3, "the group and its two tracks");
        let old: Vec<u64> = block.iter().map(|t| t.uid).collect();
        let at = g + block.len();
        let n = s.insert_track_block(at, block, None);
        assert_eq!(n, 3);
        let copy = &s.tracks[at];
        assert!(copy.is_group && !old.contains(&copy.uid));
        let members: Vec<&Track> = s.tracks[at + 1..at + 3].iter().collect();
        assert!(members.iter().all(|t| t.group == Some(copy.uid) && !old.contains(&t.uid)), "the copies are in the copied group");
        assert_eq!(s.descendants(old[0]).len(), 2, "the original group keeps its own two");
    }

    /// Grouping tracks from different groups doesn't split one: with G = [A, B, C] and D outside,
    /// grouping B and D puts the new group after the whole of G, and C stays inside G's range
    /// (#63).
    #[test]
    fn grouping_across_groups_keeps_each_group_whole() {
        let mut s = Song::empty();
        for k in 0..4 {
            s.add_track(TrackKind::Audio, k);
        }
        let g = s.group_tracks(&[0, 1, 2]).unwrap();
        let gu = s.tracks[g].uid;
        let (b, d) = (g + 2, s.tracks.len() - 1);
        let ng = s.group_tracks(&[b, d]).unwrap();
        // G's remaining members (A, C) come right after G, with nothing else in between
        let gi = s.tracks.iter().position(|t| t.uid == gu).unwrap();
        let members: Vec<usize> = s.descendants(gu);
        assert_eq!(members, vec![gi + 1, gi + 2], "G stays one run");
        assert!(ng > gi + 2, "the new group comes after the whole of G");
    }

    /// Picks from two sub-groups of one group: the new group stays inside that group (its
    /// processing still applies), after the whole of the first sub-group.
    #[test]
    fn grouping_from_two_sub_groups_stays_in_their_group() {
        let mut s = Song::empty();
        for k in 0..3 {
            s.add_track(TrackKind::Audio, k);
        }
        // G0 = [G1 = [A, C], G2 = [B]]
        let g1 = s.group_tracks(&[0, 1]).unwrap();
        let g1u = s.tracks[g1].uid;
        let bi = s.tracks.len() - 1;
        let g2 = s.group_tracks(&[bi]).unwrap();
        let g2u = s.tracks[g2].uid;
        let (i1, i2) = (s.tracks.iter().position(|t| t.uid == g1u).unwrap(), s.tracks.iter().position(|t| t.uid == g2u).unwrap());
        let g0 = s.group_tracks(&[i1, i2]).unwrap();
        let g0u = s.tracks[g0].uid;
        let a = s.tracks.iter().position(|t| t.group == Some(g1u)).unwrap();
        let b = s.tracks.iter().position(|t| t.group == Some(g2u)).unwrap();
        let ng = s.group_tracks(&[a, b]).unwrap();
        assert_eq!(s.tracks[ng].group, Some(g0u), "the new group sits in G0");
        // G1's remaining member still follows G1 directly
        let i1 = s.tracks.iter().position(|t| t.uid == g1u).unwrap();
        assert_eq!(s.descendants(g1u), vec![i1 + 1], "G1 stays one run");
        assert!(s.ancestors(ng).contains(&g0u));
    }

    /// A copied group's sidechains keyed from a track inside it key from the copy; one keyed
    /// from outside the group still keys from that track.
    #[test]
    fn a_copied_group_keys_from_its_own_tracks() {
        let mut s = Song::empty();
        for k in 0..3 {
            s.add_track(TrackKind::Audio, k);
        }
        let (kick, outside) = (s.tracks[0].uid, s.tracks[2].uid);
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(kick);
        let mut comp2 = s.device("compressor").unwrap();
        comp2.sidechain = Some(outside);
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { name: "A".into(), devices: vec![comp2], ..Default::default() }];
        s.tracks[1].devices = vec![comp, rack];
        let g = s.group_tracks(&[0, 1]).unwrap();
        let block = s.track_block(g);
        let at = s.tracks.len();
        s.insert_track_block(at, block, None);
        let new_kick = s.tracks[at + 1].uid;
        assert_ne!(new_kick, kick);
        let bass = &s.tracks[at + 2];
        assert_eq!(bass.devices[0].sidechain, Some(new_kick), "keyed from the copied Kick");
        assert_eq!(bass.devices[1].chains[0].devices[0].sidechain, Some(outside), "a key outside the group stays");
    }

    /// The Set check keeps what the importers make: a zone's tune past a semitone and a very
    /// quiet zone.
    #[test]
    fn the_set_check_keeps_imported_zone_tune_and_gain() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut ms = s.device("multi_sampler").expect("a multi sampler");
        let mut z = Zone::whole(AudioRef::default(), 60);
        z.tune = -300.0;
        z.gain_db = -100.0;
        ms.zones = vec![z];
        s.tracks[a].devices.push(ms);
        s.sanitize();
        let z = &s.tracks[a].devices[0].zones[0];
        assert_eq!((z.tune, z.gain_db), (-300.0, -100.0));
    }
}

#[cfg(test)]
mod copy_id_tests {
    use super::*;

    /// A copied track's devices - inside racks and kit returns too - get ids of their own, and
    /// its modulators and automation lanes follow them, never the original's (#64, #293).
    #[test]
    fn a_copy_points_at_its_own_devices() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut verb = s.device("room_reverb").unwrap();
        let verb_uid = verb.uid;
        let mut kit = s.device("drum_kit").unwrap();
        kit.kit_returns = vec![Chain { name: "A".into(), devices: vec![verb.clone()], ..Default::default() }];
        verb.uid = s.uid();
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { name: "Kit".into(), devices: vec![kit], ..Default::default() }];
        let mut lfo = s.device("mod_lfo").unwrap_or_else(|| s.device("room_reverb").unwrap());
        lfo.mod_target = Some((verb_uid, 0));
        s.tracks[a].devices = vec![rack, lfo];
        s.tracks[a].auto = vec![AutoLane { target: AutoTarget::Device { dev: verb_uid, param: 1 }, points: vec![], unlinked: 0.0 }];
        // (and a clip envelope on it, #323)
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        c.envelopes = vec![AutoLane { target: AutoTarget::Device { dev: verb_uid, param: 2 }, points: vec![], unlinked: 0.0 }];
        s.tracks[a].slots[0] = Some(c);
        let mut copy = s.tracks[a].clone();
        let map = s.renew_device_ids(&mut copy.devices);
        remap_track(&mut copy, &map);
        let new_verb = map.iter().find(|m| m.0 == verb_uid).map(|m| m.1).expect("the nested reverb is renewed");
        assert_ne!(new_verb, verb_uid);
        assert_eq!(copy.devices[0].chains[0].devices[0].kit_returns[0].devices[0].uid, new_verb);
        assert_eq!(copy.devices[1].mod_target, Some((new_verb, 0)));
        assert_eq!(copy.auto[0].target, AutoTarget::Device { dev: new_verb, param: 1 });
        assert_eq!(copy.slots[0].as_ref().unwrap().envelopes[0].target, AutoTarget::Device { dev: new_verb, param: 2 });
    }
}

#[cfg(test)]
mod reload_tests {
    use super::*;

    /// Reopening a Set loads every sample it refers to: a take lane's clip, a drum kit inside an
    /// Instrument Rack, and a frozen track's kept original (#55, #146). Locate Missing Samples
    /// walks the same ones.
    #[test]
    fn reopening_loads_takes_racks_and_frozen_tracks() {
        // a tiny 16-bit mono wav
        let dir = crate::test_dir::TestDir::new("reload");
        let wav = dir.join("hit.wav");
        let pcm: Vec<u8> = (0..480i16).flat_map(|i| ((i % 50) * 400).to_le_bytes()).collect();
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&48_000u32.to_le_bytes());
        b.extend_from_slice(&96_000u32.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
        b.extend_from_slice(&pcm);
        std::fs::write(&wav, b).unwrap();
        let r = || AudioRef { path: wav.to_string_lossy().to_string(), data: None };
        let clip = || {
            let mut c = Clip::midi("a", [0, 0, 0], 4.0);
            c.audio = Some(r());
            c
        };
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        s.tracks[a].takes = vec![TakeLane { name: "Take 1".into(), clips: vec![ArrClip { start: 0.0, len: 4.0, clip: clip(), offset: 0.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 }], comped: vec![], ..Default::default() }];
        let m = s.add_track(TrackKind::Midi, 1);
        let mut kit = s.device("drum_kit").unwrap();
        kit.pads = vec![None; crate::fx::KIT_PADS];
        kit.pads[36] = Some(r());
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { name: "Kit".into(), devices: vec![kit], ..Default::default() }];
        s.tracks[m].devices.push(rack);
        let f = s.add_track(TrackKind::Audio, 2);
        let mut original = s.tracks[f].clone();
        original.slots[0] = Some(clip());
        s.tracks[f].frozen = Some(Box::new(original));
        let count = |s: &mut Song| {
            let (mut with, mut without) = (0, 0);
            s.audio_refs_mut(&mut |a| if a.data.is_some() { with += 1 } else { without += 1 });
            (with, without)
        };
        assert_eq!(count(&mut s), (0, 3), "three samples to find");
        let errors = s.reload_audio(&[]);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(count(&mut s), (3, 0), "all three loaded");
    }
}

#[cfg(test)]
mod kit_migration_tests {
    use super::*;

    #[test]
    fn a_sixteen_pad_kit_moves_its_pads_to_their_notes() {
        let mut d = Device::new(5, "drum_kit").unwrap();
        // as saved before: pad 0 was C1, the selected pad the third
        d.pads_by_note = false;
        d.pads = vec![None; 16];
        d.pads[0] = Some(AudioRef { path: "kick.wav".into(), data: None });
        d.pad_mix = vec![PadMix::default(); 16];
        d.pad_mix[0].tune = 2.0;
        d.sel_pad = 2;
        migrate_kit_pads(&mut d);
        assert_eq!(d.pads.len(), crate::fx::KIT_PADS);
        assert!(d.pads[36].as_ref().is_some_and(|a| a.path == "kick.wav"));
        assert!(d.pads[0].is_none());
        assert_eq!(d.pad_mix[36].tune, 2.0);
        assert_eq!(d.sel_pad, 38);
        // done once only
        migrate_kit_pads(&mut d);
        assert!(d.pads[36].is_some());
        // a new kit starts showing C1
        let n = Device::new(6, "drum_kit").unwrap();
        assert_eq!((n.pad_view, n.sel_pad, n.pads_by_note), (36, 36, true));
    }
}

#[cfg(test)]
mod fill_params_tests {
    use super::*;

    /// A device saved before a control was added gets the new control's default when the Set
    /// is tidied (a Grain Player saved with 17 values crashed the panel, which reads all 19).
    #[test]
    fn devices_saved_before_new_controls_get_their_defaults() {
        let mut s = Song::empty();
        let i = s.add_track(TrackKind::Midi, 0);
        let mut d = s.device("grain_player").unwrap();
        let full = d.params.len();
        d.params.truncate(full - 2);
        s.tracks[i].devices.push(d);
        s.fix();
        let d = &s.tracks[i].devices[0];
        assert_eq!(d.params.len(), full);
        assert_eq!(d.get("region_end"), Some(100.0));
    }
}

/// Devices taken out by an edit take what aims at them along (#747, #748).
#[cfg(test)]
mod forget_tests {
    use super::*;

    fn lane(dev: u64) -> AutoLane {
        AutoLane { target: AutoTarget::Device { dev, param: 0 }, points: vec![AutoPoint { beat: 0.0, value: 0.5, curve: 0.0 }], unlinked: 0.0 }
    }

    /// An instrument put in place of another: the old one's lane, clip envelope and the LFO
    /// aimed at it go (#747).
    #[test]
    fn a_replaced_instrument_takes_its_lanes_along() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        let old = s.device("subtractive_synth").unwrap();
        let ou = old.uid;
        let mut lfo = s.device("mod_lfo").unwrap();
        lfo.mod_target = Some((ou, 0));
        s.tracks[t].devices = vec![lfo, old];
        s.tracks[t].auto.push(lane(ou));
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        c.envelopes.push(lane(ou));
        s.tracks[t].arrangement.push(ArrClip::new(0.0, 4.0, c));
        let new = s.device("duo_synth").unwrap();
        s.tracks[t].put_device(new, None, &[]).unwrap();
        let tr = &s.tracks[t];
        assert!(tr.auto.is_empty(), "the old instrument's lane went");
        assert!(tr.arrangement[0].clip.envelopes.is_empty(), "and its clip envelope");
        assert!(tr.devices.iter().all(|d| d.mod_target.is_none()), "no LFO aims at it");
    }

    /// Ungroup on a rack: what aimed at the rack itself goes; what aims at its chains' devices
    /// stays with them (#748).
    #[test]
    fn an_ungrouped_rack_takes_its_own_lanes_along() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Audio, 0);
        let u = s.device("stereo_utility").unwrap();
        let uu = u.uid;
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![Chain { name: "A".into(), devices: vec![u], ..Default::default() }];
        let ru = rack.uid;
        let mut lfo = s.device("mod_lfo").unwrap();
        lfo.mod_target = Some((ru, 0));
        s.tracks[t].devices = vec![lfo, rack];
        s.tracks[t].auto = vec![lane(ru), lane(uu)];
        s.tracks[t].ungroup_rack(1).unwrap();
        let tr = &s.tracks[t];
        let targets: Vec<AutoTarget> = tr.auto.iter().map(|l| l.target).collect();
        assert_eq!(targets, vec![AutoTarget::Device { dev: uu, param: 0 }], "the rack's lane went, the utility's stayed");
        assert!(tr.devices[0].mod_target.is_none(), "no LFO aims at the rack");
    }
}

#[cfg(test)]
mod repair_tests {
    use super::*;

    /// `fix` hands out ids past every one in use - devices two racks deep and a frozen track's
    /// kept original included - and repairs a tempo or signature no beat calculation can use
    /// (#58, #152, #228); devices that deep get every control filled in.
    #[test]
    fn fix_repairs_ids_tempo_signatures_and_deep_racks() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut inner = s.device("rack").unwrap();
        let mut deep = s.device("room_reverb").unwrap();
        deep.uid = 9_000;
        deep.params.clear();
        inner.chains = vec![Chain { devices: vec![deep], ..Default::default() }];
        let mut outer = s.device("rack").unwrap();
        outer.chains = vec![Chain { devices: vec![inner], ..Default::default() }];
        s.tracks[a].devices = vec![outer];
        let mut fz = s.tracks[a].clone();
        let mut kept = s.device("room_reverb").unwrap();
        kept.uid = 12_000;
        fz.devices = vec![kept];
        s.tracks[a].frozen = Some(Box::new(fz));
        s.next_uid = 5;
        s.tempo = f64::NAN;
        s.sig_num = 0;
        s.sig_den = 3;
        s.fix();
        assert!(s.next_uid >= 12_000, "next id {}", s.next_uid);
        assert_eq!((s.tempo, s.sig_num, s.sig_den), (120.0, 1, 4));
        let d = &s.tracks[a].devices[0].chains[0].devices[0].chains[0].devices[0];
        assert!(!d.params.is_empty(), "the device two racks deep has its controls");
    }

    /// A copied frozen track gets new device ids in its kept original too (#336).
    #[test]
    fn a_copied_frozen_track_gets_ids_of_its_own() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let d = s.device("room_reverb").unwrap();
        let mut fz = s.tracks[a].clone();
        fz.devices = vec![d.clone()];
        s.tracks[a].devices = vec![d];
        s.tracks[a].frozen = Some(Box::new(fz));
        let mut copy = s.tracks[a].clone();
        let from = copy.uid;
        copy.uid = s.uid();
        s.renew_copy_ids(&mut copy, from);
        let old = s.tracks[a].frozen.as_ref().unwrap().devices[0].uid;
        assert_ne!(copy.frozen.as_ref().unwrap().devices[0].uid, old);
        assert_ne!(copy.devices[0].uid, s.tracks[a].devices[0].uid);
    }

    /// A copied track's modulator mapped to its own volume (or pan) moves its copy's, not the
    /// source track's - in its frozen original too (#662).
    #[test]
    fn a_copied_track_modulates_its_own_mixer() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let src = s.tracks[a].uid;
        let mut lfo = s.device("mod_lfo").unwrap();
        lfo.mod_target = Some((src, 0));
        lfo.mod_more = vec![(src, 1)];
        let mut fz = s.tracks[a].clone();
        fz.devices = vec![lfo.clone()];
        s.tracks[a].devices = vec![lfo];
        s.tracks[a].frozen = Some(Box::new(fz));
        let block = s.track_block(a);
        s.insert_track_block(a + 1, block, None);
        let copy = &s.tracks[a + 1];
        assert_ne!(copy.uid, src);
        let d = &copy.devices[0];
        assert_eq!(d.mod_target.map(|t| t.0), Some(copy.uid), "its volume: the copy's");
        assert_eq!(d.mod_more.first().map(|t| t.0), Some(copy.uid), "its pan: the copy's");
        let fd = &copy.frozen.as_ref().unwrap().devices[0];
        assert_eq!(fd.mod_target.map(|t| t.0), Some(copy.uid), "the frozen original's too");
        // the source keeps its own
        assert_eq!(s.tracks[a].devices[0].mod_target.map(|t| t.0), Some(src));
    }

    /// Expression points from a file come out finite, within the note and in order, so a drag
    /// between neighbours never panics (#150).
    #[test]
    fn expression_points_are_tidied() {
        let mut e = Expr::default();
        e.n[0] = 3;
        e.pts[0][0] = [0.9, 1.0];
        e.pts[0][1] = [f32::NAN, f32::INFINITY];
        e.pts[0][2] = [5.0, 0.5];
        e.tidy();
        let p = &e.pts[0][..e.n[0] as usize];
        assert!(p.iter().all(|q| q[0].is_finite() && (0.0..=1.0).contains(&q[0]) && q[1].is_finite()), "{p:?}");
        assert!(p.windows(2).all(|w| w[0][0] <= w[1][0]), "{p:?}");
    }
}

/// Inserting and deleting time on a frozen track moves its original too, so Unfreeze brings it
/// back in line (#520).
#[cfg(test)]
mod frozen_time_tests {
    use super::*;

    #[test]
    fn time_edits_reach_a_frozen_tracks_original() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        let mut orig = s.tracks[t].clone();
        orig.arrangement.push(ArrClip::new(32.0, 4.0, Clip::midi("c", [0, 0, 0], 4.0)));
        s.tracks[t].frozen = Some(Box::new(orig));
        s.tracks[t].arrangement.push(ArrClip::new(32.0, 4.0, Clip::midi("frozen", [0, 0, 0], 4.0)));
        s.insert_time(0.0, 16.0);
        let fz = |s: &Song| s.tracks[t].frozen.as_ref().unwrap().arrangement[0].start;
        assert_eq!((s.tracks[t].arrangement[0].start, fz(&s)), (48.0, 48.0));
        s.delete_time(0.0, 8.0);
        assert_eq!((s.tracks[t].arrangement[0].start, fz(&s)), (40.0, 40.0));
    }

    /// Duplicate Time (Copy and Paste Time) on a frozen track copies its kept original's part
    /// too: Unfreeze brings back the copy, not a silent gap (#749).
    #[test]
    fn duplicate_time_reaches_a_frozen_tracks_original() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        let mut orig = s.tracks[t].clone();
        orig.arrangement.push(ArrClip::new(0.0, 4.0, Clip::midi("notes", [0, 0, 0], 4.0)));
        orig.auto.push(AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: 0.2, curve: 0.0 }, AutoPoint { beat: 4.0, value: 0.8, curve: 0.0 }], unlinked: 0.0 });
        s.tracks[t].frozen = Some(Box::new(orig));
        s.tracks[t].arrangement.push(ArrClip::new(0.0, 4.0, Clip::midi("render", [0, 0, 0], 4.0)));
        s.duplicate_time(0.0, 4.0);
        let fz = s.tracks[t].frozen.as_ref().unwrap();
        let starts: Vec<(f64, String)> = fz.arrangement.iter().map(|a| (a.start, a.clip.name.clone())).collect();
        assert_eq!(starts, vec![(0.0, "notes".to_string()), (4.0, "notes".to_string())], "the kept original's clip copied after itself");
        let v = fz.auto[0].value_at(6.0);
        assert!((v - 0.5).abs() < 0.01, "its automation copied too: {v}");
        assert_eq!(s.tracks[t].arrangement.len(), 2, "the render as well");
    }
}

/// A bent automation segment passes below (curve up) or above (curve down) the straight line
/// between its points, and a Set saved before curves existed still reads (straight lines).
#[cfg(test)]
mod curve_tests {
    use super::*;

    #[test]
    fn a_bent_segment_bends_and_old_sets_still_read() {
        let lane = |c: f32| AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: c }, AutoPoint { beat: 4.0, value: 1.0, curve: 0.0 }], unlinked: 0.0 };
        let straight = lane(0.0).value_at(2.0);
        assert!(lane(0.8).value_at(2.0) < straight - 0.1, "a curve up starts slowly");
        assert!(lane(-0.8).value_at(2.0) > straight + 0.1, "a curve down starts quickly");
        assert!((lane(0.8).value_at(4.0) - 1.0).abs() < 1e-6 && lane(0.8).value_at(0.0).abs() < 1e-6, "the ends stay put");
        let old: AutoPoint = serde_json::from_str(r#"{"beat":1.0,"value":0.5}"#).unwrap();
        assert_eq!(old.curve, 0.0);
    }
}

#[cfg(test)]
mod nan_audio_tests {
    /// A float WAV holding a NaN and an infinity loads as silence there, so a reverb's response,
    /// Cycle Blend or a granular voice never plays a sample that isn't a number (#244).
    #[test]
    fn a_float_wav_with_nan_loads_as_numbers() {
        let samples = [0.5f32, f32::NAN, -0.25, f32::INFINITY, 0.1, 0.0, 0.0, 0.0];
        let data: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&32u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);
        let td = crate::test_dir::TestDir::new("nan");
        let path = td.join("nan.wav");
        std::fs::write(&path, &wav).unwrap();
        let d = super::load_audio(&path.to_string_lossy());
        let d = d.unwrap();
        assert!(d.sample.channels.iter().flatten().all(|v| v.is_finite()), "every sample a number");
        assert!((d.sample.channels[0][0] - 0.5).abs() < 1e-6, "the numbers kept");
    }

    /// #244: an Ogg Vorbis file whose codebook minimum is a huge (finite in the header, infinite
    /// as f32) number decodes to non-finite samples in craft-audio's Vorbis decoder, which does
    /// not clean its output; `load_audio` turns them into silence, so no reverb response, Cycle
    /// Blend or granular voice gets a NaN from it.
    #[test]
    fn an_ogg_vorbis_file_decoding_to_infinity_loads_as_numbers() {
        // a valid file from craft-audio's encoder (a sine, so residue vectors are used)
        let sine: Vec<f32> = (0..9600).map(|i| 0.5 * (i as f32 * 0.05).sin()).collect();
        let buf = craft_audio::AudioBuffer { sample_rate: 48_000, channels: vec![sine] };
        let mut ogg = craft_audio::encode_ogg_vorbis(&buf, &craft_audio::OggVorbisOptions::default()).unwrap();
        // Vorbis I §9.2.2
        let unpack = |x: u32| {
            let m = f64::from(x & 0x001F_FFFF);
            let m = if x & 0x8000_0000 != 0 { -m } else { m };
            m * 2f64.powi(((x & 0x7FE0_0000) >> 21) as i32 - 788)
        };
        // walk the pages; in the setup header's page, every lattice book's (minimum, delta) pair
        // gets a minimum of -2^255 (finite as f64, -inf once the decoder stores it as f32)
        let mut patched = 0;
        let mut at = 0;
        while at + 27 <= ogg.len() && &ogg[at..at + 4] == b"OggS" {
            let segs = ogg[at + 26] as usize;
            let body = at + 27 + segs;
            let len: usize = ogg[at + 27..body].iter().map(|&b| b as usize).sum();
            if ogg.get(body..body + 7) == Some(&b"\x05vorbis"[..]) {
                let bit = |p: &[u8], i: usize| (p[i / 8] >> (i % 8)) & 1;
                let read = |p: &[u8], i: usize| (0..32).fold(0u32, |v, k| v | (u32::from(bit(p, i + k)) << k));
                let pairs = [(-1.0, 1.0), (-2.0, 1.0), (-4.0, 1.0), (-7.0, 1.0), (-105.0, 15.0), (-1575.0, 225.0)];
                let huge: u32 = 0x8000_0000 | (1023 << 21) | 0x10_0000;
                let mut i = 0;
                while i + 64 <= len * 8 {
                    let p = &ogg[body..body + len];
                    if pairs.contains(&(unpack(read(p, i)), unpack(read(p, i + 32)))) {
                        for k in 0..32 {
                            let (byte, mask) = (body + (i + k) / 8, 1u8 << ((i + k) % 8));
                            if (huge >> k) & 1 != 0 { ogg[byte] |= mask } else { ogg[byte] &= !mask }
                        }
                        patched += 1;
                        i += 64;
                    } else {
                        i += 1;
                    }
                }
                // the page's CRC (RFC 3533: poly 0x04C11DB7, unreflected, from 0, field zeroed)
                ogg[at + 22..at + 26].fill(0);
                let crc = ogg[at..body + len].iter().fold(0u32, |mut c, &b| {
                    c ^= u32::from(b) << 24;
                    for _ in 0..8 {
                        c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
                    }
                    c
                });
                ogg[at + 22..at + 26].copy_from_slice(&crc.to_le_bytes());
            }
            at = body + len;
        }
        assert!(patched >= 6, "the encoder's lattice books found ({patched})");
        // the decoder itself lets the infinities through (else this test would prove nothing)
        let raw = craft_audio::vorbis::decoder::decode_ogg(&ogg).expect("the patched file still decodes");
        assert!(raw.channels.iter().flatten().any(|v| !v.is_finite()), "the decoder gives non-finite samples");
        let td = crate::test_dir::TestDir::new("nan-ogg");
        let path = td.join("inf.ogg");
        std::fs::write(&path, &ogg).unwrap();
        let d = super::load_audio(&path.to_string_lossy()).unwrap();
        assert!(d.sample.channels.iter().flatten().all(|v| v.is_finite()), "every sample a number");
    }
}
