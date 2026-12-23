//! The FFT AbleCraft uses: craft-audio-dsp's radix-2 transform (craft-libs, `vendor/craft-audio-dsp`),
//! behind the small interface AbleCraft's spectral code was written against (planned once,
//! `process` in place on complex samples). Every size AbleCraft asks for is a power of two;
//! forward and inverse are unscaled, as with rustfft before. Borrowed from AudioCraft's `fft.rs`
//! (the person's own MIT project), with `process_with_scratch` added for the realtime callers,
//! which must not lock or allocate.

pub use num_complex::Complex32;
use std::sync::{Arc, Mutex};

pub struct Fft {
    plan: craft_audio_dsp_fft::fft::Fft,
    /// The transform's size (as craft-audio-dsp plans it: `n` rounded up to a power of two).
    n: usize,
    inverse: bool,
    /// Working space for `process` (kept, so it does not allocate).
    scratch: Mutex<Scratch>,
}

/// Working space for [`Fft::process_with_scratch`]: the split real and imaginary parts.
#[derive(Clone, Default)]
pub struct Scratch {
    re: Vec<f32>,
    im: Vec<f32>,
}

fn plan(n: usize, inverse: bool) -> Arc<Fft> {
    debug_assert!(n.is_power_of_two(), "FFT size {n} is not a power of two");
    let plan = craft_audio_dsp_fft::fft::Fft::new(n);
    let size = n.clamp(2, craft_audio_dsp_fft::fft::Fft::MAX_SIZE).next_power_of_two();
    Arc::new(Fft { plan, n: size, inverse, scratch: Mutex::new(Scratch { re: vec![0.0; size], im: vec![0.0; size] }) })
}

/// A forward transform of `n` points (a power of two).
pub fn forward(n: usize) -> Arc<Fft> {
    plan(n, false)
}

/// An inverse transform of `n` points (a power of two), unscaled.
pub fn inverse(n: usize) -> Arc<Fft> {
    plan(n, true)
}

impl Fft {
    /// Transforms the first `len()` values of `buf` in place; a shorter buffer is filled with
    /// silence (and is an assertion in a debug build).
    pub fn process(&self, buf: &mut [Complex32]) {
        let mut guard = match self.scratch.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let s = &mut *guard;
        self.run(buf, &mut s.re, &mut s.im);
    }

    /// As [`Fft::process`], with the caller's [`Scratch`] (from [`Fft::scratch`]): no lock and
    /// no allocation, for the audio thread.
    pub fn process_with_scratch(&self, buf: &mut [Complex32], scratch: &mut Scratch) {
        if scratch.re.len() < self.n || scratch.im.len() < self.n {
            // (a scratch too small is a mistake in the caller: it shows in tests and debug
            // builds; a release build still transforms, through the locked scratch - #25)
            debug_assert!(false, "the scratch holds {} of the {} the FFT needs: make it with `Fft::scratch`", scratch.re.len().min(scratch.im.len()), self.n);
            return self.process(buf);
        }
        self.run(buf, &mut scratch.re, &mut scratch.im);
    }

    /// A scratch for [`Fft::process_with_scratch`].
    pub fn scratch(&self) -> Scratch {
        let n = self.n;
        Scratch { re: vec![0.0; n], im: vec![0.0; n] }
    }

    fn run(&self, buf: &mut [Complex32], re: &mut [f32], im: &mut [f32]) {
        let n = self.n;
        if buf.len() < n {
            // (not the input handed back as if it were its spectrum: an assertion in tests and
            // debug builds, silence in a release build - #25)
            debug_assert!(false, "a buffer of {} for an FFT of {n}", buf.len());
            buf.fill(Complex32::new(0.0, 0.0));
            return;
        }
        for (i, c) in buf[..n].iter().enumerate() {
            re[i] = c.re;
            im[i] = c.im;
        }
        if self.inverse {
            self.plan.inverse(re, im);
        } else {
            self.plan.forward(re, im);
        }
        for (i, c) in buf[..n].iter_mut().enumerate() {
            *c = Complex32::new(re[i], im[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same transforms as rustfft, the FFT AbleCraft used before, at every size AbleCraft
    /// asks for (256 to 16384): forward and inverse, within float rounding.
    #[test]
    fn transforms_match_the_fft_used_before() {
        let mut planner = rustfft::FftPlanner::<f32>::new();
        let mut seed = 0x2545_F491u32;
        for bits in 8..=14 {
            let n = 1usize << bits;
            let input: Vec<Complex32> = (0..n)
                .map(|i| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    let noise = seed as f32 / u32::MAX as f32 - 0.5;
                    Complex32::new((i as f32 * 0.07).sin() + noise, if i % 3 == 0 { 0.25 } else { 0.0 })
                })
                .collect();
            for inv in [false, true] {
                let (mut ours, mut theirs, mut via_scratch) = (input.clone(), input.clone(), input.clone());
                let plan = if inv { super::inverse(n) } else { super::forward(n) };
                plan.process(&mut ours);
                let mut scratch = plan.scratch();
                plan.process_with_scratch(&mut via_scratch, &mut scratch);
                if inv {
                    planner.plan_fft_inverse(n).process(&mut theirs);
                } else {
                    planner.plan_fft_forward(n).process(&mut theirs);
                }
                let peak = theirs.iter().fold(0f32, |m, c| m.max(c.norm()));
                let worst = ours.iter().zip(&theirs).fold(0f32, |m, (a, b)| m.max((a - b).norm()));
                assert!(worst <= peak * 1e-5 + 1e-4, "n {n} inverse {inv}: {worst} of {peak}");
                assert_eq!(ours, via_scratch, "n {n}: the scratch path gives the same");
            }
        }
    }
}

/// A scratch too small or a buffer too short is caught, not passed over quietly (#25).
#[cfg(test)]
mod misuse_tests {
    use super::*;

    // (the check is a debug assertion: CI tests the release build, where it is off - #483)
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "the scratch holds")]
    fn a_small_scratch_is_caught() {
        let f = forward(64);
        let mut buf = vec![Complex32::new(1.0, 0.0); 64];
        f.process_with_scratch(&mut buf, &mut Scratch::default());
    }

    // (the check is a debug assertion: CI tests the release build, where it is off - #483)
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a buffer of 32")]
    fn a_short_buffer_is_caught() {
        let f = forward(64);
        let mut buf = vec![Complex32::new(1.0, 0.0); 32];
        f.process(&mut buf);
    }

    /// In a release build (as CI tests) a short buffer comes back silent, not as its own input,
    /// and a small scratch still transforms, through the locked one.
    #[cfg(not(debug_assertions))]
    #[test]
    fn a_release_build_answers_misuse_safely() {
        let f = forward(64);
        let mut buf = vec![Complex32::new(1.0, 0.0); 32];
        f.process(&mut buf);
        assert!(buf.iter().all(|c| c.norm() == 0.0), "a short buffer comes back silent");
        let mut a = vec![Complex32::new(1.0, 0.0); 64];
        let mut b = a.clone();
        f.process_with_scratch(&mut a, &mut Scratch::default());
        f.process(&mut b);
        assert_eq!(a, b, "a small scratch still transforms");
    }
}
