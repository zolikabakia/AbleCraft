//! Sampled instruments in the SFZ format (plain text, the form many free multi-sampled
//! instruments come in - pianos, strings, guitars). An instrument becomes one Multi Sampler:
//! a zone per sample, playing only its own keys and velocities from its own root key, at its
//! own level, pan and tuning (before round 169 it became a rack of one Sampler per sample).
//! AbleCraft's own reader of the published format.

use crate::model::{AudioData, AudioRef, Device, Song, Zone};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// One sample of an instrument and where it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub sample: String,
    pub lokey: u8,
    pub hikey: u8,
    /// (None: the sample's own, `pitch_keycenter=sample` - #1241)
    pub key_center: Option<u8>,
    /// `pitch_keytrack`: how far each key moves the pitch, in cents (0: the same on every key)
    pub key_track: f32,
    pub lovel: u8,
    pub hivel: u8,
    /// level in dB
    pub volume: f32,
    /// -100 (left) .. 100 (right)
    pub pan: f32,
    /// fine tuning in cents
    pub tune: f32,
    /// semitones
    pub transpose: f32,
    /// the envelope, where given: times in seconds, the sustain in percent (#1101)
    pub attack: Option<f32>,
    pub decay: Option<f32>,
    pub sustain: Option<f32>,
    pub release: Option<f32>,
    pub looped: bool,
    /// `loop_mode` is given: without it a sample with a loop of its own plays that (#1102)
    pub loop_given: bool,
    /// the keyswitches that pick it (`sw_last`, or `sw_lolast`..`sw_hilast`)
    switch: Option<(i32, i32)>,
    /// it doesn't play with every controller at rest and no keyswitch pressed (#1088)
    asleep: bool,
    /// `loop_mode=one_shot`: a note-off doesn't end it, it plays to the end (#715)
    pub one_shot: bool,
    /// where the sample starts and ends, and its loop (frames; `end` and `loop_end` inclusive)
    pub offset: usize,
    pub end: Option<usize>,
    pub loop_start: Option<usize>,
    pub loop_end: Option<usize>,
}

/// Most zones an instrument becomes (larger instruments keep their first this many samples).
pub const MAX_REGIONS: usize = 4096;

/// A note number from a number or a name ("c4" is middle C, 60; "c#4", "db4").
pub fn note_value(v: &str) -> Option<u8> {
    let v = v.trim();
    if let Ok(n) = v.parse::<i32>() {
        return (0..=127).contains(&n).then_some(n as u8);
    }
    let lower = v.to_lowercase();
    let mut ch = lower.chars();
    let base = match ch.next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rest: String = ch.collect();
    let (acc, oct) = if let Some(r) = rest.strip_prefix('#') {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b').filter(|r| !r.is_empty()) {
        (-1, r)
    } else {
        (0, rest.as_str())
    };
    // (octaves -1..9 only: a huge one would overflow the sum)
    let oct: i32 = oct.parse().ok().filter(|o| (-1..=9).contains(o))?;
    let n = (oct + 1) * 12 + base + acc;
    (0..=127).contains(&n).then_some(n as u8)
}

/// The `name=value` pairs in a stretch of text (a value may hold spaces, as sample paths do:
/// it runs to the next name).
fn opcodes(s: &str) -> Vec<(String, String)> {
    let b = s.as_bytes();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    // where each name starts, and its '='
    let mut marks: Vec<(usize, usize)> = vec![];
    for (i, &c) in b.iter().enumerate() {
        if c != b'=' {
            continue;
        }
        let mut k = i;
        while k > 0 && ident(b[k - 1]) {
            k -= 1;
        }
        if k < i && (k == 0 || b[k - 1].is_ascii_whitespace()) {
            marks.push((k, i));
        }
    }
    marks
        .iter()
        .enumerate()
        .map(|(n, &(k, eq))| {
            let end = marks.get(n + 1).map(|m| m.0).unwrap_or(s.len());
            (s[k..eq].to_string(), s[eq + 1..end].trim().to_string())
        })
        .collect()
}

/// A frame place an opcode gives, at most `MAX_ZONE_FRAME` (#770).
fn frame(v: f32) -> usize {
    (v as f64).min(crate::model::MAX_ZONE_FRAME as f64) as usize
}

/// One line of an instrument's text with its comments left out, `in_block` saying whether a
/// `/* ... */` block is open (before the line, and after it): comments in the order they come -
/// a `//` ends the line unless a block comment is open, and a `/*` inside a `//` comment opens
/// nothing; any number of blocks a line. `parse` and the include walk read lines the same way
/// (#1038: an #include inside a block comment was still read).
fn strip_comments(line: &str, in_block: &mut bool) -> String {
    let mut l = String::new();
    // (one pass, byte by byte: each `//` looked for through the whole rest of the line, one of very many
    // block comments took time by the square of its length - #1887)
    let b = line.as_bytes();
    let (mut from, mut at) = (0, 0);
    while at < b.len() {
        #[cfg(test)]
        LOOKED.with(|l| l.set(l.get() + 1));
        match (*in_block, b[at], b.get(at + 1)) {
            (true, b'*', Some(b'/')) => {
                *in_block = false;
                l.push(' ');
                at += 2;
                from = at;
            }
            (false, b'/', Some(b'*')) => {
                l.push_str(&line[from..at]);
                *in_block = true;
                at += 2;
            }
            (false, b'/', Some(b'/')) => {
                l.push_str(&line[from..at]);
                return l;
            }
            _ => at += 1,
        }
    }
    if !*in_block {
        l.push_str(&line[from..]);
    }
    l
}

/// The `#define`s met so far in an instrument's text, longest name first (so $NOTE2 isn't taken
/// for $NOTE): each holds from its own line on, until the name is defined again (#1087). One
/// reading for `parse` and the include walk (#1196).
#[derive(Default)]
struct Defines(Vec<(String, String)>);

/// Where the next `#define` or `#include` of `line` (its comments out) is, and which: each a word of its own,
/// wherever it stands - only one at the start was seen, and two defines on a line gave one (#1779).
fn directive(line: &str) -> Option<(usize, &'static str)> {
    let word = |at: usize, tag: &str| {
        let after = line[at + tag.len()..].chars().next();
        line[..at].chars().next_back().is_none_or(|c| c.is_whitespace() || c == '>') && after.is_none_or(|c| c.is_whitespace() || c == '"')
    };
    // (looked at up to the one found and no further: the rest of the line read for each of them, a line of
    // very many took time by the square of its length)
    line.bytes().enumerate().find_map(|(at, c)| {
        #[cfg(test)]
        LOOKED.with(|l| l.set(l.get() + 1));
        if c != b'#' {
            return None;
        }
        ["#define", "#include"].into_iter().find(|tag| line[at..].starts_with(tag) && word(at, tag)).map(|tag| (at, tag))
    })
}

// How many bytes `directive` and `strip_comments` have read on this thread.
#[cfg(test)]
thread_local!(static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

/// The next word of `text` and what comes after it.
fn next_word(text: &str) -> Option<(&str, &str)> {
    let t = text.trim_start();
    let end = t.find(char::is_whitespace).unwrap_or(t.len());
    (end > 0).then(|| t.split_at(end))
}

impl Defines {
    /// Takes in the `#define` whose name and value `rest` begins with; gives what comes after them.
    fn take<'a>(&mut self, rest: &'a str) -> &'a str {
        let Some((k, after)) = next_word(rest) else { return "" };
        let Some((v, after)) = next_word(after) else { return "" };
        {
            // (a value naming others takes theirs as they are now; up to 4 KB: a define is a name
            // or a number, not a book)
            if let Some(v) = self.put_in(v, 4096) {
                if let Some(d) = self.0.iter_mut().find(|(n, _)| n == k) {
                    d.1 = v;
                } else if self.0.len() < 256 {
                    // (at most 256: a file can't make the replacing run near forever)
                    self.0.push((k.to_string(), v));
                    self.0.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
                }
            }
        }
        after
    }

    /// `text` with every defined name put in; None when that makes it longer than `limit`.
    fn put_in(&self, text: &str, limit: usize) -> Option<String> {
        let mut out = text.to_string();
        for (k, v) in &self.0 {
            // (the new length worked out first: one define used millions of times would make
            // `replace` ask for terabytes before any check after it)
            let uses = out.matches(k.as_str()).count();
            if uses > 0 {
                let grows = uses.saturating_mul(v.len().saturating_sub(k.len()));
                if out.len().saturating_add(grows) > limit {
                    return None;
                }
                out = out.replace(k.as_str(), v);
            }
        }
        (out.len() <= limit).then_some(out)
    }
}

/// Where a MIDI controller stands before anyone moves it: volume, pan and expression at their
/// usual places, the rest at 0 (the pedal up).
fn resting_cc(n: u8) -> f32 {
    match n {
        7 => 100.0,
        10 => 64.0,
        11 => 127.0,
        _ => 0.0,
    }
}

