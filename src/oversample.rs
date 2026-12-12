//! Hi-Quality: any of AbleCraft's own audio effects run at twice the sample rate. Distortion
//! makes new high partials; at the normal rate the ones past half the sample rate fold back
//! as harsh, unrelated tones (aliasing). Run at twice the rate, between two half-band filters,
//! they are made above the audible range and filtered away before coming back down.
//!
//! The filters are polyphase half-band FIRs (47 taps): going up, every other output sample is
//! the input itself, the others a 24-tap sum; coming down, only the kept samples are worked
//! out. Together they hold the sound back `CENTER` samples, reported as the device's latency
//! so Delay Compensation lines it up.

use std::sync::Arc;

use soundcraft_dsp::{Plugin, PluginInfo, SampleSource, Transport};

/// Taps of the half-band filter, and its middle (its delay at the doubled rate).
const TAPS: usize = 47;
const CENTER: usize = TAPS / 2;
/// How long the sound waits in the up-sampling filter (track-rate samples): the sidechain key
/// waits as long, so it reaches the effect in step with the sound it steers.
const KEY_WAIT: usize = CENTER.div_ceil(2);

/// The filter's taps at even distances from the middle are zero (but the middle's 0.5); these
/// are the others, `SIDE[j]` at distance 2j+1, a Blackman-windowed sinc summing to 0.5.
fn side_taps() -> [f32; CENTER.div_ceil(2)] {
    let mut s = [0.0f32; CENTER.div_ceil(2)];
    for (j, v) in s.iter_mut().enumerate() {
        let d = (2 * j + 1) as f64;
        let x = std::f64::consts::PI * d / 2.0;
        let sinc = x.sin() / x;
        let i = CENTER as f64 + d;
        let n = (TAPS - 1) as f64;
        let w = 0.42 - 0.5 * (2.0 * std::f64::consts::PI * i / n).cos() + 0.08 * (4.0 * std::f64::consts::PI * i / n).cos();
        *v = (0.5 * sinc * w) as f32;
    }
    // both sides together pass DC exactly: the side taps sum to 0.5 (the middle the other 0.5)
    let sum: f32 = s.iter().sum::<f32>() * 2.0;
    for v in s.iter_mut() {
        *v *= 0.5 / sum;
    }
    s
}

/// One channel's filter memories: the last inputs going up, the last doubled-rate samples
/// coming down.
#[derive(Clone)]
struct Lane {
    up: Vec<f32>,
    down: Vec<f32>,
}

impl Lane {
    fn new() -> Self {
        Self { up: vec![0.0; CENTER + 1], down: vec![0.0; TAPS - 1] }
    }
}

pub struct Oversampled {
    inner: Box<dyn Plugin>,
    side: [f32; CENTER.div_ceil(2)],
    lanes: Vec<Lane>,
    /// the doubled-rate buffer the effect works on, and the working lines (kept, so nothing
    /// is asked for while sound plays)
    big: Vec<Vec<f32>>,
    ext: Vec<f32>,
    /// The sidechain key: the last `KEY_WAIT` samples of the one before, then this block's as it
    /// came (up to its room: past it, held at its last value); how long this block's is; and the
    /// doubled piece handed on with each part of the block
    key: Vec<Vec<f32>>,
    key_n: usize,
    /// How many channels the last key had (the inner effect gets only those, not the
    /// wrapper's held zeros for a wider bus - #570).
    key_ch: usize,
    key2: Vec<Vec<f32>>,
    /// Each channel's last doubled-rate sample, for the one-sample wait an effect with an odd
    /// latency (at the doubled rate) gets (`process`)
    pad: Vec<f32>,
}

/// The widest bus the engine hands an effect (see `prepare_room`).
const WIDEST_BUS: usize = crate::engine::EXT_CH;

impl Oversampled {
    pub fn new(inner: Box<dyn Plugin>) -> Self {
        Self { inner, side: side_taps(), lanes: vec![], big: vec![], ext: vec![], key: vec![], key_n: 0, key_ch: 0, key2: vec![], pad: vec![] }
    }

