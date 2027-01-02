# AbleCraft's audio maths on craft-libs: what moved, what differs, and why

Written 2026-11-29, when the person asked for the audio maths to move to craft-libs and for any
maths that is very different to be noted with what and why. A developer document (not built into
the manual). The plan this is part of: `CRAFT-LIBS-REFACTOR.md`.

## How a change in sound is caught

`src/golden.rs` plays every built-in device (113 of them: effects get a fixed test signal of a
click, a tone, a sweep and noise; instruments a held note) at its default settings and with
every control moved, and compares what comes out with `tests/golden/devices.json` (230 runs),
first recorded from the code **before** anything moved. Two kinds of devices were recorded again
since: those whose sound changed with their move onto craft-libs (each named in the sections
below), and those a fix made sound different (the table "Recorded again after a fix" below). Every
other run is still that first recording. The tolerance is 2 parts in 10,000 of
a device's level; a test proves a smaller change is caught. A few devices that use chance on
purpose (random LFOs, humanize and the like) play differently each time and are left out of the
recording by the test itself.

### Recorded again after a fix

What each finding was is in `FIXED.md` or, when its fix isn't verified yet, in the fix list
(`ISSUES(N).md` and `review/`). Found by comparing the recording before and after each commit that
changed it.

| Date | Devices (their default run, the one with every control moved, or both) | Findings |
|---|---|---|
| 2026-12-07 | Convolution Reverb, Dual Reverb, Multi Drive, Pedal, Pitch Correct, Snare Synth, Spectral Blur, Spectral Resonator, Spectral Delay, Tube Drive, Vinyl; new: Grain Stream, Grain Studio | fixes of that day (`eece927a9`) |
| 2026-12-08 | Cycle Blend, Drum Sampler Kit, One-Shot Sampler, Drum Synth, Expander/Gate, Grain Cloud, Grain Player, Grain Stream, Grain Studio, Multi Sampler, Sampler, Stutter Repeat | 56 findings (`d57bb02bf`) |
| 2026-12-10 | Drum Bus | `205bd8478` |
| 2026-12-20, 2026-12-21 | Stutter Repeat; Cycle Blend, Resonant Body | #659; #774 |
| 2026-12-23, 2026-12-24 | EQ 1-Band, Flanger, Phaser; Expander/Gate; Pitch Shifter | #968; #969; #996 |
| 2026-12-30 | Band Shaper, Clap Synth, Cymbal Synth, Three-Band EQ, Grain Studio, Hi-Hat Synth, Three-Band Dynamics, Resonators, Snare Synth, Spectral Resonator, Stereo Utility, String Physics, Wavetable Synth; Chorus; Resonant Body | cycle 14 (`0cb609cda`); `4bc22e7b1`; #1247-#1251 |
| 2026-12-31 | Dual Reverb, Duo Synth, Pedal; Grain Stream, Multi Drive | #1343, #1360-#1368; #1444, #1446-#1453 |
| 2027-01-01 | Auto Wah, Pump, Stutter Repeat; Frequency Shifter, Grain Cloud | #1601-#1605, #1608-#1610, #1695-#1711; #1782, #1783, #1785-#1799 |