/// Reads an instrument's text: its regions, every level's settings folded in (global, master,
/// group, then the region's own), with `#define`d names put in and comments left out.
pub fn parse(text: &str) -> Vec<Region> {
    // comments and #defines
    let mut defines = Defines::default();
    let mut clean = String::with_capacity(text.len());
    // (defines can make the text grow: past a few times the file's own size - and a few MB -
    // the file is refused rather than filling the memory)
    let limit = text.len().saturating_mul(4).saturating_add(4 << 20);
    let mut in_block = false;
    for line in text.lines() {
        let l = strip_comments(line, &mut in_block);
        let mut rest = l.as_str();
        loop {
            let next = directive(rest);
            let text = &rest[..next.map_or(rest.len(), |d| d.0)];
            // (any other line that begins with a # says nothing of the sound)
            if !text.trim_start().starts_with('#') {
                let Some(text) = defines.put_in(text, limit.saturating_sub(clean.len())) else { return vec![] };
                clean.push_str(&text);
            }
            let Some((at, tag)) = next else { break };
            let after = &rest[at + tag.len()..];
            rest = if tag == "#define" { defines.take(after) } else { include_name(after).1 };
        }
        clean.push('\n');
    }
    type Ops = HashMap<String, String>;
    let (mut global, mut master, mut group, mut control): (Ops, Ops, Ops, Ops) = Default::default();
    let mut regions = vec![];
    let mut header = String::new();
    let mut cur: Ops = HashMap::new();
    let skipped = std::cell::Cell::new(0usize);
    // (the keyswitch in force at the start: `sw_default`, else the first one named)
    let (sw_default, sw_first) = (std::cell::Cell::new(None), std::cell::Cell::new(None));
    let finish = |header: &str, cur: &Ops, global: &Ops, master: &Ops, group: &Ops, control: &Ops, regions: &mut Vec<Region>| {
        // (at most `MAX_REGIONS`: a huge file stops there)
        if header != "region" || regions.len() >= MAX_REGIONS {
            return;
        }
        // (each setting looked up level by level - the region's own first - not copied: a big
        // <global> copied into every one of many regions froze the window)
        let get = |k: &str| cur.get(k).or_else(|| group.get(k)).or_else(|| master.get(k)).or_else(|| global.get(k));
        let Some(sample) = get("sample").filter(|s| !s.is_empty()) else { return };
        // (a Multi Sampler zone plays on every note it covers: a release-trigger region, a
        // later round-robin or a random layer past the first would all sound at once with the
        // first - so only the region a plain key press plays is kept - #503)
        let release_trigger = get("trigger").is_some_and(|t| matches!(t.trim(), "release" | "release_key"));
        // (a legato transition: only a key played while another is held brings it, and it sounded on
        // every key with the attack - #1236)
        let legato = get("trigger").is_some_and(|t| t.trim() == "legato");
        let later_round = get("seq_position").and_then(|v| v.trim().parse::<f32>().ok()).is_some_and(|p| p > 1.0);
        let later_layer = get("lorand").and_then(|v| v.trim().parse::<f32>().ok()).is_some_and(|r| r > 1e-6);
        // a region for a controller only - key -1 (lokey/hikey -1 too) or started by a
        // controller (on_locc/on_hicc, or as `start_...` or `..hdcc..` - #1355) - isn't played by
        // notes at all (#605)
        // `key` sets lokey, hikey and pitch_keycenter at its own level: nearer the region it wins
        // over theirs from further out (#1089)
        let either = |a: &str, b: &str| [cur, group, master, global].into_iter().find_map(|m| m.get(a).or_else(|| m.get(b)));
        let keyed = |k: &str| either(k, "key");
        // (the whole instrument moved along the keys: every key it names is that far off - #1240)
        let offset = |k: &str| control.get(k).and_then(|v| v.trim().parse::<i32>().ok()).filter(|v| (-127..=127).contains(v)).unwrap_or(0);
        let shift = offset("note_offset") + 12 * offset("octave_offset");
        let key = |v: &String| note_value(v).map(|n| n as i32 + shift);
        let no_key = ["lokey", "hikey"].iter().any(|k| keyed(k).is_some_and(|v| v.trim() == "-1"));
        let cc_trigger = [cur, group, master, global].iter().any(|m| m.keys().filter_map(|k| k.strip_prefix("on_").or_else(|| k.strip_prefix("start_"))).any(|k| ["locc", "hicc", "lohdcc", "hihdcc"].iter().any(|p| k.starts_with(p))));
        // (`end=-1`: there to choke others, it doesn't sound itself - #1097)
        let no_sound = get("end").is_some_and(|v| v.trim() == "-1");
        // (its keys, moved off either end of the keyboard with the offset: nothing plays it)
        let (lokey, hikey) = (keyed("lokey").and_then(key).unwrap_or(0), keyed("hikey").and_then(key).unwrap_or(127));
        let (lokey, hikey) = (lokey.min(hikey), hikey.max(lokey));
        let off_keys = hikey < 0 || lokey > 127;
        if release_trigger || legato || later_round || later_layer || no_key || cc_trigger || no_sound || off_keys {
            skipped.set(skipped.get() + 1);
            return;
        }
        if sw_default.get().is_none() {
            sw_default.set(get("sw_default").or_else(|| control.get("sw_default")).and_then(key));
        }
        let sw = |k: &str| get(k).and_then(key);
        let switch = sw("sw_last").map(|n| (n, n)).or_else(|| Some((sw("sw_lolast")?, sw("sw_hilast")?)));
        if sw_first.get().is_none() {
            sw_first.set(switch.map(|s| s.0));
        }
        // (one only heard while a keyswitch or a pedal is down, or a controller is up)
        let mut asleep = sw("sw_down").is_some();
        for name in [cur, group, master, global].iter().flat_map(|m| m.keys()) {
            for (lo, hi, scale) in [("locc", "hicc", 1.0), ("lohdcc", "hihdcc", 127.0)] {
                let Some(n) = name.strip_prefix(lo).or_else(|| name.strip_prefix(hi)).and_then(|n| n.parse::<u8>().ok()).filter(|n| *n < 128) else { continue };
                let num = |k: String| get(&k).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite());
                let set = |k: String, by: f32| control.get(&k).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).map(|v| v * by);
                let rest = set(format!("set_cc{n}"), 1.0).or_else(|| set(format!("set_hdcc{n}"), 127.0)).unwrap_or(resting_cc(n));
                if num(format!("{lo}{n}")).is_some_and(|v| rest < v * scale - 1e-3) || num(format!("{hi}{n}")).is_some_and(|v| rest > v * scale + 1e-3) {
                    asleep = true;
                }
            }
        }
        let path = format!("{}{}", control.get("default_path").map(String::as_str).unwrap_or(""), sample).replace('\\', "/");
        // (a finite number only: "nan" parses, and passes through `clamp` into the zone's gain)
        let num = |k: &str| get(k).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite());
        let center = keyed("pitch_keycenter");
        let of_sample = center.is_some_and(|v| v.trim() == "sample");
        let vel = |k: &str, d: u8| num(k).map(|v| v.clamp(1.0, 127.0) as u8).unwrap_or(d);
        // (`loopmode`, `loopstart` and `loopend` are the same settings, as older files write them:
        // the mode wasn't read, and a pad stopped at its sample's end - #1239)
        let mode = either("loop_mode", "loopmode");
        let looped = mode.is_some_and(|m| m.starts_with("loop_continuous") || m.starts_with("loop_sustain"));
        // (on the region, or from its group, master or global, as every setting here)
        let one_shot = mode.is_some_and(|m| m.trim() == "one_shot");
        let point = |a: &str, b: &str| either(a, b).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite());
        regions.push(Region {
            sample: path,
            lokey: lokey.clamp(0, 127) as u8,
            hikey: hikey.clamp(0, 127) as u8,
            key_center: if of_sample { None } else { Some(center.and_then(key).unwrap_or(60).clamp(0, 127) as u8) },
            key_track: num("pitch_keytrack").unwrap_or(100.0).clamp(-1200.0, 1200.0),
            lovel: vel("lovel", 1),
            hivel: vel("hivel", 127),
            // (past the first version's 6 dB, as the newer players take: a quiet layer turned up by 14
            // was 8 dB too low - #1597)
            // (the levels of its group, master and global on top, and the amplitudes, in percent: a room
            // at 25 % drowned the close microphones - #1780)
            volume: (["volume", "group_volume", "master_volume", "global_volume"].iter().filter_map(|k| num(k)).sum::<f32>()
                + ["amplitude", "group_amplitude", "master_amplitude", "global_amplitude"].iter().filter_map(|k| num(k)).map(|a| 20.0 * (a.max(0.0) / 100.0).max(1e-9).log10()).sum::<f32>())
            .clamp(-144.0, 24.0),
            pan: num("pan").unwrap_or(0.0).clamp(-100.0, 100.0),
            // (up to eight octaves, as the newer players take: a sample 150 cents sharp was put
            // right by 100. They know it as `pitch` too - #1532)
            tune: point("tune", "pitch").unwrap_or(0.0).clamp(-9_600.0, 9_600.0),
            transpose: num("transpose").unwrap_or(0.0).clamp(-127.0, 127.0),
            attack: num("ampeg_attack"),
            decay: num("ampeg_decay"),
            sustain: num("ampeg_sustain"),
            release: num("ampeg_release"),
            loop_given: mode.is_some(),
            switch,
            asleep,
            looped,
            one_shot,
            // (frame places at most MAX_ZONE_FRAME: 1e30 became usize::MAX and overflowed - #770)
            offset: num("offset").filter(|v| *v >= 0.0).map_or(0, frame),
            end: num("end").filter(|v| *v > 0.0).map(frame),
            loop_start: point("loop_start", "loopstart").filter(|v| *v >= 0.0).map(frame),
            loop_end: point("loop_end", "loopend").filter(|v| *v > 0.0).map(frame),
        });
    };
    let mut rest = clean.as_str();
    loop {
        let (body, next) = match rest.find('<') {
            Some(p) => (&rest[..p], Some(p)),
            None => (rest, None),
        };
        // (at most 1,024 settings per header, and no more after `MAX_REGIONS` regions)
        if cur.len() < 1024 {
            // (only what is left of the 1,024: never past them)
            let room = 1024 - cur.len();
            cur.extend(opcodes(body).into_iter().take(room));
        }
        if regions.len() >= MAX_REGIONS {
            break;
        }
        let Some(p) = next else { break };
        let Some(q) = rest[p..].find('>') else { break };
        // a new header: the last one is done
        finish(&header, &cur, &global, &master, &group, &control, &mut regions);
        match header.as_str() {
            "global" => global = std::mem::take(&mut cur),
            "master" => master = std::mem::take(&mut cur),
            "group" => group = std::mem::take(&mut cur),
            "control" => control.extend(std::mem::take(&mut cur)),
            _ => cur.clear(),
        }
        header = rest[p + 1..p + q].trim().to_lowercase();
        // (a new level clears the ones under it)
        match header.as_str() {
            "global" => {
                global.clear();
                master.clear();
                group.clear();
            }
            "master" => {
                master.clear();
                group.clear();
            }
            "group" => group.clear(),
            _ => {}
        }
        rest = &rest[p + q + 1..];
    }
    finish(&header, &cur, &global, &master, &group, &control, &mut regions);
    // a keyswitched or controller-switched instrument plays as it stands when it is opened: its
    // default articulation, its pedal-up layer - every articulation sounded at once (#1088). (One
    // with nothing awake at all keeps everything rather than being silent.)
    let picked = sw_default.get().or(sw_first.get());
    let awake = |r: &Region| !r.asleep && r.switch.is_none_or(|(lo, hi)| picked.is_some_and(|k| (lo..=hi).contains(&k)));
    if regions.iter().any(awake) {
        let all = regions.len();
        regions.retain(awake);
        skipped.set(skipped.get() + all - regions.len());
    }
    if skipped.get() > 0 {
        log::info!("SFZ: {} release-trigger, legato, round-robin, random-layer, keyswitched or controller-only region(s) left out (one zone plays per key)", skipped.get());
    }
    regions
}