    /// The working buffers for blocks of `max_block` and up to `channels` channels (at least
    /// six: a 5.1 bus), made before sound plays.
    fn prepare_room(&mut self, max_block: usize, channels: usize) {
        // (room for the widest bus the engine sends an effect - the surround Main's six, the
        // outside sends' eight - so `widen` never runs on the audio thread - #24)
        let ch = channels.max(WIDEST_BUS);
        self.lanes = vec![Lane::new(); ch];
        self.big = vec![vec![0.0; max_block * 2]; ch];
        self.ext = Vec::with_capacity(TAPS + 4 * max_block);
        self.key = (0..ch).map(|_| Vec::with_capacity(KEY_WAIT + 2 * max_block)).collect();
        self.key.iter_mut().for_each(|k| k.resize(KEY_WAIT, 0.0));
        self.key2 = (0..ch).map(|_| Vec::with_capacity(2 * max_block)).collect();
        self.pad = vec![0.0; ch];
    }

    /// Room for `channels` channels, keeping the ones there.
    fn widen(&mut self, channels: usize) {
        let block = self.big.first().map_or(0, |b| b.len() / 2);
        let room = self.key.first().map_or(KEY_WAIT + 2 * block, |k| k.capacity());
        while self.lanes.len() < channels {
            self.lanes.push(Lane::new());
            self.big.push(vec![0.0; 2 * block]);
            let mut k = Vec::with_capacity(room);
            k.resize(KEY_WAIT, 0.0);
            self.key.push(k);
            self.key2.push(Vec::with_capacity(2 * block));
            self.pad.push(0.0);
        }
    }

    /// `n` samples of `io` from `at`, through the inner effect at twice the rate (every
    /// channel: `process` makes room for a wider bus first).
    fn part(&mut self, io: &mut [Vec<f32>], at: usize, n: usize) {
        let ch = io.len().min(self.lanes.len()).min(self.big.len()).min(self.pad.len());
        for c in 0..ch {
            Self::up(&self.side, &mut self.lanes[c], &mut self.ext, &io[c][at..at + n], &mut self.big[c][..2 * n]);
        }
        // this part's piece of the sidechain key, each sample held for two (in step with the
        // part, however the block was cut, and `KEY_WAIT` late like the sound)
        if self.key_n > 0 {
            let kch = self.key.len().min(self.key2.len()).min(self.key_ch.max(1));
            for c in 0..kch {
                let (src, dst) = (&self.key[c], &mut self.key2[c]);
                dst.clear();
                let last = src.last().copied().unwrap_or(0.0);
                for i in at..at + n {
                    let v = src.get(i).copied().unwrap_or(last);
                    dst.push(v);
                    dst.push(v);
                }
            }
            self.inner.sidechain(&self.key2[..kch], 2 * n);
        }
        self.inner.process(&mut self.big[..ch], 2 * n);
        // an odd latency at the doubled rate would be half a sample at the track's rate (a
        // comb-filter dip against a parallel chain): one more doubled-rate sample of wait makes
        // it whole, the latency reported below
        if self.inner.latency() % 2 == 1 {
            for c in 0..ch {
                let b = &mut self.big[c][..2 * n];
                let last = b[2 * n - 1];
                b.copy_within(0..2 * n - 1, 1);
                b[0] = self.pad[c];
                self.pad[c] = last;
            }
        }
        for c in 0..ch {
            Self::down(&self.side, &mut self.lanes[c], &mut self.ext, &self.big[c][..2 * n], &mut io[c][at..at + n]);
        }
    }

    /// `x` (n samples) up to twice the rate into `out` (2n).
    fn up(side: &[f32], lane: &mut Lane, ext: &mut Vec<f32>, x: &[f32], out: &mut [f32]) {
        let h = lane.up.len();
        ext.clear();
        ext.extend_from_slice(&lane.up);
        ext.extend_from_slice(x);
        let half = side.len();
        for n in 0..x.len() {
            // ext[h + n] is x[n]; the filter's middle falls between ext entries
            let at = h + n;
            // even output: the input itself, at the filter's middle (`half` inputs back)
            out[2 * n] = ext[at - half];
            // odd output: halfway to the next input - the side taps on the inputs around it
            // (doubled: the zeros put in between halve the level)
            let mut acc = 0.0;
            for (j, t) in side.iter().enumerate() {
                acc += t * (ext[at - half - j] + ext[at - half + 1 + j]);
            }
            out[2 * n + 1] = 2.0 * acc;
        }
        let len = ext.len();
        lane.up.copy_from_slice(&ext[len - h..]);
    }