Result after the FFT and filter-design move (2026-11-29): **every recorded device passed**. The
largest differences were (later moves are in the sections below: the filters' running state, the
devices on craft-libs' effects, the helpers):

| Device | Difference (of its level) | Why |
|---|---|---|
| Spectral Blur | 1.0 × 10⁻⁷ | FFT rounding (below) |
| Spectral Resonator | 7.3 × 10⁻⁸ | FFT rounding |
| Convolution Reverb | 6.9 × 10⁻⁸ | FFT rounding |
| every other device | 0 (bit for bit the same) | |

1 × 10⁻⁷ of the level is about -140 dB: far below hearing and below a 24-bit file's last step.

## What moved

### The FFT (`src/fft.rs`)

| | Before | Now |
|---|---|---|
| Library | rustfft (a mixed-radix FFT with SIMD) | craft-libs' `craft-audio-dsp` radix-2 FFT (`vendor/craft-audio-dsp`, a copy with `fft` made public: see its `VENDORED.md`) |
| Used by | spectrum displays, Convolution Reverb, Spectral Time / Blur / Resonator, Separate Stems, Convert to MIDI | the same |
| Sizes | 1024 to 16384 points, all powers of two | the same (radix-2 handles exactly these) |

**Difference:** the two transforms give the same result to within float rounding (a test,
`transforms_match_the_fft_used_before`, checks every size from 256 to 16384, forward and
inverse, against rustfft). The order of the additions differs, so the last bits of a few values
differ, which is the 10⁻⁷ in the table above. **Why it is not "very different":** both compute
the same discrete Fourier transform exactly; only rounding differs.

rustfft stays as a test-only dependency, to keep that comparison.

### Filter designs (`vendor/soundcraft-dsp/src/biquad.rs`)

| | Before | Now |
|---|---|---|
| Second-order filters (low/high/band-pass, notch, all-pass, peak, low and high shelf) | SoundCraft's own RBJ "Audio EQ Cookbook" formulas | `craft_audio_dsp::biquad::Coeffs::design` (craft-libs) |
| First-order 6 dB/oct low and high-pass | SoundCraft's own first-order formula | craft-libs' `design::design`, a Butterworth of order 1 (from 2026-12-23): the same coefficients within 2e-6 (see the helpers table below) |
| Running the filter (its state, sample by sample) | SoundCraft's own transposed direct form II, state in 32-bit floats | `craft_audio_dsp::biquad::Biquad` (craft-libs, 2026-12-22): the same transposed direct form II, state in 64-bit floats |

**Difference (designs): none that can be heard.** The second-order designs are the same published
cookbook formulas computed in 64-bit floats, then rounded to 32 bits the same way, so every
second-order EQ, filter, shelf and crossover in AbleCraft gives bit-identical output (the golden
test shows 0 difference for all of them). The first-order low and high-pass coefficients differ
from SoundCraft's own by at most 2e-6, in their last bits, and their golden sounds pass unchanged. AbleCraft keeps its
own input checks (frequency 1 Hz to 0.49 × the sample rate, Q 0.025 to 100, gain ±48 dB), which
are tighter than craft-libs' own (it allows ±240 dB), so no setting reaches a range where the two
would disagree.

**Difference (running the filter): rounding only, far below hearing.** The coefficients are the
same 32-bit values, widened to 64 bits once when they change; only the filter's running state is
kept more precisely. The golden test (every device, both before and after being moved) shows
the largest difference at 1.2e-4 of a recording's peak (about -78 dB, in Pedal, where the
distortion magnifies it; Amp 9.8e-5, Cabinet 7.2e-5, Plate Reverb 3.2e-5, the rest smaller) and a
level change of 0.00 dB everywhere: within the test's limit (2e-4 of the peak; 5e-4 on ARM), so
the recordings were kept, not re-recorded. A non-finite sample still resets the filter and gives
silence, as before. Test `fx3::craft_biquad_tests::coefficients_written_directly_take_effect_and_nan_resets`.

### Audio files (`model::load_audio`, the exports in `engine.rs`, the library's sounds)

| | Before | Now |
|---|---|---|
| Reading WAV | hound | craft-libs' `craft-audio` |
| Reading MP3, AAC/ALAC (M4A), AIFF | symphonia | `craft-audio`'s own decoders |
| Reading FLAC, Ogg Vorbis | symphonia | `craft-audio`'s own FLAC and Vorbis decoders |
| Reading Opus | (not readable) | `craft-audio` - **new** |
| Writing WAV (16, 24-bit, 32-bit float) | hound | `craft-audio` |
| Writing FLAC | flacenc | `craft-audio` |
| Writing MP3 | AbleCraft's own encoder (`mp3enc.rs`) | `craft-audio`'s MP3 encoder |

hound, symphonia and flacenc are no longer part of the program (hound stays for tests only, as
an independent check). Tests: `src/codec_tests.rs`.

**Differences, and why:**

1. **Integer exports round instead of truncating (at most one step).** AbleCraft's writers scaled
   by 2^(bits-1) - 1 and cut off the fraction; craft-audio scales by 2^(bits-1) and rounds to the
   nearest step (so a value lands on the step closest to it, and reading it back gives the
   original to within half a step). A 16-bit step is -96 dB, a 24-bit step -144 dB: inaudible,
   and slightly more accurate than before. Float exports are unchanged (exact).
2. **FLAC files are exactly as long as the audio.** flacenc padded the last block with silence
   (up to 4095 extra frames); craft-audio writes the true length (AudioCraft saw the same).
