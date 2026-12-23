//! Golden sound test: what every built-in device makes of a fixed input (effects) or a fixed
//! note (instruments), at its default settings and with every control moved, compared with
//! `tests/golden/devices.json`. It was recorded from the code before AbleCraft's audio maths moved
//! to craft-libs (the FFT and the filter designs), so it shows whether - and how much - a device's
//! sound changed. `docs/AUDIO-MATHS.md` lists what changed and why.
//!
//! Record again (only on purpose, after checking the differences):
//! `ABLECRAFT_WRITE_GOLDEN=1 cargo test golden`; only some devices (a device moved onto craft-libs,
//! the rest kept as recorded): `ABLECRAFT_WRITE_GOLDEN_ONLY=phaser,chorus cargo test golden`. Print
//! every device's difference: `ABLECRAFT_GOLDEN_REPORT=1 cargo test golden -- --nocapture`. Compare
//! a device moved onto craft-libs with the one it replaced (level, largest difference, peaks, steps,
//! NaN): `cargo test move_report -- --ignored --nocapture` (`move_report` names the pairs).

use soundcraft_dsp::Transport;
use std::collections::BTreeMap;

const SR: f32 = 48000.0;
const FRAMES: usize = 8192;
const BLOCK: usize = 256;
/// One summary value per this many frames.
const BIN: usize = 128;

/// The fixed test input: a click, a 220 Hz tone, a slow sweep and noise, a little different on
/// each side.
fn input() -> [Vec<f32>; 2] {
    let mut rng = crate::dsp_common::Rng(0x1234_5678);
    let mut l = vec![0.0f32; FRAMES];
    let mut r = vec![0.0f32; FRAMES];
    for i in 0..FRAMES {
        let noise = (rng.next() - 0.5) * 0.2;
        let t = i as f32 / SR;
        let tone = (std::f32::consts::TAU * 220.0 * t).sin() * 0.3;
        let sweep = (std::f32::consts::TAU * (100.0 + 4000.0 * t) * t).sin() * 0.2;
        let click = if i == 0 || i == 4096 { 0.9 } else { 0.0 };
        l[i] = tone + sweep + noise + click;
        r[i] = tone * 0.7 - sweep + noise * 0.5 + click;
    }
    [l, r]
}

/// The sample the sample-based instruments play: a fixed half second, a decaying 220 Hz tone with
/// a little of its octave, different on each side. They played nothing before - no sample - so
/// their runs were all silence and checked nothing (#89).
fn test_sample() -> std::sync::Arc<dyn soundcraft_dsp::SampleSource> {
    let n = (SR * 0.5) as usize;
    let ch = |k: f32| (0..n).map(|i| {
        let t = i as f32 / SR;
        ((std::f32::consts::TAU * 220.0 * t).sin() + k * (std::f32::consts::TAU * 440.0 * t).sin()) * 0.4 * (-t * 4.0).exp()
    }).collect::<Vec<f32>>();
    std::sync::Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: SR, channels: vec![ch(0.3), ch(0.5)] })
}

/// The note an instrument plays: a drum's kick (36) for the drum instruments - they play
/// nothing on C3 - else C3.
fn note_for(kind: &str) -> u8 {
    if matches!(kind, "drum_kit" | "drum_synth") { 36 } else { 60 }
}

/// Devices with no sound of their own (MIDI effects, modulators, an empty rack, stand-ins for
/// outside gear): their runs are the input passed along, so they aren't counted as checked.
fn passes_sound_along(kind: &str) -> bool {
    crate::fx::is_midi_fx(kind) || crate::fx::is_modulator(kind) || kind == "rack" || kind.starts_with("ext_")
        // (meters, and the Surround Panner, which the engine does itself on its own outputs)
        || matches!(kind, "spectrum" | "tuner" | "surround_panner")
}

