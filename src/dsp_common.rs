//! Small pieces AbleCraft's own effects and sound generators share (they were copied into each
//! file before): a fast random number source, a fractional delay line, and the three plain
//! `Plugin` methods every effect with a `Params` field `p` writes the same way.

/// A small, fast random number source (xorshift32), the same sequence for the same seed.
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
        let pos = self.w as f32 - d;
        let pos = if pos < 0.0 { pos + n as f32 } else { pos };
        // pos is never below 0, so its whole part is the conversion (no floor calls) and it is
        // below n but for rounding (no divisions)
        let i = pos as usize;
        let f = pos - i as f32;
        let i = if i >= n { i - n } else { i };
        let a = self.buf[i];
        let b = self.buf[if i + 1 == n { 0 } else { i + 1 }];
        a + (b - a) * f
    }

    pub(crate) fn clear(&mut self) {
        self.buf.iter_mut().for_each(|x| *x = 0.0);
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
