//! Small pieces AbleCraft's own effects and sound generators share (they were copied into each
//! file before): a fast random number source, a fractional delay line, and the three plain
//! `Plugin` methods every effect with a `Params` field `p` writes the same way.

use soundcraft_dsp::biquad::{Biquad, FilterType};

/// A gain from dB where the bottom of the range (`floor`) means silence.
pub(crate) fn gain_or_off(db: f32, floor: f32) -> f32 {
    if db <= floor + 0.05 { 0.0 } else { soundcraft_dsp::db_to_gain(db) }
}

/// A one-pole smoothing coefficient for a time constant in ms (at least 0.01 ms).
pub(crate) fn coef(ms: f32, sr: f32) -> f32 {
    (-1.0 / (ms.max(0.01) * 0.001 * sr)).exp()
}

/// How many samples a follower with the time constant `ms` takes to fall by 70 dB: an effect with one
/// isn't rested before (`tail_samples`), or it would hold the sound after a pause by what was before it
/// (#1604).
pub(crate) fn fallen(ms: f32, sr: f32) -> usize {
    (ms.max(0.0) * 0.001 * sr * 8.0) as usize
}

/// A level in dB (at least -120).
pub(crate) fn to_db(x: f32) -> f32 {
    20.0 * x.max(1e-6).log10()
}

/// How many channels (at most two) and frames an effect's block works on: `frames`, and no more
/// than the shortest channel holds (one copy for every effect file; two of the four copies went
/// by the first channel only - #870).
pub(crate) fn io_size(io: &[Vec<f32>], frames: usize) -> (usize, usize) {
    (io.len().min(2), frames.min(io.iter().map(|c| c.len()).min().unwrap_or(0)))
}

/// The one-pole low-pass `y += b * (x - y)` at `w` radians a sample: its gain, and how many
/// samples late it is (its phase delay). A loop with one in it - a string, a comb - is longer by
/// that, and plays flat unless its line is shorter by as much (#1108, #1109).
pub(crate) fn one_pole_at(b: f32, w: f32) -> (f32, f32) {
    let a = 1.0 - b;
    let (s, c) = w.max(1e-6).sin_cos();
    let (re, im) = (1.0 - a * c, a * s);
    (b / (re * re + im * im).sqrt().max(1e-9), im.atan2(re) / w.max(1e-6))
}

/// A crossover into a low, a middle and a high band, for up to two channels: each split a
/// fourth-order Linkwitz-Riley pair (24 dB an octave), the low band turned as the second split
/// turns the other two, so the bands add up to the sound with its levels as they were. The middle
/// was what the low and high filters left of the input, and their phase shift left most of the
/// bass and treble in it (#1104).
#[derive(Clone)]
pub(crate) struct ThreeBand {
    /// Per channel: low (two), its turn, the rest (two), middle (two), high (two)
    f: [[Biquad; 9]; 2],
    at: (f32, f32, f32),
}

impl ThreeBand {
    pub(crate) fn new() -> Self {
        Self { f: [[Biquad::design(FilterType::LowPass, 1000.0, 0.707, 0.0, 48_000.0); 9]; 2], at: (0.0, 0.0, 0.0) }
    }
    /// The two splits, `low` and `high` Hz (worked out again only when they change).
    pub(crate) fn set(&mut self, low: f32, high: f32, sr: f32) {
        let at = (low.min(sr * 0.45), high.min(sr * 0.45), sr);
        if self.at == at {
            return;
        }
        self.at = at;
        let q = std::f32::consts::FRAC_1_SQRT_2;
        let kinds = [
            (FilterType::LowPass, at.0),
            (FilterType::LowPass, at.0),
            (FilterType::AllPass, at.1),
            (FilterType::HighPass, at.0),
            (FilterType::HighPass, at.0),
            (FilterType::LowPass, at.1),
            (FilterType::LowPass, at.1),
            (FilterType::HighPass, at.1),
            (FilterType::HighPass, at.1),
        ];
        for ch in self.f.iter_mut() {
            for (b, (ty, f)) in ch.iter_mut().zip(kinds) {
                b.set(ty, f, q, 0.0, sr);
            }
        }
    }
    pub(crate) fn reset(&mut self) {
        self.f.iter_mut().flatten().for_each(Biquad::reset);
    }
    /// Channel `c`'s next sample as its low, middle and high band.
    pub(crate) fn split(&mut self, c: usize, x: f32) -> [f32; 3] {
        let [l1, l2, turn, r1, r2, m1, m2, h1, h2] = &mut self.f[c];
        let low = turn.process_sample(l2.process_sample(l1.process_sample(x)));
        let rest = r2.process_sample(r1.process_sample(x));
        [low, m2.process_sample(m1.process_sample(rest)), h2.process_sample(h1.process_sample(rest))]
    }
}