/// The most an SFZ file may hold: they are a few KB to a few MB of text.
const SFZ_LIMIT: u64 = 64 << 20;

/// An SFZ file's text, refused past `SFZ_LIMIT` before it is read.
fn read_sfz_text(path: &Path) -> Result<String, String> {
    crate::files::read_old_text_limited(path, SFZ_LIMIT, "too big to be an SFZ file")
}

/// How deep `#include`s may go (one including another...).
const INCLUDE_DEPTH: usize = 8;

/// The most `#include` lines one instrument tries, each a file looked at: past it the rest are
/// skipped unread and said once (#1000).
const INCLUDE_TRIES: usize = 256;

/// The file an `#include` line names (`rest`, what follows `#include`): the text between its
/// first pair of quotes, or - written without quotes - the text up to a `//` comment. A comment
/// after the name was taken as part of it, and the include skipped (#1030).
/// With it, what comes after it on the line.
fn include_name(rest: &str) -> (&str, &str) {
    let r = rest.trim();
    match r.strip_prefix('"') {
        Some(q) => q.split_once('"').map_or((q.trim(), ""), |(name, after)| (name.trim(), after)),
        None => (r.split("//").next().unwrap_or("").trim(), ""),
    }
}

/// What one instrument's includes may still use: `room` bytes (what the size limit leaves),
/// `tries` include lines tried so far, and `cut`, the lines skipped unread once the room was used
/// up or the tries were.
struct Includes {
    room: u64,
    tries: usize,
    cut: usize,
    /// the `#define`s met so far (#1039)
    defines: Defines,
}

/// What a WAV file says of itself for a sampler (its `smpl` chunk): the key it sounds at its own
/// pitch on, with the part of a semitone, and its first loop's first and last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct OwnSettings {
    root: Option<f32>,
    looped: Option<(usize, usize)>,
}

/// Those settings, where the file has them.
fn wav_own(path: &Path) -> OwnSettings {
    wav_smpl(path).unwrap_or_default()
}

fn wav_smpl(path: &Path) -> Option<OwnSettings> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 12];
    f.read_exact(&mut head).ok()?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return None;
    }
    // (a file of nothing but tiny chunks can't keep it busy)
    for _ in 0..1_000 {
        let mut h = [0u8; 8];
        f.read_exact(&mut h).ok()?;
        let len = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as i64;
        if &h[..4] == b"smpl" {
            // (36 bytes, then 24 for each loop: a file with no loop has none of those)
            let mut b = [0u8; 52];
            f.read_exact(&mut b[..36]).ok()?;
            let word = |b: &[u8; 52], k: usize| u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            let root = Some(word(&b, 12)).filter(|n| *n <= 127).map(|n| n as f32 + (word(&b, 16) as f64 / 4_294_967_296.0) as f32);
            let mut looped = None;
            if word(&b, 28) > 0 && f.read_exact(&mut b[36..]).is_ok() {
                looped = Some((word(&b, 44) as usize, word(&b, 48) as usize)).filter(|(start, end)| end > start && *end <= crate::model::MAX_ZONE_FRAME);
            }
            return Some(OwnSettings { root, looped });
        }
        f.seek(SeekFrom::Current(len + (len & 1))).ok()?;
    }
    None
}

/// The one envelope a sampled instrument's zones share in the Multi Sampler: the longest attack
/// and release, and the decay and sustain of the zone that plays middle C (else the first): from
/// each zone (its keys, attack, decay and release in seconds, sustain 0..1). `fall`: how many
/// time constants the format's decay time holds.
pub(crate) fn set_envelope(dev: &mut Device, zones: &[((u8, u8), [f32; 4])], fall: f32, least_release: f32) {
    let Some(mid) = zones.iter().find(|z| (z.0.0..=z.0.1).contains(&60)).or(zones.first()) else { return };
    let most = |k: usize| zones.iter().map(|z| z.1[k]).filter(|v| v.is_finite()).fold(0.0f32, f32::max);
    dev.set("attack", (most(0) * 1000.0).clamp(0.1, 5000.0));
    let [_, decay, sustain, _] = mid.1;
    // (no fall to speak of: the control's own rest, as before)
    if sustain < 0.999 {
        dev.set("decay", (decay * 1000.0 / fall).clamp(1.0, 20_000.0));
        dev.set("sustain", (sustain * 100.0).clamp(0.0, 100.0));
    }
    dev.set("release", (most(3) * 1000.0).clamp(least_release, 10_000.0));
    if zones.iter().any(|z| (z.1[2] - sustain).abs() > 0.05 || (z.1[1] - decay).abs() > 0.1 * decay.max(0.01)) {
        log::info!("{}: its zones have envelopes of their own; the one at middle C is used for all", dev.preset);
    }
}

