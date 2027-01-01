//! The clip panel's Transform and Generate tools (beyond Arpeggiate, which lives with the
//! panel): each tool is a name, a few whole-number settings and a function that changes a
//! clip's notes. Transforms work on the selected notes (or all of them); generators write new
//! notes into the clip (replacing the selected ones, or adding to an empty clip). AbleCraft's
//! own set of tools and wording.

use crate::model::{Clip, Note, clip_end};

/// How a setting is shown.
#[derive(Clone, Copy)]
pub enum Fmt {
    Num,
    Pct,
    /// A step size: an index into [`STEPS`].
    Step,
    Choice(&'static [&'static str]),
}

/// The lowest and the highest of these pitches ((127, 0) of none): how far they can move together
/// is `-lowest` down and `127 - highest` up.
pub fn pitch_span(pitches: impl Iterator<Item = u8>) -> (i32, i32) {
    pitches.fold((127, 0), |(l, h), p| (l.min(p as i32), h.max(p as i32)))
}

pub const STEPS: [(&str, f64); 5] = [("1/32", 0.125), ("1/16", 0.25), ("1/8", 0.5), ("1/4", 1.0), ("1/2", 2.0)];

#[derive(Clone, Copy)]
pub struct Param {
    pub name: &'static str,
    pub min: i32,
    pub max: i32,
    pub default: i32,
    pub fmt: Fmt,
}

const fn p(name: &'static str, min: i32, max: i32, default: i32, fmt: Fmt) -> Param {
    Param { name, min, max, default, fmt }
}

/// What a tool knows about the Set: which pitches are in its scale, and its root.
pub struct Ctx<'a> {
    pub in_scale: &'a dyn Fn(u8) -> bool,
    pub root: u8,
    /// How long a bar is where the clip is, in beats.
    pub bar: f64,
}

pub struct Tool {
    pub name: &'static str,
    pub help: &'static str,
    pub params: &'static [Param],
    /// Changes the clip; returns the line for the status bar.
    pub run: fn(&mut Clip, &[usize], &[i32], &Ctx) -> String,
}

pub fn fmt_value(prm: &Param, v: i32) -> String {
    match prm.fmt {
        Fmt::Num => v.to_string(),
        Fmt::Pct => format!("{v} %"),
        Fmt::Step => STEPS.get(v as usize).map(|s| s.0.to_string()).unwrap_or_default(),
        Fmt::Choice(c) => c.get(v as usize).copied().unwrap_or("").to_string(),
    }
}