/// Settings a run needs to hear what a device does in the test's 0.17 s (after the moved ones):
/// Stutter Repeat repeating from the start, the gate closing on the test input, the Sampler's key
/// and velocity range taking the note the moved settings put outside it (#181).
fn acting(kind: &str) -> &'static [(&'static str, f32)] {
    match kind {
        // (a 1/32 slice repeated each 1/16, at the fast tempo below: a repeat within 0.17 s)
        "beat_repeat" => &[("interval", 1.0), ("grid", 0.0), ("offset", 0.0), ("chance", 100.0)],
        "expander_gate" => &[("threshold", -3.0), ("hold", 0.0)],
        "sampler" => &[("key_low", 0.0), ("key_high", 127.0), ("vel_low", 1.0), ("vel_high", 127.0)],
        _ => &[],
    }
}

/// Plays one device: effects get the test input, instruments a note (velocity 100, see
/// `note_for`) that is let go halfway, the sample instruments with `test_sample` loaded.
/// Returns the two output channels.
fn render(kind: &str, moved: bool) -> Option<[Vec<f32>; 2]> {
    render_with(crate::fx::create(kind)?, kind, moved)
}

/// `render` with the device `p` (of kind `kind`) given.
fn render_with(mut p: Box<dyn soundcraft_dsp::Plugin>, kind: &str, moved: bool) -> Option<[Vec<f32>; 2]> {
    let info = p.info();
    p.prepare(SR, BLOCK, 2);
    if info.is_instrument {
        if kind == "drum_kit" {
            p.set_param("target_pad", note_for(kind) as f32);
        }
        p.set_sample(Some(test_sample()));
    }
    let note = note_for(kind);
    if moved {
        for (k, pi) in info.params.iter().enumerate() {
            // every control moved to its own spot, not the same fraction for all
            let frac = [0.3f32, 0.7, 0.55, 0.15, 0.85][k % 5];
            let v = if pi.choices.is_empty() { pi.min + (pi.max - pi.min) * frac } else { ((pi.choices.len() - 1) as f32 * frac).round() };
            p.set_param(pi.id, v);
        }
    }
    for (k, v) in acting(kind) {
        p.set_param(k, *v);
    }
    let tempo = if kind == "beat_repeat" { 480.0 } else { 120.0 };
    let tr = Transport { playing: true, tempo, numerator: 4, denominator: 4, ..Default::default() };
    let inp = input();
    let mut out = [vec![0.0f32; FRAMES], vec![0.0f32; FRAMES]];
    let mut pos = 0;
    while pos < FRAMES {
        let n = BLOCK.min(FRAMES - pos);
        let mut t = tr;
        t.samples = pos as i64;
        t.seconds = pos as f64 / SR as f64;
        t.quarters = t.seconds * tempo / 60.0;
        p.set_transport(&t);
        if info.is_instrument {
            if pos == 0 {
                p.note_on(0, note, 100);
            }
            if pos == FRAMES / 2 {
                p.note_off(0, note);
            }
        }
        let mut io: Vec<Vec<f32>> = (0..2).map(|c| if info.is_instrument { vec![0.0; n] } else { inp[c][pos..pos + n].to_vec() }).collect();
        p.process(&mut io, n);
        for c in 0..2 {
            out[c][pos..pos + n].copy_from_slice(&io[c][..n]);
        }
        pos += n;
    }
    Some(out)
}

/// The summary kept per run: for each channel and each `BIN` frames, the mean and the RMS (the
/// mean catches a change in shape or polarity, the RMS a change in level), then the first 64
/// samples exactly (filter coefficients show there first).
fn summary(out: &[Vec<f32>; 2]) -> Vec<f32> {
    let mut v = Vec::new();
    for ch in out {
        for b in ch.chunks(BIN) {
            let n = b.len() as f32;
            v.push(b.iter().sum::<f32>() / n);
            v.push((b.iter().map(|x| x * x).sum::<f32>() / n).sqrt());
        }
        v.extend_from_slice(&ch[..64]);
    }
    v
}

