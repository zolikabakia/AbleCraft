# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(57).md`](../ISSUES(57).md).

The engine calls a device's `set_param` on the audio thread for automation and modulators, so
anything `set_param` does counts as audio-thread work.

### - [x] 253. The spectral effects move their whole input window every sample (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. The spectral effects keep their input window as a ring and unroll it only when a frame is due; the golden sounds are unchanged.
- **Note:** 2026-12-16 UTC. Only a timing could show it, and the gap is a few times at most (the FFT every 256 samples costs about as much as the old move), too small for a test that must not fail at random on slower CI machines. The sound is checked unchanged by the golden tests; the speed is left as read.
- **Re-checked:** 2026-12-20 UTC, the fix is in place at `156ab2cb`, but no test can fail without it, so it stays here (separate validation)

`src/fx4.rs:1049`: `Stft::tick` runs `self.inp.copy_within(1.., 0)` on 1,024 samples per sample, about 49 million floats a second per channel, and each spectral effect runs two. A few on a 48–96 kHz Set take a real share of the audio thread.

**Fix:** keep `inp` as a ring with a write index and unroll it into `buf` only when a frame is due (every HOP samples).

### - [x] 394. The granular instruments look up controls by name inside per-sample and per-grain loops (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. The granular instruments find a control by id through a hash map, not a scan with string compares; Grain Studio's filter type is read once per stretch, not every sample.
- **Re-checked:** 2026-12-20 UTC, the fix is in place at `156ab2cb`, but no test can fail without it, so it stays here (separate validation)

`src/grain.rs:1170`: every sample calls `self.g("flt_type")` (a linear scan with string compares over 122 controls in Grain Studio), and every new grain calls `region()` (three lookups) plus `g("slope")`, `g("spray_way")`, `g("mode")`, `g("am")`, `g("window")` and others. 16 voices at 400 grains/s is about 50,000 lookups a second for `flt_type` alone, per instance.

**Fix:** read these once per block (as `settle` and `win` already do for some) and pass the values in.

### - [x] 244. One NaN sample in an impulse response makes the Convolution Reverb output NaN for good (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. `load_audio` turns non-finite samples into silence; `response_of` does too for any other source.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.
- **Note:** 2026-12-11 04:59 UTC. Still can't fail without the fix: `a_nan_in_the_response_is_silence` and the new `model::nan_audio_tests::a_float_wav_with_nan_loads_as_numbers` both pass with their fix taken out, because the vendored `Biquad::process_sample` already drops a non-finite output and craft-audio's decoder already reads NaN as 0. Both tests show no NaN gets through; the fixes are backstops behind vendored code.
- **Note:** 2026-12-17 22:58 UTC. Checked: non-finite samples are made silent in `load_audio` (`src/model.rs:470`) and in `response_of` (`src/convo.rs:415`), but there after the filters (`:405`), so it relies on the vendored filters dropping NaN, as the 12-11 note says; cleaning before the filters would keep one bad sample from silencing the whole response.
- **Re-checked:** 2026-12-20 UTC, the fix is in place at `156ab2cb`, but no test can fail without it, so it stays here (separate validation)

`src/convo.rs:330`: `response_of` sums the energy (NaN), `g` becomes 0, and NaN × 0 is still NaN, so every partition and every block after it is NaN: the track, the mix and an export. Cycle Blend's `analyse` and the granular instruments play the same file as NaN too, because `load_audio`/`AudioData::new` never clean samples.

**Fix:** replace non-finite samples with 0 once in `load_audio`, and make sure `g` is finite.

### - [ ] 717. Drum kits that were put in stopped making their sound after an update (High)

- **Status:** Open
- **Found:** 2026-12-20 11:00 UTC, commit `156ab2cb` (reported by the person)

`drum kits (Drum Rack pads, `src/library.rs`, `src/drumsamp.rs`, the Core Library kits)`: Reported by the person on 2026-12-20: AbleCraft's drum kits that had been put in (added to Sets or the library) played their sound before, but after an update they stopped producing it. Not yet reproduced; which update and which kits is not known. A first lead: release 0.3.199 (2026-12-18) changed how drum-rack pads load their samples (#654, commit `b7a26b2f`: a pad whose file isn't found or doesn't read is now kept with its path and no data); a kit whose samples resolve differently than before would then load silent instead of failing. Also check the Core Library kits in `%APPDATA%\AbleCraft\Core Library`, the One-Shot Sampler and the kit loading in `als.rs` and `library.rs`.

**Fix:** Reproduce first: load each Core Library drum kit and the Feature Showcase drums on the current build and on an older release, and compare; find the change that made them silent, fix it, and add a test that loads a kit and checks it isn't silent.

