//! SoundFonts (.sf2) as Multi Samplers, read by craft-libs' `craft-sf2` (its bounded reader of
//! the published SoundFont 2 format resolves the preset and instrument zones). The first preset
//! (the lowest bank and program) becomes one Multi Sampler: a zone per region, with its keys,
//! velocities, root and fine tuning, level, pan and sustain loop. Each region's stretch of the
//! sample pool is written once as a WAV file in AbleCraft's own folder (SoundFonts/<name>), so a
//! saved Set finds its zones' sounds like any other sample's.
//!
//! What a SoundFont has that a zone has no place for is left out: its filter, its LFOs and its
//! modulation envelope (and craft-sf2 already leaves out modulators). Keys that all play one pitch and
//! zones that cut each other off are left out too, and said (`left_by_the_reader`). Each zone's volume
//! envelope folds into the device's one Attack and Release (the longest of them).

use crate::model::{AudioRef, Device, Song, Zone};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Most zones made from one preset.
const MAX_REGIONS: usize = 512;

/// The most sample frames one SoundFont may write as WAV files (see `load`).
pub(crate) fn sf2_write_budget(pool: usize) -> usize {
    pool.saturating_mul(4).max(48_000 * 60)
}

/// Whether a file is a SoundFont.
pub fn is_sf2(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sf2"))
}

/// Where a SoundFont's samples are written: AbleCraft's folder, SoundFonts/<file name> <hash of
/// its contents> - two fonts of one name (or names that clean to the same) never share a folder,
/// so one never writes over the samples a Set made with the other uses.
fn sample_dir(path: &Path, bytes: &[u8]) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "SoundFont".into());
    let safe: String = stem.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    crate::prefs::app_dir().join("SoundFonts").join(format!("{} {:016x}", crate::files::cut_name(&safe), content_hash(bytes)))
}

/// A stable hash of a file's contents (FNV-1a): the same font always gets the same folder.
fn content_hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Builds the SoundFont at `path` as one Multi Sampler. Returns it and notes on what was left out.
pub fn load(song: &mut Song, path: &Path) -> Result<(Device, Vec<String>), String> {
    let bytes = read_font(path, SF2_LIMIT)?;
    load_into(song, path, &bytes, &sample_dir(path, &bytes))
}

/// The largest SoundFont read: the big orchestral ones are about 1 GB.
const SF2_LIMIT: u64 = 2 << 30;

/// A SoundFont's bytes, refused past `limit` before any is read (#1098), and when its first
/// bytes say it is no SoundFont.
fn read_font(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut head = [0u8; 12];
    let open = std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head));
    open.map_err(|e| format!("{}: {e}", path.display()))?;
    if &head[..4] != b"RIFF" || &head[8..] != b"sfbk" {
        return Err(format!("{}: not a SoundFont", path.display()));
    }
    crate::files::read_bytes_limited(path, limit, "too big for a SoundFont")
}

fn load_into(song: &mut Song, path: &Path, bytes: &[u8], dir: &Path) -> Result<(Device, Vec<String>), String> {
    load_up_to(song, path, bytes, dir, craft_sf2::MAX_POOL_FRAMES)
}

