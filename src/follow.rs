//! Tempo Follower: the Set's tempo follows the beat heard on the audio input. The input's
//! loudness is taken every `HOP` samples; its rises (onsets) over the last eight seconds are
//! compared with themselves shifted by every beat length between 60 and 200 BPM, and the shift
//! that lines them up best is the beat (with a gentle pull towards 120 BPM, so a beat isn't
//! taken for its half or double). Once a second a new estimate is made; it moves the tempo
//! smoothly, and a jump is only made when two estimates in a row agree on it.

const HOP: usize = 256;
const SECONDS: f32 = 8.0;
const MIN_BPM: f32 = 60.0;
const MAX_BPM: f32 = 200.0;

pub struct TempoFollower {
    pub(crate) sr: f32,
    /// samples per hop: `HOP` at 48 kHz, scaled with the rate, so the onsets come about 188
    /// times a second and an estimate costs the same at any rate (at 192 kHz it was 16 times
    /// the work - #60)
    hop: usize,
    /// an estimate's working space, made here, not on the audio thread (#60)
    seq: Vec<f32>,
    ac: Vec<f32>,
    /// the onset strength per hop (a ring), where the next goes, and how many there are
    onsets: Vec<f32>,
    pos: usize,
    filled: usize,
    /// this hop's energy so far, its samples, and the last hop's level (in dB-like units)
    acc: f32,
    count: usize,
    last_level: f32,
    /// hops since the last estimate
    since: usize,
    /// the tempo it follows, and a jump waiting for a second estimate to agree
    pub tempo: Option<f64>,
    pending: Option<f64>,
    /// the average loudness of the onsets (silence or a steady drone gives no beat)
    activity: f32,
}

