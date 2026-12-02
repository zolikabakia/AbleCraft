//! SoundFonts (.sf2) as Multi Samplers, read by craft-libs' `craft-sf2` (its bounded reader of
//! the published SoundFont 2 format resolves the preset and instrument zones). The first preset
//! (the lowest bank and program) becomes one Multi Sampler: a zone per region, with its keys,
//! velocities, root and fine tuning, level, pan and sustain loop. Each region's stretch of the
//! sample pool is written once as a WAV file in AbleCraft's own folder (SoundFonts/<name>), so a
//! saved Set finds its zones' sounds like any other sample's.
//!
//! What a SoundFont has that a zone has no place for is left out: its filter, its LFOs and its
//! modulation envelope (and craft-sf2 already leaves out modulators). Each zone's volume
//! envelope folds into the device's one Attack and Release (the longest of them).

use crate::model::{AudioRef, Device, Song, Zone};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Most zones made from one preset.
const MAX_REGIONS: usize = 512;

/// Whether a file is a SoundFont.
pub fn is_sf2(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sf2"))
}

/// Where a SoundFont's samples are written: AbleCraft's folder, SoundFonts/<file name>.
fn sample_dir(path: &Path) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "SoundFont".into());
    let safe: String = stem.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    crate::prefs::app_dir().join("SoundFonts").join(safe)
}

/// Builds the SoundFont at `path` as one Multi Sampler. Returns it and notes on what was left out.
pub fn load(song: &mut Song, path: &Path) -> Result<(Device, Vec<String>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    load_into(song, path, &bytes, &sample_dir(path))
}

fn load_into(song: &mut Song, path: &Path, bytes: &[u8], dir: &Path) -> Result<(Device, Vec<String>), String> {
    let font = craft_sf2::read(bytes).map_err(|e| format!("{}: not a SoundFont ({e})", path.display()))?;
    let preset = font.presets.iter().find(|p| !p.regions.is_empty()).ok_or_else(|| format!("{}: no playable presets in it", path.display()))?;
    let mut dev = song.device("multi_sampler").ok_or("no Multi Sampler device")?;
    let file_name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    dev.preset = if preset.name.trim().is_empty() { file_name } else { preset.name.trim().to_string() };
    let mut notes = vec![];
    if font.presets.len() > 1 {
        notes.push(format!("{} has {} presets; its first, {}, was loaded", path.display(), font.presets.len(), dev.preset));
    }
    // each stretch of the pool once, as a 32-bit float WAV at its recorded rate
    let mut written: HashMap<(usize, usize, u32), String> = HashMap::new();
    let (mut attack, mut release) = (0f32, 0f32);
    for r in preset.regions.iter().take(MAX_REGIONS) {
        let (s, e) = (r.span.0.min(font.pool.len()), r.span.1.min(font.pool.len()));
        if e <= s + 1 {
            continue;
        }
        let key = (s, e, r.sample_rate);
        let file = match written.get(&key) {
            Some(f) => f.clone(),
            None => {
                let f = dir.join(format!("{} {s}-{e}.wav", dev.preset.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>().trim()));
                let buf = craft_audio::AudioBuffer { sample_rate: r.sample_rate.max(8000), channels: vec![font.pool[s..e].to_vec()] };
                let wav = craft_audio::encode(&buf, &craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Wav).with_bit_depth(craft_audio::BitDepth::Float32)).map_err(|e| e.to_string())?;
                crate::files::write_atomic(&f, wav)?;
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
        attack = attack.max(r.envelope.attack);
        release = release.max(r.envelope.release);
    }
    if dev.zones.is_empty() {
        return Err(format!("{}: its first preset plays no samples", path.display()));
    }
    if preset.regions.len() > MAX_REGIONS {
        notes.push(format!("only its first {MAX_REGIONS} of {} zones were loaded", preset.regions.len()));
    }
    dev.set("attack", (attack * 1000.0).clamp(0.1, 5000.0));
    dev.set("release", (release * 1000.0).clamp(1.0, 10000.0).max(30.0));
    Ok((dev, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let dir = std::env::temp_dir().join(format!("ablecraft-sf2-{}", std::process::id()));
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
}