/// What the zones of a font say that craft-sf2 passes over and a Multi Sampler hasn't, in words: a pitch that
/// follows the keys otherwise than by semitones (scaleTuning), and zones that cut each other off
/// (exclusiveClass) (#1781). Found in the font's generator lists, of four bytes each: which, and how much.
/// Those are the lists of all its presets, and the words say so where there are `more` than the one loaded
/// (#1881).
fn left_by_the_reader(bytes: &[u8], more: bool) -> Vec<String> {
    let word = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    let size = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (mut scaled, mut exclusive) = (false, false);
    // (the lists stand in `LIST pdta`, among the font's three lists)
    let mut at = 12;
    while let (Some(id), Some(len)) = (bytes.get(at..at + 4), size(at + 4)) {
        let end = (at + 8).saturating_add(len).min(bytes.len());
        if id == b"LIST" && bytes.get(at + 8..at + 12) == Some(b"pdta") {
            let mut k = at + 12;
            while let (Some(id), Some(len)) = (bytes.get(k..k + 4), size(k + 4)) {
                let to = (k + 8).saturating_add(len).min(end);
                if matches!(id, b"igen" | b"pgen") {
                    for g in bytes[(k + 8).min(to)..to].as_chunks::<4>().0 {
                        scaled |= word(&g[..2]) == 56 && word(&g[2..]) != if id == b"igen" { 100 } else { 0 };
                        exclusive |= word(&g[..2]) == 57 && word(&g[2..]) != 0;
                    }
                }
                k = (k + 8).saturating_add(len).saturating_add(len % 2);
            }
        }
        at = (at + 8).saturating_add(len).saturating_add(len % 2);
    }
    let some = if more { "some zones in this file, maybe of another preset," } else { "some of its zones" };
    let mut out = vec![];
    if scaled {
        out.push(format!("{some} don't follow the keys by semitones, as AbleCraft's do"));
    }
    if exclusive {
        out.push(format!("{some} cut each other off (an open and a closed hi-hat), which AbleCraft's don't"));
    }
    out
}