fn kinds() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = crate::fx::all_devices().iter().map(|i| i.id).collect();
    v.extend(crate::fx::NOT_OFFERED);
    v.sort();
    v.dedup();
    v
}

/// Runs left out of the recording on purpose: each one doesn't play the same twice (it uses
/// chance) or plays nothing to compare. Any other device missing from it fails (#182).
const NOT_RECORDED: &[&str] = &[];

/// Runs of sound devices allowed to come out silent or as the input, each for its reason: these
/// leave the sound as it is at their defaults (a flat EQ, 0 dB, no delay, the Looper stopped);
/// their moved runs are checked.
const MAY_CHECK_NOTHING: &[&str] = &["channel_eq", "channel_strip", "eq_1band", "eq_7band", "erode", "gain", "looper", "time_align", "time_shift", "transient", "trim"];

/// What a device that only passes the input along would be recorded as.
fn passed_along() -> Vec<f32> {
    summary(&input())
}

fn golden_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/devices.json")
}

/// Every device's summaries, the ones that play the same twice in a row only (a device that
/// uses chance - a random LFO, humanize - would make the test flaky).
fn record() -> BTreeMap<String, Vec<f32>> {
    let mut m = BTreeMap::new();
    for kind in kinds() {
        for moved in [false, true] {
            let (Some(a), Some(b)) = (render(kind, moved), render(kind, moved)) else { continue };
            if a != b || a.iter().flatten().any(|x| !x.is_finite()) {
                continue;
            }
            m.insert(format!("{kind}{}", if moved { "@moved" } else { "" }), summary(&a));
        }
    }
    m
}

/// Re-record the golden data instead of checking it: only with `ABLECRAFT_WRITE_GOLDEN=1`
/// exactly (any value did, `0` or empty too, and a changed sound was recorded as right - #91).
fn writing_golden() -> bool {
    let on = write_flag(std::env::var("ABLECRAFT_WRITE_GOLDEN").ok().as_deref());
    if on {
        eprintln!("ABLECRAFT_WRITE_GOLDEN=1: recording the golden data from this build, not checking it");
    }
    on
}

/// Whether a value of ABLECRAFT_WRITE_GOLDEN asks to re-record: only "1" does (#91).
fn write_flag(v: Option<&str>) -> bool {
    v == Some("1")
}

/// The largest difference between two summaries, relative to the recorded one's largest value;
/// infinite when a value isn't a number (`max` drops NaN, so it passed - #180).
fn difference(old: &[f32], new: &[f32]) -> f32 {
    if old.len() != new.len() || new.iter().chain(old).any(|x| !x.is_finite()) {
        return f32::INFINITY;
    }
    let peak = old.iter().fold(0f32, |m, x| m.max(x.abs())).max(1e-6);
    old.iter().zip(new).fold(0f32, |m, (a, b)| m.max((a - b).abs())) / peak
}

/// The largest level change, in dB, of the RMS entries `rms` (indexes into both summaries)
/// whose recorded level is above -100 dB of the recording's loudest: a quiet channel or a tail
/// that changes stands out here, though it stays far under the peak-relative limit.
fn level_change_db(old: &[f32], new: &[f32], rms: impl Iterator<Item = usize>) -> f32 {
    if old.len() != new.len() || new.iter().chain(old).any(|x| !x.is_finite()) {
        return f32::INFINITY;
    }
    let peak = old.iter().fold(0f32, |m, x| m.max(x.abs())).max(1e-6);
    let floor = peak * 1e-5;
    let mut worst = 0f32;
    for i in rms {
        let (a, b) = (old[i].abs(), new[i].abs());
        if a > floor {
            worst = worst.max((20.0 * (b.max(1e-12) / a).log10()).abs());
        }
    }
    worst
}

/// The RMS entries of a device summary (`summary`): per channel, each bin's mean then RMS,
/// then 64 samples.
fn device_rms(len: usize) -> impl Iterator<Item = usize> {
    let bins = (len / 2).saturating_sub(64) / 2;
    let per = 2 * bins + 64;
    (0..2).flat_map(move |c| (0..bins).map(move |b| c * per + 2 * b + 1))
}