/// A small, fast random number source (xorshift32), the same sequence for the same seed.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Rng(pub(crate) u32);

impl Rng {
    /// The next number, 0..1.
    pub(crate) fn next(&mut self) -> f32 {
        // (xorshift keeps 0 at 0 for good: a zero seed - `noise_burst(.., 0)` - would give a
        // flat line instead of noise, so it starts from a fixed other value - #576)
        if self.0 == 0 {
            self.0 = 0x9E37_79B9;
        }
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }

    /// The next number, -1..1.
    pub(crate) fn bi(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}

/// A DC blocker: a one-pole high-pass near 10 Hz, after a lopsided shaper, so its offset
/// neither eats headroom nor clicks when the device is bypassed (#129, #137).
#[derive(Clone, Copy)]
pub(crate) struct DcBlock {
    x1: f32,
    y1: f32,
    r: f32,
}

impl DcBlock {
    pub(crate) fn new(sr: f32) -> Self {
        Self { x1: 0.0, y1: 0.0, r: (-std::f32::consts::TAU * 10.0 / sr.max(1.0)).exp() }
    }
    pub(crate) fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        // (no denormals as it dies away)
        self.y1 = if y.abs() < 1e-20 { 0.0 } else { y };
        self.y1
    }
    pub(crate) fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

/// Where a delay line of `len` samples, written next at `w`, is read `d` samples back (1 to
/// `len - 2`): the sample before that point and how far past it the point is (0..1). The whole
/// samples are counted in integers and only the fraction is f32: as one f32 the position
/// (`w + len - d`) kept less than a quarter of a sample on a long line, and at 192 kHz no
/// fraction at all, so modulated delays moved in steps (#831).
#[inline]
pub(crate) fn read_at(w: usize, len: usize, d: f64) -> (usize, f32) {
    let whole = d as usize;
    let frac = (d - whole as f64) as f32;
    if frac <= 0.0 {
        ((w + len - whole) % len, 0.0)
    } else {
        ((w + 2 * len - whole - 1) % len, 1.0 - frac)
    }
}

/// A mono ring buffer read at fractional delays.
pub(crate) struct Ring {
    buf: Vec<f32>,
    w: usize,
}

impl Ring {
    pub(crate) fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(4)], w: 0 }
    }

    /// How many samples it holds.
    pub(crate) fn len(&self) -> usize {
        self.buf.len()
    }

    pub(crate) fn push(&mut self, x: f32) {
        self.buf[self.w] = x;
        // (a compare instead of a division: this runs for every sample of every delay line)
        self.w += 1;
        if self.w == self.buf.len() {
            self.w = 0;
        }
    }

    /// The sample written `d` samples ago (d >= 1), linearly interpolated.
    pub(crate) fn read(&self, d: f32) -> f32 {
        let n = self.buf.len();
        let d = d.clamp(1.0, (n - 2) as f32);
        // (the whole samples in integers, only the fraction in f32 - #831)
        let (i, f) = read_at(self.w, n, d as f64);
        let a = self.buf[i];
        let b = self.buf[if i + 1 == n { 0 } else { i + 1 }];
        a + (b - a) * f
    }

    pub(crate) fn clear(&mut self) {
        self.buf.iter_mut().for_each(|x| *x = 0.0);
    }
}