impl TempoFollower {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(1.0);
        let hop = ((HOP as f32 * sr / 48_000.0).round() as usize).max(1);
        let n = ((SECONDS * sr / hop as f32) as usize).max(64);
        Self { sr, hop, seq: Vec::with_capacity(n), ac: Vec::with_capacity(n + 2), onsets: vec![0.0; n], pos: 0, filled: 0, acc: 0.0, count: 0, last_level: 0.0, since: 0, tempo: None, pending: None, activity: 0.0 }
    }

    /// How much louder each hop it heard was than the one before (for tests).
    #[cfg(test)]
    pub(crate) fn heard(&self) -> &[f32] {
        &self.onsets
    }

    /// Hops per second.
    fn rate(&self) -> f32 {
        self.sr / self.hop as f32
    }

    /// Takes a block of the input (mono); returns a new tempo when the followed one moves.
    pub fn feed(&mut self, x: &[f32], in_force: f64) -> Option<f64> {
        let mut moved = None;
        for &v in x {
            self.acc += v * v;
            self.count += 1;
            if self.count == self.hop {
                let level = (1.0 + 1000.0 * self.acc / self.hop as f32).ln();
                let onset = (level - self.last_level).max(0.0);
                self.last_level = level;
                self.acc = 0.0;
                self.count = 0;
                let len = self.onsets.len();
                self.onsets[self.pos] = onset;
                self.pos = (self.pos + 1) % len;
                self.filled = (self.filled + 1).min(len);
                self.activity = self.activity * 0.995 + onset * 0.005;
                self.since += 1;
                if self.since as f32 >= self.rate() {
                    self.since = 0;
                    // (no estimate - silence, or too little to go on - forgets a far one waiting
                    // for its second: two in a row means two in a row - #525)
                    let est = self.estimate();
                    if est.is_none() {
                        self.pending = None;
                    }
                    if let Some(t) = est.and_then(|e| self.settle(e, in_force)) {
                        moved = Some(t);
                    }
                }
            }
        }
        moved
    }

    /// The beat in the last seconds (BPM), or None when there isn't one clear enough.
    pub fn estimate(&mut self) -> Option<f64> {
        let len = self.onsets.len();
        // at least four seconds heard, and something happening
        if (self.filled as f32) < 4.0 * self.rate() || self.activity < 0.002 {
            return None;
        }
        let n = self.filled;
        // oldest to newest, the average taken away
        let start = (self.pos + len - n) % len;
        let mut seq = std::mem::take(&mut self.seq);
        seq.clear();
        seq.extend((0..n).map(|k| self.onsets[(start + k) % len]));
        let mean = seq.iter().sum::<f32>() / n as f32;
        seq.iter_mut().for_each(|v| *v -= mean);
        let est = self.estimate_from(&seq);
        self.seq = seq;
        est
    }

    /// The estimate from `seq`, the onsets with their average taken away.
    fn estimate_from(&mut self, seq: &[f32]) -> Option<f64> {
        let n = seq.len();
        let zero: f32 = seq.iter().map(|v| v * v).sum::<f32>().max(1e-9);
        let rate = self.rate();
        // (at least 1: `lag_lo - 1` below - #60)
        let lag_lo = ((60.0 / MAX_BPM * rate).floor() as usize).max(1);
        let lag_hi = ((60.0 / MIN_BPM * rate).ceil() as usize).min(n / 2);
        if lag_hi <= lag_lo + 2 {
            return None;
        }
        let corr = |lag: usize| -> f32 { (0..n - lag).map(|k| seq[k] * seq[k + lag]).sum::<f32>() / (n - lag) as f32 * n as f32 / zero };
        let mut ac = std::mem::take(&mut self.ac);
        ac.clear();
        ac.extend((lag_lo - 1..=lag_hi + 1).map(corr));
        let est = Self::pick(&ac, lag_lo, rate);
        self.ac = ac;
        est
    }

    /// The beat from the comparisons `ac` (lags `lag_lo - 1` on), at `rate` hops a second.
    fn pick(ac: &[f32], lag_lo: usize, rate: f32) -> Option<f64> {
        // the best lag, a little in favour of beats near 120 BPM
        let weight = |lag: f32| {
            let bpm = 60.0 * rate / lag;
            let o = (bpm / 120.0).log2();
            (-o * o / (2.0 * 0.6 * 0.6)).exp()
        };
        let mut best = None;
        let mut best_score = 0.0;
        for k in 1..ac.len() - 1 {
            // a peak of the comparison
            if ac[k] > ac[k - 1] && ac[k] >= ac[k + 1] && ac[k] > 0.0 {
                let lag = (lag_lo - 1 + k) as f32;
                let score = ac[k] * weight(lag);
                if score > best_score {
                    best_score = score;
                    best = Some(k);
                }
            }
        }
        let k = best?;
        // clear enough?
        if ac[k] < 0.12 {
            return None;
        }
        // between samples: the top of a parabola through the peak and its neighbours
        let (a, b, c) = (ac[k - 1], ac[k], ac[k + 1]);
        let den = a - 2.0 * b + c;
        let shift = if den.abs() > 1e-9 { (0.5 * (a - c) / den).clamp(-0.5, 0.5) } else { 0.0 };
        let lag = (lag_lo - 1 + k) as f32 + shift;
        Some((60.0 * rate / lag) as f64)
    }

    /// A new estimate moves the followed tempo: close ones smoothly, far ones only when the
    /// next estimate agrees.
    /// Told when it differs from the tempo `in_force`: compared with the last one told, a tempo
    /// set by hand or by a scene meanwhile stayed, out of time with a steady beat (#1137).
    fn settle(&mut self, est: f64, in_force: f64) -> Option<f64> {
        let now = match self.tempo {
            // (the first tempo too needs a second estimate that agrees)
            None => match self.pending {
                Some(p) if (est / p - 1.0).abs() < 0.04 => Some((est + p) * 0.5),
                _ => {
                    self.pending = Some(est);
                    None
                }
            },
            Some(t) if (est / t - 1.0).abs() < 0.04 => Some(t + (est - t) * 0.5),
            Some(_) => match self.pending {
                Some(p) if (est / p - 1.0).abs() < 0.04 => Some((est + p) * 0.5),
                _ => {
                    self.pending = Some(est);
                    None
                }
            },
        }?;
        self.pending = None;
        let rounded = (now * 100.0).round() / 100.0;
        self.tempo = Some(rounded);
        ((in_force - rounded).abs() >= 0.01).then_some(rounded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clicks (short noise bursts) at `bpm` for `secs`, fed in blocks; the followed tempo.
    fn follow(bpm: f64, secs: f32, accent_every: usize) -> Option<f64> {
        let sr = 48_000.0;
        let mut f = TempoFollower::new(sr);
        let beat = (60.0 / bpm * sr as f64) as usize;
        let total = (secs * sr) as usize;
        let mut rng = crate::dsp_common::Rng(1);
        let mut sig = vec![0.0f32; total];
        for (k, start) in (0..total).step_by(beat).enumerate() {
            let loud = if accent_every > 0 && k % accent_every == 0 { 1.0 } else { 0.6 };
            for i in 0..2000.min(total - start) {
                let n = rng.bi();
                sig[start + i] = n * loud * (-(i as f32) / 300.0).exp();
            }
        }
        let mut last = None;
        for b in sig.chunks(512) {
            if let Some(t) = f.feed(b, last.unwrap_or(100.0)) {
                last = Some(t);
            }
        }
        last.or(f.tempo)
    }

    #[test]
    fn it_finds_the_beat_of_a_steady_pulse() {
        for bpm in [92.0, 120.0, 128.0, 140.0] {
            let t = follow(bpm, 14.0, 4).expect("a tempo");
            assert!((t - bpm).abs() < 1.5, "{bpm}: heard {t}");
        }
    }

    /// A jump - the first tempo too - needs two estimates in a row that agree (#525).
    #[test]
    fn a_jump_needs_two_estimates_that_agree() {
        let mut f = TempoFollower::new(48_000.0);
        assert_eq!(f.settle(120.0, 100.0), None, "one estimate alone sets nothing");
        assert_eq!(f.settle(120.4, 100.0), Some(120.2));
        assert_eq!(f.settle(90.0, 120.2), None, "a far one waits");
        // (silence in between: the block loop forgets it)
        f.pending = None;
        assert_eq!(f.settle(91.0, 120.2), None, "not the second of a pair");
        assert_eq!(f.tempo, Some(120.2));
        assert_eq!(f.settle(90.6, 120.2), Some(90.8), "two in a row move it");
    }

    /// A tempo set elsewhere - by hand, by a launched scene - is put right by a beat that has
    /// not changed (#1137).
    #[test]
    fn a_steady_beat_puts_a_changed_tempo_right() {
        let mut f = TempoFollower::new(48_000.0);
        f.settle(120.0, 100.0);
        assert_eq!(f.settle(120.0, 100.0), Some(120.0));
        assert_eq!(f.settle(120.0, 120.0), None, "in time: nothing to say");
        assert_eq!(f.settle(120.0, 100.0), Some(120.0), "a scene at 100 was launched");
    }

    /// Silence - no estimate - forgets a far estimate waiting for its second (#525).
    #[test]
    fn silence_forgets_a_waiting_estimate() {
        let mut f = TempoFollower::new(48_000.0);
        f.pending = Some(90.0);
        // over a second of silence: at least one estimate is tried, and comes back empty
        for _ in 0..200 {
            f.feed(&[0.0; 512], 120.0);
        }
        assert_eq!(f.pending, None);
    }

    #[test]
    fn silence_moves_nothing() {
        let mut f = TempoFollower::new(48_000.0);
        for _ in 0..2000 {
            assert!(f.feed(&[0.0; 512], 120.0).is_none());
        }
        assert!(f.tempo.is_none());
    }
}

/// The follower asks for no memory as it listens (its estimates included), costs the same at
/// any rate, and a very low rate doesn't underflow (#60).
#[cfg(test)]
mod audio_thread_tests {
    use super::*;

    fn pulse(sr: f32, secs: f32) -> Vec<f32> {
        let beat = (sr * 60.0 / 128.0) as usize;
        (0..(sr * secs) as usize).map(|i| if i % beat < beat / 20 { 0.8 } else { 0.0 }).collect()
    }

    #[test]
    fn listening_asks_for_no_memory_at_any_rate() {
        for sr in [44_100.0f32, 192_000.0] {
            let mut f = TempoFollower::new(sr);
            let x = pulse(sr, 12.0);
            let (allocs, frees, _) = crate::alloc_count::count(|| x.chunks(512).filter_map(|b| f.feed(b, 100.0)).last());
            assert_eq!((allocs, frees), (0, 0), "{sr}");
            assert!(f.tempo.is_some_and(|t| (t - 128.0).abs() < 2.0), "{sr}: {:?}", f.tempo);
            assert!((f.rate() - 187.5).abs() < 10.0, "about the same number of hops a second: {}", f.rate());
        }
        // a rate so low the shortest beat is under one hop
        let mut f = TempoFollower::new(500.0);
        for b in pulse(500.0, 12.0).chunks(64) {
            f.feed(b, 100.0);
        }
    }
}