**Investigation 2026-12-20 (builder, fix run 1): not reproduced, still open.** The current build (0.3.201; the person's 0.3.199 is `156ab2cb`, two docs-only commits older) plays kits on this Windows machine in every path tried:
- Every Core Library kit, made as a first start makes it, loaded as the browser loads it, saved and opened again with `load_set`, handed over through `sync_song` to a new and to a running engine, at 44.1, 48 and 96 kHz and after `rebuild_at`, sounds on every pad it fills. Every synthesized kit in the browser's Drums sounds too. These are the new tests `library::tests::every_core_library_kit_sounds` and `every_browser_drum_kit_sounds`; they are kept as the guard that a kit isn't silent.
- The real release program: the Feature Showcase made with `--make-demo`, its kit track alone exported (peak 0.97) and played live through the assistant interface (`live_state`: -0.8 dB from bar 24).
- The person's own Sets (read only): `F:\METU\1.ablecraft` and `Desktop\2.ablecraft` (18 December) use the Core Trap Kit. Every pad's file exists, and the person's Core Library WAVs are byte-for-byte the same format as fresh ones (16-bit mono 48 kHz). A copy of `F:\METU\1.ablecraft` with only its kit tracks heard exports at peak 1.0 and plays live (-28.9 dB, through its EQ, Grain Delay, Overdrive and Drum Bus).
- Not tried: that Set with its hosted Surge XT loaded (the run was blocked by the builder's safety check), the person's own sound card, and other systems (macOS, Linux).
- Leads ruled out: #654's pad change (only for Live Sets and .adg), #644 (the kit clips loop and have no follow action), the Core Library WAV writer and version marker (unchanged since 10 December), `may_open` and `reload_audio`, AbleCraft's folder location, and the kit and pad views.
- Seen in the person's logs: on 18 December a build calling itself 0.3.0 ran at 08:37 UTC and rewrote the Core Library at 08:38 UTC, between 0.3.179 and 0.3.199. The rewritten files are correct.
- Needed from the person: which Set and which kit is silent, whether it is silent on Play, on launching a clip or when playing the pads by hand, and the computer it runs on. Or a try-out: open `F:\METU\1.ablecraft`, play bar 5, and see whether track 3 shows a level.

### - [ ] 808. The Drum Sampler Kit can panic on the audio thread when a pad's right channel is shorter than its left (Medium)

- **Status:** Open
- **Found:** 2026-12-22 10:35 UTC, commit `16377d7c` (Cycle 4 medium review, part 4)
- **Re-checked:** 2026-12-22 11:30 UTC (fix run 5), not reproduced, so not fixed: the kit (`KitPlayer`, `src/fx.rs`) takes a voice's end from `SampleSource::frames()`, which by the trait's promise and its default is the *shortest* channel's length (`vendor/soundcraft-dsp/src/lib.rs`), and every source it is given is a `SampleBuffer` using that default. (`AudioData::frames()` is channel 0's length, but the kit doesn't use it.) The test `fx::kit_tests::a_pad_with_a_short_right_channel_plays_without_reading_past_it` (a 4000-frame left and 100-frame right channel) passes on the unchanged code: the voice stops at frame 100 with no read past it. Only a `SampleSource` that overrides `frames()` against the trait's promise could break it; there is none. Kept as a guard. For the reviewer: close it as not a bug, or say which source reaches the kit with a longer `frames()`.

`src/fx.rs:1371`: `process` checks only `idx + 1 >= src.frames()`, and `frames()` is channel 0's length, then reads `r[idx + 1]` from channel 1. A stereo pad sample whose channel 1 has fewer frames (a truncated or odd file, or a SampleSource built by hand) indexes out of bounds once the voice passes channel 1's end, and the audio thread panics. Grain checks every channel's length for this (src/grain.rs:1121).

**Fix:** Limit the end to the shortest channel (`src.frames().min(l.len()).min(r.len())`), or skip a pad whose channels differ.

### - [ ] 915. The Looper stops in Play when its input and output are silent for three blocks (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Note:** 2026-12-23 04:58 UTC (Fix run 8). Not reproduced on the current code: the engine never rests the Looper (`may_rest` in src/engine.rs leaves out "looper", with the signal generator, Vinyl, external effects, modulators, MIDI effects and hosted plug-ins), so `tail_samples` doesn't come into it. `engine::routing_engine_tests::a_looper_plays_on_through_a_rest_in_its_loop` (a loop with a 4,000-sample rest, no input: each round plays its burst) passes on the unchanged code and is kept as a guard. Nothing changed; for the next review to close or re-check.

`src/fx4.rs:588`: The Looper has no `tail_samples` (0), so the engine rests it after three silent blocks and `pos` stops. A loop with rests goes silent until input arrives; Play on a stopped Looper with no input never starts.

**Fix:** Give Looper a `tail_samples` of usize::MAX (or the loop length) while Play/Overdub with len > 0. Test through the engine: a recorded loop with a silent gap keeps playing with no input.

### - [ ] 992. Three effects can move onto craft-libs keeping only a small part of their own: Trim, Pitch Shifter, Channel EQ (Low)
- **Status:** Fixed in part (validation 2026-12-23, separate reviewer, at `53102911`): the moves themselves check out (controls map into craft-libs' ranges, ids unchanged, moved golden runs re-recorded and not silent, docs updated), but docs/CRAFT-LIBS-REFACTOR.md:1795-1797 still lists Pitch Shifter and Trim among the effects kept for lack of an equivalent; and the move dropped Pitch Shifter's Mix smoothing (#996).

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 18:51 UTC. Trim, Pitch Shifter and Channel EQ run on craft-libs, one commit each, with the same parameters, names, ranges, Set keys and screen-reader names (src/craftfx.rs, src/fx.rs): Trim on `amplify` then `invert` (the adapter's new second effect, crossfading 10 ms when switched so Phase Invert doesn't click), Pitch Shifter on `voice_pitch` with Keep Formants off and AbleCraft's own Mix (the dry delayed by the reported latency), Channel EQ on `simple_eq` with AbleCraft's own 80 Hz Low Cut in front. Their golden runs were re-recorded (the guard checked them not silent); docs/AUDIO-MATHS.md has their rows and the 'what stays and why' list with the closer matches named (surround_reverb, parametric_eq_full, voice_pitch).
- **To verify:** `craftfx::tests::the_trim_sets_its_level_and_phase`, `craftfx::tests::the_pitch_shifters_mix_is_in_step_with_its_latency`, `craftfx::tests::the_channel_eq_boosts_its_mid_and_cuts_its_lows`, and `golden::every_device_sounds_as_recorded` (the re-recorded runs fail on the old devices).

`src/fx*.rs (trim, pitch_shifter, channel_eq), src/craftfx.rs`: Read-only comparison of all 56 effects not on craft-libs (2026-12-23): 45 have no craft-libs equivalent; of 11 partial matches, only these lose nothing a Set uses: trim = craft `amplify` + `invert` (gain -96..+12 fits -96..+24; needs craftfx to chain two effects); pitch_shifter = craft `voice_pitch` with Keep Formants off (semitones, cents; keep AbleCraft's Mix, with the dry signal delayed by its reported 10 ms latency); channel_eq = craft `simple_eq` (low/mid/high gains and mid_freq fit; keep AbleCraft's Low Cut high-pass in front; shelf shapes differ). The others stay (Room/Plate Reverb lack Diffusion; 7-band EQ lacks 6/18 dB slopes; Saturator lacks Medium/Digital Clip; Lo-Fi lacks noise and non-divider rates; Bus Comp lacks Auto release and Soft Clip; Multiband Dynamics lacks Amount; DC offset's 5 Hz is below craft's 20 Hz; Compressor, De-Esser, Convolution (no user impulse files), delays, Chorus and the rest lack controls). The person's rule (2026-12-23): every effect craft-libs covers moves; keep ours where it doesn't.

**Fix:** Move the three as the CraftLibs job did (one per commit, same parameters, names, ranges, Set keys and screen-reader names; re-record the golden sound and note what changed in docs/AUDIO-MATHS.md; latency reported correctly for Pitch Shifter). Add the 'what stays and why' list above to AUDIO-MATHS.md's 'What did not move' with the better matches named (surround_reverb, parametric_eq_full, voice_pitch). Tests: golden, a parameter-mapping test per device, the latency test for Pitch Shifter.

### - [ ] 996. Pitch Shifter's Mix is no longer smoothed since its move onto craft-libs: turning or automating it steps once per block (clicks) (Medium)

- **Status:** Open
- **Found:** 2026-12-23 22:05 UTC, commit `53102911` (Fix run 9 validation (separate reviewers))

`src/craftfx.rs:312,337 (DryWet, added in bcbb8c26, used by the Pitch Shifter since 72c63eb9)`: The old Pitch Shifter ran Mix through a 20 ms Smoother. The adapter's DryWet reads `wet` once per block and applies it as a constant, so every Mix change is a hard jump at the block edge; dry and wet are pitch-shifted against each other, so the jump is audible.

**Fix:** Keep the current wet in DryWet and ramp it per sample toward the target over about 20 ms (snapped in prepare/reset, as #968 does). Test: a Mix jump from 0 to 100 within a block gives no step larger than the signal's own.
