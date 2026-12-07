//! MP3 export settings: the bit rates offered and the sample rate a file is made at. The files
//! are written by craft-audio's MP3 encoder (`engine::write_mp3`).
//!
//! AbleCraft's own earlier MPEG-1 Layer III encoder (constant bit rate, no bit reservoir or
//! psychoacoustic model) and the tables `build.rs` made for it were removed in the clean-up
//! (round 16) after `codec_tests` had shown craft-audio's files decode to the same length and
//! level; the tests below now check craft-audio's files against the sound that went in.

/// Bit rates offered for export.
pub const EXPORT_KBPS: [u32; 4] = [192, 224, 256, 320];

/// The sample rate an MP3 is made at for a wanted one: 32, 44.1 or 48 kHz.
pub fn mp3_rate(sr: u32) -> u32 {
    if sr.is_multiple_of(44_100) {
        44_100
    } else if sr <= 32_000 {
        32_000
    } else {
        48_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The best match of `b` (decoded) against `a` over lags up to 2400 samples: (lag, SNR dB).
    fn best_snr(a: &[f32], b: &[f32]) -> (usize, f64) {
        let n = a.len().min(b.len().saturating_sub(2400)).min(48_000);
        let mut best = (0, f64::MIN);
        for lag in 0..2400 {
            let (mut sig, mut err) = (0f64, 0f64);
            for i in 2400..n {
                let x = a[i] as f64;
                let y = b[i + lag] as f64;
                sig += x * x;
                err += (x - y) * (x - y);
            }
            let snr = 10.0 * (sig / err.max(1e-20)).log10();
            if snr > best.1 {
                best = (lag, snr);
            }
        }
        best
    }

    /// Exports stereo through the export path (craft-audio's encoder) and opens it again:
    /// (the file's size, the decoded channels).
    fn round_trip(l: &[f32], r: &[f32], sr: u32, kbps: u32) -> (usize, Vec<Vec<f32>>) {
        let dir = std::env::temp_dir().join(format!("ablecraft_mp3_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("t{sr}-{kbps}-{}.mp3", l.len()));
        let inter: Vec<f32> = l.iter().zip(r).flat_map(|(a, b)| [*a, *b]).collect();
        crate::engine::write_file_for_tests("mp3", &inter, 2, &p.to_string_lossy(), sr, kbps as u16).unwrap();
        let size = std::fs::metadata(&p).unwrap().len() as usize;
        let d = crate::model::load_audio(&p.to_string_lossy()).expect("the MP3 decodes");
        let _ = std::fs::remove_file(&p);
        assert_eq!(d.sr, sr as f32);
        (size, d.ch().clone())
    }

    #[test]
    fn an_mp3_decodes_back_to_the_sound() {
        let sr = 44_100;
        let n = sr as usize * 2;
        // a chord with some movement, different in each ear
        let l: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f32 / sr as f32;
                0.3 * (2.0 * std::f32::consts::PI * 220.0 * t).sin() + 0.2 * (2.0 * std::f32::consts::PI * 1375.0 * t).sin() * (1.0 + (3.0 * t).sin()) * 0.5
            })
            .collect();
        let r: Vec<f32> = (0..n).map(|i| 0.25 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sr as f32).sin()).collect();
        let (size, back) = round_trip(&l, &r, sr, 320);
        // 320 kbps: about 40 kB a second
        let secs = n as f64 / sr as f64;
        assert!((size as f64 / secs - 40_000.0).abs() < 2_000.0, "{size} bytes");
        assert_eq!(back.len(), 2);
        let (lag_l, snr_l) = best_snr(&l, &back[0]);
        let (lag_r, snr_r) = best_snr(&r, &back[1]);
        assert!(snr_l > 25.0 && snr_r > 25.0, "{snr_l} {snr_r}");
        assert_eq!(lag_l, lag_r, "both channels line up");
        // and the level is kept
        let rms = |v: &[f32]| (v.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
        let ratio = rms(&back[1][lag_r + 4000..lag_r + 40_000]) / rms(&r[4000..40_000]);
        assert!((ratio - 1.0).abs() < 0.05, "{ratio}");
    }

    #[test]
    fn every_rate_decodes() {
        for (sr, kbps) in [(48_000u32, 256u32), (32_000, 192), (44_100, 192)] {
            let s: Vec<f32> = (0..sr as usize).map(|i| 0.4 * (2.0 * std::f32::consts::PI * 330.0 * i as f32 / sr as f32).sin()).collect();
            let (_, back) = round_trip(&s, &s, sr, kbps);
            let (_, snr) = best_snr(&s, &back[0]);
            assert!(snr > 25.0, "{sr} Hz {kbps} kbps: {snr}");
        }
        assert_eq!(mp3_rate(96_000), 48_000);
        assert_eq!(mp3_rate(88_200), 44_100);
        assert_eq!(mp3_rate(22_050), 32_000);
        assert_eq!(mp3_rate(16_000), 32_000);
    }
}