/// The runs among `runs` that would check nothing: an instrument that stays silent, or a device
/// with sound of its own that only passes the input along (#89, #181). Refused whenever a
/// recording is made, of every device or of some only: the partial re-record wrote them unchecked
/// (#980).
fn checking_nothing<'a>(runs: impl Iterator<Item = (&'a String, &'a Vec<f32>)>) -> Vec<String> {
    runs.filter(|(k, v)| {
        let kind = k.trim_end_matches("@moved");
        !passes_sound_along(kind) && !MAY_CHECK_NOTHING.contains(&k.as_str()) && (v.iter().all(|x| *x == 0.0) || **v == passed_along())
    })
    .map(|(k, _)| k.clone())
    .collect()
}

/// The devices named in `only` (comma-separated kinds) recorded again in `old` from `now`, both
/// runs each - refused, with nothing changed, when one doesn't play or would check nothing.
fn record_only(old: &mut BTreeMap<String, Vec<f32>>, now: &BTreeMap<String, Vec<f32>>, only: &str) -> Result<(), String> {
    let mut new = BTreeMap::new();
    for kind in only.split(',').map(str::trim).filter(|k| !k.is_empty()) {
        for k in [kind.to_string(), format!("{kind}@moved")] {
            match now.get(&k) {
                Some(v) => {
                    new.insert(k, v.clone());
                }
                None => return Err(format!("{k} doesn't play: nothing to record")),
            }
        }
    }
    let empty = checking_nothing(new.iter());
    if !empty.is_empty() {
        return Err(format!("runs that would check nothing (silent, or the input as it came): {empty:?}"));
    }
    old.extend(new);
    Ok(())
}

#[test]
fn every_device_sounds_as_recorded() {
    let now = record();
    if writing_golden() {
        // (nothing recorded that checks nothing - `checking_nothing`)
        let empty = checking_nothing(now.iter());
        assert!(empty.is_empty(), "runs that would check nothing (silent, or the input as it came): {empty:?}");
        let text = serde_json::to_string(&now).unwrap();
        std::fs::create_dir_all(golden_path().parent().unwrap()).unwrap();
        std::fs::write(golden_path(), text).unwrap();
        return;
    }
    let Ok(text) = std::fs::read_to_string(golden_path()) else { panic!("{} is missing", golden_path().display()) };
    let mut old: BTreeMap<String, Vec<f32>> = serde_json::from_str(&text).unwrap();
    // (only the devices named recorded again: a device moved onto craft-libs, the rest as they were)
    if let Some(only) = std::env::var_os("ABLECRAFT_WRITE_GOLDEN_ONLY") {
        if let Err(e) = record_only(&mut old, &now, &only.to_string_lossy()) {
            panic!("{e}");
        }
        std::fs::write(golden_path(), serde_json::to_string(&old).unwrap()).unwrap();
        return;
    }
    // (counting only the devices with sound of their own - #181)
    let sounding = old.keys().filter(|k| !passes_sound_along(k.trim_end_matches("@moved"))).count();
    assert!(sounding > 150, "only {sounding} recorded runs of devices with sound of their own");
    let report = std::env::var_os("ABLECRAFT_GOLDEN_REPORT").is_some();
    let mut bad = Vec::new();
    for (k, o) in &old {
        let Some(n) = now.get(k) else {
            bad.push(format!("{k}: no longer plays the same twice, or is gone"));
            continue;
        };
        let d = difference(o, n);
        let db = level_change_db(o, n, device_rms(o.len()));
        if report && (d > 0.0 || db > 0.0) {
            println!("{k}: {d:.2e}, {db:.2} dB");
        }
        // (the recording was made on x86-64; on an Apple silicon Mac (arm64) the maths functions
        // - sin, exp, tanh - round their last digits differently, and a device whose sound feeds
        // back on itself gathered 2.06e-4 there: a little more room on arm64 only - #732)
        let limit = if cfg!(target_arch = "aarch64") { 5e-4 } else { 2e-4 };
        if d > limit {
            bad.push(format!("{k}: differs by {d:.2e} of its level"));
        } else if db > 1.0 {
            bad.push(format!("{k}: a part of it changed level by {db:.2} dB"));
        }
    }
    // every device is checked: one playing now but not recorded (added later, or no longer
    // the same twice) fails, but for those left out on purpose (#182)
    for kind in kinds() {
        for k in [kind.to_string(), format!("{kind}@moved")] {
            if !old.contains_key(&k) && !NOT_RECORDED.contains(&k.as_str()) {
                bad.push(format!("{k}: plays but isn't in the recording (record again, or name it in NOT_RECORDED)"));
            }
        }
    }
    assert!(bad.is_empty(), "devices that sound different:\n{}", bad.join("\n"));
}