// a small fixed random source, so a Seed setting gives the same result every time
struct Rng(u64);
impl Rng {
    fn new(seed: i32) -> Self {
        Rng(0x9E37_79B9_7F4A_7C15 ^ (seed as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9) | 1)
    }
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn chord_groups(c: &Clip, tgt: &[usize]) -> Vec<Vec<usize>> {
    let mut idx: Vec<usize> = tgt.to_vec();
    idx.sort_by(|a, b| c.notes[*a].start.total_cmp(&c.notes[*b].start).then(c.notes[*a].pitch.cmp(&c.notes[*b].pitch)));
    let mut out: Vec<Vec<usize>> = vec![];
    for i in idx {
        match out.last_mut() {
            Some(g) if (c.notes[g[0]].start - c.notes[i].start).abs() < 1e-6 => g.push(i),
            _ => out.push(vec![i]),
        }
    }
    out
}

// ------------------------------------------------------------------ transforms

fn strum(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // each chord's notes start one after another, low to high (or high to low)
    let gap = v[0] as f64 / 1000.0;
    let down = v[1] == 1;
    let span = crate::model::PlaySpan::of(c);
    let mut n = 0;
    // (a switched-off note takes no place in the strum: the chord began late, or had a hole - #1699)
    let sounding: Vec<usize> = tgt.iter().copied().filter(|&i| !c.notes[i].off).collect();
    for g in chord_groups(c, &sounding) {
        let mut g = g;
        if down {
            g.reverse();
        }
        for (k, &i) in g.iter().enumerate() {
            let shift = gap * k as f64;
            let note = &mut c.notes[i];
            // (kept in what the clip plays: a chord near its end was strummed past it, silent - #1445)
            note.start = span.keep(note.start, note.start + shift);
            note.set_len((note.len - shift).max(0.03));
            n += 1;
        }
    }
    format!("Strummed {n} notes")
}

fn chop(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // each note cut into equal parts, each part Gate of its slot long; Accent makes every
    // other part softer
    let parts = v[0].max(1) as usize;
    let gate = v[1] as f64 / 100.0;
    let soft = 1.0 - v[2] as f32 / 100.0;
    let mut added = vec![];
    // (the notes really cut: one whose parts would be under 1/64 beat is left alone)
    let mut chopped = 0;
    let mut full = false;
    for &i in tgt {
        let Some(n) = c.notes.get(i).cloned() else { continue };
        let slot = n.len / parts as f64;
        if slot < 1.0 / 64.0 {
            continue;
        }
        // (a whole note at a time, up to MAX_GEN_NOTES in the clip - a big clip chopped again
        // and again grew past what the views and the engine walk on every edit - #1040)
        if c.notes.len() + added.len() + parts - 1 > MAX_GEN_NOTES {
            full = true;
            break;
        }
        chopped += 1;
        for k in 0..parts {
            // (with its own part of the note's expression: each part played the whole curve - #1369)
            let mut m = n.part(slot * k as f64, (slot * gate).max(1.0 / 64.0));
            if k % 2 == 1 {
                m.vel = ((m.vel as f32) * soft).round().clamp(1.0, 127.0) as u8;
            }
            if k == 0 {
                c.notes[i] = m;
            } else {
                added.push(m);
            }
        }
    }
    let n = added.len();
    c.notes.extend(added);
    let stop = if full { format!(" (stopped at {MAX_GEN_NOTES} notes in the clip)") } else { String::new() };
    format!("Chopped {chopped} notes into {parts} parts ({n} new){stop}")
}

fn quantize(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // starts (and, if chosen, ends) moved toward the nearest grid line by Amount
    let g = STEPS.get(v[0] as usize).map(|s| s.1).unwrap_or(0.25);
    let amt = v[1] as f64 / 100.0;
    let ends = v[2] == 1;
    let span = crate::model::PlaySpan::of(c);
    for &i in tgt {
        let Some(n) = c.notes.get_mut(i) else { continue };
        let (was, end) = (n.start, n.start + n.len);
        let s = (n.start / g).round() * g;
        n.start += (s - n.start) * amt;
        if ends {
            let e = ((end / g).round() * g).max(n.start + g * 0.5);
            let ne = end + (e - end) * amt;
            n.set_len((ne - n.start).max(1.0 / 64.0));
        }
        // (only the starts: each note keeps its length, as with Quantize - keeping its end left a short
        // note moved later next to nothing - #1252)
        // (and in what the clip plays: one rounded up to its end was silent - #1445)
        n.start = span.keep(was, n.start);
    }
    format!("Quantized {} notes to {}", tgt.len(), STEPS.get(v[0] as usize).map(|s| s.0).unwrap_or("1/16"))
}

fn glue(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // notes of the same pitch that touch (or nearly: within Gap) become one long note
    let gap = v[0] as f64 / 1000.0;
    // (a switched-off note stays out of it: the sounding one joined onto it went silent - #1113)
    let mut idx: Vec<usize> = tgt.iter().copied().filter(|&i| c.notes.get(i).is_some_and(|n| !n.off)).collect();
    idx.sort_by(|a, b| c.notes[*a].pitch.cmp(&c.notes[*b].pitch).then(c.notes[*a].start.total_cmp(&c.notes[*b].start)));
    let mut gone: Vec<usize> = vec![];
    let mut k = 0;
    while k < idx.len() {
        let head = idx[k];
        let mut j = k + 1;
        while j < idx.len() {
            let (h, x) = (c.notes[head], c.notes[idx[j]]);
            if x.pitch != h.pitch || x.start > h.start + h.len + gap + 1e-9 {
                break;
            }
            // (with its expression: the joined note played on without it - #1708)
            c.notes[head].join(&x);
            gone.push(idx[j]);
            j += 1;
        }
        k = j;
    }
    let n = gone.len();
    gone.sort_unstable();
    for i in gone.into_iter().rev() {
        c.notes.remove(i);
    }
    format!("Glued {n} notes onto their neighbours")
}

/// For a note starting at a beat of `c`, where the next one that sounds starts - of all the clip's
/// notes, picked or not (#1695), but none that is switched off (#1603) -, else where the clip's play
/// ends: its End marker with Loop off (past the loop's end the last note was squashed to nothing -
/// #1540, #1559).
pub fn legato_ends(c: &Clip) -> impl Fn(f64) -> f64 + use<> {
    let end = clip_end(c);
    let mut starts: Vec<f64> = c.notes.iter().filter(|n| !n.off).map(|n| n.start).collect();
    starts.sort_by(f64::total_cmp);
    move |at| {
        let next = starts.get(starts.partition_point(|s| *s <= at + 1e-6)).copied().unwrap_or(end);
        // (a note past the clip's end is never heard)
        if at < end { next.min(end) } else { next }
    }
}

fn span(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // note lengths: Legato (to the next start), a fixed length, or a share of their own length
    let mode = v[0];
    let until = legato_ends(c);
    for &i in tgt {
        let n = &mut c.notes[i];
        n.set_len(match mode {
            0 => (until(n.start) - n.start).max(0.03),
            1 => STEPS.get(v[1] as usize).map(|s| s.1).unwrap_or(0.25),
            _ => (n.len * v[2] as f64 / 100.0).max(0.03),
        });
    }
    format!("Changed the length of {} notes", tgt.len())
}

fn ornament(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // a short grace note before each note: the same pitch (flam) or a step above / below
    let gap = v[0] as f64 / 1000.0;
    let interval = match v[1] {
        0 => 0,
        1 => 2,
        _ => -2,
    };
    let vel = v[2] as f32 / 100.0;
    let span = crate::model::PlaySpan::of(c);
    let mut added = vec![];
    let mut full = false;
    for &i in tgt {
        let n = c.notes[i];
        // (a switched-off note gets no grace note: only that would be heard - #1113; nor does one
        // at the first beat that plays: the grace note before it never would)
        if n.start < gap || n.off || !span.plays_with(n.start - gap, n.start) {
            continue;
        }
        // (up to MAX_GEN_NOTES in the clip, as every generator - #1040)
        if c.notes.len() + added.len() >= MAX_GEN_NOTES {
            full = true;
            break;
        }
        added.push(Note { pitch: (n.pitch as i32 + interval).clamp(0, 127) as u8, start: n.start - gap, len: gap.min(n.len), vel: ((n.vel as f32) * vel).round().clamp(1.0, 127.0) as u8, prob: n.prob, vel_dev: 0, expr: Default::default(), off: false });
    }
    let k = added.len();
    c.notes.extend(added);
    let stop = if full { format!(" (stopped at {MAX_GEN_NOTES} notes in the clip)") } else { String::new() };
    format!("Added {k} grace notes{stop}")
}

fn recombine(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // moves one quality of the notes along: their pitches, lengths or velocities rotate by
    // the given number of places (in time order), or are shuffled
    let what = v[0];
    let rot = v[1];
    let shuffle = v[2] == 1;
    let mut idx: Vec<usize> = tgt.to_vec();
    idx.sort_by(|a, b| c.notes[*a].start.total_cmp(&c.notes[*b].start));
    if idx.len() < 2 {
        return "Recombine needs two or more notes".into();
    }
    let n = idx.len();
    let order: Vec<usize> = if shuffle {
        let mut o: Vec<usize> = (0..n).collect();
        let mut r = Rng::new(rot);
        for k in (1..n).rev() {
            let j = (r.next() * (k + 1) as f64) as usize;
            o.swap(k, j.min(k));
        }
        o
    } else {
        (0..n).map(|k| (k as i32 + rot).rem_euclid(n as i32) as usize).collect()
    };
    let before: Vec<Note> = idx.iter().map(|&i| c.notes[i]).collect();
    for (k, &i) in idx.iter().enumerate() {
        let src = before[order[k]];
        let note = &mut c.notes[i];
        match what {
            0 => note.pitch = src.pitch,
            1 => note.set_len(src.len),
            _ => note.vel = src.vel,
        }
    }
    format!("Recombined {n} notes")
}

fn velocity_shaper(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // velocities follow a line from Start to End across the notes, bent by Curve
    let (a, b) = (v[0] as f64, v[1] as f64);
    let curve = v[2] as f64 / 100.0;
    let lo = tgt.iter().map(|&i| c.notes[i].start).fold(f64::INFINITY, f64::min);
    let hi = tgt.iter().map(|&i| c.notes[i].start).fold(f64::NEG_INFINITY, f64::max);
    for &i in tgt {
        let t = if hi > lo { (c.notes[i].start - lo) / (hi - lo) } else { 0.0 };
        let t = if curve >= 0.0 { t.powf(1.0 + curve * 3.0) } else { 1.0 - (1.0 - t).powf(1.0 - curve * 3.0) };
        c.notes[i].vel = (a + (b - a) * t).round().clamp(1.0, 127.0) as u8;
    }
    format!("Shaped the velocity of {} notes", tgt.len())
}

fn time_warp(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // notes drift closer together toward the end (speed up) or the start (slow down), the
    // first and last start staying put
    let amt = v[0] as f64 / 100.0;
    let lo = tgt.iter().map(|&i| c.notes[i].start).fold(f64::INFINITY, f64::min);
    let hi = tgt.iter().map(|&i| c.notes[i].start).fold(f64::NEG_INFINITY, f64::max);
    if hi <= lo {
        return "Time Warp needs notes at different times".into();
    }
    let e = 2f64.powf(-amt * 1.5);
    for &i in tgt {
        let t = (c.notes[i].start - lo) / (hi - lo);
        c.notes[i].start = lo + (hi - lo) * t.powf(e);
    }
    format!("Warped the timing of {} notes", tgt.len())
}

/// The most notes a tool writes into a clip, and the most grid steps it walks: a very long clip
/// or two notes far apart would otherwise make billions of them and freeze the window.
pub const MAX_GEN_NOTES: usize = 100_000;
const MAX_GEN_STEPS: f64 = 1_000_000.0;

/// Where a generator stops writing: the clip's end, or after `MAX_GEN_STEPS` steps.
fn gen_end(c: &Clip, step: f64) -> f64 {
    clip_end(c).min(step * MAX_GEN_STEPS)
}

fn connect(c: &mut Clip, tgt: &[usize], v: &[i32], ctx: &Ctx) -> String {
    // passing notes in the gaps: from each note toward the next one, step by step through the
    // Set's scale, one every Rate, as long as the gap lasts
    let step = STEPS.get(v[0] as usize).map(|s| s.1).unwrap_or(0.25);
    let vel = v[1] as f32 / 100.0;
    // (between the notes that sound, not the switched-off ones - #1113)
    let mut idx: Vec<usize> = tgt.iter().copied().filter(|&i| !c.notes[i].off).collect();
    idx.sort_by(|a, b| c.notes[*a].start.total_cmp(&c.notes[*b].start));
    let mut added = vec![];
    for w in idx.windows(2) {
        let (a, b) = (c.notes[w[0]], c.notes[w[1]]);
        let mut t = a.start + a.len.max(step);
        let mut p = a.pitch as i32;
        let dir = (b.pitch as i32 - p).signum();
        let mut walked = 0.0;
        while t + step * 0.5 < b.start && c.notes.len() + added.len() < MAX_GEN_NOTES && walked < MAX_GEN_STEPS {
            walked += 1.0;
            // the next scale note toward the target
            if dir != 0 && p != b.pitch as i32 {
                p += dir;
                while !(ctx.in_scale)(p.clamp(0, 127) as u8) && p != b.pitch as i32 {
                    p += dir;
                }
            }
            added.push(Note { pitch: p.clamp(0, 127) as u8, start: t, len: (step * 0.9).min(b.start - t), vel: ((a.vel as f32) * vel).round().clamp(1.0, 127.0) as u8, prob: a.prob, vel_dev: 0, expr: Default::default(), off: false });
            t += step;
        }
    }
    let k = added.len();
    c.notes.extend(added);
    if c.notes.len() >= MAX_GEN_NOTES {
        return format!("Connected the notes with {k} passing notes (stopped at {MAX_GEN_NOTES} notes in the clip)");
    }
    format!("Connected the notes with {k} passing notes")
}

// ------------------------------------------------------------------ generators

fn shape(c: &mut Clip, tgt: &[usize], v: &[i32], ctx: &Ctx) -> String {
    // a melody following a drawn line (rise, fall, arch, valley, wave or zigzag) over the
    // clip, its notes snapped to the Set's scale
    let step = STEPS.get(v[1] as usize).map(|s| s.1).unwrap_or(0.25);
    let low = v[2];
    let range = v[3].max(1) as f64;
    let gate = v[4] as f64 / 100.0;
    let pool = scale_pitches(ctx, low, 64);
    if pool.is_empty() {
        return "No scale pitches above that note".into();
    }
    clear_for_new(c, tgt);
    let n = ((gen_end(c, step) / step).floor() as usize).clamp(1, MAX_GEN_NOTES.saturating_sub(c.notes.len()).max(1));
    for k in 0..n {
        let x = k as f64 / (n.max(2) - 1) as f64;
        let y = match v[0] {
            0 => x,
            1 => 1.0 - x,
            2 => 1.0 - (2.0 * x - 1.0).abs(),
            3 => (2.0 * x - 1.0).abs(),
            4 => 0.5 + 0.5 * (x * std::f64::consts::TAU * 2.0).sin(),
            _ => if k % 2 == 0 { x * 0.6 } else { x * 0.6 + 0.4 },
        };
        let deg = (y * (range - 1.0)).round() as usize;
        let pitch = pool[deg.min(pool.len() - 1)];
        c.notes.push(Note { pitch, start: k as f64 * step, len: (step * gate).max(0.03), vel: (80.0 + 30.0 * y) as u8, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
    }
    format!("Shaped {n} notes")
}

fn scale_pitches(ctx: &Ctx, from: i32, count: usize) -> Vec<u8> {
    let mut out = vec![];
    let mut p = from.clamp(0, 127);
    while out.len() < count && p <= 127 {
        if (ctx.in_scale)(p as u8) {
            out.push(p as u8);
        }
        p += 1;
    }
    out
}

fn clear_for_new(c: &mut Clip, tgt: &[usize]) {
    // a generator replaces the selected notes (all of them when none are selected)
    let mut keep = vec![true; c.notes.len()];
    for &i in tgt {
        if i < keep.len() {
            keep[i] = false;
        }
    }
    let mut k = 0;
    c.notes.retain(|_| {
        let r = keep[k];
        k += 1;
        r
    });
}

fn rhythm(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    // one pitch on a step grid: every step, with a share of them left out at random, accents
    // on the beats
    let step = STEPS.get(v[0] as usize).map(|s| s.1).unwrap_or(0.25);
    let density = v[1] as f64 / 100.0;
    let pitch = v[2].clamp(0, 127) as u8;
    let mut r = Rng::new(v[3]);
    clear_for_new(c, tgt);
    let mut n = 0;
    let mut t = 0.0;
    while t < gen_end(c, step) - 1e-9 && c.notes.len() < MAX_GEN_NOTES {
        let on_beat = (t - t.round()).abs() < 1e-9;
        if on_beat || r.next() < density {
            c.notes.push(Note { pitch, start: t, len: step * 0.9, vel: if on_beat { 112 } else { 84 }, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            n += 1;
        }
        t += step;
    }
    format!("Generated a rhythm of {n} notes")
}

/// Spreads `hits` onsets as evenly as possible over `steps` (the Euclidean pattern).
pub fn euclid(hits: usize, steps: usize, rotate: i32) -> Vec<bool> {
    let steps = steps.max(1);
    let hits = hits.min(steps);
    let base: Vec<bool> = (0..steps).map(|k| (k * hits) % steps < hits && hits > 0).collect();
    let mut out = vec![false; steps];
    // the rule above gives an evenly spread pattern; rotate it
    for k in 0..steps {
        out[(k as i32 + rotate).rem_euclid(steps as i32) as usize] = base[k];
    }
    out
}

fn euclidean(c: &mut Clip, tgt: &[usize], v: &[i32], _: &Ctx) -> String {
    let (steps, hits, rot) = (v[0].max(1) as usize, v[1].max(0) as usize, v[2]);
    let step = STEPS.get(v[3] as usize).map(|s| s.1).unwrap_or(0.25);
    let pitch = v[4].clamp(0, 127) as u8;
    let pat = euclid(hits, steps, rot);
    clear_for_new(c, tgt);
    let mut n = 0;
    let mut t = 0.0;
    let mut k = 0;
    while t < gen_end(c, step) - 1e-9 && c.notes.len() < MAX_GEN_NOTES {
        if pat[k % steps] {
            c.notes.push(Note { pitch, start: t, len: step * 0.9, vel: if k % steps == 0 { 115 } else { 96 }, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            n += 1;
        }
        t += step;
        k += 1;
    }
    // (the hits used: more than the steps are as many as the steps)
    format!("Generated a {}-in-{steps} pattern ({n} notes)", hits.min(steps))
}

fn seed(c: &mut Clip, tgt: &[usize], v: &[i32], ctx: &Ctx) -> String {
    // random notes from the Set's scale within a range, on a step grid
    let step = STEPS.get(v[0] as usize).map(|s| s.1).unwrap_or(0.25);
    let density = v[1] as f64 / 100.0;
    let low = v[2];
    let range = v[3].max(1) as usize;
    let mut r = Rng::new(v[4]);
    let pool = scale_pitches(ctx, low, range);
    if pool.is_empty() {
        return "No scale pitches in that range".into();
    }
    clear_for_new(c, tgt);
    let kept = c.notes.len();
    let mut n = 0;
    let mut t = 0.0;
    while t < gen_end(c, step) - 1e-9 && c.notes.len() < MAX_GEN_NOTES {
        if r.next() < density {
            let pitch = pool[((r.next() * pool.len() as f64) as usize).min(pool.len() - 1)];
            let len = step * (1.0 + (r.next() * 2.0).floor());
            // (the same note again: the one before ends here, or the two lay on each other and its
            // note-off ended this one - #1798. None is longer than two steps: looked for among them all, a long clip
            // took most of a minute)
            if let Some(before) = c.notes[kept..].iter_mut().rev().take_while(|n| n.start > t - 2.5 * step).find(|n| n.pitch == pitch && n.start + n.len > t) {
                before.len = t - before.start;
            }
            c.notes.push(Note { pitch, start: t, len: len.min(clip_end(c) - t).max(0.03), vel: (70.0 + r.next() * 50.0) as u8, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            n += 1;
        }
        t += step;
    }
    format!("Seeded {n} notes from the scale")
}

fn stacks(c: &mut Clip, tgt: &[usize], v: &[i32], ctx: &Ctx) -> String {
    // chords built from the scale: one chord per step length, walking a degree pattern
    // ("1 Bar" is one of the clip's own: in 3/4 the chords came every four beats - #1448)
    let step = crate::fx::Bars::of_len(ctx.bar).step(STEPS.get(v[0] as usize).map(|s| s.1).unwrap_or(1.0) * 4.0).0;
    let voices = v[1].clamp(2, 6) as usize;
    let low = v[2];
    let pattern: &[usize] = match v[3] {
        0 => &[0, 3, 4, 0],
        1 => &[0, 5, 3, 4],
        _ => &[0, 4, 5, 3],
    };
    // the ladder from the key's root: the first one at or above Lowest (from Lowest itself the
    // chords were built on whatever note that was - in C with Lowest G3, I-IV-V-I came out
    // V-I-ii-V, #848)
    let root = (low.clamp(0, 127)..=127).find(|p| p % 12 == ctx.root as i32 % 12).unwrap_or(low);
    // (the patterns and the thirds count the steps of a scale of seven notes: of any other they made
    // clusters. Those are built on the major or minor scale it is nearest to, by its third - #1799)
    let notes = (0..12).filter(|k| (ctx.in_scale)(((root + k) % 12 + 60) as u8)).count();
    let third = |k: i32| (ctx.in_scale)(((root + k) % 12 + 60) as u8);
    let minor = third(3) && !third(4);
    let (key, seven): (_, &[i32]) = if minor { ("minor", &[0, 2, 3, 5, 7, 8, 10]) } else { ("major", &[0, 2, 4, 5, 7, 9, 11]) };
    let near = |p: u8| seven.contains(&(p as i32 - root).rem_euclid(12));
    let plain = Ctx { in_scale: &near, ..*ctx };
    let ladder = scale_pitches(if notes == 7 { ctx } else { &plain }, root, 24);
    if ladder.len() < 12 {
        return "Not enough scale pitches above that note".into();
    }
    clear_for_new(c, tgt);
    let mut t = 0.0;
    let mut k = 0;
    let mut n = 0;
    while t < gen_end(c, step) - 1e-9 && c.notes.len() < MAX_GEN_NOTES {
        let deg = pattern[k % pattern.len()];
        for vo in 0..voices {
            if let Some(&pitch) = ladder.get(deg + vo * 2).filter(|_| c.notes.len() < MAX_GEN_NOTES) {
                c.notes.push(Note { pitch, start: t, len: step.min(clip_end(c) - t) * 0.95, vel: 92, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
                n += 1;
            }
        }
        t += step;
        k += 1;
    }
    let of = if notes == 7 { String::new() } else { format!(", of the {key} scale: the Set's has {notes} notes, and these chords need seven") };
    format!("Generated {n} chord notes{of}")
}

const STRUM_P: &[Param] = &[p("Spread", 5, 250, 40, Fmt::Num), p("Direction", 0, 1, 0, Fmt::Choice(&["Up", "Down"]))];
const SPAN_P: &[Param] = &[p("Mode", 0, 2, 0, Fmt::Choice(&["Legato", "Fixed", "Scale"])), p("Fixed", 0, 4, 1, Fmt::Step), p("Scale", 10, 400, 50, Fmt::Pct)];
const ORN_P: &[Param] = &[p("Gap", 10, 250, 60, Fmt::Num), p("Grace", 0, 2, 0, Fmt::Choice(&["Same", "Above", "Below"])), p("Velocity", 10, 100, 60, Fmt::Pct)];
const REC_P: &[Param] = &[p("Move", 0, 2, 0, Fmt::Choice(&["Pitch", "Length", "Velocity"])), p("Rotate / Seed", -16, 16, 1, Fmt::Num), p("Order", 0, 1, 0, Fmt::Choice(&["Rotate", "Shuffle"]))];
const VEL_P: &[Param] = &[p("Start", 1, 127, 40, Fmt::Num), p("End", 1, 127, 120, Fmt::Num), p("Curve", -100, 100, 0, Fmt::Pct)];
const WARP_P: &[Param] = &[p("Amount", -100, 100, 50, Fmt::Pct)];
const CONN_P: &[Param] = &[p("Rate", 0, 4, 1, Fmt::Step), p("Velocity", 10, 100, 70, Fmt::Pct)];
const SHAPE_P: &[Param] = &[p("Shape", 0, 5, 2, Fmt::Choice(&["Rise", "Fall", "Arch", "Valley", "Wave", "Zigzag"])), p("Step", 0, 4, 1, Fmt::Step), p("Lowest", 0, 120, 60, Fmt::Num), p("Range", 2, 24, 8, Fmt::Num), p("Gate", 10, 100, 80, Fmt::Pct)];
const RHY_P: &[Param] = &[p("Step", 0, 4, 1, Fmt::Step), p("Density", 0, 100, 50, Fmt::Pct), p("Pitch", 0, 127, 36, Fmt::Num), p("Seed", 0, 99, 1, Fmt::Num)];
const EUC_P: &[Param] = &[p("Steps", 1, 32, 16, Fmt::Num), p("Hits", 0, 32, 5, Fmt::Num), p("Rotate", -16, 16, 0, Fmt::Num), p("Step", 0, 4, 1, Fmt::Step), p("Pitch", 0, 127, 38, Fmt::Num)];
const SEED_P: &[Param] = &[p("Step", 0, 4, 1, Fmt::Step), p("Density", 0, 100, 60, Fmt::Pct), p("Lowest", 0, 120, 60, Fmt::Num), p("Range", 1, 24, 8, Fmt::Num), p("Seed", 0, 99, 1, Fmt::Num)];
// (Stacks' steps are four times the grid steps: its own labels, so they read what it writes)
const STK_P: &[Param] = &[p("Chord Every", 0, 4, 3, Fmt::Choice(&["1/8", "1/4", "1/2", "1 Bar", "2 Bars"])), p("Voices", 2, 6, 3, Fmt::Num), p("Lowest", 24, 96, 55, Fmt::Num), p("Pattern", 0, 2, 0, Fmt::Choice(&["I-IV-V-I", "I-vi-IV-V", "I-V-vi-IV"]))];

/// The Transform tools after Arpeggiate (which the panel draws itself, as tool 0).
pub const TRANSFORMS: &[Tool] = &[
    Tool { name: "Strum", help: "Spreads each chord's notes out in time, low to high or high to low, like a strummed guitar. (Spread is in thousandths of a beat.)", params: STRUM_P, run: strum },
    Tool { name: "Span", help: "Sets note lengths: Legato (each note lasts until the next one), a fixed step length, or a percentage of their own length.", params: SPAN_P, run: span },
    Tool { name: "Ornament", help: "Adds a short grace note before each note: the same pitch (a flam) or a whole step above or below. (Gap is in thousandths of a beat.)", params: ORN_P, run: ornament },
    Tool { name: "Recombine", help: "Moves the notes' pitches, lengths or velocities along to other notes, rotating them by a number of places or shuffling them (the number is then the shuffle's seed).", params: REC_P, run: recombine },
    Tool { name: "Velocity Shaper", help: "Draws the notes' velocities as a line from Start to End, bent by Curve.", params: VEL_P, run: velocity_shaper },
    Tool { name: "Connect", help: "Fills the gaps between notes with passing notes that walk through the Set's scale from each note toward the next, one every Rate.", params: CONN_P, run: connect },
    Tool { name: "Time Warp", help: "Speeds the notes up toward the end (positive) or slows them down (negative); the first and last stay where they are.", params: WARP_P, run: time_warp },
    Tool { name: "Chop", help: "Cuts each note into equal parts, each part Gate of its share long; Accent makes every other part softer.", params: CHOP_P, run: chop },
    Tool { name: "Quantize", help: "Moves the notes' starts (and, if chosen, their ends) toward the nearest line of the grid, by Amount.", params: QUANT_P, run: quantize },
    Tool { name: "Glue", help: "Joins notes of the same pitch that touch (or come within Gap, in thousandths of a beat) into one longer note.", params: GLUE_P, run: glue },
];
const CHOP_P: &[Param] = &[p("Parts", 2, 16, 4, Fmt::Num), p("Gate", 10, 100, 80, Fmt::Pct), p("Accent", 0, 90, 0, Fmt::Pct)];
const QUANT_P: &[Param] = &[p("Grid", 0, 4, 1, Fmt::Step), p("Amount", 0, 100, 100, Fmt::Pct), p("Move", 0, 1, 0, Fmt::Choice(&["Starts", "Starts & Ends"]))];
const GLUE_P: &[Param] = &[p("Gap", 0, 500, 0, Fmt::Num)];

pub const GENERATORS: &[Tool] = &[
    Tool { name: "Rhythm", help: "Writes one pitch on a step grid: every beat, plus a share of the steps between (Density), chosen by Seed.", params: RHY_P, run: rhythm },
    Tool { name: "Euclidean", help: "Spreads a number of hits as evenly as possible over a number of steps, the way many traditional rhythms are built.", params: EUC_P, run: euclidean },
    Tool { name: "Seed", help: "Writes random notes from the Set's scale within a range, on a step grid; Seed picks another variation.", params: SEED_P, run: seed },
    Tool { name: "Shape", help: "Writes a melody that follows a line - rising, falling, an arch, a valley, a wave or a zigzag - across the clip, its notes taken from the Set's scale.", params: SHAPE_P, run: shape },
    Tool { name: "Stacks", help: "Writes chords built from the Set's scale, following a chord pattern.", params: STK_P, run: stacks },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Seed's notes of one pitch never lie on each other (#1798), and Stacks' chords are the ones its
    /// pattern names in every scale: on twelve or five notes they were clusters (#1799).
    #[test]
    fn generated_notes_fit_together() {
        let tool = |name: &str| GENERATORS.iter().find(|t| t.name == name).unwrap();
        let bar = 4.0;
        for range in [1, 2, 5] {
            let mut c = clip(&[]);
            c.length = 16.0;
            (tool("Seed").run)(&mut c, &[], &[1, 100, 60, range, 7], &Ctx { in_scale: &major, root: 0, bar });
            assert!(c.notes.len() > 40, "{}", c.notes.len());
            for (k, n) in c.notes.iter().enumerate() {
                assert!(n.len > 0.02 && !c.notes[k + 1..].iter().any(|m| m.pitch == n.pitch && m.start < n.start + n.len - 1e-9), "range {range}: {n:?}");
            }
            assert!(range == 1 || c.notes.iter().any(|n| n.len > 0.3), "the others keep their two steps");
        }
        let chords = |in_scale: &dyn Fn(u8) -> bool, root: u8| {
            let mut c = clip(&[]);
            c.length = 16.0;
            let said = (tool("Stacks").run)(&mut c, &[], &[3, 3, 60, 0], &Ctx { in_scale, root, bar });
            let at = |b: f64| c.notes.iter().filter(|n| n.start == b).map(|n| n.pitch).collect::<Vec<_>>();
            ([at(0.0), at(4.0), at(8.0)], said)
        };
        let (plain, said) = chords(&major, 0);
        assert_eq!(plain, [[60, 64, 67], [65, 69, 72], [67, 71, 74]]);
        assert!(!said.contains("seven"), "{said}");
        let penta = |p: u8| [0, 2, 4, 7, 9].contains(&(p % 12));
        for scale in [&(|_: u8| true) as &dyn Fn(u8) -> bool, &penta] {
            let (got, said) = chords(scale, 0);
            assert_eq!(got, plain);
            assert!(said.contains("major") && said.contains("seven"), "{said}");
        }
        // (A minor pentatonic: A minor, D minor, E minor)
        let (got, said) = chords(&|p| [9, 0, 2, 4, 7].contains(&(p % 12)), 9);
        assert_eq!(got, [[69, 72, 76], [74, 77, 81], [76, 79, 83]]);
        assert!(said.contains("minor"), "{said}");
    }

    fn clip(notes: &[(u8, f64, f64)]) -> Clip {
        let mut c = Clip::midi("t", [0, 0, 0], 4.0);
        for &(pitch, start, len) in notes {
            c.notes.push(Note { pitch, start, len, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        c
    }

    fn major(p: u8) -> bool {
        [0, 2, 4, 5, 7, 9, 11].contains(&(p % 12))
    }

    fn ctx() -> Ctx<'static> {
        Ctx { in_scale: &major, root: 0, bar: 4.0 }
    }

    fn run(t: &Tool, c: &mut Clip, vals: Option<Vec<i32>>) {
        let v = vals.unwrap_or_else(|| t.params.iter().map(|p| p.default).collect());
        let tgt: Vec<usize> = (0..c.notes.len()).collect();
        (t.run)(c, &tgt, &v, &ctx());
    }

    fn tool(name: &str) -> &'static Tool {
        TRANSFORMS.iter().chain(GENERATORS.iter()).find(|t| t.name == name).unwrap()
    }

    /// Stacks in C major with Lowest G3 (55): I-IV-V-I is C, F, G and C triads, built up from the
    /// first C above Lowest - its ladder started at Lowest, and gave V-I-ii-V (#848).
    #[test]
    fn stacks_builds_its_chords_on_the_key() {
        let mut c = clip(&[]);
        c.length = 16.0;
        (tool("Stacks").run)(&mut c, &[], &[3, 3, 55, 0], &ctx());
        let mut chords: Vec<Vec<u8>> = vec![];
        for bar in 0..4 {
            let mut ch: Vec<u8> = c.notes.iter().filter(|n| (n.start - bar as f64 * 4.0).abs() < 1e-9).map(|n| n.pitch).collect();
            ch.sort_unstable();
            chords.push(ch);
        }
        assert_eq!(chords, vec![vec![60, 64, 67], vec![65, 69, 72], vec![67, 71, 74], vec![60, 64, 67]]);
    }

    /// In a clip that doesn't loop the tools go by its End marker, past the loop's length or before
    /// it: Span's Legato squashed the notes beyond the loop to nothing, and the generators left the
    /// rest of what plays empty (#1540).
    #[test]
    fn the_tools_go_to_where_the_clip_ends() {
        for (looping, end, plays) in [(false, 8.0, 8.0), (true, 8.0, 4.0), (false, 0.0, 4.0), (false, 3.0, 3.0)] {
            let new = |notes: &[(u8, f64, f64)]| {
                let mut c = clip(notes);
                (c.length, c.looping, c.end_marker) = (4.0, looping, end);
                c
            };
            if plays == 8.0 {
                let mut c = new(&[(60, 0.0, 1.0), (60, 2.0, 1.0), (60, 5.0, 1.0), (60, 7.0, 1.0)]);
                (tool("Span").run)(&mut c, &[0, 1, 2, 3], &[0, 0, 100], &ctx());
                assert_eq!(c.notes.iter().map(|n| n.len).collect::<Vec<_>>(), [2.0, 3.0, 2.0, 1.0]);
            }
            for t in GENERATORS.iter() {
                let mut c = new(&[]);
                let v: Vec<i32> = t.params.iter().map(|p| p.default).collect();
                (t.run)(&mut c, &[], &v, &ctx());
                let last = c.notes.iter().map(|n| n.start).fold(0.0, f64::max);
                let over = c.notes.iter().map(|n| n.start + n.len).fold(0.0, f64::max);
                assert!(!c.notes.is_empty() && last < plays && over <= plays + 0.031, "{}, to {plays}: the last at {last}, until {over}", t.name);
                assert!(plays < 8.0 || last >= 4.0, "{}: nothing past the loop's length: {last}", t.name);
            }
        }
    }

    /// The tools' words say what they did: Stacks' chord step as written (#254), Euclidean's hits
    /// as used (#255), Chop's notes as cut (#256).
    #[test]
    fn the_tools_say_what_they_did() {
        let stacks = tool("Stacks");
        assert_eq!(fmt_value(&stacks.params[0], stacks.params[0].default), "1 Bar", "a chord a bar, as written");
        let mut c = clip(&[]);
        c.length = 4.0;
        let msg = (tool("Euclidean").run)(&mut c, &[], &[8, 20, 0, 1, 36], &ctx());
        assert!(msg.contains("8-in-8"), "{msg}");
        let mut c = clip(&[(60, 0.0, 1.0), (62, 1.0, 0.01)]);
        let msg = (tool("Chop").run)(&mut c, &[0, 1], &[4, 100, 0], &ctx());
        assert!(msg.starts_with("Chopped 1 notes"), "{msg}");
    }

    /// Chop and Ornament stop at MAX_GEN_NOTES, as the generators do: 20,000 four-beat notes
    /// chopped into 16 parts end with at most that many, and an Ornament on a full clip adds
    /// nothing (#1040: 320,000 notes).
    #[test]
    fn chop_and_ornament_stop_at_the_limit() {
        let mut c = clip(&[]);
        c.length = 1e6;
        for k in 0..20_000 {
            c.notes.push(Note { pitch: 60, start: k as f64 * 4.0, len: 4.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        run(tool("Chop"), &mut c, Some(vec![16, 80, 0]));
        assert!(c.notes.len() <= MAX_GEN_NOTES, "chopped to {} notes", c.notes.len());
        let before = c.notes.len();
        let mut full = clip(&[]);
        full.length = 1e6;
        for k in 0..MAX_GEN_NOTES {
            full.notes.push(Note { pitch: 60, start: 1.0 + k as f64, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        }
        run(tool("Ornament"), &mut full, None);
        assert_eq!(full.notes.len(), MAX_GEN_NOTES, "no grace note past the limit");
        assert!(before > 20_000, "it did chop up to the limit: {before}");
    }

    /// On a clip a billion beats long, the generators stop at their limits at once, and Connect
    /// across a gap of 900,000 beats does too (#134, #250).
    #[test]
    fn generators_stop_at_their_limits() {
        let t0 = std::time::Instant::now();
        for g in GENERATORS {
            let mut c = clip(&[]);
            c.length = 1e9;
            run(g, &mut c, None);
            assert!(c.notes.len() <= MAX_GEN_NOTES, "{}: {}", g.name, c.notes.len());
        }
        let mut c = clip(&[(60, 0.0, 0.25), (72, 900_000.0, 0.25)]);
        c.length = 1e6;
        run(tool("Connect"), &mut c, None);
        assert!(c.notes.len() <= MAX_GEN_NOTES, "{}", c.notes.len());
        assert!(t0.elapsed().as_secs_f64() < 20.0, "quick: {:?}", t0.elapsed());
    }

    #[test]
    fn chop_quantize_and_glue() {
        // a one-beat note in four parts, each 80 % of its quarter
        let mut c = clip(&[(60, 0.0, 1.0)]);
        run(tool("Chop"), &mut c, None);
        let mut starts: Vec<f64> = c.notes.iter().map(|n| n.start).collect();
        starts.sort_by(f64::total_cmp);
        assert_eq!(starts, vec![0.0, 0.25, 0.5, 0.75]);
        assert!(c.notes.iter().all(|n| (n.len - 0.2).abs() < 1e-9));
        // quantize to 1/16 at full strength: 0.27 goes to 0.25, as long as it was; a short note
        // moved past its old end too (#1252)
        let mut c = clip(&[(60, 0.27, 0.5), (62, 0.15, 0.1), (64, 0.65, 0.05)]);
        run(tool("Quantize"), &mut c, None);
        let at: Vec<(f64, f64)> = c.notes.iter().map(|n| (n.start, n.len)).collect();
        assert!(at.iter().zip([(0.25, 0.5), (0.25, 0.1), (0.75, 0.05)]).all(|(a, b)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9), "{at:?}");
        // starts and ends: both on the grid
        let mut c = clip(&[(60, 0.27, 0.5)]);
        run(tool("Quantize"), &mut c, Some(vec![1, 100, 1]));
        assert!((c.notes[0].start - 0.25).abs() < 1e-9 && (c.notes[0].len - 0.5).abs() < 1e-9);
        // half strength goes half way
        let mut c = clip(&[(60, 0.27, 0.5)]);
        run(tool("Quantize"), &mut c, Some(vec![1, 50, 0]));
        assert!((c.notes[0].start - 0.26).abs() < 1e-9);
        // glue: two touching C notes become one; the E stays apart
        let mut c = clip(&[(60, 0.0, 0.5), (60, 0.5, 0.5), (64, 0.5, 0.5)]);
        run(tool("Glue"), &mut c, None);
        assert_eq!(c.notes.len(), 2);
        assert!(c.notes.iter().any(|n| n.pitch == 60 && (n.len - 1.0).abs() < 1e-9));
    }

    #[test]
    fn strum_spreads_a_chord_upward() {
        let mut c = clip(&[(64, 0.0, 1.0), (60, 0.0, 1.0), (67, 0.0, 1.0)]);
        run(tool("Strum"), &mut c, Some(vec![100, 0]));
        let at = |p: u8| c.notes.iter().find(|n| n.pitch == p).unwrap().start;
        assert!(at(60) < at(64) && at(64) < at(67));
        assert!((at(67) - 0.2).abs() < 1e-9);
    }

    #[test]
    fn span_legato_reaches_the_next_note() {
        let mut c = clip(&[(60, 0.0, 0.1), (62, 1.0, 0.1)]);
        run(tool("Span"), &mut c, Some(vec![0, 1, 50]));
        assert!((c.notes[0].len - 1.0).abs() < 1e-9 && (c.notes[1].len - 3.0).abs() < 1e-9);
    }

    #[test]
    fn ornament_adds_grace_notes_and_recombine_rotates() {
        let mut c = clip(&[(60, 1.0, 0.5), (62, 2.0, 0.5), (64, 3.0, 0.5)]);
        run(tool("Ornament"), &mut c, None);
        assert_eq!(c.notes.len(), 6);
        let mut c = clip(&[(60, 0.0, 0.5), (62, 1.0, 0.5), (64, 2.0, 0.5)]);
        run(tool("Recombine"), &mut c, Some(vec![0, 1, 0]));
        assert_eq!(c.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), vec![62, 64, 60]);
    }

    /// Glue, Ornament and Connect leave switched-off notes alone: no sounding note is joined onto
    /// one, and none is added beside one (#1113).
    #[test]
    fn switched_off_notes_stay_out_of_the_note_tools() {
        let mut c = clip(&[(60, 0.5, 0.5), (60, 1.0, 0.5), (67, 3.0, 0.5)]);
        c.notes[0].off = true;
        let mut g = c.clone();
        run(tool("Glue"), &mut g, None);
        assert_eq!(g.notes.iter().filter(|n| !n.off).count(), 2, "{:?}", g.notes);
        let mut o = c.clone();
        run(tool("Ornament"), &mut o, None);
        assert_eq!(o.notes.len(), 5, "a grace note for each of the two that sound");
        c.notes[2].off = true;
        run(tool("Connect"), &mut c, None);
        assert_eq!(c.notes.len(), 3, "nothing to walk to");
    }

    #[test]
    fn velocity_and_time_shapes() {
        let mut c = clip(&[(60, 0.0, 0.2), (60, 1.0, 0.2), (60, 2.0, 0.2)]);
        run(tool("Velocity Shaper"), &mut c, Some(vec![20, 120, 0]));
        assert_eq!((c.notes[0].vel, c.notes[1].vel, c.notes[2].vel), (20, 70, 120));
        run(tool("Time Warp"), &mut c, Some(vec![100]));
        assert!((c.notes[0].start).abs() < 1e-9 && (c.notes[2].start - 2.0).abs() < 1e-9);
        assert!(c.notes[1].start > 1.0, "speeding up pushes the middle note later");
    }

    #[test]
    fn connect_walks_the_scale_between_notes() {
        let mut c = clip(&[(60, 0.0, 0.25), (67, 2.0, 0.5)]);
        run(tool("Connect"), &mut c, Some(vec![1, 70]));
        let mut added: Vec<&Note> = c.notes.iter().filter(|n| n.start > 0.1 && n.start < 2.0).collect();
        added.sort_by(|a, b| a.start.total_cmp(&b.start));
        assert!(!added.is_empty());
        assert!(added.iter().all(|n| major(n.pitch)), "passing notes stay in the scale");
        assert!(added.windows(2).all(|w| w[1].pitch >= w[0].pitch), "they walk up toward the target");
        assert!(added.iter().all(|n| n.pitch <= 67));
        // an arch rises then falls
        let mut s = clip(&[]);
        run(tool("Shape"), &mut s, None);
        let first = s.notes.first().unwrap().pitch;
        let mid = s.notes[s.notes.len() / 2].pitch;
        let last = s.notes.last().unwrap().pitch;
        assert!(mid > first && mid > last);
    }

    #[test]
    fn euclid_spreads_hits_evenly() {
        let pat = euclid(4, 16, 0);
        assert_eq!(pat.iter().filter(|x| **x).count(), 4);
        assert!(pat[0] && pat[4] && pat[8] && pat[12]);
        assert_eq!(euclid(5, 8, 0).iter().filter(|x| **x).count(), 5);
        assert_eq!(euclid(3, 8, 1).iter().filter(|x| **x).count(), 3);
    }

    #[test]
    fn generators_write_notes_in_the_scale() {
        for name in ["Rhythm", "Euclidean", "Seed", "Stacks", "Shape"] {
            let mut c = clip(&[]);
            run(tool(name), &mut c, None);
            assert!(!c.notes.is_empty(), "{name} wrote nothing");
            assert!(c.notes.iter().all(|n| n.start >= 0.0 && n.start < 4.0), "{name} wrote outside the clip");
        }
        let mut c = clip(&[]);
        run(tool("Seed"), &mut c, None);
        assert!(c.notes.iter().all(|n| major(n.pitch)));
        let mut c = clip(&[]);
        run(tool("Stacks"), &mut c, None);
        assert!(c.notes.iter().all(|n| major(n.pitch)));
        // the same seed gives the same notes
        let (mut a, mut b) = (clip(&[]), clip(&[]));
        run(tool("Seed"), &mut a, None);
        run(tool("Seed"), &mut b, None);
        assert_eq!(a.notes, b.notes);
    }
}