    /// `y` (2n samples at the doubled rate) back down into `out` (n).
    fn down(side: &[f32], lane: &mut Lane, ext: &mut Vec<f32>, y: &[f32], out: &mut [f32]) {
        let h = lane.down.len();
        ext.clear();
        ext.extend_from_slice(&lane.down);
        ext.extend_from_slice(y);
        for (n, o) in out.iter_mut().enumerate() {
            // the filter over ext[m - TAPS + 1 ..= m]: its middle lands on the samples that
            // were inputs going up (so the whole trip is a whole number of samples late)
            let m = h + 2 * n + 1;
            let mid = m - CENTER;
            let mut acc = 0.5 * ext[mid];
            for (j, t) in side.iter().enumerate() {
                let d = 2 * j + 1;
                acc += t * (ext[mid - d] + ext[mid + d]);
            }
            *o = acc;
        }
        let len = ext.len();
        lane.down.copy_from_slice(&ext[len - h..]);
    }
}

impl Plugin for Oversampled {
    fn info(&self) -> &'static PluginInfo {
        self.inner.info()
    }
    fn prepare(&mut self, sample_rate: f32, max_block: usize, channels: usize) {
        self.inner.prepare(sample_rate * 2.0, max_block * 2, channels);
        // (the working buffers get their room here, not on the audio thread)
        self.prepare_room(max_block, channels);
    }
    fn set_offline(&mut self, offline: bool) {
        self.inner.set_offline(offline);
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.pad.iter_mut().for_each(|p| *p = 0.0);
        self.key.iter_mut().for_each(|k| k.iter_mut().for_each(|v| *v = 0.0));
        // (cleared in place: the engine resets on the audio thread, where nothing may be
        // asked for - #597)
        for l in self.lanes.iter_mut() {
            l.up.fill(0.0);
            l.down.fill(0.0);
        }
    }
    fn set_param(&mut self, id: &str, value: f32) -> bool {
        self.inner.set_param(id, value)
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.inner.param(id)
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let n = frames.min(io.iter().map(|c| c.len()).min().unwrap_or(0));
        if n == 0 {
            return;
        }
        // (never prepared: the room is made now, once)
        if self.lanes.is_empty() {
            self.prepare_room(n, io.len());
        }
        // a bus wider than prepared for (past six channels): room for the others, once, the
        // prepared ones keeping their state - else they would pass dry, and early
        if io.len() > self.lanes.len() {
            debug_assert!(false, "a bus of {} channels, wider than any the engine sends", io.len());
            self.widen(io.len());
        }
        // a block larger than prepared for is worked in prepared-size pieces: nothing is resized
        // on the audio thread
        let step = (self.big.iter().map(|b| b.len()).min().unwrap_or(0) / 2).max(1);
        let mut at = 0;
        while at < n {
            let len = (n - at).min(step);
            self.part(io, at, len);
            at += len;
        }
        // (the key was for this block: its last `KEY_WAIT` samples wait for the next one - or
        // silence, when none came)
        for k in self.key.iter_mut() {
            let last = if self.key_n > 0 { k.last().copied().unwrap_or(0.0) } else { 0.0 };
            if self.key_n > 0 {
                k.drain(..n.min(k.len()));
            } else {
                k.clear();
            }
            k.truncate(KEY_WAIT);
            k.resize(KEY_WAIT, last);
        }
        self.key_n = 0;
    }
    fn sidechain(&mut self, key: &[Vec<f32>], frames: usize) {
        // (the key only steers: kept here as it came, and handed on doubled, part by part, in
        // `process`; within the room made in `prepare` - nothing is asked for here - and a key
        // shorter than the block, or longer than the room, is held at its last value)
        for (k, src) in self.key.iter_mut().zip(key) {
            k.truncate(KEY_WAIT);
            let room = k.capacity() - k.len();
            k.extend_from_slice(&src[..frames.min(src.len()).min(room)]);
        }
        self.key_n = frames;
        self.key_ch = key.len().min(self.key.len());
    }
    fn latency(&self) -> usize {
        // (an odd inner latency gets its one-sample wait in `process`, so this is exact)
        CENTER + self.inner.latency().div_ceil(2)
    }
    fn display_points(&self, out: &mut Vec<f32>) {
        self.inner.display_points(out);
    }
    fn tail_samples(&self) -> usize {
        CENTER + self.inner.tail_samples().div_ceil(2)
    }
    fn gain_reduction_db(&self) -> f32 {
        self.inner.gain_reduction_db()
    }
    fn set_transport(&mut self, transport: &Transport) {
        // (the inner effect runs at twice the rate: its sample position is twice the track's)
        let mut t = *transport;
        t.samples = t.samples.saturating_mul(2);
        self.inner.set_transport(&t);
    }
    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        self.inner.note_on(offset * 2, note, velocity);
    }
    fn note_off(&mut self, offset: usize, note: u8) {
        self.inner.note_off(offset * 2, note);
    }
    // (each note's id and expression pass through to the instrument inside)
    fn note_ids(&self) -> bool {
        self.inner.note_ids()
    }
    fn note_on_id(&mut self, offset: usize, note: u8, velocity: u8, id: u32) {
        self.inner.note_on_id(offset * 2, note, velocity, id);
    }
    fn note_off_id(&mut self, offset: usize, note: u8, id: u32) {
        self.inner.note_off_id(offset * 2, note, id);
    }
    fn per_note_expression(&self) -> bool {
        self.inner.per_note_expression()
    }
    fn note_expression(&mut self, note: u8, bend: f32, slide: f32, pressure: f32) {
        self.inner.note_expression(note, bend, slide, pressure);
    }
    fn note_expression_id(&mut self, note: u8, id: u32, bend: f32, slide: f32, pressure: f32) {
        self.inner.note_expression_id(note, id, bend, slide, pressure);
    }
    fn midi(&mut self, offset: usize, msg: [u8; 3]) {
        self.inner.midi(offset * 2, msg);
    }
    fn all_notes_off(&mut self) {
        self.inner.all_notes_off();
    }
    fn set_sample(&mut self, sample: Option<Arc<dyn SampleSource>>) -> bool {
        self.inner.set_sample(sample)
    }
    fn save_state(&mut self) -> Option<Vec<u8>> {
        self.inner.save_state()
    }
    fn load_state(&mut self, data: &[u8]) -> bool {
        self.inner.load_state(data)
    }
}