#[cfg(test)]
thread_local! {
    /// For tests: the included files read on this thread.
    static INCLUDE_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `text` with each `#include "file"` line replaced by that file's text (its own includes too),
/// the file named relative to the instrument's folder `root`: a plain relative path inside it
/// (no `..`, no drive, no link out of it), at most `INCLUDE_DEPTH` deep, and all of it within
/// what the size limit leaves. A file too big for what is left is skipped before it is read;
/// once nothing is left, or `INCLUDE_TRIES` lines have been tried, the rest are counted in
/// `cut`, not read (#1000: many lines naming one big file read it again for every line). An
/// include that can't be used is left out and named in `skipped`, said with the missing samples.
fn with_includes(text: &str, root: &Path, depth: usize, left: &mut Includes, skipped: &mut Vec<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_block = false;
    for line in text.lines() {
        // (read as `parse` reads it: an #include in a block comment is no include - #1038)
        let clean = strip_comments(line, &mut in_block);
        let mut rest = clean.as_str();
        while let Some((at, tag)) = directive(rest) {
            let after = &rest[at + tag.len()..];
            if tag == "#define" {
                // (`parse` takes it too: it stays where it is)
                let next = left.defines.take(after);
                out.push_str(&rest[..rest.len() - next.len()]);
                rest = next;
                continue;
            }
            out.push_str(&rest[..at]);
            let (name, next) = include_name(after);
            rest = next;
            if left.room == 0 || left.tries >= INCLUDE_TRIES {
                left.cut += 1;
                continue;
            }
            left.tries += 1;
            // (written with backslashes on Windows, as sample paths are: read the same everywhere -
            // #1019; the plain-path check below still applies)
            // (its #define'd names put in first, as `parse` puts them in everywhere else - #1039)
            let name = left.defines.put_in(name, 4096).unwrap_or_default().replace('\\', "/");
            let name = name.as_str();
            let rel = Path::new(name);
            let plain = !name.is_empty() && rel.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
            let there = if plain { crate::files::AnyCase::default().find(root, rel) } else { Default::default() };
            let rel = there.strip_prefix(root).unwrap_or(rel);
            let file = if plain && depth < INCLUDE_DEPTH { crate::files::inside_without_links(root, rel).ok() } else { None };
            // (its size first: one that can't fit isn't read)
            let file = file.filter(|f| std::fs::metadata(f).is_ok_and(|m| m.len() <= left.room));
            let read = file.map(|f| {
                #[cfg(test)]
                INCLUDE_READS.with(|n| n.set(n.get() + 1));
                read_sfz_text(&f)
            });
            match read {
                Some(Ok(t)) if (t.len() as u64) <= left.room => {
                    left.room -= t.len() as u64;
                    out.push('\n');
                    out.push_str(&with_includes(&t, root, depth + 1, left, skipped));
                }
                _ => {
                    // (named once, however many lines name it)
                    let why = format!("{name} (an #include that couldn't be read)");
                    if !skipped.contains(&why) {
                        skipped.push(why);
                    }
                }
            }
        }
        out.push_str(rest);
        out.push('\n');
    }
    out
}

/// What loading an instrument has to say.
#[derive(Debug, Default)]
pub struct LoadNotes {
    /// The samples that couldn't be read, as the file names them.
    pub missing: Vec<String>,
    /// Anything else, each a sentence of its own.
    pub notes: Vec<String>,
}

impl LoadNotes {
    /// The notice for the instrument `name`; None when there is nothing to say. (A SoundFont's note
    /// that it holds more presets was worded as a sample that wasn't found - #1442.)
    pub fn said(&self, name: &str) -> Option<String> {
        let missing = self.missing.first().map(|m| format!("{} of its samples weren't found ({m}{})", self.missing.len(), if self.missing.len() > 1 { "..." } else { "" }));
        let all: Vec<String> = missing.into_iter().chain(self.notes.iter().cloned()).collect();
        (!all.is_empty()).then(|| format!("{name}: {}", all.join("; ")))
    }
}

/// Builds the instrument at `path` as one Multi Sampler. Returns it and what there is to say of it.
pub fn load(song: &mut Song, path: &Path) -> Result<(Device, LoadNotes), String> {
    // (a SoundFont goes the same way, through craft-sf2)
    if crate::sf2::is_sf2(path) {
        return crate::sf2::load(song, path).map(|(d, notes)| (d, LoadNotes { missing: vec![], notes }));
    }
    // (read with a size limit, as presets and kits are: a multi-GB file was read whole, twice -
    // #507; text that isn't UTF-8 is read as Latin-1 rather than refused)
    let text = read_sfz_text(path)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    // (the files it `#include`s put in where they are named: many instruments keep their
    // regions there, and they loaded as "no samples in it" - #975)
    let mut skipped = vec![];
    let mut left = Includes { room: SFZ_LIMIT.saturating_sub(text.len() as u64), tries: 0, cut: 0, defines: Defines::default() };
    let text = with_includes(&text, dir, 0, &mut left, &mut skipped);
    if left.cut > 0 {
        skipped.push(format!("{} more #includes (skipped: the size limit was used up, or too many were tried)", left.cut));
    }
    let regions = parse(&text);
    if regions.is_empty() {
        return Err(format!("{}: no samples in it", path.display()));
    }
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Instrument".into());
    let mut dev = song.device("multi_sampler").ok_or("no Multi Sampler device")?;
    dev.preset = name;
    // every sample file read side by side over the processor's cores
    // (each where it is, whatever the case its path is written in; one on another computer isn't
    // looked for)
    let mut any_case = crate::files::AnyCase::default();
    let mut at: HashMap<&str, std::path::PathBuf> = HashMap::new();
    for r in regions.iter().take(MAX_REGIONS) {
        at.entry(&r.sample).or_insert_with(|| {
            let file = dir.join(&r.sample);
            if crate::library::may_open(&file, &[dir]) { any_case.find(dir, Path::new(&r.sample)) } else { file }
        });
    }
    let mut files: Vec<String> = at.values().map(|p| p.to_string_lossy().to_string()).collect();
    files.sort();
    files.dedup();
    // (a network path the SFZ names outside its own folder is never touched: `may_open`)
    let loaded = crate::par::map(&files, |f| if crate::library::may_open(Path::new(f), &[dir]) { crate::model::load_audio(f).ok() } else { None });
    let mut cache: HashMap<String, Option<Arc<AudioData>>> = files.into_iter().zip(loaded).collect();
    let mut missing: Vec<String> = vec![];
    let mut envelopes = vec![];
    let mut own_settings: HashMap<String, OwnSettings> = HashMap::new();
    for r in regions.iter().take(MAX_REGIONS) {
        let file = at[r.sample.as_str()].clone();
        let fs = file.to_string_lossy().to_string();
        let data = cache.entry(fs.clone()).or_insert_with(|| crate::model::load_audio(&fs).ok()).clone();
        // (one not found keeps its zone, with the sample's path and no sound: Locate Missing
        // Samples finds it later - #1237. Not one on another computer, which isn't asked for)
        if data.is_none() {
            if !missing.contains(&r.sample) {
                missing.push(r.sample.clone());
            }
            if !crate::library::may_open(&file, &[dir]) {
                continue;
            }
        }
        // (transposing the sound up is the same as its root key down; past the ends of the keys,
        // the rest goes into the tuning, so the pitch stays right)
        // (Not where the keys don't move the pitch by a semitone each - `pitch_keytrack`: a noise
        // layer went up and down the keyboard - #1241 - there it is all in the tuning)
        let own = if r.looped || !r.loop_given || r.key_center.is_none() { *own_settings.entry(fs.clone()).or_insert_with(|| wav_own(&file)) } else { OwnSettings::default() };
        let center = r.key_center.map(f32::from).or(own.root).unwrap_or(60.0);
        let (want, more) = if r.key_track == 100.0 { (center - r.transpose, 0.0) } else { (center, r.transpose * 100.0) };
        let root = want.round().clamp(0.0, 127.0);
        let tune = r.tune + (root - want) * r.key_track + more;
        let root = root as u8;
        // the part played and its loop (frames): from offset to end - the loop's end when it loops
        let start = r.offset;
        // (a sample with a loop of its own plays it, unless the instrument says otherwise; and
        // the points the instrument leaves out are the sample's - #1102)
        let own = own.looped.filter(|_| r.looped || !r.loop_given);
        let looped = r.looped || (!r.loop_given && own.is_some());
        let (ls, le) = if looped { (r.loop_start.or(own.map(|o| o.0)), r.loop_end.or(own.map(|o| o.1))) } else { (r.loop_start, r.loop_end) };
        let end = match (looped, le, r.end) {
            (true, Some(le), _) if le > start => le.saturating_add(1),
            (_, _, Some(e)) if e > start => e.saturating_add(1),
            _ => 0,
        };
        let loop_start = ls.filter(|ls| *ls >= start && (end == 0 || *ls < end)).map_or(0, |ls| ls - start);
        dev.zones.push(Zone {
            sample: AudioRef { path: fs, data },
            key_lo: r.lokey,
            key_hi: r.hikey,
            root,
            vel_lo: r.lovel,
            vel_hi: r.hivel,
            tune,
            gain_db: r.volume,
            pan: r.pan / 100.0,
            looped,
            start,
            end,
            warp: false,
            beats: 0.0,
            loop_start,
            one_shot: r.one_shot,
            track: r.key_track,
        });
        // (a release not given: a sampled instrument rings on a little after the key comes up)
        envelopes.push(((r.lokey, r.hikey), [r.attack.unwrap_or(0.001).max(0.0), r.decay.unwrap_or(0.0).max(0.0), (r.sustain.unwrap_or(100.0) / 100.0).clamp(0.0, 1.0), r.release.unwrap_or(0.0).max(0.0)]));
    }
    if dev.zones.iter().all(|z| z.sample.data.is_none()) {
        return Err(format!("{}: none of its {} samples were found ({}...)", path.display(), missing.len(), missing.first().cloned().unwrap_or_default()));
    }
    if regions.iter().all(|r| r.release.is_none()) {
        envelopes.iter_mut().for_each(|e| e.1[3] = 0.3);
    }
    // (the format's decay falls by about nine time constants in its time)
    set_envelope(&mut dev, &envelopes, 9.0, 1.0);
    Ok((dev, LoadNotes { missing, notes: skipped }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of very many `#define`s or `#include`s is read once, not once for each of them (#1879), and so
    /// is one of very many comments (#1887): what is read is counted where it is read.
    #[test]
    fn a_line_of_many_directives_is_read_once() {
        for what in ["#define $A{} 1 ", "#include \"x{}.sfz\" ", "sample=C#{}.wav #define $B 2 ", "/* {} */ ", "/*{}*/ volume=1 "] {
            let line: String = (0..5_000).map(|k| what.replace("{}", &k.to_string())).collect();
            let before = LOOKED.get();
            let got = parse(&format!("{line} <region> sample=a.wav key=60"));
            assert_eq!(got.len(), 1, "{what}");
            let looked = LOOKED.get() - before;
            // (once for its comments, and once for its directives: what is left of it then)
            assert!(looked >= line.len() && looked <= line.len() * 2 + 100, "{what}: {looked} bytes looked at, of {}", line.len());
        }
    }

    /// Comments in a line, in every order they can come.
    #[test]
    fn comments_are_taken_out() {
        for (line, open, want, left) in [
            ("a /* b */ c // d /* e", false, "a   c ", false),
            ("a // b */ c", false, "a ", false),
            ("b */ c /* d", true, "  c ", true),
            ("b // */ c", true, "  c", false),
            ("/*/ a */b", false, " b", false),
            ("a*//b", true, " /b", false),
            ("a /", false, "a /", false),
            ("\u{e9}/*\u{e9}*/\u{e9}", false, "\u{e9} \u{e9}", false),
            ("only", true, "", true),
            ("", false, "", false),
        ] {
            let mut block = open;
            assert_eq!((strip_comments(line, &mut block).as_str(), block), (want, left), "{line}");
        }
    }

    /// A test tone of `frames` samples (mono, 48 kHz, 16-bit) as a WAV file at `path`.
    fn write_tone(path: &Path, frames: usize) {
        let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..frames {
            w.write_sample(((i as f32 * 0.05).sin() * 8000.0) as i16).unwrap();
        }
        w.finalize().unwrap();
    }

    /// A zone whose sample isn't found stays, with its keys and its sample's path: it plays once
    /// Locate Missing Samples finds it (#1237). A sample on another computer is not kept to be asked
    /// for, and an instrument with none of its samples is refused as before.
    #[test]
    fn a_zone_with_a_missing_sample_can_be_found_again() {
        let dir = crate::test_dir::TestDir::new("sfz-1237");
        write_tone(&dir.join("low.wav"), 4_800);
        let text = "<region> sample=low.wav lokey=0 hikey=59 pitch_keycenter=48\n<region> sample=high.wav lokey=60 hikey=127 lovel=20 pitch_keycenter=72 volume=-3\n";
        std::fs::write(dir.join("Keys.sfz"), text).unwrap();
        let mut app = crate::app::App::for_tests();
        app.song = Song::empty();
        let (dev, missing) = load(&mut app.song, &dir.join("Keys.sfz")).unwrap();
        assert_eq!(missing.missing, ["high.wav"]);
        assert_eq!(dev.zones.len(), 2);
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        app.song.tracks[t].devices = vec![dev];
        // through a save, as a Set keeps it
        app.song = serde_json::from_str(&serde_json::to_string(&app.song).unwrap()).unwrap();
        app.song.reload_audio(&[]);
        app.song.fix();
        let new = dir.join("copied");
        std::fs::create_dir_all(&new).unwrap();
        write_tone(&new.join("high.wav"), 9_600);
        app.relink_from(new);
        let z = &app.song.tracks[t].devices[0].zones[1];
        assert_eq!((z.key_lo, z.key_hi, z.root, z.vel_lo, z.gain_db), (60, 127, 72, 20, -3.0));
        assert_eq!(z.sample.data.as_ref().map(|d| d.ch()[0].len()), Some(9_600), "{}", app.status);
        std::fs::write(dir.join("None.sfz"), "<region> sample=a.wav\n<region> sample=b.wav\n").unwrap();
        assert!(load(&mut app.song, &dir.join("None.sfz")).unwrap_err().contains("none of its 2 samples"));
        #[cfg(windows)]
        {
            std::fs::write(dir.join("Net.sfz"), "<region> sample=low.wav\n<region> sample=\\\\nobody.invalid\\share\\x.wav\n").unwrap();
            let (dev, missing) = load(&mut app.song, &dir.join("Net.sfz")).unwrap();
            assert_eq!((dev.zones.len(), missing.missing.len()), (1, 1));
        }
    }

    /// A name defined again takes its new value from there on, also inside included files and
    /// their names, and one naming another takes it as it is then (#1087).
    #[test]
    fn a_name_defined_again_changes_from_there_on() {
        let r = parse("#define $KEY 36\n<region> sample=kick.wav key=$KEY\n#define $KEY 38\n<region> sample=snare.wav key=$KEY\n#define $N 4\n#define $NOTE $N2\n#define $N 5\n<region> sample=x.wav key=$NOTE");
        assert_eq!(r.iter().map(|r| (r.lokey, r.hikey)).collect::<Vec<_>>(), [(36, 36), (38, 38), (42, 42)]);
        let dir = crate::test_dir::TestDir::new("sfz-1087");
        write_tone(&dir.join("a.wav"), 64);
        std::fs::write(dir.join("kick.sfz"), "<region> sample=a.wav key=$KEY\n").unwrap();
        std::fs::write(dir.join("snare.sfz"), "<region> sample=a.wav key=$KEY\n").unwrap();
        std::fs::write(dir.join("kit.sfz"), "#define $KEY 36\n#define $F kick\n#include \"$F.sfz\"\n#define $KEY 38\n#define $F snare\n#include \"$F.sfz\"\n").unwrap();
        let (d, said) = load(&mut Song::empty(), &dir.join("kit.sfz")).unwrap();
        assert!(said.said("kit").is_none(), "{said:?}");
        assert_eq!(d.zones.iter().map(|z| z.key_lo).collect::<Vec<_>>(), [36, 38]);
    }

    /// A keyswitched instrument opens on its default articulation, a controller-switched one with
    /// its controllers at rest (the pedal up), not with all of them at once (#1088).
    #[test]
    fn one_articulation_plays_at_a_time() {
        let names = |t: &str| parse(t).into_iter().map(|r| r.sample).collect::<Vec<_>>();
        let sw = "<group> sw_last=24\n<region> sample=sus.wav\n<group> sw_last=25\n<region> sample=stac.wav\n<group>\n<region> sample=always.wav\n";
        assert_eq!(names(sw), ["sus.wav", "always.wav"], "the first switch");
        assert_eq!(names(&format!("<global> sw_default=25\n{sw}")), ["stac.wav", "always.wav"]);
        assert_eq!(names("<group> hicc64=63\n<region> sample=up.wav\n<group> locc64=64\n<region> sample=down.wav\n"), ["up.wav"]);
        assert_eq!(names("<control> set_cc1=100\n<region> sample=soft.wav hicc1=63\n<region> sample=loud.wav locc1=64\n"), ["loud.wav"]);
        assert_eq!(names("<region> sample=a.wav sw_down=20\n<region> sample=b.wav sw_down=21\n"), ["a.wav", "b.wav"], "nothing else to play: kept");
    }

    /// A region's own `key` wins over keys set further out (#1089); `end=-1` doesn't play (#1097).
    #[test]
    fn a_regions_own_key_wins_and_end_minus_one_is_silent() {
        let r = parse("<global> lokey=0 hikey=127 pitch_keycenter=60\n<region> sample=kick.wav key=36\n<region> sample=snare.wav key=38 hikey=39\n<group> key=50\n<region> sample=tom.wav lokey=48\n<region> sample=choke.wav key=42 end=-1\n");
        assert_eq!(r.iter().map(|r| (r.lokey, r.hikey, r.key_center)).collect::<Vec<_>>(), [(36, 36, Some(36)), (38, 39, Some(38)), (48, 50, Some(50))]);
        assert_eq!(parse("<global> hikey=-1\n<region> sample=a.wav key=36").len(), 1);
        assert!(parse("<region> sample=a.wav key=-1").is_empty());
    }

    /// The instrument's envelope is taken over: a decay to nothing dies away while the key is
    /// held, a slow attack fades in (#1101).
    #[test]
    fn the_envelope_is_taken_over() {
        let dir = crate::test_dir::TestDir::new("sfz-1101");
        write_tone(&dir.join("a.wav"), 64);
        let get = |text: &str| {
            std::fs::write(dir.join("i.sfz"), text).unwrap();
            let (d, _) = load(&mut Song::empty(), &dir.join("i.sfz")).unwrap();
            ["attack", "decay", "sustain", "release"].map(|id| d.get(id).unwrap())
        };
        assert_eq!(get("<region> sample=a.wav"), [1.0, 20_000.0, 100.0, 300.0]);
        let e = get("<region> sample=a.wav hikey=40 ampeg_sustain=100\n<region> sample=a.wav lokey=41 ampeg_attack=2 ampeg_decay=9 ampeg_sustain=0 ampeg_release=0.5");
        assert_eq!(e, [2_000.0, 1_000.0, 0.0, 500.0]);
    }

    /// The WAV file `from` with a `smpl` chunk added, as `to`.
    fn add_smpl(from: &Path, to: &Path, smpl: &[u8]) {
        let mut w = std::fs::read(from).unwrap();
        w.extend(b"smpl");
        w.extend((smpl.len() as u32).to_le_bytes());
        w.extend(smpl);
        let len = (w.len() - 8) as u32;
        w[4..8].copy_from_slice(&len.to_le_bytes());
        std::fs::write(to, w).unwrap();
    }

    /// A sample with a loop stored in its WAV file loops there when the instrument says nothing
    /// of loops, or only that it loops; `no_loop` doesn't (#1102).
    #[test]
    fn a_wavs_own_loop_is_played() {
        let dir = crate::test_dir::TestDir::new("sfz-1102");
        write_tone(&dir.join("a.wav"), 4_000);
        let mut smpl = vec![0u8; 60];
        smpl[28..32].copy_from_slice(&1u32.to_le_bytes());
        smpl[44..48].copy_from_slice(&1_000u32.to_le_bytes());
        smpl[48..52].copy_from_slice(&2_999u32.to_le_bytes());
        add_smpl(&dir.join("a.wav"), &dir.join("a.wav"), &smpl);
        let zone = |ops: &str| {
            std::fs::write(dir.join("i.sfz"), format!("<region> sample=a.wav {ops}")).unwrap();
            let (d, _) = load(&mut Song::empty(), &dir.join("i.sfz")).unwrap();
            (d.zones[0].looped, d.zones[0].loop_start, d.zones[0].end)
        };
        assert_eq!(zone(""), (true, 1_000, 3_000));
        assert_eq!(zone("loop_mode=loop_continuous"), (true, 1_000, 3_000));
        assert_eq!(zone("loop_mode=loop_continuous loop_start=500 loop_end=1500"), (true, 500, 1_501));
        assert_eq!(zone("loop_mode=no_loop"), (false, 0, 0));
        assert_eq!(wav_own(&dir.join("i.sfz")), OwnSettings::default());
        // (written the older way, on the region or further out - #1239)
        assert_eq!(zone("loopmode=loop_continuous loopstart=500 loopend=1500"), (true, 500, 1_501));
        assert_eq!(zone("loopmode=no_loop"), (false, 0, 0));
        std::fs::write(dir.join("i.sfz"), "<global> loop_mode=no_loop loop_start=10 loop_end=3500\n<region> sample=a.wav loopmode=loop_continuous loopstart=500 loopend=1500\n<region> sample=a.wav loopmode=one_shot").unwrap();
        let (d, _) = load(&mut Song::empty(), &dir.join("i.sfz")).unwrap();
        assert_eq!((d.zones[0].looped, d.zones[0].loop_start, d.zones[0].end), (true, 500, 1_501), "the region's own wins");
        assert!(d.zones[1].one_shot && !d.zones[0].one_shot);
    }

    /// A plain key press plays an instrument's first-note regions, not its legato transitions with
    /// them (#1236).
    #[test]
    fn legato_transitions_are_left_out() {
        let r = parse("<group> trigger=first\n<region> sample=sus.wav key=60\n<group> trigger=legato\n<region> sample=leg.wav key=60\n<group>\n<region> sample=plain.wav trigger=attack key=61\n");
        assert_eq!(r.iter().map(|r| r.sample.as_str()).collect::<Vec<_>>(), ["sus.wav", "plain.wav"]);
    }

    /// `note_offset` and `octave_offset` move every key the instrument names: its zones, their
    /// roots and its keyswitches; a zone moved off the keyboard is left out (#1240).
    #[test]
    fn an_instruments_key_offsets_move_all_its_keys() {
        let keys = |control: &str, text: &str| parse(&format!("<control> {control}\n{text}")).iter().map(|r| (r.sample.clone(), r.lokey, r.hikey, r.key_center)).collect::<Vec<_>>();
        let r = |s: &str, lo, hi, c| (s.to_string(), lo, hi, Some(c));
        let text = "<region> sample=a.wav key=48\n<region> sample=b.wav lokey=c4 hikey=d4 pitch_keycenter=62\n<region> sample=c.wav\n<region> sample=d.wav lokey=100 hikey=124";
        assert_eq!(keys("octave_offset=1", text), [r("a.wav", 60, 60, 60), r("b.wav", 72, 74, 74), r("c.wav", 0, 127, 60), r("d.wav", 112, 127, 60)]);
        assert_eq!(keys("note_offset=-2 octave_offset=-1", text)[0], r("a.wav", 34, 34, 34));
        assert_eq!(keys("octave_offset=3", text).len(), 3, "the last is off the keyboard");
        let sw = "<region> sample=x.wav sw_last=24\n<region> sample=y.wav sw_last=25";
        assert_eq!(keys("sw_default=25 octave_offset=1", sw)[0].0, "y.wav");
        assert_eq!(keys("octave_offset=1", &format!("<global> sw_default=c#1\n{sw}"))[0].0, "y.wav");
    }

    /// `pitch_keycenter=sample` takes the root the WAV file names, with its part of a semitone, also
    /// from a file with no loop, else middle C; `pitch_keytrack=0` plays the same pitch on every
    /// key, and one of 50 half as much apart - heard through the engine (#1241).
    #[test]
    fn a_samples_own_root_and_the_key_tracking_are_heard() {
        let dir = crate::test_dir::TestDir::new("sfz-1241");
        // (a 382 Hz tone: 0.05 radians a frame)
        write_tone(&dir.join("bare.wav"), 48_000);
        let mut smpl = vec![0u8; 36];
        smpl[12..16].copy_from_slice(&45u32.to_le_bytes());
        smpl[16..20].copy_from_slice(&0x8000_0000u32.to_le_bytes());
        add_smpl(&dir.join("bare.wav"), &dir.join("a2.wav"), &smpl);
        // the pitch heard at a key, in semitones from the sample's own
        let heard = |ops: &str, key: u8| {
            std::fs::write(dir.join("i.sfz"), format!("<region> {ops}")).unwrap();
            let mut s = Song::empty();
            let t = s.add_track(crate::model::TrackKind::Midi, 0);
            let (dev, _) = load(&mut s, &dir.join("i.sfz")).unwrap();
            s.tracks[t].devices = vec![dev];
            let mut c = crate::model::Clip::midi("c", [0, 0, 0], 4.0);
            c.notes = vec![crate::model::Note { pitch: key, start: 0.0, len: 1.0, vel: 127, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
            s.tracks[t].arrangement = vec![crate::model::ArrClip::new(0.0, 4.0, c)];
            s.fix();
            let mut rt = crate::engine::Rt::new_offline(&s, 48_000.0);
            rt.playing = true;
            let mut out: Vec<f32> = vec![];
            for _ in 0..40 {
                rt.render(512);
                out.extend(rt.out.iter().step_by(2));
            }
            let ups: Vec<usize> = (4_096..out.len()).filter(|&i| out[i - 1] < 0.0 && out[i] >= 0.0).collect();
            assert!(ups.len() > 5, "{ops}: silent at key {key}");
            let period = (ups[ups.len() - 1] - ups[0]) as f64 / (ups.len() - 1) as f64;
            12.0 * (std::f64::consts::TAU / 0.05 / period).log2()
        };
        for (ops, key, semis) in [
            ("sample=a2.wav lokey=43 hikey=47 pitch_keycenter=sample", 47, 1.5),
            ("sample=a2.wav lokey=43 hikey=47 pitch_keycenter=sample transpose=12", 47, 13.5),
            ("sample=bare.wav pitch_keycenter=sample", 62, 2.0),
            ("sample=bare.wav pitch_keytrack=0", 36, 0.0),
            ("sample=bare.wav pitch_keytrack=0", 84, 0.0),
            ("sample=bare.wav pitch_keytrack=0 transpose=-5 tune=50", 84, -4.5),
            ("sample=bare.wav pitch_keytrack=50 pitch_keycenter=50", 60, 5.0),
            ("sample=bare.wav pitch_keycenter=50", 60, 10.0),
            // (tuned by more than a semitone, under either name - #1532)
            ("sample=bare.wav tune=-150", 60, -1.5),
            ("sample=bare.wav tune=1250", 60, 12.5),
            ("sample=bare.wav pitch=30", 60, 0.3),
            ("sample=bare.wav pitch=-1370 transpose=60 pitch_keycenter=108", 60, -1.7),
        ] {
            let got = heard(ops, key);
            assert!((got - semis).abs() < 0.1, "{ops}, key {key}: {got} semitones from the sample, not {semis}");
        }
    }

    /// A region turned up by more than 6 dB plays that loud, to the 24 dB a zone holds (#1597).
    #[test]
    fn a_loud_regions_volume_is_kept() {
        let dir = crate::test_dir::TestDir::new("sfz-1597");
        crate::engine::write_render(&vec![0.05; 9_600], &dir.join("soft.wav").to_string_lossy(), 48_000).unwrap();
        let p = dir.join("Layers.sfz");
        std::fs::write(&p, "<region> sample=soft.wav hivel=63 volume=14\n<region> sample=soft.wav lovel=64 volume=0 \n<region> sample=soft.wav key=20 volume=90").unwrap();
        let mut app = crate::app::App::for_tests();
        let d = app.device_from_item(&crate::app::BrowserItem::Kit(p)).expect("the instrument");
        let t = app.song.add_track(crate::model::TrackKind::Midi, 0);
        app.song.tracks[t].devices = vec![d];
        app.song.fix();
        assert_eq!(app.song.tracks[t].devices[0].zones.iter().map(|z| z.gain_db).collect::<Vec<_>>(), [14.0, 0.0, 24.0]);
    }

    /// A header takes at most 1,024 settings: past them nothing more is read (#231).
    #[test]
    fn a_header_takes_at_most_1024_settings() {
        let filler: String = (0..1_100).map(|k| format!("x{k}=1 ")).collect();
        let r = parse(&format!("<region> sample=a.wav {filler}key=60"));
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].lokey, 0, "the key past the 1,024th setting is not read");
        let r = parse("<region> sample=a.wav key=60");
        assert_eq!(r[0].lokey, 60);
    }

    /// `loop_mode=one_shot` is read, on a region or from its group: it was ignored, and a drum
    /// hit was cut off at the note-off (#715).
    #[test]
    fn one_shot_regions_are_read() {
        let r = parse("<group> loop_mode=one_shot\n<region> sample=crash.wav key=49\n<region> sample=tom.wav key=45 loop_mode=no_loop\n<group>\n<region> sample=pad.wav key=60\n");
        assert_eq!(r.iter().map(|x| x.one_shot).collect::<Vec<_>>(), [true, false, false], "from the group, overridden by the region, gone in the next group");
    }

    /// A `//` comment holding `/*` doesn't open a block comment (#374); loop points and offsets
    /// are read (#375).
    #[test]
    fn comments_and_loop_points_are_read() {
        let r = parse("<region> sample=a.wav // was /* b.wav\n<region> sample=c.wav /* one */ key=60 /* two */\n");
        assert_eq!(r.len(), 2, "the second region isn't swallowed");
        assert_eq!(r[1].lokey, 60);
        let r = parse("<region> sample=s.wav loop_mode=loop_continuous offset=100 loop_start=48000 loop_end=96000");
        assert_eq!((r[0].offset, r[0].loop_start, r[0].loop_end), (100, Some(48_000), Some(96_000)));
    }

    /// A hostile SFZ: "nan" values don't reach a zone (#116), defines that double each other
    /// are refused before they fill the memory (#38), and the regions stop at `MAX_REGIONS`
    /// with a big <global> looked up, not copied (#119).
    #[test]
    fn a_hostile_sfz_is_bounded() {
        let r = parse("<region> sample=a.wav volume=nan pan=inf tune=-inf transpose=NaN");
        assert_eq!(r.len(), 1);
        assert!(r[0].volume == 0.0 && r[0].pan == 0.0 && r[0].tune == 0.0 && r[0].transpose == 0.0);
        // 30 defines, each twice the next: about 2^30 times the text, if let run
        // (names of one length, the outermost first: replaced in that order, each doubles)
        let mut bomb = String::new();
        for k in (1..30).rev() {
            bomb.push_str(&format!("#define $D{k:02} $D{:02}$D{:02}\n", k - 1, k - 1));
        }
        bomb.push_str("#define $D00 xx\n<region> sample=$D29.wav\n");
        let t0 = std::time::Instant::now();
        assert!(parse(&bomb).is_empty());
        assert!(t0.elapsed() < std::time::Duration::from_secs(5));
        // one define with a long value used very often: refused before the text is built (#218)
        let mut wide = format!("#define $A {}\n<region> sample=", "x".repeat(4000));
        wide.push_str(&"$A".repeat(400_000));
        let t0 = std::time::Instant::now();
        assert!(parse(&wide).is_empty());
        assert!(t0.elapsed() < std::time::Duration::from_secs(5));
        // many regions under a big <global>
        let mut big = String::from("<global>");
        for k in 0..2_000 {
            big.push_str(&format!(" x{k}=1"));
        }
        for _ in 0..(MAX_REGIONS + 500) {
            big.push_str("\n<region> sample=s.wav");
        }
        assert_eq!(parse(&big).len(), MAX_REGIONS);
    }

    #[test]
    fn note_names_read_like_the_format() {
        assert_eq!(note_value("c4"), Some(60));
        assert_eq!(note_value("C#4"), Some(61));
        assert_eq!(note_value("db4"), Some(61));
        assert_eq!(note_value("a0"), Some(21));
        assert_eq!(note_value("b-1"), Some(11));
        assert_eq!(note_value("64"), Some(64));
        assert_eq!(note_value("x4"), None);
    }

    #[test]
    fn levels_fold_into_each_region() {
        let text = r#"
// a small piano
#define $VEL 64
<control> default_path=Samples\Piano/
<global> ampeg_release=0.8
<group> lovel=1 hivel=$VEL volume=-3
<region> sample=C4 soft.wav lokey=58 hikey=62 pitch_keycenter=c4
<region> sample=E4 soft.wav key=64 tune=-12 /* a note */
<group> lovel=65 hivel=127
<region> sample=C4 loud.wav lokey=58 hikey=62 pitch_keycenter=60 pan=-50 loop_mode=loop_continuous
"#;
        let r = parse(text);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].sample, "Samples/Piano/C4 soft.wav");
        assert_eq!((r[0].lokey, r[0].hikey, r[0].key_center, r[0].lovel, r[0].hivel), (58, 62, Some(60), 1, 64));
        assert_eq!(r[0].volume, -3.0);
        assert_eq!(r[0].release, Some(0.8));
        assert_eq!((r[1].lokey, r[1].hikey, r[1].key_center, r[1].tune), (64, 64, Some(64), -12.0));
        // the second group starts afresh: no volume from the first
        assert_eq!((r[2].lovel, r[2].hivel, r[2].volume, r[2].pan, r[2].looped), (65, 127, 0.0, -50.0, true));
    }

    #[test]
    fn a_root_pushed_past_the_keys_keeps_its_pitch() {
        // (#377: a root key moved past 0-127 by `transpose` keeps the rest in the zone's tuning)
        let dir = crate::test_dir::TestDir::new("sfz-root");
        write_tone(&dir.join("tone.wav"), 480);
        std::fs::write(dir.join("Far.sfz"), "<region> sample=tone.wav pitch_keycenter=120 transpose=-24\n<region> sample=tone.wav pitch_keycenter=10 transpose=20\n").unwrap();
        let mut song = Song::default_set_with(1);
        let (dev, _) = load(&mut song, &dir.join("Far.sfz")).unwrap();
        // where the sound's own pitch lands: the root, moved by the tuning
        let heard = |k: usize| dev.zones[k].root as f32 - dev.zones[k].tune / 100.0;
        assert!((heard(0) - 144.0).abs() < 1e-3, "{}", heard(0));
        assert!((heard(1) + 10.0).abs() < 1e-3, "{}", heard(1));
    }

    /// For the include tests: an instrument folder with tone.wav, sub/r.sfz holding one region
    /// for it, the `extra` files (path, text) and Main.sfz holding `main` - loaded.
    fn load_with_include(tag: &str, main: &str, extra: &[(&str, &str)]) -> Result<(crate::model::Device, Vec<String>), String> {
        let td = crate::test_dir::TestDir::new(tag);
        write_tone(&td.join("tone.wav"), 4800);
        std::fs::create_dir_all(td.join("sub")).unwrap();
        std::fs::write(td.join("sub").join("r.sfz"), "<region> sample=tone.wav lokey=48 hikey=72 pitch_keycenter=60\n").unwrap();
        for (path, text) in extra {
            std::fs::write(td.join(path), text).unwrap();
        }
        std::fs::write(td.join("Main.sfz"), main).unwrap();
        let mut song = Song::default_set_with(1);
        load(&mut song, &td.join("Main.sfz")).map(|(d, said)| (d, said.missing.into_iter().chain(said.notes).collect()))
    }

    /// An instrument whose main file only `#include`s its mapping loads that mapping's regions:
    /// every `#` line but `#define` was dropped, and it loaded as "no samples in it". An include
    /// out of the instrument's folder isn't read, and is said (#975).
    #[test]
    fn an_instrument_with_its_regions_in_an_include_loads_them() {
        let (dev, missing) = load_with_include("sfz-include", "// the mapping\n#include \"sub/r.sfz\"\n#include \"../outside.sfz\"\n", &[]).expect("its regions load");
        assert_eq!(dev.zones.len(), 1, "the included region");
        assert!(dev.zones[0].sample.data.is_some());
        assert!(missing.iter().any(|m| m.contains("../outside.sfz")), "the include out of the folder is said: {missing:?}");
    }

    /// Many `#include` lines naming one big file: once the size limit is used up the file isn't
    /// read again for every line - a bounded number of reads - and the instrument still loads,
    /// with the skipped includes said in a few lines (#1000: it read the file for every line,
    /// 1,000 reads here, and named each).
    #[test]
    fn many_includes_of_a_big_file_read_it_a_bounded_number_of_times() {
        let td = crate::test_dir::TestDir::new("sfz-many-includes");
        write_tone(&td.join("tone.wav"), 4800);
        // (a sparse file of 8 MB: only a few fit in the 64 MB limit)
        std::fs::File::create(td.join("big.sfz")).and_then(|f| f.set_len(8 << 20)).unwrap();
        let mut main = String::from("<region> sample=tone.wav lokey=48 hikey=72 pitch_keycenter=60\n");
        for _ in 0..1000 {
            main.push_str("#include \"big.sfz\"\n");
        }
        std::fs::write(td.join("Main.sfz"), main).unwrap();
        INCLUDE_READS.with(|n| n.set(0));
        let mut song = Song::default_set_with(1);
        let (dev, said) = load(&mut song, &td.join("Main.sfz")).expect("it loads");
        let missing = said.notes;
        let reads = INCLUDE_READS.with(|n| n.get());
        assert_eq!(dev.zones.len(), 1, "its region");
        assert!(reads <= 16, "the big file read {reads} times");
        let said: Vec<&String> = missing.iter().filter(|m| m.contains("#include")).collect();
        assert!(!said.is_empty() && said.len() <= 3, "the skipped includes said in a few lines: {said:?}");
    }

    /// A #define or #include anywhere on a line is read, several of them too, and what stands beside them
    /// is kept (#1779).
    #[test]
    fn directives_share_a_line_with_other_things() {
        let keys = |t: &str| parse(t).iter().map(|r| (r.lokey, r.hikey, r.sample.clone())).collect::<Vec<_>>();
        let one = |lo, hi| vec![(lo, hi, "a.wav".to_string())];
        assert_eq!(keys("#define $LO 36 #define $HI 47\n<region> sample=a.wav lokey=$LO hikey=$HI"), one(36, 47));
        assert_eq!(keys("<group> lokey=36 #define $HI 47\n<region> sample=a.wav hikey=$HI"), one(36, 47));
        assert_eq!(keys("#define $K 40 <region> sample=a.wav key=$K // #define $K 50\n"), one(40, 40));
        // (a name defined again holds from there on; a # inside a name is the name's)
        assert_eq!(keys("#define $K 40\n<region> sample=a.wav key=$K #define $K 50 <region> sample=a.wav key=$K"), [one(40, 40), one(50, 50)].concat());
        assert_eq!(keys("<region> sample=C#define.wav key=60")[0].2, "C#define.wav");
        let extra = [("b.sfz", "<region> sample=tone.wav key=50\n")];
        let (dev, said) = load_with_include("sfz-1779", "#define $B b\n<group> lovel=20 #include \"sub/r.sfz\" #include \"$B.sfz\" <region> sample=tone.wav key=70\n<group> #include \"gone.sfz\"\n", &extra).unwrap();
        assert_eq!(dev.zones.iter().map(|z| (z.key_lo, z.vel_lo)).collect::<Vec<_>>(), [(48, 20), (50, 20), (70, 20)]);
        assert!(said.iter().any(|m| m.contains("gone.sfz")), "{said:?}");
    }

    /// The levels of a region's group, master and global add up with its own, and its amplitude in percent
    /// (#1780).
    #[test]
    fn levels_add_up() {
        let vol = |t: &str| parse(t)[0].volume;
        let near = |t: &str, db: f32| assert!((vol(t) - db).abs() < 0.01, "{t}: {}", vol(t));
        near("<group> amplitude=25\n<region> sample=a.wav", -12.04);
        near("<global> global_volume=-3 <master> master_volume=-2 <group> group_volume=-1 <region> sample=a.wav volume=-6", -12.0);
        near("<region> sample=a.wav amplitude=50 volume=6", -0.02);
        near("<region> sample=a.wav amplitude=0", -144.0);
        near("<region> sample=a.wav", 0.0);
        let (dev, _) = load_with_include("sfz-1780", "<group> amplitude=25 #include \"sub/r.sfz\"\n", &[]).unwrap();
        assert!((dev.zones[0].gain_db + 12.04).abs() < 0.01);
    }

    /// An #include written with backslashes (made on Windows) is found on every system, as
    /// sample paths are (#1019: on Linux and macOS the name was one file name holding a
    /// backslash, so the regions in it were missing).
    #[test]
    fn an_include_written_with_backslashes_is_found() {
        let (dev, missing) = load_with_include("sfz-backslash", "#include \"sub\\r.sfz\"\n", &[]).expect("its region loads");
        assert_eq!(dev.zones.len(), 1, "the included region: {missing:?}");
    }

    /// An #include line with a comment after it (`// regions`) still finds its file: the name is
    /// what is between the quotes (#1030: the comment was taken as part of the name, the include
    /// skipped and the instrument had no samples).
    #[test]
    fn an_include_with_a_comment_after_it_is_found() {
        let (dev, missing) = load_with_include("sfz-include-comment", "#include \"sub/r.sfz\" // regions\n", &[]).expect("its region loads");
        assert_eq!(dev.zones.len(), 1, "the included region");
        assert!(!missing.iter().any(|m| m.contains("couldn't be read")), "no include left out: {missing:?}");
    }

    /// An #include inside a `/* ... */` block comment is left out, as parse leaves the block out:
    /// only the live include's region loads (#1038: both loaded, two layers).
    #[test]
    fn an_include_in_a_block_comment_is_left_out() {
        // (a.sfz has a comment of its own, as most do: its */ closed the outer block early, and
        // its region loaded)
        let region = |k: u8| format!("/* mapping */\n<region> sample=tone.wav key={k}\n");
        let (a, b) = (region(50), region(60));
        INCLUDE_READS.with(|n| n.set(0));
        let (dev, _) = load_with_include("sfz-include-block", "/*\n#include \"a.sfz\"\n*/\n#include \"b.sfz\"\n", &[("a.sfz", a.as_str()), ("b.sfz", b.as_str())]).expect("it loads");
        assert_eq!(dev.zones.len(), 1, "only the live include's region");
        assert_eq!(dev.zones[0].root, 60, "the one from b.sfz");
        assert_eq!(INCLUDE_READS.with(|n| n.get()), 1, "the commented-out file isn't even read");
    }

    /// An #include naming its file through a #define'd variable finds it, the name put in first
    /// as parse puts it in elsewhere (#1039: a literal `$D/r.sfz` was looked for).
    #[test]
    fn an_include_named_with_a_define_is_found() {
        let (dev, missing) = load_with_include("sfz-include-define", "#define $D sub\n#include \"$D/r.sfz\"\n", &[]).expect("its region loads");
        assert_eq!(dev.zones.len(), 1, "the included region: {missing:?}");
    }

    #[test]
    fn an_instrument_becomes_one_multi_sampler() {
        let dir = crate::test_dir::TestDir::new("sfz");
        // a short tone as the sample
        write_tone(&dir.join("tone.wav"), 4800);
        std::fs::write(dir.join("Keys.sfz"), "<region> sample=tone.wav lokey=48 hikey=59 pitch_keycenter=53\n<region> sample=tone.wav lokey=60 hikey=72 pitch_keycenter=66 hivel=90\n<region> sample=gone.wav key=80\n").unwrap();
        let mut song = Song::default_set_with(1);
        let (dev, missing) = load(&mut song, &dir.join("Keys.sfz")).unwrap();
        assert_eq!(dev.kind, "multi_sampler");
        assert_eq!(dev.preset, "Keys");
        assert_eq!((dev.zones.len(), dev.zones[2].sample.data.is_some()), (3, false), "the missing one keeps its zone");
        assert_eq!(missing.missing, ["gone.wav"]);
        let z = &dev.zones[1];
        assert_eq!((z.key_lo, z.key_hi, z.vel_hi, z.root), (60, 72, 90, 66));
        assert!(z.sample.data.is_some());
        assert!(dev.is_instrument());
        // and sounds: a key inside its samples' range plays, one outside stays silent
        let peak = |pitch: u8| -> f32 {
            let mut s = Song::empty();
            let a = s.add_track(crate::model::TrackKind::Midi, 0);
            let (rk, _) = load(&mut s, &dir.join("Keys.sfz")).unwrap();
            s.tracks[a].devices.push(rk);
            s.tracks[a].monitor = 0;
            let uid = s.tracks[a].uid;
            let mut rt = crate::engine::Rt::new(&s, 48_000.0);
            rt.play();
            rt.live.push(crate::engine::LiveEv { track: uid, on: true, pitch, vel: 100, id: 0 });
            rt.render(4_800);
            rt.out.iter().fold(0f32, |m, v| m.max(v.abs()))
        };
        assert!(peak(55) > 1e-3, "a key the instrument covers plays");
        assert!(peak(100) < 1e-5, "a key it doesn't cover is silent");
    }

    /// A region whose offset and loop end are 1e30 frames loads with its places bounded and
    /// plays without an overflow (usize::MAX + 1 at load, and 2^52 * 4096 on the audio thread
    /// - #770).
    #[test]
    fn a_region_with_a_huge_offset_and_loop_end_plays_without_overflow() {
        let td = crate::test_dir::TestDir::new("sfz-huge-offset");
        write_tone(&td.join("tone.wav"), 4800);
        std::fs::write(td.join("Huge.sfz"), "<region> sample=tone.wav lokey=0 hikey=127 pitch_keycenter=60 offset=1e30 loop_mode=loop_continuous loop_start=0 loop_end=1e30 end=1e30\n").unwrap();
        let mut s = Song::empty();
        let a = s.add_track(crate::model::TrackKind::Midi, 0);
        let (dev, _) = load(&mut s, &td.join("Huge.sfz")).unwrap();
        let z = &dev.zones[0];
        let max = crate::model::MAX_ZONE_FRAME;
        assert!(z.start <= max && z.end <= max + 1 && z.loop_start <= max, "bounded: {} {} {}", z.start, z.end, z.loop_start);
        s.tracks[a].devices.push(dev);
        s.tracks[a].monitor = 0;
        let uid = s.tracks[a].uid;
        let mut rt = crate::engine::Rt::new(&s, 48_000.0);
        rt.play();
        rt.live.push(crate::engine::LiveEv { track: uid, on: true, pitch: 60, vel: 100, id: 0 });
        rt.render(4_800);
        assert!(rt.out.iter().all(|v| v.is_finite()), "it plays");
    }
}

/// An SFZ file past the size limit is refused before it is read; text that isn't UTF-8 is read
/// as Latin-1 (#507).
#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn a_huge_sfz_is_refused_before_it_is_read() {
        let dir = crate::test_dir::TestDir::new("sfz-size");
        let big = dir.join("big.sfz");
        // (a sparse file: its length says too big without writing it)
        std::fs::File::create(&big).and_then(|f| f.set_len(SFZ_LIMIT + 1)).unwrap();
        let small = dir.join("latin.sfz");
        std::fs::write(&small, b"<region> sample=caf\xe9.wav\n").unwrap();
        let (a, b) = (read_sfz_text(&big), read_sfz_text(&small));
        assert!(a.is_err_and(|e| e.contains("too big")));
        assert!(b.is_ok_and(|t| t.contains("caf\u{e9}.wav")));
    }
}

