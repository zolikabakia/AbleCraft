# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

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

### - [x] 914. A Multi Sampler zone ending or looping on the sample's last frame plays one frame short, so short loops play sharp (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 04:49 UTC. As the Fix line: a zone's part runs up to the frame past its last (`e0` may be the sample's length; the sample's end by default), and the read's next frame wraps to the loop start for a looped part at its end (held at the sample's last frame otherwise) instead of being capped a frame early (src/multisamp.rs). The golden sound test is unchanged.
- **To verify:** `multisamp::tests::a_loop_on_the_last_frame_keeps_its_length` (a 100-frame single-cycle loop on the sample's last frames played at its root: 480 cycles a second; 485 on the old code).

`src/multisamp.rs:407`: `e0` caps `z.end` at frames-1; SFZ writes `end = loop_end + 1` and SF2 `le - s`, so both lose a frame. A 100-frame single-cycle loop runs 99 frames, about 17 cents sharp.

**Fix:** Allow `e0 == frames` and wrap the interpolation's `i0 + 1` to the loop start for looped voices instead of capping. Test: a 100-frame loop on the last frame plays at the right pitch (period 100).

### - [ ] 915. The Looper stops in Play when its input and output are silent for three blocks (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Note:** 2026-12-23 04:58 UTC (Fix run 8). Not reproduced on the current code: the engine never rests the Looper (`may_rest` in src/engine.rs leaves out "looper", with the signal generator, Vinyl, external effects, modulators, MIDI effects and hosted plug-ins), so `tail_samples` doesn't come into it. `engine::routing_engine_tests::a_looper_plays_on_through_a_rest_in_its_loop` (a loop with a 4,000-sample rest, no input: each round plays its burst) passes on the unchanged code and is kept as a guard. Nothing changed; for the next review to close or re-check.

`src/fx4.rs:588`: The Looper has no `tail_samples` (0), so the engine rests it after three silent blocks and `pos` stops. A loop with rests goes silent until input arrives; Play on a stopped Looper with no input never starts.

**Fix:** Give Looper a `tail_samples` of usize::MAX (or the loop length) while Play/Overdub with len > 0. Test through the engine: a recorded loop with a silent gap keeps playing with no input.

### - [x] 916. A Duo Synth note's own bend snaps back when it is released (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 04:14 UTC. As the Fix line: each block's expression replaces a Duo Synth voice's only when the block has one for it (`if let Some(e) = expr_of(..)`), as Granular keeps its voices' bend; a released note, sent none, keeps the bend it ended with (src/inst/duo.rs). The sound changes only there, as the finding says it should.
- **To verify:** `inst::duo::tests::a_bent_notes_release_stays_bent` (A3 bent up an octave by its own expression, then let go with a 2 s release: the tail plays at 440 Hz; 220 Hz with the old line), with `each_note_bends_on_its_own` and the golden sound test unchanged.

`src/inst/duo.rs:368`: Each block sets `x.ex = expr_of(...)` for every active voice; a releasing voice gets no expression, so `ex` becomes None and the bend falls back mid-tail. A +12 bent note with 2 s release drops an octave at note-off.

**Fix:** Overwrite `x.ex` only when `expr_of` returns Some (as Granular keeps `v.bend`). Test: a bent note's release stays at the bent pitch.

### - [ ] 917. Duo Synth expression sent by pitch also bends older voices of that pitch that are fading out (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/inst/duo.rs:367`: `expr_of` falls back to any id-0 entry with the same note and gives it to every active voice of that pitch, releasing ones too; Granular's `note_expression_id` limits it to held voices.

**Fix:** When matching by pitch skip voices with `env.stage == 4` (or give it to the newest held voice). Test: a re-struck C4 with a bend leaves the old C4's tail unbent.

### - [ ] 918. The Dual Reverb can rest before its wet sound arrives with a short Decay and a long Predelay (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/fx4.rs:967`: `tail_samples` is decay*1.2 s and ignores Predelay (up to 250 ms) and the early-reflection taps; with Decay 0.2 s and Predelay 250 ms the device rests before the wet starts and a lone hit's reverb is never heard (the #657 failure, in another device).

**Fix:** Add `predelay + ER_TAPS.last().0 * size` to the tail. Test through the engine: a hit after silence with those settings gives wet output after the predelay.

### - [ ] 919. On the built-in synths a pitch-bend range change (RPN 0) doesn't reach a bend already held (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/inst.rs:314`: `ev.1` is worked out only when a bend arrives; CC 6 updates `ev.7` but not `ev.1`. Grain and Cycle Blend recompute it. FM, Wavetable, E-Piano, Mallet, String and Duo keep +2 st until the wheel moves.

**Fix:** Keep the normalised bend in `Events` and recompute `ev.1` when CC 6 sets the range. Test: wheel up, then RPN 0 = 12: the FM Synth jumps to +12.

### - [ ] 933. A warped looping zone's grains wrap to the part's start, not the loop start (#847 again: its fix covers the voice position only) (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/multisamp.rs:461`: `v.t` wraps with `loop_back(.., z.loop_start)`, but each grain's read position uses `.rem_euclid(len)`, so a grain running past the end plays the attack every pass.

**Fix:** Wrap the grain read position with the same `loop_back` when the zone loops; one helper for every read position.
