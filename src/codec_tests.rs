//! Audio files after the move to craft-libs' `craft-audio` (`model::load_audio`, the exports in
//! `engine.rs`): the same samples as AbleCraft read and wrote before, checked against hound (the
//! WAV library AbleCraft used before) and, for MP3, against AbleCraft's own earlier encoder.

use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    // (a folder for each file: tests running side by side each take theirs away - one shared
    // folder could go while another test was about to write into it)
    let d = std::env::temp_dir().join(format!("ablecraft-codec-{}-{name}", std::process::id()));
    let _ = std::fs::create_dir_all(&d);
    d.join(name)
}

/// A test's file taken away once read, and its folder (#190).
fn done(p: &std::path::Path) {
    let _ = std::fs::remove_file(p);
    if let Some(d) = p.parent() {
        let _ = std::fs::remove_dir(d);
    }
}

/// The largest difference between two signals; infinite if a value isn't a number (`max`
/// drops NaN, so a writer turning out NaN passed - #180).
pub(crate) fn worst(a: &[f32], b: &[f32]) -> f32 {
    if a.iter().chain(b).any(|x| !x.is_finite()) {
        return f32::INFINITY;
    }
    a.iter().zip(b).fold(0f32, |m, (x, y)| m.max((x - y).abs()))
}

/// A stereo test signal: two tones and a click, below full scale.
fn signal(frames: usize, sr: u32) -> (Vec<f32>, Vec<f32>) {
    let l = (0..frames).map(|i| (i as f32 / sr as f32 * std::f32::consts::TAU * 440.0).sin() * 0.5 + if i == 100 { 0.3 } else { 0.0 }).collect();
    let r = (0..frames).map(|i| (i as f32 / sr as f32 * std::f32::consts::TAU * 660.0).sin() * 0.4).collect();
    (l, r)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// WAV files of every depth, written by hound, read exactly as the hound reader AbleCraft used
/// before read them (integers divided by 2^(bits-1), floats as they are).
#[test]
fn wav_files_read_as_before() {
    let (l, r) = signal(4800, 48_000);
    for (bits, float) in [(16u16, false), (24, false), (32, false), (32, true)] {
        let p = temp(&format!("in-{bits}-{float}.wav"));
        let spec = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: bits, sample_format: if float { hound::SampleFormat::Float } else { hound::SampleFormat::Int } };
        let mut w = hound::WavWriter::create(&p, spec).unwrap();
        let max = ((1i64 << (bits - 1)) - 1) as f32;
        let mut expected: [Vec<f32>; 2] = [vec![], vec![]];
        for i in 0..l.len() {
            for (c, v) in [l[i], r[i]].into_iter().enumerate() {
                if float {
                    w.write_sample(v).unwrap();
                    expected[c].push(v);
                } else {
                    let q = (v * max) as i32;
                    w.write_sample(q).unwrap();
                    expected[c].push(q as f32 / (1i64 << (bits - 1)) as f32);
                }
            }
        }
        w.finalize().unwrap();
        let a = crate::model::load_audio(&p.to_string_lossy()).unwrap();
        done(&p);
        assert_eq!(a.sr, 48_000.0);
        assert_eq!(a.ch().len(), 2);
        for c in 0..2 {
            assert_eq!(a.ch()[c].len(), expected[c].len(), "{bits}-bit length");
            let worst = worst(&a.ch()[c], &expected[c]);
            assert!(worst <= 1e-7, "{bits}-bit float {float}: off by {worst}");
        }
    }
}