/// Where a delay line is read (a time, or several), for a control turned while sound plays: the new
/// place fades in over the old one in 10 ms, and what it was turned to meanwhile comes next. (A read
/// that jumped straight there clicked at every step - #1541.)
pub(crate) struct Faded<T> {
    now: Option<T>,
    was: Option<T>,
    /// how much of the new place is heard
    t: f32,
}

impl<T: Copy + PartialEq> Faded<T> {
    pub(crate) const fn new() -> Self {
        Self { now: None, was: None, t: 0.0 }
    }

    /// Nothing sounds: the next place is taken at once.
    pub(crate) fn clear(&mut self) {
        (self.now, self.was) = (None, None);
    }

    /// One sample on, with the control at `to`.
    pub(crate) fn at(&mut self, to: T, sr: f32) -> Place<T> {
        let now = *self.now.get_or_insert(to);
        if self.was.is_none() && now != to {
            (self.now, self.was, self.t) = (Some(to), Some(now), 0.0);
        }
        if self.was.is_some() {
            self.t += 100.0 / sr;
            if self.t >= 1.0 {
                self.was = None;
            }
        }
        Place { now: self.now.unwrap_or(to), was: self.was.map(|w| (w, self.t)) }
    }
}

/// Where to read for one sample (`Faded::at`).
#[derive(Clone, Copy)]
pub(crate) struct Place<T> {
    now: T,
    was: Option<(T, f32)>,
}

impl<T: Copy> Place<T> {
    /// What `line` gives there.
    pub(crate) fn read(&self, line: impl Fn(T) -> f32) -> f32 {
        let y = line(self.now);
        let Some((was, t)) = self.was else { return y };
        let old = line(was);
        old + (y - old) * t
    }
}

/// `info`, `set_param` and `param` for an effect whose controls live in a `Params` field `p`.
macro_rules! plugin_basics {
    ($info:expr) => {
        fn info(&self) -> &'static PluginInfo {
            &$info
        }
        fn set_param(&mut self, id: &str, v: f32) -> bool {
            self.p.set(id, v)
        }
        fn param(&self, id: &str) -> Option<f32> {
            self.p.get(id)
        }
    };
}
pub(crate) use plugin_basics;

#[cfg(test)]
mod tests {
    use super::*;

    /// A delay line read between two samples far along a long line (past 2^21 samples, as a
    /// 26 s Grain Delay line at 192 kHz is) gives a value between theirs, in proportion (#831:
    /// the position in f32 kept no fraction there, so modulated delays moved in whole samples).
    #[test]
    fn a_long_line_reads_between_samples() {
        let len = 5_000_000;
        let mut r = Ring::new(len);
        for i in 0..len - 10 {
            r.push((i % 2) as f32);
        }
        // (written next at len - 10; 100.25 back is 0.75 of the way from a 1 sample to a 0)
        for (d, want) in [(100.25f32, 0.25f32), (100.75, 0.75), (101.5, 0.5)] {
            let got = r.read(d);
            assert!((got - want).abs() < 0.01, "{d} back: {got}, not {want}");
        }
    }

    /// The random source stays in range and repeats for a seed; the delay line gives back what
    /// went in, `d` samples later.
    #[test]
    fn the_shared_pieces_behave() {
        let (mut a, mut b) = (Rng(7), Rng(7));
        for _ in 0..1000 {
            let x = a.next();
            assert!((0.0..=1.0).contains(&x));
            assert_eq!(x, b.next());
            assert!((-1.0..=1.0).contains(&a.bi()));
            b.next();
        }
        let mut r = Ring::new(16);
        for i in 0..10 {
            r.push(i as f32);
        }
        assert_eq!(r.read(1.0), 9.0);
        assert_eq!(r.read(3.0), 7.0);
        assert_eq!(r.read(2.5), 7.5);
        r.clear();
        assert_eq!(r.read(2.0), 0.0);
    }
}