/// Whether a device may run in Hi-Quality: AbleCraft's own audio effects (not instruments,
/// MIDI effects, modulators, racks, kits, hosted plug-ins or the External Audio Effect).
pub fn can_oversample(kind: &str) -> bool {
    let Some(info) = crate::fx::info(kind) else { return false };
    // (the Looper is left out: switching Hi-Quality makes a new instance, and a recorded loop
    // can't move across to it - its layers would be lost)
    !info.is_instrument && !crate::fx::is_midi_fx(kind) && !crate::fx::is_modulator(kind) && !crate::plugins::is_hosted(kind) && !matches!(kind, "rack" | "drum_kit" | "ext_fx" | "looper")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plug-in that passes the sound through (or folds it hard), to test the wrapper alone.
    struct Through(bool);
    impl Plugin for Through {
        fn info(&self) -> &'static PluginInfo {
            crate::fx::info("gain").unwrap()
        }
        fn prepare(&mut self, _: f32, _: usize, _: usize) {}
        fn reset(&mut self) {}
        fn set_param(&mut self, _: &str, _: f32) -> bool {
            false
        }
        fn param(&self, _: &str) -> Option<f32> {
            None
        }
        fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
            if self.0 {
                for c in io.iter_mut() {
                    for v in c[..frames].iter_mut() {
                        *v = (*v * 8.0).clamp(-0.5, 0.5);
                    }
                }
            }
        }
    }

    /// An inner effect that delays by `n` samples at its own (doubled) rate and says so.
    struct Late(usize, Vec<Vec<f32>>);
    impl Plugin for Late {
        fn info(&self) -> &'static PluginInfo {
            crate::fx::info("gain").unwrap()
        }
        fn prepare(&mut self, _: f32, _: usize, _: usize) {}
        fn reset(&mut self) {}
        fn set_param(&mut self, _: &str, _: f32) -> bool {
            false
        }
        fn param(&self, _: &str) -> Option<f32> {
            None
        }
        fn latency(&self) -> usize {
            self.0
        }
        fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
            self.1.resize(io.len(), vec![0.0; self.0]);
            for (c, mem) in io.iter_mut().zip(self.1.iter_mut()) {
                for v in c[..frames].iter_mut() {
                    mem.push(*v);
                    *v = mem.remove(0);
                }
            }
        }
    }

    /// The reported latency is where the sound really comes back, also when the inner effect's
    /// latency at the doubled rate is odd (half a sample would comb-filter a parallel chain).
    #[test]
    fn an_odd_inner_latency_is_still_whole_samples() {
        for inner in 0..6 {
            let mut o = Oversampled::new(Box::new(Late(inner, vec![])));
            o.prepare(48_000.0, 512, 2);
            let mut io = vec![vec![0.0f32; 512]; 2];
            // a slow ramp: its delay is read where the output crosses the input's halfway value
            for (i, v) in io[0].iter_mut().enumerate() {
                *v = (i as f32 / 512.0).min(1.0);
            }
            o.process(&mut io, 512);
            let lat = o.latency() as f32;
            let at = |x: &[f32], level: f32| -> f32 {
                let k = x.iter().position(|v| *v >= level).unwrap();
                k as f32 - 1.0 + (level - x[k - 1]) / (x[k] - x[k - 1])
            };
            let input_at = 256.0 - 1.0 + 1.0;
            let delay = at(&io[0], 0.5) - input_at + 1.0 - 1.0;
            assert!((delay - lat).abs() < 0.05, "inner {inner}: sound back {delay} samples late, latency says {lat}");
        }
    }

    /// An inner effect whose output is its sidechain key (so the key's timing shows).
    struct Keyed(Vec<f32>);
    impl Plugin for Keyed {
        fn info(&self) -> &'static PluginInfo {
            crate::fx::info("gain").unwrap()
        }
        fn prepare(&mut self, _: f32, _: usize, _: usize) {}
        fn reset(&mut self) {}
        fn set_param(&mut self, _: &str, _: f32) -> bool {
            false
        }
        fn param(&self, _: &str) -> Option<f32> {
            None
        }
        fn sidechain(&mut self, key: &[Vec<f32>], frames: usize) {
            self.0.clear();
            self.0.extend_from_slice(&key[0][..frames]);
        }
        fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
            assert_eq!(self.0.len(), frames, "the key piece matches the part");
            for c in io.iter_mut() {
                c[..frames].copy_from_slice(&self.0[..frames]);
            }
        }
    }

    /// A block larger than prepared for is worked in pieces, and each piece gets its own piece
    /// of the sidechain key, in step; the key's room isn't grown on the audio thread.
    #[test]
    fn the_sidechain_key_stays_in_step_on_a_large_block() {
        let mut o = Oversampled::new(Box::new(Keyed(vec![])));
        o.prepare(48_000.0, 64, 2);
        let room = o.key[0].capacity();
        let sig = |i: usize| (i as f32 * 200.0 / 48_000.0 * std::f32::consts::TAU).sin();
        let mut out = vec![];
        for b in 0..20 {
            let key: Vec<Vec<f32>> = (0..2).map(|_| (0..128).map(|i| sig(b * 128 + i)).collect()).collect();
            o.sidechain(&key, 128);
            let mut io = vec![vec![0.0f32; 128]; 2];
            o.process(&mut io, 128);
            out.extend_from_slice(&io[0]);
        }
        assert_eq!(o.key[0].capacity(), room);
        let worst = (500..out.len()).map(|i| (out[i] - sig(i - CENTER)).abs()).fold(0.0f32, f32::max);
        assert!(worst < 0.02, "the key comes through out of step: {worst}");
    }

    #[test]
    fn going_up_and_down_gives_the_sound_back_late_by_its_latency() {
        let mut o = Oversampled::new(Box::new(Through(false)));
        o.prepare(48_000.0, 64, 2);
        assert_eq!(o.latency(), CENTER);
        // a 1 kHz sine through it in blocks of 64
        let sig = |i: usize| (i as f32 * 1000.0 / 48_000.0 * std::f32::consts::TAU).sin();
        let mut out = vec![];
        for b in 0..40 {
            let mut io: Vec<Vec<f32>> = (0..2).map(|_| (0..64).map(|i| sig(b * 64 + i)).collect()).collect();
            o.process(&mut io, 64);
            out.extend_from_slice(&io[0]);
        }
        // well past the start, each sample is the input CENTER samples earlier
        let worst = (500..out.len()).map(|i| (out[i] - sig(i - CENTER)).abs()).fold(0.0f32, f32::max);
        assert!(worst < 0.01, "{worst}");
    }

    #[test]
    fn hard_clipping_folds_back_far_less() {
        // a 7 kHz sine clipped hard makes partials at 21, 35, 49 kHz...: at 48 kHz those past
        // 24 kHz fold back to 27 -> 21?, 35 -> 13, 49 -> 1 kHz. Measure the energy at 13 kHz.
        let tone = |o: &mut dyn Plugin| {
            o.prepare(48_000.0, 64, 1);
            let mut out = vec![];
            for b in 0..200 {
                let mut io: Vec<Vec<f32>> = vec![(0..64).map(|i| ((b * 64 + i) as f32 * 7000.0 / 48_000.0 * std::f32::consts::TAU).sin()).collect()];
                o.process(&mut io, 64);
                out.extend_from_slice(&io[0]);
            }
            // the level of the 13 kHz fold-back (a single-bin DFT over the last 8192 samples)
            let tail = &out[out.len() - 8192..];
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, v) in tail.iter().enumerate() {
                let a = i as f64 * 13_000.0 / 48_000.0 * std::f64::consts::TAU;
                re += *v as f64 * a.cos();
                im += *v as f64 * a.sin();
            }
            (re * re + im * im).sqrt() / 8192.0
        };
        let plain = tone(&mut Through(true));
        let hq = tone(&mut Oversampled::new(Box::new(Through(true))));
        assert!(hq < plain * 0.3, "fold-back: plain {plain}, hi-quality {hq}");
    }
}