3. **MP3 export uses another encoder.** AbleCraft's own encoder had no psychoacoustic model and no
   bit reservoir (fine at 192 kbps and up). craft-audio's encoder is a fuller one. A test checks
   that both decode to the same length (give or take the codec's padding) and the same level as
   the input (within 3 %) at 320 and 128 kbps. The exact bytes and the fine detail of the coding
   noise differ - every MP3 encoder's do - but nothing in a Set changes: this only affects
   exported MP3 files. Once that comparison had passed, the old encoder (about 450 lines) and the
   tables `build.rs` made for it were removed in the clean-up (round 16). `mp3enc.rs` now keeps
   only the export settings, and its tests check craft-audio's files against the input sound
   (more than 25 dB signal-to-noise at every rate, level within 5 %).
4. **AAC files start in time.** craft-audio trims the encoder's start-up delay ("priming") that
   symphonia kept (about 1500 frames at the start, as AudioCraft measured on its AAC test file;
   not re-measured here: AbleCraft has no AAC encoder to make one), so an M4A sample now lines up
   with its true start. This moves an M4A clip's sound earlier by those few milliseconds compared
   with before; WAV, AIFF, FLAC and MP3 samples are unchanged.
5. **Damaged files** keep what can be read (a damaged packet becomes silence of its length)
   rather than stopping, as craft-audio does for every format.

WAV files of every depth read **exactly** as before (a test writes 16, 24, 32-bit integer and
float files with hound and checks every sample).

### Devices on craft-libs' effects (`src/craftfx.rs`, from 2026-12-23)

The person's decision (2026-12-23): the effects craft-audio-dsp covers run on it, and a moved
effect may sound different where craft-libs' design differs. Each device keeps its own
parameters (ids, names, ranges, defaults, the keys Sets save them under, the screen-reader names);
`src/craftfx.rs` turns them into the craft effect's settings whenever one changes. One device per
commit. The numbers come from the golden input (the golden test's move report, at the defaults and with
every control moved): level change over the whole run (and over its second half, once a change has glided), the largest difference (of the old
device's peak), the peaks, the largest step between two samples (a click shows there). The golden
sound of each moved device is recorded again (approved); no NaN in any.

| Device | craft-libs effect | Mapping | Defaults | Controls moved | Character |
|---|---|---|---|---|---|
| Phaser (`phaser`) | `phaser` | Rate, Depth, Feedback, Mix as they are; Stages 2/4/6/8/12 as the count; Center is the middle of the sweep (craft-libs sweeps down from an upper frequency by up to 6 octaves x Depth, so upper = Center x 2^(3 x Depth), at most 20 kHz); Intensity 100 %, Phase Difference 90 degrees, Output 0 dB | **+3.10 dB** (more than 1 dB: noted), largest difference 0.82 of the old peak, peak 0.69 -> 0.86, largest step 1.02 -> 0.98 | -0.28 dB, largest difference 0.60, peak 0.69 -> 0.71, largest step 1.00 -> 0.95 | A wider sweep (craft-libs' spans up to six octaves, the old one moved around its centre) with first-order all-pass stages and a 90-degree offset between the sides: the notches sit lower at the defaults and fewer cancel the dry sound, hence the louder result; no new clicks |
| Flanger (`flanger`) | `flanger` | Rate, Feedback, Mix as they are; the sweep from Delay x (1 - Depth) (at least 0.1 ms) up to Delay as craft-libs' initial and final delays; the sides 90 degrees apart, a sine sweep, not inverted | **+2.85 dB** (noted), largest difference 1.09 of the old peak, peak 0.52 -> 0.59, largest step 0.50 -> 0.51 | **+3.17 dB** (noted), largest difference 2.02, peak 0.69 -> 1.06, largest step 0.79 -> 0.49 | Louder: craft-libs' feedback (up to 0.95) builds up without the old flanger's level compensation, so the comb peaks stand higher and the peak can pass 0 dB with Feedback high; the sweep itself covers the same span; no new clicks |
| Expander / Gate (`expander_gate`) | `gate` | The same six controls under the same ids (Threshold, Ratio, Range, Attack, Hold, Release); a sidechain key goes to craft-libs' key input (the adapter copies it into buffers made in `prepare`) | **-1.90 dB** (noted), largest difference 0.29 of the old peak, peaks 0.91 both, largest step 0.98 both | -0.15 dB, largest difference 0.02 (Release now 0.9 s there: 30 % of its 1 ms - 3 s range) | Closes more of the quiet noise between the test signal's parts at the defaults (its detector and hold differ), the loud parts untouched; no new clicks |
| Maximizer (`maximizer`) | `maximizer` | The same three controls under the same ids (Threshold, Ceiling, Release); its look-ahead is the latency reported | 0.00 dB, largest difference 0.000 (the same at the defaults) | -0.11 dB, largest difference 0.09 of the old peak, peaks 0.36 both | The same design (both came from SoundCraft); a slightly different release with the controls moved; no new clicks |
| Ring Mod (`ring_mod`, kept for older Sets) | `ring_mod` | The same seven controls under the same ids (Effect, Frequency, Resonance, Mod Source, Mod Rate, Mod Depth, Mix) | 0.00 dB, largest difference 0.10 of the old peak, peak 0.52 both, largest step 0.37 -> 0.32 | -0.14 dB, largest difference 1.45, peak 0.56 -> 0.58, largest step 0.52 -> 0.69 | The same level; with the controls moved the carrier's sweep starts at another phase, so the waveform differs sample by sample (a larger largest step, not a click: the peak stays under 0.6) |
| Signal Generator (`signal_generator`, kept for older Sets) | `signal_generator` | The same three controls, ids and choices (Waveform, Frequency, Level) | 0.00 dB, largest difference 0.000 (the sine is the same) | **-1.58 dB** (noted), largest difference 1.63 of the old peak, peak 0.10 both, largest step 0.13 -> 0.12 | With the controls moved the waveform is the saw: craft-libs' is band-limited (no aliasing), so it carries less high-frequency energy - quieter and rounder; the sine is unchanged |
| Gain (`gain`, kept for older Sets) | `amplify` | The same control and range (Gain, -96 to +24 dB, the bottom is silence) | 0.00 dB, largest difference 0.000 | **-1.75 dB** (noted), largest difference 0.19 of the old peak, peaks 0.91 both | The settled gain is the same; only a change glides differently: ours used a one-pole glide (a long tail), craft-libs a straight 20 ms ramp, so the test's jump from 0 to -60 dB right after the start arrives sooner and the run is quieter (in the second half -14.9 dB: the old glide is still on its way down there, both near -60 dB). No clicks (largest step unchanged, 0.98). |
| Dither (`dither`) | `dither` | The same controls (Bit Depth 16/20/24, Noise Shaping) | 0.00 dB, largest difference 0.000 | 0.00 dB, largest difference 0.000 | The same: TPDF dither at the chosen depth; only the noise itself (another random source) differs, below 16-bit level. Golden sound not re-recorded (it passes). |
| Invert (`invert`) | `invert` | No controls; craft-libs' Channels set to All | 0.00 dB, largest difference 0.000 | 0.00 dB, largest difference 0.000 (no controls) | The same: every channel's polarity flipped. Golden sound not re-recorded (it passes). |
| Trim (`trim`) | `amplify`, then `invert` while Phase Invert is on (the adapter's second effect, #992) | The same controls and range (Trim -96 to +12 dB, the bottom silence; Phase Invert) | 0.00 dB, largest difference 0.000 | **-2.13 dB** (noted; second half +0.29 dB), largest difference 0.46 of the old peak, peak 0.90 both, largest step 0.98 -> 0.97 | The settled level and polarity are the same; a change glides as Gain's does (a straight 20 ms ramp, not the old one-pole glide), and Phase Invert switched in or out crossfades over 10 ms where the old Trim glided its sign with the gain - no click either way |
| Pitch Shifter (`pitch_shifter`) | `voice_pitch`, Keep Formants off, and AbleCraft's own Mix around it with the dry sound delayed by the reported latency (the adapter's Mix, #992) | The same controls and ranges (Semitones -24..24, Fine -100..100 cents, Mix) | +0.43 dB (second half +0.02 dB), largest difference 1.1 of the old peak (the output now lands at the latency the shifter reports, 10 ms, not the old one's) | **+1.58 dB** (noted; second half +0.80 dB) at -9.6 semitones and Mix 55 %, largest difference 1.55, peak 0.54 -> 0.69, largest step 0.44 -> 0.71 | craft-libs' voice pitch, another shifting design: a little fuller at a large shift. The dry part of the Mix now meets the shifted sound in step (delayed by the latency), so the input's own click comes through both at once - the larger largest step - and Delay Compensation lines the device up |
| Channel EQ (`channel_eq`) | `simple_eq` (Low a 100 Hz shelf, Mid a peak at Mid Freq with its Q widening as it is pushed, High a 7 kHz shelf, Output), and AbleCraft's own 80 Hz Low Cut in front (the adapter's Low Cut, #992) | The same controls and ranges (Low Cut, Low, Mid, Mid Freq, High, Output) | 0.00 dB, largest difference 0.000 | +0.34 dB (second half -0.01 dB), largest difference 0.58 of the old peak, peak 1.22 -> 1.19, largest step 2.00 -> 1.98 | The same bands, settled; craft-libs' EQ glides its bands to a change where the old one set them at once, which is all the difference with the controls moved; shelf shapes differ slightly |

From 2026-12-23 (#968) every device on craft-libs starts a render at its own settings: they are
set and snapped when the craft effect is made, where before it began at craft-libs' defaults
and glided to them over ~20 ms (a Gain at -96 dB opened at full level). The golden sounds of the
Phaser, the Flanger and the EQ 1-Band were recorded again; against the old devices the Phaser is
now +3.10 dB at its defaults and -0.28 dB with the controls moved (it was +3.07 / -0.36), the
Flanger +2.85 / +3.17 dB (+2.65 / +3.16), the EQ 1-Band as before. The others' golden sounds
didn't change (their settings at the defaults are craft-libs' own).

That held only for a device given its settings before it was made ready, which the engine did the
other way round: from 2026-12-31 (#1325) it hands every device its settings first, in renders and
for a device put in while the Set plays. A return's reverb no longer lets the dry sound through
for its first milliseconds, so the demo Set's recording was made again; no device's own golden
sound changed.

The Expander / Gate's Release goes to 3 s (it went to 4 s): craft-libs' gate releases over at
most 3 s and cut a longer setting to 3 s without a sign; a Set saved with more is held to 3 s
when opened (#969).

Helpers on craft-libs (from 2026-12-23):

| Helper | craft-libs | Change in sound |
|---|---|---|
| The mixer's pan (`engine::pan_gains`: tracks, returns, split pan, the master's) | `pan::gains` with `PanLaw::Zero` (centre 0 dB, the far side fading straight to silence) | None: the same gains at every position (`pan_law_tests`); a NaN pan now sits in the centre instead of passing NaN on |
| The first-order sections (`soundcraft_dsp::biquad`, `LowPass1`/`HighPass1`: the 7-band EQ's 6 and 18 dB/oct cuts) | `design::design`, a Butterworth of order 1 (one section: the bilinear transform of 1/(s+1), prewarped, the cutoff held under 0.49 of the sample rate as before) | None: the same coefficients within 2e-6 at 44.1 to 192 kHz from 1 Hz to the top (`fx3::craft_biquad_tests::first_order_sections_keep_their_coefficients`); the golden sounds pass unchanged |
| EQ 1-Band (`eq_1band`) | `parametric_eq` | Band 1 only (on), the other seven off; Type, Freq, Gain, Q as they are (the type list reordered: craft-libs has Low Pass before High Pass), Output as craft-libs' Output Gain; all ranges fit inside craft-libs' | 0.00 dB, largest difference 0.000 | +0.25 dB (second half +0.02 dB), largest difference 0.12 of the old peak, peak 6.61 -> 6.68, largest step 8.82 -> 8.92 | The same RBJ filter designs (both from craft-libs); only the glide after a change differs (craft-libs glides frequency, gain and Q, recomputing every 16 samples), so the settled sound is the same; no new clicks |

## What did not move, and why

Under the person's decision of 2026-12-23 a device moves when craft-libs has an effect that does
what it does with every control it has; otherwise it keeps its own design (checked against
craft-libs `511f4e8`, all 59 effects and the public helper modules; at `1de28a0`, 2026-12-31, the
same effects with the same sound: only tests and lint lines of `audio-dsp` changed, and the golden
sounds pass unchanged):

| AbleCraft maths | Why it stays |
|---|---|
| Compressor (`compressor`) | craft-libs' `compressor` has no sidechain high-pass, look-ahead, Limit, Mix or Expand. |
| De-Esser (`de_esser`) | craft-libs' `deesser` has no Listen (hear only what is taken out). |
| Lo-Fi (`lofi`) | craft-libs' `bitcrusher` has no Noise and divides the rate by whole numbers, not to a rate in Hz. |
| Saturator (`saturator`) | Six curves (Soft, Analog Clip, Medium, Hard, Sine Fold, Digital Clip); craft-libs' `distortion` has four other ones. |
| Room and Plate Reverb (`room_reverb`, `plate_reverb`) | craft-libs' `reverb` has no Diffusion, Width or Low Cut, and its damping is a percentage, not a frequency; its closer `surround_reverb` has Width and Low Cut but no Diffusion either. |
| Mod Delay (`mod_delay`) | craft-libs' `delay` has no modulation, no filter and no negative feedback; `analog_delay` is another design without them too. |
| 7-band EQ (`eq_7band`) | Its cuts have 6/12/18/24 dB/oct slopes; craft-libs' `parametric_eq` bands are one section each, and the closer `parametric_eq_full` has no 6 or 18 dB/oct either. Its filters already are craft-libs' designs and sections (above). |
| DC Offset Removal, Time Shift, Rectifier, Subharmonic, Auto Pan, Channel Strip (soundcraft-dsp) | No craft-libs effect does these (DC Offset Removal's 5 Hz is below the 20 Hz craft-libs' high-passes go down to; `tremolo` lacks Auto Pan's panning, sources and envelope; `dynamics_rack` has no EQ). |
| AbleCraft's own effects (`fx*.rs`: Chorus, Stereo Widener, Three-Band EQ, Color Limiter, Bus Comp, Multiband Dynamics, Convolution Reverb, Echo, Auto Filter and the rest) and instruments (`inst*.rs`, `grain.rs`, `multisamp.rs`, ...) | No craft-libs effect has their controls: the chorus has 14 to `chorus_flanger`'s 6, the widener's Haas and mono-below are missing from `stereo_width`, the Three-Band EQ kills to -70 dB where `simple_eq` stops at -24, the Color Limiter's saturation is not in `limiter`, Bus Comp's Auto release and Soft Clip are not in `compressor`, Multiband Dynamics' Amount is not in `multiband_compressor`, and `convolution_reverb` takes no impulse file of the person's own. craft-libs has no instruments. (Of the 56 effects not on craft-libs, these were the partial matches; Trim, Pitch Shifter and Channel EQ, which lose nothing a Set uses, moved - above, #992.) |
| SoundCraft's oscillators (`osc`, the Subtractive Synth) | The second oscillator restarts at phase 0.37, and craft-libs' `Oscillator` keeps its phase private; moving only the first would mix two designs in one synth. |
| The three-band crossover (`dsp_common::ThreeBand`, 2026-12-30: Three-Band EQ, Three-Band Dynamics, Band Shaper - #1104) | The same design as in craft-libs' `MultibandCompressor` (fourth-order Linkwitz-Riley, the low band turned as the rest), but craft-libs keeps its crossover private to that effect. |
| Smoothing, delay lines, noise (`util.rs`, `dsp_common.rs`) | craft-libs' `Smoothed` and `Noise` are crate-private (`pub(crate)`); it has no public delay line. |
| Filter Delay's pan (`fx3::pan_gains`) | Runs per sample; craft-libs' -3 dB law raises cos/sin to the power 0.9966 (a `powf` per sample) and is not exactly the equal-power law used. |
| Oversampling (`oversample.rs`), the FFT | craft-audio-dsp's oversampler is private to it (`pub(crate)`). The FFT stays AbleCraft's local copy (`vendor/craft-audio-dsp`), by the person's decision (2026-12-23): no change to craft-libs. |
| Time stretching, pitch analysis, stem separation, audio-to-MIDI | craft-libs' `stretch` is one WSOLA without AbleCraft's warp modes, markers and groove; its pitch tools are other designs. AbleCraft has no loudness meter, auto-ducking, clip sync or whole-file rate conversion to put on craft-libs' `loudness`, `ducking`, `sync` or `resample`. |

## Removed from the build

SoundCraft's metering, spectrum, pitch-detection, panning and offline modules (`meter.rs`,
`spectrum.rs`, `pitch_detect.rs`, `pan.rs`, `offline.rs` in `vendor/soundcraft-dsp/src`) were never
used by AbleCraft; they are no longer compiled, and SoundCraft no longer needs rustfft.