/// A partial re-record of a device that comes out silent, or passes its input along unchanged,
/// is refused and records nothing (#980).
#[test]
fn a_partial_recording_refuses_a_run_that_checks_nothing() {
    let mut old: BTreeMap<String, Vec<f32>> = BTreeMap::new();
    let mut now = BTreeMap::new();
    now.insert("phaser".to_string(), vec![0.0; 8]);
    now.insert("phaser@moved".to_string(), passed_along());
    assert!(record_only(&mut old, &now, "phaser").is_err(), "a silent or passed-along run is refused");
    assert!(old.is_empty(), "nothing recorded");
    now.insert("phaser".to_string(), vec![0.5; 8]);
    now.insert("phaser@moved".to_string(), vec![0.25; 8]);
    assert!(record_only(&mut old, &now, "phaser").is_ok() && old.len() == 2, "runs that check something are recorded");
}

/// The recording as it stands holds no run that checks nothing - the devices re-recorded when
/// they moved onto craft-libs included (Phaser, Flanger, Expander / Gate, Maximizer, Ring Mod,
/// Signal Generator, Gain, Dither, Invert, EQ 1-Band; #980).
#[test]
fn the_recording_holds_no_run_that_checks_nothing() {
    let Ok(text) = std::fs::read_to_string(golden_path()) else { panic!("{} is missing", golden_path().display()) };
    let old: BTreeMap<String, Vec<f32>> = serde_json::from_str(&text).unwrap();
    let empty = checking_nothing(old.iter());
    assert!(empty.is_empty(), "recorded runs that check nothing: {empty:?}");
}

/// The devices moved onto craft-libs (src/craftfx.rs), each with the device it replaced: for the
/// move report and the notes in docs/AUDIO-MATHS.md.
fn moved_devices() -> Vec<(&'static str, Box<dyn soundcraft_dsp::Plugin>)> {
    let old = |k: &str| soundcraft_dsp::create(k).expect("the old device");
    vec![("phaser", old("phaser")), ("channel_eq", Box::new(crate::fx3::ToneEq::new())), ("pitch_shifter", old("pitch_shifter")), ("trim", old("trim")), ("eq_1band", old("eq_1band")), ("invert", old("invert")), ("dither", old("dither")), ("gain", old("gain")), ("signal_generator", old("signal_generator")), ("ring_mod", old("ring_mod")), ("maximizer", old("maximizer")), ("expander_gate", old("expander_gate")), ("flanger", old("flanger"))]
}