/// `load_into`, `most` the frames of samples the reader takes: it says nothing of a font with more.
fn load_up_to(song: &mut Song, path: &Path, bytes: &[u8], dir: &Path, most: usize) -> Result<(Device, Vec<String>), String> {
    let font = craft_sf2::read(bytes).map_err(|e| format!("{}: not a SoundFont ({e})", path.display()))?;
    let preset = font.presets.iter().find(|p| !p.regions.is_empty()).ok_or_else(|| format!("{}: no playable presets in it", path.display()))?;
    let mut dev = song.device("multi_sampler").ok_or("no Multi Sampler device")?;
    let file_name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    dev.preset = if preset.name.trim().is_empty() { file_name } else { preset.name.trim().to_string() };
    let mut notes = vec![];
    // (its zones past that went without a word - #1533)
    if font.pool.len() >= most {
        notes.push(format!("{} is too big to load whole: only its first {} MB of samples were, and keys that play what comes after are silent or cut short", path.display(), (most * 2) >> 20));
    }
    if font.presets.len() > 1 {
        notes.push(format!("{} has {} presets; its first, {}, was loaded", path.display(), font.presets.len(), dev.preset));
    }
    notes.extend(left_by_the_reader(bytes, font.presets.len() > 1).into_iter().map(|what| format!("{}: {what}", path.display())));
    // each stretch of the pool once, as a 32-bit float WAV at its recorded rate
    let mut written: HashMap<(usize, usize, u32), String> = HashMap::new();
    let mut envelopes = vec![];
    // (what a font may write: four times its sample pool, or a minute at 48 kHz for a small
    // one - regions built to cover the whole pool again and again would fill the disk)
    let budget = sf2_write_budget(font.pool.len());
    let mut spent = 0usize;
    for r in preset.regions.iter().take(MAX_REGIONS) {
        let (s, e) = (r.span.0.min(font.pool.len()), r.span.1.min(font.pool.len()));
        if e <= s + 1 {
            continue;
        }
        let key = (s, e, r.sample_rate);
        let file = match written.get(&key) {
            Some(f) => f.clone(),
            None => {
                spent = spent.saturating_add(e - s);
                if spent > budget {
                    notes.push(format!("{}: its regions would write far more sound than the font holds, so the rest were left out", path.display()));
                    break;
                }
                // (the rate in the name too: two stretches differing only in rate are two files)
                let base = format!("{} {s}-{e} {}", dev.preset.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>().trim(), r.sample_rate);
                // (the folder is this font's alone: a stretch written by an earlier load is the
                // same, and isn't written again. One with other bytes - a hash shared by two
                // fonts - is left for the Sets that use it, and this one gets a name of its own
                // - #508)
                let buf = craft_audio::AudioBuffer { sample_rate: r.sample_rate.max(1), channels: vec![font.pool[s..e].to_vec()] };
                let wav = craft_audio::encode(&buf, &craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Wav).with_bit_depth(craft_audio::BitDepth::Float32)).map_err(|e| e.to_string())?;
                let mut n = 1;
                let f = loop {
                    let f = dir.join(if n == 1 { format!("{base}.wav") } else { format!("{base} ({n}).wav") });
                    match std::fs::read(&f) {
                        Ok(old) if old == wav => break f,
                        Ok(_) if n < 100 => n += 1,
                        _ => {
                            crate::files::write_atomic(&f, &wav)?;
                            break f;
                        }
                    }
                };
                let f = f.to_string_lossy().to_string();
                written.insert(key, f.clone());
                f
            }
        };
        let data = crate::model::load_audio(&file).ok();
        let root = r.root.round().clamp(0.0, 127.0);
        // the loop: up to its end, back to its start (frames from the stretch's start)
        let (end, loop_start) = match r.looped {
            Some((ls, le)) if le > ls && ls >= s && le <= e => (le - s, ls - s),
            _ => (0, 0),
        };
        dev.zones.push(Zone {
            key_lo: r.keys.0.min(r.keys.1),
            key_hi: r.keys.1.max(r.keys.0),
            vel_lo: r.velocities.0.clamp(1, 127),
            vel_hi: r.velocities.1.clamp(1, 127),
            // (a root of 60.3 plays the sample 30 cents low at key 60)
            tune: -(r.root - root) * 100.0,
            gain_db: 20.0 * r.gain.max(1e-6).log10(),
            pan: r.pan.clamp(-1.0, 1.0),
            looped: r.looped.is_some() && end > 0,
            end,
            loop_start,
            ..Zone::whole(AudioRef { path: file, data }, root as u8)
        });
        let e = &r.envelope;
        envelopes.push(((r.keys.0.min(r.keys.1), r.keys.1.max(r.keys.0)), [e.attack, e.decay, e.sustain, e.release]));
    }
    if dev.zones.is_empty() {
        return Err(format!("{}: its first preset plays no samples", path.display()));
    }
    if preset.regions.len() > MAX_REGIONS {
        notes.push(format!("only its first {MAX_REGIONS} of {} zones were loaded", preset.regions.len()));
    }
    // (its decay and sustain too: a piano's short loops rang on at full level like an organ -
    // #1101; the format's decay falls by 100 dB in its time)
    crate::sfz::set_envelope(&mut dev, &envelopes, 11.5, 30.0);
    Ok((dev, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font with a file name as long as they get has a folder for its samples (#1600).
    #[test]
    fn a_long_named_fonts_folder_can_be_made() {
        for name in ["n".repeat(245), "\u{97f3}".repeat(80)] {
            let d = sample_dir(Path::new(&format!("{name}.sf2")), b"font");
            let folder = d.file_name().unwrap().to_string_lossy().into_owned();
            assert!(folder.len() < 200 && folder.ends_with(&format!("{:016x}", content_hash(b"font"))), "{folder}");
        }
    }

    /// A file past the size limit, or one that is no SoundFont, isn't read (#1098); a font's
    /// decay to silence is taken over (#1101).
    #[test]
    fn a_font_is_checked_first_and_its_decay_kept() {
        use craft_sf2::fixture::{Sample, range};
        let dir = crate::test_dir::TestDir::new("sf2-1098");
        // (generator 36: the volume envelope's decay in timecents, 3,986 is about 10 s; 37: its
        // sustain in tenths of a dB down)
        let bytes = craft_sf2::fixture::build(&[Sample { data: vec![8_000; 4_000], rate: 44_100, pitch: 60, gens: vec![(43, range(0, 127)), (36, 3_986), (37, 1_000)] }], &[], 1);
        let p = dir.join("piano.sf2");
        std::fs::write(&p, &bytes).unwrap();
        assert!(read_font(&p, 1_000).unwrap_err().contains("too big"));
        assert_eq!(read_font(&p, SF2_LIMIT).unwrap(), bytes);
        let not = dir.join("not.sf2");
        std::fs::write(&not, vec![0u8; 4_096]).unwrap();
        assert!(read_font(&not, SF2_LIMIT).unwrap_err().contains("not a SoundFont"));
        let (d, _) = load_into(&mut Song::empty(), &p, &bytes, &dir.join("out")).unwrap();
        let get = |id: &str| d.get(id).unwrap();
        assert!(get("sustain") < 0.1, "{}", get("sustain"));
        assert!((get("decay") - 10_000.0 / 11.5).abs() < 20.0, "{}", get("decay"));
    }

    /// A font with more samples than the reader takes says that the rest is missing (#1533).
    #[test]
    fn a_font_too_big_to_load_whole_says_so() {
        use craft_sf2::fixture::{Sample, range};
        let bytes = craft_sf2::fixture::build(&[Sample { data: vec![8_000; 4_000], rate: 44_100, pitch: 60, gens: vec![(43, range(0, 127))] }], &[], 1);
        let held = craft_sf2::read(&bytes).unwrap().pool.len();
        let dir = crate::test_dir::TestDir::new("sf2-1533");
        let said = |most: usize| load_up_to(&mut Song::empty(), Path::new("Big.sf2"), &bytes, &dir, most).unwrap().1;
        assert!(said(held).iter().any(|n| n.contains("Big.sf2 is too big to load whole")), "{:?}", said(held));
        assert!(said(held + 1).is_empty());
        // (what the app calls knows the reader's own limit)
        assert!(load_into(&mut Song::empty(), Path::new("Big.sf2"), &bytes, &dir).unwrap().1.is_empty());
        let text = crate::test_dir::repo_text("src/sf2.rs").expect("this file");
        assert!(text.contains(concat!("load_up_to(song, path, bytes, dir, craft_sf2::", "MAX_POOL_FRAMES)")));
    }

    /// Zones that keep one pitch over the keys, and zones that cut each other off, are said (#1781); the usual
    /// values of both aren't.
    #[test]
    fn what_the_reader_passes_over_is_said() {
        use craft_sf2::fixture::{Sample, range};
        let said = |gens: Vec<(u16, i16)>| {
            let gens = gens.into_iter().chain([(43, range(0, 127))]).collect();
            let bytes = craft_sf2::fixture::build(&[Sample { data: vec![8_000; 400], rate: 44_100, pitch: 60, gens }], &[], 1);
            let dir = crate::test_dir::TestDir::new("sf2-1781");
            let notes = load_into(&mut Song::empty(), Path::new("Drums.sf2"), &bytes, &dir).unwrap().1;
            (notes.iter().any(|n| n.contains("don't follow the keys")), notes.iter().any(|n| n.contains("cut each other off")), notes.len())
        };
        assert_eq!(said(vec![]), (false, false, 0));
        assert_eq!(said(vec![(56, 100), (57, 0)]), (false, false, 0));
        assert_eq!(said(vec![(56, 0)]), (true, false, 1));
        assert_eq!(said(vec![(57, 3)]), (false, true, 1));
        // (with more presets than the one loaded, they may be another's: both notices say so - #1881)
        let sample = || Sample { data: vec![8_000; 400], rate: 44_100, pitch: 60, gens: vec![(43, range(0, 127)), (56, 0), (57, 3)] };
        let notes = |bytes: &[u8]| {
            let dir = crate::test_dir::TestDir::new("sf2-1881");
            let all = load_into(&mut Song::empty(), Path::new("Kit.sf2"), bytes, &dir).unwrap().1;
            let about = |words: &str| all.iter().filter(|n| n.contains(words)).count();
            (about("of its zones"), about("some zones in this file, maybe of another preset,"), about("has 2 presets"))
        };
        let mut two = craft_sf2::fixture::build(&[sample()], &[], 2);
        assert_eq!(notes(&two), (2, 0, 0));
        // (a second preset in the list of them, 38 bytes each: it has the second of the two zones)
        let find = |b: &[u8], what: &[u8]| b.windows(4).position(|w| w == what).unwrap();
        let (list, heads) = (find(&two, b"pdta"), find(&two, b"phdr"));
        let mut head = two[heads + 8..heads + 46].to_vec();
        (head[20], head[24]) = (6, 1);
        for size in [4, list - 4, heads + 4] {
            let now = u32::from_le_bytes(two[size..size + 4].try_into().unwrap()) + 38;
            two[size..size + 4].copy_from_slice(&now.to_le_bytes());
        }
        two.splice(heads + 46..heads + 46, head);
        assert_eq!(notes(&two), (0, 2, 1));
        // (a file cut anywhere is no trouble)
        let bytes = craft_sf2::fixture::build(&[Sample { data: vec![8_000; 40], rate: 44_100, pitch: 60, gens: vec![(56, 0)] }], &[], 1);
        for n in 0..bytes.len() {
            left_by_the_reader(&bytes[..n], false);
        }
    }

    /// Two fonts of one name get folders of their own; the same font, the same folder (#41).
    #[test]
    fn fonts_of_one_name_keep_their_own_samples() {
        let p = Path::new("Piano.sf2");
        assert_ne!(sample_dir(p, b"one font"), sample_dir(p, b"another"));
        assert_eq!(sample_dir(p, b"one font"), sample_dir(p, b"one font"));
        assert_ne!(sample_dir(Path::new("Piano?.sf2"), b"x"), sample_dir(Path::new("Piano_.sf2"), b"y"));
    }

    /// A SoundFont that craft-sf2 builds for its own tests (one preset, its zones and a sustain
    /// loop) becomes a Multi Sampler whose zones play what the regions say.
    #[test]
    fn a_soundfont_becomes_zones() {
        use craft_sf2::fixture::{Sample, range};
        // (generators: 43 key range, 54 sample modes - 1 loops while held)
        let tone = |n: usize, f: f32| (0..n).map(|i| ((i as f32 * f).sin() * 12000.0) as i16).collect::<Vec<i16>>();
        let low = Sample { data: tone(2000, 0.05), rate: 22_050, pitch: 48, gens: vec![(43, range(0, 59)), (54, 1)] };
        let high = Sample { data: tone(1500, 0.11), rate: 44_100, pitch: 72, gens: vec![(43, range(60, 127))] };
        let bytes = craft_sf2::fixture::build(&[low, high], &[], 1);
        let font = craft_sf2::read(&bytes).unwrap();
        let preset = font.presets.iter().find(|p| !p.regions.is_empty()).expect("the fixture has a preset");
        let dir = crate::test_dir::TestDir::new("sf2");
        let mut song = Song::default_set_with(1);
        let (dev, _) = load_into(&mut song, Path::new("Test.sf2"), &bytes, &dir).unwrap();
        assert_eq!(dev.kind, "multi_sampler");
        assert_eq!(dev.zones.len(), preset.regions.len().min(MAX_REGIONS));
        for (z, r) in dev.zones.iter().zip(&preset.regions) {
            assert_eq!((z.key_lo, z.key_hi), r.keys);
            assert!(z.sample.data.as_ref().is_some_and(|a| a.frames() == r.span.1 - r.span.0), "each zone's sound is its stretch of the pool");
            assert!(((z.root as f32 - z.tune / 100.0) - r.root).abs() < 1e-3, "root and tuning together give the region's root");
            assert_eq!(z.looped, r.looped.is_some());
        }
        assert!(craft_sf2::read(b"RIFF....nope").is_err());
    }

    /// Two regions over the same stretch at different rates are written to two files, each at
    /// its rate (#239). (A rate below 8 kHz is still read back as 8 kHz: #479.)
    #[test]
    fn two_rates_of_one_stretch_are_two_files() {
        use craft_sf2::fixture::{Sample, range};
        let tone: Vec<i16> = (0..400).map(|i| ((i as f32 * 0.07).sin() * 12000.0) as i16).collect();
        // (the second zone's sample is moved back by its offsets onto the first one's stretch:
        // 400 frames and the 46 of silence after each sample)
        let a = Sample { data: tone.clone(), rate: 22_050, pitch: 60, gens: vec![(43, range(0, 63))] };
        let b = Sample { data: tone, rate: 44_100, pitch: 60, gens: vec![(43, range(64, 127)), (0, -446), (1, -446)] };
        let bytes = craft_sf2::fixture::build(&[a, b], &[], 1);
        let font = craft_sf2::read(&bytes).unwrap();
        let spans: Vec<_> = font.presets[0].regions.iter().map(|r| r.span).collect();
        assert!(spans.len() == 2 && spans[0] == spans[1], "one stretch: {spans:?}");
        let dir = crate::test_dir::TestDir::new("sf2-rate");
        let mut song = Song::default_set_with(1);
        let (dev, _) = load_into(&mut song, Path::new("Rates.sf2"), &bytes, &dir).unwrap();
        assert_eq!(dev.zones.len(), 2);
        let rate = |k: usize| dev.zones[k].sample.data.as_ref().unwrap().sr;
        assert_eq!(rate(0), 22_050.0);
        assert_eq!(rate(1), 44_100.0);
        assert_ne!(dev.zones[0].sample.path, dev.zones[1].sample.path, "one file per rate");
    }

    /// Two fonts whose samples land in one folder (a hash they share) each keep their own
    /// sounds: the second never plays, nor writes over, the first one's file (#508).
    #[test]
    fn a_folder_shared_by_two_fonts_keeps_both_sounds() {
        use craft_sf2::fixture::{Sample, range};
        let font = |f: f32| {
            let tone: Vec<i16> = (0..500).map(|i| ((i as f32 * f).sin() * 12000.0) as i16).collect();
            craft_sf2::fixture::build(&[Sample { data: tone, rate: 44_100, pitch: 60, gens: vec![(43, range(0, 127))] }], &[], 1)
        };
        let (a, b) = (font(0.05), font(0.13));
        let dir = crate::test_dir::TestDir::new("sf2-shared");
        let mut song = Song::default_set_with(1);
        let (da, _) = load_into(&mut song, Path::new("Same.sf2"), &a, &dir).unwrap();
        let first = std::fs::read(&da.zones[0].sample.path).unwrap();
        let (db, _) = load_into(&mut song, Path::new("Same.sf2"), &b, &dir).unwrap();
        assert_ne!(da.zones[0].sample.path, db.zones[0].sample.path, "a file of its own");
        assert_eq!(std::fs::read(&da.zones[0].sample.path).unwrap(), first, "the first one's file is untouched");
        // (the same font again reuses its own file)
        let (db2, _) = load_into(&mut song, Path::new("Same.sf2"), &b, &dir).unwrap();
        assert_eq!(db2.zones[0].sample.path, db.zones[0].sample.path);
    }

    /// Regions that each cover the whole pool again write only so much before the rest are left
    /// out, with a note: a small hostile font can't fill the disk (#42).
    #[test]
    fn a_font_writes_only_so_much() {
        use craft_sf2::fixture::Sample;
        let big: Vec<i16> = (0..30_000).map(|i| ((i as f32 * 0.03).sin() * 9000.0) as i16).collect();
        let mut samples = vec![Sample { data: big, rate: 44_100, pitch: 60, gens: vec![] }];
        // each later zone reaches back to the start of the pool: a new stretch of it, every time
        for _ in 0..200 {
            samples.push(Sample { data: vec![0; 4], rate: 44_100, pitch: 60, gens: vec![(4, -100)] });
        }
        let bytes = craft_sf2::fixture::build(&samples, &[], 1);
        let dir = crate::test_dir::TestDir::new("sf2-budget");
        let mut song = Song::default_set_with(1);
        let (dev, notes) = load_into(&mut song, Path::new("Hostile.sf2"), &bytes, &dir).unwrap();
        let written: u64 = std::fs::read_dir(&dir).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0);
        assert!(dev.zones.len() < 201, "the rest left out: {} zones", dev.zones.len());
        assert!(notes.iter().any(|n| n.contains("left out")), "{notes:?}");
        assert!(written <= (sf2_write_budget(30_000 + 800) as u64 + 30_000) * 4 + 64 * 1024, "{written} bytes written");
    }
}