/// An oversampled effect prepared for stereo plays the widest bus the engine sends without
/// asking for memory (#24).
#[cfg(test)]
mod wide_bus_tests {
    use super::*;

    #[test]
    fn the_widest_bus_plays_without_asking_for_memory() {
        let mut p = crate::fx::create("chorus").map(Oversampled::new).expect("chorus");
        p.prepare(48_000.0, 512, 2);
        let mut io = vec![vec![0.1f32; 512]; WIDEST_BUS];
        let (allocs, frees, ()) = crate::alloc_count::count(|| p.process(&mut io, 512));
        assert_eq!((allocs, frees), (0, 0));
    }
}

/// A mono sidechain key reaches the effect inside a Hi-Quality wrapper as one channel, not with
/// the wrapper's held zeros as a second one (#570).
#[cfg(test)]
mod key_channel_tests {
    use super::*;
    use soundcraft_dsp::PluginInfo;

    /// An inner effect that remembers how many key channels it was handed.
    struct Counts(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl Plugin for Counts {
        fn info(&self) -> &'static PluginInfo {
            crate::fx::info("gain").unwrap()
        }
        fn prepare(&mut self, _: f32, _: usize, _: usize) {}
        fn reset(&mut self) {}
        fn set_param(&mut self, _: &str, _: f32) -> bool {
            false
        }
        fn param(&self, _: &str) -> Option<f32> {
            None
        }
        fn sidechain(&mut self, key: &[Vec<f32>], _frames: usize) {
            self.0.store(key.len(), std::sync::atomic::Ordering::Relaxed);
        }
        fn process(&mut self, _io: &mut [Vec<f32>], _frames: usize) {}
    }