/// Exports read back: WAV and FLAC at 16 and 24 bits to within one step (craft-audio rounds to
/// the nearest step where AbleCraft's writers truncated), 32-bit float WAV exactly, the length
/// exact; and hound reads craft-audio's WAV files.
#[test]
fn exports_read_back() {
    let (l, r) = signal(9000, 44_100);
    let inter: Vec<f32> = l.iter().zip(&r).flat_map(|(a, b)| [*a, *b]).collect();
    for (ext, bits) in [("wav", 16u16), ("wav", 24), ("wav", 32), ("flac", 16), ("flac", 24)] {
        let p = temp(&format!("out-{bits}.{ext}"));
        crate::engine::write_file_for_tests(ext, &inter, 2, &p.to_string_lossy(), 44_100, bits).unwrap();
        let a = crate::model::load_audio(&p.to_string_lossy()).unwrap();
        assert_eq!(a.sr, 44_100.0, "{ext} {bits}");
        assert_eq!(a.frames(), l.len(), "{ext} {bits}: exact length");
        let step = if bits >= 32 { 0.0 } else { 1.0 / (1u64 << (bits - 1)) as f32 };
        // (both channels, each its own signal: a writer swapping or doubling them fails - #93)
        for (c, want) in [&l, &r].into_iter().enumerate() {
            let worst = worst(&a.ch()[c], want);
            assert!(worst <= step * 0.5 + 1e-7, "{ext} {bits} channel {c}: off by {worst} (a step is {step})");
        }
        if ext == "wav" {
            let h = hound::WavReader::open(&p).unwrap();
            assert_eq!((h.spec().channels, h.spec().sample_rate), (2, 44_100));
            assert_eq!(h.duration() as usize, l.len());
        }
        done(&p);
    }
}

/// MP3 export through craft-audio's encoder: it decodes to the input's length (give or take the
/// codec's padding, two frames) and level, at 320 and 128 kbps. (Until the clean-up this also
/// compared it with AbleCraft's own earlier encoder, which gave the same; that encoder is gone.)
#[test]
fn mp3_export_keeps_length_and_level() {
    let (l, r) = signal(48_000, 48_000);
    let inter: Vec<f32> = l.iter().zip(&r).flat_map(|(a, b)| [*a, *b]).collect();
    for kbps in [320u32, 128] {
        let p = temp(&format!("out-{kbps}.mp3"));
        crate::engine::write_file_for_tests("mp3", &inter, 2, &p.to_string_lossy(), 48_000, kbps as u16).unwrap();
        let new = crate::model::load_audio(&p.to_string_lossy()).unwrap();
        done(&p);
        assert_eq!(new.sr, 48_000.0);
        let len_diff = (new.frames() as i64 - l.len() as i64).unsigned_abs() as usize;
        assert!(len_diff <= 2304, "{kbps} kbps: {} frames against {}", new.frames(), l.len());
        for (c, want) in [&l, &r].into_iter().enumerate() {
            let a = rms(&new.ch()[c]);
            assert!((a / rms(want) - 1.0).abs() < 0.03, "{kbps} kbps channel {c}: level {a} against the input's {}", rms(want));
        }
    }
}

/// Ogg Vorbis and FLAC files go to craft-audio's own decoders (no symphonia): an Ogg Vorbis file
/// made by craft-audio's encoder (tests only) opens at its rate and length.
#[test]
fn ogg_vorbis_opens() {
    let (l, r) = signal(24_000, 48_000);
    let buf = craft_audio::AudioBuffer { sample_rate: 48_000, channels: vec![l.clone(), r.clone()] };
    let bytes = craft_audio::encode_ogg_vorbis(&buf, &craft_audio::OggVorbisOptions::default()).unwrap();
    let p = temp("in.ogg");
    std::fs::write(&p, bytes).unwrap();
    let a = crate::model::load_audio(&p.to_string_lossy()).unwrap();
    done(&p);
    assert_eq!(a.sr, 48_000.0);
    assert_eq!(a.ch().len(), 2);
    assert!((a.frames() as i64 - l.len() as i64).abs() < 1024, "{} frames", a.frames());
    assert!((rms(&a.ch()[0]) / rms(&l) - 1.0).abs() < 0.1);
    assert!((rms(&a.ch()[1]) / rms(&r) - 1.0).abs() < 0.1);
    let missing = std::env::temp_dir().join(format!("ablecraft-codec-missing-{}.ogg", std::process::id()));
    assert!(crate::model::load_audio(&missing.to_string_lossy()).is_err());
}

/// A file at a rate below 8 kHz opens at its own rate, not raised to 8 kHz (#479, #121).
#[test]
fn a_low_rate_file_keeps_its_rate() {
    let p = temp("low-4000.wav");
    let spec = hound::WavSpec { channels: 1, sample_rate: 4_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(&p, spec).unwrap();
    for i in 0..4_000 {
        w.write_sample(((i as f32 * 0.05).sin() * 10_000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let a = crate::model::load_audio(&p.to_string_lossy()).unwrap();
    done(&p);
    assert_eq!(a.sr, 4_000.0);
    assert_eq!(a.frames(), 4_000);
}
