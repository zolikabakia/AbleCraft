# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(75).md`](../ISSUES(75).md).

The engine calls a device's `set_param` on the audio thread for automation and modulators, so
anything `set_param` does counts as audio-thread work.

### - [x] 253. The spectral effects move their whole input window every sample (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. The spectral effects keep their input window as a ring and unroll it only when a frame is due; the golden sounds are unchanged.

`src/fx4.rs:1049`: `Stft::tick` runs `self.inp.copy_within(1.., 0)` on 1,024 samples per sample, about 49 million floats a second per channel, and each spectral effect runs two. A few on a 48–96 kHz Set take a real share of the audio thread.

**Fix:** keep `inp` as a ring with a write index and unroll it into `buf` only when a frame is due (every HOP samples).

### - [x] 394. The granular instruments look up controls by name inside per-sample and per-grain loops (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. The granular instruments find a control by id through a hash map, not a scan with string compares; Grain Studio's filter type is read once per stretch, not every sample.

`src/grain.rs:1170`: every sample calls `self.g("flt_type")` (a linear scan with string compares over 122 controls in Grain Studio), and every new grain calls `region()` (three lookups) plus `g("slope")`, `g("spray_way")`, `g("mode")`, `g("am")`, `g("window")` and others. 16 voices at 400 grains/s is about 50,000 lookups a second for `flt_type` alone, per instance.

**Fix:** read these once per block (as `settle` and `win` already do for some) and pass the values in.

### - [x] 244. One NaN sample in an impulse response makes the Convolution Reverb output NaN for good (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. `load_audio` turns non-finite samples into silence; `response_of` does too for any other source.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.
- **Note:** 2026-12-11 04:59 UTC. Still can't fail without the fix: `a_nan_in_the_response_is_silence` and the new `model::nan_audio_tests::a_float_wav_with_nan_loads_as_numbers` both pass with their fix taken out, because the vendored `Biquad::process_sample` already drops a non-finite output and craft-audio's decoder already reads NaN as 0. Both tests show no NaN gets through; the fixes are backstops behind vendored code.

`src/convo.rs:330`: `response_of` sums the energy (NaN), `g` becomes 0, and NaN × 0 is still NaN, so every partition and every block after it is NaN: the track, the mix and an export. Cycle Blend's `analyse` and the granular instruments play the same file as NaN too, because `load_audio`/`AudioData::new` never clean samples.

**Fix:** replace non-finite samples with 0 once in `load_audio`, and make sure `g` is finite.


### - [ ] 610. At any rate but 48 kHz, the Drum Bus's Crunch and Boom filters sit at the wrong frequencies (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:18 UTC, commit `6a0c96f` (medium review of part 4)

`src/fx2.rs:429`: `crunch_hp` (2 kHz high-pass) and `boom_in` (120 Hz low-pass) are designed once at 48000 in `new()`, and neither `prepare` nor `process` sets them again (`process` only re-sets `damp` and `boom`). Example: in a Set at 96 kHz the crunch high-pass acts at about 4 kHz and the boom's input low-pass at about 240 Hz, so Crunch and Boom sound different than at 48 kHz; at 44.1 kHz both are a little low.

**Fix:** set both filters with `self.sr` in `prepare` (or `process`), e.g. `set2(&mut self.crunch_hp, HP, 2000.0, 0.707, 0.0, self.sr)` and `set2(&mut self.boom_in, LP, 120.0, 0.707, 0.0, self.sr)`.

### - [ ] 612. In Gate mode, Stutter's Repeat is silent for the first slice of every repeat (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:18 UTC, commit `6a0c96f` (medium review of part 4)

`src/fx3.rs:825`: while the slice is captured (`rec < slice`), `rep` stays 0 and `repeating` is false, and mode 2 outputs `rep[c]`; Insert mode passes the live sound during the capture pass, but Gate drops it, though the comment says the first pass is the live sound. Example: Gate mode, Grid 1/4, Gate 8 sixteenths: each triggered beat gives a quarter note of silence and then one repeat; with Gate equal to Grid nothing is heard at all.

**Fix:** in Gate mode output the live input during the capture pass (e.g. `_ => if repeating { rep[c] } else if self.left > 0 { x } else { 0.0 }`).

### - [ ] 611. After one failed background build, the Convolution Reverb stops following Decay, Predelay and its cuts (#389's fix doesn't cover it) (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:18 UTC, commit `6a0c96f` (medium review of part 4)

`src/convo.rs:120`: when the builder's job panics, the `catch_unwind` branch only logs and never fills `done`, so `self.building` stays `Some` for good; `take_built` then returns early on every block and `response_changed` never asks again, until `set_sample` or `set_offline` calls `rebuild`. Example: a response build panics while playing (as in the #389 test); from then on moving Low Cut or Decay, by hand or by automation, changes nothing until a file is loaded again or the Set is rendered offline.

**Fix:** on the panic path, store a marker in `done` (the generation with no lanes) so `take_built` clears `building` and asks again; extend the #389 test to move a control after the panic.