    #[test]
    fn a_mono_key_reaches_the_inner_effect_as_one_channel() {
        let seen = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut o = Oversampled::new(Box::new(Counts(seen.clone())));
        o.prepare(48_000.0, 128, 2);
        o.sidechain(&[vec![0.5f32; 128]], 128);
        let mut io = vec![vec![0.0f32; 128]; 2];
        o.process(&mut io, 128);
        assert_eq!(seen.load(std::sync::atomic::Ordering::Relaxed), 1);
        o.sidechain(&[vec![0.5f32; 128], vec![0.5f32; 128]], 128);
        o.process(&mut io, 128);
        assert_eq!(seen.load(std::sync::atomic::Ordering::Relaxed), 2, "a stereo key, both");
    }
}

/// A zero seed still gives noise, not a flat line (#576).
#[cfg(test)]
mod rng_seed_tests {
    #[test]
    fn a_zero_seed_still_varies() {
        let mut r = crate::dsp_common::Rng(0);
        let a: Vec<f32> = (0..8).map(|_| r.bi()).collect();
        assert!(a.windows(2).any(|w| w[0] != w[1]), "{a:?}");
    }
}

/// Resetting a Hi-Quality effect (as the engine does on the audio thread after a bad sample)
/// asks for no memory, and clears what the wrapper remembers (#597).
#[cfg(test)]
mod reset_tests {
    use super::*;

    #[test]
    fn reset_asks_for_no_memory() {
        let mut o = Oversampled::new(crate::fx::create("gain").unwrap());
        o.prepare(48000.0, 256, 2);
        let mut io = vec![vec![0.5f32; 256]; 2];
        o.process(&mut io, 256);
        assert!(o.lanes.iter().any(|l| l.up.iter().any(|v| *v != 0.0)), "something remembered");
        let (allocs, _frees, ()) = crate::alloc_count::count(|| o.reset());
        assert_eq!(allocs, 0, "reset asked for memory");
        assert!(o.lanes.iter().all(|l| l.up.iter().chain(&l.down).all(|v| *v == 0.0)), "cleared");
    }
}