/// For each device moved onto craft-libs: the old and new sound of the golden input, at the
/// defaults and with every control moved - the level change (dB, whole run), the largest
/// difference (of the old peak), both peaks, the largest step between two samples (a click shows
/// there), and whether a sample isn't a number. Run by hand: `cargo test move_report -- --ignored
/// --nocapture`.
#[test]
#[ignore]
fn move_report() {
    let rms = |x: &[Vec<f32>; 2]| (x.iter().flatten().map(|v| (*v as f64).powi(2)).sum::<f64>() / (2 * FRAMES) as f64).sqrt();
    let peak = |x: &[Vec<f32>; 2]| x.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
    let step = |x: &[Vec<f32>; 2]| x.iter().map(|c| c.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()))).fold(0.0f32, f32::max);
    for (kind, _) in moved_devices() {
        for moved in [false, true] {
            let old = moved_devices().into_iter().find(|(k, _)| *k == kind).map(|(_, p)| p).unwrap();
            let (Some(a), Some(b)) = (render_with(old, kind, moved), render(kind, moved)) else { continue };
            let nan = b.iter().flatten().any(|v| !v.is_finite());
            let diff = a.iter().zip(&b).flat_map(|(x, y)| x.iter().zip(y).map(|(p, q)| (p - q).abs())).fold(0.0f32, f32::max) / peak(&a).max(1e-9);
            let db = 20.0 * (rms(&b).max(1e-12) / rms(&a).max(1e-12)).log10();
            // the second half alone: a difference only in how a change glides is gone by then
            let half = |x: &[Vec<f32>; 2]| [x[0][FRAMES / 2..].to_vec(), x[1][FRAMES / 2..].to_vec()];
            let settled = 20.0 * ((rms(&half(&b)) * 2f64.sqrt()).max(1e-12) / (rms(&half(&a)) * 2f64.sqrt()).max(1e-12)).log10();
            println!(
                "{kind}{}: level {db:+.2} dB (second half {settled:+.2} dB), largest difference {diff:.3} of the old peak, peak {:.3} -> {:.3}, largest step {:.3} -> {:.3}, NaN: {nan}",
                if moved { "@moved" } else { "" },
                peak(&a), peak(&b), step(&a), step(&b)
            );
        }
    }
}

/// A whole Set rendered the way File > Export Audio does it (the demo Set, 48 kHz, 32-bit float
/// WAV, opened again), as a summary: per channel and per 4096 frames, the mean and the RMS.
fn render_demo_set() -> Vec<f32> {
    let dir = crate::test_dir::TestDir::new("golden-set");
    let path = dir.join("demo.wav");
    let song = crate::model::demo_song();
    let opts = crate::engine::ExportOpts { sr: 48_000, bits: 32, ..Default::default() };
    crate::engine::export_with(&song, &path.to_string_lossy(), &opts).expect("the demo Set renders");
    let a = crate::model::load_audio(&path.to_string_lossy()).expect("the render opens");
    let mut v = vec![a.frames() as f32];
    for ch in a.ch() {
        for b in ch.chunks(4096) {
            let n = b.len() as f32;
            v.push(b.iter().sum::<f32>() / n);
            v.push((b.iter().map(|x| x * x).sum::<f32>() / n).sqrt());
        }
    }
    v
}

fn set_golden_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/demo-set.json")
}

/// The whole demo Set renders as recorded (`tests/golden/demo-set.json`, recorded on Windows),
/// on every system: the same length, and every 4096 frames' level and mean within 1e-3 of the
/// loudest. This is the "render compared on both systems" check of the craft-libs plan; record
/// again with `ABLECRAFT_WRITE_GOLDEN=1 cargo test golden`.
#[test]
fn the_demo_set_renders_as_recorded() {
    let now = render_demo_set();
    if writing_golden() {
        // (the folder made first: this test may run before the device one - #304)
        std::fs::create_dir_all(set_golden_path().parent().unwrap()).unwrap();
        std::fs::write(set_golden_path(), serde_json::to_string(&now).unwrap()).unwrap();
        return;
    }
    let Ok(text) = std::fs::read_to_string(set_golden_path()) else { panic!("{} is missing", set_golden_path().display()) };
    let old: Vec<f32> = serde_json::from_str(&text).unwrap();
    assert_eq!(old.first(), now.first(), "the render's length in frames");
    assert!(old.len() > 600, "a render of some length was recorded");
    let d = difference(&old[1..], &now[1..]);
    // (every 4096 frames' RMS too, against its own level: odd entries after the length)
    let db = level_change_db(&old[1..], &now[1..], (1..old.len() - 1).step_by(2));
    if std::env::var_os("ABLECRAFT_GOLDEN_REPORT").is_some() {
        println!("demo Set: {d:.2e} of its level from the recording, {db:.2} dB at most in a part");
    }
    assert!(d <= 1e-3, "the demo Set renders differently: {d:.2e} of its level");
    assert!(db <= 3.0, "a part of the demo Set changed level by {db:.2} dB");
}