/// What the effect and instrument tests share (#876: each test module had its own copy).
#[cfg(test)]
pub(crate) mod test_util {
    use soundcraft_dsp::Plugin;

    /// `input` through `p` at `sr`, in blocks of 512, fed to both channels: the left channel.
    pub(crate) fn run_at(p: &mut dyn Plugin, sr: f32, input: &[f32]) -> Vec<f32> {
        p.prepare(sr, 512, 2);
        let mut out = vec![];
        for chunk in input.chunks(512) {
            let mut io = vec![chunk.to_vec(), chunk.to_vec()];
            p.process(&mut io, chunk.len());
            out.extend_from_slice(&io[0]);
        }
        out
    }

    /// `input` through `p` at 48 kHz in one block, fed to both channels: the left channel.
    pub(crate) fn run_once(p: &mut dyn Plugin, input: &[f32]) -> Vec<f32> {
        p.prepare(48000.0, input.len(), 2);
        let mut io = vec![input.to_vec(), input.to_vec()];
        p.process(&mut io, input.len());
        io[0].clone()
    }

    /// `n` samples of a sine of `f` Hz at `sr`, at half scale.
    pub(crate) fn sine(f: f32, sr: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| (std::f32::consts::TAU * f * i as f32 / sr).sin() * 0.5).collect()
    }

    /// How much of `x` is a tone of `hz` (its height), at `sr`.
    pub(crate) fn part_at(x: &[f32], hz: f32, sr: f32) -> f32 {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() {
            let a = std::f64::consts::TAU * hz as f64 * i as f64 / sr as f64;
            re += *v as f64 * a.cos();
            im += *v as f64 * a.sin();
        }
        (2.0 * re.hypot(im) / x.len() as f64) as f32
    }

    /// The largest of `v`, whichever way from 0; infinity when one isn't a number: `f32::max` passes
    /// over NaN, and a device that put out nothing else went as silent, or as no different (#1652).
    pub(crate) fn largest<T: std::borrow::Borrow<f32>>(v: impl IntoIterator<Item = T>) -> f32 {
        v.into_iter().fold(0.0, |m, x| if x.borrow().is_nan() { f32::INFINITY } else { m.max(x.borrow().abs()) })
    }

    /// The louder of `m` and `v`, for `fold`: what isn't a number fails the test. `f32::max` passes over
    /// it, and a sound of nothing else went for silence, or for sound where a part was left (#1749).
    pub(crate) fn louder<T: std::borrow::Borrow<f32>>(m: f32, v: T) -> f32 {
        let v = v.borrow().abs();
        assert!(!v.is_nan(), "a sound that isn't a number");
        m.max(v)
    }

    #[test]
    fn a_level_wants_numbers() {
        assert_eq!([0.5f32, -2.0, 1.0].iter().fold(0.0, louder), 2.0);
        assert!(std::panic::catch_unwind(|| [0.5f32, f32::NAN, 1.0].iter().fold(0.0, louder)).is_err());
    }

    #[test]
    fn what_isnt_a_number_is_the_largest() {
        assert_eq!(largest([0.5f32, -2.0, 1.0]), 2.0);
        assert_eq!(largest([0.5, f32::NAN, 1.0]), f32::INFINITY);
        assert_eq!(largest([f32::NEG_INFINITY]), f32::INFINITY);
        assert_eq!(largest(&[] as &[f32]), 0.0);
    }

    /// How loud `x` is.
    pub(crate) fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    /// How many times `x` crosses zero going up.
    pub(crate) fn crossings(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }
}