/// Only the region a plain key press plays is kept: release triggers, later round-robins and
/// random layers past the first stay out (#503).
#[cfg(test)]
mod layer_tests {
    #[test]
    fn only_the_first_layer_of_a_key_is_kept() {
        let text = "<region> sample=a1.wav seq_length=2 seq_position=1\n<region> sample=a2.wav seq_length=2 seq_position=2\n<region> sample=rel.wav trigger=release\n<region> sample=r1.wav lorand=0 hirand=0.5\n<region> sample=r2.wav lorand=0.5 hirand=1\n<region> sample=plain.wav";
        let names: Vec<String> = super::parse(text).into_iter().map(|r| r.sample).collect();
        assert_eq!(names, vec!["a1.wav", "r1.wav", "plain.wav"]);
    }
}

/// A region for a controller only (key -1, or started by on_locc/on_hicc) is left out: as a zone
/// it would sound on every key (#605).
#[cfg(test)]
mod controller_region_tests {
    #[test]
    fn controller_only_regions_are_left_out() {
        let text = "<region> sample=piano.wav lokey=0 hikey=127\n<region> sample=pedal.wav lokey=-1 hikey=-1\n<region> sample=key.wav key=-1\n<group> on_locc64=64 on_hicc64=127\n<region> sample=down.wav\n<group>\n<region> sample=up.wav on_hicc64=63\n<region> sample=last.wav key=60";
        let names: Vec<String> = super::parse(text).into_iter().map(|r| r.sample).collect();
        assert_eq!(names, vec!["piano.wav", "last.wav"]);
        // (each way of writing it - #1355)
        for by in ["on_locc64=64 on_hicc64=127", "start_locc64=64 start_hicc64=127", "on_lohdcc64=0.5 on_hihdcc64=1", "start_lohdcc64=0.5", "start_hihdcc64=1"] {
            let text = format!("<region> sample=piano.wav\n<region> sample=pedal.wav {by}\n");
            let names: Vec<String> = super::parse(&text).into_iter().map(|r| r.sample).collect();
            assert_eq!(names, vec!["piano.wav"], "{by}");
        }
    }
}