/// The demo Set and the templates name presets that exist and fit the synth they set (they once
/// picked by list position, and played a guitar's settings on a synth).
#[test]
fn the_demo_and_templates_use_their_own_sounds() {
    for name in ["Round Bass", "Soft Pad", "Glass Pluck", "Bright Lead"] {
        let p = crate::model::preset_named(name);
        assert_eq!(p.0, name, "{name} exists");
        assert_eq!(p.1, "subtractive_synth", "{name} is a synth preset");
    }
    let s = crate::model::demo_song();
    let bass = s.tracks.iter().find(|t| t.name == "2 Bass").and_then(|t| t.devices.first()).map(|d| d.preset.clone());
    assert_eq!(bass.as_deref(), Some("Round Bass"));
}

/// The test itself would catch a change: one filter shape swapped in one device's run.
#[test]
fn a_changed_sound_is_caught() {
    let a = summary(&render("eq_three", false).unwrap());
    let mut b = a.clone();
    b[10] += a.iter().fold(0f32, |m, x| m.max(x.abs())) * 1e-3;
    assert!(difference(&a, &b) > 2e-4);
    assert_eq!(difference(&a, &a), 0.0);
    // a quiet part - here a bin 80 dB under the loudest - that vanishes is caught by its own
    // level, though it is far under the peak-relative limit
    let mut q = a.clone();
    let rms: Vec<usize> = device_rms(q.len()).collect();
    let peak = q.iter().fold(0f32, |m, x| m.max(x.abs()));
    let i = rms[rms.len() / 2];
    q[i] = peak * 1e-4;
    let mut gone = q.clone();
    gone[i] = 0.0;
    assert!(difference(&q, &gone) < 2e-4, "under the old limit");
    assert!(level_change_db(&q, &gone, device_rms(q.len())) > 1.0, "but caught by its level");
    assert_eq!(level_change_db(&q, &q, device_rms(q.len())), 0.0);
}

/// A value that isn't a number counts as an infinite difference in every sound comparison the
/// tests use: `max` drops NaN, so a device turning out NaN passed (#180).
#[test]
fn nan_is_an_infinite_difference() {
    let old = [0.5f32, 0.25, 0.1];
    let bad = [0.5f32, f32::NAN, 0.1];
    assert_eq!(difference(&old, &bad), f32::INFINITY);
    assert_eq!(difference(&bad, &old), f32::INFINITY);
    assert_eq!(level_change_db(&old, &bad, 0..3), f32::INFINITY);
    assert_eq!(crate::codec_tests::worst(&old, &bad), f32::INFINITY);
    assert_eq!(crate::engine::worst_difference(&old, &bad), f32::INFINITY);
    assert!(difference(&old, &old) == 0.0, "equal sounds don't differ");
}

/// Only ABLECRAFT_WRITE_GOLDEN=1 re-records the golden data: 0, an empty value or anything else
/// checks it (#91). (The rule alone, not the process's variable: changing that here took a
/// re-record's 1 away from the golden tests running alongside - #588.)
#[test]
fn only_one_rewrites_the_golden_data() {
    for v in ["0", "", "yes", "true", " 1"] {
        assert!(!write_flag(Some(v)), "{v:?} checks");
    }
    assert!(!write_flag(None), "unset checks");
    assert!(write_flag(Some("1")));
}
